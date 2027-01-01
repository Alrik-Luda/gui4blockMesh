//! Rows for a direction, a point, an axis and a turn, shared by the windows that set one.

use crate::ui::help::HelpHover;
use crate::ui::number_field::NumberField;
use crate::ui::widgets::length_field;
use glam::DVec3;
use mesh_model::VertexId;
use text_src::{LabelId, help, labels};

/// A direction picked from the world axes, the view, or typed.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(in crate::app) enum DirectionChoice {
    /// A world axis.
    Axis(usize),
    /// Typed components.
    Typed(DVec3),
}

impl DirectionChoice {
    /// The unit direction (X for a typed zero).
    pub(in crate::app) fn vector(self) -> DVec3 {
        match self {
            DirectionChoice::Axis(i) => DVec3::AXES[i],
            DirectionChoice::Typed(v) => v.try_normalize().unwrap_or(DVec3::X),
        }
    }
}

/// Three fields for a position or vector shown in `factor` metres per unit.
pub(in crate::app) fn vector_fields(ui: &mut egui::Ui, value: &mut DVec3, factor: f64, unit: &str) {
    ui.horizontal(|ui| {
        for (i, axis) in ["x", "y", "z"].iter().enumerate() {
            ui.label(*axis);
            length_field(ui, &mut value[i], factor, unit);
        }
    });
}

/// The direction row: X, Y, Z or typed, and with `picking` a button that makes the next
/// click in the view pick it (an edge or a reference axis); `picking` is true while armed.
pub(in crate::app) fn direction_row(
    ui: &mut egui::Ui,
    label: &str,
    direction: &mut DirectionChoice,
    picking: Option<&mut bool>,
) {
    ui.horizontal(|ui| {
        ui.label(label);
        let is_picking = picking.as_deref().copied().unwrap_or(false);
        let mut stop_picking = false;
        for (i, name) in ["X", "Y", "Z"].iter().enumerate() {
            if ui
                .selectable_label(!is_picking && *direction == DirectionChoice::Axis(i), *name)
                .clicked()
            {
                *direction = DirectionChoice::Axis(i);
                stop_picking = true;
            }
        }
        let is_typed = matches!(direction, DirectionChoice::Typed(_));
        if ui
            .selectable_label(
                !is_picking && is_typed,
                text_src::label(labels::common::TYPED),
            )
            .clicked()
        {
            if !is_typed {
                *direction = DirectionChoice::Typed(direction.vector());
            }
            stop_picking = true;
        }
        if let Some(picking) = picking {
            if ui
                .selectable_label(*picking, text_src::label(labels::replicate::PICK_AXIS))
                .help(help::replicate::PICK_AXIS)
                .clicked()
            {
                *picking = !*picking;
            } else if stop_picking {
                *picking = false;
            }
        }
    });
    if let DirectionChoice::Typed(vector) = direction {
        vector_fields(ui, vector, 1.0, "");
    }
}

/// The axis an axis dialog (Pattern's polar mode, Revolve) sets, for [`axis_rows`].
pub(in crate::app) struct AxisRows<'a> {
    /// A point of the axis (metres).
    pub(in crate::app) point: &'a mut DVec3,
    /// Its direction.
    pub(in crate::app) direction: &'a mut DirectionChoice,
    /// The edge the axis came from, if any.
    pub(in crate::app) axis_edge: &'a mut Option<(VertexId, VertexId)>,
    /// True while the next click in the view picks the axis.
    pub(in crate::app) is_picking: &'a mut bool,
    /// True if moving the point keeps the edge note (Pattern), false if any change drops
    /// it (Revolve).
    pub(in crate::app) is_edge_kept_on_move: bool,
}

/// The axis rows Pattern's polar mode and Revolve share: where the axis came from, its
/// direction (X, Y, Z, typed or picked in the view), and the point it runs through (at the
/// pivot or typed).
pub(in crate::app) fn axis_rows(
    ui: &mut egui::Ui,
    axis: AxisRows<'_>,
    pivot: Option<DVec3>,
    factor: f64,
    unit: &str,
) {
    if axis.axis_edge.is_some() {
        ui.label(
            egui::RichText::new(text_src::label(labels::replicate::AXIS_FROM_PICKED_EDGE))
                .small()
                .weak(),
        );
    }
    let (direction_before, point_before) = (*axis.direction, *axis.point);
    direction_row(
        ui,
        text_src::label(labels::replicate::AXIS),
        axis.direction,
        Some(&mut *axis.is_picking),
    );
    if *axis.is_picking {
        ui.label(
            egui::RichText::new(text_src::label(labels::replicate::PICK_AXIS_HINT))
                .small()
                .weak(),
        );
    }
    ui.horizontal(|ui| {
        ui.label(text_src::label(labels::replicate::AXIS_THROUGH));
        if ui
            .add_enabled(
                pivot.is_some(),
                egui::Button::new(text_src::label(labels::common::AT_PIVOT)),
            )
            .help(help::replicate::DIRECTION_HANDLE)
            .clicked()
            && let Some(pivot) = pivot
        {
            *axis.point = pivot;
        }
    });
    vector_fields(ui, axis.point, factor, unit);
    let is_moved = *axis.point != point_before && !axis.is_edge_kept_on_move;
    if *axis.direction != direction_before || is_moved {
        *axis.axis_edge = None;
    }
}

/// The turn an axis dialog sets, for [`turn_rows`]: Pattern's polar copies or Revolve's
/// segments, each `angle_deg` on from the one before.
pub(in crate::app) struct TurnRows<'a> {
    /// All the way round: the instances share the circle evenly.
    pub(in crate::app) is_full_rotation: &'a mut bool,
    /// The angle from one instance to the next (degrees), when not all the way round.
    pub(in crate::app) angle_deg: &'a mut f64,
    /// How many copies or segments.
    pub(in crate::app) count: u32,
    /// The angle the full rotation gives each instance (degrees), which the fields start
    /// from when it is switched off.
    pub(in crate::app) full_angle_deg: f64,
    /// The largest angle from one instance to the next (degrees).
    pub(in crate::app) max_angle_deg: f64,
    /// "Angle between copies" or between segments.
    pub(in crate::app) between: LabelId,
    /// "Angle between original and last copy" or segment.
    pub(in crate::app) to_last: LabelId,
}

/// The "Full rotation" row Pattern's polar mode and Revolve share, and with it off two
/// linked fields: the angle from one instance to the next and from the original to the last
/// (that times the count); changing either changes the other.
pub(in crate::app) fn turn_rows(ui: &mut egui::Ui, turn: TurnRows<'_>) {
    let was_full = *turn.is_full_rotation;
    ui.horizontal(|ui| {
        ui.label(text_src::label(labels::replicate::FULL_ROTATION))
            .help(help::replicate::FULL_ROTATION);
        ui.checkbox(turn.is_full_rotation, "")
            .help(help::replicate::FULL_ROTATION);
    });
    if *turn.is_full_rotation {
        return;
    }
    if was_full {
        *turn.angle_deg = turn.full_angle_deg;
    }
    let limit = turn.max_angle_deg;
    ui.horizontal(|ui| {
        ui.label(text_src::label(turn.between))
            .help(help::replicate::ANGLE_BETWEEN);
        ui.add(
            NumberField::new(&mut *turn.angle_deg)
                .range(-limit..=limit)
                .speed(0.5)
                .suffix("°"),
        );
    });
    let count = f64::from(turn.count.max(1));
    let mut to_last = *turn.angle_deg * count;
    ui.horizontal(|ui| {
        ui.label(text_src::label(turn.to_last))
            .help(help::replicate::ANGLE_TO_LAST);
        if ui
            .add(
                NumberField::new(&mut to_last)
                    .range(-limit * count..=limit * count)
                    .speed(0.5)
                    .suffix("°"),
            )
            .changed()
        {
            *turn.angle_deg = to_last / count;
        }
    });
}
