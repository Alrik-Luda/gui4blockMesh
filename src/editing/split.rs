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

use std::collections::{BTreeMap, BTreeSet};

use glam::DVec3;
use mesh_model::compose::commands_to_add_closed_block;
use mesh_model::{
    Block, BlockId, BlockMeshModel, CoupleTransform, FaceId, Grading, GradingEntry,
    HEX_EDGE_CORNERS, Line, ModelCommand, NonConformalCouple, Patch, Vertex, VertexId,
    hex_face_loops,
};

use super::patches::PairKind;
use super::subdivide::{
    BlockCut, EdgeCut, SubdivisionPlan, commands_for_plan, edge_samples, length_shares, pair,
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
            let local = d0 / (d0 - d1);
            let t = shares[i] + (shares[i + 1] - shares[i]) * local;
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
            let key = pair(*u, *v);
            let t_key = if *u <= *v { *t } else { 1.0 - *t };
            let at = edge_samples(model, *u, *v)
                .map_or(DVec3::ZERO, |s| super::subdivide::point_at_fraction(&s, *t));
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
    let mut scratch = model.clone();
    let mut commands = Vec::new();
    let mut origins = Vec::new();
    let n_cut = plan.blocks.len();
    if n_cut > 0 {
        let cut = commands_for_plan(model, &plan)?;
        apply_to_scratch(&mut scratch, &cut.commands)?;
        commands.extend(cut.commands);
        origins = cut.origins;
        let renest = commands_to_renest(model, &scratch, &plan, &cut.new_points);
        apply_to_scratch(&mut scratch, &renest)?;
        commands.extend(renest);
    }
    let side = |p: DVec3| {
        let d = (p - point).dot(normal);
        if d.abs() <= tolerance { 0.0 } else { d }
    };
    let position =
        |m: &BlockMeshModel, v: VertexId| m.vertex(v).map_or(DVec3::ZERO, |x| x.world_position);
    // The blocks on each side (by their middle) and the points on the plane.
    let centre = |m: &BlockMeshModel, b: &Block| {
        b.vertices.iter().map(|v| position(m, *v)).sum::<DVec3>() / 8.0
    };
    let mut near_points: BTreeSet<VertexId> = BTreeSet::new();
    let mut far_blocks: Vec<(BlockId, Block)> = Vec::new();
    for (id, block) in scratch.iter_blocks() {
        if side(centre(&scratch, block)) > 0.0 {
            far_blocks.push((id, block.clone()));
        } else {
            near_points.extend(block.vertices.iter().copied());
        }
    }
    let on_plane = |v: VertexId| side(position(&scratch, v)) == 0.0;
    let far_points: BTreeSet<VertexId> = far_blocks
        .iter()
        .flat_map(|(_, b)| b.vertices.iter().copied())
        .collect();
    let twinned: BTreeSet<VertexId> = far_points
        .iter()
        .copied()
        .filter(|v| near_points.contains(v) && on_plane(*v))
        .collect();
    if twinned.is_empty() {
        return Err(Message::new(report::split::NO_FACE_BETWEEN).into());
    }
    // The faces on the plane between the sides, before anything changes.
    let shared_faces: Vec<(FaceId, Vec<VertexId>)> = scratch
        .iter_faces()
        .filter(|(id, f)| {
            f.vertices.iter().all(|v| twinned.contains(v)) && scratch.is_face_internal(*id)
        })
        .map(|(id, f)| (id, f.vertices.clone()))
        .collect();
    let mut batch: Vec<ModelCommand> = Vec::new();
    let mut twin_of: BTreeMap<VertexId, VertexId> = BTreeMap::new();
    for v in &twinned {
        let id = scratch.allocate_vertex_id();
        let original = scratch.vertex(*v).expect("a point of a block").clone();
        batch.push(ModelCommand::add_vertex(
            id,
            Vertex {
                name: None,
                ..original
            },
        ));
        twin_of.insert(*v, id);
        origins.push(NewPoint {
            id,
            from: vec![*v],
            index: 0,
        });
    }
    let twin = |v: VertexId| twin_of.get(&v).copied().unwrap_or(v);
    // The far blocks that touch a twinned point go, with their faces that touch one (out of
    // their patches first; they come back on the twins).
    let rebuilt: Vec<(BlockId, Block)> = far_blocks
        .into_iter()
        .filter(|(_, b)| b.vertices.iter().any(|v| twinned.contains(v)))
        .collect();
    let rebuilt_corners: BTreeSet<VertexId> = rebuilt
        .iter()
        .flat_map(|(_, b)| b.vertices.iter().copied())
        .collect();
    for (id, _) in &rebuilt {
        batch.push(ModelCommand::RemoveBlock { id: *id });
    }
    let shared_ids: BTreeSet<FaceId> = shared_faces.iter().map(|(id, _)| *id).collect();
    let rebuilt_ids: BTreeSet<BlockId> = rebuilt.iter().map(|(id, _)| *id).collect();
    let going: Vec<(FaceId, Vec<VertexId>, mesh_model::FaceKind, Option<String>)> = scratch
        .iter_faces()
        .filter(|(id, f)| {
            let users = scratch.find_blocks_using_face(*id);
            !shared_ids.contains(id)
                && f.vertices.iter().any(|v| twinned.contains(v))
                && !users.is_empty()
                && users.iter().all(|b| rebuilt_ids.contains(b))
        })
        .map(|(id, f)| {
            let patch = scratch
                .iter_patches()
                .find(|p| p.faces.contains(&id))
                .map(|p| p.name.clone());
            (id, f.vertices.clone(), f.kind.clone(), patch)
        })
        .collect();
    let going_ids: BTreeSet<FaceId> = going.iter().map(|(id, ..)| *id).collect();
    for patch in scratch.iter_patches() {
        if patch.faces.iter().any(|f| going_ids.contains(f)) {
            let mut kept = patch.clone();
            kept.faces.retain(|f| !going_ids.contains(f));
            batch.push(ModelCommand::set_patch(kept));
        }
    }
    batch.extend(
        going_ids
            .iter()
            .map(|id| ModelCommand::RemoveFace { id: *id }),
    );
    // Edges: from a twinned point to the far side move to the twin; edges on the plane are
    // copied for the far side.
    let near_corners: BTreeSet<VertexId> = scratch
        .iter_blocks()
        .filter(|(id, _)| !rebuilt.iter().any(|(r, _)| r == id))
        .flat_map(|(_, b)| b.vertices.to_vec())
        .collect();
    let mut copies = Vec::new();
    for (id, line) in scratch.iter_lines() {
        let (a, b) = (line.start, line.end);
        let touches = twinned.contains(&a) || twinned.contains(&b);
        if !touches || !rebuilt_corners.contains(&a) || !rebuilt_corners.contains(&b) {
            continue;
        }
        let moved = Line {
            start: twin(a),
            end: twin(b),
            shape: line.shape.clone(),
        };
        let is_on_plane = twinned.contains(&a) && twinned.contains(&b);
        if is_on_plane && near_corners.contains(&a) && near_corners.contains(&b) {
            copies.push(moved);
        } else {
            batch.push(ModelCommand::set_line(id, moved));
        }
    }
    for line in copies {
        let id = scratch.allocate_line_id();
        batch.push(ModelCommand::add_line(id, line));
    }
    apply_to_scratch(&mut scratch, &batch).map_err(SplitProblem::from)?;
    commands.extend(batch);
    // The far blocks back, on the twins.
    for (_, block) in &rebuilt {
        let mut moved = block.clone();
        moved.vertices = block.vertices.map(twin);
        let added = commands_to_add_closed_block(&mut scratch, moved);
        apply_to_scratch(&mut scratch, &added).map_err(SplitProblem::from)?;
        commands.extend(added);
    }
    // The rebuilt faces of the far side back into their patches, of their kind.
    let mut batch = Vec::new();
    let mut patch_faces: BTreeMap<String, Vec<FaceId>> = BTreeMap::new();
    for (_, loop_ids, kind, patch) in &going {
        let moved: Vec<VertexId> = loop_ids.iter().map(|v| twin(*v)).collect();
        let Some(face) = scratch.find_face_by_loop(&moved) else {
            continue;
        };
        if *kind != mesh_model::FaceKind::Plain {
            batch.push(ModelCommand::set_face(
                face,
                mesh_model::Face {
                    vertices: scratch.face(face).expect("found").vertices.clone(),
                    kind: kind.clone(),
                },
            ));
        }
        if let Some(name) = patch {
            patch_faces.entry(name.clone()).or_default().push(face);
        }
    }
    for (name, faces) in patch_faces {
        if let Some(patch) = scratch.patch(&name) {
            let mut grown = patch.clone();
            grown.faces.extend(faces);
            batch.push(ModelCommand::set_patch(grown));
        }
    }
    // The patch pair.
    let near_name = free_patch_name(&scratch, &format!("{name}_a"));
    let far_name = free_patch_name(&scratch, &format!("{name}_b"));
    let near_faces: Vec<FaceId> = shared_faces.iter().map(|(id, _)| *id).collect();
    let far_faces: Vec<FaceId> = shared_faces
        .iter()
        .filter_map(|(_, l)| {
            let moved: Vec<VertexId> = l.iter().map(|v| twin(*v)).collect();
            scratch.find_face_by_loop(&moved)
        })
        .collect();
    let n_faces = near_faces.len();
    let types = pair.patch_types(&near_name, &far_name);
    for ((patch_name, faces), patch_type) in [(&near_name, near_faces), (&far_name, far_faces)]
        .into_iter()
        .zip(types)
    {
        batch.push(ModelCommand::add_patch(Patch {
            name: patch_name.clone(),
            patch_type,
            faces,
            groups: Vec::new(),
        }));
    }
    apply_to_scratch(&mut scratch, &batch).map_err(SplitProblem::from)?;
    commands.extend(batch);
    if pair == PairKind::NonConformal {
        let mut settings = scratch.settings().clone();
        settings.non_conformal.couples.push(NonConformalCouple {
            name: super::patches::free_couple_name(&scratch, name),
            owner_patch: near_name.clone(),
            neighbour_patch: far_name.clone(),
            transform: CoupleTransform::Automatic,
        });
        let couple = vec![ModelCommand::set_settings(settings)];
        apply_to_scratch(&mut scratch, &couple).map_err(SplitProblem::from)?;
        commands.extend(couple);
    }
    Ok(Split {
        commands,
        origins,
        n_cut,
        n_faces,
        patches: [near_name, far_name],
    })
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
    // The grading and count of each original edge, from the lower id to the higher.
    let original = |u: VertexId, v: VertexId| -> Option<(GradingEntry, u32)> {
        before.iter_blocks().find_map(|(_, block)| {
            let entries = block.grading.edge_entries();
            HEX_EDGE_CORNERS.iter().enumerate().find_map(|(e, [a, b])| {
                let (x, y) = (block.vertices[*a], block.vertices[*b]);
                if (x, y) == (u, v) {
                    Some((entries[e].clone(), block.cells[e / 4]))
                } else if (x, y) == (v, u) {
                    Some((entries[e].reversed(), block.cells[e / 4]))
                } else {
                    None
                }
            })
        })
    };
    // Where a point lies along the original edge of a cut point (0 at its lower id).
    let place = |p: VertexId, edge: &EdgeCut| {
        if p == edge.ends.0 {
            0.0
        } else if p == edge.ends.1 {
            1.0
        } else {
            edge.fraction
        }
    };
    struct Part {
        id: BlockId,
        block: Block,
        direction: usize,
        ideal: f64,
        ratios: Vec<(usize, f64)>,
        edges: Vec<(VertexId, VertexId)>,
    }
    let mut parts: Vec<Part> = Vec::new();
    for (id, block) in cut.iter_blocks() {
        let direction = (0..3).find(|d| {
            HEX_EDGE_CORNERS[d * 4..d * 4 + 4].iter().all(|[a, b]| {
                let (x, y) = (block.vertices[*a], block.vertices[*b]);
                cuts.contains_key(&x) != cuts.contains_key(&y)
            })
        });
        let Some(direction) = direction else {
            continue;
        };
        let mut shares = Vec::new();
        let mut ratios = Vec::new();
        let mut edges = Vec::new();
        for (e, [a, b]) in HEX_EDGE_CORNERS
            .iter()
            .enumerate()
            .skip(direction * 4)
            .take(4)
        {
            let (a, b) = (*a, *b);
            let (x, y) = (block.vertices[a], block.vertices[b]);
            let m = if cuts.contains_key(&x) { x } else { y };
            let edge = cuts[&m];
            let Some((entry, n)) = original(edge.ends.0, edge.ends.1) else {
                continue;
            };
            let (px, py) = (place(x, edge), place(y, edge));
            shares.push((cells_before(&entry, n, px) - cells_before(&entry, n, py)).abs());
            let ratio =
                cell_size_at(&entry, n, py) / cell_size_at(&entry, n, px).max(f64::MIN_POSITIVE);
            ratios.push((
                e,
                if (ratio - 1.0).abs() < 1e-6 {
                    1.0
                } else {
                    ratio
                },
            ));
            edges.push(pair(x, y));
        }
        if shares.is_empty() {
            continue;
        }
        parts.push(Part {
            id,
            block: block.clone(),
            direction,
            ideal: shares.iter().sum::<f64>() / shares.len() as f64,
            ratios,
            edges,
        });
    }
    // Parts sharing a cut edge get one count.
    let mut group: Vec<usize> = (0..parts.len()).collect();
    fn root(group: &mut [usize], i: usize) -> usize {
        let mut r = i;
        while group[r] != r {
            r = group[r];
        }
        group[i] = r;
        r
    }
    for i in 0..parts.len() {
        for j in i + 1..parts.len() {
            if parts[i].edges.iter().any(|e| parts[j].edges.contains(e)) {
                let (ri, rj) = (root(&mut group, i), root(&mut group, j));
                group[ri] = rj;
            }
        }
    }
    let mut sums: BTreeMap<usize, (f64, usize)> = BTreeMap::new();
    let roots: Vec<usize> = (0..parts.len()).map(|i| root(&mut group, i)).collect();
    for (part, r) in parts.iter().zip(&roots) {
        let entry = sums.entry(*r).or_insert((0.0, 0));
        entry.0 += part.ideal;
        entry.1 += 1;
    }
    let mut commands = Vec::new();
    for (part, r) in parts.iter().zip(&roots) {
        let (sum, n) = sums[r];
        let count = ((sum / n as f64).round() as u32).max(1);
        let mut block = part.block.clone();
        block.cells[part.direction] = count;
        let mut entries = block.grading.edge_entries();
        for (e, ratio) in &part.ratios {
            entries[*e] = GradingEntry::Single(*ratio);
        }
        block.grading = Grading::from_edge_entries(entries);
        if block != part.block {
            commands.push(ModelCommand::set_block(part.id, block));
        }
    }
    commands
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
