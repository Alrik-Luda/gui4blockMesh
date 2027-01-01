//! The tool dialog of the transform tools, on the information side
//! below the patch legend.
//!
//! It shows the total of the step the tool goes on with, or would make: see
//! [`super::step_moves::transform_rows`] for its rows. What is typed applies as soon as its
//! field is left.
//!
//! While the pivot is being edited it shows the pivot instead: the Δ / absolute switch, then
//! x, y and z in the dictionary's units. `Tab` goes through the fields and the switch, then
//! out; `Enter` in a field commits it and leaves, `Tab` commits it and goes on, `Esc` leaves
//! without committing.
//!
//! Below are what holds for both: local coordinates, the lock, and what a drag with `Ctrl`
//! held snaps to. During a drag the fields show what the drag does.

use crate::ui::help::HelpHover;
use glam::DVec3;

use super::ViewportApp;
use super::element_section::control_point_fields;
use super::step_moves::{ShownTransform, TotalFields, TypedChange, transform_rows};
use super::step_tool::ToolTotal;
use crate::editing::{Axis, PointMap, TransformConstraint};
use crate::ui::number_field::{FieldUnit, is_escape_pressed, read};
use crate::ui::overlay::{OverlayEdge, OverlayLayout, OverlaySide};
use crate::viewport::gizmos::transform::{GizmoKind, axis_colour};
use diagnostics::Severity;
use text_src::{Message, help, labels, status};

/// Width of the text fields in the tool dialog, in points.
const DIALOG_FIELD_WIDTH: f32 = 96.0;

/// Which part of the tool dialog should get the keyboard next frame.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum DialogFocus {
    /// A field, by index.
    Field(usize),
    /// The Δ / absolute switch of the pivot.
    Mode,
    /// Nothing: leave the dialog.
    Nothing,
}

/// The tool dialog's state.
#[derive(Clone, Debug)]
pub(super) struct ToolDialog {
    /// True while the pivot is typed as a place, false for a distance (Δ).
    pub(super) is_absolute: bool,
    /// True if a move drag with `Ctrl` snaps onto points.
    pub(super) snaps_to_points: bool,
    /// True if a move drag with `Ctrl` snaps to the grid (only with a plane or axis lock).
    pub(super) snaps_to_grid: bool,
    /// True if a move drag with `Ctrl` snaps onto the geometry surfaces that are shown:
    /// their vertices, their edges and their faces.
    pub(super) snaps_to_geometry: bool,
    /// True for the axes a move goes to a place along, false for those it goes by a distance
    /// along.
    pub(super) goes_to_place: [bool; 3],
    /// The fields of a step's total, for the keyboard.
    pub(super) total_fields: Vec<egui::Id>,
    /// Which of them had the keyboard at the end of the last frame.
    total_field: Option<usize>,
    /// The text of each field of the pivot while it is being typed in.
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
            goes_to_place: [false; 3],
            total_fields: Vec::new(),
            total_field: None,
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

/// The id of a field of the pivot in the tool dialog (0, 1, 2).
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

    /// What the fields of the pivot show, in the dictionary's units: its place, or how far a
    /// drag has moved it. `None` without a selection.
    fn pivot_values(&self) -> Option<[f64; 3]> {
        let pivot = self.transform_pivot()?;
        let shown = if self.transform.dialog.is_absolute {
            pivot
        } else {
            let delta = match self.transform.drag.as_ref().map(|d| d.map) {
                Some(PointMap::Translate(delta)) => delta,
                _ => DVec3::ZERO,
            };
            // A Δ is shown along the frame's axes.
            self.transform_axes().transpose() * delta
        };
        Some((shown / self.metres_per_unit()).to_array())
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
        self.sync_tool_step();
        let total = self.tool_total();
        let mut total_fields = TotalFields {
            focus: self.hand_over_focus(ctx),
            ..TotalFields::default()
        };
        let mut typed_total = None;
        let title = (total.as_ref().and_then(|total| total.index)).map_or_else(
            || self.transform_title().to_string(),
            |index| self.step_title(index),
        );
        let (factor, unit) = (self.metres_per_unit(), self.unit_label());
        let shown_pivot = self.pivot_values();
        let has_local_frame = self.picks_local_frame().is_some();
        let is_local = self.transform.is_local && has_local_frame;
        let hints = self.drag_hints();
        let is_pivot_editing = self.transform.is_pivot_editing;
        let mut pivot_answer = PivotAnswer::default();
        let mut is_local_clicked = false;
        let control_point = (self.single_control_point())
            .filter(|_| self.transform_operation() == GizmoKind::Move && !is_pivot_editing);
        let mut typed_place = None;
        let mut is_open = true;
        super::side_panel::Dialog::with_id(id, title, text_src::help::tool_dialog::WINDOW).show_at(
            ctx,
            dock,
            place,
            &mut is_open,
            |ui| {
                if let Some(total) = &total {
                    typed_total = total_rows(ui, total, factor, &unit, &mut total_fields);
                }
                if let Some((point, at)) = control_point {
                    typed_place = control_point_fields(ui, point, at, factor, &unit);
                }
                if is_pivot_editing {
                    pivot_answer = pivot_rows(ui, &mut self.transform.dialog, shown_pivot, &unit);
                }
                is_local_clicked = ui
                    .add_enabled(
                        has_local_frame,
                        egui::Button::new(text_src::label(labels::tool_dialog::LOCAL_COORDINATES))
                            .selected(is_local),
                    )
                    .help(help::tool_dialog::LOCAL_COORDINATES)
                    .clicked();
                if is_pivot_editing && shown_pivot.is_some() {
                    pivot_answer.is_to_origin = ui
                        .button(text_src::label(labels::tool_dialog::PIVOT_TO_ORIGIN))
                        .help(help::tool_dialog::PIVOT_TO_ORIGIN)
                        .clicked();
                }
                show_drag_hints(ui, &mut self.transform.dialog, &hints);
                if shown_pivot.is_none() {
                    small_weak(
                        ui,
                        text_src::label(labels::tool_dialog::SELECT_SOMETHING_FIRST),
                    );
                }
            },
        );
        if !is_open {
            // A tool's options close with the tool.
            self.leave_transform_tools();
            return;
        }
        if is_local_clicked {
            self.toggle_local_frame();
        }
        self.take_pivot_answer(ctx, pivot_answer);
        if self.has_tool_total() {
            self.follow_total_fields(ctx, &total_fields.ids);
        }
        self.transform.dialog.total_fields = total_fields.ids;
        if let (Some(total), Some(typed)) = (&total, typed_total) {
            self.take_typed_total(total, typed);
        }
        if let (Some((_, at)), Some(to)) = (control_point, typed_place) {
            self.take_moved_control_points(&PointMap::Translate(to - at));
        }
        self.transform.dialog.has_focus_now = self.is_dialog_focused(ctx);
    }

    /// Gives the keyboard to the part of the dialog that was asked for last frame; the row of
    /// the total that should take it, if it is one.
    fn hand_over_focus(&mut self, ctx: &egui::Context) -> Option<usize> {
        let has_total = self.has_tool_total();
        let dialog = &mut self.transform.dialog;
        match dialog.focus_request.take()? {
            DialogFocus::Field(index) if has_total => return Some(index),
            DialogFocus::Field(index) => ctx.memory_mut(|m| m.request_focus(field_id(index))),
            DialogFocus::Mode => {
                if let Some(id) = dialog.mode_id {
                    ctx.memory_mut(|m| m.request_focus(id));
                }
            }
            DialogFocus::Nothing => ctx.memory_mut(|m| {
                if let Some(focused) = m.focused() {
                    m.surrender_focus(focused);
                }
            }),
        }
        None
    }

    /// What the dialog says about the drag under way, or the next one.
    fn drag_hints(&self) -> DragHints {
        let operation = self.transform_operation();
        let constraint = self.effective_constraint();
        let lock = constraint.label().unwrap_or_else(|| {
            Message::new(match operation {
                GizmoKind::Move => status::window::tool::FREE_MOVE,
                GizmoKind::Rotate => status::window::tool::FREE_ROTATE,
                GizmoKind::Scale => status::window::tool::FREE_SCALE,
            })
            .resolve()
        });
        let lock = if self.is_transform_local() {
            Message::new(labels::tool_dialog::LOCK_LOCAL)
                .with("lock", &lock)
                .resolve()
        } else {
            lock
        };
        let has_grid = operation == GizmoKind::Move
            && self.transform.dialog.snaps_to_grid
            && constraint != TransformConstraint::Free;
        let grid = self.transform_pivot().filter(|_| has_grid).map(|at| {
            let drag = self.transform.drag.as_ref();
            let pane = drag.map_or(self.view.panes.active(), |d| d.pane);
            let step = self.grid_step_at(self.view.panes.camera(pane), at) / self.metres_per_unit();
            Message::new(labels::tool_dialog::GRID)
                .with("step", field_text(step))
                .with("unit", self.unit_label())
                .resolve()
        });
        let along = self.transform_axes().transpose();
        let view_turn = match self.transform.drag.as_ref().map(|d| d.map) {
            Some(PointMap::Rotate { axis, angle, .. })
                if (0..3).all(|i| ((along * axis)[i].abs() - 1.0).abs() >= 1e-9) =>
            {
                Some(angle.to_degrees())
            }
            _ => None,
        };
        DragHints {
            operation,
            lock,
            grid,
            view_turn,
        }
    }

    /// Does what was asked for in the rows of the pivot.
    fn take_pivot_answer(&mut self, ctx: &egui::Context, answer: PivotAnswer) {
        let dialog = &mut self.transform.dialog;
        if answer.is_mode_clicked {
            dialog.is_absolute = !dialog.is_absolute;
        }
        if let Some(focus) = answer.next_focus {
            dialog.focus_request = Some(focus);
            ctx.request_repaint();
        }
        if answer.is_to_origin {
            self.transform.set_pivot(DVec3::ZERO, &self.pick.selection);
        }
        if let Some((index, text)) = answer.committed {
            self.commit_pivot(index, &text);
        }
    }

    /// Lets `Tab` go from field to field of the total, past the choices between them.
    fn follow_total_fields(&mut self, ctx: &egui::Context, fields: &[egui::Id]) {
        let (is_tab, is_back) = ctx.input(|i| (i.key_pressed(egui::Key::Tab), i.modifiers.shift));
        let dialog = &mut self.transform.dialog;
        if let Some(at) = dialog.total_field.filter(|_| is_tab) {
            let next = if is_back {
                at.checked_sub(1)
            } else {
                Some(at + 1).filter(|next| *next < fields.len())
            };
            dialog.focus_request = Some(next.map_or(DialogFocus::Nothing, DialogFocus::Field));
            ctx.request_repaint();
        }
        let focused = ctx.memory(|memory| memory.focused());
        dialog.total_field = fields.iter().position(|id| Some(*id) == focused);
    }

    /// Takes the pivot where its field `index` says: to that place along the axis, or that far
    /// along it. An error is posted if `text` is no number, variable or expression.
    pub(super) fn commit_pivot(&mut self, index: usize, text: &str) {
        if text.trim().is_empty() {
            return;
        }
        let value = match read(&self.field_variables(), text, FieldUnit::Length) {
            Ok(input) => input.value() * self.metres_per_unit(),
            Err(problem) => {
                self.messages.notices.post(Severity::Error, problem);
                return;
            }
        };
        let Some(pivot) = self.resting_pivot() else {
            return;
        };
        let to = if self.transform.dialog.is_absolute {
            let mut to = pivot;
            to[index] = value;
            to
        } else {
            // A Δ is along the frame's axes.
            pivot + self.transform_axes().col(index) * value
        };
        self.transform.set_pivot(to, &self.pick.selection);
    }
}

/// What the dialog says about a drag.
struct DragHints {
    operation: GizmoKind,
    /// The lock, in words.
    lock: String,
    /// The grid's step, if the drag snaps to one.
    grid: Option<String>,
    /// How far a drag has turned about no axis in particular, in degrees.
    view_turn: Option<f64>,
}

/// What was done in the rows of the pivot.
#[derive(Default)]
struct PivotAnswer {
    /// A field left with a value, and its text.
    committed: Option<(usize, String)>,
    /// Where the keyboard goes next.
    next_focus: Option<DialogFocus>,
    /// The Δ / absolute switch was clicked.
    is_mode_clicked: bool,
    /// The pivot goes to the origin.
    is_to_origin: bool,
}

/// The rows of the tool's total; what was typed in them.
fn total_rows(
    ui: &mut egui::Ui,
    total: &ToolTotal,
    factor: f64,
    unit: &str,
    fields: &mut TotalFields,
) -> Option<TypedChange> {
    let shown = ShownTransform {
        key: "total",
        transform: &total.transform,
        pivot: Some(total.pivot),
        tool_axes: Some(total.axes),
        has_step: total.index.is_some(),
    };
    let grid = egui::Grid::new("tool_total")
        .num_columns(2)
        .spacing([8.0, 6.0]);
    let shown = grid.show(ui, |ui| transform_rows(ui, &shown, factor, unit, fields));
    shown.inner
}

/// The rows of the pivot while it is edited: x, y and z, which show `shown` (disabled without
/// it) in `unit`, and the Δ / absolute switch.
fn pivot_rows(
    ui: &mut egui::Ui,
    dialog: &mut ToolDialog,
    shown: Option<[f64; 3]>,
    unit: &str,
) -> PivotAnswer {
    let mut answer = PivotAnswer::default();
    for axis in Axis::ALL {
        ui.horizontal(|ui| {
            let index = axis.index();
            ui.label(egui::RichText::new(axis.label().to_lowercase()).color(axis_colour(axis)));
            let shown_text = shown.map(|v| field_text(v[index])).unwrap_or_default();
            pivot_field(ui, dialog, index, shown.map(|_| shown_text), &mut answer);
            ui.label(egui::RichText::new(unit).weak());
        });
    }
    let mode_text = text_src::label(if dialog.is_absolute {
        labels::tool_dialog::ABSOLUTE_PIVOT_POSITION
    } else {
        labels::tool_dialog::RELATIVE_MOVE
    });
    let mode = ui.add(egui::Button::new(mode_text).selected(dialog.is_absolute));
    dialog.mode_id = Some(mode.id);
    answer.is_mode_clicked = mode.clicked();
    answer
}

/// Field `index` of the pivot, showing `shown` (disabled without it).
fn pivot_field(
    ui: &mut egui::Ui,
    dialog: &mut ToolDialog,
    index: usize,
    shown: Option<String>,
    answer: &mut PivotAnswer,
) {
    let is_enabled = shown.is_some();
    let shown = shown.unwrap_or_default();
    if dialog.editing != Some(index) {
        dialog.texts[index].clone_from(&shown);
    }
    let field = ui.add_enabled(
        is_enabled,
        egui::TextEdit::singleline(&mut dialog.texts[index])
            .id(field_id(index))
            .desired_width(DIALOG_FIELD_WIDTH)
            .lock_focus(true),
    );
    dialog.texts[index].retain(|c| c != '\t');
    // egui may already have moved the focus on Tab, at the start of the frame: the Tab
    // belongs to the field that was being typed in, and only one field handles it.
    let was_editing = dialog.editing == Some(index);
    if field.gained_focus() {
        dialog.editing = Some(index);
    }
    let (is_tab, is_back) = ui.input(|i| (i.key_pressed(egui::Key::Tab), i.modifiers.shift));
    if is_tab && (field.has_focus() || was_editing) && answer.next_focus.is_none() {
        answer.committed = Some((index, dialog.texts[index].clone()));
        dialog.editing = None;
        answer.next_focus = Some(match (index, is_back) {
            (0, true) => DialogFocus::Nothing,
            (_, true) => DialogFocus::Field(index - 1),
            (2, false) => DialogFocus::Mode,
            (_, false) => DialogFocus::Field(index + 1),
        });
    }
    if field.lost_focus() && dialog.editing == Some(index) {
        let is_enter = ui.input(|i| i.key_pressed(egui::Key::Enter));
        let is_changed = dialog.texts[index].trim() != shown;
        if is_enter || (is_changed && !is_escape_pressed(ui.ctx())) {
            answer.committed = Some((index, dialog.texts[index].clone()));
        }
        dialog.editing = None;
    }
}

fn small_weak(ui: &mut egui::Ui, text: impl Into<String>) {
    ui.label(egui::RichText::new(text).small().weak());
}

/// The lock, and what a drag with `Ctrl` held does.
fn show_drag_hints(ui: &mut egui::Ui, dialog: &mut ToolDialog, hints: &DragHints) {
    let lock = Message::new(labels::tool_dialog::LOCK).with("lock", &hints.lock);
    small_weak(ui, lock.resolve());
    ui.separator();
    match hints.operation {
        GizmoKind::Move => {
            small_weak(
                ui,
                text_src::label(labels::tool_dialog::SNAP_WHILE_CTRL_IS_HELD),
            );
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
            if let Some(grid) = &hints.grid {
                small_weak(ui, grid);
            }
        }
        GizmoKind::Rotate => {
            small_weak(
                ui,
                text_src::label(labels::tool_dialog::CTRL_WHILE_DRAGGING_STEPS_OF_2),
            );
            if let Some(turn) = hints.view_turn {
                let turning =
                    Message::new(status::window::tool::TURNING).with("angle", field_text(turn));
                small_weak(ui, turning.resolve());
            }
        }
        GizmoKind::Scale => small_weak(
            ui,
            text_src::label(labels::tool_dialog::CTRL_WHILE_DRAGGING_STEPS_OF),
        ),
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
