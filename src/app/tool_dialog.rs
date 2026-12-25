//! The tool dialog of the transform tools, on the information side
//! below the patch legend.
//!
//! - Move (and every tool while the pivot is being edited): the Δ / absolute switch, then x,
//!   y and z in the dictionary's units; snapping to points and to the grid while `Ctrl` is
//!   held.
//! - Rotate: an angle in degrees about x, y and z through the pivot, each applied alone
//!   (right-handed: a positive angle turns counter-clockwise looking down the axis).
//! - Scale: a factor for x, y and z (each at least `MIN_SCALE_FACTOR`).
//!
//! `Tab` goes through the fields (and the switch of move), then out; `Enter` in a field
//! commits it and leaves, `Tab` commits it and goes on, `Esc` leaves without committing.
//! During a drag the fields show what the drag does.
//!
//! With the preference "Typed tool values: apply at once" off, typed values are not applied
//! field by field: they wait in their fields until Apply, which is the next stop for `Tab`
//! after the last field (`Enter` in a field applies too, `Esc` drops them). Apply makes a
//! move or a scale one step to undo; a rotation turns about each axis typed, in order.

use crate::ui::help::HelpHover;
use glam::DVec3;

use super::ViewportApp;
use super::element_section::Edit;
use super::step_moves::{ShownTransform, TotalFields, transform_rows};
use super::transform::Placement;
use crate::editing::{Axis, MIN_SCALE_FACTOR, PointMap, TransformConstraint, scale_factors};
use crate::ui::number_field::{
    FieldInput, FieldUnit, is_escape_pressed, read, refuse, variables_of,
};
use crate::ui::overlay::{OverlayEdge, OverlayLayout, OverlaySide};
use crate::viewport::gizmos::transform::{GizmoKind, axis_colour};
use diagnostics::Severity;
use text_src::{Message, help, labels, report, status};

/// Width of the text fields in the tool dialog, in points.
const DIALOG_FIELD_WIDTH: f32 = 96.0;

/// Which part of the tool dialog should get the keyboard next frame.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum DialogFocus {
    /// A field, by index.
    Field(usize),
    /// The Δ / absolute switch (move only).
    Mode,
    /// The Apply button (when typed values wait for it).
    Apply,
    /// Nothing: leave the dialog.
    Nothing,
}

/// The tool dialog's state.
#[derive(Clone, Debug)]
pub(super) struct ToolDialog {
    /// True for absolute coordinates (the pivot's), false for a relative move (Δ).
    pub(super) is_absolute: bool,
    /// True if a move drag with `Ctrl` snaps onto points.
    pub(super) snaps_to_points: bool,
    /// True if a move drag with `Ctrl` snaps to the grid (only with a plane or axis lock).
    pub(super) snaps_to_grid: bool,
    /// True if a move drag with `Ctrl` snaps onto the geometry surfaces that are shown:
    /// their vertices, their edges and their faces.
    pub(super) snaps_to_geometry: bool,
    /// With the step tree on: true for the axes a move goes to a place along, false for those
    /// it goes by a distance along.
    pub(super) goes_to_place: [bool; 3],
    /// The fields of a step's total, for the keyboard.
    total_fields: Vec<egui::Id>,
    /// Which of them had the keyboard at the end of the last frame.
    total_field: Option<usize>,
    /// The text of each field while it is being typed in.
    texts: [String; 3],
    /// The field being typed in, if any.
    editing: Option<usize>,
    /// Typed values waiting for Apply, per field (when typed values do not apply at once).
    pub(super) pending: [Option<String>; 3],
    /// The operation `pending` belongs to.
    pub(super) pending_for: Option<GizmoKind>,
    /// The id egui gave the Apply button last frame, so `Tab` can land on it.
    pub(super) apply_id: Option<egui::Id>,
    /// Focus to hand over next frame.
    pub(super) focus_request: Option<DialogFocus>,
    /// The id egui gave the Δ / absolute switch last frame, so `Tab` can land on it.
    mode_id: Option<egui::Id>,
    /// True if a part of the dialog had the keyboard at the end of the last frame. egui
    /// drops the focus on `Esc` before the keys reach the app, so this tells that `Esc`
    /// left the dialog rather than the tool.
    pub(super) had_focus: bool,
    /// Whether a part of the dialog has the keyboard after drawing it this frame; becomes
    /// `had_focus` next frame.
    has_focus_now: bool,
}

impl Default for ToolDialog {
    fn default() -> Self {
        Self {
            is_absolute: false,
            snaps_to_points: true,
            snaps_to_grid: true,
            snaps_to_geometry: true,
            goes_to_place: [false; 3],
            total_fields: Vec::new(),
            total_field: None,
            texts: Default::default(),
            editing: None,
            pending: Default::default(),
            pending_for: None,
            apply_id: None,
            focus_request: None,
            mode_id: None,
            had_focus: false,
            has_focus_now: false,
        }
    }
}

impl ToolDialog {
    /// True if `id` is the Δ / absolute switch.
    pub(super) fn is_mode(&self, id: egui::Id) -> bool {
        self.mode_id == Some(id)
    }
}

/// Keeps the text typed in field `index` as waiting for Apply, if it differs from what the
/// field shows (`shown_text`); an emptied field waits for nothing, and text that is no
/// number, variable or expression is refused with an error.
fn keep_pending(ctx: &egui::Context, dialog: &mut ToolDialog, index: usize, shown_text: &str) {
    let typed = dialog.texts[index].trim();
    let is_kept = !typed.is_empty() && typed != shown_text;
    dialog.pending[index] = is_kept.then(|| typed.to_string());
    if is_kept && let Err(problem) = read(&variables_of(ctx), typed, FieldUnit::Plain) {
        refuse(ctx, problem);
        dialog.pending[index] = None;
    }
}

/// The id of a field of the tool dialog (0, 1, 2).
pub(super) fn field_id(index: usize) -> egui::Id {
    egui::Id::new(("tool_dialog_field", index))
}

/// Numbers in dialog fields: written and read by the one number module.
pub(super) use text_src::numbers::{field_text, parse_field};

impl ViewportApp {
    /// True if a part of the tool dialog has the keyboard.
    pub(super) fn is_dialog_focused(&self, ctx: &egui::Context) -> bool {
        ctx.memory(|m| m.focused()).is_some_and(|id| {
            self.transform.dialog.is_mode(id)
                || (0..3).any(|i| field_id(i) == id)
                || self.transform.dialog.total_fields.contains(&id)
        })
    }

    /// The dialog's fields for `operation`: a label with its colour and the unit per field.
    fn dialog_fields(&self, operation: GizmoKind) -> Vec<(String, Option<egui::Color32>, String)> {
        match operation {
            GizmoKind::Move => {
                let unit = self.unit_label();
                Axis::ALL
                    .into_iter()
                    .map(|a| (a.label().to_lowercase(), Some(axis_colour(a)), unit.clone()))
                    .collect()
            }
            GizmoKind::Rotate => Axis::ALL
                .into_iter()
                .map(|a| {
                    (
                        a.label().to_lowercase(),
                        Some(axis_colour(a)),
                        "°".to_string(),
                    )
                })
                .collect(),
            GizmoKind::Scale => Axis::ALL
                .into_iter()
                .map(|a| {
                    (
                        a.label().to_lowercase(),
                        Some(axis_colour(a)),
                        "×".to_string(),
                    )
                })
                .collect(),
        }
    }

    /// What the fields show for `operation`, in their units: the move or the pivot (move),
    /// the angle in degrees (rotate), the factors (scale); during a drag what it does so
    /// far. `None` without a selection.
    fn dialog_values(&self, operation: GizmoKind) -> Option<[f64; 3]> {
        let pivot = self.transform_pivot()?;
        let map = self.transform.drag.as_ref().map(|d| d.map);
        Some(match operation {
            GizmoKind::Move => {
                let factor = self.metres_per_unit();
                let delta = match map {
                    Some(PointMap::Translate(delta)) => delta,
                    _ => DVec3::ZERO,
                };
                let shown = if self.transform.dialog.is_absolute {
                    pivot
                } else {
                    // A Δ is shown along the frame's axes.
                    self.transform_axes().transpose() * delta
                };
                (shown / factor).to_array()
            }
            GizmoKind::Rotate => {
                let mut angles = [0.0; 3];
                let along = self.transform_axes().transpose();
                if let Some(PointMap::Rotate { axis, angle, .. }) = map {
                    let local = along * axis;
                    if let Some(index) = (0..3).find(|i| (local[*i].abs() - 1.0).abs() < 1e-9) {
                        angles[index] = angle.to_degrees() * local[index].signum();
                    }
                }
                angles
            }
            GizmoKind::Scale => match map {
                Some(PointMap::Scale { factors, .. } | PointMap::ScaleAlong { factors, .. }) => {
                    factors.to_array()
                }
                _ => [1.0; 3],
            },
        })
    }

    /// The tool dialog while a transform tool is active (see the module).
    pub(super) fn show_tool_dialog(
        &mut self,
        ctx: &egui::Context,
        dock: Option<&mut egui::Ui>,
        overlay: Option<&mut OverlayLayout>,
    ) {
        if !self.is_transform_tool_active() {
            return;
        }
        self.transform.dialog.had_focus = self.transform.dialog.has_focus_now;
        let id = egui::Id::new("tool_dialog");
        let place =
            overlay.map(|o| o.place_area(ctx, id, OverlaySide::Information, OverlayEdge::Top));
        let operation = self.transform_operation();
        // With the step tree on, the fields are those of the step the tool goes on with.
        self.sync_tool_step();
        let has_total = self.has_tool_total();
        let total = self.tool_total();
        let mut total_fields = TotalFields::default();
        let mut typed_total = None;
        let fields = if has_total {
            Vec::new()
        } else {
            self.dialog_fields(operation)
        };
        let n_fields = fields.len();
        let has_mode = operation == GizmoKind::Move && !has_total;
        let shown = self.dialog_values(operation);
        let is_absolute = self.transform.dialog.is_absolute;
        let at_once = self.applies_typed_at_once() || has_total;
        if at_once || self.transform.dialog.pending_for != Some(operation) {
            self.transform.dialog.pending = Default::default();
            self.transform.dialog.pending_for = Some(operation);
        }
        if let Some(request) = self.transform.dialog.focus_request.take() {
            let mode_id = self.transform.dialog.mode_id;
            let apply_id = self.transform.dialog.apply_id;
            ctx.memory_mut(|m| match request {
                DialogFocus::Field(index) if has_total => total_fields.focus = Some(index),
                DialogFocus::Field(index) => m.request_focus(field_id(index)),
                DialogFocus::Mode => {
                    if let Some(id) = mode_id {
                        m.request_focus(id);
                    }
                }
                DialogFocus::Apply => {
                    if let Some(id) = apply_id {
                        m.request_focus(id);
                    }
                }
                DialogFocus::Nothing => {
                    if let Some(focused) = m.focused() {
                        m.surrender_focus(focused);
                    }
                }
            });
        }
        let title = (total.as_ref().and_then(|total| total.index)).map_or_else(
            || self.transform_title().to_string(),
            |index| self.step_title(index),
        );
        let factor = self.metres_per_unit();
        let unit = self.unit_label();
        let along = self.transform_axes().transpose();
        let view_turn = match self.transform.drag.as_ref().map(|d| d.map) {
            Some(PointMap::Rotate { axis, angle, .. })
                if (0..3).all(|i| ((along * axis)[i].abs() - 1.0).abs() >= 1e-9) =>
            {
                Some(angle.to_degrees())
            }
            _ => None,
        };
        let has_local_frame = self.picks_local_frame().is_some();
        let is_local = self.transform.is_local;
        let mut is_local_clicked = false;
        let constraint = self.effective_constraint();
        let lock = match (constraint.label(), operation) {
            (Some(lock), _) => lock,
            (None, GizmoKind::Move) => Message::new(status::window::tool::FREE_MOVE).resolve(),
            (None, GizmoKind::Rotate) => Message::new(status::window::tool::FREE_ROTATE).resolve(),
            (None, GizmoKind::Scale) => Message::new(status::window::tool::FREE_SCALE).resolve(),
        };
        let lock = if self.is_transform_local() {
            Message::new(labels::tool_dialog::LOCK_LOCAL)
                .with("lock", &lock)
                .resolve()
        } else {
            lock
        };
        let grid_text = match (self.transform_pivot(), constraint, operation) {
            (
                Some(at),
                TransformConstraint::Axis(_) | TransformConstraint::Plane(_),
                GizmoKind::Move,
            ) if self.transform.dialog.snaps_to_grid => {
                let pane = self
                    .transform
                    .drag
                    .as_ref()
                    .map_or(self.panes.active(), |d| d.pane);
                let step = self.grid_step_at(self.panes.camera(pane), at) / self.metres_per_unit();
                Some(
                    Message::new(labels::tool_dialog::GRID)
                        .with("step", field_text(step))
                        .with("unit", self.unit_label())
                        .resolve(),
                )
            }
            _ => None,
        };
        let mut is_mode_clicked = false;
        let mut is_to_origin_clicked = false;
        let mut is_open = true;
        let is_pivot_editing = self.transform.is_pivot_editing;
        let mut committed: Option<(usize, String)> = None;
        let mut is_apply_asked = false;
        let mut next_focus: Option<DialogFocus> = None;
        super::side_panel::tool_frame(
            ctx,
            dock,
            id,
            place,
            &title,
            &mut is_open,
            text_src::help::tool_dialog::WINDOW,
            |ui| {
                if let Some(total) = &total {
                    let shown = ShownTransform {
                        key: "total",
                        transform: &total.transform,
                        pivot: Some(total.pivot),
                        tool_axes: Some(total.axes),
                        has_step: total.index.is_some(),
                    };
                    egui::Grid::new("tool_total")
                        .num_columns(2)
                        .spacing([8.0, 6.0])
                        .show(ui, |ui| {
                            typed_total =
                                transform_rows(ui, &shown, factor, &unit, &mut total_fields);
                        });
                }
                for (index, (label, colour, unit)) in fields.iter().enumerate() {
                    ui.horizontal(|ui| {
                        let text = egui::RichText::new(label);
                        ui.label(match colour {
                            Some(colour) => text.color(*colour),
                            None => text,
                        });
                        let dialog = &mut self.transform.dialog;
                        let is_editing = dialog.editing == Some(index);
                        let shown_text = shown.map(|v| field_text(v[index])).unwrap_or_default();
                        if !is_editing {
                            dialog.texts[index] = dialog.pending[index]
                                .clone()
                                .unwrap_or_else(|| shown_text.clone());
                        }
                        let field = ui.add_enabled(
                            shown.is_some(),
                            egui::TextEdit::singleline(&mut dialog.texts[index])
                                .id(field_id(index))
                                .desired_width(DIALOG_FIELD_WIDTH)
                                .lock_focus(true),
                        );
                        dialog.texts[index].retain(|c| c != '\t');
                        // egui may already have moved the focus on Tab, at the start of the
                        // frame: the Tab belongs to the field that was being typed in, and
                        // only one field handles it.
                        let was_editing = dialog.editing == Some(index);
                        if field.gained_focus() {
                            dialog.editing = Some(index);
                        }
                        if (field.has_focus() || was_editing) && next_focus.is_none() {
                            let (is_tab, is_back) =
                                ui.input(|i| (i.key_pressed(egui::Key::Tab), i.modifiers.shift));
                            if is_tab {
                                if at_once {
                                    committed = Some((index, dialog.texts[index].clone()));
                                } else {
                                    keep_pending(ctx, dialog, index, &shown_text);
                                }
                                dialog.editing = None;
                                let is_last = index + 1 == n_fields;
                                next_focus = Some(match (index, is_back) {
                                    (0, true) => DialogFocus::Nothing,
                                    (_, true) => DialogFocus::Field(index - 1),
                                    (_, false) if is_last && !at_once => DialogFocus::Apply,
                                    (_, false) if is_last && has_mode => DialogFocus::Mode,
                                    (_, false) if is_last => DialogFocus::Nothing,
                                    (_, false) => DialogFocus::Field(index + 1),
                                });
                            }
                        }
                        if field.lost_focus() && dialog.editing == Some(index) {
                            let is_enter = ui.input(|i| i.key_pressed(egui::Key::Enter));
                            let is_escape = is_escape_pressed(ctx);
                            if at_once {
                                let is_changed = dialog.texts[index].trim() != shown_text;
                                if is_enter || (is_changed && !is_escape) {
                                    committed = Some((index, dialog.texts[index].clone()));
                                }
                            } else if is_escape {
                                dialog.pending = Default::default();
                            } else {
                                // Left by a click (on Apply, say) or Enter: the value waits.
                                keep_pending(ctx, dialog, index, &shown_text);
                                is_apply_asked |= is_enter;
                            }
                            dialog.editing = None;
                        }
                        ui.label(egui::RichText::new(unit).weak());
                    });
                }
                if !at_once {
                    let has_pending = self.transform.dialog.pending.iter().any(Option::is_some);
                    let apply = ui
                        .add_enabled(
                            has_pending && shown.is_some(),
                            egui::Button::new(text_src::label(labels::common::APPLY)),
                        )
                        .help(help::tool_dialog::APPLY_TYPED);
                    self.transform.dialog.apply_id = Some(apply.id);
                    is_apply_asked |= apply.clicked();
                }
                // Below the x, y and z rows, so they stay where they are when Move, Rotate
                // and Scale take turns.
                if has_mode {
                    let mode_text = if is_absolute {
                        text_src::label(labels::tool_dialog::ABSOLUTE_PIVOT_POSITION)
                    } else {
                        text_src::label(labels::tool_dialog::RELATIVE_MOVE)
                    };
                    let mode = ui.add(egui::Button::new(mode_text).selected(is_absolute));
                    self.transform.dialog.mode_id = Some(mode.id);
                    if mode.clicked() {
                        is_mode_clicked = true;
                    }
                }
                let local = ui
                    .add_enabled(
                        has_local_frame,
                        egui::Button::new(text_src::label(labels::tool_dialog::LOCAL_COORDINATES))
                            .selected(is_local && has_local_frame),
                    )
                    .help(help::tool_dialog::LOCAL_COORDINATES);
                is_local_clicked = local.clicked();
                if is_pivot_editing && shown.is_some() {
                    is_to_origin_clicked = ui
                        .button(text_src::label(labels::tool_dialog::PIVOT_TO_ORIGIN))
                        .help(help::tool_dialog::PIVOT_TO_ORIGIN)
                        .clicked();
                }
                ui.label(
                    egui::RichText::new(
                        Message::new(labels::tool_dialog::LOCK)
                            .with("lock", &lock)
                            .resolve(),
                    )
                    .small()
                    .weak(),
                );
                ui.separator();
                match operation {
                    GizmoKind::Move => {
                        ui.label(
                            egui::RichText::new(text_src::label(
                                labels::tool_dialog::SNAP_WHILE_CTRL_IS_HELD,
                            ))
                            .small()
                            .weak(),
                        );
                        let dialog = &mut self.transform.dialog;
                        ui.checkbox(
                            &mut dialog.snaps_to_points,
                            text_src::label(labels::tool_dialog::TO_POINTS),
                        );
                        ui.checkbox(
                            &mut dialog.snaps_to_geometry,
                            text_src::label(labels::tool_dialog::TO_GEOMETRY_SURFACES),
                        )
                        .help(help::tool_dialog::SNAP_TO_GEOMETRY);
                        ui.checkbox(
                            &mut dialog.snaps_to_grid,
                            text_src::label(labels::tool_dialog::TO_GRID_WITH_LOCK),
                        );
                        if let Some(step) = grid_text.as_ref() {
                            ui.label(egui::RichText::new(step).small().weak());
                        }
                    }
                    GizmoKind::Rotate => {
                        ui.label(
                            egui::RichText::new(text_src::label(
                                labels::tool_dialog::CTRL_WHILE_DRAGGING_STEPS_OF_2,
                            ))
                            .small()
                            .weak(),
                        );
                        if let Some(turn) = view_turn {
                            ui.label(
                                egui::RichText::new(
                                    Message::new(status::window::tool::TURNING)
                                        .with("angle", field_text(turn))
                                        .resolve(),
                                )
                                .small()
                                .weak(),
                            );
                        }
                    }
                    GizmoKind::Scale => {
                        ui.label(
                            egui::RichText::new(text_src::label(
                                labels::tool_dialog::CTRL_WHILE_DRAGGING_STEPS_OF,
                            ))
                            .small()
                            .weak(),
                        );
                    }
                }
                if shown.is_none() {
                    ui.label(
                        egui::RichText::new(text_src::label(
                            labels::tool_dialog::SELECT_SOMETHING_FIRST,
                        ))
                        .small()
                        .weak(),
                    );
                }
            },
        );
        if !is_open {
            // A tool's options close with the tool.
            self.leave_transform_tools();
            return;
        }
        if is_mode_clicked {
            self.transform.dialog.is_absolute = !self.transform.dialog.is_absolute;
        }
        if is_local_clicked {
            self.toggle_local_frame();
        }
        if is_to_origin_clicked {
            self.transform.set_pivot(DVec3::ZERO, &self.selection);
        }
        if let Some(focus) = next_focus {
            self.transform.dialog.focus_request = Some(focus);
            ctx.request_repaint();
        }
        if has_total {
            // `Tab` goes from field to field, past the choices between them.
            let (is_tab, is_back) =
                ctx.input(|i| (i.key_pressed(egui::Key::Tab), i.modifiers.shift));
            let next = self
                .transform
                .dialog
                .total_field
                .filter(|_| is_tab)
                .map(|at| {
                    if is_back {
                        at.checked_sub(1)
                    } else {
                        Some(at + 1)
                    }
                });
            if let Some(next) = next {
                let next = next.filter(|next| *next < total_fields.ids.len());
                self.transform.dialog.focus_request =
                    Some(next.map_or(DialogFocus::Nothing, DialogFocus::Field));
                ctx.request_repaint();
            }
            let focused = ctx.memory(|memory| memory.focused());
            self.transform.dialog.total_field =
                (total_fields.ids.iter()).position(|id| Some(*id) == focused);
        }
        self.transform.dialog.total_fields = total_fields.ids;
        if let (Some(total), Some(typed)) = (&total, typed_total) {
            self.take_typed_total(total, typed);
        }
        if let Some((index, text)) = committed {
            self.commit_dialog_value(index, &text);
        }
        if is_apply_asked {
            self.apply_pending_dialog_values();
        }
        self.transform.dialog.has_focus_now = self.is_dialog_focused(ctx);
    }

    /// Reads `text` typed into the dialog for the active operation; an error is posted if it
    /// is no number, variable or expression.
    fn read_dialog_text(&mut self, text: &str) -> Option<FieldInput> {
        if text.trim().is_empty() {
            return None;
        }
        let unit = match self.transform_operation() {
            GizmoKind::Move => FieldUnit::Length,
            GizmoKind::Rotate | GizmoKind::Scale => FieldUnit::Plain,
        };
        match read(&self.field_variables(), text, unit) {
            Ok(input) => Some(input),
            Err(problem) => {
                self.notices.post(Severity::Error, problem);
                None
            }
        }
    }

    /// Typing an expression of variables as the absolute position of a single point gives
    /// its coordinates by it, as the Element section does: true if `inputs` (axis and what
    /// was typed) were applied that way.
    fn link_moved_point(&mut self, inputs: &[(usize, FieldInput)]) -> bool {
        if self.transform_operation() != GizmoKind::Move
            || !self.transform.dialog.is_absolute
            || self.transform.is_pivot_editing
            || inputs.iter().all(|(_, input)| input.expression().is_none())
        {
            return false;
        }
        let points: Vec<_> = self.selection.points().iter().copied().collect();
        let (&[point], Some(document), Some(pivot)) =
            (points.as_slice(), &self.document, self.resting_pivot())
        else {
            return false;
        };
        let is_at_pivot = document.model.vertex(point).is_some_and(|v| {
            v.projection_geometry.is_empty()
                && v.world_position.distance(pivot)
                    <= mesh_model::same_position_tolerance(&document.model)
        });
        if !is_at_pivot {
            return false;
        }
        let to_dictionary = self.metres_per_unit() / self.expression_factor();
        let coordinates = inputs
            .iter()
            .map(|(axis, input)| {
                let text = input.expression().map(str::to_string);
                let number = || (input.value() * to_dictionary).to_string();
                (*axis, text.unwrap_or_else(number))
            })
            .collect();
        self.apply_element_edit(Edit::BindCoordinates(point, coordinates));
        true
    }

    /// Applies the typed values waiting for Apply, and clears them: a move or a scale as one
    /// step to undo, a rotation about each axis typed in turn.
    pub(super) fn apply_pending_dialog_values(&mut self) {
        let pending = std::mem::take(&mut self.transform.dialog.pending);
        let operation = self.transform_operation();
        let mut values = [None; 3];
        let mut inputs = Vec::new();
        for (index, text) in pending.iter().enumerate() {
            let Some(text) = text else {
                continue;
            };
            let Some(input) = self.read_dialog_text(text) else {
                return;
            };
            values[index] = Some(input.value());
            inputs.push((index, input));
        }
        if self.link_moved_point(&inputs) {
            return;
        }
        let Some(pivot) = self.resting_pivot() else {
            return;
        };
        match operation {
            GizmoKind::Move => {
                let mut delta = DVec3::ZERO;
                for (index, value) in values.iter().enumerate() {
                    if let Some(value) = value {
                        let target = value * self.metres_per_unit();
                        delta[index] = if self.transform.dialog.is_absolute {
                            target - pivot[index]
                        } else {
                            target
                        };
                    }
                }
                if !self.transform.dialog.is_absolute {
                    // A Δ is along the frame's axes.
                    delta = self.transform_axes() * delta;
                }
                if delta == DVec3::ZERO {
                    if self.transform.dialog.is_absolute && !self.transform.is_pivot_editing {
                        self.anchor_typed_in_place();
                    }
                } else if self.transform.is_pivot_editing {
                    self.transform.set_pivot(pivot + delta, &self.selection);
                } else {
                    self.move_selection_by(delta, Placement::Typed, self.relation_policy());
                }
            }
            GizmoKind::Rotate => {
                for (index, value) in values.iter().enumerate() {
                    if let Some(value) = value {
                        self.commit_dialog_value(index, &field_text(*value));
                    }
                }
            }
            GizmoKind::Scale => {
                let mut factors = DVec3::ONE;
                for (index, value) in values.iter().enumerate() {
                    if let Some(value) = value {
                        if *value < MIN_SCALE_FACTOR {
                            self.notices.post(
                                Severity::Note,
                                Message::new(report::tools::SCALE_FACTOR_MINIMUM)
                                    .with("minimum", format!("{:e}", MIN_SCALE_FACTOR)),
                            );
                        }
                        factors[index] = value.max(MIN_SCALE_FACTOR);
                    }
                }
                if factors != DVec3::ONE {
                    let map = if self.is_transform_local() {
                        PointMap::ScaleAlong {
                            pivot,
                            factors,
                            axes: self.transform_axes(),
                        }
                    } else {
                        PointMap::Scale { pivot, factors }
                    };
                    self.transform_selection(map, Placement::Typed, self.relation_policy());
                }
            }
        }
    }

    /// Applies a value typed in the dialog's field `index`:
    /// - move: in absolute mode the pivot goes to it, in Δ mode it is the move along that
    ///   axis (dictionary units); the selection moves with the pivot as one undoable step, or
    ///   only the pivot moves while it is being edited;
    /// - rotate: the angle in degrees about that axis through the pivot;
    /// - scale: the factor along that axis, at least `MIN_SCALE_FACTOR`.
    pub(super) fn commit_dialog_value(&mut self, index: usize, text: &str) {
        let Some(input) = self.read_dialog_text(text) else {
            return;
        };
        let value = input.value();
        if self.link_moved_point(&[(index, input)]) {
            return;
        }
        let Some(pivot) = self.resting_pivot() else {
            return;
        };
        match self.transform_operation() {
            GizmoKind::Move => {
                let target = value * self.metres_per_unit();
                let mut delta = DVec3::ZERO;
                delta[index] = if self.transform.dialog.is_absolute {
                    target - pivot[index]
                } else {
                    target
                };
                if !self.transform.dialog.is_absolute {
                    // A Δ is along the frame's axes.
                    delta = self.transform_axes() * delta;
                }
                if delta == DVec3::ZERO {
                    // The position typed is the one the points have: placed on purpose all
                    // the same, so anchored as a typed move would anchor them.
                    if self.transform.dialog.is_absolute && !self.transform.is_pivot_editing {
                        self.anchor_typed_in_place();
                    }
                    return;
                }
                if self.transform.is_pivot_editing {
                    self.transform.set_pivot(pivot + delta, &self.selection);
                } else {
                    self.move_selection_by(delta, Placement::Typed, self.relation_policy());
                }
            }
            GizmoKind::Rotate => {
                if value == 0.0 {
                    return;
                }
                self.transform_selection(
                    PointMap::Rotate {
                        pivot,
                        axis: self.transform_axes().col(index),
                        angle: value.to_radians(),
                    },
                    Placement::Typed,
                    self.relation_policy(),
                );
            }
            GizmoKind::Scale => {
                if value < MIN_SCALE_FACTOR {
                    self.notices.post(
                        Severity::Note,
                        Message::new(report::tools::SCALE_FACTOR_MINIMUM)
                            .with("minimum", format!("{:e}", MIN_SCALE_FACTOR)),
                    );
                }
                if value == 1.0 {
                    return;
                }
                let axis = Axis::ALL[index];
                let factors = scale_factors(value, TransformConstraint::Axis(axis));
                let map = if self.is_transform_local() {
                    PointMap::ScaleAlong {
                        pivot,
                        factors,
                        axes: self.transform_axes(),
                    }
                } else {
                    PointMap::Scale { pivot, factors }
                };
                self.transform_selection(map, Placement::Typed, self.relation_policy());
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn field_numbers_drop_trailing_zeros_and_read_a_decimal_comma() {
        assert_eq!(field_text(1.5), "1.5");
        assert_eq!(field_text(2.0), "2");
        assert_eq!(field_text(-0.0000001), "0");
        assert_eq!(field_text(0.1 + 0.2), "0.3");
        assert_eq!(parse_field(" 2,5 "), Some(2.5));
        assert_eq!(parse_field("-1e-3"), Some(-0.001));
        assert_eq!(parse_field("abc"), None);
    }
}
