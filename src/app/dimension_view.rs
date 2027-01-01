//! Dimensions in the view: each driving dimension drawn with its value, edited in place.
//!
//! A distance is a dashed line between its two points with its value at the middle (`Δx`
//! and the signed value for one along an axis); an angle is a short arc at the corner its
//! edges share (between their middles without one) with the value in degrees. Double-click
//! a value to type a new one: Enter sets it (one undo step, the model moves to it), Esc or
//! clicking elsewhere leaves it. A fixed area is written at its face's middle (`A`), and
//! an area or length ratio on a dashed line between the faces' or edges' middles (`×`).
//! They show while the relation marks do.

use glam::DVec3;
use mesh_model::{BlockMeshModel, Relation, RelationKind};

use super::ViewportApp;
use super::tool_dialog::field_text;
use crate::ui::help::HelpHover;
use crate::viewport::camera::CameraState;
use crate::viewport::scene::SELECTION_COLOUR;
use crate::viewport::screen_position;
use text_src::help;

/// The decimals the view writes a dimension's value with (the field for typing it shows
/// all of them).
pub(super) const VIEW_DECIMALS: usize = 3;

/// A dimension's value as the view writes it.
fn view_number(value: f64) -> String {
    text_src::numbers::decimals(value, VIEW_DECIMALS)
}

/// The colour of dimension lines and values.
const DIMENSION_COLOUR: egui::Color32 = egui::Color32::from_rgb(235, 200, 120);
/// The radius of an angle's arc, in points.
const ANGLE_ARC_PX: f32 = 22.0;

/// A dimension being typed: the relation's index and the text so far.
#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct DimensionEdit {
    /// The relation's index in the settings.
    pub(super) index: usize,
    /// What is typed.
    pub(super) text: String,
}

/// Where a dimension is drawn: the screen points of its line or arc, and where its value
/// goes.
struct Placed {
    /// A line (two points) or an arc (several).
    path: Vec<egui::Pos2>,
    /// Where the value is written.
    label_at: egui::Pos2,
}

/// The value of `relation` as the view writes it: in the display unit (`factor` metres
/// each) or degrees, to three decimals.
fn value_text(relation: &Relation, factor: f64, unit: &str) -> String {
    let value_unit = relation.kind.value_unit();
    let number = view_number(value_unit.shown(relation.value, factor));
    let unit = super::relations::value_unit_text(value_unit, unit);
    match relation.kind {
        RelationKind::DistanceAlong(axis) => {
            format!("Δ{} {number}{unit}", axis.label().to_lowercase())
        }
        RelationKind::FixedArea => format!("A {number}{unit}"),
        RelationKind::AreaRatio => format!("A ×{number}"),
        RelationKind::LengthRatio => format!("L ×{number}"),
        _ => format!("{number}{unit}"),
    }
}

/// The middle of the face with `corners` (the mean of its corners).
fn face_middle(model: &BlockMeshModel, corners: &[mesh_model::VertexId]) -> Option<DVec3> {
    let mut sum = DVec3::ZERO;
    for id in corners {
        sum += model.vertex(*id)?.world_position;
    }
    Some(sum / corners.len().max(1) as f64)
}

impl ViewportApp {
    /// Where `relation` (a dimension) is drawn in `camera`'s view of `rect`; `None` for
    /// another kind or something behind the camera.
    fn place_dimension(
        &self,
        model: &BlockMeshModel,
        relation: &Relation,
        camera: &CameraState,
        rect: egui::Rect,
    ) -> Option<Placed> {
        let at = |id| model.vertex(id).map(|v| v.world_position);
        let screen = |p: DVec3| screen_position(camera, rect, p);
        match relation.kind {
            RelationKind::Distance | RelationKind::DistanceAlong(_) => {
                let (a, b) = (
                    screen(at(*relation.points.first()?)?)?,
                    screen(at(*relation.points.get(1)?)?)?,
                );
                Some(Placed {
                    path: vec![a, b],
                    label_at: a + (b - a) / 2.0,
                })
            }
            RelationKind::Angle => {
                let (one, other) = (
                    model.line(*relation.edges.first()?)?,
                    model.line(*relation.edges.get(1)?)?,
                );
                let corner = [one.start, one.end]
                    .into_iter()
                    .find(|p| *p == other.start || *p == other.end);
                let middle =
                    |line: &mesh_model::Line| Some((at(line.start)? + at(line.end)?) / 2.0);
                let far_end = |line: &mesh_model::Line, from| {
                    at(if line.start == from {
                        line.end
                    } else {
                        line.start
                    })
                };
                let (centre, toward_one, toward_other) = match corner {
                    Some(c) => (at(c)?, far_end(one, c)?, far_end(other, c)?),
                    None => {
                        let (m1, m2) = (middle(one)?, middle(other)?);
                        ((m1 + m2) / 2.0, m1, m2)
                    }
                };
                let centre_px = screen(centre)?;
                let unit = |p: DVec3| -> Option<egui::Vec2> {
                    let offset = screen(p)? - centre_px;
                    (offset.length() > 1e-3).then(|| offset.normalized())
                };
                let (u, v) = (unit(toward_one)?, unit(toward_other)?);
                let (start, mut end) = (u.y.atan2(u.x), v.y.atan2(v.x));
                // The short way round on screen.
                while end - start > std::f32::consts::PI {
                    end -= std::f32::consts::TAU;
                }
                while start - end > std::f32::consts::PI {
                    end += std::f32::consts::TAU;
                }
                let radius = ANGLE_ARC_PX * self.gizmo_scale();
                let path: Vec<egui::Pos2> = (0..=16)
                    .map(|i| {
                        let t = start + (end - start) * i as f32 / 16.0;
                        centre_px + egui::vec2(t.cos(), t.sin()) * radius
                    })
                    .collect();
                let mid = (start + end) / 2.0;
                Some(Placed {
                    path,
                    label_at: centre_px + egui::vec2(mid.cos(), mid.sin()) * radius * 1.9,
                })
            }
            // An area at its face's middle; a ratio on a dashed line from the reference's
            // middle to the (first) follower's.
            RelationKind::FixedArea => {
                let centre = face_middle(model, relation.points.get(..4)?)?;
                Some(Placed {
                    path: Vec::new(),
                    label_at: screen(centre)?,
                })
            }
            RelationKind::AreaRatio | RelationKind::LengthRatio => {
                let (one, other) = if relation.kind == RelationKind::AreaRatio {
                    (
                        face_middle(model, relation.points.get(..4)?)?,
                        face_middle(model, relation.points.get(4..8)?)?,
                    )
                } else {
                    let middle = |id: &mesh_model::LineId| {
                        let line = model.line(*id)?;
                        Some((at(line.start)? + at(line.end)?) / 2.0)
                    };
                    (
                        middle(relation.edges.first()?)?,
                        middle(relation.edges.get(1)?)?,
                    )
                };
                let (a, b) = (screen(one)?, screen(other)?);
                Some(Placed {
                    path: vec![a, b],
                    label_at: a + (b - a) / 2.0,
                })
            }
            _ => None,
        }
    }

    /// Draws every dimension with its value in `pane`'s `rect`, and the field of the one
    /// being typed; a double-click on a value starts typing it.
    pub(super) fn show_dimensions(
        &mut self,
        ui: &mut egui::Ui,
        pane_index: usize,
        camera: &CameraState,
        rect: egui::Rect,
    ) {
        if !self.relations.shows_marks {
            return;
        }
        let Some(document) = &self.document else {
            return;
        };
        let model = &document.model;
        let (factor, unit) = (self.metres_per_unit(), self.unit_label());
        let painter = ui.painter_at(rect);
        let font = egui::FontId::proportional(12.0 * self.gizmo_scale().max(1.0));
        let mut double_clicked = None;
        let placed: Vec<(usize, Placed, String)> = model
            .settings()
            .relations
            .iter()
            .enumerate()
            .filter_map(|(index, relation)| {
                let placed = self.place_dimension(model, relation, camera, rect)?;
                Some((index, placed, value_text(relation, factor, &unit)))
            })
            .collect();
        for (index, placed, text) in &placed {
            let stroke = egui::Stroke::new(1.2, DIMENSION_COLOUR);
            if placed.path.len() == 2 {
                painter.extend(egui::Shape::dashed_line(&placed.path, stroke, 6.0, 4.0));
            } else if placed.path.len() > 2 {
                painter.add(egui::Shape::line(placed.path.clone(), stroke));
            }
            if self
                .dimension
                .edit
                .as_ref()
                .is_some_and(|e| e.index == *index)
            {
                continue;
            }
            let galley = painter.layout_no_wrap(text.clone(), font.clone(), DIMENSION_COLOUR);
            let place = egui::Rect::from_center_size(placed.label_at, galley.size())
                .expand2(egui::vec2(4.0, 2.0));
            painter.rect_filled(place, 3.0, egui::Color32::from_black_alpha(170));
            painter.galley(place.min + egui::vec2(4.0, 2.0), galley, DIMENSION_COLOUR);
            let response = ui
                .interact(
                    place,
                    ui.id().with(("dimension", pane_index, *index)),
                    egui::Sense::click(),
                )
                .help(help::relations::DIMENSION_VALUE);
            if response.double_clicked() {
                double_clicked = Some(*index);
            }
        }
        if let Some(index) = double_clicked {
            let relation = &model.settings().relations[index];
            let shown = relation.kind.value_unit().shown(relation.value, factor);
            self.dimension.edit = Some(DimensionEdit {
                index,
                text: relation
                    .expression
                    .clone()
                    .unwrap_or_else(|| field_text(shown)),
            });
            self.dimension.is_new = true;
        }
        self.show_dimension_field(ui, pane_index, &placed);
    }

    /// The field of the dimension being typed, where its value was: Enter sets it, Esc or a
    /// click elsewhere leaves it.
    fn show_dimension_field(
        &mut self,
        ui: &mut egui::Ui,
        pane_index: usize,
        placed: &[(usize, Placed, String)],
    ) {
        let Some(mut edit) = self.dimension.edit.clone() else {
            return;
        };
        let Some((_, place, _)) = placed.iter().find(|(i, _, _)| *i == edit.index) else {
            return;
        };
        let field_rect = egui::Rect::from_center_size(place.label_at, egui::vec2(90.0, 20.0));
        let response = ui.put(
            field_rect,
            egui::TextEdit::singleline(&mut edit.text)
                .id(ui.id().with(("dimension_field", pane_index)))
                .text_color(SELECTION_COLOUR),
        );
        if std::mem::take(&mut self.dimension.is_new) {
            response.request_focus();
        }
        let (is_enter, is_escape) = ui.input(|i| {
            (
                i.key_pressed(egui::Key::Enter),
                i.key_pressed(egui::Key::Escape),
            )
        });
        if response.lost_focus() || is_escape {
            self.dimension.edit = None;
            if is_enter {
                self.set_typed_relation(edit.index, &edit.text);
            }
            return;
        }
        self.dimension.edit = Some(edit);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mesh_model::{Axis, VertexId};

    #[test]
    fn values_read_in_the_display_unit_or_degrees() {
        let points = vec![VertexId(0), VertexId(1)];
        let along = Relation::new(RelationKind::DistanceAlong(Axis::X), vec![], points.clone())
            .with_value(-0.02);
        assert_eq!(value_text(&along, 1e-3, "mm"), "Δx -20 mm");
        let angle = Relation::new(RelationKind::Angle, vec![], vec![])
            .with_value(std::f64::consts::FRAC_PI_3);
        assert_eq!(value_text(&angle, 1.0, "m"), "60°");
        let distance =
            Relation::new(RelationKind::Distance, vec![], points).with_value(0.074465831);
        assert_eq!(value_text(&distance, 1e-3, "mm"), "74.466 mm");
    }
}
