//! The rows of a move, a turn or a scaling.

use super::{AXIS_NAMES, FIELD_WIDTH, TypedChange, axis_text, step_value};
use crate::editing::step_changes::{Change, MoveAlong, StepPivot, Transform};
use crate::editing::steps::StepValue;
use crate::ui::help::HelpHover;
use crate::ui::number_field::{FieldInput, FieldUnit, typed_number};
use crate::viewport::gizmos::axes::axis_colour;
use crate::viewport::scene::point_label;
use glam::{DMat3, DVec3};
use text_src::{Message, help, labels};

/// A transform as a dialog shows it.
pub(in crate::app) struct ShownTransform<'a> {
    /// Tells its fields from those of other dialogs.
    pub(in crate::app) key: &'a str,
    pub(in crate::app) transform: &'a Transform,
    /// Where its pivot was and is; `None` if it was not carried out.
    pub(in crate::app) pivot: Option<(DVec3, DVec3)>,
    /// The axes of the tool in whose dialog it is shown; `None` in the step's own.
    pub(in crate::app) tool_axes: Option<DMat3>,
    /// False if there is no step yet, only the tool.
    pub(in crate::app) has_step: bool,
}

/// The value fields of a transform, for the keyboard.
#[derive(Default)]
pub(in crate::app) struct TotalFields {
    /// The field to give the keyboard to.
    pub(in crate::app) focus: Option<usize>,
    /// The fields that were drawn.
    pub(in crate::app) ids: Vec<egui::Id>,
}

impl TotalFields {
    /// A [`typed_number`] field that takes part in the keyboard's way through the dialog.
    fn number(
        &mut self,
        ui: &mut egui::Ui,
        key: &str,
        value: f64,
        expression: Option<&str>,
        unit: FieldUnit,
    ) -> Option<FieldInput> {
        let id = crate::ui::number_field::typed_text_id(ui, key);
        if self.focus == Some(self.ids.len()) {
            ui.memory_mut(|memory| memory.request_focus(id));
        }
        self.ids.push(id);
        typed_number(ui, key, value, expression, FIELD_WIDTH, unit)
    }
}

/// The rows of `shown`, in a grid of two columns; what was typed. Lengths are in units of
/// `factor` metres called `unit`.
pub(in crate::app) fn transform_rows(
    ui: &mut egui::Ui,
    shown: &ShownTransform,
    factor: f64,
    unit: &str,
    fields: &mut TotalFields,
) -> Option<TypedChange> {
    let transform = shown.transform;
    let mut typed = match &transform.change {
        Change::Move { .. } => move_rows(ui, shown, factor, unit, fields),
        Change::Rotate { axis, angle } => turn_rows(ui, shown, *axis, angle, fields),
        Change::Scale { factors, .. } => {
            let mut typed = None;
            for (i, value) in factors.iter().enumerate() {
                axis_name(ui, i);
                let key = format!("factor.{i}");
                let input = plain_field(ui, shown, &key, value, "×", fields);
                typed = input.map(|input| TypedChange::Factor(i, input)).or(typed);
                ui.end_row();
            }
            typed
        }
    };
    if !matches!(&transform.change, Change::Move { .. }) {
        ui.label(text_src::label(labels::step_tree::PIVOT));
        ui.horizontal(|ui| match &transform.pivot {
            StepPivot::Middle => {
                ui.label(text_src::label(labels::step_tree::MIDDLE));
            }
            StepPivot::Point(id) => {
                ui.label(point_label(*id, None));
            }
            StepPivot::At(at) => {
                for i in 0..3 {
                    axis_name(ui, i);
                    let key = format!("{}.pivot.{i}", shown.key);
                    let (value, kind) = (at[i] / factor, FieldUnit::Length);
                    if let Some(input) = typed_number(ui, &key, value, None, PIVOT_WIDTH, kind) {
                        typed = Some(TypedChange::Pivot(i, input));
                    }
                }
                ui.weak(unit);
            }
        });
        ui.end_row();
    }
    if shown.has_step {
        ui.label("");
        let mut is_anchored = transform.is_anchored;
        let text = text_src::label(labels::step_tree::ANCHORED);
        let anchored = ui
            .checkbox(&mut is_anchored, text)
            .help(help::step_tree::ANCHORED);
        if anchored.changed() {
            typed = Some(TypedChange::Anchored(is_anchored));
        }
        ui.end_row();
    }
    typed
}

/// An axis's name in its colour.
pub(super) fn axis_name(ui: &mut egui::Ui, axis: usize) {
    let colour = axis_colour(mesh_model::Axis::ALL[axis]);
    ui.label(egui::RichText::new(AXIS_NAMES[axis]).color(colour));
}

/// The field of an angle or a factor, with `sign` behind it.
pub(super) fn plain_field(
    ui: &mut egui::Ui,
    shown: &ShownTransform,
    key: &str,
    value: &StepValue,
    sign: &str,
    fields: &mut TotalFields,
) -> Option<FieldInput> {
    let (key, expression) = (format!("{}.{key}", shown.key), value.expression.as_deref());
    let row = ui.horizontal(|ui| {
        let input = fields.number(ui, &key, value.value, expression, FieldUnit::Plain);
        ui.weak(sign);
        input
    });
    row.inner
}

/// The rows of a move: along each axis by a distance, or to a place.
pub(super) fn move_rows(
    ui: &mut egui::Ui,
    shown: &ShownTransform,
    factor: f64,
    unit: &str,
    fields: &mut TotalFields,
) -> Option<TypedChange> {
    let Change::Move { frame, along } = &shown.transform.change else {
        return None;
    };
    let mut typed = None;
    for (i, along) in along.iter().enumerate() {
        axis_name(ui, i);
        ui.horizontal(|ui| {
            if *frame == DMat3::IDENTITY {
                let choice = by_or_to(ui, (shown.key, i), along, shown.pivot.is_some());
                typed = (choice.map(|to| TypedChange::IsToPlace(i, to))).or(typed.take());
            }
            let is_to_place = matches!(along, MoveAlong::To(_));
            if let MoveAlong::By(value) | MoveAlong::To(value) = along {
                let input = fields.number(
                    ui,
                    &format!("{}.move.{i}", shown.key),
                    value.value / factor,
                    value.expression.as_deref(),
                    FieldUnit::Length,
                );
                if let Some(input) = input {
                    typed = Some(TypedChange::Distance(i, input, is_to_place));
                }
                ui.weak(unit);
            }
        });
        ui.end_row();
    }
    typed
}

/// The rows of a turn by `angle` about `axis`. In the tool the other axes stand ready for a
/// turn about them.
pub(super) fn turn_rows(
    ui: &mut egui::Ui,
    shown: &ShownTransform,
    axis: DVec3,
    angle: &StepValue,
    fields: &mut TotalFields,
) -> Option<TypedChange> {
    let Some(axes) = shown.tool_axes else {
        ui.label(text_src::label(labels::step_tree::ANGLE));
        let input = plain_field(ui, shown, "angle", angle, "°", fields);
        ui.end_row();
        ui.label(text_src::label(labels::step_tree::ABOUT));
        ui.label(axis_text(axis));
        ui.end_row();
        return input.map(TypedChange::Angle);
    };
    let mut typed = None;
    let own = (0..3).find(|i| axes.col(*i).abs_diff_eq(axis, 1e-9));
    if own.is_none() {
        ui.label(axis_text(axis));
        let input = plain_field(ui, shown, "angle", angle, "°", fields);
        typed = input.map(TypedChange::Angle);
        ui.end_row();
    }
    let zero = StepValue::number(0.0);
    for i in 0..3 {
        axis_name(ui, i);
        let is_own = own == Some(i);
        let value = if is_own { angle } else { &zero };
        if let Some(input) = plain_field(ui, shown, &format!("turn.{i}"), value, "°", fields) {
            typed = Some(if is_own && shown.has_step {
                TypedChange::Angle(input)
            } else {
                TypedChange::Turn(axes.col(i), step_value(&input, 1.0))
            });
        }
        ui.end_row();
    }
    typed
}

/// The choice whether a move goes by a distance or to a place `along` an axis; true once "to"
/// is chosen, false once "by" is.
pub(super) fn by_or_to(
    ui: &mut egui::Ui,
    salt: (&str, usize),
    along: &MoveAlong,
    is_enabled: bool,
) -> Option<bool> {
    let by = text_src::label(labels::step_tree::BY);
    let to = text_src::label(labels::step_tree::TO);
    let (is_by, is_to) = (
        matches!(along, MoveAlong::By(_)),
        matches!(along, MoveAlong::To(_)),
    );
    let shown = match along {
        MoveAlong::By(_) => by.to_string(),
        MoveAlong::To(_) => to.to_string(),
        MoveAlong::Onto(point, _) => Message::new(labels::step_tree::ONTO)
            .with("point", point_label(*point, None))
            .resolve(),
    };
    let mut chosen = None;
    ui.add_enabled_ui(is_enabled, |ui| {
        egui::ComboBox::from_id_salt(("by_or_to", salt))
            .selected_text(shown)
            .width(64.0)
            .show_ui(ui, |ui| {
                if ui.selectable_label(is_by, by).clicked() && !is_by {
                    chosen = Some(false);
                }
                if ui.selectable_label(is_to, to).clicked() && !is_to {
                    chosen = Some(true);
                }
            })
            .response
            .help(help::step_tree::BY_OR_TO);
    });
    chosen
}

/// The width of a coordinate of the pivot, so that three fit beside each other.
pub(super) const PIVOT_WIDTH: f32 = 48.0;
