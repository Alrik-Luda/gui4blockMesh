//! The small pictures of the relations and locks: on the badges in the view, and as icons in the
//! relation buttons and lists. They are drawn, as no font has `∥` or `⊥` for sure.

use crate::viewport::gizmos::axes::axis_colour;
use mesh_model::{Axis, RelationKind};

/// What a badge shows.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Glyph {
    Relation(RelationKind),
    Padlock,
    Anchor,
}

/// True if two glyphs are drawn the same: kinds that share a picture (the four symmetries,
/// equal length and equal radius) count as alike.
pub(super) fn draws_alike(a: Glyph, b: Glyph) -> bool {
    let picture = |glyph: Glyph| match glyph {
        Glyph::Relation(
            RelationKind::SymmetricAboutPlane(_) | RelationKind::SymmetricAboutEdge,
        ) => Glyph::Relation(RelationKind::SymmetricAboutEdge),
        Glyph::Relation(RelationKind::EqualLength | RelationKind::EqualRadius) => {
            Glyph::Relation(RelationKind::EqualLength)
        }
        other => other,
    };
    picture(a) == picture(b)
}

/// The size of an icon in a button row: a little under a button's height, as wide as its
/// badge is for that height (or square when there is none).
pub(super) fn icon_size(ui: &egui::Ui, glyph: Option<Glyph>) -> egui::Vec2 {
    let height = (ui.spacing().interact_size.y - 4.0).max(12.0);
    let width = glyph.map_or(height, |glyph| glyph_width(glyph, height));
    egui::vec2(width, height)
}

/// Paints an icon: the badge of the view, a dark chip with the glyph, without its rim and
/// role marks; faded while its relation does not fit the picks.
pub(super) fn paint_icon(
    painter: &egui::Painter,
    place: egui::Rect,
    glyph: Glyph,
    is_fitting: bool,
) {
    let mut painter = painter.clone();
    if !is_fitting {
        painter.multiply_opacity(0.45);
    }
    painter.rect_filled(place, 3.0, egui::Color32::from_black_alpha(200));
    paint_glyph(&painter, place, glyph);
}

/// The width of a badge for `glyph` at height `size`: wider for two letters.
pub(super) fn glyph_width(glyph: Glyph, size: f32) -> f32 {
    match glyph {
        Glyph::Relation(
            RelationKind::ParallelToPlane(_)
            | RelationKind::InPlane(_)
            | RelationKind::DistanceAlong(_)
            | RelationKind::LengthRatio
            | RelationKind::EqualArea
            | RelationKind::AreaRatio,
        ) => size * 1.5,
        _ => size,
    }
}

/// Paints `glyph` inside `badge`: a few strokes each, drawn rather than typed so no font has
/// to have `∥` or `⊥`.
pub(super) fn paint_glyph(painter: &egui::Painter, badge: egui::Rect, glyph: Glyph) {
    let c = badge.center();
    let h = badge.height() * 0.3;
    let ink = egui::Stroke::new((badge.height() / 10.0).max(1.2), egui::Color32::WHITE);
    let line = |a: egui::Vec2, b: egui::Vec2| painter.line_segment([c + a * h, c + b * h], ink);
    let text = |words: &str, colour: egui::Color32| {
        painter.text(
            c,
            egui::Align2::CENTER_CENTER,
            words,
            egui::FontId::monospace(badge.height() * 0.62),
            colour,
        );
    };
    let v = egui::vec2;
    match glyph {
        Glyph::Relation(RelationKind::AlongAxis(axis)) => text(axis.label(), axis_colour(axis)),
        Glyph::Relation(RelationKind::ParallelToPlane(normal) | RelationKind::InPlane(normal)) => {
            let plane = match normal {
                Axis::X => "YZ",
                Axis::Y => "XZ",
                Axis::Z => "XY",
            };
            text(plane, egui::Color32::WHITE);
            // The curve laid flat into the plane: a bar beneath the plane's name.
            if matches!(glyph, Glyph::Relation(RelationKind::InPlane(_))) {
                line(v(-1.1, 1.15), v(1.1, 1.15));
            }
        }
        Glyph::Relation(RelationKind::Parallel) => {
            line(v(-0.7, 1.0), v(-0.1, -1.0));
            line(v(0.1, 1.0), v(0.7, -1.0));
        }
        Glyph::Relation(RelationKind::Perpendicular) => {
            line(v(0.0, -1.0), v(0.0, 1.0));
            line(v(-1.0, 1.0), v(1.0, 1.0));
        }
        Glyph::Relation(RelationKind::Collinear) => {
            line(v(-1.1, 0.0), v(-0.35, 0.0));
            line(v(0.35, 0.0), v(1.1, 0.0));
            painter.circle_filled(c, ink.width * 0.8, ink.color);
        }
        Glyph::Relation(RelationKind::EqualLength | RelationKind::EqualRadius) => {
            line(v(-0.9, -0.4), v(0.9, -0.4));
            line(v(-0.9, 0.4), v(0.9, 0.4));
        }
        Glyph::Relation(RelationKind::FixedLength) => text("L", egui::Color32::WHITE),
        Glyph::Relation(RelationKind::Distance) => text("D", egui::Color32::WHITE),
        Glyph::Relation(RelationKind::DistanceAlong(axis)) => text(
            match axis {
                Axis::X => "Δx",
                Axis::Y => "Δy",
                Axis::Z => "Δz",
            },
            egui::Color32::WHITE,
        ),
        Glyph::Relation(RelationKind::Angle) => text("∠", egui::Color32::WHITE),
        Glyph::Relation(RelationKind::LengthRatio) => text("L:", egui::Color32::WHITE),
        Glyph::Relation(RelationKind::FixedArea) => text("A", egui::Color32::WHITE),
        Glyph::Relation(RelationKind::EqualArea) => text("=A", egui::Color32::WHITE),
        Glyph::Relation(RelationKind::AreaRatio) => text("A:", egui::Color32::WHITE),
        Glyph::Relation(RelationKind::FixedRadius) => text("R", egui::Color32::WHITE),
        Glyph::Relation(RelationKind::Concentric) => {
            painter.circle_stroke(c, 1.1 * h, ink);
            painter.circle_stroke(c, 0.45 * h, ink);
        }
        Glyph::Relation(RelationKind::Coradial) => {
            painter.circle_stroke(c, 1.1 * h, ink);
            painter.circle_filled(c, ink.width, ink.color);
            line(v(0.0, 0.0), v(0.78, -0.78));
        }
        Glyph::Relation(RelationKind::Midpoint) => {
            line(v(-1.1, 0.4), v(1.1, 0.4));
            line(v(-1.1, 0.0), v(-1.1, 0.8));
            line(v(1.1, 0.0), v(1.1, 0.8));
            painter.circle_filled(c + v(0.0, 0.4) * h, ink.width * 1.4, ink.color);
        }
        Glyph::Relation(RelationKind::Coincident) => {
            line(v(-1.1, 0.5), v(1.1, -0.5));
            painter.circle_filled(c + v(0.35, -0.16) * h, ink.width * 1.4, ink.color);
        }
        Glyph::Relation(RelationKind::OnPlane) => {
            // A plane seen at a slant, with a point on it.
            line(v(-1.1, 0.6), v(0.5, 0.6));
            line(v(0.5, 0.6), v(1.1, -0.6));
            line(v(1.1, -0.6), v(-0.5, -0.6));
            line(v(-0.5, -0.6), v(-1.1, 0.6));
            painter.circle_filled(c, ink.width * 1.4, ink.color);
        }
        Glyph::Relation(
            RelationKind::SymmetricAboutPlane(_) | RelationKind::SymmetricAboutEdge,
        ) => {
            line(v(0.0, -1.1), v(0.0, -0.45));
            line(v(0.0, -0.15), v(0.0, 0.15));
            line(v(0.0, 0.45), v(0.0, 1.1));
            painter.circle_filled(c + v(-0.75, 0.0) * h, ink.width * 1.3, ink.color);
            painter.circle_filled(c + v(0.75, 0.0) * h, ink.width * 1.3, ink.color);
        }
        Glyph::Relation(RelationKind::Tangent) => {
            // A wheel resting on the road: they touch once and agree on the way there.
            painter.circle_stroke(c + v(0.0, -0.15) * h, 0.65 * h, ink);
            line(v(-1.2, 0.5), v(1.2, 0.5));
        }
        Glyph::Anchor => paint_anchor(painter, c, h, ink.width),
        Glyph::Padlock => paint_padlock(painter, c, h, ink.width),
    }
}

/// The rim of a badge whose relation is not met.
pub(super) const UNMET_COLOUR: egui::Color32 = egui::Color32::from_rgb(235, 80, 60);

/// A ship's anchor about `c`: ring, shaft, crossbar and the curved arms below; `h` is the
/// length of 1 and `width` that of the strokes.
fn paint_anchor(painter: &egui::Painter, c: egui::Pos2, h: f32, width: f32) {
    let v = egui::vec2;
    let blue = egui::Color32::from_rgb(120, 190, 240);
    let stroke = egui::Stroke::new(width, blue);
    painter.circle_stroke(c + v(0.0, -0.8) * h, 0.25 * h, stroke);
    painter.line_segment([c + v(0.0, -0.55) * h, c + v(0.0, 0.8) * h], stroke);
    painter.line_segment([c + v(-0.5, -0.2) * h, c + v(0.5, -0.2) * h], stroke);
    let arms: Vec<egui::Pos2> = (0..=12)
        .map(|k| {
            let angle = std::f32::consts::PI * k as f32 / 12.0;
            c + v(-0.85 * angle.cos(), 0.35 + 0.45 * angle.sin()) * h
        })
        .collect();
    painter.add(egui::Shape::line(arms, stroke));
}

/// A padlock about `c`, as [`paint_anchor`].
fn paint_padlock(painter: &egui::Painter, c: egui::Pos2, h: f32, width: f32) {
    let v = egui::vec2;
    let body = egui::Rect::from_min_max(c + v(-0.8, -0.1) * h, c + v(0.8, 1.1) * h);
    painter.rect_filled(body, 1.0, egui::Color32::from_rgb(240, 200, 80));
    let shackle: Vec<egui::Pos2> = (0..=12)
        .map(|k| {
            let angle = std::f32::consts::PI * k as f32 / 12.0;
            c + v(-0.5 * angle.cos(), -0.1 - 0.75 * angle.sin()) * h
        })
        .collect();
    painter.add(egui::Shape::line(
        shackle,
        egui::Stroke::new(width, egui::Color32::from_rgb(240, 200, 80)),
    ));
}
