//! The handles of the picked edges' control points: drawing, dragging, deleting.

use super::{EdgeEnds, EdgeMenuChoice};
use crate::app::ViewportApp;
use crate::app::live_preview::LivePreview;
use crate::editing::edge_shapes::{
    command_to_set_shape, edge_shape, handle_points, interior_points, with_handle_moved,
};
use crate::editing::step_adjustments::{Adjustment, EdgeFrom, PointEdit, curves_of_commands};
use crate::selection::{ControlPoint, ElementKind};
use crate::viewport::camera::{CameraState, DEFAULT_FOCAL_LENGTH_PX};
use crate::viewport::panes::PaneId;
use crate::viewport::scene::SELECTION_COLOUR;
use crate::viewport::{rect_centre, screen_position};
use diagnostics::Severity;
use glam::{DVec2, DVec3};
use mesh_model::{LineShape, ModelCommand, VertexId};
use text_src::{Message, report, status};

/// A handle being dragged.
#[derive(Clone, Debug)]
pub(in crate::app) struct HandleDrag {
    /// The pane it is dragged in.
    pub(in crate::app) pane: PaneId,
    /// The edge, seen from its first point.
    pub(in crate::app) edge: EdgeEnds,
    /// Which handle.
    pub(in crate::app) index: usize,
    /// The shape when the drag started (seen from the edge's first point).
    pub(in crate::app) shape_at_start: LineShape,
    /// The shape asked for last that the relations allowed.
    pub(in crate::app) shape_now: LineShape,
    /// The shape shown in the model.
    pub(in crate::app) preview: LivePreview,
}

/// Half the width of a handle diamond, in points (times the gizmo size).
pub(super) const HANDLE_HALF_WIDTH_PX: f32 = 5.5;

/// Width of the dashed lines through a spline's points, in points.
pub(super) const GUIDE_WIDTH_PX: f32 = 1.5;

impl ViewportApp {
    /// The picked edges with handles, each from its first point, with the handles.
    pub(in crate::app) fn edges_with_handles(&self) -> Vec<(EdgeEnds, Vec<DVec3>)> {
        let Some(document) = &self.document else {
            return Vec::new();
        };
        // One edge at a time: the edge of the picked control points, else the one picked
        // edge (with nothing else picked).
        let picked_lines = self.pick.selection.explicit(ElementKind::Line);
        let edges: Vec<EdgeEnds> = if let Some(point) = self.pick.selection.control_points().first()
        {
            vec![(point.edge[0], point.edge[1])]
        } else if picked_lines.len() == 1
            && [ElementKind::Point, ElementKind::Face, ElementKind::Block]
                .iter()
                .all(|k| self.pick.selection.explicit(*k).is_empty())
        {
            picked_lines
                .iter()
                .filter_map(|key| match key.as_slice() {
                    [a, b] => Some((*a, *b)),
                    _ => None,
                })
                .collect()
        } else {
            Vec::new()
        };
        edges
            .into_iter()
            .filter_map(|(a, b)| {
                let (start, end, shape) = edge_shape(&document.model, a, b)?;
                let handles = handle_points(start, end, &shape);
                (!handles.is_empty()).then_some(((a, b), handles))
            })
            .collect()
    }

    /// The control points whose handles are drawn inside `area` of the pane drawn in
    /// `rect` with `camera` (for the box tool).
    pub(in crate::app) fn control_points_in(
        &self,
        camera: &CameraState,
        rect: egui::Rect,
        area: egui::Rect,
    ) -> Vec<ControlPoint> {
        self.edges_with_handles()
            .into_iter()
            .flat_map(|((a, b), handles)| {
                handles
                    .into_iter()
                    .enumerate()
                    .filter_map(move |(index, point)| {
                        let screen = screen_position(camera, rect, point)?;
                        area.contains(screen)
                            .then(|| ControlPoint::new(a, b, index))
                    })
            })
            .collect()
    }

    /// The handle under `at` in a pane drawn in `rect` with `camera`, if any.
    pub(super) fn handle_at(
        &self,
        camera: &CameraState,
        rect: egui::Rect,
        at: egui::Pos2,
    ) -> Option<(EdgeEnds, usize, DVec3)> {
        let reach = HANDLE_HALF_WIDTH_PX * self.gizmo_scale() + 3.0;
        let mut best: Option<(f32, (EdgeEnds, usize, DVec3))> = None;
        for (edge, handles) in self.edges_with_handles() {
            for (index, point) in handles.into_iter().enumerate() {
                let Some(screen) = screen_position(camera, rect, point) else {
                    continue;
                };
                let distance = screen.distance(at);
                if distance <= reach && best.as_ref().is_none_or(|(d, _)| distance < *d) {
                    best = Some((distance, (edge, index, point)));
                }
            }
        }
        best.map(|(_, found)| found)
    }

    /// Draws the handles of the picked curved edges: a diamond per interior point, and for
    /// the spline kinds faint lines through the points in order.
    pub(in crate::app) fn draw_edge_handles(
        &self,
        pane: PaneId,
        painter: &egui::Painter,
        camera: &CameraState,
        rect: egui::Rect,
    ) {
        let Some(document) = &self.document else {
            return;
        };
        let screen = |at: DVec3| screen_position(camera, rect, at);
        let hovered = self
            .view
            .pointer
            .filter(|(in_pane, _)| *in_pane == pane)
            .and_then(|(_, at)| self.handle_at(camera, rect, at))
            .map(|(edge, index, _)| (edge, index));
        let dragged = self.edge_tools.drag.as_ref().map(|d| (d.edge, d.index));
        let scale = self.gizmo_scale();
        let outline = egui::Stroke::new(1.5 * scale, egui::Color32::from_black_alpha(200));
        let guide = egui::Stroke::new(GUIDE_WIDTH_PX, SELECTION_COLOUR.gamma_multiply(0.45));
        for ((a, b), handles) in self.edges_with_handles() {
            let Some((start, end, shape)) = edge_shape(&document.model, a, b) else {
                continue;
            };
            if interior_points(&shape).is_some() {
                let mut polygon = vec![start];
                polygon.extend_from_slice(&handles);
                polygon.push(end);
                let points: Option<Vec<egui::Pos2>> = polygon.iter().map(|p| screen(*p)).collect();
                if let Some(points) = points {
                    for pair in points.windows(2) {
                        painter.add(egui::Shape::dashed_line(pair, guide, 4.0, 3.0));
                    }
                }
            }
            for (index, point) in handles.iter().enumerate() {
                let Some(at) = screen(*point) else {
                    continue;
                };
                let is_lit = hovered == Some(((a, b), index)) || dragged == Some(((a, b), index));
                let is_picked = self
                    .pick
                    .selection
                    .contains_control_point(&ControlPoint::new(a, b, index));
                let half =
                    HANDLE_HALF_WIDTH_PX * scale * if is_lit || is_picked { 1.35 } else { 1.0 };
                let corners = vec![
                    at + egui::vec2(0.0, -half),
                    at + egui::vec2(half, 0.0),
                    at + egui::vec2(0.0, half),
                    at + egui::vec2(-half, 0.0),
                ];
                let fill = if is_picked {
                    egui::Color32::WHITE
                } else if is_lit {
                    SELECTION_COLOUR.gamma_multiply(1.4)
                } else {
                    SELECTION_COLOUR
                };
                let outline = if is_picked {
                    egui::Stroke::new(2.0 * scale, SELECTION_COLOUR)
                } else {
                    outline
                };
                painter.add(egui::Shape::convex_polygon(corners, fill, outline));
            }
        }
    }

    /// The handles' part of the mouse in `pane`: a click picks the control point (`Shift`
    /// adds or takes it out); a right-click opens its menu. A drag that starts on a handle
    /// in the select tool slides it along its edge (true while it runs, so nothing else
    /// takes the drag); in a transform tool the handle is picked and the tool moves the
    /// selection as with points, under its locks (false: the tool takes the drag).
    pub(in crate::app) fn handle_edge_handle_drag(
        &mut self,
        pane: PaneId,
        response: &egui::Response,
    ) -> bool {
        let camera = *self.view.panes.camera(pane);
        if response.secondary_clicked()
            && let Some(at) = response.interact_pointer_pos()
            && let Some((edge, index, _)) = self.handle_at(&camera, response.rect, at)
        {
            self.edge_tools.handle_menu = Some((edge, index));
            self.edge_tools.edge_menu = None;
        }
        if response.clicked_by(egui::PointerButton::Primary)
            && let Some(at) = response.interact_pointer_pos()
            && let Some((edge, index, _)) = self.handle_at(&camera, response.rect, at)
        {
            let point = ControlPoint::new(edge.0, edge.1, index);
            if response.ctx.input(|i| i.modifiers.shift) {
                self.pick.selection.toggle_control_point(point);
            } else {
                self.pick.selection.replace_control_points(&[point]);
            }
            return true;
        }
        if response.drag_started_by(egui::PointerButton::Primary)
            && let Some(origin) = response.ctx.input(|i| i.pointer.press_origin())
            && let Some((edge, index, _)) = self.handle_at(&camera, response.rect, origin)
        {
            let point = ControlPoint::new(edge.0, edge.1, index);
            if !self.pick.selection.contains_control_point(&point) {
                self.pick.selection.replace_control_points(&[point]);
            }
            if self.is_transform_tool_active() {
                return false;
            }
            if let Some(document) = &self.document
                && let Some((_, _, shape)) = edge_shape(&document.model, edge.0, edge.1)
            {
                self.edge_tools.drag = Some(HandleDrag {
                    pane,
                    edge,
                    index,
                    shape_now: shape.clone(),
                    shape_at_start: shape,
                    preview: LivePreview::default(),
                });
            }
        }
        let Some(drag) = &self.edge_tools.drag else {
            return false;
        };
        if drag.pane != pane {
            return true;
        }
        if response.dragged_by(egui::PointerButton::Primary)
            && let Some(pointer) = response.interact_pointer_pos()
            && let Some(to) = self.slid_handle(pane, response.rect, pointer)
        {
            self.show_handle_preview(to);
        }
        if response.drag_stopped_by(egui::PointerButton::Primary)
            || !response.ctx.input(|i| i.pointer.primary_down())
        {
            self.finish_handle_drag();
        }
        true
    }

    /// Where the handle slid along its edge goes with the cursor at `pointer`: the point of
    /// the edge's curve (as it was when the drag started) nearest the cursor on screen. An
    /// arc keeps its circle exactly; a spline's curve changes only as its point moves along
    /// it.
    pub(super) fn slid_handle(
        &self,
        pane: PaneId,
        rect: egui::Rect,
        pointer: egui::Pos2,
    ) -> Option<DVec3> {
        let drag = self.edge_tools.drag.as_ref()?;
        let model = &self.document.as_ref()?.model;
        let start = model.vertex(drag.edge.0)?.world_position;
        let end = model.vertex(drag.edge.1)?.world_position;
        let samples = mesh_model::sample_line_shape(start, end, &drag.shape_at_start, 48);
        let camera = self.view.panes.camera(pane);
        let centre = rect_centre(rect);
        let to = DVec2::new(pointer.x as f64, pointer.y as f64);
        let mut best: Option<(f64, DVec3)> = None;
        // Keep away from the ends: a point there would collapse the curve.
        let n = samples.len();
        let inner = &samples[1.min(n)..n.saturating_sub(1).max(1)];
        for pair in inner.windows(2) {
            let (Some(a), Some(b)) = (
                camera.project_world_to_screen(pair[0], centre, DEFAULT_FOCAL_LENGTH_PX),
                camera.project_world_to_screen(pair[1], centre, DEFAULT_FOCAL_LENGTH_PX),
            ) else {
                continue;
            };
            let along = b - a;
            let share = if along.length_squared() > 0.0 {
                ((to - a).dot(along) / along.length_squared()).clamp(0.0, 1.0)
            } else {
                0.0
            };
            let distance = (a + along * share).distance(to);
            if best.is_none_or(|(d, _)| distance < d) {
                best = Some((distance, pair[0].lerp(pair[1], share)));
            }
        }
        let at = best.map(|(_, at)| at)?;
        // On an arc the point goes onto the circle itself, so the arc stays exactly as it is.
        Some(
            match mesh_model::arc_geometry(start, end, &drag.shape_at_start) {
                Some(arc) if arc.rise == 0.0 => {
                    let off = at - arc.centre;
                    let across = off - arc.axis * arc.axis.dot(off);
                    across
                        .try_normalize()
                        .map_or(at, |d| arc.centre + d * arc.radius)
                }
                _ => at,
            },
        )
    }

    /// Shows the dragged handle at `to`: takes the shown shape back and sets the new one
    /// straight in the model (not in the history).
    pub(super) fn show_handle_preview(&mut self, to: DVec3) {
        let policy = self.relation_policy();
        let Some(drag) = &mut self.edge_tools.drag else {
            return;
        };
        let shape = with_handle_moved(&drag.shape_at_start, drag.index, to);
        if shape == drag.shape_now && drag.preview.policy == policy {
            return;
        }
        let Some(document) = &mut self.document else {
            return;
        };
        let was_refused = drag.preview.refusal.is_some();
        drag.preview.take_back(&mut document.model);
        let commands: Vec<ModelCommand> =
            command_to_set_shape(&document.model, drag.edge.0, drag.edge.1, &shape)
                .into_iter()
                .collect();
        if drag.preview.show(&mut document.model, commands, policy) {
            drag.shape_now = shape;
        }
        let refusal = (!was_refused)
            .then(|| drag.preview.refusal.clone())
            .flatten();
        if let Some(refusal) = refusal {
            let text = self.refusal_text(&Message::new(status::step::SHAPE_EDGE), &refusal);
            self.messages.notices.post(Severity::Warning, text);
        }
        if self.has_live_check() {
            self.refresh_scene_and_check();
        } else {
            self.refresh_scene();
        }
    }

    /// Ends a handle drag: the shape (the last the relations allowed) becomes one undo step
    /// ("Shape edge").
    pub(super) fn finish_handle_drag(&mut self) {
        let Some(mut drag) = self.edge_tools.drag.take() else {
            return;
        };
        if let Some(document) = &mut self.document {
            drag.preview.take_back(&mut document.model);
        }
        if drag.shape_now == drag.shape_at_start {
            self.refresh_scene_and_check();
            return;
        }
        let Some(document) = &self.document else {
            return;
        };
        let commands: Vec<ModelCommand> =
            command_to_set_shape(&document.model, drag.edge.0, drag.edge.1, &drag.shape_now)
                .into_iter()
                .collect();
        let label = Message::new(status::step::SHAPE_EDGE);
        let curves = curves_of_commands(&document.model, &commands);
        self.under_policy(drag.preview.policy, |app| {
            app.take_adjustments(label, curves);
        });
        if let Some(refusal) = &drag.preview.refusal {
            let message = Message::new(report::relations::STOPPED_WHERE_ALLOWED).with_text(
                "refusal",
                self.refusal_text(&Message::new(status::step::SHAPE_EDGE), refusal),
            );
            self.messages.notices.post(Severity::Warning, message);
        }
    }

    /// Inserts or deletes a point at handle `index` of `edge`, or flips its arc; one undo
    /// step.
    pub(super) fn change_handle(&mut self, edge: EdgeEnds, index: usize, choice: EdgeMenuChoice) {
        self.take_point_edit(
            edge,
            match choice {
                EdgeMenuChoice::InsertBefore => PointEdit::Insert(index),
                EdgeMenuChoice::InsertAfter => PointEdit::Insert(index + 1),
                EdgeMenuChoice::Delete => PointEdit::Remove(index),
                _ => PointEdit::Flip,
            },
        );
    }

    /// Edit > Delete with only control points picked: they leave their edges (an arc's
    /// point, or a spline's last one, makes the edge straight), one undo step.
    pub(in crate::app) fn delete_control_points(&mut self) {
        let Some(document) = &self.document else {
            return;
        };
        let model = &document.model;
        let picked: Vec<ControlPoint> = self
            .pick
            .selection
            .control_points()
            .iter()
            .copied()
            .collect();
        let mut edges: Vec<[VertexId; 2]> = picked.iter().map(|p| p.edge).collect();
        edges.dedup();
        let mut removed = Vec::new();
        for edge in edges {
            let Some(from) = EdgeFrom::between(model, edge[0], edge[1]) else {
                continue;
            };
            let on_edge = picked.iter().filter(|p| p.edge == edge);
            let indices: Vec<usize> = on_edge.map(|p| p.index).collect();
            removed.push((from, indices));
        }
        let n = picked.len();
        let label = Message::new(status::step::DELETE_CONTROL_POINTS);
        let is_done = self.take_adjustments(label, vec![Adjustment::RemovePoints(removed)]);
        if is_done {
            self.pick.selection.clear();
            self.messages.notices.post(
                Severity::Note,
                Message::new(report::edges::CONTROL_POINTS_DELETED).with_text(
                    "control_points",
                    Message::new(report::count::CONTROL_POINTS).with("n", n),
                ),
            );
        }
    }
}
