//! Subdivide and Join blocks.
//!
//! **Subdivide** cuts a block edge at a fraction of its length; the cut runs as a ring
//! through every block that has a cut edge, across the block's direction along that edge
//! (all four of its edges in that direction are cut at the same fraction), and on through
//! those edges into the next blocks, until the ring stops at the boundary or closes on
//! itself. blockMesh needs this: a block cut without its neighbour would leave the neighbour
//! one whole face where it now has two. A ring that would meet an edge twice at different
//! fractions, or cut a block in two directions, is refused.
//!
//! Each cut block becomes two. Its cells in the cut direction are shared out at the cell
//! boundary nearest the cut (a block with one cell gets one on each side), and each edge's
//! grading is split so the cells next to the cut keep their size: each part gets the
//! ratio of its last to its first cell. A curved edge is cut on its curve (by length) and
//! both parts follow it (`curve_cuts`). The faces crossed by the ring split into
//! two, both in the original's patch and of its kind. The new edges across a cut block are
//! straight, or arcs where the block's edges on both sides are arcs.
//!
//! **Join blocks** makes two blocks sharing a face into one, when the shared face's points
//! belong to nothing else: the cells add up, the grading of the joined edges becomes a
//! two-part multi-grading, the side faces join (in their common patch).

mod join;

use std::collections::{BTreeMap, BTreeSet};

use glam::DVec3;
use mesh_model::compose::{commands_to_add_closed_block, commands_to_add_closed_face};
use mesh_model::{
    Block, BlockId, BlockMeshModel, Face, FaceId, FaceKind, Grading, GradingEntry,
    HEX_EDGE_CORNERS, Line, LineShape, ModelCommand, Vertex, VertexId, sample_line_shape,
};

pub use self::join::{Joining, commands_to_join_blocks, join_ring};
use super::curve_cuts::{point_on_edge, split_shape};
use super::{NewPoint, apply_to_scratch};
use text_src::{Message, ReportId, report};

/// Samples per span when measuring a curve by its length.
const LENGTH_SAMPLES: usize = 64;
/// Fractions closer than this count as the same cut.
const SAME_FRACTION: f64 = 1e-9;
/// The smallest fraction a cut may sit at from an end of its edge.
pub const MIN_CUT_FRACTION: f64 = 0.001;

/// An edge as a key: its two points, the lower id first.
pub(crate) fn pair(a: VertexId, b: VertexId) -> (VertexId, VertexId) {
    (a.min(b), a.max(b))
}

/// The points along the edge from `a` to `b` (its curve if a line joins them, else straight).
pub(crate) fn edge_samples(model: &BlockMeshModel, a: VertexId, b: VertexId) -> Option<Vec<DVec3>> {
    let start = model.vertex(a)?.world_position;
    let end = model.vertex(b)?.world_position;
    let Some(line) = model.find_line_between(a, b).and_then(|id| model.line(id)) else {
        return Some(vec![start, end]);
    };
    let samples = sample_line_shape(
        model.vertex(line.start)?.world_position,
        model.vertex(line.end)?.world_position,
        &line.shape,
        LENGTH_SAMPLES,
    );
    Some(if line.start == a {
        samples
    } else {
        samples.into_iter().rev().collect()
    })
}

/// Cumulative length shares along `samples`, from 0 to 1.
pub(crate) fn length_shares(samples: &[DVec3]) -> Vec<f64> {
    let mut shares = vec![0.0];
    for w in samples.windows(2) {
        shares.push(shares.last().copied().unwrap_or(0.0) + w[0].distance(w[1]));
    }
    let total = shares.last().copied().unwrap_or(0.0);
    if total > 0.0 {
        shares.iter_mut().for_each(|s| *s /= total);
    }
    shares
}

/// The point at `fraction` of the length along `samples`.
pub fn point_at_fraction(samples: &[DVec3], fraction: f64) -> DVec3 {
    let shares = length_shares(samples);
    let t = fraction.clamp(0.0, 1.0);
    for (i, w) in shares.windows(2).enumerate() {
        if t <= w[1] || i + 2 == shares.len() {
            let span = (w[1] - w[0]).max(f64::MIN_POSITIVE);
            let local = ((t - w[0]) / span).clamp(0.0, 1.0);
            return samples[i].lerp(samples[i + 1], local);
        }
    }
    samples[0]
}

/// A block cut by the ring.
#[derive(Clone, Debug, PartialEq)]
pub struct BlockCut {
    /// The block.
    pub block: BlockId,
    /// The direction it is cut across (0, 1, 2 for x1, x2, x3).
    pub direction: usize,
    /// Where, as a fraction along the direction.
    pub fraction: f64,
    /// The edge of the block the ring reached it through (its counts follow that edge).
    pub reached_edge: usize,
}

/// An edge cut by the ring.
#[derive(Clone, Debug, PartialEq)]
pub struct EdgeCut {
    /// Its points, the lower id first.
    pub ends: (VertexId, VertexId),
    /// Where, as a fraction of its length from the lower id.
    pub fraction: f64,
    /// The cut point.
    pub at: DVec3,
}

/// The ring a cut makes: its edges and its blocks.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SubdivisionPlan {
    /// The edges cut.
    pub edges: Vec<EdgeCut>,
    /// The blocks cut.
    pub blocks: Vec<BlockCut>,
}

impl SubdivisionPlan {
    /// The ring as lines to draw: for each cut block, the four cut points in order around
    /// its cut face.
    pub fn ring_loops(&self, model: &BlockMeshModel) -> Vec<[DVec3; 4]> {
        let at: BTreeMap<(VertexId, VertexId), DVec3> =
            self.edges.iter().map(|e| (e.ends, e.at)).collect();
        self.blocks
            .iter()
            .filter_map(|cut| {
                let block = model.block(cut.block)?;
                let order = cut_face_order(cut.direction);
                let points = order.map(|e| {
                    let [a, b] = HEX_EDGE_CORNERS[e];
                    let (u, v) = (block.vertices[a], block.vertices[b]);
                    at.get(&pair(u, v))
                        .copied()
                        .or_else(|| model.vertex(u).map(|x| x.world_position))
                        .unwrap_or(DVec3::ZERO)
                });
                Some(points)
            })
            .collect()
    }
}

/// The four edges of `direction`, in order around the cut face (so consecutive ones share a
/// block face).
fn cut_face_order(direction: usize) -> [usize; 4] {
    let first = direction * 4;
    // Edges of one direction in HEX_EDGE_CORNERS order run around the block: 0-1, 3-2,
    // 7-6, 4-5 for x1, and likewise for x2 and x3.
    [first, first + 1, first + 2, first + 3]
}

/// The ring of a cut of the edge from `start` to `end` at `fraction` of its length (see the
/// module text).
///
/// # Errors
/// A fraction too near an end, an edge in no block, or a ring that meets itself differently.
pub fn plan_subdivision(
    model: &BlockMeshModel,
    start: VertexId,
    end: VertexId,
    fraction: f64,
) -> Result<SubdivisionPlan, Message<ReportId>> {
    if !(MIN_CUT_FRACTION..=1.0 - MIN_CUT_FRACTION).contains(&fraction) {
        return Err(Message::new(report::subdivide::CUT_OUTSIDE_EDGE));
    }
    let mut edges: BTreeMap<(VertexId, VertexId), f64> = BTreeMap::new();
    let mut blocks: BTreeMap<BlockId, BlockCut> = BTreeMap::new();
    let mut queue = vec![(start, end, fraction)];
    while let Some((u, v, t)) = queue.pop() {
        let key = pair(u, v);
        let t_key = if u <= v { t } else { 1.0 - t };
        if let Some(existing) = edges.get(&key) {
            if u != v && (existing - t_key).abs() > SAME_FRACTION {
                return Err(Message::new(report::subdivide::RING_MEETS_EDGE_TWICE));
            }
            continue;
        }
        edges.insert(key, t_key);
        if u == v {
            continue;
        }
        for (id, block) in model.iter_blocks() {
            let Some((edge, t_block)) =
                HEX_EDGE_CORNERS.iter().enumerate().find_map(|(e, [a, b])| {
                    let (x, y) = (block.vertices[*a], block.vertices[*b]);
                    if (x, y) == (u, v) {
                        Some((e, t))
                    } else if (x, y) == (v, u) {
                        Some((e, 1.0 - t))
                    } else {
                        None
                    }
                })
            else {
                continue;
            };
            let direction = edge / 4;
            if let Some(cut) = blocks.get(&id) {
                if cut.direction != direction {
                    return Err(Message::new(report::subdivide::RING_CUTS_TWO_DIRECTIONS));
                }
                if (cut.fraction - t_block).abs() > SAME_FRACTION {
                    return Err(Message::new(report::subdivide::RING_MEETS_BLOCK_TWICE));
                }
                continue;
            }
            blocks.insert(
                id,
                BlockCut {
                    block: id,
                    direction,
                    fraction: t_block,
                    reached_edge: edge,
                },
            );
            for [a, b] in &HEX_EDGE_CORNERS[direction * 4..direction * 4 + 4] {
                queue.push((block.vertices[*a], block.vertices[*b], t_block));
            }
        }
    }
    if blocks.is_empty() {
        return Err(Message::new(report::subdivide::EDGE_IN_NO_BLOCK));
    }
    let edges = edges
        .into_iter()
        .map(|(ends, fraction)| {
            let at = if ends.0 == ends.1 {
                model
                    .vertex(ends.0)
                    .map_or(DVec3::ZERO, |v| v.world_position)
            } else {
                point_on_edge(model, ends.0, ends.1, fraction).unwrap_or_default()
            };
            EdgeCut { ends, fraction, at }
        })
        .collect();
    Ok(SubdivisionPlan {
        edges,
        blocks: blocks.into_values().collect(),
    })
}

/// How the cells of an edge graded `entry` with `n` cells share out at `fraction`: the cells
/// before and after the cut, and the grading of each part.
fn split_cells(entry: &GradingEntry, n: u32, fraction: f64) -> (u32, u32) {
    if n <= 1 {
        return (1, 1);
    }
    let sizes = entry.cell_sizes(1.0, n);
    let mut boundary = 0.0;
    let mut best = (1, f64::INFINITY);
    for (i, size) in sizes.iter().enumerate().take(sizes.len() - 1) {
        boundary += size;
        // Halfway between two the first counts, whatever the last digits say.
        let distance = (boundary - fraction).abs();
        if distance < best.1 - SAME_FRACTION {
            best = (i as u32 + 1, distance);
        }
    }
    (best.0, n - best.0)
}

/// The grading of the two parts of an edge graded `entry` with `n` cells, cut after `n1`
/// cells: each part's ratio of its last to its first cell (uniform for one cell).
fn split_grading(entry: &GradingEntry, n: u32, n1: u32) -> (GradingEntry, GradingEntry) {
    if n <= 1 {
        return (GradingEntry::Single(1.0), GradingEntry::Single(1.0));
    }
    let sizes = entry.cell_sizes(1.0, n);
    let ratio = |cells: &[f64]| match (cells.first(), cells.last()) {
        (Some(first), Some(last)) if *first > 0.0 => {
            let r = last / first;
            if (r - 1.0).abs() < 1e-9 { 1.0 } else { r }
        }
        _ => 1.0,
    };
    let n1 = n1 as usize;
    (
        GradingEntry::Single(ratio(&sizes[..n1])),
        GradingEntry::Single(ratio(&sizes[n1..])),
    )
}

/// The two blocks a cut block becomes, its corners on the cut taken from `cut_point`.
fn split_block(
    block: &Block,
    cut: &BlockCut,
    cut_point: &dyn Fn(VertexId, VertexId) -> VertexId,
) -> [Block; 2] {
    let d = cut.direction;
    let entries = block.grading.edge_entries();
    let n = block.cells[d];
    let (n1, n2) = split_cells(&entries[cut.reached_edge], n, cut.fraction);
    let pairs: Vec<[usize; 2]> = (d * 4..d * 4 + 4).map(|e| HEX_EDGE_CORNERS[e]).collect();
    let is_high = |corner: usize| pairs.iter().any(|[_, high]| *high == corner);
    let low_of = |corner: usize| {
        pairs
            .iter()
            .find(|[_, high]| *high == corner)
            .map_or(corner, |[low, _]| *low)
    };
    let edge_index = |a: usize, b: usize| {
        HEX_EDGE_CORNERS
            .iter()
            .position(|[x, y]| (*x, *y) == (a, b) || (*x, *y) == (b, a))
            .expect("two corners of one hex face edge")
    };
    let mut lower = block.clone();
    let mut upper = block.clone();
    upper.name = None;
    for [low, high] in &pairs {
        let m = cut_point(block.vertices[*low], block.vertices[*high]);
        lower.vertices[*high] = m;
        upper.vertices[*low] = m;
    }
    lower.cells[d] = n1;
    upper.cells[d] = n2;
    let lower_entries: [GradingEntry; 12] = std::array::from_fn(|e| {
        let [a, b] = HEX_EDGE_CORNERS[e];
        if e / 4 == d {
            split_grading(&entries[e], n, n1).0
        } else if is_high(a) && is_high(b) {
            entries[edge_index(low_of(a), low_of(b))].clone()
        } else {
            entries[e].clone()
        }
    });
    let upper_entries: [GradingEntry; 12] = std::array::from_fn(|e| {
        if e / 4 == d {
            split_grading(&entries[e], n, n1).1
        } else {
            entries[e].clone()
        }
    });
    lower.grading = Grading::from_edge_entries(lower_entries);
    upper.grading = Grading::from_edge_entries(upper_entries);
    [lower, upper]
}

/// The two halves of a face loop whose sides `cut_side` cuts (it returns the cut point of a
/// side, if cut). `None` unless exactly two sides are cut.
fn split_loop(
    loop_ids: &[VertexId],
    cut_side: &dyn Fn(VertexId, VertexId) -> Option<VertexId>,
) -> Option<[Vec<VertexId>; 2]> {
    let n = loop_ids.len();
    let mut full: Vec<(VertexId, bool)> = Vec::new();
    for i in 0..n {
        let (a, b) = (loop_ids[i], loop_ids[(i + 1) % n]);
        full.push((a, false));
        if a != b
            && let Some(m) = cut_side(a, b)
        {
            full.push((m, true));
        }
    }
    let cuts: Vec<usize> = full
        .iter()
        .enumerate()
        .filter(|(_, (_, is_cut))| *is_cut)
        .map(|(i, _)| i)
        .collect();
    let [i, j] = cuts.as_slice() else {
        return None;
    };
    let first: Vec<VertexId> = full[*i..=*j].iter().map(|(v, _)| *v).collect();
    let second: Vec<VertexId> = full[*j..]
        .iter()
        .chain(full[..=*i].iter())
        .map(|(v, _)| *v)
        .collect();
    let tidy = |mut l: Vec<VertexId>| {
        l.dedup();
        if l.len() > 1 && l.first() == l.last() {
            l.pop();
        }
        l
    };
    Some([tidy(first), tidy(second)])
}

/// What a subdivision does.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Subdivision {
    /// The commands, as one undo step.
    pub commands: Vec<ModelCommand>,
    /// The new points on the ring(s).
    pub new_points: Vec<VertexId>,
    /// The same with the ends of the edge each one cuts.
    pub origins: Vec<NewPoint>,
    /// How many blocks were cut (each into two).
    pub n_blocks: usize,
}

/// The commands that cut the edge from `start` to `end` at `fraction` of its length, with
/// the ring it makes (see the module text).
///
/// # Errors
/// As [`plan_subdivision`], or a face the ring crosses on one side only.
pub fn commands_to_subdivide(
    model: &BlockMeshModel,
    start: VertexId,
    end: VertexId,
    fraction: f64,
) -> Result<Subdivision, Message<ReportId>> {
    let plan = plan_subdivision(model, start, end, fraction)?;
    commands_for_plan(model, &plan)
}

/// The commands that carry out a cut `plan` (from [`plan_subdivision`], or a split's plane):
/// the cut points, the blocks two for one, the crossed faces in halves.
///
/// # Errors
/// A face the ring crosses on one side only, or a command that cannot run.
pub fn commands_for_plan(
    model: &BlockMeshModel,
    plan: &SubdivisionPlan,
) -> Result<Subdivision, Message<ReportId>> {
    let mut cutting = Cutting {
        model,
        plan,
        scratch: model.clone(),
        done: Subdivision {
            n_blocks: plan.blocks.len(),
            ..Subdivision::default()
        },
        cut_of: BTreeMap::new(),
    };
    let mut batch = cutting.new_points();
    let halves = cutting.take_apart(&mut batch)?;
    cutting.cut_lines(&mut batch);
    cutting.run(batch)?;
    let patch_faces = cutting.add_halves(&halves)?;
    cutting.add_blocks()?;
    let back = commands_to_grow_patches(&cutting.scratch, patch_faces);
    cutting.run(back)?;
    Ok(cutting.done)
}

/// The commands that add faces to patches, by the patches' names.
fn commands_to_grow_patches(
    model: &BlockMeshModel,
    patch_faces: BTreeMap<String, Vec<FaceId>>,
) -> Vec<ModelCommand> {
    let mut commands = Vec::new();
    for (name, faces) in patch_faces {
        if let Some(patch) = model.patch(&name) {
            let mut grown = patch.clone();
            grown.faces.extend(faces);
            commands.push(ModelCommand::set_patch(grown));
        }
    }
    commands
}

/// The commands that take `going` out of their patches.
fn commands_to_shrink_patches(
    model: &BlockMeshModel,
    going: &BTreeSet<FaceId>,
) -> Vec<ModelCommand> {
    let mut commands = Vec::new();
    for patch in model.iter_patches() {
        if patch.faces.iter().any(|f| going.contains(f)) {
            let mut kept = patch.clone();
            kept.faces.retain(|f| !going.contains(f));
            commands.push(ModelCommand::set_patch(kept));
        }
    }
    commands
}

/// The name of the patch a face is in.
fn patch_name_of(model: &BlockMeshModel, face: FaceId) -> Option<String> {
    (model.iter_patches())
        .find(|p| p.faces.contains(&face))
        .map(|p| p.name.clone())
}

/// A face the ring crosses: its two parts, its kind and its patch.
struct Halves {
    parts: [Vec<VertexId>; 2],
    kind: FaceKind,
    patch: Option<String>,
}

/// A cut being carried out.
struct Cutting<'a> {
    /// The model before the cut.
    model: &'a BlockMeshModel,
    plan: &'a SubdivisionPlan,
    /// The model with what is done so far.
    scratch: BlockMeshModel,
    done: Subdivision,
    /// The cut point of each cut edge.
    cut_of: BTreeMap<(VertexId, VertexId), VertexId>,
}

impl Cutting<'_> {
    /// Applies `batch` and adds it to what is done.
    fn run(&mut self, batch: Vec<ModelCommand>) -> Result<(), Message<ReportId>> {
        apply_to_scratch(&mut self.scratch, &batch)?;
        self.done.commands.extend(batch);
        Ok(())
    }

    /// The point where the edge from `a` to `b` is cut.
    fn cut_point(&self, a: VertexId, b: VertexId) -> Option<VertexId> {
        self.cut_of.get(&pair(a, b)).copied()
    }

    /// The commands that add the cut points. An edge without a length is cut at its point.
    fn new_points(&mut self) -> Vec<ModelCommand> {
        let mut batch = Vec::new();
        for cut in &self.plan.edges {
            let (a, b) = cut.ends;
            if a == b {
                self.cut_of.insert(cut.ends, a);
                continue;
            }
            let id = self.scratch.allocate_vertex_id();
            let line = (self.model.find_line_between(a, b)).and_then(|l| self.model.line(l));
            let projection_geometry = match line.map(|l| &l.shape) {
                Some(LineShape::Project(names)) => names.clone(),
                _ => Vec::new(),
            };
            batch.push(ModelCommand::add_vertex(
                id,
                Vertex {
                    world_position: cut.at,
                    name: None,
                    projection_geometry,
                    is_anchored: false,
                },
            ));
            self.cut_of.insert(cut.ends, id);
            self.done.new_points.push(id);
            self.done.origins.push(NewPoint {
                id,
                from: vec![a.min(b), a.max(b)],
                index: 0,
            });
        }
        batch
    }

    /// Adds to `batch` the removal of the cut blocks and of the faces the ring crosses (out
    /// of their patches first). Returns the halves of those faces.
    fn take_apart(&self, batch: &mut Vec<ModelCommand>) -> Result<Vec<Halves>, Message<ReportId>> {
        batch.extend(
            (self.plan.blocks.iter()).map(|cut| ModelCommand::RemoveBlock { id: cut.block }),
        );
        let is_crossed = |face: &Face| {
            let (points, n) = (&face.vertices, face.vertices.len());
            (0..n).any(|i| {
                let (a, b) = (points[i], points[(i + 1) % n]);
                a != b && self.cut_point(a, b).is_some()
            })
        };
        let crossed: Vec<(FaceId, &Face)> = (self.model.iter_faces())
            .filter(|(_, face)| is_crossed(face))
            .collect();
        let going = crossed.iter().map(|(id, _)| *id).collect();
        batch.extend(commands_to_shrink_patches(self.model, &going));
        let mut halves = Vec::new();
        for (id, face) in crossed {
            let parts = split_loop(&face.vertices, &|a, b| self.cut_point(a, b))
                .ok_or_else(|| Message::new(report::subdivide::FACE_CROSSED_ONE_SIDE))?;
            halves.push(Halves {
                parts,
                kind: face.kind.clone(),
                patch: patch_name_of(self.model, id),
            });
            batch.push(ModelCommand::RemoveFace { id });
        }
        Ok(halves)
    }

    /// Adds to `batch` the cut edges, each as two lines on its curve.
    fn cut_lines(&mut self, batch: &mut Vec<ModelCommand>) {
        for cut in &self.plan.edges {
            let (a, b) = cut.ends;
            let (Some(line_id), Some(middle)) =
                (self.model.find_line_between(a, b), self.cut_point(a, b))
            else {
                continue;
            };
            let (Some(line), true) = (self.model.line(line_id), a != b) else {
                continue;
            };
            let ends = [line.start, line.end].map(|v| self.model.vertex(v));
            let [Some(from), Some(to)] = ends.map(|v| v.map(|v| v.world_position)) else {
                continue;
            };
            let t = if line.start == a {
                cut.fraction
            } else {
                1.0 - cut.fraction
            };
            let (first, second) = split_shape(&line.shape, from, to, t);
            batch.push(ModelCommand::RemoveLine { id: line_id });
            for (start, end, shape) in [(line.start, middle, first), (middle, line.end, second)] {
                let id = self.scratch.allocate_line_id();
                batch.push(ModelCommand::add_line(id, Line { start, end, shape }));
            }
        }
    }

    /// Adds the halves of the crossed faces, each of its face's kind. Returns the new faces
    /// by the patches they belong in.
    fn add_halves(
        &mut self,
        halves: &[Halves],
    ) -> Result<BTreeMap<String, Vec<FaceId>>, Message<ReportId>> {
        let mut patch_faces: BTreeMap<String, Vec<FaceId>> = BTreeMap::new();
        for Halves { parts, kind, patch } in halves {
            for part in parts.iter().filter(|part| part.len() > 2) {
                let added = commands_to_add_closed_face(&mut self.scratch, part, kind.clone());
                self.run(added)?;
                if let (Some(name), Some(face)) = (patch, self.scratch.find_face_by_loop(part)) {
                    patch_faces.entry(name.clone()).or_default().push(face);
                }
            }
        }
        Ok(patch_faces)
    }

    /// Adds two blocks for each cut one. New edges across a block whose edges on both sides
    /// are arcs become arcs.
    fn add_blocks(&mut self) -> Result<(), Message<ReportId>> {
        let mut arcs = Vec::new();
        for cut in &self.plan.blocks {
            let Some(block) = self.model.block(cut.block) else {
                return Err(Message::new(report::subdivide::BLOCK_GONE));
            };
            let (parts, across) = {
                let point = |a: VertexId, b: VertexId| self.cut_point(a, b).unwrap_or(a);
                (
                    split_block(block, cut, &point),
                    arcs_across(self.model, block, cut, &point),
                )
            };
            for part in parts {
                let added = commands_to_add_closed_block(&mut self.scratch, part);
                self.run(added)?;
            }
            arcs.extend(across);
        }
        for (a, b, middle) in arcs {
            if let Some(id) = self.scratch.find_line_between(a, b)
                && let Some(line) = self.scratch.line(id)
                && line.shape == LineShape::Straight
            {
                let arc = Line {
                    shape: LineShape::ArcThroughPoint(middle),
                    ..line.clone()
                };
                self.run(vec![ModelCommand::set_line(id, arc)])?;
            }
        }
        Ok(())
    }
}

/// The edges across a cut block that become arcs: where the block's edges on both sides of
/// the cut (low and high in its direction) are arcs, the new edge between their cut points
/// goes through the point between their middles. Returns the ends and that point.
fn arcs_across(
    model: &BlockMeshModel,
    block: &Block,
    cut: &BlockCut,
    cut_point: &dyn Fn(VertexId, VertexId) -> VertexId,
) -> Vec<(VertexId, VertexId, DVec3)> {
    let d = cut.direction;
    let pairs: Vec<[usize; 2]> = (d * 4..d * 4 + 4).map(|e| HEX_EDGE_CORNERS[e]).collect();
    let mut arcs = Vec::new();
    for i in 0..4 {
        for j in i + 1..4 {
            let ([low_i, high_i], [low_j, high_j]) = (pairs[i], pairs[j]);
            let is_edge = HEX_EDGE_CORNERS
                .iter()
                .any(|[x, y]| (*x, *y) == (low_i, low_j) || (*x, *y) == (low_j, low_i));
            if !is_edge {
                continue;
            }
            let middle = |a: usize, b: usize| {
                let (u, v) = (block.vertices[a], block.vertices[b]);
                let line = model.find_line_between(u, v).and_then(|l| model.line(l))?;
                if !matches!(
                    line.shape,
                    LineShape::ArcThroughPoint(_) | LineShape::ArcAngleAxis { .. }
                ) {
                    return None;
                }
                point_on_edge(model, u, v, 0.5)
            };
            if let (Some(low), Some(high)) = (middle(low_i, low_j), middle(high_i, high_j)) {
                let a = cut_point(block.vertices[low_i], block.vertices[high_i]);
                let b = cut_point(block.vertices[low_j], block.vertices[high_j]);
                if a != b {
                    arcs.push((a, b, low.lerp(high, cut.fraction)));
                }
            }
        }
    }
    arcs
}

/// The commands that cut the edge from `start` to `end` `cuts` times, evenly.
///
/// # Errors
/// As [`commands_to_subdivide`].
pub fn commands_to_subdivide_evenly(
    model: &BlockMeshModel,
    start: VertexId,
    end: VertexId,
    cuts: u32,
) -> Result<Subdivision, Message<ReportId>> {
    let mut scratch = model.clone();
    let mut total = Subdivision::default();
    let mut far_end = end;
    for k in (1..=cuts.max(1)).rev() {
        let fraction = f64::from(k) / f64::from(k + 1);
        let step = commands_to_subdivide(&scratch, start, far_end, fraction)?;
        apply_to_scratch(&mut scratch, &step.commands)?;
        let new_on_edge = step
            .new_points
            .iter()
            .copied()
            .find(|p| scratch.find_line_between(start, *p).is_some())
            .ok_or(Message::new(report::subdivide::CUT_POINT_MISSING))?;
        far_end = new_on_edge;
        total.commands.extend(step.commands);
        total.new_points.extend(step.new_points);
        total.origins.extend(step.origins);
        total.n_blocks = total.n_blocks.max(step.n_blocks);
    }
    Ok(total)
}

#[cfg(test)]
mod tests {
    use super::*;

    use crate::test_support::model_of;

    fn apply(model: &mut BlockMeshModel, commands: &[ModelCommand]) {
        apply_to_scratch(model, commands).unwrap();
    }

    /// Asserts the check finds no error in `model` (what blockMesh would fail on).
    fn assert_sound(model: &BlockMeshModel) {
        let problems: Vec<String> = crate::project::check_reports(model)
            .into_iter()
            .filter(|r| r.severity == diagnostics::Severity::Error)
            .map(|r| r.message.to_string())
            .collect();
        assert!(problems.is_empty(), "{problems:#?}");
    }

    fn id_at(model: &BlockMeshModel, at: DVec3) -> VertexId {
        model
            .iter_vertices()
            .find(|(_, v)| v.world_position.distance(at) < 1e-12)
            .map(|(id, _)| id)
            .unwrap()
    }

    /// Two boxes side by side in x, each 1 × 1 × 1, 10 cells in x graded 4, in patches.
    const TWO_BOXES: &str =
        "vertices ((0 0 0) (1 0 0) (1 1 0) (0 1 0) (0 0 1) (1 0 1) (1 1 1) (0 1 1)
        (2 0 0) (2 1 0) (2 0 1) (2 1 1));
        blocks (hex (0 1 2 3 4 5 6 7) (10 4 4) simpleGrading (4 1 1)
                hex (1 8 9 2 5 10 11 6) (10 4 4) simpleGrading (4 1 1));
        boundary (bottom { type wall; faces ((0 3 2 1) (1 2 9 8)); }
                  inlet { type patch; faces ((0 4 7 3)); });";

    #[test]
    fn a_cut_runs_across_the_neighbours_that_share_its_edges() {
        let mut model = model_of(TWO_BOXES);
        // Cut an edge in y: both boxes share the face at x = 1, which holds y edges.
        let a = id_at(&model, DVec3::new(1.0, 0.0, 0.0));
        let b = id_at(&model, DVec3::new(1.0, 1.0, 0.0));
        let plan = plan_subdivision(&model, a, b, 0.25).unwrap();
        assert_eq!(plan.blocks.len(), 2, "the ring runs through both");
        assert!(plan.blocks.iter().all(|c| c.direction == 1));
        assert_eq!(plan.edges.len(), 6, "the six y edges");
        let subdivision = commands_to_subdivide(&model, a, b, 0.25).unwrap();
        apply(&mut model, &subdivision.commands);
        assert_eq!(model.iter_blocks().count(), 4);
        assert_eq!(model.iter_vertices().count(), 18);
        let counts: Vec<u32> = model.iter_blocks().map(|(_, b)| b.cells[1]).collect();
        assert!(counts.contains(&1) && counts.contains(&3), "{counts:?}");
        let bottom = model.patch("bottom").unwrap();
        assert_eq!(
            bottom.faces.len(),
            4,
            "both bottom faces are crossed, in halves"
        );
        let inlet = model.patch("inlet").unwrap();
        assert_eq!(inlet.faces.len(), 2, "the inlet is split in two halves");
        let internal = model
            .iter_faces()
            .filter(|(id, _)| model.is_face_internal(*id))
            .count();
        assert_eq!(internal, 4, "between the four blocks");
        assert_sound(&model);
    }

    #[test]
    fn grading_is_split_so_the_cells_at_the_cut_keep_their_size() {
        let mut model = model_of(TWO_BOXES);
        let a = id_at(&model, DVec3::new(0.0, 0.0, 0.0));
        let b = id_at(&model, DVec3::new(1.0, 0.0, 0.0));
        let before = GradingEntry::Single(4.0).cell_sizes(1.0, 10);
        let subdivision = commands_to_subdivide(&model, a, b, 0.5).unwrap();
        assert_eq!(subdivision.n_blocks, 1, "an x edge: only the first box");
        apply(&mut model, &subdivision.commands);
        let parts: Vec<Block> = model
            .iter_blocks()
            .map(|(_, b)| b.clone())
            .filter(|b| {
                b.vertices.contains(&a)
                    || b.vertices
                        .iter()
                        .any(|v| subdivision.new_points.contains(v))
            })
            .filter(|b| {
                !b.vertices
                    .contains(&id_at(&model, DVec3::new(2.0, 0.0, 0.0)))
            })
            .collect();
        assert_eq!(parts.len(), 2);
        let total: u32 = parts.iter().map(|b| b.cells[0]).sum();
        assert_eq!(total, 10);
        let lower = parts.iter().find(|b| b.vertices.contains(&a)).unwrap();
        let n1 = lower.cells[0];
        let sizes = lower.grading.entry_for_edge(0).cell_sizes(1.0, n1);
        let ratio = sizes[n1 as usize - 1] / sizes[0];
        let expected = before[n1 as usize - 1] / before[0];
        assert!((ratio - expected).abs() < 1e-9, "{ratio} vs {expected}");
        assert!(
            commands_to_subdivide(&model, a, id_at(&model, DVec3::new(0.0, 1.0, 0.0)), 0.0)
                .is_err(),
            "a cut at an end is refused"
        );
    }

    #[test]
    fn an_arc_is_cut_on_its_curve_into_two_arcs() {
        let mut model = model_of(
            "vertices ((0 0 0) (1 0 0) (1 1 0) (0 1 0) (0 0 1) (1 0 1) (1 1 1) (0 1 1));
             edges (arc 0 1 (0.5 -0.3 0) arc 4 5 (0.5 -0.3 1));
             blocks (hex (0 1 2 3 4 5 6 7) (4 4 4) simpleGrading (1 1 1));",
        );
        let a = id_at(&model, DVec3::ZERO);
        let b = id_at(&model, DVec3::X);
        let subdivision = commands_to_subdivide(&model, a, b, 0.5).unwrap();
        apply(&mut model, &subdivision.commands);
        let arcs = model
            .iter_lines()
            .filter(|(_, l)| matches!(l.shape, LineShape::ArcThroughPoint(_)))
            .count();
        assert_eq!(arcs, 4, "two arcs from each cut arc");
        let m = model
            .vertex(subdivision.new_points[0])
            .unwrap()
            .world_position;
        assert!(m.y < -0.25, "the cut point lies on the curve: {m}");
        let across = model
            .iter_lines()
            .filter(|(_, l)| {
                subdivision.new_points.contains(&l.start) && subdivision.new_points.contains(&l.end)
            })
            .count();
        assert_eq!(across, 4, "the cut face's edges");
        assert_sound(&model);
    }

    #[test]
    fn even_cuts_and_undo_and_join_back() {
        let model = model_of(TWO_BOXES);
        let a = id_at(&model, DVec3::new(0.0, 0.0, 0.0));
        let b = id_at(&model, DVec3::new(0.0, 0.0, 1.0));
        let mut cut = model.clone();
        let three = commands_to_subdivide_evenly(&model, a, b, 3).unwrap();
        apply(&mut cut, &three.commands);
        assert_eq!(
            cut.iter_blocks().count(),
            8,
            "z edge: both boxes, four layers"
        );
        let zs: BTreeSet<i64> = cut
            .iter_vertices()
            .map(|(_, v)| (v.world_position.z * 1000.0).round() as i64)
            .collect();
        assert_eq!(
            zs.into_iter().collect::<Vec<_>>(),
            vec![0, 250, 500, 750, 1000]
        );

        let mut history = mesh_model::History::default();
        let mut undone = model.clone();
        let one = commands_to_subdivide(&model, a, b, 0.5).unwrap();
        history
            .execute(&mut undone, "cut", one.commands.clone())
            .unwrap();
        history.undo(&mut undone).expect("a step to undo");
        assert_eq!(undone.iter_blocks().count(), 2);

        // Join the two boxes back into one.
        let mut joined = model.clone();
        let ids: Vec<BlockId> = joined.iter_blocks().map(|(id, _)| id).collect();
        let joining = commands_to_join_blocks(&joined, ids[0], ids[1]).unwrap();
        apply(&mut joined, &joining.commands);
        assert_eq!(joined.iter_blocks().count(), 1);
        let block = joined.iter_blocks().next().unwrap().1;
        assert_eq!(block.cells, [20, 4, 4]);
        assert_eq!(joined.iter_vertices().count(), 8);
        assert!(matches!(block.grading.entry_for_edge(0), GradingEntry::Multi(s) if s.len() == 2));
        assert_eq!(
            joined.patch("bottom").unwrap().faces.len(),
            1,
            "the bottom halves join"
        );
        assert_eq!(joined.patch("inlet").unwrap().faces.len(), 1);
        assert_sound(&joined);
    }

    #[test]
    fn a_ring_around_an_axis_closes_on_itself() {
        use crate::editing::replicate::{
            ReplicaSource, Replication, commands_to_replicate, full_circle_angle,
        };
        let mut model = model_of(
            "vertices ((0 0 0) (1 0 0) (1 1 0) (0 1 0) (0 0 1) (1 0 1) (1 1 1) (0 1 1));
             blocks (hex (0 1 2 3 4 5 6 7) (3 3 4) simpleGrading (1 1 1));",
        );
        let points = model.iter_vertices().map(|(id, _)| id).collect();
        let ring = commands_to_replicate(
            &model,
            &ReplicaSource::of(&model, &points),
            &Replication::Polar {
                point: DVec3::ZERO,
                direction: DVec3::Z,
                angle: full_circle_angle(3),
                copies: 3,
            },
            1e-9,
        )
        .unwrap();
        apply(&mut model, &ring.commands);
        assert_eq!(model.iter_blocks().count(), 4);
        let a = id_at(&model, DVec3::ZERO);
        let b = id_at(&model, DVec3::Z);
        let plan = plan_subdivision(&model, a, b, 0.5).unwrap();
        assert_eq!(plan.blocks.len(), 4, "all four around the axis");
        let cut = commands_to_subdivide(&model, a, b, 0.5).unwrap();
        apply(&mut model, &cut.commands);
        assert_eq!(model.iter_blocks().count(), 8);
        assert_eq!(cut.new_points.len(), 9, "the axis and eight around it");
        assert_sound(&model);
    }

    #[test]
    fn a_join_follows_the_cut_through_the_blocks_beside() {
        let mut model = model_of(TWO_BOXES);
        let a = id_at(&model, DVec3::new(1.0, 0.0, 0.0));
        let b = id_at(&model, DVec3::new(1.0, 1.0, 0.0));
        let cut = commands_to_subdivide(&model, a, b, 0.5).unwrap();
        apply(&mut model, &cut.commands);
        let low: Vec<BlockId> = model
            .iter_blocks()
            .filter(|(_, blk)| blk.vertices.contains(&a))
            .map(|(id, _)| id)
            .collect();
        assert_eq!(low.len(), 2);
        let ids: Vec<BlockId> = model.iter_blocks().map(|(id, _)| id).collect();
        let upper_of_first = ids
            .iter()
            .copied()
            .find(|id| {
                !low.contains(id)
                    && model.block(*id).unwrap().vertices.iter().any(|v| {
                        model.block(low[0]).unwrap().vertices.contains(v)
                            && !model.block(low[1]).unwrap().vertices.contains(v)
                    })
            })
            .unwrap();
        // The lower and upper half of one box share a face whose points the other box's
        // halves use too: the cut runs on through them, so both boxes are joined back.
        let joining = commands_to_join_blocks(&model, low[0], upper_of_first).unwrap();
        assert_eq!(joining.blocks.len(), 2, "both pairs across the cut");
        apply(&mut model, &joining.commands);
        assert_eq!(model.iter_blocks().count(), 2);
        assert_eq!(
            model.iter_vertices().count(),
            12,
            "the cut's points are gone"
        );
        assert_sound(&model);
    }
    #[test]
    fn joining_keeps_the_grading_whichever_block_is_named_first() {
        // From the low end to the high one: 4 along the first box, 4 along the second.
        let model = model_of(TWO_BOXES);
        let ids: Vec<BlockId> = model.iter_blocks().map(|(id, _)| id).collect();
        for (first, second) in [(ids[0], ids[1]), (ids[1], ids[0])] {
            let mut joined = model.clone();
            let joining = commands_to_join_blocks(&joined, first, second).unwrap();
            apply(&mut joined, &joining.commands);
            let (_, block) = joined.iter_blocks().next().unwrap();
            let [low, high] = [0, 1].map(|c| joined.vertex(block.vertices[c]).unwrap());
            assert!(low.world_position.x < high.world_position.x);
            for e in 0..4 {
                let GradingEntry::Multi(segments) = block.grading.entry_for_edge(e) else {
                    panic!("two segments along x");
                };
                let ratios: Vec<f64> = segments.iter().map(|s| s.expansion).collect();
                assert_eq!(ratios, [4.0, 4.0], "edge {e}, {first:?} first");
            }
        }
    }
}
