//! Editing the model, without the GUI: the undo history (`history`); the transform
//! tools' geometry with their shared pivot (`transform`: move, rotate and scale) and
//! snapping (`snap`); patches and groups (`patches`); and creating geometry: vertices, edges and faces (`create`), blocks and their cell counts (`blocks`),
//! joining automatically (`joins`) and extruding faces (`extrude`); and deleting (`delete`);
//! grading layouts for the Edit block window (`grading`).
//!
//! Every change to the model is a list of [`mesh_model::ModelCommand`]s run through
//! [`EditHistory::execute`], which makes it one undoable step; changes of the selection are
//! steps of their own, folded so that only the last one of a run is kept.
//! Plans that build on their own earlier steps (joins, extrusions) are worked out on a copy
//! of the model (`apply_to_scratch`) and come back as further commands of the same step.

pub mod blocks;
pub mod create;
pub mod delete;
pub mod edge_shapes;
pub mod edges;
pub mod element_info;
pub mod extrude;
pub mod face_relations;
pub mod grading;
pub mod history;
pub mod joins;
pub mod merge;
pub mod patches;
pub mod regions;
pub mod relations;
pub mod reorder;
pub mod replicate;
pub mod snap;
pub mod split;
pub mod subdivide;
pub mod templates;
pub mod transform;

pub use self::history::{EditHistory, UndoOutcome};

use mesh_model::{BlockMeshModel, ModelCommand};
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
    commands_to_transform, drag_point, rotation_axis, scale_factors, selection_pivot,
    turn_to_angle,
};
