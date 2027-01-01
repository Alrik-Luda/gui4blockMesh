//! Split: cuts the model along a plane into two sides that touch
//! but do not share points, so the faces between them form a coincident patch pair for an
//! interface. The pair is coupled as asked ([`PairKind`]): a `cyclic` (for
//! jump conditions such as a fan), `mappedWall`s (a baffle whose walls exchange values),
//! plain walls, or left uncoupled (`patch`, for createNonConformalCouples after blockMesh).
//!
//! Every block the plane crosses is cut as Subdivide cuts it ([`super::subdivide`]), the
//! cut lying on the plane: the plane must cross exactly the four edges of one direction of
//! the block, so both parts stay hexes; a block it crosses otherwise is refused (and named,
//! so the GUI can show it). Then the model is unzipped along the plane: every point on the
//! plane that blocks on both sides use gets a twin for the blocks on the far side (the side
//! the normal points to), with the far side's edges on the plane copied and its faces
//! rebuilt on the twins. The faces on the plane between the sides go into `<name>_a` (the
//! near side's) and their twins into `<name>_b`. Points that lie on each other afterwards
//! must stay apart, so the GUI offers Split only while merging coincident points is off.

use crate::editing::edges::edge_grading;
use std::collections::{BTreeMap, BTreeSet};

use glam::DVec3;
use mesh_model::compose::commands_to_add_closed_block;
use mesh_model::{
    Block, BlockId, BlockMeshModel, CoupleTransform, FaceId, Grading, GradingEntry,
    HEX_EDGE_CORNERS, Line, ModelCommand, NonConformalCouple, Patch, Vertex, VertexId,
    hex_face_loops,
};

use super::curve_cuts::point_on_edge;
use super::patches::PairKind;
use super::subdivide::{
    BlockCut, EdgeCut, SubdivisionPlan, commands_for_plan, edge_samples, length_shares,
    pair as edge_key,
};
use super::{NewPoint, apply_to_scratch, free_patch_name};
use crate::selection::element_key;
use text_src::{Message, ReportId, report};

/// Why a split cannot be made, with the blocks to show.
#[derive(Clone, Debug, PartialEq)]
pub struct SplitProblem {
    /// In words.
    pub message: Message<ReportId>,
    /// The blocks the plane crosses in a way that would not leave two hexes.
    pub blocks: Vec<BlockId>,
}

impl From<Message<ReportId>> for SplitProblem {
    fn from(message: Message<ReportId>) -> Self {
        Self {
            message,
            blocks: Vec::new(),
        }
    }
}

/// Shares of cells closer than this are the same.
const SAME_COUNT: f64 = 1e-9;
/// How often the place where a plane cuts a curve is made more exact, at most.
const MAX_REFINEMENTS: usize = 40;

/// Where the plane cuts the edge from `a` to `b`, as a fraction of its length from `a`, if it
/// crosses it strictly inside.
fn crossing(
    model: &BlockMeshModel,
    a: VertexId,
    b: VertexId,
    side: &dyn Fn(DVec3) -> f64,
) -> Option<f64> {
    let samples = edge_samples(model, a, b)?;
    let shares = length_shares(&samples);
    for (i, w) in samples.windows(2).enumerate() {
        let (d0, d1) = (side(w[0]), side(w[1]));
        if d0 == 0.0 && i == 0 || d1 == 0.0 && i + 2 == samples.len() {
            return None;
        }
        if (d0 < 0.0) != (d1 < 0.0) {
            // The samples are joined by straight lines; the curve between them bulges.
            let (mut near, mut far) = ((shares[i], d0), (shares[i + 1], d1));
            let mut t = near.0;
            for _ in 0..MAX_REFINEMENTS {
                t = near.0 + (far.0 - near.0) * near.1 / (near.1 - far.1);
                let d = side(point_on_edge(model, a, b, t)?);
                if d == 0.0 {
                    break;
                }
                *(if (d < 0.0) == (near.1 < 0.0) {
                    &mut near
                } else {
                    &mut far
                }) = (t, d);
            }
            return (t > 0.0 && t < 1.0).then_some(t);
        }
    }
    None
}

/// The cut the plane through `point` with normal `normal` makes, and the blocks it crosses
/// badly. Points closer to the plane than `tolerance` count as on it.
pub fn plan_split(
    model: &BlockMeshModel,
    point: DVec3,
    normal: DVec3,
    tolerance: f64,
) -> (SubdivisionPlan, Vec<BlockId>) {
    let normal = normal.normalize_or_zero();
    let side = |p: DVec3| {
        let d = (p - point).dot(normal);
        if d.abs() <= tolerance { 0.0 } else { d }
    };
    let mut plan = SubdivisionPlan::default();
    let mut refused = Vec::new();
    let mut edges: BTreeMap<(VertexId, VertexId), EdgeCut> = BTreeMap::new();
    for (id, block) in model.iter_blocks() {
        let distances: Vec<f64> = block
            .vertices
            .iter()
            .map(|v| model.vertex(*v).map_or(0.0, |x| side(x.world_position)))
            .collect();
        let has_near = distances.iter().any(|d| *d < 0.0);
        let has_far = distances.iter().any(|d| *d > 0.0);
        if !(has_near && has_far) {
            continue;
        }
        let clean = (0..3).find_map(|d| {
            let mut cuts = Vec::new();
            for (e, [a, b]) in HEX_EDGE_CORNERS.iter().enumerate() {
                let (u, v) = (block.vertices[*a], block.vertices[*b]);
                let crosses = (distances[*a] < 0.0 && distances[*b] > 0.0)
                    || (distances[*a] > 0.0 && distances[*b] < 0.0);
                let touches = distances[*a] == 0.0 || distances[*b] == 0.0;
                if e / 4 == d {
                    if !crosses {
                        return None;
                    }
                    cuts.push((e, u, v, crossing(model, u, v, &side)?));
                } else if crosses || (touches && u != v && distances[*a] != distances[*b]) {
                    return None;
                }
            }
            Some((d, cuts))
        });
        let Some((direction, cuts)) = clean else {
            refused.push(id);
            continue;
        };
        let (reached_edge, _, _, fraction) = cuts[0];
        for (_, u, v, t) in &cuts {
            let key = edge_key(*u, *v);
            let t_key = if *u <= *v { *t } else { 1.0 - *t };
            let at = point_on_edge(model, *u, *v, *t).unwrap_or_default();
            edges.insert(
                key,
                EdgeCut {
                    ends: key,
                    fraction: t_key,
                    at,
                },
            );
        }
        plan.blocks.push(BlockCut {
            block: id,
            direction,
            fraction,
            reached_edge,
        });
    }
    plan.edges = edges.into_values().collect();
    (plan, refused)
}

/// What a split does.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Split {
    /// The commands, as one undo step.
    pub commands: Vec<ModelCommand>,
    /// The new points: the cuts, each from the ends of its edge, and the twins on the far
    /// side, each from its point.
    pub origins: Vec<NewPoint>,
    /// Blocks cut by the plane.
    pub n_cut: usize,
    /// Faces in each patch of the pair.
    pub n_faces: usize,
    /// The names of the patch pair.
    pub patches: [String; 2],
}

/// The commands that split the model along the plane through `point` with normal `normal`
/// into a patch pair `<name>_a` / `<name>_b` of the types of `pair` (see the module text).
///
/// # Errors
/// Blocks the plane crosses badly (named), no face between the two sides, or a command that
/// cannot run.
pub fn commands_to_split(
    model: &BlockMeshModel,
    point: DVec3,
    normal: DVec3,
    name: &str,
    pair: PairKind,
    tolerance: f64,
) -> Result<Split, SplitProblem> {
    let normal = normal
        .try_normalize()
        .ok_or_else(|| SplitProblem::from(Message::new(report::split::PLANE_NEEDS_DIRECTION)))?;
    let (plan, refused) = plan_split(model, point, normal, tolerance);
    if !refused.is_empty() {
        return Err(SplitProblem {
            message: Message::new(report::split::PARTS_NOT_HEXES).with_text(
                "blocks",
                Message::new(report::count::BLOCKS).with("n", refused.len()),
            ),
            blocks: refused,
        });
    }
    let mut opening = Opening {
        scratch: model.clone(),
        commands: Vec::new(),
        origins: Vec::new(),
        twin_of: BTreeMap::new(),
    };
    if !plan.blocks.is_empty() {
        opening.cut_blocks(model, &plan)?;
    }
    let side = |p: DVec3| {
        let d = (p - point).dot(normal);
        if d.abs() <= tolerance { 0.0 } else { d }
    };
    let far_blocks = opening.twin_the_plane(side)?;
    // The faces on the plane between the sides, before anything changes.
    let scratch = &opening.scratch;
    let shared_faces: Vec<(FaceId, Vec<VertexId>)> = (scratch.iter_faces())
        .filter(|(id, face)| {
            let is_on_plane = face.vertices.iter().all(|v| opening.is_twinned(v));
            is_on_plane && scratch.is_face_internal(*id)
        })
        .map(|(id, face)| (id, face.vertices.clone()))
        .collect();
    opening.move_far_side(&far_blocks, &shared_faces)?;
    let patches = opening.pair_faces(&shared_faces, name, pair)?;
    Ok(Split {
        commands: opening.commands,
        origins: opening.origins,
        n_cut: plan.blocks.len(),
        n_faces: shared_faces.len(),
        patches,
    })
}

/// A face that goes and comes back on the twins: its corners, kind and patch.
struct MovedFace {
    id: FaceId,
    corners: Vec<VertexId>,
    kind: mesh_model::FaceKind,
    patch: Option<String>,
}

/// A split being worked out on a copy of the model: the mesh opens along the plane, where
/// every point both sides use gets a twin for the far side.
struct Opening {
    scratch: BlockMeshModel,
    commands: Vec<ModelCommand>,
    origins: Vec<NewPoint>,
    twin_of: BTreeMap<VertexId, VertexId>,
}

impl Opening {
    /// Runs `commands` on the copy and keeps them.
    fn run(&mut self, commands: Vec<ModelCommand>) -> Result<(), SplitProblem> {
        apply_to_scratch(&mut self.scratch, &commands)?;
        self.commands.extend(commands);
        Ok(())
    }

    /// True for a point on the plane that both sides use.
    fn is_twinned(&self, point: &VertexId) -> bool {
        self.twin_of.contains_key(point)
    }

    /// The twin of a point, or the point itself if it has none.
    fn twin(&self, point: VertexId) -> VertexId {
        self.twin_of.get(&point).copied().unwrap_or(point)
    }

    /// Cuts the blocks the plane goes through, and fits their parts into their surroundings.
    fn cut_blocks(
        &mut self,
        model: &BlockMeshModel,
        plan: &SubdivisionPlan,
    ) -> Result<(), SplitProblem> {
        let cut = commands_for_plan(model, plan)?;
        self.run(cut.commands)?;
        self.origins = cut.origins;
        self.run(commands_to_renest(
            model,
            &self.scratch,
            plan,
            &cut.new_points,
        ))
    }

    /// Makes a twin of every point on the plane that blocks of both sides use, with `side`
    /// telling on which side a position is (0 on the plane). Returns the blocks of the far
    /// side that touch a twinned point.
    fn twin_the_plane(
        &mut self,
        side: impl Fn(DVec3) -> f64,
    ) -> Result<Vec<(BlockId, Block)>, SplitProblem> {
        let position = |v: VertexId| {
            let vertex = self.scratch.vertex(v);
            vertex.map_or(DVec3::ZERO, |vertex| vertex.world_position)
        };
        let mut near_points: BTreeSet<VertexId> = BTreeSet::new();
        let mut far_points: BTreeSet<VertexId> = BTreeSet::new();
        let mut far_blocks: Vec<(BlockId, Block)> = Vec::new();
        for (id, block) in self.scratch.iter_blocks() {
            let middle = block.vertices.iter().map(|v| position(*v)).sum::<DVec3>() / 8.0;
            if side(middle) > 0.0 {
                far_points.extend(block.vertices);
                far_blocks.push((id, block.clone()));
            } else {
                near_points.extend(block.vertices);
            }
        }
        let twinned: Vec<VertexId> = (far_points.intersection(&near_points).copied())
            .filter(|v| side(position(*v)) == 0.0)
            .collect();
        if twinned.is_empty() {
            return Err(Message::new(report::split::NO_FACE_BETWEEN).into());
        }
        let mut twins = Vec::new();
        for point in twinned {
            let id = self.scratch.allocate_vertex_id();
            let original = self.scratch.vertex(point).expect("a point of a block");
            let twin = Vertex {
                name: None,
                ..original.clone()
            };
            twins.push(ModelCommand::add_vertex(id, twin));
            self.twin_of.insert(point, id);
            self.origins.push(NewPoint {
                id,
                from: vec![point],
                index: 0,
            });
        }
        self.run(twins)?;
        far_blocks.retain(|(_, block)| block.vertices.iter().any(|v| self.is_twinned(v)));
        Ok(far_blocks)
    }

    /// Moves `far_blocks` onto the twins: they go with those of their faces that touch the
    /// plane, their edges move or are copied, and all come back on the twins, the faces in
    /// their patches. `shared_faces` on the plane stay with the near side.
    fn move_far_side(
        &mut self,
        far_blocks: &[(BlockId, Block)],
        shared_faces: &[(FaceId, Vec<VertexId>)],
    ) -> Result<(), SplitProblem> {
        let moved_ids: BTreeSet<BlockId> = far_blocks.iter().map(|(id, _)| *id).collect();
        let moved_faces = self.faces_only_of(&moved_ids, shared_faces);
        let going: BTreeSet<FaceId> = moved_faces.iter().map(|face| face.id).collect();
        let mut batch: Vec<ModelCommand> = (moved_ids.iter())
            .map(|id| ModelCommand::RemoveBlock { id: *id })
            .collect();
        for patch in self.scratch.iter_patches() {
            if patch.faces.iter().any(|f| going.contains(f)) {
                let mut kept = patch.clone();
                kept.faces.retain(|f| !going.contains(f));
                batch.push(ModelCommand::set_patch(kept));
            }
        }
        batch.extend((going.iter()).map(|id| ModelCommand::RemoveFace { id: *id }));
        batch.extend(self.commands_for_edges(far_blocks, &moved_ids, &going));
        self.run(batch)?;
        for (_, block) in far_blocks {
            let mut moved = block.clone();
            moved.vertices = block.vertices.map(|v| self.twin(v));
            let added = commands_to_add_closed_block(&mut self.scratch, moved);
            self.run(added)?;
        }
        self.give_back_faces(moved_faces)
    }

    /// The faces that touch the plane and belong to `blocks` alone, but for `shared_faces`.
    fn faces_only_of(
        &self,
        blocks: &BTreeSet<BlockId>,
        shared_faces: &[(FaceId, Vec<VertexId>)],
    ) -> Vec<MovedFace> {
        (self.scratch.iter_faces())
            .filter(|(id, face)| {
                let users = self.scratch.find_blocks_using_face(*id);
                !shared_faces.iter().any(|(shared, _)| shared == id)
                    && face.vertices.iter().any(|v| self.is_twinned(v))
                    && !users.is_empty()
                    && users.iter().all(|block| blocks.contains(block))
            })
            .map(|(id, face)| {
                let patch = (self.scratch.iter_patches()).find(|p| p.faces.contains(&id));
                MovedFace {
                    id,
                    corners: face.vertices.clone(),
                    kind: face.kind.clone(),
                    patch: patch.map(|p| p.name.clone()),
                }
            })
            .collect()
    }

    /// The commands for the edges of `far_blocks` (with the ids `moved`) that touch the
    /// plane: those the near side or a face that stays needs are copied for the far side, the
    /// others move to the twins. `going` are the faces that go.
    fn commands_for_edges(
        &mut self,
        far_blocks: &[(BlockId, Block)],
        moved: &BTreeSet<BlockId>,
        going: &BTreeSet<FaceId>,
    ) -> Vec<ModelCommand> {
        let far_corners: BTreeSet<VertexId> =
            (far_blocks.iter()).flat_map(|(_, b)| b.vertices).collect();
        let near_corners: BTreeSet<VertexId> = (self.scratch.iter_blocks())
            .filter(|(id, _)| !moved.contains(id))
            .flat_map(|(_, b)| b.vertices)
            .collect();
        // The edges of what stays: faces, also those of no block.
        let mut kept_sides: BTreeSet<(VertexId, VertexId)> = BTreeSet::new();
        for (_, face) in (self.scratch.iter_faces()).filter(|(id, _)| !going.contains(id)) {
            let corners = &face.vertices;
            let next = corners.iter().cycle().skip(1);
            kept_sides.extend(corners.iter().zip(next).map(|(a, b)| edge_key(*a, *b)));
        }
        let (mut commands, mut copies) = (Vec::new(), Vec::new());
        for (id, line) in self.scratch.iter_lines() {
            let ends = [line.start, line.end];
            if !ends.iter().any(|v| self.is_twinned(v))
                || !ends.iter().all(|v| far_corners.contains(v))
            {
                continue;
            }
            let moved = Line {
                start: self.twin(line.start),
                end: self.twin(line.end),
                shape: line.shape.clone(),
            };
            let is_on_plane = ends.iter().all(|v| self.is_twinned(v));
            let is_near = ends.iter().all(|v| near_corners.contains(v));
            if is_on_plane && is_near || kept_sides.contains(&edge_key(line.start, line.end)) {
                copies.push(moved);
            } else {
                commands.push(ModelCommand::set_line(id, moved));
            }
        }
        for line in copies {
            let id = self.scratch.allocate_line_id();
            commands.push(ModelCommand::add_line(id, line));
        }
        commands
    }

    /// Gives the faces that came back on the twins their kind and patch again.
    fn give_back_faces(&mut self, moved_faces: Vec<MovedFace>) -> Result<(), SplitProblem> {
        let mut batch = Vec::new();
        let mut patch_faces: BTreeMap<String, Vec<FaceId>> = BTreeMap::new();
        for moved in moved_faces {
            let corners: Vec<VertexId> = moved.corners.iter().map(|v| self.twin(*v)).collect();
            let Some(id) = self.scratch.find_face_by_loop(&corners) else {
                continue;
            };
            if moved.kind != mesh_model::FaceKind::Plain
                && let Some(face) = self.scratch.face(id)
            {
                let face = mesh_model::Face {
                    vertices: face.vertices.clone(),
                    kind: moved.kind,
                };
                batch.push(ModelCommand::set_face(id, face));
            }
            if let Some(name) = moved.patch {
                patch_faces.entry(name).or_default().push(id);
            }
        }
        for (name, faces) in patch_faces {
            if let Some(patch) = self.scratch.patch(&name) {
                let mut grown = patch.clone();
                grown.faces.extend(faces);
                batch.push(ModelCommand::set_patch(grown));
            }
        }
        self.run(batch)
    }

    /// Puts `shared_faces` and their twins into a patch pair named after `name`, of the types
    /// of `pair`, coupled if it is non-conformal; the names of the patches.
    fn pair_faces(
        &mut self,
        shared_faces: &[(FaceId, Vec<VertexId>)],
        name: &str,
        pair: PairKind,
    ) -> Result<[String; 2], SplitProblem> {
        let near_name = free_patch_name(&self.scratch, &format!("{name}_a"));
        let far_name = free_patch_name(&self.scratch, &format!("{name}_b"));
        let near_faces: Vec<FaceId> = shared_faces.iter().map(|(id, _)| *id).collect();
        let far_faces: Vec<FaceId> = (shared_faces.iter())
            .filter_map(|(_, corners)| {
                let corners: Vec<VertexId> = corners.iter().map(|v| self.twin(*v)).collect();
                self.scratch.find_face_by_loop(&corners)
            })
            .collect();
        let types = pair.patch_types(&near_name, &far_name);
        let patches = [(&near_name, near_faces), (&far_name, far_faces)];
        let batch = (patches.into_iter().zip(types))
            .map(|((name, faces), patch_type)| {
                ModelCommand::add_patch(Patch {
                    name: name.clone(),
                    patch_type,
                    faces,
                    groups: Vec::new(),
                })
            })
            .collect();
        self.run(batch)?;
        let names = [near_name.clone(), far_name.clone()];
        self.run(vec![super::patches::command_to_list(&self.scratch, names)])?;
        if pair == PairKind::NonConformal {
            let mut settings = self.scratch.settings().clone();
            settings.non_conformal.couples.push(NonConformalCouple {
                name: super::patches::free_couple_name(&self.scratch, name),
                owner_patch: near_name.clone(),
                neighbour_patch: far_name.clone(),
                transform: CoupleTransform::Automatic,
            });
            self.run(vec![ModelCommand::set_settings(settings)])?;
        }
        Ok([near_name, far_name])
    }
}

/// The size of the cells of an edge graded `entry` with `n` cells at `place` (0 to 1 along
/// it), between the sizes at the middles of the cells around it.
fn cell_size_at(entry: &GradingEntry, n: u32, place: f64) -> f64 {
    let sizes = entry.cell_sizes(1.0, n.max(1));
    let mut middles = Vec::with_capacity(sizes.len());
    let mut start = 0.0;
    for size in &sizes {
        middles.push(start + size / 2.0);
        start += size;
    }
    if place <= middles[0] {
        return sizes[0];
    }
    for i in 1..sizes.len() {
        if place <= middles[i] {
            let share = (place - middles[i - 1]) / (middles[i] - middles[i - 1]);
            return sizes[i - 1] + (sizes[i] - sizes[i - 1]) * share;
        }
    }
    *sizes.last().expect("one cell or more")
}

/// How many of the `n` cells of an edge graded `entry` lie before `place` (0 to 1 along it),
/// counting a part of a cell as a part.
fn cells_before(entry: &GradingEntry, n: u32, place: f64) -> f64 {
    let mut start = 0.0;
    for (i, size) in entry.cell_sizes(1.0, n.max(1)).iter().enumerate() {
        if place <= start + size {
            return i as f64 + (place - start) / size.max(f64::MIN_POSITIVE);
        }
        start += size;
    }
    f64::from(n)
}

/// The commands that fit the cell counts and grading of the blocks a split cut
/// into their surroundings: a cut across blocks at an angle leaves each part with
/// counts and grading of its own, which neighbours sharing its cut edges need to match. For
/// each part, along its cut direction, its share of the original cells is worked out from
/// its four edges; parts that share an edge across the cut get one count, the mean of
/// theirs (at least one); and each part edge gets the ratio of the original cell sizes at
/// its two ends, so the cells still grow as they did and an edge shared by several blocks
/// gets the same grading from each. `before` is the model before the cut, `cut` after it,
/// `new_points` the cut points in the order of the plan's edges.
fn commands_to_renest(
    before: &BlockMeshModel,
    cut: &BlockMeshModel,
    plan: &SubdivisionPlan,
    new_points: &[VertexId],
) -> Vec<ModelCommand> {
    let cuts: BTreeMap<VertexId, &EdgeCut> = plan
        .edges
        .iter()
        .filter(|e| e.ends.0 != e.ends.1)
        .zip(new_points)
        .map(|(e, m)| (*m, e))
        .collect();
    let parts: Vec<CutPart> = (cut.iter_blocks())
        .filter_map(|(id, block)| CutPart::of(id, block, before, &cuts))
        .collect();
    let groups = groups_sharing_edges(&parts);
    let mut sums: BTreeMap<usize, (f64, usize)> = BTreeMap::new();
    for (part, group) in parts.iter().zip(&groups) {
        let (sum, n) = sums.entry(*group).or_insert((0.0, 0));
        *sum += part.ideal;
        *n += 1;
    }
    let mut commands = Vec::new();
    for (part, group) in parts.iter().zip(&groups) {
        let (sum, n) = sums[group];
        let mut block = part.block.clone();
        // A half goes up, whatever its last digits are.
        block.cells[part.direction] = ((sum / n as f64 + SAME_COUNT).round() as u32).max(1);
        let mut entries = block.grading.edge_entries();
        for (e, ratio) in &part.ratios {
            entries[*e] = GradingEntry::Single(*ratio);
        }
        block.grading = Grading::from_edge_entries(entries);
        if block != *part.block {
            commands.push(ModelCommand::set_block(part.id, block));
        }
    }
    commands
}

/// A part of a cut block.
struct CutPart<'a> {
    id: BlockId,
    block: &'a Block,
    /// The direction the cut goes across.
    direction: usize,
    /// Its share of the original cells along that direction.
    ideal: f64,
    /// For each of its edges in that direction, by its index, the ratio of the original cell
    /// sizes at its two ends.
    ratios: Vec<(usize, f64)>,
    /// Those edges by their points.
    edges: Vec<(VertexId, VertexId)>,
}

impl<'a> CutPart<'a> {
    /// The part `block` is; `None` if it was not cut. `cuts` has the edge each cut point is
    /// on, in the model `before` the cut.
    fn of(
        id: BlockId,
        block: &'a Block,
        before: &BlockMeshModel,
        cuts: &BTreeMap<VertexId, &EdgeCut>,
    ) -> Option<Self> {
        let edges_along = |d: usize| {
            let along = HEX_EDGE_CORNERS.iter().enumerate().skip(d * 4).take(4);
            along.map(|(e, corners)| (e, corners.map(|c| block.vertices[c])))
        };
        let direction = (0..3).find(|d| {
            edges_along(*d).all(|(_, [x, y])| cuts.contains_key(&x) != cuts.contains_key(&y))
        })?;
        // Where a point lies along the original edge of a cut point (0 at its lower id).
        let place = |p: VertexId, edge: &EdgeCut| match p {
            p if p == edge.ends.0 => 0.0,
            p if p == edge.ends.1 => 1.0,
            _ => edge.fraction,
        };
        let mut shares = Vec::new();
        let (mut ratios, mut edges) = (Vec::new(), Vec::new());
        for (e, [x, y]) in edges_along(direction) {
            let edge = cuts.get(&x).or_else(|| cuts.get(&y))?;
            let Some((entry, n)) = edge_grading(before, edge.ends.0, edge.ends.1) else {
                continue;
            };
            let (px, py) = (place(x, edge), place(y, edge));
            shares.push((cells_before(&entry, n, px) - cells_before(&entry, n, py)).abs());
            let ratio =
                cell_size_at(&entry, n, py) / cell_size_at(&entry, n, px).max(f64::MIN_POSITIVE);
            let is_even = (ratio - 1.0).abs() < 1e-6;
            ratios.push((e, if is_even { 1.0 } else { ratio }));
            edges.push(edge_key(x, y));
        }
        (!shares.is_empty()).then(|| Self {
            id,
            block,
            direction,
            ideal: shares.iter().sum::<f64>() / shares.len() as f64,
            ratios,
            edges,
        })
    }
}

/// For each part the number of its group: parts that share an edge across the cut, directly
/// or through others, are in one.
fn groups_sharing_edges(parts: &[CutPart]) -> Vec<usize> {
    let mut groups: Vec<usize> = (0..parts.len()).collect();
    let mut group_of_edge: BTreeMap<(VertexId, VertexId), usize> = BTreeMap::new();
    for (i, part) in parts.iter().enumerate() {
        for edge in &part.edges {
            let (own, other) = (groups[i], *group_of_edge.entry(*edge).or_insert(i));
            let other = groups[other];
            if own != other {
                (groups.iter_mut().filter(|g| **g == other)).for_each(|g| *g = own);
            }
        }
    }
    groups
}

/// The keys of `blocks`, for selecting them.
pub fn block_keys(model: &BlockMeshModel, blocks: &[BlockId]) -> Vec<Vec<VertexId>> {
    blocks
        .iter()
        .filter_map(|id| model.block(*id))
        .map(|b| element_key(&b.vertices))
        .collect()
}

/// The face loops of `blocks`, to draw them.
pub fn block_outlines(model: &BlockMeshModel, blocks: &[BlockId]) -> Vec<Vec<VertexId>> {
    blocks
        .iter()
        .filter_map(|id| model.block(*id))
        .flat_map(|b| hex_face_loops(&b.vertices))
        .filter(|l| l.len() >= 3)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use mesh_model::PatchType;

    use crate::test_support::model_of;

    fn assert_sound(model: &BlockMeshModel) {
        let problems: Vec<String> = crate::project::check_reports(model)
            .into_iter()
            .filter(|r| r.severity == diagnostics::Severity::Error)
            .map(|r| r.message.to_string())
            .collect();
        assert!(problems.is_empty(), "{problems:#?}");
    }

    const TWO_BOXES: &str =
        "vertices ((0 0 0) (1 0 0) (1 1 0) (0 1 0) (0 0 1) (1 0 1) (1 1 1) (0 1 1)
        (2 0 0) (2 1 0) (2 0 1) (2 1 1));
        blocks (hex (0 1 2 3 4 5 6 7) (4 4 4) simpleGrading (1 1 1)
                hex (1 8 9 2 5 10 11 6) (4 4 4) simpleGrading (1 1 1));
        boundary (walls { type wall; faces ((0 3 2 1) (1 2 9 8)); });";

    #[test]
    fn a_face_of_no_block_keeps_its_edges() {
        let mut model = model_of(TWO_BOXES);
        // A face on the plane's edge, beside the blocks.
        let at = |model: &BlockMeshModel, p: DVec3| {
            let found = (model.iter_vertices()).find(|(_, v)| v.world_position.distance(p) < 1e-9);
            found.unwrap().0
        };
        let (a, b) = (at(&model, DVec3::X), at(&model, DVec3::new(2.0, 0.0, 0.0)));
        let c = model.allocate_vertex_id();
        let beside = Vertex::at(DVec3::new(2.0, -1.0, 0.0));
        apply_to_scratch(&mut model, &[ModelCommand::add_vertex(c, beside)]).unwrap();
        let commands = mesh_model::compose::commands_to_add_closed_face(
            &mut model,
            &[a, b, c],
            mesh_model::FaceKind::Plain,
        );
        apply_to_scratch(&mut model, &commands).unwrap();
        let (point, normal) = (DVec3::X, DVec3::X);
        let split =
            commands_to_split(&model, point, normal, "interface", PairKind::Walls, 1e-9).unwrap();
        apply_to_scratch(&mut model, &split.commands).unwrap();
        for (_, face) in model.iter_faces() {
            let corners = &face.vertices;
            for (a, b) in corners.iter().zip(corners.iter().cycle().skip(1)) {
                assert!(model.find_line_between(*a, *b).is_some(), "{corners:?}");
            }
        }
    }

    #[test]
    fn a_plane_cuts_an_arc_in_the_plane() {
        let mut model = model_of(
            "vertices ((0 0 0) (2 0 0) (2 1 0) (0 1 0) (0 0 1) (2 0 1) (2 1 1) (0 1 1));
            edges (arc 0 1 (1 -0.8 0) arc 4 5 (1 -0.8 1) arc 3 2 (1 0.7 0) arc 7 6 (1 0.7 1));
            blocks (hex (0 1 2 3 4 5 6 7) (9 4 4) simpleGrading (1 1 1));",
        );
        let split = commands_to_split(
            &model,
            DVec3::new(0.61, 0.0, 0.0),
            DVec3::X,
            "interface",
            PairKind::Walls,
            1e-9,
        )
        .unwrap();
        assert_eq!((split.n_cut, split.n_faces), (1, 1));
        apply_to_scratch(&mut model, &split.commands).unwrap();
        let on_plane = (model.iter_vertices())
            .filter(|(_, v)| (v.world_position.x - 0.61).abs() <= 1e-9)
            .count();
        assert_eq!(on_plane, 8, "four cuts and their twins");
        for (_, block) in model.iter_blocks() {
            for [a, b] in HEX_EDGE_CORNERS {
                let ends = (block.vertices[a], block.vertices[b]);
                assert!(model.find_line_between(ends.0, ends.1).is_some());
            }
        }
        assert_sound(&model);
    }

    #[test]
    fn a_split_along_a_shared_face_makes_a_coincident_patch_pair() {
        let mut model = model_of(TWO_BOXES);
        let split = commands_to_split(
            &model,
            DVec3::new(1.0, 0.0, 0.0),
            DVec3::X,
            "interface",
            PairKind::Cyclic,
            1e-9,
        )
        .unwrap();
        assert_eq!(split.n_cut, 0, "the plane lies on the shared face");
        assert_eq!(split.n_faces, 1);
        apply_to_scratch(&mut model, &split.commands).unwrap();
        assert_eq!(model.iter_vertices().count(), 16, "four twins");
        let a = model.patch("interface_a").unwrap();
        let b = model.patch("interface_b").unwrap();
        assert_eq!((a.faces.len(), b.faces.len()), (1, 1));
        assert!(!model.is_face_internal(a.faces[0]) && !model.is_face_internal(b.faces[0]));
        let walls = model.patch("walls").unwrap();
        assert_eq!(
            walls.faces.len(),
            2,
            "the far wall face is rebuilt in its patch"
        );
        assert_eq!(model.iter_blocks().count(), 2);
        assert_sound(&model);
        assert_eq!(
            a.patch_type,
            PatchType::Cyclic {
                neighbour_patch: "interface_b".into(),
                transform: mesh_model::CoupleTransform::None,
            }
        );
        let issues = dialects::Dialect::check(
            &dialects::openfoam14::OpenFoam14,
            &model,
            &dialects::ExportOptions::default(),
        )
        .unwrap();
        assert!(
            issues
                .iter()
                .all(|i| i.severity != dialects::Severity::Error),
            "the coincident cyclic pair couples: {issues:?}"
        );
    }

    #[test]
    fn a_split_through_blocks_cuts_them_and_names_the_badly_crossed() {
        let mut model = model_of(TWO_BOXES);
        let split = commands_to_split(
            &model,
            DVec3::new(0.0, 0.3, 0.0),
            DVec3::Y,
            "cut",
            PairKind::Uncoupled,
            1e-9,
        )
        .unwrap();
        assert_eq!(split.n_cut, 2);
        assert_eq!(split.n_faces, 2);
        apply_to_scratch(&mut model, &split.commands).unwrap();
        assert_eq!(model.iter_blocks().count(), 4);
        assert_eq!(
            model.iter_vertices().count(),
            12 + 6 + 6,
            "cut points and their twins"
        );
        assert_sound(&model);

        let model = model_of(TWO_BOXES);
        let tilted = DVec3::new(1.0, 1.0, 0.0);
        let problem = commands_to_split(
            &model,
            DVec3::new(1.0, 0.5, 0.5),
            tilted,
            "x",
            PairKind::Uncoupled,
            1e-9,
        )
        .unwrap_err();
        assert!(!problem.blocks.is_empty(), "{problem:?}");
        assert!(
            commands_to_split(
                &model,
                DVec3::new(5.0, 0.0, 0.0),
                DVec3::X,
                "x",
                PairKind::Uncoupled,
                1e-9
            )
            .is_err(),
            "a plane beside the model splits nothing"
        );
    }

    #[test]
    fn a_slanted_split_fits_the_counts_and_grading_of_neighbouring_parts() {
        let mut model = model_of(
            "vertices ((0 0 0) (1 0 0) (1 1 0) (0 1 0) (0 0 1) (1 0 1) (1 1 1) (0 1 1)
            (2 0 0) (2 1 0) (2 0 1) (2 1 1));
            blocks (hex (0 1 2 3 4 5 6 7) (4 10 4) simpleGrading (1 3 1)
                    hex (1 8 9 2 5 10 11 6) (4 10 4) simpleGrading (1 3 1));",
        );
        let normal = DVec3::new(0.25, 1.0, 0.0);
        let split = commands_to_split(
            &model,
            DVec3::new(1.0, 0.5, 0.5),
            normal,
            "cut",
            PairKind::Uncoupled,
            1e-9,
        )
        .unwrap();
        assert_eq!(split.n_cut, 2);
        apply_to_scratch(&mut model, &split.commands).unwrap();
        assert_eq!(model.iter_blocks().count(), 4);
        // Blocks sharing an edge along y agree on its count and grading.
        for (_, a) in model.iter_blocks() {
            for (_, b) in model.iter_blocks() {
                for (ea, [p, q]) in HEX_EDGE_CORNERS.iter().enumerate() {
                    for (eb, [r, t]) in HEX_EDGE_CORNERS.iter().enumerate() {
                        let (x, y) = (a.vertices[*p], a.vertices[*q]);
                        let (u, v) = (b.vertices[*r], b.vertices[*t]);
                        if (x, y) == (u, v) {
                            assert_eq!(a.cells[ea / 4], b.cells[eb / 4], "counts on a shared edge");
                            assert!(
                                a.grading
                                    .entry_for_edge(ea)
                                    .is_close_to(b.grading.entry_for_edge(eb))
                            );
                        } else if (x, y) == (v, u) {
                            assert_eq!(a.cells[ea / 4], b.cells[eb / 4], "counts on a shared edge");
                            assert!(
                                a.grading
                                    .entry_for_edge(ea)
                                    .is_close_to(&b.grading.entry_for_edge(eb).reversed())
                            );
                        }
                    }
                }
            }
        }
        let below: Vec<u32> = model.iter_blocks().map(|(_, b)| b.cells[1]).collect();
        assert!(below.iter().sum::<u32>() >= 10, "{below:?}");
        assert_sound(&model);
    }

    #[test]
    fn the_split_is_one_undo_step() {
        let model = model_of(TWO_BOXES);
        let split = commands_to_split(
            &model,
            DVec3::new(0.0, 0.5, 0.0),
            DVec3::Y,
            "cut",
            PairKind::Uncoupled,
            1e-9,
        )
        .unwrap();
        let mut history = mesh_model::History::default();
        let mut edited = model.clone();
        history
            .execute(&mut edited, "Split", split.commands)
            .unwrap();
        history.undo(&mut edited).expect("a step");
        assert_eq!(edited.iter_vertices().count(), 12);
        assert!(edited.patch("cut_a").is_none());
    }
}
