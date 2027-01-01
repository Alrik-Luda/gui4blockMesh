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

use std::collections::BTreeMap;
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
    let keys = |picked: &[Vec<VertexId>]| picked.iter().map(|k| element_key(k)).collect();
    let picked = Picked {
        points: points.iter().flatten().copied().collect(),
        lines: (lines.iter())
            .filter_map(|key| match key.as_slice() {
                [a, b] => Some(pair(*a, *b)),
                _ => None,
            })
            .collect(),
        faces: keys(faces),
        blocks: keys(blocks),
    };
    let mut gone = Gone::with(model, &picked);
    gone.take_unused(model, &picked);
    gone.into_deletion(model)
}

/// What was picked for deletion.
struct Picked {
    points: BTreeSet<VertexId>,
    lines: BTreeSet<(VertexId, VertexId)>,
    faces: BTreeSet<Vec<VertexId>>,
    blocks: BTreeSet<Vec<VertexId>>,
}

/// What a deletion takes away.
struct Gone {
    points: BTreeSet<VertexId>,
    lines: BTreeSet<LineId>,
    faces: BTreeSet<FaceId>,
    blocks: BTreeSet<BlockId>,
}

impl Gone {
    /// What was picked, and what cannot be there without it: edges without their ends, faces
    /// without their sides, blocks without their faces.
    fn with(model: &BlockMeshModel, picked: &Picked) -> Self {
        let has_picked_point =
            |points: &[VertexId]| (points.iter()).any(|point| picked.points.contains(point));
        let lines: BTreeMap<LineId, (VertexId, VertexId)> = (model.iter_lines())
            .map(|(id, line)| (id, pair(line.start, line.end)))
            .filter(|(_, (a, b))| has_picked_point(&[*a, *b]) || picked.lines.contains(&(*a, *b)))
            .collect();
        let gone_pairs: BTreeSet<(VertexId, VertexId)> = lines.values().copied().collect();
        let faces: BTreeMap<FaceId, Vec<VertexId>> = (model.iter_faces())
            .map(|(id, face)| (id, face, element_key(&face.vertices)))
            .filter(|(_, face, key)| {
                picked.faces.contains(key)
                    || has_picked_point(&face.vertices)
                    || (sides(&face.vertices).iter()).any(|side| gone_pairs.contains(side))
            })
            .map(|(id, _, key)| (id, key))
            .collect();
        let gone_keys: BTreeSet<&Vec<VertexId>> = faces.values().collect();
        let blocks = (model.iter_blocks())
            .filter(|(_, block)| {
                picked.blocks.contains(&element_key(&block.vertices))
                    || has_picked_point(&block.vertices)
                    || (block_edges(&block.vertices).iter()).any(|edge| gone_pairs.contains(edge))
                    || (face_keys(&block.vertices).iter()).any(|key| gone_keys.contains(key))
            })
            .map(|(id, _)| id)
            .collect();
        Self {
            points: (picked.points.iter().copied())
                .filter(|v| model.vertex(*v).is_some())
                .collect(),
            lines: lines.into_keys().collect(),
            faces: faces.into_keys().collect(),
            blocks,
        }
    }

    /// Takes what the picked blocks leave unused too: their faces, edges and points that
    /// nothing else needs.
    fn take_unused(&mut self, model: &BlockMeshModel, picked: &Picked) {
        let staying: Vec<[VertexId; 8]> = (model.iter_blocks())
            .filter(|(id, _)| !self.blocks.contains(id))
            .map(|(_, block)| block.vertices)
            .collect();
        let going: Vec<[VertexId; 8]> = (model.iter_blocks())
            .filter(|(_, block)| picked.blocks.contains(&element_key(&block.vertices)))
            .map(|(_, block)| block.vertices)
            .collect();
        let used: BTreeSet<Vec<VertexId>> = staying.iter().flat_map(face_keys).collect();
        for points in going.iter().flat_map(hex_face_loops) {
            if !used.contains(&element_key(&points))
                && let Some(face) = model.find_face_by_loop(&points)
            {
                self.faces.insert(face);
            }
        }
        let loops: Vec<&Vec<VertexId>> = (model.iter_faces())
            .filter(|(id, _)| !self.faces.contains(id))
            .map(|(_, face)| &face.vertices)
            .collect();
        let used: BTreeSet<(VertexId, VertexId)> = (staying.iter().flat_map(block_edges))
            .chain(loops.iter().flat_map(|points| sides(points)))
            .collect();
        for edge in going.iter().flat_map(block_edges) {
            if !used.contains(&edge)
                && let Some(line) = model.find_line_between(edge.0, edge.1)
            {
                self.lines.insert(line);
            }
        }
        let used: BTreeSet<VertexId> = (model.iter_lines())
            .filter(|(id, _)| !self.lines.contains(id))
            .flat_map(|(_, line)| [line.start, line.end])
            .chain(staying.iter().flatten().copied())
            .chain(loops.iter().flat_map(|points| points.iter().copied()))
            .collect();
        let corners = going.iter().flatten().copied();
        self.points.extend(corners.filter(|v| !used.contains(v)));
    }

    /// The commands that take it all away, blocks first.
    fn into_deletion(self, model: &BlockMeshModel) -> Deletion {
        let faces: Vec<(FaceId, bool)> = self.faces.iter().map(|id| (*id, false)).collect();
        let mut commands = commands_to_unassign(model, &faces).commands;
        commands.extend((self.blocks.iter()).map(|id| ModelCommand::RemoveBlock { id: *id }));
        commands.extend((self.faces.iter()).map(|id| ModelCommand::RemoveFace { id: *id }));
        commands.extend((self.lines.iter()).map(|id| ModelCommand::RemoveLine { id: *id }));
        commands.extend((self.points.iter()).map(|id| ModelCommand::RemoveVertex { id: *id }));
        Deletion {
            commands,
            n_points: self.points.len(),
            n_lines: self.lines.len(),
            n_faces: self.faces.len(),
            n_blocks: self.blocks.len(),
        }
    }
}

/// The keys of a block's faces (those collapsed to an edge left out).
fn face_keys(corners: &[VertexId; 8]) -> Vec<Vec<VertexId>> {
    (hex_face_loops(corners).iter())
        .filter(|points| points.len() >= 3)
        .map(|points| element_key(points))
        .collect()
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
