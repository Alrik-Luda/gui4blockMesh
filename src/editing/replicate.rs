//! Replicate: mirror, linear and polar copies of the selected geometry, and
//! the merge tool.
//!
//! What is copied follows the selection's points, as everywhere: every point selected, and
//! every line, face and block whose points are all selected. A copy keeps the lines' curves
//! (their points mapped along, an arc's axis turned with it), the faces' kinds, the blocks'
//! cell counts, grading and region, and the patches of its faces. A mirror image would turn
//! blocks inside out, so its blocks swap their corners across direction x1 (and its faces
//! run the other way round), with the grading following.
//!
//! Each copy is laid out on a scratch copy of the model; then its points that landed on a
//! point already there (of the model or an earlier copy) are merged into it
//! ([`super::merge`]), which is how a linear pattern spaced "one instance" apart or a full
//! circle forms one connected run. A face that ends up between two blocks leaves its patch.
//! Everything is one list of commands, so one undo step.

use std::collections::{BTreeMap, BTreeSet};

use glam::{DMat3, DQuat, DVec3};
use mesh_model::{
    Block, BlockMeshModel, Face, FaceId, Grading, HEX_EDGE_CORNERS, Line, LineShape, ModelCommand,
    Patch, Vertex, VertexId, sample_line_shape,
};

use super::apply_to_scratch;
use super::merge::{commands_to_merge_coincident, merge_point_into};
use crate::selection::element_key;
use text_src::{Message, ReportId, report};

/// A rigid map, a reflection or a combination: `p → linear · p + offset`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PointMapping {
    /// The linear part.
    pub linear: DMat3,
    /// The shift after it.
    pub offset: DVec3,
}

impl PointMapping {
    /// The shift by `delta`.
    pub fn translation(delta: DVec3) -> Self {
        Self {
            linear: DMat3::IDENTITY,
            offset: delta,
        }
    }

    /// The turn by `angle` (radians, right-handed) about the axis through `point` along
    /// `direction`.
    pub fn rotation(point: DVec3, direction: DVec3, angle: f64) -> Self {
        let linear = DMat3::from_quat(DQuat::from_axis_angle(direction.normalize(), angle));
        Self {
            linear,
            offset: point - linear * point,
        }
    }

    /// The mirror image across the plane through `point` with normal `normal`.
    pub fn reflection(point: DVec3, normal: DVec3) -> Self {
        let n = normal.normalize();
        let linear = DMat3::IDENTITY - 2.0 * DMat3::from_cols(n * n.x, n * n.y, n * n.z);
        Self {
            linear,
            offset: point - linear * point,
        }
    }

    /// Where `p` goes.
    pub fn apply(&self, p: DVec3) -> DVec3 {
        self.linear * p + self.offset
    }

    /// True for a mirror image (it turns blocks inside out).
    pub fn is_reflection(&self) -> bool {
        self.linear.determinant() < 0.0
    }
}

/// How the copies are laid out.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Replication {
    /// One mirror image across the plane through `point` with normal `normal`.
    Mirror {
        /// A point of the plane.
        point: DVec3,
        /// The plane's normal.
        normal: DVec3,
    },
    /// `copies` copies, each `spacing` (metres) further along `direction`.
    Linear {
        /// The direction (any length).
        direction: DVec3,
        /// The distance between neighbouring copies.
        spacing: f64,
        /// How many copies, the original not counted.
        copies: u32,
    },
    /// `copies` copies, each turned `angle` (radians) further about the axis through
    /// `point` along `direction`.
    Polar {
        /// A point of the axis.
        point: DVec3,
        /// The axis direction (any length).
        direction: DVec3,
        /// The turn between neighbouring copies.
        angle: f64,
        /// How many copies, the original not counted.
        copies: u32,
    },
}

impl Replication {
    /// The map of every copy, in order.
    pub fn mappings(&self) -> Vec<PointMapping> {
        match *self {
            Replication::Mirror { point, normal } => vec![PointMapping::reflection(point, normal)],
            Replication::Linear {
                direction,
                spacing,
                copies,
            } => {
                let step = direction.normalize_or_zero() * spacing;
                (1..=copies)
                    .map(|k| PointMapping::translation(step * f64::from(k)))
                    .collect()
            }
            Replication::Polar {
                point,
                direction,
                angle,
                copies,
            } => (1..=copies)
                .map(|k| PointMapping::rotation(point, direction, angle * f64::from(k)))
                .collect(),
        }
    }
}

/// The angle between neighbouring copies that closes a full circle with `copies` copies and
/// the original.
pub fn full_circle_angle(copies: u32) -> f64 {
    std::f64::consts::TAU / f64::from(copies + 1)
}

/// The size of `points` along `direction`: the spacing of a linear pattern whose copies
/// start where the one before ends ("one instance").
pub fn extent_along(model: &BlockMeshModel, points: &BTreeSet<VertexId>, direction: DVec3) -> f64 {
    let direction = direction.normalize_or_zero();
    let along: Vec<f64> = points
        .iter()
        .filter_map(|id| model.vertex(*id))
        .map(|v| v.world_position.dot(direction))
        .collect();
    let (min, max) = along
        .iter()
        .fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), x| {
            (lo.min(*x), hi.max(*x))
        });
    if along.is_empty() { 0.0 } else { max - min }
}

/// The axis of the circle through three points: its centre and unit normal; `None` if they
/// lie on one line.
pub fn circle_axis(a: DVec3, b: DVec3, c: DVec3) -> Option<(DVec3, DVec3)> {
    let (ab, ac) = (b - a, c - a);
    let normal = ab.cross(ac);
    let n2 = normal.length_squared();
    if n2 <= 1e-24 * ab.length_squared().max(ac.length_squared()).powi(2) {
        return None;
    }
    let centre = a
        + (normal.cross(ab) * ac.length_squared() + ac.cross(normal) * ab.length_squared())
            / (2.0 * n2);
    Some((centre, normal.normalize()))
}

/// The axis an edge gives a polar pattern: the line through a straight edge's ends, or the
/// axis of an arc's circle. `None` for other curves or a missing edge.
pub fn axis_of_edge(
    model: &BlockMeshModel,
    start: VertexId,
    end: VertexId,
) -> Option<(DVec3, DVec3)> {
    let line = model
        .find_line_between(start, end)
        .and_then(|id| model.line(id));
    let (a, b) = (
        model.vertex(start)?.world_position,
        model.vertex(end)?.world_position,
    );
    match line.map(|l| &l.shape) {
        None | Some(LineShape::Straight) => {
            let direction = (b - a).try_normalize()?;
            Some((a, direction))
        }
        Some(shape @ (LineShape::ArcThroughPoint(_) | LineShape::ArcAngleAxis { .. })) => {
            let samples = sample_line_shape(a, b, shape, 4);
            circle_axis(a, samples[samples.len() / 2], b)
        }
        Some(_) => None,
    }
}

/// What is copied: the selected points and every line, face and block on them.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ReplicaSource {
    /// The points.
    pub points: BTreeSet<VertexId>,
    /// The lines with both ends among them.
    pub lines: Vec<mesh_model::LineId>,
    /// The faces with all corners among them.
    pub faces: Vec<FaceId>,
    /// The blocks with all corners among them.
    pub blocks: Vec<mesh_model::BlockId>,
}

impl ReplicaSource {
    /// The source of `points` in `model`.
    pub fn of(model: &BlockMeshModel, points: &BTreeSet<VertexId>) -> Self {
        let points: BTreeSet<VertexId> = points
            .iter()
            .copied()
            .filter(|id| model.vertex(*id).is_some())
            .collect();
        Self {
            lines: model
                .iter_lines()
                .filter(|(_, l)| points.contains(&l.start) && points.contains(&l.end))
                .map(|(id, _)| id)
                .collect(),
            faces: model
                .iter_faces()
                .filter(|(_, f)| f.vertices.iter().all(|v| points.contains(v)))
                .map(|(id, _)| id)
                .collect(),
            blocks: model
                .iter_blocks()
                .filter(|(_, b)| b.vertices.iter().all(|v| points.contains(v)))
                .map(|(id, _)| id)
                .collect(),
            points,
        }
    }

    /// True if there is nothing to copy.
    pub fn is_empty(&self) -> bool {
        self.points.is_empty()
    }
}

/// The result of a replication.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Replica {
    /// The commands, as one undo step.
    pub commands: Vec<ModelCommand>,
    /// The points of the copies as they are after the merges (shared points included).
    pub points: BTreeSet<VertexId>,
    /// The blocks of the copies, by their corners.
    pub blocks: Vec<[VertexId; 8]>,
    /// How many copies.
    pub n_copies: usize,
    /// How many points of the copies were merged into points already there.
    pub n_shared: usize,
}

/// The corner order of a mirrored block: its corners swapped across direction x1, so it is
/// right-handed again.
const MIRRORED_CORNERS: [usize; 8] = [1, 0, 3, 2, 5, 4, 7, 6];

/// `block` with its corners taken in the order `order` (new corner `i` is old corner
/// `order[i]`; any symmetry of the cube), the grading of every edge and the cell count of
/// every direction following the edge or direction it now is.
pub fn reordered_block(block: &Block, order: [usize; 8]) -> Block {
    let entries = block.grading.edge_entries();
    let new_entries = std::array::from_fn(|edge| {
        let [a, b] = HEX_EDGE_CORNERS[edge];
        let (old_a, old_b) = (order[a], order[b]);
        HEX_EDGE_CORNERS
            .iter()
            .enumerate()
            .find_map(|(old_edge, [x, y])| {
                if (*x, *y) == (old_a, old_b) {
                    Some(entries[old_edge].clone())
                } else if (*x, *y) == (old_b, old_a) {
                    Some(entries[old_edge].reversed())
                } else {
                    None
                }
            })
            .expect("a corner permutation of a hex maps edges onto edges")
    });
    let cells = std::array::from_fn(|direction| {
        let [a, b] = HEX_EDGE_CORNERS[direction * 4];
        let old = [order[a], order[b]];
        let old_edge = HEX_EDGE_CORNERS
            .iter()
            .position(|[x, y]| (*x, *y) == (old[0], old[1]) || (*x, *y) == (old[1], old[0]))
            .expect("a corner permutation of a hex maps edges onto edges");
        block.cells[old_edge / 4]
    });
    Block {
        vertices: order.map(|i| block.vertices[i]),
        grading: Grading::from_edge_entries(new_entries),
        cells,
        ..block.clone()
    }
}

/// The curve of a line under `mapping`.
fn mapped_shape(shape: &LineShape, mapping: &PointMapping) -> LineShape {
    let map_all = |points: &[DVec3]| points.iter().map(|p| mapping.apply(*p)).collect();
    match shape {
        LineShape::ArcThroughPoint(middle) => LineShape::ArcThroughPoint(mapping.apply(*middle)),
        LineShape::ArcAngleAxis { angle_deg, axis } => {
            let turned = mapping.linear * *axis;
            LineShape::ArcAngleAxis {
                angle_deg: *angle_deg,
                axis: if mapping.is_reflection() {
                    -turned
                } else {
                    turned
                },
            }
        }
        LineShape::Spline(points) => LineShape::Spline(map_all(points)),
        LineShape::PolyLine(points) => LineShape::PolyLine(map_all(points)),
        LineShape::BSpline(points) => LineShape::BSpline(map_all(points)),
        other => other.clone(),
    }
}

/// One copy as laid out: its commands, its new points and its blocks' corners.
type LaidOutCopy = (Vec<ModelCommand>, BTreeSet<VertexId>, Vec<[VertexId; 8]>);

/// Lays out one copy of `source` under `mapping` on `scratch`: new points, lines, faces and
/// blocks, and the copied faces added to their patches. Returns the commands, the new points
/// and the new blocks.
fn lay_out_copy(
    scratch: &mut BlockMeshModel,
    source: &ReplicaSource,
    original: &BlockMeshModel,
    mapping: &PointMapping,
) -> Result<LaidOutCopy, Message<ReportId>> {
    let mut commands = Vec::new();
    let mut new_of: BTreeMap<VertexId, VertexId> = BTreeMap::new();
    for id in &source.points {
        let vertex = original
            .vertex(*id)
            .ok_or(Message::new(report::replicate::POINT_GONE))?;
        let new_id = scratch.allocate_vertex_id();
        new_of.insert(*id, new_id);
        commands.push(ModelCommand::add_vertex(
            new_id,
            Vertex {
                world_position: mapping.apply(vertex.world_position),
                name: None,
                projection_geometry: vertex.projection_geometry.clone(),
                is_anchored: false,
            },
        ));
    }
    let map_id = |id: &VertexId| new_of[id];
    for line_id in &source.lines {
        let line = original
            .line(*line_id)
            .ok_or(Message::new(report::replicate::EDGE_GONE))?;
        let id = scratch.allocate_line_id();
        commands.push(ModelCommand::add_line(
            id,
            Line {
                start: map_id(&line.start),
                end: map_id(&line.end),
                shape: mapped_shape(&line.shape, mapping),
            },
        ));
    }
    let mut patch_faces: BTreeMap<String, Vec<FaceId>> = BTreeMap::new();
    for face_id in &source.faces {
        let face = original
            .face(*face_id)
            .ok_or(Message::new(report::replicate::FACE_GONE))?;
        let mut vertices: Vec<VertexId> = face.vertices.iter().map(map_id).collect();
        if mapping.is_reflection() {
            vertices.reverse();
        }
        let id = scratch.allocate_face_id();
        commands.push(ModelCommand::add_face(
            id,
            Face {
                vertices,
                kind: face.kind.clone(),
            },
        ));
        if let Some(patch) = original.iter_patches().find(|p| p.faces.contains(face_id)) {
            patch_faces.entry(patch.name.clone()).or_default().push(id);
        }
    }
    let mut blocks = Vec::new();
    for block_id in &source.blocks {
        let block = original
            .block(*block_id)
            .ok_or(Message::new(report::replicate::BLOCK_GONE))?;
        let mut copy = block.clone();
        copy.vertices = block.vertices.map(|v| map_id(&v));
        copy.name = None;
        if mapping.is_reflection() {
            copy = reordered_block(&copy, MIRRORED_CORNERS);
        }
        blocks.push(copy.vertices);
        let id = scratch.allocate_block_id();
        commands.push(ModelCommand::add_block(id, copy));
    }
    apply_to_scratch(scratch, &commands)?;
    let mut patch_commands = Vec::new();
    for (name, faces) in patch_faces {
        let Some(patch) = scratch.patch(&name) else {
            continue;
        };
        let mut grown: Patch = patch.clone();
        grown.faces.extend(faces);
        patch_commands.push(ModelCommand::set_patch(grown));
    }
    apply_to_scratch(scratch, &patch_commands)?;
    commands.extend(patch_commands);
    Ok((commands, new_of.into_values().collect(), blocks))
}

/// The commands that take every face between two blocks that touches one of `points` out
/// of its patch (a face the merges turned internal).
fn commands_to_unpatch_internal(
    model: &BlockMeshModel,
    points: &BTreeSet<VertexId>,
) -> Vec<ModelCommand> {
    let internal: BTreeSet<FaceId> = model
        .iter_faces()
        .filter(|(id, f)| {
            f.vertices.iter().any(|v| points.contains(v)) && model.is_face_internal(*id)
        })
        .map(|(id, _)| id)
        .collect();
    model
        .iter_patches()
        .filter(|p| p.faces.iter().any(|f| internal.contains(f)))
        .map(|p| {
            let mut kept = p.clone();
            kept.faces.retain(|f| !internal.contains(f));
            ModelCommand::set_patch(kept)
        })
        .collect()
}

/// The commands of `replication` of `source` in `model`, with points that land within
/// `tolerance` (metres) of a point already there merged into it (see the module text).
///
/// # Errors
/// A command that cannot run, in words.
pub fn commands_to_replicate(
    model: &BlockMeshModel,
    source: &ReplicaSource,
    replication: &Replication,
    tolerance: f64,
) -> Result<Replica, Message<ReportId>> {
    commands_to_copy_from(model, model, source, &replication.mappings(), tolerance)
}

/// The commands that copy `source` of `original` (the model itself, or another one, such as
/// a template) into `model` once under each of `mappings`, sharing points within
/// `tolerance` (metres) with what is there (see the module text).
///
/// # Errors
/// A command that cannot run, or a copy landing exactly on a block already there.
pub fn commands_to_copy_from(
    model: &BlockMeshModel,
    original: &BlockMeshModel,
    source: &ReplicaSource,
    mappings: &[PointMapping],
    tolerance: f64,
) -> Result<Replica, Message<ReportId>> {
    let mut scratch = model.clone();
    let mut replica = Replica::default();
    let mut copied_blocks: Vec<[VertexId; 8]> = Vec::new();
    let mut renamed: BTreeMap<VertexId, VertexId> = BTreeMap::new();
    for mapping in mappings {
        let (commands, new_points, blocks) = lay_out_copy(&mut scratch, source, original, mapping)?;
        replica.commands.extend(commands);
        let merge = commands_to_merge_coincident(&scratch, &new_points, tolerance)?;
        apply_to_scratch(&mut scratch, &merge.commands)?;
        replica.commands.extend(merge.commands);
        replica.n_shared += merge.pairs.len();
        renamed.extend(merge.pairs.iter().copied());
        replica.points.extend(
            new_points
                .iter()
                .map(|p| renamed.get(p).copied().unwrap_or(*p)),
        );
        copied_blocks.extend(blocks);
        replica.n_copies += 1;
    }
    let unpatch = commands_to_unpatch_internal(&scratch, &replica.points);
    apply_to_scratch(&mut scratch, &unpatch)?;
    replica.commands.extend(unpatch);
    replica.blocks = copied_blocks
        .into_iter()
        .map(|corners| corners.map(|p| renamed.get(&p).copied().unwrap_or(p)))
        .collect();
    for copy in &replica.blocks {
        let key = element_key(copy);
        let n_same = scratch
            .iter_blocks()
            .filter(|(_, b)| element_key(&b.vertices) == key)
            .count();
        if n_same > 1 {
            return Err(Message::new(report::replicate::COPY_ON_BLOCK));
        }
    }
    Ok(replica)
}

/// The commands that remove the original of a mirror image: its blocks (with what only they
/// use), else its faces, else its lines, else its points, leaving whatever the copy shares.
pub fn commands_to_remove_original(
    model_after: &BlockMeshModel,
    source: &ReplicaSource,
    replica: &Replica,
) -> Vec<ModelCommand> {
    let shared = &replica.points;
    let keys_of_blocks: Vec<Vec<VertexId>> = source
        .blocks
        .iter()
        .filter_map(|id| model_after.block(*id))
        .map(|b| element_key(&b.vertices))
        .collect();
    let deletion = if !keys_of_blocks.is_empty() {
        super::delete::commands_to_delete(model_after, &[], &[], &[], &keys_of_blocks)
    } else {
        let faces: Vec<Vec<VertexId>> = source
            .faces
            .iter()
            .filter_map(|id| model_after.face(*id))
            .filter(|f| !f.vertices.iter().all(|v| shared.contains(v)))
            .map(|f| element_key(&f.vertices))
            .collect();
        let lines: Vec<Vec<VertexId>> = source
            .lines
            .iter()
            .filter_map(|id| model_after.line(*id))
            .filter(|l| !(shared.contains(&l.start) && shared.contains(&l.end)))
            .map(|l| element_key(&[l.start, l.end]))
            .collect();
        let points: Vec<Vec<VertexId>> = source
            .points
            .iter()
            .filter(|p| !shared.contains(p))
            .map(|p| vec![*p])
            .collect();
        super::delete::commands_to_delete(model_after, &points, &lines, &faces, &[])
    };
    deletion.commands
}

/// The merge tool's result.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PointMerge {
    /// The commands, as one undo step.
    pub commands: Vec<ModelCommand>,
    /// The points kept.
    pub kept: Vec<VertexId>,
    /// How many points went into others.
    pub n_merged: usize,
}

/// Where the merge tool puts the kept point.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum MergeTarget {
    /// Where the first picked point is.
    First,
    /// In the middle of the picked points.
    Centroid,
    /// At this position.
    At(DVec3),
}

/// The commands that merge `points` (in pick order) into the first of them, placed by
/// `target`.
///
/// # Errors
/// Fewer than two points, or a block that would collapse further than a wedge.
pub fn commands_to_merge_points(
    model: &BlockMeshModel,
    points: &[VertexId],
    target: MergeTarget,
) -> Result<PointMerge, Message<ReportId>> {
    let [keep, rest @ ..] = points else {
        return Err(Message::new(report::replicate::PICK_POINTS_TO_MERGE));
    };
    if rest.is_empty() {
        return Err(Message::new(report::replicate::PICK_POINTS_TO_MERGE));
    }
    let positions: Vec<DVec3> = points
        .iter()
        .filter_map(|p| model.vertex(*p).map(|v| v.world_position))
        .collect();
    let at = match target {
        MergeTarget::First => positions[0],
        MergeTarget::Centroid => positions.iter().sum::<DVec3>() / positions.len() as f64,
        MergeTarget::At(at) => at,
    };
    let mut scratch = model.clone();
    let mut commands = Vec::new();
    let mut kept_vertex = model
        .vertex(*keep)
        .ok_or(Message::new(report::replicate::PICKED_POINT_GONE))?
        .clone();
    kept_vertex.world_position = at;
    commands.push(ModelCommand::set_vertex(*keep, kept_vertex));
    apply_to_scratch(&mut scratch, &commands)?;
    for other in rest {
        if other == keep {
            continue;
        }
        let merge = merge_point_into(&mut scratch, *other, *keep)?;
        commands.extend(merge);
    }
    let points_set: BTreeSet<VertexId> = std::iter::once(*keep).collect();
    let unpatch = commands_to_unpatch_internal(&scratch, &points_set);
    commands.extend(unpatch);
    Ok(PointMerge {
        commands,
        kept: vec![*keep],
        n_merged: rest.len(),
    })
}

/// The commands that merge every point of `scope` into a point of `scope` closer than
/// `tolerance` (metres), the lower id kept where it is.
///
/// # Errors
/// A block that would collapse further than a wedge.
pub fn commands_to_merge_within(
    model: &BlockMeshModel,
    scope: &BTreeSet<VertexId>,
    tolerance: f64,
) -> Result<PointMerge, Message<ReportId>> {
    let mut scratch = model.clone();
    let mut result = PointMerge::default();
    let mut kept: Vec<(VertexId, DVec3)> = Vec::new();
    for id in scope {
        let Some(at) = model.vertex(*id).map(|v| v.world_position) else {
            continue;
        };
        match kept.iter().find(|(_, p)| p.distance(at) <= tolerance) {
            Some(&(target, _)) => {
                result
                    .commands
                    .extend(merge_point_into(&mut scratch, *id, target)?);
                result.n_merged += 1;
            }
            None => kept.push((*id, at)),
        }
    }
    let kept_set: BTreeSet<VertexId> = kept.iter().map(|(id, _)| *id).collect();
    result
        .commands
        .extend(commands_to_unpatch_internal(&scratch, &kept_set));
    result.kept = kept.into_iter().map(|(id, _)| id).collect();
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;
    use dialects::Dialect;

    fn model_of(text: &str) -> BlockMeshModel {
        dialects::openfoam14::OpenFoam14
            .read(text, &foam_dict::NoIncludes)
            .unwrap()
            .model
    }

    const CUBE: &str = "vertices ((0 0 0) (1 0 0) (1 1 0) (0 1 0) (0 0 1) (1 0 1) (1 1 1) (0 1 1));
        edges (arc 0 1 (0.5 -0.2 0));
        blocks (hex (0 1 2 3 4 5 6 7) lower (4 5 6) simpleGrading (2 1 1));
        boundary (inlet { type patch; faces ((0 4 7 3)); } outlet { type patch; faces ((1 2 6 5)); });";

    fn all_points(model: &BlockMeshModel) -> BTreeSet<VertexId> {
        model.iter_vertices().map(|(id, _)| id).collect()
    }

    fn apply(model: &mut BlockMeshModel, commands: &[ModelCommand]) {
        apply_to_scratch(model, commands).unwrap();
    }

    #[test]
    fn a_linear_pattern_one_instance_apart_forms_one_connected_run() {
        let mut model = model_of(CUBE);
        let source = ReplicaSource::of(&model, &all_points(&model));
        let spacing = extent_along(&model, &source.points, DVec3::X);
        assert_eq!(spacing, 1.0);
        let replica = commands_to_replicate(
            &model,
            &source,
            &Replication::Linear {
                direction: DVec3::X,
                spacing,
                copies: 2,
            },
            1e-9,
        )
        .unwrap();
        assert_eq!(replica.n_copies, 2);
        assert_eq!(
            replica.n_shared, 8,
            "each copy shares one face of four points"
        );
        apply(&mut model, &replica.commands);
        assert_eq!(model.iter_blocks().count(), 3);
        assert_eq!(model.iter_vertices().count(), 16);
        let blocks: Vec<&Block> = model.iter_blocks().map(|(_, b)| b).collect();
        assert!(
            blocks
                .iter()
                .all(|b| b.cells == [4, 5, 6] && b.zone.as_deref() == Some("lower"))
        );
        let internal = model
            .iter_faces()
            .filter(|(id, _)| model.is_face_internal(*id))
            .count();
        assert_eq!(internal, 2);
        let inlet = model.patch("inlet").unwrap();
        let outlet = model.patch("outlet").unwrap();
        assert_eq!(inlet.faces.len(), 1, "the copies' inlets became internal");
        assert_eq!(outlet.faces.len(), 1, "only the last outlet is outside");
        assert!(
            [inlet, outlet]
                .iter()
                .all(|p| p.faces.iter().all(|f| !model.is_face_internal(*f)))
        );
        let errors: Vec<_> = crate::project::check_reports(&model)
            .into_iter()
            .filter(|r| r.severity == diagnostics::Severity::Error)
            .collect();
        assert!(errors.is_empty(), "{errors:#?}");
    }

    #[test]
    fn a_mirror_image_stays_right_handed_and_keeps_its_grading_toward_the_plane() {
        let mut model = model_of(CUBE);
        let source = ReplicaSource::of(&model, &all_points(&model));
        let replica = commands_to_replicate(
            &model,
            &source,
            &Replication::Mirror {
                point: DVec3::ZERO,
                normal: DVec3::X,
            },
            1e-9,
        )
        .unwrap();
        assert_eq!(replica.n_shared, 4, "the face on the plane is shared");
        apply(&mut model, &replica.commands);
        let copy = model
            .iter_blocks()
            .map(|(_, b)| b.clone())
            .find(|b| b.vertices == replica.blocks[0])
            .unwrap();
        let p = |i: usize| model.vertex(copy.vertices[i]).unwrap().world_position;
        let jacobian = (p(1) - p(0)).cross(p(3) - p(0)).dot(p(4) - p(0));
        assert!(jacobian > 0.0, "right-handed");
        assert_eq!(p(0), DVec3::new(-1.0, 0.0, 0.0));
        assert!(
            copy.grading
                .entry_for_edge(0)
                .is_close_to(&mesh_model::GradingEntry::Single(0.5)),
            "x1 now runs toward the plane, so the ratio inverts: {:?}",
            copy.grading
        );
        let arc = model
            .iter_lines()
            .filter(|(_, l)| matches!(l.shape, LineShape::ArcThroughPoint(_)))
            .count();
        assert_eq!(arc, 2, "the arc is copied with its point mirrored");
        let removal = commands_to_remove_original(&model, &source, &replica);
        apply(&mut model, &removal);
        assert_eq!(model.iter_blocks().count(), 1);
        assert_eq!(model.iter_vertices().count(), 8, "the shared face stays");
    }

    #[test]
    fn a_copy_onto_its_original_is_refused() {
        let model = model_of(CUBE);
        let source = ReplicaSource::of(&model, &all_points(&model));
        let result = commands_to_replicate(
            &model,
            &source,
            &Replication::Linear {
                direction: DVec3::X,
                spacing: 0.0,
                copies: 1,
            },
            1e-9,
        );
        assert!(result.is_err());
    }

    #[test]
    fn a_full_circle_closes_onto_the_original() {
        let mut model = model_of(
            "vertices ((1 0 0) (2 0 0) (2 1 0) (1 1 0) (1 0 1) (2 0 1) (2 1 1) (1 1 1));
             blocks (hex (0 1 2 3 4 5 6 7) (1 1 1) simpleGrading (1 1 1));",
        );
        let source = ReplicaSource::of(&model, &all_points(&model));
        let replica = commands_to_replicate(
            &model,
            &source,
            &Replication::Polar {
                point: DVec3::new(1.0, 0.0, 0.0),
                direction: DVec3::Z,
                angle: full_circle_angle(3),
                copies: 3,
            },
            1e-9,
        )
        .unwrap();
        apply(&mut model, &replica.commands);
        assert_eq!(model.iter_blocks().count(), 4);
        assert_eq!(
            model.iter_vertices().count(),
            18,
            "the axis, four rays and four corners, each at two heights"
        );
        let internal = model
            .iter_faces()
            .filter(|(id, _)| model.is_face_internal(*id))
            .count();
        assert_eq!(internal, 4, "the ring is closed");
    }

    #[test]
    fn edges_give_an_axis_and_points_merge_on_demand() {
        let model = model_of(CUBE);
        let ids: Vec<VertexId> = model.iter_vertices().map(|(id, _)| id).collect();
        let (centre, normal) = axis_of_edge(&model, ids[0], ids[1]).unwrap();
        assert!(normal.cross(DVec3::Z).length() < 1e-9, "{normal}");
        assert!((centre.x - 0.5).abs() < 1e-9 && centre.y > 0.0);
        let (point, direction) = axis_of_edge(&model, ids[0], ids[4]).unwrap();
        assert_eq!((point, direction), (DVec3::ZERO, DVec3::Z));

        let mut merged = model.clone();
        let merge =
            commands_to_merge_points(&model, &[ids[4], ids[5]], MergeTarget::Centroid).unwrap();
        apply(&mut merged, &merge.commands);
        assert_eq!(merged.iter_vertices().count(), 7);
        assert_eq!(
            merged.vertex(ids[4]).unwrap().world_position,
            DVec3::new(0.5, 0.0, 1.0)
        );
        assert!(
            commands_to_merge_points(&model, &[ids[0], ids[1]], MergeTarget::First).is_ok(),
            "an edge collapsed to a point leaves seven corners"
        );
        let too_much = commands_to_merge_points(
            &model,
            &[ids[0], ids[1], ids[2], ids[3]],
            MergeTarget::First,
        );
        assert!(too_much.is_err(), "a block flattened to a face is refused");
        let none = commands_to_merge_within(&model, &all_points(&model), 0.1).unwrap();
        assert_eq!(none.n_merged, 0);
    }
}
