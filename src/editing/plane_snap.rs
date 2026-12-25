//! Snapping points onto a plane, and locking them there.
//!
//! Each point moves straight onto the plane (to its foot on it), taking the curves at it
//! along as any move does. Locking adds an "on a plane" relation naming the reference plane,
//! so later edits keep the points on it and moving the plane takes them along.

use std::collections::BTreeSet;

use glam::DVec3;
use mesh_model::{BlockMeshModel, ModelCommand, Relation, VertexId};
use text_src::{Message, ReportId};

use super::apply_to_scratch;
use super::transform::commands_to_move;

/// How far a point may lie from the plane, relative to the model's size, and count as on
/// it already.
const ON_PLANE: f64 = 1e-12;

/// The commands that move `points` of `model` onto the plane through `origin` with unit
/// normal `normal`, and, with `lock` (a reference plane's name), keep them on it. Points on
/// the plane already stay. Returns the commands and how many points moved.
///
/// # Errors
/// The message of a command that fails on the way (a point that is gone).
pub fn commands_to_snap_to_plane(
    model: &BlockMeshModel,
    points: &BTreeSet<VertexId>,
    origin: DVec3,
    normal: DVec3,
    lock: Option<&str>,
) -> Result<(Vec<ModelCommand>, usize), Message<ReportId>> {
    let scale = mesh_model::model_scale(model);
    let mut scratch = model.clone();
    let mut commands = Vec::new();
    let mut n_moved = 0;
    // One point at a time on the model as it is so far, so an edge with both ends moving
    // gets both of its ends' moves.
    for id in points {
        let Some(at) = scratch.vertex(*id).map(|v| v.world_position) else {
            continue;
        };
        let off = (at - origin).dot(normal);
        if off.abs() <= ON_PLANE * scale {
            continue;
        }
        let moves = commands_to_move(&scratch, &BTreeSet::from([*id]), -normal * off);
        apply_to_scratch(&mut scratch, &moves)?;
        commands.extend(moves);
        n_moved += 1;
    }
    if let Some(plane) = lock {
        let mut settings = scratch.settings().clone();
        settings
            .relations
            .push(Relation::on_plane(plane, points.iter().copied().collect()));
        commands.push(ModelCommand::set_settings(settings));
    }
    Ok((commands, n_moved))
}

#[cfg(test)]
mod tests {
    use super::*;
    use mesh_model::{Reference, RelationKind, Vertex};

    #[test]
    fn points_land_on_the_plane_and_a_lock_names_it() {
        let mut model = BlockMeshModel::new();
        let ids: Vec<VertexId> = [DVec3::new(1.0, 2.0, 3.0), DVec3::new(-1.0, 0.0, 0.5)]
            .into_iter()
            .map(|at| {
                let id = model.allocate_vertex_id();
                ModelCommand::add_vertex(id, Vertex::at(at))
                    .apply(&mut model)
                    .unwrap();
                id
            })
            .collect();
        let mut settings = model.settings().clone();
        settings.references = vec![Reference::plane("Plane1", DVec3::Z, DVec3::Z).unwrap()];
        ModelCommand::set_settings(settings)
            .apply(&mut model)
            .unwrap();
        let points: BTreeSet<VertexId> = ids.iter().copied().collect();
        let (commands, n) =
            commands_to_snap_to_plane(&model, &points, DVec3::Z, DVec3::Z, Some("Plane1")).unwrap();
        assert_eq!(n, 2);
        apply_to_scratch(&mut model, &commands).unwrap();
        for id in &ids {
            assert!((model.vertex(*id).unwrap().world_position.z - 1.0).abs() < 1e-12);
        }
        let relation = &model.settings().relations[0];
        assert_eq!(relation.kind, RelationKind::OnPlane);
        assert_eq!(relation.plane.as_deref(), Some("Plane1"));
        assert!(mesh_model::relations::measure::fit_problem(relation, &model).is_none());
    }
}
