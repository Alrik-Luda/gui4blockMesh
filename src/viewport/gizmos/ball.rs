//! The view ball: a disc with six axis bubbles that turns with the camera, in place of the
//! axes gizmo at the bottom of the controls side of the 3D view (the user's choice).
//!
//! Where the view cube speaks in view names around the up axis, the ball speaks in world
//! axes. The positive axes are solid, coloured (X red, Y green, Z blue) and labelled, with a
//! line from the middle; the negative axes are paler and unlabelled. Nearer bubbles are drawn
//! over farther ones. Clicking a bubble looks from that axis toward the target; clicking the
//! one already looked from looks from the opposite side. Dragging the disc orbits. When the
//! view cube is hidden, the two quarter-turn arrows sit above the ball instead.
//!
//! Like the axes gizmo, the ball uses only the camera's rotation.

use crate::ui::help::HelpHover;
use glam::{DVec2, DVec3};
use text_src::{HelpMessage, help};

use super::axes::axis_colour;
use super::{GizmoEvent, show_turn_arrows};
use crate::editing::Axis;
use crate::ui::overlay::{OverlayEdge, OverlayLayout, OverlaySide};
use crate::viewport::camera::CameraState;

/// Diameter of the ball's disc, in points.
pub const VIEW_BALL_SIZE_PX: f32 = 92.0;
/// Height of the row of turn arrows above the ball when it carries them, in points.
pub const VIEW_BALL_ARROW_ROW_PX: f32 = 20.0;
/// Distance of a bubble from the middle when its axis lies in the screen plane, in points.
const ARM_LENGTH_PX: f32 = 32.0;
/// Radius of an axis bubble, in points.
const BUBBLE_RADIUS_PX: f32 = 9.0;

/// One bubble of the ball, placed for a camera.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Bubble {
    axis: Axis,
    /// +1 for the positive end of the axis, -1 for the negative.
    sign: f64,
    /// Offset from the middle of the ball, in points (screen Y down).
    offset: egui::Vec2,
    /// Depth along the viewing direction; larger is farther.
    depth: f64,
}

impl Bubble {
    /// The world direction the bubble stands for.
    fn direction(&self) -> DVec3 {
        self.axis.vector() * self.sign
    }
}

/// The six bubbles for `camera` with arms magnified by `scale`, far to near (the drawing
/// order).
fn bubbles(camera: &CameraState, scale: f32) -> Vec<Bubble> {
    let basis = camera.compute_basis();
    let mut bubbles: Vec<Bubble> = Axis::ALL
        .into_iter()
        .flat_map(|axis| [(axis, 1.0), (axis, -1.0)])
        .map(|(axis, sign)| {
            let direction = axis.vector() * sign;
            let screen = DVec2::new(direction.dot(basis.right), -direction.dot(basis.up));
            Bubble {
                axis,
                sign,
                offset: egui::vec2(screen.x as f32, screen.y as f32) * ARM_LENGTH_PX * scale,
                depth: direction.dot(basis.forward),
            }
        })
        .collect();
    bubbles.sort_by(|a, b| b.depth.total_cmp(&a.depth));
    bubbles
}

/// The bubble under `pointer` (the nearest one where they overlap) with bubbles of
/// `radius`, if any.
fn bubble_at(
    bubbles: &[Bubble],
    centre: egui::Pos2,
    pointer: egui::Pos2,
    radius: f32,
) -> Option<Bubble> {
    bubbles
        .iter()
        .rev()
        .find(|b| (centre + b.offset).distance(pointer) <= radius)
        .copied()
}

/// The direction a click on `bubble` looks from: its own, or the opposite one when the camera
/// already looks from there.
fn look_from(camera: &CameraState, bubble: &Bubble) -> DVec3 {
    let direction = bubble.direction();
    if camera.compute_eye_direction().dot(direction) > 1.0 - 1.0e-6 {
        -direction
    } else {
        direction
    }
}

/// Draws the view ball at the bottom of the controls side (with the turn arrows above it if
/// `has_turn_arrows`) and returns what the user did with it this frame. `id` must be unique
/// per pane.
pub fn show_view_ball(
    ui: &mut egui::Ui,
    id: egui::Id,
    camera: &CameraState,
    overlay: &mut OverlayLayout,
    has_turn_arrows: bool,
) -> Option<GizmoEvent> {
    let scale = overlay.gizmo_scale();
    let (size, radius) = (VIEW_BALL_SIZE_PX * scale, BUBBLE_RADIUS_PX * scale);
    let arrow_row = if has_turn_arrows {
        VIEW_BALL_ARROW_ROW_PX * scale
    } else {
        0.0
    };
    let place = overlay.place(
        OverlaySide::Controls,
        OverlayEdge::Bottom,
        egui::vec2(size, size + arrow_row),
    );
    let painter = ui.painter_at(place.expand(2.0));
    let mut event = None;
    if has_turn_arrows
        && let Some(direction) = show_turn_arrows(
            ui,
            id.with("arrows"),
            egui::Rect::from_min_size(place.min, egui::vec2(place.width(), arrow_row)),
            &painter,
        )
    {
        event = Some(GizmoEvent::Roll(direction));
    }

    let disc = egui::Rect::from_min_max(place.min + egui::vec2(0.0, arrow_row), place.max);
    let centre = disc.center();
    let response = ui.interact(disc, id.with("ball"), egui::Sense::click_and_drag());
    let bubbles = bubbles(camera, scale);
    let hovered = response
        .hover_pos()
        .filter(|_| !response.dragged())
        .and_then(|p| bubble_at(&bubbles, centre, p, radius));

    let visuals = ui.visuals().clone();
    if response.hovered() || response.dragged() {
        painter.circle_filled(
            centre,
            size / 2.0,
            visuals.widgets.hovered.bg_fill.gamma_multiply(0.6),
        );
    }
    let dark_ink = egui::Color32::from_gray(20);
    for bubble in &bubbles {
        let at = centre + bubble.offset;
        let colour = axis_colour(bubble.axis);
        let is_hovered = hovered.as_ref() == Some(bubble);
        if bubble.sign > 0.0 {
            painter.line_segment([centre, at], egui::Stroke::new(2.0 * scale, colour));
            painter.circle_filled(at, radius, colour);
            painter.text(
                at,
                egui::Align2::CENTER_CENTER,
                bubble.axis.label(),
                egui::FontId::proportional(11.0 * scale),
                dark_ink,
            );
        } else {
            painter.circle_filled(at, radius, colour.gamma_multiply(0.35));
            painter.circle_stroke(at, radius, egui::Stroke::new(1.0, colour));
        }
        if is_hovered {
            painter.circle_stroke(
                at,
                radius + 1.5,
                egui::Stroke::new(1.5, visuals.text_color()),
            );
        }
    }
    if let Some(bubble) = hovered {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        let sign = if bubble.sign > 0.0 { "+" } else { "−" };
        response.clone().help_message(
            &HelpMessage::new(help::view_gizmos::LOOK_FROM)
                .with("sign", sign)
                .with("axis", bubble.axis.label()),
        );
    }

    if response.dragged() {
        let delta = response.drag_delta();
        event = Some(GizmoEvent::Orbit(DVec2::new(
            delta.x as f64,
            delta.y as f64,
        )));
    } else if response.clicked()
        && let Some(bubble) = response
            .interact_pointer_pos()
            .and_then(|p| bubble_at(&bubbles, centre, p, radius))
    {
        event = Some(GizmoEvent::LookFrom(look_from(camera, &bubble)));
    }
    event
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::viewport::camera::StandardView;

    fn front_camera() -> CameraState {
        let mut camera = CameraState::home();
        camera.set_standard_view(StandardView::Front);
        camera
    }

    #[test]
    fn the_bubbles_sit_where_their_axes_point_and_the_nearest_is_drawn_last() {
        let bubbles = bubbles(&front_camera(), 1.0);
        let plus_x = bubbles
            .iter()
            .find(|b| b.axis == Axis::X && b.sign > 0.0)
            .unwrap();
        assert_eq!(plus_x.offset, egui::vec2(ARM_LENGTH_PX, 0.0));
        let plus_y = bubbles
            .iter()
            .find(|b| b.axis == Axis::Y && b.sign > 0.0)
            .unwrap();
        assert_eq!(plus_y.offset, egui::vec2(0.0, -ARM_LENGTH_PX));
        let last = bubbles.last().unwrap();
        assert_eq!(
            (last.axis, last.sign),
            (Axis::Z, 1.0),
            "+Z faces the viewer"
        );
    }

    #[test]
    fn a_click_looks_from_the_axis_and_again_from_the_opposite_side() {
        let camera = front_camera();
        let bubbles = bubbles(&camera, 1.0);
        let centre = egui::pos2(100.0, 100.0);
        let on_x = bubble_at(
            &bubbles,
            centre,
            egui::pos2(100.0 + ARM_LENGTH_PX, 101.0),
            BUBBLE_RADIUS_PX,
        )
        .unwrap();
        assert_eq!(look_from(&camera, &on_x), DVec3::X);
        let on_middle = bubble_at(&bubbles, centre, centre, BUBBLE_RADIUS_PX).unwrap();
        assert_eq!(
            (on_middle.axis, on_middle.sign),
            (Axis::Z, 1.0),
            "+Z hides -Z behind it"
        );
        assert_eq!(
            look_from(&camera, &on_middle),
            -DVec3::Z,
            "already looking from +Z: the back"
        );
        assert_eq!(
            bubble_at(&bubbles, centre, egui::pos2(120.0, 120.0), BUBBLE_RADIUS_PX),
            None
        );
    }
}
