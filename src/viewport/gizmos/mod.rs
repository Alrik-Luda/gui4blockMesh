//! The viewport's gizmos: small controls on the controls side that show and steer the camera.
//!
//! - [`axes`]: the axes, three coloured arms that turn with the camera (bottom of the controls
//!   side; always in the side views).
//! - [`ball`]: the view ball, clickable axis bubbles; the 3D view's alternative to the axes.
//! - [`cube`]: the view cube, clickable faces, edges and corners named after the standard views
//!   (top of the controls side, its own on/off switch).
//! - [`transform`]: the gizmo at the pivot of the move, rotate and scale tools, whose handles
//!   lock a drag to an axis or a plane.
//!
//! The cube and the ball report what the user did as a [`GizmoEvent`], and both can carry the
//! two quarter-turn arrows ([`show_turn_arrows`]). All three draw with an orthographic
//! projection of the camera's rotation only, so distance and projection do not change them.

pub mod axes;
pub mod ball;
pub mod cube;
pub mod transform;

use crate::ui::help::HelpHover;
use glam::{DVec2, DVec3};

use super::camera::RollDirection;
use text_src::help;

/// Which orientation gizmo the 3D view shows at the bottom of its controls side.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum OrientationGizmo {
    /// The axes (the default).
    #[default]
    Axes,
    /// The view ball.
    ViewBall,
}

/// What the user did with a navigation gizmo (the view cube or the view ball) this frame.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum GizmoEvent {
    /// Look at the target from this direction (from the target toward the eye; components are
    /// -1, 0 or 1).
    LookFrom(DVec3),
    /// Turn the view a quarter turn.
    Roll(RollDirection),
    /// Orbit by this mouse movement, in pixels.
    Orbit(DVec2),
}

/// Draws a quarter-turn arrow in `rect`: an arc around its middle with a head at its end.
fn draw_turn_arrow(
    painter: &egui::Painter,
    rect: egui::Rect,
    direction: RollDirection,
    stroke: egui::Stroke,
) {
    let centre = rect.center();
    let radius = rect.width().min(rect.height()) * 0.32;
    let (start, end): (f32, f32) = match direction {
        RollDirection::Clockwise => (-200.0_f32.to_radians(), 20.0_f32.to_radians()),
        RollDirection::CounterClockwise => (20.0_f32.to_radians(), -200.0_f32.to_radians()),
    };
    let at = |angle: f32| centre + egui::vec2(angle.cos(), angle.sin()) * radius;
    let n_steps = 14;
    let points: Vec<egui::Pos2> = (0..=n_steps)
        .map(|i| at(start + (end - start) * i as f32 / n_steps as f32))
        .collect();
    painter.add(egui::Shape::line(points, stroke));
    let tip = at(end);
    let tangent = (at(end) - at(end - (end - start).signum() * 0.2)).normalized();
    let side = egui::vec2(-tangent.y, tangent.x);
    let head = radius * 0.6;
    painter.add(egui::Shape::convex_polygon(
        vec![
            tip + tangent * head * 0.6,
            tip - tangent * head * 0.4 + side * head * 0.5,
            tip - tangent * head * 0.4 - side * head * 0.5,
        ],
        stroke.color,
        egui::Stroke::NONE,
    ));
}

/// Draws the two quarter-turn arrows at the ends of `row` (counter-clockwise on the left,
/// clockwise on the right) and returns the one clicked this frame, if any. `id` must be
/// unique per gizmo and pane.
pub fn show_turn_arrows(
    ui: &mut egui::Ui,
    id: egui::Id,
    row: egui::Rect,
    painter: &egui::Painter,
) -> Option<RollDirection> {
    let size = egui::Vec2::splat(row.height());
    let visuals = ui.visuals().clone();
    let mut clicked = None;
    for (rect, direction, name) in [
        (
            egui::Rect::from_min_size(row.min, size),
            RollDirection::CounterClockwise,
            "counter_clockwise",
        ),
        (
            egui::Rect::from_min_size(row.right_top() - egui::vec2(size.x, 0.0), size),
            RollDirection::Clockwise,
            "clockwise",
        ),
    ] {
        let response = ui.interact(rect, id.with(name), egui::Sense::click());
        let colour = if response.hovered() {
            visuals.selection.stroke.color
        } else {
            visuals.text_color().gamma_multiply(0.7)
        };
        draw_turn_arrow(painter, rect, direction, egui::Stroke::new(1.5, colour));
        let tip_id = match direction {
            RollDirection::Clockwise => help::view_gizmos::TURN_CLOCKWISE,
            RollDirection::CounterClockwise => help::view_gizmos::TURN_COUNTER_CLOCKWISE,
        };
        if response.help(tip_id).clicked() {
            clicked = Some(direction);
        }
    }
    clicked
}
