//! Between what is saved (user settings, the per-dictionary view record) and the app's
//! live state: orbit mode, up axis and gizmo choice, the camera and the display options.
//! The storage crate keeps plain values so it does not depend on the viewport.

use glam::{DQuat, DVec3};
use project_storage::{
    DisplayState, OrbitModeSetting, OrientationGizmoSetting, UpAxisSetting, ViewState,
};

use crate::viewport::camera::{
    CameraState, OrbitMode, Projection, UpAxis, orientation_from_angles,
};
use crate::viewport::gizmos::OrientationGizmo;
use crate::viewport::scene::{DisplayMode, ViewOptions};

/// The camera's orbit mode for a stored preference.
pub(super) fn orbit_mode_of(setting: OrbitModeSetting) -> OrbitMode {
    match setting {
        OrbitModeSetting::Trackball => OrbitMode::Trackball,
        OrbitModeSetting::TurntableX => OrbitMode::Turntable(UpAxis::X),
        OrbitModeSetting::TurntableY => OrbitMode::Turntable(UpAxis::Y),
        OrbitModeSetting::TurntableZ => OrbitMode::Turntable(UpAxis::Z),
    }
}

/// The stored preference for an orbit mode.
pub(super) fn orbit_setting_of(orbit_mode: OrbitMode) -> OrbitModeSetting {
    match orbit_mode {
        OrbitMode::Trackball => OrbitModeSetting::Trackball,
        OrbitMode::Turntable(UpAxis::X) => OrbitModeSetting::TurntableX,
        OrbitMode::Turntable(UpAxis::Y) => OrbitModeSetting::TurntableY,
        OrbitMode::Turntable(UpAxis::Z) => OrbitModeSetting::TurntableZ,
    }
}

/// The camera's up axis for a stored preference.
pub(super) fn up_axis_of(setting: UpAxisSetting) -> UpAxis {
    match setting {
        UpAxisSetting::X => UpAxis::X,
        UpAxisSetting::Y => UpAxis::Y,
        UpAxisSetting::Z => UpAxis::Z,
    }
}

/// The orientation gizmo for a stored preference.
pub(super) fn orientation_gizmo_of(setting: OrientationGizmoSetting) -> OrientationGizmo {
    match setting {
        OrientationGizmoSetting::Axes => OrientationGizmo::Axes,
        OrientationGizmoSetting::ViewBall => OrientationGizmo::ViewBall,
    }
}

/// The stored preference for an orientation gizmo.
pub(super) fn orientation_gizmo_setting_of(gizmo: OrientationGizmo) -> OrientationGizmoSetting {
    match gizmo {
        OrientationGizmo::Axes => OrientationGizmoSetting::Axes,
        OrientationGizmo::ViewBall => OrientationGizmoSetting::ViewBall,
    }
}

/// The stored preference for an up axis.
pub(super) fn up_axis_setting_of(up_axis: UpAxis) -> UpAxisSetting {
    match up_axis {
        UpAxis::X => UpAxisSetting::X,
        UpAxis::Y => UpAxisSetting::Y,
        UpAxis::Z => UpAxisSetting::Z,
    }
}

/// The camera and display options as the project record keeps them. The rotation is stored
/// as a quaternion; yaw and pitch of the eye (Y up) are written too, for older versions.
pub(super) fn view_state_of(camera: &CameraState, options: &ViewOptions) -> ViewState {
    let eye = camera.orientation * DVec3::Z;
    ViewState {
        world_target: camera.world_target.to_array(),
        distance: camera.distance,
        yaw_rad: eye.x.atan2(eye.z),
        pitch_rad: eye.y.clamp(-1.0, 1.0).asin(),
        orientation: Some(camera.orientation.to_array()),
        is_orthographic: camera.projection == Projection::Orthographic,
        display: Some(DisplayState {
            mode: options.mode.key().to_string(),
            show_internal_faces: options.show_internal_faces,
            show_divisions: options.show_divisions,
            colours_by_region: options.colours_by_region,
            show_geometry: options.show_geometry,
            show_origin: options.show_origin,
            show_world_axes: options.show_world_axes,
        }),
    }
}

/// The camera a project record describes, orbiting in `orbit_mode` around `up_axis` (a
/// turntable stands it upright). Records from before the rotation was stored give their yaw
/// and pitch.
pub(super) fn camera_of(view: &ViewState, orbit_mode: OrbitMode, up_axis: UpAxis) -> CameraState {
    let orientation = view
        .orientation
        .map(DQuat::from_array)
        .filter(|q| q.is_finite() && q.length() > 0.5)
        .map_or_else(
            || orientation_from_angles(view.yaw_rad, view.pitch_rad),
            DQuat::normalize,
        );
    let mut camera = CameraState {
        world_target: DVec3::from_array(view.world_target),
        distance: view.distance,
        orientation,
        projection: if view.is_orthographic {
            Projection::Orthographic
        } else {
            Projection::Perspective
        },
        orbit_mode: OrbitMode::Trackball,
        up_axis,
    };
    camera.set_orbit_mode(orbit_mode);
    camera
}

/// The display options a project record describes; `current` where it has none.
pub(super) fn options_of(view: &ViewState, current: ViewOptions) -> ViewOptions {
    let Some(display) = &view.display else {
        return current;
    };
    ViewOptions {
        mode: DisplayMode::from_key(&display.mode).unwrap_or(current.mode),
        show_internal_faces: display.show_internal_faces,
        show_divisions: display.show_divisions,
        colours_by_region: display.colours_by_region,
        show_geometry: display.show_geometry,
        show_origin: display.show_origin,
        show_world_axes: display.show_world_axes,
    }
}
