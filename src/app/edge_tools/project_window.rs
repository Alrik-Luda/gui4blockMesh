//! The window that projects edges onto geometry.

use super::EdgeEnds;
use crate::app::ViewportApp;
use crate::editing::edge_shapes::{Conversion, ShapeKind, commands_to_shape_edges, converted};
use crate::editing::step_adjustments::Adjustment;
use crate::viewport::camera::CameraState;
use crate::viewport::scene::{ProjectionPreview, SELECTION_COLOUR};
use crate::viewport::screen_position;
use diagnostics::Severity;
use glam::DVec3;
use text_src::{Message, labels, report, status};

/// The Project edges window: onto which geometry the picked edges go.
#[derive(Clone, Debug, Default, PartialEq)]
pub(in crate::app) struct ProjectWindow {
    /// The edges.
    pub(in crate::app) edges: Vec<EdgeEnds>,
    /// The surface (or curve) geometry.
    pub(in crate::app) first: String,
    /// A second surface for the intersection of two; empty for none.
    pub(in crate::app) second: String,
    /// True for `projectCurve` (onto a curve geometry).
    pub(in crate::app) is_curve: bool,
}

impl ViewportApp {
    /// Opens the Project edges window on `edges`; with one geometry in the model it is
    /// preset, with none a note says geometry comes first.
    pub(super) fn open_project_window(&mut self, edges: Vec<EdgeEnds>) {
        let names: Vec<String> = self.document.as_ref().map_or_else(Vec::new, |d| {
            d.model
                .settings()
                .geometry
                .iter()
                .map(|g| g.name.clone())
                .collect()
        });
        if names.is_empty() {
            self.messages
                .notices
                .post(Severity::Note, Message::new(report::edges::NO_GEOMETRY));
            return;
        }
        self.edge_tools.project_window = Some(ProjectWindow {
            edges,
            first: names[0].clone(),
            ..ProjectWindow::default()
        });
    }

    /// The geometry names the open Project edges window projects onto, for surfaces only.
    pub(super) fn project_window_names(&self) -> Option<Vec<String>> {
        let window = self.edge_tools.project_window.as_ref()?;
        if window.is_curve {
            return None;
        }
        Some(
            [&window.first, &window.second]
                .into_iter()
                .filter(|name| !name.is_empty())
                .cloned()
                .collect(),
        )
    }

    /// Why the open Project edges window shows no preview, if it shows none.
    pub(super) fn project_preview_note(&self) -> Option<String> {
        let window = self.edge_tools.project_window.as_ref()?;
        if window.is_curve {
            return Some(Message::new(status::window::project_edges::NO_PREVIEW_CURVE).resolve());
        }
        if self.is_reading_geometry() {
            return Some(Message::new(status::window::project_edges::NO_PREVIEW_READING).resolve());
        }
        let preview = ProjectionPreview::new(&self.geometry.case, &self.geometry.projections);
        preview.missing(&self.project_window_names()?).map(|why| {
            Message::new(status::window::project_edges::NO_PREVIEW)
                .with_text("why", why)
                .resolve()
        })
    }

    /// Where blockMesh would put the edges of the open Project edges window on the geometry
    /// chosen in it: each edge as the points along it, in metres. Empty without a preview.
    pub(in crate::app) fn project_window_preview(&self) -> Vec<std::sync::Arc<Vec<DVec3>>> {
        let (Some(window), Some(names), Some(document)) = (
            &self.edge_tools.project_window,
            self.project_window_names(),
            &self.document,
        ) else {
            return Vec::new();
        };
        let preview = ProjectionPreview::new(&self.geometry.case, &self.geometry.projections);
        let unit =
            dialects::openfoam14::metres_per_dictionary_unit(&document.model.settings().scaling);
        window
            .edges
            .iter()
            .filter_map(|(a, b)| {
                let start = self.scene.point_position(*a)?;
                let end = self.scene.point_position(*b)?;
                preview.drawn_edge(start, end, &names, unit)
            })
            .collect()
    }

    /// Draws the preview of the open Project edges window into a pane.
    pub(in crate::app) fn draw_project_preview(
        &self,
        painter: &egui::Painter,
        camera: &CameraState,
        rect: egui::Rect,
    ) {
        let stroke = egui::Stroke::new(2.5 * self.gizmo_scale(), SELECTION_COLOUR);
        for edge in self.project_window_preview() {
            let points: Option<Vec<egui::Pos2>> = edge
                .iter()
                .map(|p| screen_position(camera, rect, *p))
                .collect();
            if let Some(points) = points {
                painter.add(egui::Shape::line(points, stroke));
            }
        }
    }

    /// The Project edges window.
    pub(in crate::app) fn show_project_window(
        &mut self,
        ctx: &egui::Context,
        dock: Option<&mut egui::Ui>,
    ) {
        let names: Vec<String> = self.document.as_ref().map_or_else(Vec::new, |d| {
            d.model
                .settings()
                .geometry
                .iter()
                .map(|g| g.name.clone())
                .collect()
        });
        let preview_note = self.project_preview_note();
        let Some(window) = &mut self.edge_tools.project_window else {
            return;
        };
        let (mut is_open, mut is_applied, mut is_cancelled) = (true, false, false);
        crate::app::side_panel::Dialog::new(
            "project_edges_window",
            text_src::label(labels::edge_tools::PROJECT_EDGES),
            text_src::help::edge_shape::PROJECT_WINDOW,
        )
        .centred()
        .show(ctx, dock, &mut is_open, |ui| {
            ui.label(
                egui::RichText::new(
                    Message::new(status::window::project_edges::INTRO)
                        .with_text(
                            "edges",
                            Message::new(report::count::EDGES).with("n", window.edges.len()),
                        )
                        .resolve(),
                )
                .small()
                .weak(),
            );
            ui.horizontal(|ui| {
                ui.radio_value(
                    &mut window.is_curve,
                    false,
                    text_src::label(labels::edge_tools::ONTO_SURFACES_PROJECT),
                );
                ui.radio_value(
                    &mut window.is_curve,
                    true,
                    text_src::label(labels::edge_tools::ONTO_CURVE_PROJECTCURVE),
                );
            });
            let combo = |ui: &mut egui::Ui, label: &str, value: &mut String, salt, can_skip| {
                ui.horizontal(|ui| {
                    ui.label(label);
                    egui::ComboBox::from_id_salt(salt)
                        .selected_text(if value.is_empty() {
                            text_src::label(labels::common::NONE)
                        } else {
                            value.as_str()
                        })
                        .show_ui(ui, |ui| {
                            if can_skip {
                                ui.selectable_value(
                                    value,
                                    String::new(),
                                    text_src::label(labels::common::NONE),
                                );
                            }
                            for name in &names {
                                ui.selectable_value(value, name.clone(), name);
                            }
                        });
                });
            };
            combo(
                ui,
                text_src::label(labels::edge_tools::GEOMETRY),
                &mut window.first,
                "project_first",
                false,
            );
            if !window.is_curve {
                combo(
                    ui,
                    text_src::label(labels::edge_tools::AND_INTERSECTION),
                    &mut window.second,
                    "project_second",
                    true,
                );
            }
            if let Some(note) = &preview_note {
                ui.label(egui::RichText::new(note).small().weak());
            }
            ui.horizontal(|ui| {
                is_applied = ui
                    .button(text_src::label(labels::edge_tools::PROJECT))
                    .clicked();
                is_cancelled = ui.button(text_src::label(labels::common::CANCEL)).clicked();
            });
        });
        if !is_open || is_cancelled {
            self.edge_tools.project_window = None;
            return;
        }
        if is_applied {
            self.apply_project_window();
        }
    }

    /// Projects the window's edges, one undo step; the window closes.
    pub(in crate::app) fn apply_project_window(&mut self) {
        let (Some(window), Some(document)) =
            (self.edge_tools.project_window.take(), &self.document)
        else {
            return;
        };
        let mut names = vec![window.first.clone()];
        if !window.is_curve && !window.second.is_empty() && window.second != window.first {
            names.push(window.second.clone());
        }
        let kind = if window.is_curve {
            ShapeKind::ProjectCurve
        } else {
            ShapeKind::Project
        };
        let commands = commands_to_shape_edges(
            &document.model,
            &window.edges,
            |start, end, current, side| {
                converted(
                    start,
                    end,
                    current,
                    side,
                    Conversion {
                        kind,
                        n_points: 0,
                        geometry: &names,
                    },
                )
            },
            DVec3::Z,
        );
        let n = commands.len();
        if n == 0 {
            return;
        }
        let label = Message::new(status::step::PROJECT_EDGES);
        let is_done = {
            let step = Adjustment::Shape {
                edges: Self::lines_of(&document.model, &window.edges),
                kind,
                geometry: names.clone(),
                side: DVec3::Z,
            };
            self.take_adjustments(label, vec![step])
        };
        if is_done {
            self.messages.notices.post(
                Severity::Note,
                Message::new(report::edges::EDGES_PROJECTED)
                    .with_text("edges", Message::new(report::count::EDGES).with("n", n))
                    .with_text(
                        "geometry",
                        text_src::joined_names(&names, report::common::LIST_AND)
                            .expect("not empty"),
                    ),
            );
        }
    }
}
