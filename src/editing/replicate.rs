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
//!
//! A copy can join a block that was already there on a face whose cell counts differ
//! ([`cell_mismatches`]); blockMesh cannot mesh that. Each such join is resolved one of
//! three ways ([`JoinChoice`]): the copies take the existing counts, the existing blocks
//! take the copies' counts (either through the chain of blocks sharing that direction), or
//! the face is not joined and stays a thin wall ([`commands_to_replicate_keeping_apart`]).

use std::collections::{BTreeMap, BTreeSet};

use glam::{DMat3, DQuat, DVec3};
use mesh_model::{
    Block, BlockMeshModel, Face, FaceId, Grading, HEX_EDGE_CORNERS, Line, LineShape, ModelCommand,
    Patch, Vertex, VertexId, sample_line_shape,
};

use super::merge::{merge_coincident_on, merge_point_into};
use super::{NewPoint, apply_to_scratch};
use crate::selection::element_key;
use text_src::{Message, ReportId, report};

/// How close (absolute) an entry of a turn's or mirror's matrix must be to 0, ±½ or ±1 to
/// be taken as exactly that.
const EXACT_ENTRY_TOLERANCE: f64 = 1e-14;

/// The matrix of a turn or mirror with the entries that are 0, ±½ or ±1 but for rounding
/// (a quarter turn's cos 90° = 6e-17, a 45° mirror's 0.9999999999999998) set exactly, so
/// copies of exact coordinates stay exact and the written dictionary carries no noise.
pub fn exact_linear(linear: DMat3) -> DMat3 {
    let snap = |x: f64| {
        let doubled = (2.0 * x).round();
        if doubled.abs() <= 2.0 && (2.0 * x - doubled).abs() < 2.0 * EXACT_ENTRY_TOLERANCE {
            doubled / 2.0
        } else {
            x
        }
    };
    DMat3::from_cols_array(&linear.to_cols_array().map(snap))
}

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
        let linear = exact_linear(DMat3::from_quat(DQuat::from_axis_angle(
            direction.normalize(),
            angle,
        )));
        Self {
            linear,
            offset: point - linear * point,
        }
    }

    /// The mirror image across the plane through `point` with normal `normal`.
    pub fn reflection(point: DVec3, normal: DVec3) -> Self {
        let n = normal.normalize();
        let linear =
            exact_linear(DMat3::IDENTITY - 2.0 * DMat3::from_cols(n * n.x, n * n.y, n * n.z));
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
    /// The copied points, those merged since too: each from the point it was copied from, by
    /// the number of its copy.
    pub origins: Vec<NewPoint>,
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

/// One copy as laid out: its commands, the new point for each point, and its blocks' corners.
type LaidOutCopy = (
    Vec<ModelCommand>,
    BTreeMap<VertexId, VertexId>,
    Vec<[VertexId; 8]>,
);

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
    Ok((commands, new_of, blocks))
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

/// [`commands_to_replicate`], except that no copied point is merged into a point of
/// `keep_apart` (or one within `tolerance` of where it is): the faces there stay apart, as
/// thin walls.
///
/// # Errors
/// A command that cannot run, in words.
pub fn commands_to_replicate_keeping_apart(
    model: &BlockMeshModel,
    source: &ReplicaSource,
    replication: &Replication,
    tolerance: f64,
    keep_apart: &BTreeSet<VertexId>,
) -> Result<Replica, Message<ReportId>> {
    let apart: Vec<DVec3> = keep_apart
        .iter()
        .filter_map(|id| model.vertex(*id).map(|v| v.world_position))
        .collect();
    copy_from(
        model,
        model,
        source,
        &replication.mappings(),
        tolerance,
        &apart,
    )
}

/// A face where a copied block meets a block that was there before with different cell
/// counts: blockMesh needs the same counts on both sides of a shared face.
#[derive(Clone, Debug, PartialEq)]
pub struct CellMismatch {
    /// The copied block.
    pub copy_block: mesh_model::BlockId,
    /// The block that was there before.
    pub existing_block: mesh_model::BlockId,
    /// The face's corners.
    pub face: Vec<VertexId>,
    /// Two edges of the face, one in each of its directions.
    pub edges: [(VertexId, VertexId); 2],
    /// The copy's counts along those two edges.
    pub copy_cells: [u32; 2],
    /// The existing block's counts along them.
    pub existing_cells: [u32; 2],
}

/// How a join of faces with different cell counts is resolved.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum JoinChoice {
    /// The copies take the counts of the blocks they join.
    AdaptCopy,
    /// The blocks that were there take the copies' counts.
    AdaptExisting,
    /// The face is not joined: the copy keeps its own points there, a thin wall.
    ThinWall,
}

/// The direction of `block` along the edge from `a` to `b`, if it has that edge.
fn direction_along(block: &Block, a: VertexId, b: VertexId) -> Option<usize> {
    HEX_EDGE_CORNERS
        .iter()
        .position(|&[i, j]| {
            let (p, q) = (block.vertices[i], block.vertices[j]);
            (p == a && q == b) || (p == b && q == a)
        })
        .map(|edge| edge / 4)
}

/// The faces of `model_after` (the model with a replica applied) where one of `copies` (the
/// replica's blocks, by their corners) meets another block with different cell counts.
pub fn cell_mismatches(
    model_after: &BlockMeshModel,
    copies: &[[VertexId; 8]],
) -> Vec<CellMismatch> {
    let copy_keys: BTreeSet<Vec<VertexId>> = copies.iter().map(|c| element_key(c)).collect();
    let (copied, others): (Vec<_>, Vec<_>) = model_after
        .iter_blocks()
        .partition(|(_, b)| copy_keys.contains(&element_key(&b.vertices)));
    let mut faces_of_others: BTreeMap<Vec<VertexId>, Vec<(mesh_model::BlockId, &Block)>> =
        BTreeMap::new();
    for (id, block) in &others {
        for face in mesh_model::hex_face_loops(&block.vertices) {
            if face.len() == 4 {
                faces_of_others
                    .entry(element_key(&face))
                    .or_default()
                    .push((*id, block));
            }
        }
    }
    let mut mismatches = Vec::new();
    for (copy_id, copy) in &copied {
        for face in mesh_model::hex_face_loops(&copy.vertices) {
            if face.len() != 4 {
                continue;
            }
            let Some(joined) = faces_of_others.get(&element_key(&face)) else {
                continue;
            };
            let edges = [(face[0], face[1]), (face[1], face[2])];
            let counts = |block: &Block| {
                edges.map(|(a, b)| direction_along(block, a, b).map_or(0, |d| block.cells[d]))
            };
            for (existing_id, existing) in joined {
                let (copy_cells, existing_cells) = (counts(copy), counts(existing));
                if copy_cells != existing_cells {
                    mismatches.push(CellMismatch {
                        copy_block: *copy_id,
                        existing_block: *existing_id,
                        face: face.clone(),
                        edges,
                        copy_cells,
                        existing_cells,
                    });
                }
            }
        }
    }
    mismatches
}

/// The commands that make the counts agree on every face of `cell_mismatches`, after the
/// replica is applied (`model_after`): with [`JoinChoice::AdaptCopy`] the copies take the
/// existing counts, with [`JoinChoice::AdaptExisting`] the existing blocks take the copies'.
/// A count goes on through every block sharing its direction, so one change can settle
/// several faces. [`JoinChoice::ThinWall`] needs the replica made again instead, see
/// [`points_to_keep_apart`]; here it changes nothing.
///
/// # Errors
/// A count change that cannot be made, in words.
pub fn commands_to_resolve_mismatches(
    model_after: &BlockMeshModel,
    copies: &[[VertexId; 8]],
    choice: JoinChoice,
) -> Result<Vec<ModelCommand>, Message<ReportId>> {
    let mut scratch = model_after.clone();
    let mut commands = Vec::new();
    if choice == JoinChoice::ThinWall {
        return Ok(commands);
    }
    // Each round settles at least one face; a chain that cannot agree stops the rounds.
    for _ in 0..copies.len().max(1) * 6 + 1 {
        let Some(mismatch) = cell_mismatches(&scratch, copies).into_iter().next() else {
            break;
        };
        let (target, values) = match choice {
            JoinChoice::AdaptCopy => (mismatch.copy_block, mismatch.existing_cells),
            _ => (mismatch.existing_block, mismatch.copy_cells),
        };
        let Some(block) = scratch.block(target).cloned() else {
            break;
        };
        let mut cells = block.cells;
        for ((a, b), value) in mismatch.edges.iter().zip(values) {
            if let Some(direction) = direction_along(&block, *a, *b) {
                cells[direction] = value;
            }
        }
        let changes = super::blocks::block_changes(&scratch, target, cells, &[None, None, None])?;
        if changes.is_empty() {
            break;
        }
        let step: Vec<ModelCommand> = changes
            .into_iter()
            .map(|(id, block)| ModelCommand::set_block(id, block))
            .collect();
        apply_to_scratch(&mut scratch, &step)?;
        commands.extend(step);
    }
    Ok(commands)
}

/// For [`JoinChoice::ThinWall`]: the points (of the model before the replica) that the
/// copies must not be merged into, so that the faces of `mismatches` stay apart: their
/// corners, except those also on a face the copies join with agreeing counts.
pub fn points_to_keep_apart(
    model_after: &BlockMeshModel,
    copies: &[[VertexId; 8]],
    mismatches: &[CellMismatch],
) -> BTreeSet<VertexId> {
    let mismatched: BTreeSet<Vec<VertexId>> =
        mismatches.iter().map(|m| element_key(&m.face)).collect();
    let copy_keys: BTreeSet<Vec<VertexId>> = copies.iter().map(|c| element_key(c)).collect();
    let mut faces_of_others: BTreeSet<Vec<VertexId>> = BTreeSet::new();
    for (_, block) in model_after.iter_blocks() {
        if !copy_keys.contains(&element_key(&block.vertices)) {
            for face in mesh_model::hex_face_loops(&block.vertices) {
                faces_of_others.insert(element_key(&face));
            }
        }
    }
    let joined_well: BTreeSet<VertexId> = copies
        .iter()
        .flat_map(mesh_model::hex_face_loops)
        .map(|f| element_key(&f))
        .filter(|key| faces_of_others.contains(key) && !mismatched.contains(key))
        .flatten()
        .collect();
    mismatches
        .iter()
        .flat_map(|m| m.face.iter().copied())
        .filter(|p| !joined_well.contains(p))
        .collect()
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
    copy_from(model, original, source, mappings, tolerance, &[])
}

/// [`commands_to_copy_from`], with no copied point merged that lands within `tolerance` of
/// a position of `apart`.
fn copy_from(
    model: &BlockMeshModel,
    original: &BlockMeshModel,
    source: &ReplicaSource,
    mappings: &[PointMapping],
    tolerance: f64,
    apart: &[DVec3],
) -> Result<Replica, Message<ReportId>> {
    let mut scratch = model.clone();
    let mut replica = Replica::default();
    let mut copied_blocks: Vec<[VertexId; 8]> = Vec::new();
    let mut renamed: BTreeMap<VertexId, VertexId> = BTreeMap::new();
    for (index, mapping) in (0..).zip(mappings) {
        let (commands, new_of, blocks) = lay_out_copy(&mut scratch, source, original, mapping)?;
        let copied = new_of.iter().map(|(from, id)| NewPoint {
            id: *id,
            from: vec![*from],
            index,
        });
        replica.origins.extend(copied);
        let new_points: BTreeSet<VertexId> = new_of.into_values().collect();
        replica.commands.extend(commands);
        let mergeable: BTreeSet<VertexId> = new_points
            .iter()
            .copied()
            .filter(|p| {
                scratch.vertex(*p).is_none_or(|v| {
                    apart
                        .iter()
                        .all(|a| a.distance(v.world_position) > tolerance)
                })
            })
            .collect();
        let merge = merge_coincident_on(&mut scratch, &mergeable, tolerance)?;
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
        let n_same = (scratch.blocks_at(copy[0]).into_iter())
            .filter_map(|id| scratch.block(id))
            .filter(|block| element_key(&block.vertices) == key)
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
    /// Each point that went, and the one it went into.
    pub pairs: Vec<(VertexId, VertexId)>,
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
        pairs: (rest.iter().filter(|other| *other != keep))
            .map(|other| (*other, *keep))
            .collect(),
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
                result.pairs.push((*id, target));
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

    use crate::test_support::model_of;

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

#[cfg(test)]
mod exact_tests {
    use super::*;

    #[test]
    fn quarter_turns_and_a_45_degree_mirror_map_exact_points_exactly() {
        let p = DVec3::new(0.017, 0.0, -0.1);
        let quarter = PointMapping::rotation(DVec3::ZERO, DVec3::Z, std::f64::consts::FRAC_PI_2);
        assert_eq!(quarter.apply(p), DVec3::new(0.0, 0.017, -0.1));
        let mirror = PointMapping::reflection(DVec3::ZERO, DVec3::new(1.0, -1.0, 0.0));
        assert_eq!(mirror.apply(p), DVec3::new(0.0, 0.017, -0.1));
        // Other angles keep their exact matrix.
        let turn = PointMapping::rotation(DVec3::ZERO, DVec3::Z, 0.3);
        assert_eq!(turn.linear.x_axis.x, 0.3f64.cos());
    }
}

#[cfg(test)]
mod mismatch_tests {
    use super::*;

    /// A core of 6 × 10 cells and an outer block on its side along y (10 cells there), as in
    /// the tutorial with the core changed to 6 × 10.
    const CORE_AND_OUTER: &str = "vertices (
        (0 0 0) (1 0 0) (1 1 0) (0 1 0) (0 0 1) (1 0 1) (1 1 1) (0 1 1)
        (2 0 0) (2 1 0) (2 0 1) (2 1 1));
        blocks (hex (0 1 2 3 4 5 6 7) (6 10 1) simpleGrading (1 1 1)
                hex (1 8 9 2 5 10 11 6) (3 10 1) simpleGrading (1 1 1));";

    fn model() -> BlockMeshModel {
        crate::test_support::model_of(CORE_AND_OUTER)
    }

    /// The outer block (the second) mirrored across the 45° plane through the axis.
    fn mirror_outer(model: &BlockMeshModel) -> (ReplicaSource, Replication) {
        let (_, outer) = model.iter_blocks().nth(1).unwrap();
        let source = ReplicaSource::of(model, &outer.vertices.into_iter().collect());
        let replication = Replication::Mirror {
            point: DVec3::ZERO,
            normal: DVec3::new(1.0, -1.0, 0.0),
        };
        (source, replication)
    }

    fn after(model: &BlockMeshModel, commands: &[ModelCommand]) -> BlockMeshModel {
        let mut after = model.clone();
        apply_to_scratch(&mut after, commands).unwrap();
        after
    }

    fn counts(model: &BlockMeshModel) -> Vec<[u32; 3]> {
        model.iter_blocks().map(|(_, b)| b.cells).collect()
    }

    #[test]
    fn a_mirror_onto_a_side_with_other_counts_is_found() {
        let model = model();
        let (source, replication) = mirror_outer(&model);
        let replica = commands_to_replicate(&model, &source, &replication, 1e-9).unwrap();
        let joined = after(&model, &replica.commands);
        let mismatches = cell_mismatches(&joined, &replica.blocks);
        assert_eq!(mismatches.len(), 1, "{mismatches:#?}");
        let m = &mismatches[0];
        let mut copy = m.copy_cells;
        let mut existing = m.existing_cells;
        copy.sort_unstable();
        existing.sort_unstable();
        assert_eq!((copy, existing), ([1, 10], [1, 6]));
    }

    #[test]
    fn adapting_the_copy_or_the_existing_block_makes_the_counts_agree() {
        let model = model();
        let (source, replication) = mirror_outer(&model);
        let replica = commands_to_replicate(&model, &source, &replication, 1e-9).unwrap();
        let joined = after(&model, &replica.commands);

        let fix = commands_to_resolve_mismatches(&joined, &replica.blocks, JoinChoice::AdaptCopy)
            .unwrap();
        let fixed = after(&joined, &fix);
        assert!(cell_mismatches(&fixed, &replica.blocks).is_empty());
        assert_eq!(counts(&fixed)[0], [6, 10, 1], "the core keeps its counts");

        let fix =
            commands_to_resolve_mismatches(&joined, &replica.blocks, JoinChoice::AdaptExisting)
                .unwrap();
        let fixed = after(&joined, &fix);
        assert!(cell_mismatches(&fixed, &replica.blocks).is_empty());
        assert_eq!(
            counts(&fixed)[0],
            [10, 10, 1],
            "the core takes the copy's 10"
        );
    }

    #[test]
    fn a_thin_wall_keeps_the_face_apart() {
        let model = model();
        let (source, replication) = mirror_outer(&model);
        let replica = commands_to_replicate(&model, &source, &replication, 1e-9).unwrap();
        let joined = after(&model, &replica.commands);
        let mismatches = cell_mismatches(&joined, &replica.blocks);
        let apart = points_to_keep_apart(&joined, &replica.blocks, &mismatches);
        assert_eq!(apart.len(), 4, "the four corners of the core's face");
        let walled =
            commands_to_replicate_keeping_apart(&model, &source, &replication, 1e-9, &apart)
                .unwrap();
        let separate = after(&model, &walled.commands);
        assert!(cell_mismatches(&separate, &walled.blocks).is_empty());
        assert_eq!(
            separate.iter_vertices().count(),
            model.iter_vertices().count() + 8,
            "the copy has all eight points of its own"
        );
    }
}
