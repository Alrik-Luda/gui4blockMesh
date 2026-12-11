//! The Replicate window (Mesh > Replicate > Mirror…, Linear…, Polar…) and the Merge points
//! window (Mesh > Merge points…).
//!
//! Replicate copies what is selected ([`ReplicaSource`]) and previews the copies as faint
//! lines in the viewport while the window is open; Apply makes them one undo step and
//! selects them. The mirror plane and the polar axis go through a point the user types, puts
//! at the pivot, or drags by its round handle in the viewport, and the direction turns by
//! dragging the square handle at the tip of its arrow; a polar axis can also come from one
//! picked edge (a straight edge's line, an arc's axis). Merge points merges the selected
//! points into one, or every pair closer than a tolerance.

use crate::ui::help::HelpHover;
use std::collections::BTreeSet;

use glam::DVec3;
use mesh_model::{VertexId, sample_line_shape};

use super::ViewportApp;
use super::transform::SHARED_POSITION_TOLERANCE;
use crate::editing::replicate::{
    MergeTarget, ReplicaSource, Replication, axis_of_edge, commands_to_merge_points,
    commands_to_merge_within, commands_to_remove_original, commands_to_replicate, extent_along,
    full_circle_angle,
};
use crate::selection::{ElementKind, Selection, element_key};
use crate::viewport::camera::{CameraState, DEFAULT_FOCAL_LENGTH_PX};
use crate::viewport::panes::PaneId;
use crate::viewport::scene::SELECTION_COLOUR;
use crate::viewport::screen_position;
use diagnostics::Severity;
use text_src::{Message, help, labels, report, status};

/// Radius of the handles of the plane's or axis's point and tip, in pixels.
const HANDLE_RADIUS_PX: f32 = 7.0;
/// Half the side of the drawn mirror plane, as a share of the model's size.
pub(super) const PLANE_HALF_SHARE: f64 = 0.35;
/// Half the length of the drawn polar axis, as a share of the model's size.
const AXIS_HALF_SHARE: f64 = 0.6;
/// Most copies a pattern makes.
const MAX_COPIES: u32 = 500;

/// Which replication the window sets up.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum ReplicateMode {
    /// One mirror image.
    Mirror,
    /// Copies along a direction.
    Linear,
    /// Copies about an axis.
    Polar,
}

impl ReplicateMode {
    /// Its name.
    fn label(self) -> &'static str {
        match self {
            ReplicateMode::Mirror => text_src::label(labels::tools::MIRROR),
            ReplicateMode::Linear => text_src::label(labels::tools::LINEAR),
            ReplicateMode::Polar => text_src::label(labels::tools::POLAR),
        }
    }
}

/// A direction picked from the world axes, the view, or typed.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum DirectionChoice {
    /// A world axis.
    Axis(usize),
    /// Typed components.
    Typed(DVec3),
}

impl DirectionChoice {
    /// The unit direction (X for a typed zero).
    pub(super) fn vector(self) -> DVec3 {
        match self {
            DirectionChoice::Axis(i) => DVec3::AXES[i],
            DirectionChoice::Typed(v) => v.try_normalize().unwrap_or(DVec3::X),
        }
    }
}

/// The Replicate window's state.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct ReplicateWindow {
    /// The replication.
    pub(super) mode: ReplicateMode,
    /// What is copied, fixed when the window opens.
    pub(super) source: ReplicaSource,
    /// The plane's or the axis's point (metres).
    pub(super) point: DVec3,
    /// The mirror normal, the linear direction or the polar axis.
    pub(super) direction: DirectionChoice,
    /// Mirror: remove the original after copying.
    pub(super) removes_original: bool,
    /// Linear and polar: how many copies.
    pub(super) copies: u32,
    /// Linear: the copies start where the one before ends.
    pub(super) is_one_instance: bool,
    /// Linear: the spacing (metres) otherwise.
    pub(super) spacing: f64,
    /// Polar: copies around the full circle.
    pub(super) is_full_circle: bool,
    /// Polar: the angle between copies (degrees) otherwise.
    pub(super) angle_deg: f64,
    /// Polar: the edge the axis came from, if any.
    pub(super) axis_edge: Option<(VertexId, VertexId)>,
    /// The handle being dragged in the view, if any.
    pub(super) grabbed: Option<ReplicateHandle>,
}

/// The two handles of the mirror plane and the polar axis in the view.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum ReplicateHandle {
    /// The point the plane or axis goes through: dragging moves it in the view plane.
    Point,
    /// The tip of the normal or axis arrow: dragging turns the direction.
    Tip,
}

/// The Merge points window's state.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct MergeWindow {
    /// The selected points.
    pub(super) points: Vec<VertexId>,
    /// 0: keep one point where it is (`kept`), 1: the centroid, 2: a typed position,
    /// 3: every pair within the tolerance.
    pub(super) how: usize,
    /// The point kept where it is.
    pub(super) kept: usize,
    /// The typed position (metres).
    pub(super) position: DVec3,
    /// The tolerance (metres).
    pub(super) tolerance: f64,
}

/// Three fields for a position or vector shown in `factor` metres per unit.
pub(super) fn vector_fields(ui: &mut egui::Ui, value: &mut DVec3, factor: f64, unit: &str) {
    ui.horizontal(|ui| {
        for (i, axis) in ["x", "y", "z"].iter().enumerate() {
            ui.label(*axis);
            let mut shown = value[i] / factor;
            if ui
                .add(
                    egui::DragValue::new(&mut shown)
                        .speed(0.01)
                        .max_decimals(6)
                        .suffix(format!(" {unit}")),
                )
                .changed()
            {
                value[i] = shown * factor;
            }
        }
    });
}

/// The direction row: X, Y, Z or typed.
pub(super) fn direction_row(ui: &mut egui::Ui, label: &str, direction: &mut DirectionChoice) {
    ui.horizontal(|ui| {
        ui.label(label);
        for (i, name) in ["X", "Y", "Z"].iter().enumerate() {
            if ui
                .selectable_label(*direction == DirectionChoice::Axis(i), *name)
                .clicked()
            {
                *direction = DirectionChoice::Axis(i);
            }
        }
        let is_typed = matches!(direction, DirectionChoice::Typed(_));
        if ui.selectable_label(is_typed, "typed").clicked() && !is_typed {
            *direction = DirectionChoice::Typed(direction.vector());
        }
    });
    if let DirectionChoice::Typed(vector) = direction {
        vector_fields(ui, vector, 1.0, "");
    }
}

impl ViewportApp {
    /// The tolerance of shared positions in the open model: its size times a tiny share.
    pub(super) fn shared_position_tolerance(&self) -> f64 {
        let size = self
            .scene
            .bounds()
            .map_or(1.0, |(min, max)| (max - min).length().max(1e-6));
        size * SHARED_POSITION_TOLERANCE
    }

    /// Mesh > Replicate > `mode`…: opens the window on what is selected; with exactly one
    /// edge picked among other elements, a polar pattern takes its axis from that edge and
    /// copies the rest. A note if nothing is selected.
    pub(super) fn open_replicate_window(&mut self, mode: ReplicateMode) {
        let Some(document) = &self.document else {
            return;
        };
        let lines = self.selection.explicit(ElementKind::Line);
        let mut axis_edge = None;
        let mut points: BTreeSet<VertexId> = self.selection.points().clone();
        if mode == ReplicateMode::Polar
            && let [line] = lines.iter().collect::<Vec<_>>().as_slice()
            && let [a, b] = line.as_slice()
        {
            let others: BTreeSet<VertexId> =
                [ElementKind::Point, ElementKind::Face, ElementKind::Block]
                    .iter()
                    .flat_map(|kind| self.selection.explicit(*kind).iter().flatten().copied())
                    .collect();
            if !others.is_empty() {
                axis_edge = Some((*a, *b));
                points = others;
            }
        }
        let source = ReplicaSource::of(&document.model, &points);
        if source.is_empty() {
            self.notices.post(
                Severity::Note,
                Message::new(report::replicate::SELECT_TO_REPLICATE),
            );
            return;
        }
        let pivot = self.resting_pivot().unwrap_or(DVec3::ZERO);
        let mut window = ReplicateWindow {
            mode,
            source,
            point: pivot,
            direction: DirectionChoice::Axis(if mode == ReplicateMode::Polar { 2 } else { 0 }),
            removes_original: false,
            copies: if mode == ReplicateMode::Polar { 3 } else { 2 },
            is_one_instance: true,
            spacing: 0.0,
            is_full_circle: true,
            angle_deg: 90.0,
            axis_edge,
            grabbed: None,
        };
        if let Some((a, b)) = axis_edge
            && let Some((point, direction)) = axis_of_edge(&document.model, a, b)
        {
            window.point = point;
            window.direction = DirectionChoice::Typed(direction);
        }
        window.spacing = extent_along(&document.model, &window.source.points, DVec3::X);
        self.close_tool_windows();
        self.replicate_window = Some(window);
    }

    /// True while a mesh tool's window is open (Replicate, Merge points, Split, Non-conformal
    /// couples, Templates, Reorder vertices); `Esc` closes it.
    pub(super) fn has_tool_window(&self) -> bool {
        self.replicate_window.is_some()
            || self.merge_window.is_some()
            || self.split_window.is_some()
            || self.couples_window.is_some()
            || self.template_window.is_some()
            || self.reorder_window.is_some()
    }

    /// Closes the windows that edit one element or tool, so one opens at a time.
    pub(super) fn close_tool_windows(&mut self) {
        self.block_window = None;
        self.edge_window = None;
        self.face_window = None;
        self.replicate_window = None;
        self.merge_window = None;
        self.split_window = None;
        self.couples_window = None;
        self.template_window = None;
        self.reorder_window = None;
    }

    /// The replication the window describes.
    fn replication_of(&self, window: &ReplicateWindow) -> Replication {
        let direction = window.direction.vector();
        match window.mode {
            ReplicateMode::Mirror => Replication::Mirror {
                point: window.point,
                normal: direction,
            },
            ReplicateMode::Linear => Replication::Linear {
                direction,
                spacing: if window.is_one_instance {
                    self.document.as_ref().map_or(0.0, |d| {
                        extent_along(&d.model, &window.source.points, direction)
                    })
                } else {
                    window.spacing
                },
                copies: window.copies,
            },
            ReplicateMode::Polar => Replication::Polar {
                point: window.point,
                direction,
                angle: if window.is_full_circle {
                    full_circle_angle(window.copies)
                } else {
                    window.angle_deg.to_radians()
                },
                copies: window.copies,
            },
        }
    }

    /// The Replicate window: the mode, its settings, Apply and Cancel.
    pub(super) fn show_replicate_window(
        &mut self,
        ctx: &egui::Context,
        dock: Option<&mut egui::Ui>,
    ) {
        let Some(mut window) = self.replicate_window.clone() else {
            return;
        };
        let unit = self.unit_label();
        let factor = self.metres_per_unit();
        let pivot = self.resting_pivot();
        let n_source = (window.source.blocks.len(), window.source.points.len());
        let (mut is_open, mut is_applied, mut is_cancelled) = (true, false, false);
        super::side_panel::dialog_frame(
            ctx,
            dock,
            text_src::label(labels::tools::PATTERN),
            egui::Id::new("replicate_window"),
            &mut is_open,
            egui::Align2::RIGHT_BOTTOM,
            |ui| {
                crate::ui::help::window_area(ui, text_src::help::replicate::WINDOW);
                ui.horizontal(|ui| {
                    for mode in [
                        ReplicateMode::Mirror,
                        ReplicateMode::Linear,
                        ReplicateMode::Polar,
                    ] {
                        ui.selectable_value(&mut window.mode, mode, mode.label());
                    }
                });
                ui.label(
                    egui::RichText::new(
                        Message::new(status::window::replicate::COPIES)
                            .with_text(
                                "blocks",
                                Message::new(report::count::BLOCKS).with("n", n_source.0),
                            )
                            .with_text(
                                "points",
                                Message::new(report::count::POINTS).with("n", n_source.1),
                            )
                            .resolve(),
                    )
                    .small()
                    .weak(),
                );
                ui.separator();
                let point_rows = |ui: &mut egui::Ui, window: &mut ReplicateWindow, what: &str| {
                    ui.horizontal(|ui| {
                        ui.label(what);
                        if ui
                            .add_enabled(
                                pivot.is_some(),
                                egui::Button::new(text_src::label(labels::common::AT_PIVOT)),
                            )
                            .help(help::replicate::DIRECTION_HANDLE)
                            .clicked()
                            && let Some(pivot) = pivot
                        {
                            window.point = pivot;
                        }
                    });
                    vector_fields(ui, &mut window.point, factor, &unit);
                };
                match window.mode {
                    ReplicateMode::Mirror => {
                        direction_row(
                            ui,
                            text_src::label(labels::replicate::PLANE_NORMAL),
                            &mut window.direction,
                        );
                        point_rows(
                            ui,
                            &mut window,
                            text_src::label(labels::replicate::PLANE_THROUGH),
                        );
                        ui.checkbox(
                            &mut window.removes_original,
                            text_src::label(labels::replicate::REMOVE_ORIGINAL),
                        );
                    }
                    ReplicateMode::Linear => {
                        direction_row(
                            ui,
                            text_src::label(labels::replicate::DIRECTION),
                            &mut window.direction,
                        );
                        ui.horizontal(|ui| {
                            ui.label(text_src::label(labels::replicate::COPIES));
                            ui.add(egui::DragValue::new(&mut window.copies).range(1..=MAX_COPIES));
                        });
                        ui.checkbox(
                            &mut window.is_one_instance,
                            text_src::label(labels::replicate::ONE_INSTANCE_APART),
                        )
                        .help(help::replicate::ONE_INSTANCE);
                        if !window.is_one_instance {
                            ui.horizontal(|ui| {
                                ui.label(text_src::label(labels::replicate::SPACING));
                                let mut shown = window.spacing / factor;
                                if ui
                                    .add(
                                        egui::DragValue::new(&mut shown)
                                            .speed(0.01)
                                            .max_decimals(6)
                                            .suffix(format!(" {unit}")),
                                    )
                                    .changed()
                                {
                                    window.spacing = shown * factor;
                                }
                            });
                        }
                    }
                    ReplicateMode::Polar => {
                        if window.axis_edge.is_some() {
                            ui.label(
                                egui::RichText::new(text_src::label(
                                    labels::replicate::AXIS_FROM_PICKED_EDGE,
                                ))
                                .small()
                                .weak(),
                            );
                        }
                        direction_row(
                            ui,
                            text_src::label(labels::replicate::AXIS),
                            &mut window.direction,
                        );
                        point_rows(
                            ui,
                            &mut window,
                            text_src::label(labels::replicate::AXIS_THROUGH),
                        );
                        ui.horizontal(|ui| {
                            ui.label(text_src::label(labels::replicate::COPIES));
                            ui.add(egui::DragValue::new(&mut window.copies).range(1..=MAX_COPIES));
                        });
                        ui.checkbox(
                            &mut window.is_full_circle,
                            text_src::label(labels::replicate::FULL_CIRCLE),
                        )
                        .help(help::replicate::FULL_CIRCLE);
                        if !window.is_full_circle {
                            ui.horizontal(|ui| {
                                ui.label(text_src::label(labels::common::ANGLE));
                                ui.add(
                                    egui::DragValue::new(&mut window.angle_deg)
                                        .range(-360.0..=360.0)
                                        .speed(0.5)
                                        .suffix("°"),
                                );
                            });
                        }
                    }
                }
                ui.horizontal(|ui| {
                    is_applied = ui.button(text_src::label(labels::common::APPLY)).clicked();
                    is_cancelled = ui.button(text_src::label(labels::common::CANCEL)).clicked();
                });
            },
        );
        if !is_open || is_cancelled {
            self.replicate_window = None;
            return;
        }
        self.replicate_window = Some(window);
        if is_applied {
            self.apply_replicate_window();
        }
    }

    /// Applies the Replicate window as one undo step and selects the copies; the window
    /// closes. A problem leaves it open with a warning.
    pub(super) fn apply_replicate_window(&mut self) {
        let (Some(window), Some(document)) = (self.replicate_window.clone(), &self.document) else {
            return;
        };
        let replication = self.replication_of(&window);
        let tolerance = self.shared_position_tolerance();
        let model = &document.model;
        // What is left of the source after an undo or redo while the window was open.
        let mut window = window;
        window.source = ReplicaSource::of(model, &window.source.points);
        if window.source.is_empty() {
            self.replicate_window = None;
            self.notices.post(
                Severity::Note,
                Message::new(report::replicate::REPLICATE_SOURCE_GONE),
            );
            return;
        }
        let mut replica =
            match commands_to_replicate(model, &window.source, &replication, tolerance) {
                Ok(replica) => replica,
                Err(problem) => {
                    self.notices.post(
                        Severity::Warning,
                        Message::new(report::replicate::NOT_REPLICATED)
                            .with_text("problem", problem),
                    );
                    return;
                }
            };
        if window.mode == ReplicateMode::Mirror && window.removes_original {
            let mut after = model.clone();
            if crate::editing::apply_to_scratch(&mut after, &replica.commands).is_ok() {
                let removal = commands_to_remove_original(&after, &window.source, &replica);
                replica.commands.extend(removal);
            }
        }
        let mut selection = Selection::default();
        if replica.blocks.is_empty() {
            let points: Vec<Vec<VertexId>> = replica.points.iter().map(|p| vec![*p]).collect();
            selection.replace_all(ElementKind::Point, &points);
        } else {
            let keys: Vec<Vec<VertexId>> = replica.blocks.iter().map(|b| element_key(b)).collect();
            selection.replace_all(ElementKind::Block, &keys);
        }
        let label = Message::new(status::step::REPLICATE)
            .with("family", text_src::label(labels::tools::PATTERN))
            .with("mode", window.mode.label().to_lowercase());
        self.replicate_window = None;
        if self.apply_edit_selecting(label, replica.commands, selection) {
            let copies = Message::new(report::count::COPIES).with("n", replica.n_copies);
            let message = if replica.n_shared > 0 {
                Message::new(report::replicate::REPLICATED_SHARED).with_text(
                    "points",
                    Message::new(report::count::POINTS).with("n", replica.n_shared),
                )
            } else {
                Message::new(report::replicate::REPLICATED)
            };
            self.notices.post(
                Severity::Note,
                message
                    .with("mode", window.mode.label())
                    .with_text("copies", copies),
            );
        }
    }

    /// How far the tip handle sits from the point: a share of the model's size.
    pub(super) fn replicate_tip_length(&self, mode: ReplicateMode) -> f64 {
        let size = self
            .scene
            .bounds()
            .map_or(1.0, |(min, max)| (max - min).length().max(1e-6));
        size * match mode {
            ReplicateMode::Polar => AXIS_HALF_SHARE,
            _ => PLANE_HALF_SHARE,
        }
    }

    /// The plane or axis being set, from the Replicate window (mirror, polar) or the Split
    /// window: its point, its unit direction and how long its arrow is drawn.
    fn active_guide(&self) -> Option<(DVec3, DVec3, f64)> {
        if let Some(window) = &self.split_window {
            let length = self.replicate_tip_length(ReplicateMode::Mirror);
            return Some((window.point, window.direction.vector(), length));
        }
        let window = self.replicate_window.as_ref()?;
        if window.mode == ReplicateMode::Linear {
            return None;
        }
        let length = self.replicate_tip_length(window.mode);
        Some((window.point, window.direction.vector(), length))
    }

    /// The handle of the guide being dragged.
    fn guide_grabbed(&self) -> Option<ReplicateHandle> {
        match (&self.split_window, &self.replicate_window) {
            (Some(window), _) => window.grabbed,
            (None, Some(window)) => window.grabbed,
            (None, None) => None,
        }
    }

    /// Sets the handle of the guide being dragged.
    fn set_guide_grabbed(&mut self, grabbed: Option<ReplicateHandle>) {
        if let Some(window) = &mut self.split_window {
            window.grabbed = grabbed;
        } else if let Some(window) = &mut self.replicate_window {
            window.grabbed = grabbed;
        }
    }

    /// Moves the guide's point by `delta` or points it along `direction`.
    fn change_guide(&mut self, delta: DVec3, direction: Option<DVec3>) {
        if let Some(window) = &mut self.split_window {
            window.point += delta;
            if let Some(direction) = direction {
                window.direction = DirectionChoice::Typed(direction);
            }
        } else if let Some(window) = &mut self.replicate_window {
            window.point += delta;
            if let Some(direction) = direction {
                window.direction = DirectionChoice::Typed(direction);
                window.axis_edge = None;
            }
        }
    }

    /// The world positions of the point handle and the tip handle of the plane or axis being
    /// set; `None` without one (no window, or a linear pattern).
    pub(super) fn replicate_handles(&self) -> Option<(DVec3, DVec3)> {
        let (point, direction, length) = self.active_guide()?;
        Some((point, point + direction * length))
    }

    /// A drag of a handle of the plane or axis in `pane`: the point handle moves the point
    /// in the view plane, the tip handle turns the direction toward where it is dragged.
    /// True while a handle takes the left button.
    pub(super) fn handle_replicate_drag(
        &mut self,
        pane: PaneId,
        response: &egui::Response,
    ) -> bool {
        let camera = *self.panes.camera(pane);
        let Some((point, tip)) = self.replicate_handles() else {
            return false;
        };
        let rect = response.rect;
        let screen = |at: DVec3| screen_position(&camera, rect, at);
        let grab_radius = HANDLE_RADIUS_PX * self.gizmo_scale() + 3.0;
        if response.drag_started_by(egui::PointerButton::Primary) {
            let origin = response.ctx.input(|i| i.pointer.press_origin());
            let near = |at: DVec3| {
                origin
                    .zip(screen(at))
                    .is_some_and(|(o, s)| o.distance(s) <= grab_radius)
            };
            let grabbed = if near(tip) {
                Some(ReplicateHandle::Tip)
            } else if near(point) {
                Some(ReplicateHandle::Point)
            } else {
                None
            };
            self.set_guide_grabbed(grabbed);
        }
        let Some(grabbed) = self.guide_grabbed() else {
            return false;
        };
        if !response.dragged_by(egui::PointerButton::Primary) {
            self.set_guide_grabbed(None);
            return true;
        }
        let delta = response.drag_delta();
        let basis = camera.compute_basis();
        let metres_per_px_at = |at: DVec3| {
            let depth = match camera.projection {
                crate::viewport::camera::Projection::Orthographic => camera.distance,
                crate::viewport::camera::Projection::Perspective => (at
                    - camera.compute_eye_position())
                .dot(basis.forward)
                .max(1e-9),
            };
            depth / DEFAULT_FOCAL_LENGTH_PX
        };
        let shift = |at: DVec3| {
            (basis.right * f64::from(delta.x) - basis.up * f64::from(delta.y))
                * metres_per_px_at(at)
        };
        match grabbed {
            ReplicateHandle::Point => self.change_guide(shift(point), None),
            ReplicateHandle::Tip => {
                if let Some(direction) = (tip + shift(tip) - point).try_normalize() {
                    self.change_guide(DVec3::ZERO, Some(direction));
                }
            }
        }
        true
    }

    /// Draws the copies the Replicate window would make as faint lines, the mirror plane or
    /// the polar axis, and the handle of their point.
    pub(super) fn draw_replicate_preview(
        &self,
        painter: &egui::Painter,
        camera: &CameraState,
        rect: egui::Rect,
    ) {
        let (Some(window), Some(document)) = (&self.replicate_window, &self.document) else {
            return;
        };
        let model = &document.model;
        let screen = |at: DVec3| screen_position(camera, rect, at);
        let ghost = egui::Stroke::new(1.5, SELECTION_COLOUR.gamma_multiply(0.6));
        let curves: Vec<Vec<DVec3>> = window
            .source
            .lines
            .iter()
            .filter_map(|id| model.line(*id))
            .filter_map(|line| {
                let a = model.vertex(line.start)?.world_position;
                let b = model.vertex(line.end)?.world_position;
                Some(sample_line_shape(a, b, &line.shape, 8))
            })
            .collect();
        for mapping in self.replication_of(window).mappings() {
            for curve in &curves {
                let points: Option<Vec<egui::Pos2>> =
                    curve.iter().map(|p| screen(mapping.apply(*p))).collect();
                if let Some(points) = points {
                    painter.add(egui::Shape::line(points, ghost));
                }
            }
        }
        let size = self
            .scene
            .bounds()
            .map_or(1.0, |(min, max)| (max - min).length().max(1e-6));
        let direction = window.direction.vector();
        let guide = egui::Stroke::new(1.5 * self.gizmo_scale(), SELECTION_COLOUR);
        match window.mode {
            ReplicateMode::Mirror => {
                let u = direction.any_orthonormal_vector();
                let v = direction.cross(u);
                let half = size * PLANE_HALF_SHARE;
                let corners: Option<Vec<egui::Pos2>> =
                    [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)]
                        .iter()
                        .map(|(a, b)| screen(window.point + (u * *a + v * *b) * half))
                        .collect();
                if let Some(corners) = corners {
                    painter.add(egui::Shape::convex_polygon(
                        corners,
                        SELECTION_COLOUR.gamma_multiply(0.12),
                        guide,
                    ));
                }
            }
            ReplicateMode::Polar => {
                let half = size * AXIS_HALF_SHARE;
                if let (Some(a), Some(b)) = (
                    screen(window.point - direction * half),
                    screen(window.point + direction * half),
                ) {
                    painter.line_segment([a, b], guide);
                }
            }
            ReplicateMode::Linear => {}
        }
        self.draw_guide_handles(painter, camera, rect);
    }

    /// Draws the guide's arrow with its round point handle and square tip handle.
    pub(super) fn draw_guide_handles(
        &self,
        painter: &egui::Painter,
        camera: &CameraState,
        rect: egui::Rect,
    ) {
        let screen = |at: DVec3| screen_position(camera, rect, at);
        let guide = egui::Stroke::new(1.5 * self.gizmo_scale(), SELECTION_COLOUR);
        if let Some((point, tip)) = self.replicate_handles()
            && let (Some(at), Some(tip_at)) = (screen(point), screen(tip))
        {
            let radius = HANDLE_RADIUS_PX * self.gizmo_scale();
            painter.line_segment([at, tip_at], guide);
            painter.circle_filled(at, radius, SELECTION_COLOUR.gamma_multiply(0.5));
            painter.circle_stroke(at, radius, egui::Stroke::new(1.5, SELECTION_COLOUR));
            let tip_size = egui::Vec2::splat(radius * 1.6);
            painter.rect_filled(
                egui::Rect::from_center_size(tip_at, tip_size),
                2.0,
                SELECTION_COLOUR,
            );
        }
    }

    /// Draws a square of half side `half` on the plane through `point` with normal `normal`.
    pub(super) fn draw_plane(
        &self,
        painter: &egui::Painter,
        camera: &CameraState,
        rect: egui::Rect,
        (point, normal, half): (DVec3, DVec3, f64),
    ) {
        let screen = |at: DVec3| screen_position(camera, rect, at);
        let u = normal.any_orthonormal_vector();
        let v = normal.cross(u);
        let corners: Option<Vec<egui::Pos2>> = [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)]
            .iter()
            .map(|(a, b)| screen(point + (u * *a + v * *b) * half))
            .collect();
        if let Some(corners) = corners {
            painter.add(egui::Shape::convex_polygon(
                corners,
                SELECTION_COLOUR.gamma_multiply(0.12),
                egui::Stroke::new(1.5 * self.gizmo_scale(), SELECTION_COLOUR),
            ));
        }
    }

    /// Mesh > Merge points…: opens the window on the selected points (two or more).
    pub(super) fn open_merge_window(&mut self) {
        let Some(document) = &self.document else {
            return;
        };
        let points: Vec<VertexId> = self.selection.points().iter().copied().collect();
        if points.len() < 2 {
            self.notices.post(
                Severity::Note,
                Message::new(report::replicate::SELECT_POINTS_TO_MERGE),
            );
            return;
        }
        let position = points
            .iter()
            .filter_map(|p| document.model.vertex(*p))
            .map(|v| v.world_position)
            .sum::<DVec3>()
            / points.len() as f64;
        let tolerance = self.shared_position_tolerance() * 1e6;
        self.close_tool_windows();
        self.merge_window = Some(MergeWindow {
            points,
            how: 0,
            kept: 0,
            position,
            tolerance,
        });
    }

    /// The Merge points window.
    pub(super) fn show_merge_window(&mut self, ctx: &egui::Context, dock: Option<&mut egui::Ui>) {
        let (Some(mut window), Some(document)) = (self.merge_window.clone(), &self.document) else {
            return;
        };
        let unit = self.unit_label();
        let factor = self.metres_per_unit();
        let label_of = |id: VertexId| {
            crate::viewport::scene::point_label(
                id,
                document.model.vertex(id).and_then(|v| v.name.as_deref()),
            )
        };
        let (mut is_open, mut is_applied, mut is_cancelled) = (true, false, false);
        super::side_panel::dialog_frame(
            ctx,
            dock,
            text_src::label(labels::replicate::MERGE_POINTS),
            egui::Id::new("merge_window"),
            &mut is_open,
            egui::Align2::RIGHT_BOTTOM,
            |ui| {
                crate::ui::help::window_area(ui, text_src::help::merge_points::WINDOW);
                ui.label(
                    egui::RichText::new(
                        Message::new(status::window::merge::SELECTED)
                            .with_text(
                                "points",
                                Message::new(report::count::POINTS).with("n", window.points.len()),
                            )
                            .resolve(),
                    )
                    .small()
                    .weak(),
                );
                ui.radio_value(
                    &mut window.how,
                    0,
                    text_src::label(labels::replicate::INTO_ONE_OF_THEM_WHERE),
                );
                if window.how == 0 {
                    egui::ComboBox::from_id_salt("merge_kept")
                        .selected_text(label_of(window.points[window.kept]))
                        .show_ui(ui, |ui| {
                            for (i, id) in window.points.iter().enumerate() {
                                ui.selectable_value(&mut window.kept, i, label_of(*id));
                            }
                        });
                }
                ui.radio_value(
                    &mut window.how,
                    1,
                    text_src::label(labels::replicate::INTO_ONE_IN_THEIR_MIDDLE),
                );
                ui.radio_value(
                    &mut window.how,
                    2,
                    text_src::label(labels::replicate::INTO_ONE_AT_POSITION),
                );
                if window.how == 2 {
                    vector_fields(ui, &mut window.position, factor, &unit);
                }
                ui.radio_value(
                    &mut window.how,
                    3,
                    text_src::label(labels::replicate::ONLY_THOSE_CLOSER_THAN),
                );
                if window.how == 3 {
                    let mut shown = window.tolerance / factor;
                    if ui
                        .add(
                            egui::DragValue::new(&mut shown)
                                .range(0.0..=f64::MAX)
                                .speed(0.001)
                                .max_decimals(9)
                                .suffix(format!(" {unit}")),
                        )
                        .changed()
                    {
                        window.tolerance = shown * factor;
                    }
                }
                ui.horizontal(|ui| {
                    is_applied = ui.button(text_src::label(labels::common::APPLY)).clicked();
                    is_cancelled = ui.button(text_src::label(labels::common::CANCEL)).clicked();
                });
            },
        );
        if !is_open || is_cancelled {
            self.merge_window = None;
            return;
        }
        self.merge_window = Some(window);
        if is_applied {
            self.apply_merge_window();
        }
    }

    /// Applies the Merge points window as one undo step; the kept points stay selected.
    pub(super) fn apply_merge_window(&mut self) {
        let (Some(window), Some(document)) = (self.merge_window.clone(), &self.document) else {
            return;
        };
        let model = &document.model;
        if window.points.iter().any(|p| model.vertex(*p).is_none()) {
            self.merge_window = None;
            self.notices.post(
                Severity::Note,
                Message::new(report::replicate::MERGE_POINTS_GONE),
            );
            return;
        }
        let result = if window.how == 3 {
            let scope: BTreeSet<VertexId> = window.points.iter().copied().collect();
            commands_to_merge_within(model, &scope, window.tolerance)
        } else {
            let mut order = window.points.clone();
            let kept = order.remove(window.kept.min(order.len() - 1));
            order.insert(0, kept);
            let target = match window.how {
                1 => MergeTarget::Centroid,
                2 => MergeTarget::At(window.position),
                _ => MergeTarget::First,
            };
            commands_to_merge_points(model, &order, target)
        };
        let merge = match result {
            Ok(merge) => merge,
            Err(problem) => {
                self.notices.post(
                    Severity::Warning,
                    Message::new(report::replicate::NOT_MERGED).with_text("problem", problem),
                );
                return;
            }
        };
        self.merge_window = None;
        if merge.n_merged == 0 {
            self.notices.post(
                Severity::Note,
                Message::new(report::replicate::NOTHING_TO_MERGE),
            );
            return;
        }
        let mut selection = Selection::default();
        let kept: Vec<Vec<VertexId>> = merge.kept.iter().map(|p| vec![*p]).collect();
        selection.replace_all(ElementKind::Point, &kept);
        if self.apply_edit_selecting(
            Message::new(status::step::MERGE_POINTS),
            merge.commands,
            selection,
        ) {
            self.notices.post(
                Severity::Note,
                Message::new(report::replicate::POINTS_MERGED).with_text(
                    "points",
                    Message::new(report::count::POINTS).with("n", merge.n_merged),
                ),
            );
        }
    }
}
