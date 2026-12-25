//! Helpers the unit tests of several components share, so each exists once.

use glam::DVec3;
use mesh_model::BlockMeshModel;

use crate::viewport::camera::{CameraState, StandardView};

/// The model of a blockMeshDict text, read as the program reads it.
pub(crate) fn model_of(text: &str) -> BlockMeshModel {
    use dialects::Dialect as _;
    dialects::openfoam14::OpenFoam14
        .read(text, &foam_dict::NoIncludes)
        .unwrap()
        .model
}

/// The home camera turned to the front view.
pub(crate) fn front_camera() -> CameraState {
    let mut camera = CameraState::home();
    camera.set_standard_view(StandardView::Front);
    camera
}

/// The front view looking at the origin from `distance`.
pub(crate) fn front_camera_at(distance: f64) -> CameraState {
    let mut camera = front_camera();
    camera.world_target = DVec3::ZERO;
    camera.distance = distance;
    camera
}
