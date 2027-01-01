//! What the transform tools draw over a pane: pivot, lock, grid, snap and gizmo.

use super::{GRID_HALF_COUNT, LOCK_LINE_WIDTH_PX, PIVOT_MARK_RADIUS_PX, SnapMark};
use crate::app::ViewportApp;
use crate::editing::snap::{coarser_step, is_multiple_of, round_to_step};
use crate::editing::{Axis, PointMap, TransformConstraint};
use crate::viewport::WorldPainter;
use crate::viewport::camera::CameraState;
use crate::viewport::gizmos::transform::{TRANSFORM_GIZMO_RADIUS_PX, axis_colour};
use crate::viewport::panes::PaneId;
use crate::viewport::scene::SELECTION_COLOUR;
use ::geometry::SnapKind;
use glam::DVec3;

/// How strongly the grid line `i` places from the middle one shows.
pub(super) fn faded(i: i32) -> f32 {
    1.0 - i.abs() as f32 / (GRID_HALF_COUNT + 1) as f32
}

/// The marks of a lock: its axes, and the grid of a move along it.
pub(super) struct LockMarks<'a> {
    pub(super) world: &'a WorldPainter<'a>,
    pub(super) pivot: DVec3,
    /// The axes of the transform, as columns.
    pub(super) axes: glam::DMat3,
    /// How far an axis goes to both sides of the pivot.
    pub(super) reach: f64,
    /// The spacing of the grid, and that of its stronger lines.
    pub(super) step: f64,
    pub(super) coarse_step: f64,
}

impl LockMarks<'_> {
    fn draw_axis(&self, axis: Axis, alpha: f32) {
        let along = self.axes.col(axis.index()) * self.reach;
        let stroke = egui::Stroke::new(LOCK_LINE_WIDTH_PX, axis_colour(axis).gamma_multiply(alpha));
        self.world
            .line(self.pivot - along, self.pivot + along, stroke);
    }

    /// The pivot moved along `axis` to the coordinate `value`.
    fn along(&self, axis: Axis, value: f64) -> DVec3 {
        let mut p = self.pivot;
        p[axis.index()] = value;
        p
    }

    /// The grid on a locked axis: ticks across it.
    fn draw_ticks(&self, axis: Axis) {
        let base = round_to_step(self.pivot[axis.index()], self.step);
        let ends = [base, base + self.step].map(|value| self.world.at(self.along(axis, value)));
        let direction = match ends {
            [Some(p), Some(q)] => (q - p).normalized(),
            _ => egui::Vec2::ZERO,
        };
        let across = egui::vec2(-direction.y, direction.x);
        for i in -GRID_HALF_COUNT..=GRID_HALF_COUNT {
            let value = base + f64::from(i) * self.step;
            let Some(at) = self.world.at(self.along(axis, value)) else {
                continue;
            };
            let is_strong = is_multiple_of(value, self.coarse_step);
            let length = if is_strong { 8.0 } else { 4.5 };
            self.world.painter.line_segment(
                [at - across * length, at + across * length],
                egui::Stroke::new(1.6, axis_colour(axis).gamma_multiply(faded(i))),
            );
        }
    }

    /// The grid in a locked plane: the lines spaced along `along` that run in `across`.
    fn draw_grid_lines(&self, along: Axis, across: Axis, ink: egui::Color32) {
        let base = round_to_step(self.pivot[along.index()], self.step);
        let middle = round_to_step(self.pivot[across.index()], self.step);
        let reach = f64::from(GRID_HALF_COUNT) * self.step;
        for i in -GRID_HALF_COUNT..=GRID_HALF_COUNT {
            let value = base + f64::from(i) * self.step;
            let is_strong = is_multiple_of(value, self.coarse_step);
            let alpha = if is_strong { 0.45 } else { 0.2 };
            let [a, b] = [middle - reach, middle + reach].map(|end| {
                let mut p = self.along(along, value);
                p[across.index()] = end;
                p
            });
            let stroke = egui::Stroke::new(1.0, ink.gamma_multiply(alpha * faded(i)));
            self.world.line(a, b, stroke);
        }
    }
}

/// Marks what a drag snapped to: a square on a point, a cross on the grid; on a surface a
/// diamond on a vertex, a triangle on an edge, a circle on a face, with its name.
pub(super) fn draw_snap(world: &WorldPainter, snap: SnapMark) {
    let (SnapMark::Point(target) | SnapMark::Grid(target) | SnapMark::Surface(target, _)) = snap;
    let Some(at) = world.at(target) else {
        return;
    };
    let painter = world.painter;
    let stroke = egui::Stroke::new(1.5, SELECTION_COLOUR);
    let around = |offsets: &[(f32, f32)]| -> Vec<egui::Pos2> {
        (offsets.iter().map(|(x, y)| at + egui::vec2(*x, *y))).collect()
    };
    let kind = match snap {
        SnapMark::Point(_) => {
            let square = egui::Rect::from_center_size(at, egui::vec2(11.0, 11.0));
            painter.rect_stroke(square, 0.0, stroke, egui::StrokeKind::Middle);
            return;
        }
        SnapMark::Grid(_) => {
            let r = 5.0;
            for (x, y) in [(r, r), (r, -r)] {
                painter.line_segment([at - egui::vec2(x, y), at + egui::vec2(x, y)], stroke);
            }
            return;
        }
        SnapMark::Surface(_, kind) => kind,
    };
    let r = 6.5;
    let corners = match kind {
        SnapKind::Vertex => around(&[(-r, 0.0), (0.0, -r), (r, 0.0), (0.0, r)]),
        SnapKind::Edge => around(&[(0.0, -r), (r, r * 0.8), (-r, r * 0.8)]),
        SnapKind::Face => {
            painter.circle_stroke(at, r, stroke);
            Vec::new()
        }
    };
    if !corners.is_empty() {
        painter.add(egui::Shape::closed_line(corners, stroke));
    }
    painter.text(
        at + egui::vec2(r + 4.0, 0.0),
        egui::Align2::LEFT_CENTER,
        kind.label(),
        egui::FontId::proportional(11.0),
        SELECTION_COLOUR,
    );
}

/// The turn of a rotate drag: a wedge at the pivot from the first screen angle to the second.
pub(super) fn draw_turn(
    painter: &egui::Painter,
    at: egui::Pos2,
    radius: f32,
    [start, end]: [f64; 2],
    ink: egui::Color32,
) {
    let n = (((end - start).abs() / 0.05).ceil() as usize).clamp(2, 400);
    let mut wedge = vec![at];
    wedge.extend((0..=n).map(|i| {
        let t = start + (end - start) * i as f64 / n as f64;
        at + egui::vec2(t.cos() as f32, t.sin() as f32) * radius
    }));
    wedge.push(at);
    painter.add(egui::Shape::line(
        wedge,
        egui::Stroke::new(1.2, ink.gamma_multiply(0.6)),
    ));
}

/// The pivot: a ring with a cross through it, filled while it is edited.
pub(super) fn draw_pivot(
    painter: &egui::Painter,
    at: egui::Pos2,
    is_editing: bool,
    ink: egui::Color32,
) {
    if is_editing {
        painter.circle_filled(at, PIVOT_MARK_RADIUS_PX, SELECTION_COLOUR);
    }
    painter.circle_stroke(at, PIVOT_MARK_RADIUS_PX, egui::Stroke::new(1.5, ink));
    let arm = PIVOT_MARK_RADIUS_PX * 1.8;
    for arm in [egui::vec2(arm, 0.0), egui::vec2(0.0, arm)] {
        painter.line_segment([at - arm, at + arm], egui::Stroke::new(1.0, ink));
    }
}

impl ViewportApp {
    /// Draws the pivot, the lock and the gizmo over `pane` (drawn in `rect` by `camera`)
    /// while a transform tool is active: a ring at the pivot in `ink` (filled while editing
    /// it), a line along a locked axis, the two in-plane axes of a locked plane, the grid of
    /// a move, the turn of a rotate drag, and the gizmo with the handle under the cursor (or
    /// grabbed) drawn wider.
    pub(in crate::app) fn draw_transform_marks(
        &self,
        pane: PaneId,
        painter: &egui::Painter,
        camera: &CameraState,
        rect: egui::Rect,
        ink: egui::Color32,
    ) {
        if !self.is_transform_tool_active() {
            return;
        }
        let Some(pivot) = self.transform_pivot() else {
            return;
        };
        let world = WorldPainter::new(painter, camera, rect);
        let constraint = self.effective_constraint();
        let factor = self.metres_per_unit();
        let step = self.grid_step_at(camera, pivot);
        let lock = LockMarks {
            world: &world,
            pivot,
            axes: self.transform_axes(),
            reach: 20.0 * self.scene.size(),
            step,
            coarse_step: coarser_step(step / factor) * factor,
        };
        let shows_grid = self.transform.dialog.snaps_to_grid;
        match constraint {
            TransformConstraint::Free => {}
            TransformConstraint::Axis(axis) => {
                lock.draw_axis(axis, 1.0);
                if shows_grid {
                    lock.draw_ticks(axis);
                }
            }
            TransformConstraint::Plane(normal) => {
                let in_plane: Vec<Axis> = Axis::ALL.into_iter().filter(|a| *a != normal).collect();
                for axis in &in_plane {
                    lock.draw_axis(*axis, 0.5);
                }
                if shows_grid {
                    lock.draw_grid_lines(in_plane[0], in_plane[1], ink);
                    lock.draw_grid_lines(in_plane[1], in_plane[0], ink);
                }
            }
        }
        if let Some(snap) = self.transform.drag.as_ref().and_then(|d| d.snap) {
            draw_snap(&world, snap);
        }
        let Some(at) = world.at(pivot) else {
            return;
        };
        let drag = (self.transform.drag.as_ref()).filter(|d| d.pane == pane);
        if let Some(drag) = drag
            && let (PointMap::Rotate { .. }, Some(last)) = (drag.map, drag.last_screen_angle)
        {
            let radius = TRANSFORM_GIZMO_RADIUS_PX * self.gizmo_scale() * 0.55;
            draw_turn(painter, at, radius, [last - drag.turn, last], ink);
        }
        draw_pivot(painter, at, self.transform.is_pivot_editing, ink);
        if let Some(gizmo) = self.transform_gizmo(pane, rect) {
            let active = match &self.transform.drag {
                Some(drag) => drag.handle,
                None => (self.view.pointer.filter(|(over, _)| *over == pane))
                    .and_then(|(_, pointer)| gizmo.handle_at(pointer)),
            };
            gizmo.draw(painter, ink, active, constraint);
        }
    }
}
