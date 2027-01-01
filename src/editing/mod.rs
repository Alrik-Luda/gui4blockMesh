//! Editing the model, without the GUI. One module per kind of change:
//!
//! - Undo: `history` (model edits and selection changes in one order).
//! - Creating: `create` (vertices, edges and faces), `blocks` (blocks and their cell
//!   counts), `joins` (closing faces and blocks automatically), `templates`.
//! - Changing shape: `transform` (move, rotate, scale about the shared pivot), `snap` (the
//!   move tool's grid), `plane_snap` (onto a plane, and locked there), `merge` (coincident
//!   points), `extrude`, `revolve`, `subdivide` (and join), `split`, `reorder`,
//!   `replicate` (mirror, linear and polar copies), `delete`.
//! - Edges and grading: `edges` (one edge's grading through every block that uses it),
//!   `edge_shapes` (arcs, splines and the rest), `grading` (layouts for the Element
//!   section's block editor).
//! - Names: `patches` (patches and groups), `regions`.
//! - Parametric: `relations` (relations and locks kept through every edit),
//!   `face_relations`, `references` (reference planes and axes), `variables`.
//! - The step tree: `steps` (what was done, carried out again), `step_lanes` (its drawing).
//! - What the side panel shows: `element_info` (one element), `inventory` (all of them).
//!
//! Every change to the model is a list of [`mesh_model::ModelCommand`]s run through
//! [`EditHistory::execute`], which makes it one undoable step; changes of the selection are
//! steps of their own, folded so that only the last one of a run is kept.
//! Plans that build on their own earlier steps (joins, extrusions) are worked out on a copy
//! of the model (`apply_to_scratch`) and come back as further commands of the same step.

pub mod blocks;
pub mod create;
mod curve_cuts;
pub mod delete;
pub mod edge_shapes;
pub mod edges;
pub mod element_info;
pub mod extrude;
pub mod face_relations;
pub mod grading;
pub mod history;
pub mod inventory;
pub mod joins;
pub mod merge;
pub mod patches;
pub mod plane_snap;
pub mod references;
pub mod regions;
pub mod relations;
pub mod reorder;
pub mod replicate;
pub mod revolve;
pub mod snap;
pub mod split;
pub mod step_adjustments;
pub mod step_builds;
pub mod step_changes;
pub mod step_lanes;
pub mod step_marks;
pub mod step_opened;
pub mod step_pieces;
pub mod step_relations;
pub mod step_variables;
pub mod steps;
pub mod subdivide;
pub mod templates;
pub mod transform;
pub mod variables;

pub use self::history::{EditHistory, UndoOutcome};

use mesh_model::{BlockMeshModel, ModelCommand, VertexId};
use text_src::{Message, ReportId};

/// `wanted` if no name `is_taken` says is in use, else the first free of `wanted2`,
/// `wanted3`, …: the one way new names are found (patches, couples).
pub(crate) fn free_name(wanted: &str, is_taken: impl Fn(&str) -> bool) -> String {
    if !is_taken(wanted) {
        return wanted.to_string();
    }
    (2..)
        .map(|k| format!("{wanted}{k}"))
        .find(|name| !is_taken(name))
        .expect("some number is free")
}

/// A patch name not yet in use, from `wanted`.
pub(crate) fn free_patch_name(model: &BlockMeshModel, wanted: &str) -> String {
    free_name(wanted, |name| model.patch(name).is_some())
}

/// Applies `commands` to `scratch`, a copy of the model that a plan is worked out on (the
/// joins after a create command, an extrusion), so each step sees what the earlier ones
/// made. The ids the commands use come from the copy; applying them to the model later
/// reserves them there.
///
/// # Errors
/// The first command that fails, in words.
/// A step with the name `name`, for tests that need steps told apart.
#[cfg(test)]
pub(crate) fn test_step(name: &str) -> Message<text_src::StatusId> {
    Message::new(text_src::status::step::NAMED).with("name", name)
}

/// A point an edit makes, and where it comes from: the points it was made of (one for a copy,
/// the two ends for a cut in an edge) and which of several it is. A step of the step tree
/// knows the point by this when it is done again.
#[derive(Clone, Debug, PartialEq)]
pub struct NewPoint {
    /// The point.
    pub id: VertexId,
    /// The points it was made of, in order of their ids.
    pub from: Vec<VertexId>,
    /// Which one, where several are made of the same points.
    pub index: u32,
}

pub(crate) fn apply_to_scratch(
    scratch: &mut BlockMeshModel,
    commands: &[ModelCommand],
) -> Result<(), Message<ReportId>> {
    for command in commands {
        command.apply(scratch).map_err(|error| error.message())?;
    }
    Ok(())
}
pub use self::transform::{
    Axis, MIN_SCALE_FACTOR, PointMap, TransformConstraint, angle_step, commands_to_move,
    commands_to_transform, drag_point, drag_point_in, rotation_axis, rotation_axis_in,
    scale_factors, selection_pivot, turn_to_angle,
};
