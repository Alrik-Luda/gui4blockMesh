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

use crate::ui::help::HelpHover;
use glam::DVec3;

use super::ViewportApp;
use super::transform::Placement;
use crate::editing::{Axis, MIN_SCALE_FACTOR, PointMap, TransformConstraint, scale_factors};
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
    /// The text of each field while it is being typed in.
    texts: [String; 3],
    /// The field being typed in, if any.
    editing: Option<usize>,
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
            texts: Default::default(),
            editing: None,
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

/// The id of a field of the tool dialog (0, 1, 2).
pub(super) fn field_id(index: usize) -> egui::Id {
    egui::Id::new(("tool_dialog_field", index))
}

/// A number for a dialog field: up to six decimals, without trailing zeros.
pub(super) fn field_text(value: f64) -> String {
    let text = format!("{value:.6}");
    let text = text.trim_end_matches('0').trim_end_matches('.');
    if text == "-0" {
        "0".to_string()
    } else {
        text.to_string()
    }
}

/// The number typed in a dialog field (a decimal comma counts as a point); `None` if it
/// is not one.
pub(super) fn parse_field(text: &str) -> Option<f64> {
    text.trim()
        .replace(',', ".")
        .parse::<f64>()
        .ok()
        .filter(|v| v.is_finite())
}

impl ViewportApp {
    /// True if a part of the tool dialog has the keyboard.
    pub(super) fn is_dialog_focused(&self, ctx: &egui::Context) -> bool {
        ctx.memory(|m| m.focused()).is_some_and(|id| {
            self.transform.dialog.is_mode(id) || (0..3).any(|i| field_id(i) == id)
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
                    delta
                };
                (shown / factor).to_array()
            }
            GizmoKind::Rotate => {
                let mut angles = [0.0; 3];
                if let Some(PointMap::Rotate { axis, angle, .. }) = map
                    && let Some(index) = (0..3).find(|i| axis[*i].abs() == 1.0)
                {
                    angles[index] = angle.to_degrees() * axis[index];
                }
                angles
            }
            GizmoKind::Scale => match map {
                Some(PointMap::Scale { factors, .. }) => factors.to_array(),
                _ => [1.0; 3],
            },
        })
    }

    /// The tool dialog while a transform tool is active (see the module).
    pub(super) fn show_tool_dialog(&mut self, ctx: &egui::Context, overlay: &mut OverlayLayout) {
        if !self.is_transform_tool_active() {
            return;
        }
        self.transform.dialog.had_focus = self.transform.dialog.has_focus_now;
        let id = egui::Id::new("tool_dialog");
        let place = overlay.place_area(ctx, id, OverlaySide::Information, OverlayEdge::Top);
        let operation = self.transform_operation();
        let fields = self.dialog_fields(operation);
        let n_fields = fields.len();
        let has_mode = operation == GizmoKind::Move;
        let shown = self.dialog_values(operation);
        let is_absolute = self.transform.dialog.is_absolute;
        if let Some(request) = self.transform.dialog.focus_request.take() {
            let mode_id = self.transform.dialog.mode_id;
            ctx.memory_mut(|m| match request {
                DialogFocus::Field(index) => m.request_focus(field_id(index)),
                DialogFocus::Mode => {
                    if let Some(id) = mode_id {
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
        let title = self.transform_title();
        let view_turn = match self.transform.drag.as_ref().map(|d| d.map) {
            Some(PointMap::Rotate { axis, angle, .. }) if (0..3).all(|i| axis[i].abs() != 1.0) => {
                Some(angle.to_degrees())
            }
            _ => None,
        };
        let constraint = self.effective_constraint();
        let lock = match (constraint.label(), operation) {
            (Some(lock), _) => lock,
            (None, GizmoKind::Move) => Message::new(status::window::tool::FREE_MOVE).resolve(),
            (None, GizmoKind::Rotate) => Message::new(status::window::tool::FREE_ROTATE).resolve(),
            (None, GizmoKind::Scale) => Message::new(status::window::tool::FREE_SCALE).resolve(),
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
        let mut committed: Option<(usize, String)> = None;
        let mut next_focus: Option<DialogFocus> = None;
        egui::Area::new(id).fixed_pos(place.min).show(ctx, |ui| {
            crate::ui::help::window_area(ui, text_src::help::tool_dialog::WINDOW);
            egui::Frame::popup(ui.style())
                .multiply_with_opacity(0.95)
                .show(ui, |ui| {
                    ui.spacing_mut().item_spacing.y = 3.0;
                    ui.label(egui::RichText::new(title).strong());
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
                    for (index, (label, colour, unit)) in fields.iter().enumerate() {
                        ui.horizontal(|ui| {
                            let text = egui::RichText::new(label);
                            ui.label(match colour {
                                Some(colour) => text.color(*colour),
                                None => text,
                            });
                            let dialog = &mut self.transform.dialog;
                            let is_editing = dialog.editing == Some(index);
                            if !is_editing {
                                dialog.texts[index] =
                                    shown.map(|v| field_text(v[index])).unwrap_or_default();
                            }
                            let field = ui.add_enabled(
                                shown.is_some(),
                                egui::TextEdit::singleline(&mut dialog.texts[index])
                                    .id(field_id(index))
                                    .desired_width(DIALOG_FIELD_WIDTH)
                                    .lock_focus(true),
                            );
                            dialog.texts[index].retain(|c| c != '\t');
                            if field.gained_focus() {
                                dialog.editing = Some(index);
                            }
                            if field.has_focus() {
                                let (is_tab, is_back) = ui
                                    .input(|i| (i.key_pressed(egui::Key::Tab), i.modifiers.shift));
                                if is_tab {
                                    committed = Some((index, dialog.texts[index].clone()));
                                    dialog.editing = None;
                                    let is_last = index + 1 == n_fields;
                                    next_focus = Some(match (index, is_back) {
                                        (0, true) => DialogFocus::Nothing,
                                        (_, true) => DialogFocus::Field(index - 1),
                                        (_, false) if is_last && has_mode => DialogFocus::Mode,
                                        (_, false) if is_last => DialogFocus::Nothing,
                                        (_, false) => DialogFocus::Field(index + 1),
                                    });
                                }
                            }
                            if field.lost_focus() && dialog.editing == Some(index) {
                                if ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                                    committed = Some((index, dialog.texts[index].clone()));
                                }
                                dialog.editing = None;
                            }
                            ui.label(egui::RichText::new(unit).weak());
                        });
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
                });
        });
        if is_mode_clicked {
            self.transform.dialog.is_absolute = !self.transform.dialog.is_absolute;
        }
        if let Some(focus) = next_focus {
            self.transform.dialog.focus_request = Some(focus);
            ctx.request_repaint();
        }
        if let Some((index, text)) = committed {
            self.commit_dialog_value(index, &text);
        }
        self.transform.dialog.has_focus_now = self.is_dialog_focused(ctx);
    }

    /// Applies a value typed in the dialog's field `index`:
    /// - move: in absolute mode the pivot goes to it, in Δ mode it is the move along that
    ///   axis (dictionary units); the selection moves with the pivot as one undoable step, or
    ///   only the pivot moves while it is being edited;
    /// - rotate: the angle in degrees about that axis through the pivot;
    /// - scale: the factor along that axis, at least `MIN_SCALE_FACTOR`.
    pub(super) fn commit_dialog_value(&mut self, index: usize, text: &str) {
        let Some(value) = parse_field(text) else {
            if !text.trim().is_empty() {
                self.notices.post(
                    Severity::Warning,
                    Message::new(report::tools::NOT_A_NUMBER).with("text", text),
                );
            }
            return;
        };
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
                if delta == DVec3::ZERO {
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
                        axis: Axis::ALL[index].vector(),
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
                self.transform_selection(
                    PointMap::Scale {
                        pivot,
                        factors: scale_factors(value, TransformConstraint::Axis(axis)),
                    },
                    Placement::Typed,
                    self.relation_policy(),
                );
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
