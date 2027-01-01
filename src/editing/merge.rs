//! Merging coincident points automatically: a point dropped exactly onto
//! another, as a `Ctrl` snap does, merges into the one already there. Its lines, faces and
//! blocks move over to that point; a line or face that then duplicates one of the point
//! already there goes, and a face that goes leaves its patch first.
//!
//! The merge is worked out after the move that brought the points together (on a copy of the
//! model with the move applied), so both are one undo step.

use std::collections::BTreeSet;

use mesh_model::compose::{commands_to_remove_vertex, commands_to_replace_vertex};
use mesh_model::{BlockMeshModel, FaceId, ModelCommand, VertexId};

use super::apply_to_scratch;
use crate::selection::element_key;
use text_src::{Message, ReportId, report};

/// What a merge does.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Merge {
    /// The commands, to run after the move on the model the move left.
    pub commands: Vec<ModelCommand>,
    /// Each merged point and the point it went into.
    pub pairs: Vec<(VertexId, VertexId)>,
}

/// The commands that merge point `old` into `target` on `scratch` (and apply them there): the
/// lines, faces and blocks of `old` move over to `target`; a face that then duplicates one
/// already there goes, leaving its patch first; then `old` goes.
///
/// # Errors
/// A block left with fewer than six distinct corners (flatter than a wedge), or a command
/// that cannot run.
pub fn merge_point_into(
    scratch: &mut BlockMeshModel,
    old: VertexId,
    target: VertexId,
) -> Result<Vec<ModelCommand>, Message<ReportId>> {
    let swapped_key = |f: &mesh_model::Face| {
        let swapped: Vec<VertexId> = f
            .vertices
            .iter()
            .map(|v| if *v == old { target } else { *v })
            .collect();
        element_key(&swapped)
    };
    // Faces that collapse to an edge, or would double a face already there, go first, out
    // of their patches; done before the corners change, so undoing never meets a double.
    let faces_of = |point: VertexId| -> Vec<(FaceId, &mesh_model::Face)> {
        (scratch.faces_at(point).into_iter())
            .filter_map(|id| Some((id, scratch.face(id)?)))
            .collect()
    };
    let of_target = faces_of(target);
    let going: BTreeSet<FaceId> = (faces_of(old).into_iter())
        .filter(|(id, f)| {
            let key = swapped_key(f);
            key.len() < 3
                || of_target.iter().any(|(other, g)| {
                    other != id && !g.vertices.contains(&old) && element_key(&g.vertices) == key
                })
        })
        .map(|(id, _)| id)
        .collect();
    let mut commands = Vec::new();
    let is_going = |face: &FaceId| going.contains(face);
    for patch in (scratch.iter_patches()).filter(|patch| patch.faces.iter().any(is_going)) {
        let mut without = patch.clone();
        without.faces.retain(|face| !is_going(face));
        commands.push(ModelCommand::set_patch(without));
    }
    commands.extend((going.iter()).map(|id| ModelCommand::RemoveFace { id: *id }));
    let mut inverses = Vec::new();
    for command in &commands {
        inverses.push(command.apply(scratch).map_err(|error| error.message())?);
    }
    let replacing = commands_to_replace_vertex(scratch, old, target);
    let flattened = replacing.iter().any(|command| match command {
        ModelCommand::SetBlock { block, .. } => {
            block.vertices.iter().collect::<BTreeSet<_>>().len() < 6
        }
        _ => false,
    });
    if flattened {
        for inverse in inverses.iter().rev() {
            inverse.apply(scratch).map_err(|error| error.message())?;
        }
        return Err(Message::new(report::merge::BLOCK_WOULD_COLLAPSE));
    }
    apply_to_scratch(scratch, &replacing)?;
    commands.extend(replacing);
    let removal = commands_to_remove_vertex(scratch, old);
    apply_to_scratch(scratch, &removal)?;
    commands.extend(removal);
    Ok(commands)
}

/// The merge of each of `moved` that sits within `tolerance` (metres) of a point that did not
/// move, into that point, on `model` as the move left it. Moved points that land on each
/// other are not merged (both moved: the user moved them together).
///
/// # Errors
/// A command of the merge that cannot run, in words.
pub fn commands_to_merge_coincident(
    model: &BlockMeshModel,
    moved: &BTreeSet<VertexId>,
    tolerance: f64,
) -> Result<Merge, Message<ReportId>> {
    merge_coincident_on(&mut model.clone(), moved, tolerance)
}

/// [`commands_to_merge_coincident`] on `scratch`, which has the merge afterwards.
///
/// # Errors
/// As [`commands_to_merge_coincident`]; `scratch` may have part of the merge then.
pub fn merge_coincident_on(
    scratch: &mut BlockMeshModel,
    moved: &BTreeSet<VertexId>,
    tolerance: f64,
) -> Result<Merge, Message<ReportId>> {
    let mut merge = Merge::default();
    let stationary: Vec<(VertexId, glam::DVec3)> = scratch
        .iter_vertices()
        .filter(|(id, _)| !moved.contains(id))
        .map(|(id, v)| (id, v.world_position))
        .collect();
    for id in moved {
        let Some(at) = scratch.vertex(*id).map(|v| v.world_position) else {
            continue;
        };
        let Some(&(target, _)) = stationary
            .iter()
            .find(|(_, position)| position.distance(at) <= tolerance)
        else {
            continue;
        };
        merge
            .commands
            .extend(merge_point_into(scratch, *id, target)?);
        merge.pairs.push((*id, target));
    }
    Ok(merge)
}

#[cfg(test)]
mod tests {
    use super::*;
    use dialects::Dialect;

    /// Two unit cubes a little apart in x: the second one's left face is at x = 1.5.
    fn two_cubes_apart() -> BlockMeshModel {
        let text = "vertices ((0 0 0) (1 0 0) (1 1 0) (0 1 0) (0 0 1) (1 0 1) (1 1 1) (0 1 1) \
                    (1.5 0 0) (2.5 0 0) (2.5 1 0) (1.5 1 0) (1.5 0 1) (2.5 0 1) (2.5 1 1) (1.5 1 1)); \
                    blocks (hex (0 1 2 3 4 5 6 7) (2 2 2) simpleGrading (1 1 1) \
                    hex (8 9 10 11 12 13 14 15) (2 2 2) simpleGrading (1 1 1)); \
                    boundary (walls { type wall; faces ((1 2 6 5) (8 12 15 11)); });";
        dialects::openfoam14::OpenFoam14
            .read(text, &foam_dict::NoIncludes)
            .unwrap()
            .model
    }

    #[test]
    fn faces_that_vanish_together_leave_their_patch_together() {
        // Two blocks on top of each other beside two others; the points in the middle come
        // last, and then both faces between them are double.
        let text = "vertices ((0 0 0) (1 0 0) (1 1 0) (0 1 0) (0 0 1) (1 0 1) (1 1 1) (0 1 1) \
                    (0 0 2) (1 0 2) (1 1 2) (0 1 2) \
                    (1 0 0) (2 0 0) (2 1 0) (1 1 0) (2 0 1) (2 1 1) \
                    (1 0 2) (2 0 2) (2 1 2) (1 1 2) (1 0 1) (1 1 1)); \
                    blocks (hex (0 1 2 3 4 5 6 7) (2 2 2) simpleGrading (1 1 1) \
                    hex (4 5 6 7 8 9 10 11) (2 2 2) simpleGrading (1 1 1) \
                    hex (12 13 14 15 22 16 17 23) (2 2 2) simpleGrading (1 1 1) \
                    hex (22 16 17 23 18 19 20 21) (2 2 2) simpleGrading (1 1 1)); \
                    boundary (walls { type wall; faces ((12 22 23 15) (22 18 21 23)); });";
        let mut model = (dialects::openfoam14::OpenFoam14)
            .read(text, &foam_dict::NoIncludes)
            .unwrap()
            .model;
        let ids: BTreeSet<VertexId> = model.iter_vertices().skip(12).map(|(id, _)| id).collect();
        let merge = merge_coincident_on(&mut model, &ids, 1e-9).unwrap();
        assert_eq!(merge.pairs.len(), 6);
        assert!(model.patch("walls").unwrap().faces.is_empty());
    }

    #[test]
    fn points_moved_onto_others_merge_and_the_faces_between_become_one() {
        let mut model = two_cubes_apart();
        let ids: Vec<VertexId> = model.iter_vertices().map(|(id, _)| id).collect();
        let second: BTreeSet<VertexId> = ids[8..].iter().copied().collect();
        let shift = glam::DVec3::new(-0.5, 0.0, 0.0);
        for id in &second {
            let mut v = model.vertex(*id).unwrap().clone();
            v.world_position += shift;
            ModelCommand::set_vertex(*id, v).apply(&mut model).unwrap();
        }
        let merge = commands_to_merge_coincident(&model, &second, 1e-9).unwrap();
        assert_eq!(
            merge.pairs.len(),
            4,
            "the left face of the second cube lands on the first"
        );
        apply_to_scratch(&mut model, &merge.commands).unwrap();
        assert_eq!(model.iter_vertices().count(), 12);
        let shared = element_key(&[ids[1], ids[2], ids[5], ids[6]]);
        let n_shared = model
            .iter_faces()
            .filter(|(_, f)| element_key(&f.vertices) == shared)
            .count();
        assert_eq!(n_shared, 1, "one face between them");
        let walls = model.patch("walls").unwrap();
        assert!(walls.faces.iter().all(|f| model.face(*f).is_some()));
        assert!(
            model
                .iter_blocks()
                .all(|(_, b)| b.vertices.iter().all(|v| model.vertex(*v).is_some()))
        );
        let nothing = commands_to_merge_coincident(&model, &second, 1e-9).unwrap();
        assert!(nothing.pairs.is_empty());
    }
}
