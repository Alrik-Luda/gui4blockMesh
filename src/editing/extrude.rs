//! Extrude: each picked face becomes a new block along its normal.
//!
//! The new block reuses the face's corners; their copies, moved out by the depth, make its
//! outer face. A corner shared by several picked faces gets one copy, moved along the mean
//! of their normals and far enough that every face moves out by the full depth (the copies
//! of a corner of a box move diagonally), so picked faces that share an edge give blocks that
//! share a side face. A face of one block moves away from that block; a loose face toward the
//! viewer; an internal face cannot be extruded. The new blocks take the cell counts of the
//! blocks they share edges with (along the face: those of the block below), 10 across. The
//! picked face becomes internal and leaves its patch; the new outer face takes that patch.
//! A curved edge of a picked face (arc, spline, polyline, B-spline) is copied onto the outer
//! face, moved with its corners, where both corners move by the same offset; where they do
//! not, as at a corner shared by faces at an angle, the copy stays straight.

use std::collections::BTreeMap;

use glam::DVec3;
use mesh_model::{
    BlockMeshModel, FaceId, Line, LineShape, ModelCommand, Vertex, VertexId, loop_normal,
};

use super::apply_to_scratch;
use super::blocks::{commands_to_add_block, right_handed};
use super::patches::{PatchTarget, commands_to_assign};
use super::transform::{PointMap, mapped_shape};
use text_src::{Message, ReportId, report};

/// How far a shared corner may move, in depths, so faces that almost fold onto each other
/// do not send it far away.
const MAX_CORNER_STRETCH: f64 = 3.0;

/// How close the offsets of two corners must be, relative to their length, for an edge
/// between them to move as a whole and keep its curve.
const SAME_OFFSET: f64 = 1e-9;

/// What an extrusion makes.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Extruded {
    /// The commands, as one undoable step.
    pub commands: Vec<ModelCommand>,
    /// The new outer faces, as loops: what is selected afterwards.
    pub outer_faces: Vec<Vec<VertexId>>,
    /// The new blocks, as corners in blockMesh's order.
    pub blocks: Vec<[VertexId; 8]>,
    /// Picked faces left out because two blocks share them already.
    pub n_internal: usize,
    /// Each corner of the picked faces with its copy on the outer faces and the copy's
    /// offset per metre of depth (longer than 1 for a corner shared by several faces).
    pub copies: Vec<ExtrudedCorner>,
    /// The depth it was made with, in metres.
    pub depth: f64,
}

/// A corner of an extrusion: the corner, its copy, and the copy's offset per metre of depth.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ExtrudedCorner {
    /// The corner of the picked face.
    pub corner: VertexId,
    /// Its copy on the outer face.
    pub copy: VertexId,
    /// Where the copy sits from the corner per metre of depth.
    pub per_depth: DVec3,
}

/// The depth of an extrusion as it stands: how far the first copy sits from its corner,
/// along its own line, in metres; `None` if a point is gone.
pub fn current_depth(model: &BlockMeshModel, copies: &[ExtrudedCorner]) -> Option<f64> {
    let first = copies.first()?;
    let base = model.vertex(first.corner)?.world_position;
    let at = model.vertex(first.copy)?.world_position;
    Some((at - base).dot(first.per_depth) / first.per_depth.length_squared())
}

/// The commands that put every copy of an extrusion at `depth` (metres) along its own line
/// from its corner, so corners shared by several faces keep their diagonal; empty for a
/// depth that is not positive or when a point is gone.
pub fn commands_to_set_depth(
    model: &BlockMeshModel,
    copies: &[ExtrudedCorner],
    depth: f64,
) -> Vec<ModelCommand> {
    if depth.is_nan() || depth <= 0.0 {
        return Vec::new();
    }
    let commands: Vec<ModelCommand> = copies
        .iter()
        .filter_map(|c| {
            let base = model.vertex(c.corner)?.world_position;
            let mut moved = model.vertex(c.copy)?.clone();
            moved.world_position = base + c.per_depth * depth;
            Some(ModelCommand::set_vertex(c.copy, moved))
        })
        .collect();
    if commands.len() != copies.len() {
        return Vec::new();
    }
    let mut commands = commands;
    for curve in copied_curves(model, copies, depth) {
        if let Some(id) = model.find_line_between(curve.start, curve.end) {
            commands.push(ModelCommand::set_line(id, curve));
        }
    }
    commands
}

/// The curved edges between corners of an extrusion whose two corners move by the same
/// offset, as the lines their copies take at `depth`: between the copies, the shape moved
/// by that offset. Straight and projected edges are left out: their copies need nothing.
fn copied_curves(model: &BlockMeshModel, copies: &[ExtrudedCorner], depth: f64) -> Vec<Line> {
    let copy_of = |corner: VertexId| copies.iter().find(|c| c.corner == corner);
    model
        .iter_lines()
        .filter_map(|(_, line)| {
            let is_curved = !matches!(
                line.shape,
                LineShape::Straight | LineShape::Project(_) | LineShape::ProjectCurve(_)
            );
            let (start, end) = (copy_of(line.start)?, copy_of(line.end)?);
            let offset = start.per_depth * depth;
            let moves_alike =
                start.per_depth.distance(end.per_depth) <= SAME_OFFSET * start.per_depth.length();
            (is_curved && moves_alike).then(|| Line {
                start: start.copy,
                end: end.copy,
                shape: mapped_shape(&line.shape, &PointMap::Translate(offset))
                    .unwrap_or_else(|| line.shape.clone()),
            })
        })
        .collect()
}

/// The unit normal of `loop_ids` pointing away from the block that uses it, or toward the
/// viewer (along `toward_viewer`) for a loose face; `None` for an internal or flat face.
fn outward_normal(
    model: &BlockMeshModel,
    face: FaceId,
    loop_ids: &[VertexId],
    toward_viewer: DVec3,
) -> Option<DVec3> {
    let positions: Option<Vec<DVec3>> = loop_ids
        .iter()
        .map(|id| model.vertex(*id).map(|v| v.world_position))
        .collect();
    let positions = positions?;
    let normal = loop_normal(&positions)?;
    let centre = positions.iter().sum::<DVec3>() / positions.len() as f64;
    let away = match model.find_blocks_using_face(face).as_slice() {
        [] => toward_viewer,
        [block] => {
            let block = model.block(*block)?;
            let corners: Vec<DVec3> = block
                .vertices
                .iter()
                .filter_map(|id| model.vertex(*id).map(|v| v.world_position))
                .collect();
            centre - corners.iter().sum::<DVec3>() / corners.len().max(1) as f64
        }
        _ => return None,
    };
    Some(if normal.dot(away) < 0.0 {
        -normal
    } else {
        normal
    })
}

/// The commands that extrude `faces` of `model` by `depth` metres (see the module text).
/// `toward_viewer` points from the scene to the eye, for loose faces; new blocks take
/// `default_cells` across where no neighbour decides. A note when none of the faces can be
/// extruded.
pub fn commands_to_extrude(
    model: &BlockMeshModel,
    faces: &[FaceId],
    depth: f64,
    toward_viewer: DVec3,
    default_cells: u32,
) -> Result<Extruded, Message<ReportId>> {
    let no_known = BTreeMap::new();
    commands_to_extrude_onto(model, faces, depth, toward_viewer, default_cells, &no_known)
}

/// [`commands_to_extrude`], the copy of each corner in `known` getting the id it has there
/// (an extrusion done again); the others get new ones.
///
/// # Errors
/// As [`commands_to_extrude`].
pub fn commands_to_extrude_onto(
    model: &BlockMeshModel,
    faces: &[FaceId],
    depth: f64,
    toward_viewer: DVec3,
    default_cells: u32,
    known: &BTreeMap<VertexId, VertexId>,
) -> Result<Extruded, Message<ReportId>> {
    let mut extruded = Extruded {
        depth,
        ..Extruded::default()
    };
    let mut picked: Vec<(FaceId, Vec<VertexId>, DVec3)> = Vec::new();
    for face in faces {
        let Some(loop_ids) = model.face(*face).map(|f| f.vertices.clone()) else {
            continue;
        };
        match outward_normal(model, *face, &loop_ids, toward_viewer) {
            Some(normal) if (3..=4).contains(&loop_ids.len()) => {
                picked.push((*face, loop_ids, normal));
            }
            _ => extruded.n_internal += 1,
        }
    }
    if picked.is_empty() {
        return Err(Message::new(report::extrude::NOTHING_TO_EXTRUDE));
    }
    let mut normals_at: BTreeMap<VertexId, Vec<DVec3>> = BTreeMap::new();
    for (_, loop_ids, normal) in &picked {
        for corner in loop_ids {
            normals_at.entry(*corner).or_default().push(*normal);
        }
    }
    let mut scratch = model.clone();
    let mut copies: BTreeMap<VertexId, VertexId> = BTreeMap::new();
    for (corner, normals) in &normals_at {
        let Some(at) = model.vertex(*corner).map(|v| v.world_position) else {
            continue;
        };
        let sum: DVec3 = normals.iter().sum();
        let direction = sum.try_normalize().unwrap_or(normals[0]);
        let mean_cosine =
            normals.iter().map(|n| n.dot(direction)).sum::<f64>() / normals.len() as f64;
        let stretch = (1.0 / mean_cosine.max(1e-9)).min(MAX_CORNER_STRETCH);
        let id = (known.get(corner).copied()).unwrap_or_else(|| scratch.allocate_vertex_id());
        let per_depth = direction * stretch;
        let command = ModelCommand::add_vertex(id, Vertex::at(at + per_depth * depth));
        apply_to(&mut scratch, std::slice::from_ref(&command))?;
        extruded.commands.push(command);
        extruded.copies.push(ExtrudedCorner {
            corner: *corner,
            copy: id,
            per_depth,
        });
        copies.insert(*corner, id);
    }
    for (face, loop_ids, _) in &picked {
        let outer: Vec<VertexId> = loop_ids.iter().map(|c| copies[c]).collect();
        let hex = match (loop_ids.as_slice(), outer.as_slice()) {
            ([a, b, c, d], [e, f, g, h]) => [*a, *b, *c, *d, *e, *f, *g, *h],
            ([a, b, c], [e, f, g]) => [*a, *b, *c, *a, *e, *f, *g, *e],
            _ => continue,
        };
        let position = |id: VertexId| scratch.vertex(id).map(|v| v.world_position);
        let Ok(hex) = right_handed(hex, position) else {
            continue;
        };
        let patch = model
            .iter_patches()
            .find(|p| p.faces.contains(face))
            .map(|p| p.name.clone());
        let mut commands = commands_to_add_block(&mut scratch, hex, default_cells);
        apply_to(&mut scratch, &commands)?;
        if let (Some(patch), Some(outer_face)) = (patch, scratch.find_face_by_loop(&outer)) {
            let assign = commands_to_assign(
                &scratch,
                &[(outer_face, false)],
                &PatchTarget::Existing(patch),
            )?;
            apply_to(&mut scratch, &assign.commands)?;
            commands.extend(assign.commands);
        }
        extruded.commands.extend(commands);
        extruded.outer_faces.push(outer);
        extruded.blocks.push(hex);
    }
    if extruded.blocks.is_empty() {
        return Err(Message::new(report::extrude::NO_PROPER_BLOCK));
    }
    // Only the edges of the new outer faces: a curved edge between two picked faces (from
    // one side of a block to the other) has corners that are copied but no copy of its own.
    let outer_edges: Vec<[VertexId; 2]> = extruded
        .outer_faces
        .iter()
        .flat_map(|outer| {
            (0..outer.len()).map(move |i| {
                let (a, b) = (outer[i], outer[(i + 1) % outer.len()]);
                if a < b { [a, b] } else { [b, a] }
            })
        })
        .collect();
    let is_outer_edge = |line: &Line| {
        let (a, b) = (line.start, line.end);
        outer_edges.contains(&if a < b { [a, b] } else { [b, a] })
    };
    for curve in copied_curves(model, &extruded.copies, depth)
        .into_iter()
        .filter(is_outer_edge)
    {
        let command = match scratch.find_line_between(curve.start, curve.end) {
            Some(id) => ModelCommand::set_line(id, curve),
            None => ModelCommand::add_line(scratch.allocate_line_id(), curve),
        };
        apply_to(&mut scratch, std::slice::from_ref(&command))?;
        extruded.commands.push(command);
    }
    Ok(extruded)
}

/// Applies `commands` to `scratch`, the copy the extrusion is worked out on; a failure
/// becomes the note.
fn apply_to(
    scratch: &mut BlockMeshModel,
    commands: &[ModelCommand],
) -> Result<(), Message<ReportId>> {
    apply_to_scratch(scratch, commands)
        .map_err(|error| Message::new(report::extrude::FAILED).with_text("error", error))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::editing::blocks::NEW_BLOCK_CELLS;
    use mesh_model::compose::commands_to_add_closed_block;
    use mesh_model::{Block, Grading, Patch, PatchType, hex_face_loops};

    /// A model with one unit cube (cells 4 × 5 × 6) whose top face is in patch `top`.
    fn cube() -> (BlockMeshModel, [VertexId; 8]) {
        let mut model = BlockMeshModel::new();
        let at = [
            (0.0, 0.0, 0.0),
            (1.0, 0.0, 0.0),
            (1.0, 1.0, 0.0),
            (0.0, 1.0, 0.0),
            (0.0, 0.0, 1.0),
            (1.0, 0.0, 1.0),
            (1.0, 1.0, 1.0),
            (0.0, 1.0, 1.0),
        ];
        let ids: [VertexId; 8] = std::array::from_fn(|i| {
            let id = model.allocate_vertex_id();
            let (x, y, z) = at[i];
            ModelCommand::add_vertex(id, Vertex::at(DVec3::new(x, y, z)))
                .apply(&mut model)
                .unwrap();
            id
        });
        let block = Block {
            vertices: ids,
            cells: [4, 5, 6],
            grading: Grading::uniform(),
            zone: None,
            name: None,
        };
        for command in commands_to_add_closed_block(&mut model, block) {
            command.apply(&mut model).unwrap();
        }
        let top = model.find_face_by_loop(&hex_face_loops(&ids)[5]).unwrap();
        ModelCommand::add_patch(Patch {
            name: "top".into(),
            patch_type: PatchType::Patch,
            faces: vec![top],
            groups: Vec::new(),
        })
        .apply(&mut model)
        .unwrap();
        (model, ids)
    }

    fn face(model: &BlockMeshModel, ids: &[VertexId; 8], side: usize) -> FaceId {
        model.find_face_by_loop(&hex_face_loops(ids)[side]).unwrap()
    }

    fn applied(model: &BlockMeshModel, commands: &[ModelCommand]) -> BlockMeshModel {
        let mut after = model.clone();
        apply_to(&mut after, commands).unwrap();
        after
    }

    /// `model` with the line between `a` and `b` curved as an arc through `through`.
    fn with_arc(
        model: &BlockMeshModel,
        a: VertexId,
        b: VertexId,
        through: DVec3,
    ) -> BlockMeshModel {
        let mut model = model.clone();
        let id = model.find_line_between(a, b).expect("the line");
        let (_, line) = model.iter_lines().find(|(i, _)| *i == id).unwrap();
        let curved = Line {
            shape: LineShape::ArcThroughPoint(through),
            ..line.clone()
        };
        ModelCommand::set_line(id, curved)
            .apply(&mut model)
            .unwrap();
        model
    }

    /// The arcs of `model`, by the point each passes through.
    fn arc_points(model: &BlockMeshModel) -> Vec<DVec3> {
        model
            .iter_lines()
            .filter_map(|(_, line)| match line.shape {
                LineShape::ArcThroughPoint(p) => Some(p),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn an_arc_of_the_extruded_face_is_copied_onto_the_new_face_and_follows_the_depth() {
        let (model, ids) = cube();
        let model = with_arc(&model, ids[4], ids[5], DVec3::new(0.5, -0.2, 1.0));
        let top = face(&model, &ids, 5);
        let extruded = commands_to_extrude(&model, &[top], 2.0, DVec3::Z, NEW_BLOCK_CELLS).unwrap();
        let after = applied(&model, &extruded.commands);
        let arcs = arc_points(&after);
        assert_eq!(arcs.len(), 2, "the arc and its copy");
        assert!(
            arcs.iter()
                .any(|p| p.distance(DVec3::new(0.5, -0.2, 3.0)) < 1e-12),
            "the copy is moved out by the depth: {arcs:?}"
        );
        let deeper = applied(
            &after,
            &commands_to_set_depth(&after, &extruded.copies, 1.0),
        );
        let arcs = arc_points(&deeper);
        assert_eq!(arcs.len(), 2);
        assert!(
            arcs.iter()
                .any(|p| p.distance(DVec3::new(0.5, -0.2, 2.0)) < 1e-12),
            "the copy follows a depth typed afterwards: {arcs:?}"
        );
    }

    #[test]
    fn an_arc_between_two_extruded_faces_gets_no_copy() {
        let (model, ids) = cube();
        // The edge from the bottom face to the top face, along z.
        let model = with_arc(&model, ids[0], ids[4], DVec3::new(-0.2, 0.0, 0.5));
        let loops = hex_face_loops(&ids);
        let side = |z: f64| {
            let index = (0..6)
                .find(|&i| {
                    loops[i]
                        .iter()
                        .all(|id| model.vertex(*id).unwrap().world_position.z == z)
                })
                .unwrap();
            face(&model, &ids, index)
        };
        let extruded = commands_to_extrude(
            &model,
            &[side(0.0), side(1.0)],
            1.0,
            DVec3::Z,
            NEW_BLOCK_CELLS,
        )
        .unwrap();
        let after = applied(&model, &extruded.commands);
        assert_eq!(arc_points(&after).len(), 1, "only the original arc");
    }

    #[test]
    fn the_top_face_grows_a_block_above_that_takes_its_counts_and_its_patch() {
        let (model, ids) = cube();
        let top = face(&model, &ids, 5);
        let extruded = commands_to_extrude(&model, &[top], 2.0, DVec3::Z, NEW_BLOCK_CELLS).unwrap();
        let after = applied(&model, &extruded.commands);
        assert_eq!(after.iter_blocks().count(), 2);
        let (_, new_block) = after.iter_blocks().last().unwrap();
        let mut counts = new_block.cells;
        counts.sort();
        assert_eq!(counts, [4, 5, NEW_BLOCK_CELLS]);
        let outer = &extruded.outer_faces[0];
        for corner in outer {
            assert_eq!(after.vertex(*corner).unwrap().world_position.z, 3.0);
        }
        let outer_face = after.find_face_by_loop(outer).unwrap();
        assert_eq!(
            after.patch("top").unwrap().faces,
            [outer_face],
            "the patch moves out"
        );
    }

    #[test]
    fn two_faces_sharing_an_edge_grow_blocks_that_share_a_side_face() {
        let (model, ids) = cube();
        let (top, front) = (face(&model, &ids, 5), face(&model, &ids, 2));
        let extruded =
            commands_to_extrude(&model, &[top, front], 1.0, DVec3::Z, NEW_BLOCK_CELLS).unwrap();
        let after = applied(&model, &extruded.commands);
        assert_eq!(after.iter_blocks().count(), 3);
        assert_eq!(
            after.iter_vertices().count(),
            8 + 6,
            "the shared edge's corners are copied once"
        );
        let shared_corner = after
            .iter_vertices()
            .map(|(_, v)| v.world_position)
            .find(|p| p.y < -0.5 && p.z > 1.5)
            .expect("a corner moved diagonally");
        assert!((shared_corner - DVec3::new(shared_corner.x, -1.0, 2.0)).length() < 1e-12);
        let new_blocks: Vec<_> = after.iter_blocks().skip(1).collect();
        let faces_of = |b: &mesh_model::Block| hex_face_loops(&b.vertices);
        let shares_a_face = faces_of(new_blocks[0].1).iter().any(|a| {
            a.len() == 4
                && faces_of(new_blocks[1].1)
                    .iter()
                    .any(|b| mesh_model::is_same_loop(a, b))
        });
        assert!(shares_a_face);
    }

    #[test]
    fn a_loose_face_grows_toward_the_viewer_and_an_internal_one_not_at_all() {
        let (mut model, ids) = cube();
        let loose: Vec<VertexId> = [(3.0, 0.0), (4.0, 0.0), (4.0, 1.0), (3.0, 1.0)]
            .iter()
            .map(|(x, y)| {
                let id = model.allocate_vertex_id();
                ModelCommand::add_vertex(id, Vertex::at(DVec3::new(*x, *y, 0.0)))
                    .apply(&mut model)
                    .unwrap();
                id
            })
            .collect();
        for command in mesh_model::compose::commands_to_add_closed_face(
            &mut model,
            &loose,
            mesh_model::FaceKind::Plain,
        ) {
            command.apply(&mut model).unwrap();
        }
        let loose_face = model.find_face_by_loop(&loose).unwrap();
        let toward_viewer = -DVec3::Z;
        let extruded =
            commands_to_extrude(&model, &[loose_face], 1.0, toward_viewer, NEW_BLOCK_CELLS)
                .unwrap();
        let after = applied(&model, &extruded.commands);
        for corner in &extruded.outer_faces[0] {
            assert_eq!(after.vertex(*corner).unwrap().world_position.z, -1.0);
        }

        let top = face(&model, &ids, 5);
        let once = applied(
            &model,
            &commands_to_extrude(&model, &[top], 1.0, DVec3::Z, NEW_BLOCK_CELLS)
                .unwrap()
                .commands,
        );
        assert!(commands_to_extrude(&once, &[top], 1.0, DVec3::Z, NEW_BLOCK_CELLS).is_err());
    }

    #[test]
    fn a_new_depth_moves_every_copy_along_its_own_line() {
        let (model, ids) = cube();
        let faces = [face(&model, &ids, 5), face(&model, &ids, 1)];
        let extruded = commands_to_extrude(&model, &faces, 0.5, DVec3::Z, NEW_BLOCK_CELLS).unwrap();
        let model = applied(&model, &extruded.commands);
        assert!((current_depth(&model, &extruded.copies).unwrap() - 0.5).abs() < 1e-12);
        let deeper = applied(
            &model,
            &commands_to_set_depth(&model, &extruded.copies, 1.5),
        );
        assert!((current_depth(&deeper, &extruded.copies).unwrap() - 1.5).abs() < 1e-12);
        for c in &extruded.copies {
            let base = model.vertex(c.corner).unwrap().world_position;
            let was = model.vertex(c.copy).unwrap().world_position - base;
            let now = deeper.vertex(c.copy).unwrap().world_position - base;
            assert!((now - was * 3.0).length() < 1e-12);
        }
        assert!(commands_to_set_depth(&model, &extruded.copies, 0.0).is_empty());
    }
}
