//! The Shape part of the edge editor: the kind of shape and its fields.
//!
//! An arc is through a point (the default) or by angle and axis, switchable without changing
//! the curve; its radius can be typed (the arc keeps its side and the way round), and Flip
//! turns it to the other side. Splines, poly-lines and B-splines list their points, with
//! "+ point" and a remove button per row, and can spread a number of points evenly along the
//! current curve. Projections pick their geometry. Changing the kind keeps the curve where it
//! can. Lengths are typed in the display unit; the fields hold text and give a [`LineShape`]
//! seen from the window's start.

use crate::ui::help::HelpHover;
use crate::ui::number_field::{FieldUnit, number_text_field};
use glam::DVec3;
use mesh_model::{LineShape, arc_geometry, points_along};

use super::patch_types::{
    FIELD_WIDTH, NUMBER_WIDTH, VectorText, parse_vector, vector_row, vector_text,
};
use super::tool_dialog::{field_text, parse_field};
use crate::editing::edge_shapes::{
    ShapeKind, across, arc_by_angle, arc_by_point, arc_point_for_radius, converted, flipped_arc,
    interior_points, with_point_inserted, with_points,
};
use text_src::{Message, ReportId, help, labels, report, status};

/// How an arc is given.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum ArcForm {
    /// `arc a b (x y z)`: through a point.
    #[default]
    ThroughPoint,
    /// `arc a b angle (axis)`.
    AngleAxis,
}

/// The shape of an edge being edited.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct ShapeFields {
    kind: ShapeKind,
    arc_form: ArcForm,
    point: VectorText,
    angle: String,
    axis: VectorText,
    radius: String,
    points: Vec<VectorText>,
    n_spread: String,
    first_geometry: String,
    second_geometry: String,
    /// Metres per display unit.
    factor: f64,
}

/// Where the edge lies, for the operations that need its ends.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct EdgePlace {
    /// The start (the window's start), in metres.
    pub(super) start: DVec3,
    /// The end, in metres.
    pub(super) end: DVec3,
    /// The side a new arc bulges to (away from the blocks).
    pub(super) side: DVec3,
}

impl ShapeFields {
    /// The fields showing `shape` (seen from the start), lengths in display units of `factor`
    /// metres.
    pub(super) fn of(place: &EdgePlace, shape: &LineShape, factor: f64) -> Self {
        let factor = if factor > 0.0 { factor } else { 1.0 };
        let mut fields = Self {
            kind: ShapeKind::of(shape),
            arc_form: ArcForm::ThroughPoint,
            point: ["0", "0", "0"].map(String::from),
            angle: String::new(),
            axis: ["0", "0", "1"].map(String::from),
            radius: String::new(),
            points: Vec::new(),
            n_spread: "3".to_string(),
            first_geometry: String::new(),
            second_geometry: String::new(),
            factor,
        };
        match shape {
            LineShape::ArcThroughPoint(point) => fields.point = vector_text(*point, factor),
            LineShape::ArcAngleAxis { angle_deg, axis } => {
                fields.arc_form = ArcForm::AngleAxis;
                fields.angle = field_text(*angle_deg);
                fields.axis = [axis.x, axis.y, axis.z].map(field_text);
            }
            LineShape::Project(names) | LineShape::ProjectCurve(names) => {
                fields.first_geometry = names.first().cloned().unwrap_or_default();
                fields.second_geometry = names.get(1).cloned().unwrap_or_default();
            }
            other => {
                if let Some(points) = interior_points(other) {
                    fields.points = points.iter().map(|p| vector_text(*p, factor)).collect();
                }
            }
        }
        if let Some(arc) = arc_geometry(place.start, place.end, shape) {
            fields.radius = field_text(arc.radius / factor);
        }
        fields
    }

    /// The shape the fields describe, seen from the start.
    ///
    /// # Errors
    /// A number that is not one, a zero axis, a projection without geometry.
    pub(super) fn value(&self) -> Result<LineShape, Message<ReportId>> {
        let factor = self.factor;
        Ok(match self.kind {
            ShapeKind::Straight => LineShape::Straight,
            ShapeKind::Arc => match self.arc_form {
                ArcForm::ThroughPoint => LineShape::ArcThroughPoint(parse_vector(
                    &self.point,
                    factor,
                    Message::new(report::fields::ARC_POINT),
                )?),
                ArcForm::AngleAxis => {
                    let axis =
                        parse_vector(&self.axis, 1.0, Message::new(report::fields::ARC_AXIS))?;
                    if axis.length() == 0.0 {
                        return Err(Message::new(report::edges::ARC_AXIS_ZERO));
                    }
                    LineShape::ArcAngleAxis {
                        angle_deg: parse_field(&self.angle)
                            .ok_or_else(|| Message::new(report::fields::ARC_ANGLE_NOT_NUMBER))?,
                        axis,
                    }
                }
            },
            ShapeKind::Spline | ShapeKind::PolyLine | ShapeKind::BSpline => {
                let points = self
                    .points
                    .iter()
                    .enumerate()
                    .map(|(i, text)| {
                        parse_vector(
                            text,
                            factor,
                            Message::new(report::fields::POINT_N).with("n", i + 1),
                        )
                    })
                    .collect::<Result<Vec<_>, _>>()?;
                if points.is_empty() {
                    return Err(Message::new(report::edges::SHAPE_NEEDS_POINT)
                        .with("shape", self.kind.label().to_lowercase()));
                }
                with_points(self.kind, points)
            }
            ShapeKind::Project | ShapeKind::ProjectCurve => {
                if self.first_geometry.is_empty() {
                    return Err(Message::new(report::edges::PICK_PROJECTION_GEOMETRY));
                }
                let mut names = vec![self.first_geometry.clone()];
                if self.kind == ShapeKind::Project
                    && !self.second_geometry.is_empty()
                    && self.second_geometry != self.first_geometry
                {
                    names.push(self.second_geometry.clone());
                }
                if self.kind == ShapeKind::Project {
                    LineShape::Project(names)
                } else {
                    LineShape::ProjectCurve(names)
                }
            }
        })
    }

    /// Puts `shape` in the fields (after an operation on the curve).
    fn reload(&mut self, place: &EdgePlace, shape: &LineShape) {
        let n_spread = self.n_spread.clone();
        *self = Self::of(place, shape, self.factor);
        self.n_spread = n_spread;
    }

    /// The Shape rows. `geometry` are the geometry names to project onto; `unit` labels
    /// the lengths. Returns a problem to tell, if an operation could not run.
    pub(super) fn show(
        &mut self,
        ui: &mut egui::Ui,
        place: &EdgePlace,
        geometry: &[String],
        unit: &str,
    ) -> Option<Message<ReportId>> {
        let mut problem = None;
        let before = self.kind;
        ui.horizontal(|ui| {
            ui.label(text_src::label(labels::edit_edge::SHAPE));
            egui::ComboBox::from_id_salt("edge_shape_kind")
                .selected_text(self.kind.label())
                .width(FIELD_WIDTH)
                .show_ui(ui, |ui| {
                    for kind in ShapeKind::ALL {
                        ui.selectable_value(&mut self.kind, kind, kind.label());
                    }
                });
        });
        if self.kind != before {
            // Turn the curve as it was into the new kind, so it does not jump.
            let wanted = self.kind;
            self.kind = before;
            let current = self.value().unwrap_or(LineShape::Straight);
            let n = parse_field(&self.n_spread).map_or(3, |n| n.max(1.0) as usize);
            let first = geometry.first().cloned().into_iter().collect::<Vec<_>>();
            let shape = converted(
                place.start,
                place.end,
                &current,
                wanted,
                n,
                place.side,
                &first,
            );
            self.reload(place, &shape);
            self.kind = wanted;
        }
        match self.kind {
            ShapeKind::Arc => problem = self.show_arc(ui, place, unit),
            ShapeKind::Spline | ShapeKind::PolyLine | ShapeKind::BSpline => {
                problem = self.show_points(ui, place, unit);
            }
            ShapeKind::Project | ShapeKind::ProjectCurve => self.show_geometry(ui, geometry),
            ShapeKind::Straight => {}
        }
        problem
    }

    /// The arc's rows.
    fn show_arc(
        &mut self,
        ui: &mut egui::Ui,
        place: &EdgePlace,
        unit: &str,
    ) -> Option<Message<ReportId>> {
        let mut problem = None;
        let before = self.arc_form;
        ui.horizontal(|ui| {
            ui.label(text_src::label(labels::edit_edge::BY));
            ui.radio_value(
                &mut self.arc_form,
                ArcForm::ThroughPoint,
                text_src::label(labels::edit_edge::POINT_ON_IT),
            );
            ui.radio_value(
                &mut self.arc_form,
                ArcForm::AngleAxis,
                text_src::label(labels::edit_edge::ANGLE_AND_AXIS),
            );
        });
        if self.arc_form != before {
            let wanted = self.arc_form;
            self.arc_form = before;
            let converted = self.value().ok().and_then(|shape| match wanted {
                ArcForm::AngleAxis => arc_by_angle(place.start, place.end, &shape),
                ArcForm::ThroughPoint => arc_by_point(place.start, place.end, &shape),
            });
            match converted {
                Some(shape) => self.reload(place, &shape),
                None => {
                    self.arc_form = wanted;
                    problem = Some(Message::new(report::edges::ARC_NOT_CONVERTED));
                }
            }
        }
        match self.arc_form {
            ArcForm::ThroughPoint => vector_row(
                ui,
                text_src::label(labels::edit_edge::POINT_2),
                &mut self.point,
                unit,
            ),
            ArcForm::AngleAxis => {
                ui.horizontal(|ui| {
                    ui.label(text_src::label(labels::common::ANGLE));
                    number_text_field(ui, &mut self.angle, NUMBER_WIDTH, FieldUnit::Plain);
                    ui.label("°");
                });
                vector_row(
                    ui,
                    text_src::label(labels::edit_edge::AXIS_2),
                    &mut self.axis,
                    "",
                );
                ui.horizontal(|ui| {
                    ui.label(
                        egui::RichText::new(text_src::label(labels::edit_edge::AXIS))
                            .small()
                            .weak(),
                    );
                    for (label, axis) in [("X", DVec3::X), ("Y", DVec3::Y), ("Z", DVec3::Z)] {
                        if ui.small_button(label).clicked() {
                            self.axis = [axis.x, axis.y, axis.z].map(field_text);
                        }
                    }
                });
            }
        }
        let current = self.value().ok();
        let geometry = current
            .as_ref()
            .and_then(|shape| arc_geometry(place.start, place.end, shape));
        ui.horizontal(|ui| {
            ui.label(text_src::label(labels::edit_edge::RADIUS));
            let field = number_text_field(ui, &mut self.radius, NUMBER_WIDTH, FieldUnit::Length);
            ui.label(unit);
            let is_entered = field.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
            if (ui
                .small_button(text_src::label(labels::common::SET))
                .help(help::edge_shape::SET_RADIUS)
                .clicked()
                || is_entered)
                && let Some(radius) = parse_field(&self.radius)
            {
                let (side, is_long) = match (&current, geometry) {
                    (Some(shape), Some(arc)) => {
                        let middle = arc.point_at(place.start, 0.5);
                        let _ = shape;
                        (
                            across(
                                place.start,
                                place.end,
                                middle - (place.start + place.end) / 2.0,
                            ),
                            arc.angle_rad > std::f64::consts::PI,
                        )
                    }
                    _ => (place.side, false),
                };
                match arc_point_for_radius(
                    place.start,
                    place.end,
                    radius * self.factor,
                    side,
                    is_long,
                ) {
                    Ok(point) => {
                        let mut shape = LineShape::ArcThroughPoint(point);
                        if self.arc_form == ArcForm::AngleAxis
                            && let Some(by_angle) = arc_by_angle(place.start, place.end, &shape)
                        {
                            shape = by_angle;
                        }
                        self.reload(place, &shape);
                    }
                    Err(text) => problem = Some(text),
                }
            }
            if ui
                .small_button(text_src::label(labels::common::FLIP))
                .help(help::edge_shape::FLIP_ARC)
                .clicked()
                && let Some(shape) = &current
            {
                let flipped = flipped_arc(place.start, place.end, shape);
                self.reload(place, &flipped);
            }
        });
        let info = match geometry {
            Some(arc) => Message::new(status::window::edit_edge::ARC_TURNS)
                .with(
                    "angle",
                    text_src::numbers::decimals(arc.angle_rad.to_degrees(), 2),
                )
                .with("x", field_text(arc.centre.x / self.factor))
                .with("y", field_text(arc.centre.y / self.factor))
                .with("z", field_text(arc.centre.z / self.factor))
                .resolve(),
            None => Message::new(status::window::edit_edge::ARC_UNBUILDABLE).resolve(),
        };
        ui.label(egui::RichText::new(info).small().weak());
        problem
    }

    /// The rows of the points of a spline, poly-line or B-spline.
    fn show_points(
        &mut self,
        ui: &mut egui::Ui,
        place: &EdgePlace,
        unit: &str,
    ) -> Option<Message<ReportId>> {
        let mut problem = None;
        let mut removed = None;
        for (index, text) in self.points.iter_mut().enumerate() {
            ui.horizontal(|ui| {
                ui.label(format!("{}", index + 1));
                for value in text.iter_mut() {
                    number_text_field(ui, value, NUMBER_WIDTH, FieldUnit::Length);
                }
                ui.label(unit);
                if ui
                    .small_button("🗑")
                    .help(help::edge_shape::REMOVE_POINT)
                    .clicked()
                {
                    removed = Some(index);
                }
            });
        }
        if let Some(index) = removed {
            self.points.remove(index);
        }
        ui.horizontal(|ui| {
            if ui
                .small_button(text_src::label(labels::edit_edge::POINT))
                .help(help::edge_shape::ADD_POINT)
                .clicked()
            {
                match self.value() {
                    Ok(shape) => {
                        let n = interior_points(&shape).map_or(0, <[DVec3]>::len);
                        let more = with_point_inserted(place.start, place.end, &shape, n);
                        self.reload(place, &more);
                    }
                    Err(text) => problem = Some(text),
                }
            }
            ui.label(text_src::label(labels::edit_edge::SPREAD));
            number_text_field(ui, &mut self.n_spread, 30.0, FieldUnit::Plain);
            if ui
                .small_button(text_src::label(labels::edit_edge::POINTS_EVENLY))
                .help(help::edge_shape::SPREAD_POINTS)
                .clicked()
            {
                let n = parse_field(&self.n_spread).map_or(3, |n| n.clamp(1.0, 100.0) as usize);
                let current = self.value().unwrap_or(LineShape::Straight);
                let points = points_along(place.start, place.end, &current, n);
                let shape = with_points(self.kind, points);
                self.reload(place, &shape);
            }
        });
        problem
    }

    /// The geometry rows of a projection.
    fn show_geometry(&mut self, ui: &mut egui::Ui, geometry: &[String]) {
        if geometry.is_empty() {
            ui.label(
                egui::RichText::new(text_src::label(
                    labels::edit_edge::DICTIONARY_HAS_NO_GEOMETRY_TO,
                ))
                .small()
                .weak(),
            );
            return;
        }
        let is_surface = self.kind == ShapeKind::Project;
        let rows: Vec<(&str, &mut String, &str, bool)> = if is_surface {
            vec![
                (
                    text_src::label(labels::edit_edge::ONTO),
                    &mut self.first_geometry,
                    "edge_geometry_first",
                    false,
                ),
                (
                    "and",
                    &mut self.second_geometry,
                    "edge_geometry_second",
                    true,
                ),
            ]
        } else {
            vec![(
                text_src::label(labels::edit_edge::ONTO),
                &mut self.first_geometry,
                "edge_geometry_first",
                false,
            )]
        };
        for (label, value, salt, can_skip) in rows {
            ui.horizontal(|ui| {
                ui.label(label);
                egui::ComboBox::from_id_salt(salt)
                    .selected_text(if value.is_empty() {
                        text_src::label(labels::common::NONE)
                    } else {
                        value.as_str()
                    })
                    .width(FIELD_WIDTH)
                    .show_ui(ui, |ui| {
                        if can_skip {
                            ui.selectable_value(
                                value,
                                String::new(),
                                text_src::label(labels::common::NONE),
                            );
                        }
                        for name in geometry {
                            ui.selectable_value(value, name.clone(), name);
                        }
                    });
            });
        }
        ui.label(
            egui::RichText::new(text_src::label(
                labels::edit_edge::DRAWN_ALONG_SURFACE_WHEN_ITS,
            ))
            .small()
            .weak(),
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn place() -> EdgePlace {
        EdgePlace {
            start: DVec3::ZERO,
            end: DVec3::X * 2.0,
            side: DVec3::Y,
        }
    }

    #[test]
    fn shape_fields_round_trip_every_kind() {
        for shape in [
            LineShape::Straight,
            LineShape::ArcThroughPoint(DVec3::new(1.0, 0.5, 0.0)),
            LineShape::ArcAngleAxis {
                angle_deg: 90.0,
                axis: DVec3::Z,
            },
            LineShape::Spline(vec![DVec3::new(0.5, 0.25, 0.0), DVec3::new(1.5, 0.25, 0.0)]),
            LineShape::PolyLine(vec![DVec3::new(1.0, 0.75, 0.0)]),
            LineShape::BSpline(vec![DVec3::new(1.0, -0.5, 0.0)]),
            LineShape::Project(vec!["ball".into(), "plate".into()]),
            LineShape::ProjectCurve(vec!["curve".into()]),
        ] {
            let fields = ShapeFields::of(&place(), &shape, 0.001);
            assert_eq!(fields.value(), Ok(shape.clone()), "{shape:?}");
        }
    }

    #[test]
    fn a_spline_needs_points_and_an_arc_axis_is_not_zero() {
        let mut fields = ShapeFields::of(&place(), &LineShape::Spline(vec![DVec3::Y]), 1.0);
        fields.points.clear();
        assert!(
            fields
                .value()
                .unwrap_err()
                .to_string()
                .contains("at least one point")
        );
        let mut fields = ShapeFields::of(
            &place(),
            &LineShape::ArcAngleAxis {
                angle_deg: 90.0,
                axis: DVec3::Z,
            },
            1.0,
        );
        fields.axis = ["0", "0", "0"].map(String::from);
        assert!(fields.value().unwrap_err().to_string().contains("zero"));
    }
}
