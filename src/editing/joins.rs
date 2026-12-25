//! Closing faces and blocks automatically (a setting, off by default): a new edge that closes
//! loops of three or four edges makes their faces, and a new face that closes a shell makes
//! the block inside, by the rules of the create commands.
//!
//! Each becomes a step of its own, done together with the create command's
//! ([`super::steps::plan_steps`]); here are the loops an edge closes.

use std::collections::BTreeSet;

use mesh_model::{BlockMeshModel, VertexId, loop_normal};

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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::editing::apply_to_scratch;
    use crate::editing::blocks::NEW_BLOCK_CELLS;
    use crate::editing::steps::{NewSteps, StepAction, StepCorner, plan_steps};
    use crate::selection::ElementKind;
    use glam::DVec3;
    use mesh_model::compose::commands_to_add_closed_face;
    use mesh_model::{FaceKind, Line, LineShape, ModelCommand, Vertex, hex_face_loops};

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

    /// The step that joins `a` and `b`.
    fn new_edge(a: VertexId, b: VertexId) -> StepAction {
        StepAction::Edge {
            corners: [a, b].map(StepCorner::picked),
        }
    }

    /// The faces and blocks among the elements `new` made after its first step.
    fn closed(new: &NewSteps, wanted: ElementKind) -> Vec<Vec<VertexId>> {
        assert!(new.steps[1..].iter().all(|step| step.is_automatic));
        new.steps[1..]
            .iter()
            .flat_map(|step| step.elements(&BlockMeshModel::new()))
            .filter(|(kind, _)| *kind == wanted)
            .flat_map(|(_, elements)| elements)
            .collect()
    }

    #[test]
    fn the_last_edge_of_a_square_joins_it_into_a_face_and_a_triangle_too() {
        let (model, ids) = cube_with_edges(&[(0, 1), (1, 2), (2, 3)]);
        let new = plan_steps(
            &model,
            new_edge(ids[3], ids[0]),
            true,
            NEW_BLOCK_CELLS,
            Default::default(),
        )
        .unwrap();
        let faces = closed(&new, ElementKind::Face);
        assert_eq!(faces.len(), 1);
        assert!(mesh_model::is_same_loop(
            &faces[0],
            &[ids[0], ids[1], ids[2], ids[3]]
        ));
        assert!(closed(&new, ElementKind::Block).is_empty());

        let (model, ids) = cube_with_edges(&[(0, 1), (1, 2), (2, 3), (3, 0)]);
        let new = plan_steps(
            &model,
            new_edge(ids[0], ids[2]),
            true,
            NEW_BLOCK_CELLS,
            Default::default(),
        )
        .unwrap();
        let faces = closed(&new, ElementKind::Face);
        assert_eq!(faces.len(), 2, "two triangles, the quad is split");
        assert!(faces.iter().all(|f| f.len() == 3));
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
        let last = StepAction::Face {
            corners: loops[5].iter().copied().map(StepCorner::picked).collect(),
            edges: Vec::new(),
        };
        let new = plan_steps(&model, last, true, NEW_BLOCK_CELLS, Default::default()).unwrap();
        assert_eq!(closed(&new, ElementKind::Block).len(), 1);
        apply_to_scratch(&mut model, &new.commands).unwrap();
        assert_eq!(model.iter_blocks().count(), 1);
        let block = model.iter_blocks().next().unwrap().1;
        assert_eq!(block.cells, [NEW_BLOCK_CELLS; 3]);
    }
}
