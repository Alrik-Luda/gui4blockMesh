//! The status bar: the open file, its units, the camera settings, the tool and selection, the
//! report counts and the hovered element.

use crate::ui::help::HelpHover;
use std::path::Path;

use diagnostics::{Severity, SeverityCounts};
use dialects::openfoam14::{KNOWN_UNITS, unit_display_name};
use mesh_model::Scaling;
use project_storage::UnitSetting;
use text_src::{Message, help, labels, status};

use crate::reports::severity_colour;
use crate::viewport::camera::UpAxis;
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
    /// The unit lengths are shown in (always named: metres when nothing else is).
    pub shown_in: &'a str,
    /// Report counts.
    pub counts: SeverityCounts,
    /// The point or face under the pointer.
    pub hovered: Option<&'a Hovered>,
    /// Camera settings that differ from the defaults, for example `orthographic, trackball`.
    pub view: Option<&'a str>,
    /// The mouse tool, filter and selection, for example `select, faces: 2 faces (6 points)`.
    pub selection: Option<&'a str>,
    /// The world axis that points up in the view.
    pub up_axis: UpAxis,
    /// The display unit in force (the project's own or the user's default).
    pub display_unit: &'a UnitSetting,
}

/// What a click on the status bar asks for.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct StatusBarChoice {
    /// The report counts were clicked: open the reports panel.
    pub opens_reports: bool,
    /// Another up axis was chosen from the up axis's right-click menu.
    pub up_axis: Option<UpAxis>,
    /// Another display unit was chosen from the units' right-click menu.
    pub display_unit: Option<UnitSetting>,
}

/// The up axis menu, shared by the status bar and the axes gizmo: one item per axis, the
/// current one ticked; the axis chosen, if any.
pub fn up_axis_menu(ui: &mut egui::Ui, current: UpAxis) -> Option<UpAxis> {
    let mut chosen = None;
    for axis in [UpAxis::X, UpAxis::Y, UpAxis::Z] {
        let text = Message::new(status::bar::UP_AXIS)
            .with("axis", axis.label())
            .resolve();
        if ui.radio(axis == current, text).clicked() {
            chosen = Some(axis);
            ui.close();
        }
    }
    chosen
}

/// The display unit menu: as the dictionary has it, then every known unit, the current
/// one ticked; the unit chosen, if any.
fn unit_menu(ui: &mut egui::Ui, current: &UnitSetting) -> Option<UnitSetting> {
    let mut chosen = None;
    let as_dictionary = UnitSetting::AsDictionary;
    let mut item = |ui: &mut egui::Ui, unit: UnitSetting, text: String| {
        if ui.radio(*current == unit, text).clicked() {
            chosen = Some(unit);
            ui.close();
        }
    };
    item(
        ui,
        as_dictionary,
        text_src::label(labels::preferences::AS_DICTIONARY_HAS_IT).to_string(),
    );
    for name in KNOWN_UNITS {
        item(
            ui,
            UnitSetting::Unit(name.to_string()),
            unit_display_name(name).to_string(),
        );
    }
    chosen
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

/// Draws the status bar; what was clicked or chosen in it.
pub fn show_status_bar(ui: &mut egui::Ui, status: &StatusLine) -> StatusBarChoice {
    let mut choice = StatusBarChoice::default();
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
            let text = Message::new(status::bar::SHOWN_IN)
                .with("scaling", scaling_text(scaling))
                .with("unit", unit_display_name(status.shown_in))
                .resolve();
            let response = ui
                .add(egui::Label::new(text).sense(egui::Sense::click()))
                .help(help::status_bar::UNITS);
            response.context_menu(|ui| {
                choice.display_unit = unit_menu(ui, status.display_unit);
            });
        }
        ui.separator();
        let response = ui
            .add(
                egui::Label::new(
                    Message::new(status::bar::UP_AXIS)
                        .with("axis", status.up_axis.label())
                        .resolve(),
                )
                .sense(egui::Sense::click()),
            )
            .help(help::status_bar::UP_AXIS);
        response.context_menu(|ui| {
            choice.up_axis = up_axis_menu(ui, status.up_axis);
        });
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
            choice.opens_reports = true;
        }
        if let Some(hovered) = status.hovered {
            ui.separator();
            ui.label(hovered_text(hovered));
        }
    });
    choice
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
