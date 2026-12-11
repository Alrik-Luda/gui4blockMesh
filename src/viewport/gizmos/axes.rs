//! Axis compass: a small set of X/Y/Z axes that turns with the viewport camera.
//!
//! The gizmo sits at the bottom of the controls side of the viewport and is drawn with an
//! orthographic projection, so its shape depends only on the camera rotation, never on
//! distance or projection.

use glam::DVec2;

use crate::editing::Axis;
use crate::ui::overlay::{OverlayEdge, OverlayLayout, OverlaySide};
use crate::viewport::camera::CameraState;

/// Pixel length of a full axis arm.
pub const AXES_GIZMO_ARM_LENGTH_PX: f32 = 36.0;
/// Half the size of the square the gizmo needs, arms and labels included, in pixels.
pub const AXES_GIZMO_HALF_SIZE_PX: f32 = 50.0;

/// The colour of a world axis, as CAD programs paint them: X red, Y green, Z blue. Every
/// gizmo, lock line and dialog field uses this one palette.
pub fn axis_colour(axis: Axis) -> egui::Color32 {
    match axis {
        Axis::X => egui::Color32::from_rgb(230, 70, 70),
        Axis::Y => egui::Color32::from_rgb(90, 190, 90),
        Axis::Z => egui::Color32::from_rgb(80, 130, 240),
    }
}

/// Screen-space result for one axis.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AxisScreenArm {
    /// Which axis this arm belongs to.
    pub axis: Axis,
    /// Unit-length-scaled screen offset of the positive tip (screen Y grows downward).
    pub screen_offset: DVec2,
    /// Depth along the viewing direction: larger means farther from the viewer.
    pub view_depth: f64,
}

/// Computes the three axis arms for `camera`, sorted far to near (draw in this order).
///
/// `screen_offset` has length 1 when the axis lies in the screen plane and 0 when it points
/// straight at or away from the viewer.
pub fn compute_axis_arms(camera: &CameraState) -> [AxisScreenArm; 3] {
    let basis = camera.compute_basis();
    let mut arms = Axis::ALL.map(|axis| {
        let direction = axis.vector();
        AxisScreenArm {
            axis,
            screen_offset: DVec2::new(direction.dot(basis.right), -direction.dot(basis.up)),
            view_depth: direction.dot(basis.forward),
        }
    });
    arms.sort_by(|a, b| b.view_depth.total_cmp(&a.view_depth));
    arms
}

/// Draws the axis compass at the bottom of the controls side of the viewport, magnified by
/// the overlay's gizmo scale.
pub fn draw_axes_gizmo(
    camera: &CameraState,
    painter: &egui::Painter,
    overlay: &mut OverlayLayout,
) -> egui::Rect {
    let scale = overlay.gizmo_scale();
    let place = overlay.place(
        OverlaySide::Controls,
        OverlayEdge::Bottom,
        egui::Vec2::splat(2.0 * AXES_GIZMO_HALF_SIZE_PX * scale),
    );
    let origin = place.center();
    for arm in compute_axis_arms(camera) {
        let offset = egui::vec2(arm.screen_offset.x as f32, arm.screen_offset.y as f32)
            * AXES_GIZMO_ARM_LENGTH_PX
            * scale;
        let tip = origin + offset;
        let color = axis_colour(arm.axis);
        painter.line_segment([origin, tip], egui::Stroke::new(2.5 * scale, color));
        painter.circle_filled(tip, 3.5 * scale, color);
        painter.text(
            tip + label_push(offset) * scale,
            egui::Align2::CENTER_CENTER,
            arm.axis.label(),
            egui::FontId::proportional(13.0 * scale),
            color,
        );
    }
    place
}

/// Pushes the label slightly beyond the tip, away from the origin.
fn label_push(offset: egui::Vec2) -> egui::Vec2 {
    if offset.length() < 1.0 {
        egui::vec2(0.0, -12.0)
    } else {
        offset.normalized() * 12.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::viewport::camera::StandardView;

    fn arm(camera: &CameraState, axis: Axis) -> AxisScreenArm {
        *compute_axis_arms(camera)
            .iter()
            .find(|a| a.axis == axis)
            .unwrap()
    }

    #[test]
    fn front_view_shows_x_right_y_up_and_z_toward_viewer() {
        let mut camera = CameraState::home();
        camera.set_standard_view(StandardView::Front);
        let x = arm(&camera, Axis::X);
        let y = arm(&camera, Axis::Y);
        let z = arm(&camera, Axis::Z);
        assert!((x.screen_offset - DVec2::new(1.0, 0.0)).length() < 1e-12);
        assert!((y.screen_offset - DVec2::new(0.0, -1.0)).length() < 1e-12);
        assert!(z.screen_offset.length() < 1e-12);
        assert!(z.view_depth < 0.0, "+Z must point toward the viewer");
    }

    #[test]
    fn arms_are_sorted_far_to_near() {
        let arms = compute_axis_arms(&CameraState::home());
        assert!(arms[0].view_depth >= arms[1].view_depth);
        assert!(arms[1].view_depth >= arms[2].view_depth);
    }
}
