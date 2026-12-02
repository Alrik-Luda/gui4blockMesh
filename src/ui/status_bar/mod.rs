//! The status bar: the open file, its units, the camera settings, the tool and selection, the
//! report counts and the hovered element.

use crate::ui::help::HelpHover;
use std::path::Path;

use diagnostics::{Severity, SeverityCounts};
use mesh_model::Scaling;
use text_src::{Message, help, status};

use crate::reports::severity_colour;
use crate::viewport::scene::{
    Hovered, HoveredFace, HoveredPoint, block_label, face_label, line_label, point_label,
};

/// What the status bar shows.
#[derive(Clone, Copy, Debug)]
pub struct StatusLine<'a> {
    /// The open dictionary, if any.
    pub file: Option<&'a Path>,
    /// Its scaling keyword.
    pub scaling: Option<&'a Scaling>,
    /// The display unit, when the preferences show another unit than the dictionary's.
    pub shown_in: Option<&'a str>,
    /// Report counts.
    pub counts: SeverityCounts,
    /// The point or face under the pointer.
    pub hovered: Option<&'a Hovered>,
    /// Camera settings that differ from the defaults, for example `orthographic, trackball`.
    pub view: Option<&'a str>,
    /// The mouse tool, filter and selection, for example `select, faces: 2 faces (6 points)`.
    pub selection: Option<&'a str>,
}

/// How the dictionary's coordinates are scaled, for example "units: mm".
pub fn scaling_text(scaling: &Scaling) -> String {
    let message = match scaling {
        Scaling::None => Message::new(status::bar::COORDINATES_IN_METRES),
        Scaling::Units(unit) => Message::new(status::bar::UNITS)
            .with("unit", dialects::openfoam14::unit_display_name(unit)),
        Scaling::Scale(factor) => Message::new(status::bar::SCALE).with("factor", factor),
        Scaling::ConvertToMeters(factor) => {
            Message::new(status::bar::CONVERT_TO_METERS).with("factor", factor)
        }
    };
    message.resolve()
}

/// A point for the status bar: id, name and position in metres.
pub fn hovered_point_text(point: &HoveredPoint) -> String {
    let p = point.position;
    Message::new(status::bar::HOVERED_POINT)
        .with("point", point_label(point.id, point.name.as_deref()))
        .with("x", format!("{:.6}", p.x))
        .with("y", format!("{:.6}", p.y))
        .with("z", format!("{:.6}", p.z))
        .resolve()
}

/// A face for the status bar: its corners and what it belongs to.
pub fn hovered_face_text(face: &HoveredFace) -> String {
    Message::new(status::bar::HOVERED_FACE)
        .with("face", face_label(&face.corners))
        .with("owner", &face.owner)
        .resolve()
}

/// The hovered element for the status bar.
pub fn hovered_text(hovered: &Hovered) -> String {
    match hovered {
        Hovered::Point(point) => hovered_point_text(point),
        Hovered::Line(line) => line_label(line.ends),
        Hovered::Face(face) => hovered_face_text(face),
        Hovered::Block(block) => block_label(block.id, &block.corners),
    }
}

/// Draws the status bar. Returns true if the report counts were clicked (to open the
/// reports panel).
pub fn show_status_bar(ui: &mut egui::Ui, status: &StatusLine) -> bool {
    let mut is_counts_clicked = false;
    ui.horizontal(|ui| {
        match status.file {
            Some(path) => {
                ui.label(path.display().to_string());
            }
            None => {
                ui.weak(text_src::text(status::bar::NO_DICTIONARY));
            }
        }
        if let Some(scaling) = status.scaling {
            ui.separator();
            match status.shown_in {
                Some(unit) => ui.label(
                    Message::new(status::bar::SHOWN_IN)
                        .with("scaling", scaling_text(scaling))
                        .with("unit", dialects::openfoam14::unit_display_name(unit))
                        .resolve(),
                ),
                None => ui.label(scaling_text(scaling)),
            };
        }
        if let Some(view) = status.view {
            ui.separator();
            ui.label(view);
        }
        if let Some(selection) = status.selection {
            ui.separator();
            ui.label(selection);
        }
        ui.separator();
        let counts = status.counts;
        let mut text = egui::text::LayoutJob::default();
        for (i, severity) in Severity::MOST_SERIOUS_FIRST.iter().enumerate() {
            if i > 0 {
                text.append("  ", 0.0, egui::TextFormat::default());
            }
            let n = counts.of(*severity);
            let colour = if n > 0 {
                severity_colour(ui.visuals(), *severity)
            } else {
                ui.visuals().weak_text_color()
            };
            text.append(
                &counts.text_of(*severity),
                0.0,
                egui::TextFormat {
                    color: colour,
                    ..Default::default()
                },
            );
        }
        if ui
            .add(egui::Label::new(text).sense(egui::Sense::click()))
            .help(help::status_bar::SHOW_REPORTS)
            .clicked()
        {
            is_counts_clicked = true;
        }
        if let Some(hovered) = status.hovered {
            ui.separator();
            ui.label(hovered_text(hovered));
        }
    });
    is_counts_clicked
}

#[cfg(test)]
mod tests {
    use super::*;
    use glam::DVec3;
    use mesh_model::{FaceId, VertexId};

    #[test]
    fn scaling_and_points_read_naturally() {
        assert_eq!(scaling_text(&Scaling::Units("mm".into())), "units: mm");
        assert_eq!(scaling_text(&Scaling::Scale(0.001)), "scale 0.001");
        let point = HoveredPoint {
            id: VertexId(3),
            name: Some("inletTop".into()),
            position: DVec3::new(0.5, 0.0, -1.0),
        };
        assert_eq!(
            hovered_point_text(&point),
            "v3 (inletTop): (0.500000 0.000000 -1.000000) m"
        );
        let face = Hovered::Face(HoveredFace {
            id: FaceId(40),
            corners: vec![VertexId(0), VertexId(4), VertexId(7), VertexId(3)],
            owner: "patch inlet (patch)".into(),
        });
        assert_eq!(
            hovered_text(&face),
            "face (v0 v4 v7 v3): patch inlet (patch)"
        );
    }
}
