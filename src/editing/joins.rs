//! Closing faces and blocks automatically (a setting, off by default): a new edge that closes
//! loops of three or four edges makes their faces, and a new face that closes a shell makes
//! the block inside, by the rules of the create commands.
//!
//! The joins are worked out on a copy of the model with the create command's own changes
//! applied, and come back as further commands of the same undoable step. Their ids are taken
//! from that copy; running the commands reserves them in the model, so nothing clashes.

use std::collections::BTreeSet;

use mesh_model::compose::commands_to_add_closed_face;
use mesh_model::{BlockMeshModel, FaceKind, ModelCommand, VertexId, loop_normal};

use super::apply_to_scratch;
use super::blocks::{block_from_shell, commands_to_add_block, right_handed, shell_around};

/// What a create command made, for the joins after it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Created {
    /// An edge between these vertices.
    Edge([VertexId; 2]),
    /// A face with this loop.
    Face(Vec<VertexId>),
}

/// The joins after a create command: their commands and what they made.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Joined {
    /// The commands, to run after the create command's own.
    pub commands: Vec<ModelCommand>,
    /// The faces made, as loops.
    pub faces: Vec<Vec<VertexId>>,
    /// The blocks made, as corners in blockMesh's order.
    pub blocks: Vec<[VertexId; 8]>,
}

/// The vertices an edge of `model` joins to `vertex`.
fn neighbours(model: &BlockMeshModel, vertex: VertexId) -> BTreeSet<VertexId> {
    model
        .iter_lines()
        .filter_map(|(_, line)| {
            if line.start == vertex {
                Some(line.end)
            } else if line.end == vertex {
                Some(line.start)
            } else {
                None
            }
        })
        .collect()
}

/// The loops the edge from `a` to `b` closes: three or four vertices joined by edges of
/// `model` around it, that are no face yet. A loop of four with an edge across it (two
/// triangles), loops on a line and loops inside a face (all corners of one face) are left
/// out.
pub fn loops_closed_by_edge(
    model: &BlockMeshModel,
    a: VertexId,
    b: VertexId,
) -> Vec<Vec<VertexId>> {
    let (from_a, from_b) = (neighbours(model, a), neighbours(model, b));
    let mut loops: Vec<Vec<VertexId>> = from_a
        .intersection(&from_b)
        .map(|c| vec![a, b, *c])
        .collect();
    for c in from_b.iter().filter(|c| **c != a) {
        for d in neighbours(model, *c) {
            let is_quad = d != a && d != b && from_a.contains(&d);
            let is_split =
                model.find_line_between(a, *c).is_some() || model.find_line_between(b, d).is_some();
            if is_quad && !is_split {
                loops.push(vec![a, b, *c, d]);
            }
        }
    }
    loops.retain(|loop_ids| {
        let positions: Option<Vec<glam::DVec3>> = loop_ids
            .iter()
            .map(|id| model.vertex(*id).map(|v| v.world_position))
            .collect();
        let is_inside_a_face = model
            .iter_faces()
            .any(|(_, face)| loop_ids.iter().all(|v| face.vertices.contains(v)));
        !is_inside_a_face && positions.as_deref().and_then(loop_normal).is_some()
    });
    loops
}

/// The joins after `commands` (a create command about to make `created`) run on `model`: the
/// faces a new edge closes, then the blocks that each new face (the created one, or those
/// joined) closes, new blocks taking `default_cells` where no neighbour decides.
pub fn joins_after(
    model: &BlockMeshModel,
    commands: &[ModelCommand],
    created: &Created,
    default_cells: u32,
) -> Joined {
    let mut scratch = model.clone();
    let mut joined = Joined::default();
    if apply_to_scratch(&mut scratch, commands).is_err() {
        return joined;
    }
    let new_faces = match created {
        Created::Edge([a, b]) => {
            for loop_ids in loops_closed_by_edge(&scratch, *a, *b) {
                let face_commands =
                    commands_to_add_closed_face(&mut scratch, &loop_ids, FaceKind::Plain);
                if apply_to_scratch(&mut scratch, &face_commands).is_err() {
                    return Joined::default();
                }
                joined.commands.extend(face_commands);
                joined.faces.push(loop_ids);
            }
            joined.faces.clone()
        }
        Created::Face(loop_ids) => vec![loop_ids.clone()],
    };
    for loop_ids in &new_faces {
        let Some(face) = scratch.find_face_by_loop(loop_ids) else {
            continue;
        };
        let Some(shell) = shell_around(&scratch, face) else {
            continue;
        };
        let position = |id: VertexId| scratch.vertex(id).map(|v| v.world_position);
        let Ok(hex) = block_from_shell(&shell).and_then(|hex| right_handed(hex, position)) else {
            continue;
        };
        let block_commands = commands_to_add_block(&mut scratch, hex, default_cells);
        if apply_to_scratch(&mut scratch, &block_commands).is_err() {
            return Joined::default();
        }
        joined.commands.extend(block_commands);
        joined.blocks.push(hex);
    }
    joined
}

#[cfg(test)]
mod tests {
    use super::*;
    use glam::DVec3;
    use mesh_model::{Line, LineShape, Vertex, hex_face_loops};

    /// A model with the unit cube's eight corners (ids in blockMesh order) and the edges
    /// between the corner pairs given.
    fn cube_with_edges(edges: &[(usize, usize)]) -> (BlockMeshModel, Vec<VertexId>) {
        let mut model = BlockMeshModel::new();
        let corners = [
            (0.0, 0.0, 0.0),
            (1.0, 0.0, 0.0),
            (1.0, 1.0, 0.0),
            (0.0, 1.0, 0.0),
            (0.0, 0.0, 1.0),
            (1.0, 0.0, 1.0),
            (1.0, 1.0, 1.0),
            (0.0, 1.0, 1.0),
        ];
        let ids: Vec<VertexId> = corners
            .iter()
            .map(|(x, y, z)| {
                let id = model.allocate_vertex_id();
                ModelCommand::add_vertex(id, Vertex::at(DVec3::new(*x, *y, *z)))
                    .apply(&mut model)
                    .unwrap();
                id
            })
            .collect();
        for (a, b) in edges {
            let id = model.allocate_line_id();
            ModelCommand::add_line(
                id,
                Line {
                    start: ids[*a],
                    end: ids[*b],
                    shape: LineShape::Straight,
                },
            )
            .apply(&mut model)
            .unwrap();
        }
        (model, ids)
    }

    /// The command that adds a straight edge from `a` to `b`.
    fn new_edge(model: &mut BlockMeshModel, a: VertexId, b: VertexId) -> ModelCommand {
        let id = model.allocate_line_id();
        ModelCommand::add_line(
            id,
            Line {
                start: a,
                end: b,
                shape: LineShape::Straight,
            },
        )
    }

    #[test]
    fn the_last_edge_of_a_square_joins_it_into_a_face_and_a_triangle_too() {
        let (mut model, ids) = cube_with_edges(&[(0, 1), (1, 2), (2, 3)]);
        let closing = new_edge(&mut model, ids[3], ids[0]);
        let joined = joins_after(
            &model,
            &[closing],
            &Created::Edge([ids[3], ids[0]]),
            super::super::blocks::NEW_BLOCK_CELLS,
        );
        assert_eq!(joined.faces.len(), 1);
        assert!(mesh_model::is_same_loop(
            &joined.faces[0],
            &[ids[0], ids[1], ids[2], ids[3]]
        ));
        assert!(joined.blocks.is_empty());

        let (mut model, ids) = cube_with_edges(&[(0, 1), (1, 2), (2, 3), (3, 0)]);
        let diagonal = new_edge(&mut model, ids[0], ids[2]);
        let joined = joins_after(
            &model,
            &[diagonal],
            &Created::Edge([ids[0], ids[2]]),
            super::super::blocks::NEW_BLOCK_CELLS,
        );
        assert_eq!(joined.faces.len(), 2, "two triangles, the quad is split");
        assert!(joined.faces.iter().all(|f| f.len() == 3));
    }

    #[test]
    fn the_last_face_of_a_shell_joins_it_into_a_block() {
        let all_edges: Vec<(usize, usize)> = mesh_model::HEX_EDGE_CORNERS
            .iter()
            .map(|[a, b]| (*a, *b))
            .collect();
        let (mut model, ids) = cube_with_edges(&all_edges);
        let corners: [VertexId; 8] = std::array::from_fn(|i| ids[i]);
        let loops = hex_face_loops(&corners);
        for loop_ids in &loops[..5] {
            for command in commands_to_add_closed_face(&mut model, loop_ids, FaceKind::Plain) {
                command.apply(&mut model).unwrap();
            }
        }
        let last = commands_to_add_closed_face(&mut model, &loops[5], FaceKind::Plain);
        let joined = joins_after(
            &model,
            &last,
            &Created::Face(loops[5].clone()),
            super::super::blocks::NEW_BLOCK_CELLS,
        );
        assert_eq!(joined.blocks.len(), 1);
        let mut after = model.clone();
        assert!(apply_to_scratch(&mut after, &last).is_ok());
        assert!(apply_to_scratch(&mut after, &joined.commands).is_ok());
        assert_eq!(after.iter_blocks().count(), 1);
        let block = after.iter_blocks().next().unwrap().1;
        assert_eq!(block.cells, [super::super::blocks::NEW_BLOCK_CELLS; 3]);
    }
}
