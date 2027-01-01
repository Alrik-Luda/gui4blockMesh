//! The marks of the relations, locks and anchors in the view: a row of badges on each edge,
//! single ones at points and in the middle of faces and blocks.

use super::value_unit_text;
use crate::app::ViewportApp;
use crate::app::relations::glyphs::{Glyph, UNMET_COLOUR, glyph_width, paint_glyph};
use crate::app::tool_dialog::field_text;
use crate::editing::relations::{describe, locked_element_text};
use crate::viewport::camera::CameraState;
use crate::viewport::panes::PaneId;
use crate::viewport::scene::SELECTION_COLOUR;
use crate::viewport::screen_position;
use glam::DVec3;
use mesh_model::relations::measure::shared_point;
use mesh_model::{
    BlockMeshModel, LineId, LockedElement, RelatedElement, Relation, RelationKind, VertexId,
    points_along,
};
use std::collections::BTreeMap;
use text_src::{HelpMessage, help};

/// The height of a mark's badge on screen, in points (times the gizmo size).
pub(super) const MARK_SIZE_PX: f32 = 15.0;

/// How far the first badge of an edge sits from the edge, in points (times the gizmo size).
pub(super) const MARK_OFFSET_PX: f32 = 12.0;

/// A badge on an edge or element.
#[derive(Clone, Debug)]
pub(super) struct Mark {
    /// What it shows.
    pub(super) glyph: Glyph,
    /// What hovering it says, as a help text with its values.
    pub(super) message: HelpMessage,
    /// False for an unmet relation (red rim).
    pub(super) is_met: bool,
    /// True for the relation picked in the window (yellow rim).
    pub(super) is_lit: bool,
    /// What the element under the badge does in its relation, if one role fits it: a bar
    /// left of the badge for the reference, an arrowhead right of it for a follower.
    pub(super) role: Option<Role>,
}

impl Mark {
    /// A mark of something that holds, with no part in a relation.
    fn new(glyph: Glyph, message: HelpMessage) -> Self {
        Self {
            glyph,
            message,
            is_met: true,
            is_lit: false,
            role: None,
        }
    }
}

/// An element's part in a relation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Role {
    /// It stays.
    Reference,
    /// It moves to meet the relation.
    Follower,
}

/// The badges of a model by where they go: the rows on edges, and single badges at points
/// (the middle of a locked point, face or block).
#[derive(Debug, Default)]
pub(super) struct PlacedMarks {
    pub(super) on_edges: BTreeMap<LineId, Vec<Mark>>,
    pub(super) elsewhere: Vec<(DVec3, Mark)>,
}

/// The middle of `points` of `model`; `None` if one is missing, or for no points.
pub(super) fn middle_of(model: &BlockMeshModel, points: &[VertexId]) -> Option<DVec3> {
    let positions = points
        .iter()
        .map(|id| Some(model.vertex(*id)?.world_position));
    let sum = positions.sum::<Option<DVec3>>()?;
    (!points.is_empty()).then(|| sum / points.len() as f64)
}

/// Paints a badge: a dark chip with a rim (red when not met, yellow when lit) and the glyph.
pub(super) fn paint_badge(painter: &egui::Painter, badge: egui::Rect, mark: &Mark) {
    let rim = if mark.is_lit {
        SELECTION_COLOUR
    } else if !mark.is_met {
        UNMET_COLOUR
    } else {
        egui::Color32::from_gray(150)
    };
    painter.rect_filled(badge, 3.0, egui::Color32::from_black_alpha(190));
    painter.rect_stroke(
        badge,
        3.0,
        egui::Stroke::new(
            if mark.is_met && !mark.is_lit {
                1.0
            } else {
                2.0
            },
            rim,
        ),
        egui::StrokeKind::Inside,
    );
    paint_glyph(painter, badge, mark.glyph);
    // The role, just outside the badge: what stays is held by a bar, what follows points on.
    let (c, s) = (badge.center(), badge.height() * 0.2);
    let ink = egui::Color32::from_gray(225);
    match mark.role {
        Some(Role::Reference) => {
            let bar = egui::Rect::from_center_size(
                egui::pos2(badge.left() - s * 0.75, c.y),
                egui::vec2(s * 0.6, badge.height() * 0.7),
            );
            painter.rect_filled(bar, 1.0, ink);
        }
        Some(Role::Follower) => {
            let x = badge.right() + 1.0;
            painter.add(egui::Shape::convex_polygon(
                vec![
                    egui::pos2(x, c.y - s),
                    egui::pos2(x + s * 1.2, c.y),
                    egui::pos2(x, c.y + s),
                ],
                ink,
                egui::Stroke::NONE,
            ));
        }
        None => {}
    }
}

/// What hovering a relation's badge says: the relation, its value in the display unit.
pub(in crate::app) fn relation_mark_text(
    relation: &Relation,
    model: &BlockMeshModel,
    metres_per_unit: f64,
    unit: &str,
) -> String {
    let value = if relation.kind.has_value() {
        let value_unit = relation.kind.value_unit();
        format!(
            " = {}{}",
            field_text(value_unit.shown(relation.value, metres_per_unit)),
            value_unit_text(value_unit, unit)
        )
    } else {
        String::new()
    };
    format!("{}{value}", describe(relation, model))
}

impl ViewportApp {
    /// The badges for every edge and lock, by where they go: per edge, the relations on it
    /// and its lock; per point, face or block, its lock.
    pub(super) fn relation_marks(&self, model: &BlockMeshModel) -> PlacedMarks {
        let settings = model.settings();
        let lit = self.relations.window.as_ref().and_then(|w| w.lit);
        let mut placed = PlacedMarks::default();
        for (index, relation) in settings.relations.iter().enumerate() {
            let text =
                relation_mark_text(relation, model, self.metres_per_unit(), &self.unit_label());
            let message = HelpMessage::new(help::relations::MARK_RELATION);
            let mark = Mark {
                is_met: self.relations.met.get(index).copied().unwrap_or(true),
                is_lit: lit == Some(index),
                ..Mark::new(
                    Glyph::Relation(relation.kind),
                    message.with("relation", &text),
                )
            };
            self.place_marks_of(relation, &mark, &text, model, &mut placed);
        }
        for (element, axes) in &settings.locks {
            let message = if axes.is_in_place() {
                HelpMessage::new(help::relations::MARK_LOCK_IN_PLACE)
            } else {
                HelpMessage::new(help::relations::MARK_LOCK).with("axes", axes.text())
            };
            let element_text = locked_element_text(*element, model);
            let mark = Mark::new(Glyph::Padlock, message.with("element", element_text));
            if let LockedElement::Edge(id) = element {
                placed.on_edges.entry(*id).or_default().push(mark);
            } else if let Some(at) = middle_of(model, &element.points(model)) {
                placed.elsewhere.push((at, mark));
            }
        }
        for (_, vertex) in model.iter_anchored() {
            let message = HelpMessage::new(help::relations::MARK_ANCHORED);
            let mark = Mark::new(Glyph::Anchor, message);
            placed.elsewhere.push((vertex.world_position, mark));
        }
        placed
    }

    /// Puts `mark` of `relation`, which says `text`, everywhere it belongs, with the part each
    /// element has in the relation.
    pub(super) fn place_marks_of(
        &self,
        relation: &Relation,
        mark: &Mark,
        text: &str,
        model: &BlockMeshModel,
        placed: &mut PlacedMarks,
    ) {
        let position = |id: VertexId| model.vertex(id).map(|v| v.world_position);
        // A tangent is about one point, where its edges meet: its mark sits there.
        if let (RelationKind::Tangent, [one, other]) = (relation.kind, &relation.edges[..])
            && let Some(at) = shared_point(model, *one, *other).and_then(position)
        {
            placed.elsewhere.push((at, mark.clone()));
            return;
        }
        let references = relation.references();
        let with_role = |element: RelatedElement| -> Mark {
            let (role, message) = if references.contains(&element) {
                (
                    Role::Reference,
                    HelpMessage::new(help::relations::MARK_RELATION_STAYS),
                )
            } else {
                let message = match self.relations.freedom.elements.get(&element) {
                    Some(definition) => {
                        HelpMessage::new(help::relations::MARK_RELATION_FOLLOWS_FREEDOM)
                            .with("freedom", definition.text())
                    }
                    None => HelpMessage::new(help::relations::MARK_RELATION_FOLLOWS),
                };
                (Role::Follower, message)
            };
            Mark {
                role: Some(role),
                message: message.with("relation", text),
                ..mark.clone()
            }
        };
        // An area's mark sits at the middle of each of its faces.
        if relation.kind.takes_faces() {
            for face in relation.points.chunks_exact(4) {
                let Some(at) = middle_of(model, face) else {
                    continue;
                };
                let face_mark = match relation.kind.reference_count() {
                    0 => mark.clone(),
                    _ => with_role(RelatedElement::Point(face[0])),
                };
                placed.elsewhere.push((at, face_mark));
            }
            return;
        }
        for edge in &relation.edges {
            let marks = placed.on_edges.entry(*edge).or_default();
            marks.push(with_role(RelatedElement::Edge(*edge)));
        }
        // A centre point and symmetric points carry the mark too; a midpoint or a coincident
        // point sits on its edge, whose mark says enough.
        if matches!(
            relation.kind,
            RelationKind::Concentric
                | RelationKind::SymmetricAboutPlane(_)
                | RelationKind::SymmetricAboutEdge
        ) {
            for point in &relation.points {
                if let Some(at) = position(*point) {
                    let mark = with_role(RelatedElement::Point(*point));
                    placed.elsewhere.push((at, mark));
                }
            }
        }
    }

    /// Draws the marks of the relations and locks in `pane` (drawn in `rect` with
    /// `camera`); the text of the badge under the pointer, if any, for a tooltip.
    pub(in crate::app) fn draw_relation_marks(
        &self,
        pane: PaneId,
        painter: &egui::Painter,
        camera: &CameraState,
        rect: egui::Rect,
    ) -> Option<HelpMessage> {
        if !self.relations.shows_marks {
            return None;
        }
        let model = &self.document.as_ref()?.model;
        if model.settings().relations.is_empty()
            && model.settings().locks.is_empty()
            && model.iter_anchored().next().is_none()
        {
            return None;
        }
        let pointer = self
            .view
            .pointer
            .filter(|(in_pane, _)| *in_pane == pane)
            .map(|(_, at)| at);
        let size = MARK_SIZE_PX * self.gizmo_scale();
        let screen = |at: DVec3| screen_position(camera, rect, at);
        let mut hovered = None;
        let mut place_row = |marks: &[Mark], anchor: egui::Pos2, along: egui::Vec2| {
            let mut at = anchor;
            for mark in marks {
                let width = glyph_width(mark.glyph, size);
                let badge = egui::Rect::from_center_size(at, egui::vec2(width, size));
                paint_badge(painter, badge, mark);
                if pointer.is_some_and(|p| badge.contains(p)) {
                    hovered = Some(mark.message.clone());
                }
                at += along * (width + 3.0);
            }
        };
        let PlacedMarks {
            on_edges,
            elsewhere,
        } = self.relation_marks(model);
        for (id, marks) in &on_edges {
            let Some(line) = model.line(*id) else {
                continue;
            };
            let (Some(start), Some(end)) = (
                model.vertex(line.start).map(|v| v.world_position),
                model.vertex(line.end).map(|v| v.world_position),
            ) else {
                continue;
            };
            let middle = points_along(start, end, &line.shape, 1)[0];
            let (Some(a), Some(b), Some(m)) = (screen(start), screen(end), screen(middle)) else {
                continue;
            };
            let along = (b - a).normalized();
            let along = if along.x < 0.0 { -along } else { along };
            // Off the edge, on its upper side on screen, so the badges never sit on it.
            let mut across = egui::vec2(along.y, -along.x);
            if across.y > 0.0 {
                across = -across;
            }
            let offset = MARK_OFFSET_PX * self.gizmo_scale();
            let total: f32 = marks.iter().map(|m| glyph_width(m.glyph, size) + 3.0).sum();
            let first = m + across * offset
                - along * (total / 2.0 - glyph_width(marks[0].glyph, size) / 2.0);
            place_row(marks, first, along);
        }
        for (at, mark) in &elsewhere {
            if let Some(point) = screen(*at) {
                let offset = egui::vec2(MARK_OFFSET_PX, -MARK_OFFSET_PX) * self.gizmo_scale();
                place_row(
                    std::slice::from_ref(mark),
                    point + offset,
                    egui::vec2(1.0, 0.0),
                );
            }
        }
        hovered
    }
}
