//! Deleting (Edit > Delete, `Delete`): what the picked elements take with them.
//!
//! A picked element goes with everything that needs it: a point with its edges, the faces
//! through it and the blocks on it; an edge with the faces it bounds and the blocks along
//! it; a face with the blocks it bounds. A picked block also takes its faces, edges and
//! corners that nothing left uses, so a deleted box is gone completely while a neighbour
//! keeps the face, edges and points it shares; a block that goes only because a part of it
//! was picked leaves its other parts. Deleted faces leave their patches first; the
//! commands remove blocks, then faces, then edges, then points, so each removal finds
//! nothing left that needs it.

use std::collections::BTreeSet;

use mesh_model::{
    BlockId, BlockMeshModel, FaceId, HEX_EDGE_CORNERS, LineId, ModelCommand, VertexId,
    hex_face_loops,
};

use super::patches::commands_to_unassign;
use crate::selection::element_key;

/// What a deletion removes, with its commands.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Deletion {
    /// The commands, as one undoable step.
    pub commands: Vec<ModelCommand>,
    /// Points removed.
    pub n_points: usize,
    /// Edges removed.
    pub n_lines: usize,
    /// Faces removed.
    pub n_faces: usize,
    /// Blocks removed.
    pub n_blocks: usize,
}

impl Deletion {
    /// True if nothing is removed.
    pub fn is_empty(&self) -> bool {
        self.commands.is_empty()
    }
}

/// The two ends of an edge, the lower id first.
fn pair(a: VertexId, b: VertexId) -> (VertexId, VertexId) {
    (a.min(b), a.max(b))
}

/// The sides of a face loop, each as a pair.
fn sides(loop_ids: &[VertexId]) -> Vec<(VertexId, VertexId)> {
    let n = loop_ids.len();
    (0..n)
        .map(|i| pair(loop_ids[i], loop_ids[(i + 1) % n]))
        .filter(|(a, b)| a != b)
        .collect()
}

/// The edges of a block, each as a pair (collapsed ones left out).
fn block_edges(corners: &[VertexId; 8]) -> Vec<(VertexId, VertexId)> {
    HEX_EDGE_CORNERS
        .iter()
        .map(|[a, b]| pair(corners[*a], corners[*b]))
        .filter(|(a, b)| a != b)
        .collect()
}

/// The commands that delete the picked elements of `model` (each kind as selection keys:
/// sorted distinct points) with what they take along (see the module text).
pub fn commands_to_delete(
    model: &BlockMeshModel,
    points: &[Vec<VertexId>],
    lines: &[Vec<VertexId>],
    faces: &[Vec<VertexId>],
    blocks: &[Vec<VertexId>],
) -> Deletion {
    let picked_points: BTreeSet<VertexId> = points.iter().flatten().copied().collect();
    let picked_lines: BTreeSet<(VertexId, VertexId)> = lines
        .iter()
        .filter_map(|key| match key.as_slice() {
            [a, b] => Some(pair(*a, *b)),
            _ => None,
        })
        .collect();
    let picked_faces: BTreeSet<Vec<VertexId>> = faces.iter().map(|k| element_key(k)).collect();
    let picked_blocks: BTreeSet<Vec<VertexId>> = blocks.iter().map(|k| element_key(k)).collect();

    let mut gone_lines: BTreeSet<LineId> = model
        .iter_lines()
        .filter(|(_, l)| {
            picked_points.contains(&l.start)
                || picked_points.contains(&l.end)
                || picked_lines.contains(&pair(l.start, l.end))
        })
        .map(|(id, _)| id)
        .collect();
    let gone_line_pairs: BTreeSet<(VertexId, VertexId)> = gone_lines
        .iter()
        .filter_map(|id| model.line(*id).map(|l| pair(l.start, l.end)))
        .collect();
    let mut gone_faces: BTreeSet<FaceId> = model
        .iter_faces()
        .filter(|(_, f)| {
            picked_faces.contains(&element_key(&f.vertices))
                || f.vertices.iter().any(|v| picked_points.contains(v))
                || sides(&f.vertices)
                    .iter()
                    .any(|s| gone_line_pairs.contains(s))
        })
        .map(|(id, _)| id)
        .collect();
    let gone_face_keys: BTreeSet<Vec<VertexId>> = gone_faces
        .iter()
        .filter_map(|id| model.face(*id).map(|f| element_key(&f.vertices)))
        .collect();
    let gone_blocks: BTreeSet<BlockId> = model
        .iter_blocks()
        .filter(|(_, b)| {
            picked_blocks.contains(&element_key(&b.vertices))
                || b.vertices.iter().any(|v| picked_points.contains(v))
                || block_edges(&b.vertices)
                    .iter()
                    .any(|e| gone_line_pairs.contains(e))
                || hex_face_loops(&b.vertices)
                    .iter()
                    .any(|l| l.len() >= 3 && gone_face_keys.contains(&element_key(l)))
        })
        .map(|(id, _)| id)
        .collect();

    // What the picked blocks leave unused goes too.
    let remaining_blocks: Vec<[VertexId; 8]> = model
        .iter_blocks()
        .filter(|(id, _)| !gone_blocks.contains(id))
        .map(|(_, b)| b.vertices)
        .collect();
    let faces_of_remaining_blocks: BTreeSet<Vec<VertexId>> = remaining_blocks
        .iter()
        .flat_map(hex_face_loops)
        .filter(|l| l.len() >= 3)
        .map(|l| element_key(&l))
        .collect();
    let gone_block_corners: Vec<[VertexId; 8]> = model
        .iter_blocks()
        .filter(|(_, b)| picked_blocks.contains(&element_key(&b.vertices)))
        .map(|(_, b)| b.vertices)
        .collect();
    for corners in &gone_block_corners {
        for loop_ids in hex_face_loops(corners) {
            let key = element_key(&loop_ids);
            if loop_ids.len() >= 3
                && !faces_of_remaining_blocks.contains(&key)
                && let Some(face) = model.find_face_by_loop(&loop_ids)
            {
                gone_faces.insert(face);
            }
        }
    }
    let used_pairs: BTreeSet<(VertexId, VertexId)> = remaining_blocks
        .iter()
        .flat_map(block_edges)
        .chain(
            model
                .iter_faces()
                .filter(|(id, _)| !gone_faces.contains(id))
                .flat_map(|(_, f)| sides(&f.vertices)),
        )
        .collect();
    for corners in &gone_block_corners {
        for edge in block_edges(corners) {
            if !used_pairs.contains(&edge)
                && let Some(line) = model.find_line_between(edge.0, edge.1)
            {
                gone_lines.insert(line);
            }
        }
    }
    let mut gone_points: BTreeSet<VertexId> = picked_points
        .iter()
        .copied()
        .filter(|v| model.vertex(*v).is_some())
        .collect();
    let used_points: BTreeSet<VertexId> = model
        .iter_lines()
        .filter(|(id, _)| !gone_lines.contains(id))
        .flat_map(|(_, l)| [l.start, l.end])
        .chain(remaining_blocks.iter().flatten().copied())
        .chain(
            model
                .iter_faces()
                .filter(|(id, _)| !gone_faces.contains(id))
                .flat_map(|(_, f)| f.vertices.clone()),
        )
        .collect();
    for corner in gone_block_corners.iter().flatten() {
        if !used_points.contains(corner) {
            gone_points.insert(*corner);
        }
    }

    let face_list: Vec<(FaceId, bool)> = gone_faces.iter().map(|f| (*f, false)).collect();
    let mut commands = commands_to_unassign(model, &face_list).commands;
    commands.extend(
        gone_blocks
            .iter()
            .map(|id| ModelCommand::RemoveBlock { id: *id }),
    );
    commands.extend(
        gone_faces
            .iter()
            .map(|id| ModelCommand::RemoveFace { id: *id }),
    );
    commands.extend(
        gone_lines
            .iter()
            .map(|id| ModelCommand::RemoveLine { id: *id }),
    );
    commands.extend(
        gone_points
            .iter()
            .map(|id| ModelCommand::RemoveVertex { id: *id }),
    );
    Deletion {
        commands,
        n_points: gone_points.len(),
        n_lines: gone_lines.len(),
        n_faces: gone_faces.len(),
        n_blocks: gone_blocks.len(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::editing::apply_to_scratch;
    use glam::DVec3;
    use mesh_model::compose::commands_to_add_closed_block;
    use mesh_model::{Block, Grading, Patch, PatchType, Vertex};

    /// Two unit cubes side by side along x (sharing a face), the left one's x- face in patch
    /// `inlet`; the corner ids of both.
    fn two_cubes() -> (BlockMeshModel, [VertexId; 8], [VertexId; 8]) {
        let mut model = BlockMeshModel::new();
        let at = |x: f64, y: f64, z: f64, model: &mut BlockMeshModel| {
            let id = model.allocate_vertex_id();
            ModelCommand::add_vertex(id, Vertex::at(DVec3::new(x, y, z)))
                .apply(model)
                .unwrap();
            id
        };
        let column: Vec<[VertexId; 4]> = (0..3)
            .map(|x| {
                let x = x as f64;
                [
                    at(x, 0.0, 0.0, &mut model),
                    at(x, 1.0, 0.0, &mut model),
                    at(x, 0.0, 1.0, &mut model),
                    at(x, 1.0, 1.0, &mut model),
                ]
            })
            .collect();
        let cube =
            |l: [VertexId; 4], r: [VertexId; 4]| [l[0], r[0], r[1], l[1], l[2], r[2], r[3], l[3]];
        let (left, right) = (cube(column[0], column[1]), cube(column[1], column[2]));
        for corners in [left, right] {
            let block = Block {
                vertices: corners,
                cells: [2, 2, 2],
                grading: Grading::uniform(),
                zone: None,
                name: None,
            };
            let commands = commands_to_add_closed_block(&mut model, block);
            apply_to_scratch(&mut model, &commands).unwrap();
        }
        let inlet = model.find_face_by_loop(&hex_face_loops(&left)[0]).unwrap();
        ModelCommand::add_patch(Patch {
            name: "inlet".into(),
            patch_type: PatchType::Patch,
            faces: vec![inlet],
            groups: Vec::new(),
        })
        .apply(&mut model)
        .unwrap();
        (model, left, right)
    }

    fn after(model: &BlockMeshModel, deletion: &Deletion) -> BlockMeshModel {
        let mut copy = model.clone();
        apply_to_scratch(&mut copy, &deletion.commands).unwrap();
        copy
    }

    #[test]
    fn a_deleted_block_leaves_what_its_neighbour_shares() {
        let (model, left, _) = two_cubes();
        let deletion = commands_to_delete(&model, &[], &[], &[], &[element_key(&left)]);
        assert_eq!(
            (
                deletion.n_blocks,
                deletion.n_faces,
                deletion.n_lines,
                deletion.n_points
            ),
            (1, 5, 8, 4)
        );
        let rest = after(&model, &deletion);
        assert_eq!(rest.iter_blocks().count(), 1);
        assert_eq!(rest.iter_faces().count(), 6);
        assert_eq!(rest.iter_vertices().count(), 8);
        assert!(
            rest.patch("inlet").unwrap().faces.is_empty(),
            "its face left the patch"
        );
    }

    #[test]
    fn a_point_takes_its_edges_faces_and_blocks_and_a_face_its_blocks() {
        let (model, left, right) = two_cubes();
        let shared_corner = left[1];
        let deletion = commands_to_delete(&model, &[vec![shared_corner]], &[], &[], &[]);
        let rest = after(&model, &deletion);
        assert_eq!(rest.iter_blocks().count(), 0, "both blocks used the point");
        assert!(rest.vertex(shared_corner).is_none());
        assert!(rest.vertex(right[2]).is_some(), "other points stay");

        let outer = hex_face_loops(&right)[1].clone();
        let deletion = commands_to_delete(&model, &[], &[], &[outer], &[]);
        let rest = after(&model, &deletion);
        assert_eq!((deletion.n_faces, deletion.n_blocks), (1, 1));
        assert_eq!(rest.iter_blocks().count(), 1);
        assert_eq!(
            rest.iter_lines().count(),
            model.iter_lines().count(),
            "edges stay"
        );
    }
}
