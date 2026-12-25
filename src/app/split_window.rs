//! The Split window (Mesh > Split (interface)…).
//!
//! It sets a plane like the mirror plane of Replicate (typed, at the pivot, or dragged by its
//! handles in the view) and the name of the patch pair. While open, the view shows the plane,
//! the cuts it would make through blocks, and in the warning colour the blocks it crosses so
//! that the parts would not be hexes. Apply splits the model along the plane as one undo
//! step ([`commands_to_split`]); refused blocks are selected so they can be looked at. Split
//! is off while Merge coincident points is on (Preferences > Editing), since the next move
//! would weld the interface shut again.

use crate::ui::help::HelpHover;
use glam::DVec3;

use super::ViewportApp;
use super::replicate_window::{
    DirectionChoice, PLANE_HALF_SHARE, ReplicateHandle, ReplicateMode, direction_row, vector_fields,
};
use crate::editing::patches::PairKind;
use crate::editing::regions::region_name_problem;
use crate::editing::split::{block_keys, block_outlines, commands_to_split, plan_split};
use crate::reports::severity_colour;
use crate::selection::{ElementKind, Selection};
use crate::viewport::camera::CameraState;
use crate::viewport::scene::SELECTION_COLOUR;
use crate::viewport::screen_position;
use diagnostics::Severity;
use text_src::{Message, help, labels, report, status};

/// The Split window's state.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct SplitWindow {
    /// A point of the plane (metres).
    pub(super) point: DVec3,
    /// The plane's normal: the far side, whose faces go into `<name>_b`, lies along it.
    pub(super) direction: DirectionChoice,
    /// The handle being dragged in the view, if any.
    pub(super) grabbed: Option<ReplicateHandle>,
    /// The name of the patch pair.
    pub(super) name: String,
    /// What the pair becomes: uncoupled, cyclic, coupled walls or walls.
    pub(super) pair: PairKind,
}

impl ViewportApp {
    /// Mesh > Split (interface)…: opens the window with the plane through the pivot (or the
    /// model's middle); a note instead while merging coincident points is on.
    pub(super) fn open_split_window(&mut self) {
        if self.document.is_none() {
            return;
        }
        if self.merges_coincident_points() {
            self.notices.post(
                Severity::Note,
                Message::new(report::split::MERGING_BLOCKS_SPLIT),
            );
            return;
        }
        let point = self.resting_pivot().unwrap_or_else(|| {
            self.scene
                .bounds()
                .map_or(DVec3::ZERO, |(min, max)| (min + max) / 2.0)
        });
        self.close_tool_windows();
        self.split_window = Some(SplitWindow {
            point,
            direction: DirectionChoice::Axis(0),
            grabbed: None,
            name: "interface".to_string(),
            pair: PairKind::default(),
        });
    }

    /// The Split window.
    pub(super) fn show_split_window(&mut self, ctx: &egui::Context, dock: Option<&mut egui::Ui>) {
        let Some(mut window) = self.split_window.clone() else {
            return;
        };
        let Some(document) = &self.document else {
            return;
        };
        let unit = self.unit_label();
        let factor = self.metres_per_unit();
        let pivot = self.resting_pivot();
        let tolerance = self.shared_position_tolerance();
        let (plan, refused) = plan_split(
            &document.model,
            window.point,
            window.direction.vector(),
            tolerance,
        );
        let name_problem = region_name_problem(&window.name);
        let is_merging = self.merges_coincident_points();
        let (mut is_open, mut is_applied, mut is_cancelled) = (true, false, false);
        super::side_panel::dialog_frame(
            ctx,
            dock,
            text_src::label(labels::split::SPLIT),
            egui::Id::new("split_window"),
            &mut is_open,
            egui::Align2::RIGHT_BOTTOM,
            |ui| {
                crate::ui::help::window_area(ui, text_src::help::split::WINDOW);
                ui.label(
                    egui::RichText::new(text_src::label(
                        labels::split::SPLITS_ALONG_PLANE_INTO_TWO,
                    ))
                    .small()
                    .weak(),
                );
                direction_row(
                    ui,
                    text_src::label(labels::split::PLANE_NORMAL),
                    &mut window.direction,
                    None,
                );
                ui.horizontal(|ui| {
                    ui.label(text_src::label(labels::split::PLANE_THROUGH));
                    if ui
                        .add_enabled(
                            pivot.is_some(),
                            egui::Button::new(text_src::label(labels::common::AT_PIVOT)),
                        )
                        .help(help::split::PLANE_HANDLE)
                        .clicked()
                        && let Some(pivot) = pivot
                    {
                        window.point = pivot;
                    }
                });
                vector_fields(ui, &mut window.point, factor, &unit);
                ui.horizontal(|ui| {
                    ui.label(text_src::label(labels::split::PATCHES));
                    ui.add(egui::TextEdit::singleline(&mut window.name).desired_width(120.0));
                    ui.label(
                        egui::RichText::new(format!("{0}_a, {0}_b", window.name))
                            .small()
                            .weak(),
                    );
                });
                ui.horizontal(|ui| {
                    ui.label(text_src::label(labels::split::INTERFACE));
                    egui::ComboBox::from_id_salt("split_pair_kind")
                        .selected_text(window.pair.label())
                        .show_ui(ui, |ui| {
                            for kind in PairKind::ALL {
                                ui.selectable_value(&mut window.pair, kind, kind.label())
                                    .help(kind.hint_id());
                            }
                        })
                        .response
                        .help(window.pair.hint_id());
                });
                let warning = severity_colour(ui.visuals(), Severity::Warning);
                let status = if is_merging {
                    Some(Message::new(report::split::TURN_OFF_MERGING))
                } else if let Some(problem) = &name_problem {
                    Some(problem.clone())
                } else if !refused.is_empty() {
                    Some(Message::new(report::split::BLOCKS_CROSSED).with_text(
                        "blocks",
                        Message::new(report::count::BLOCKS_ARE).with("n", refused.len()),
                    ))
                } else {
                    None
                };
                match &status {
                    Some(text) => {
                        ui.label(egui::RichText::new(text.resolve()).small().color(warning));
                    }
                    None => {
                        ui.label(
                            egui::RichText::new(
                                Message::new(status::window::split::CUTS)
                                    .with_text(
                                        "blocks",
                                        Message::new(report::count::BLOCKS)
                                            .with("n", plan.blocks.len()),
                                    )
                                    .resolve(),
                            )
                            .small()
                            .weak(),
                        );
                    }
                }
                ui.horizontal(|ui| {
                    is_applied = ui
                        .add_enabled(
                            status.is_none(),
                            egui::Button::new(text_src::label(labels::common::APPLY)),
                        )
                        .clicked();
                    is_cancelled = ui.button(text_src::label(labels::common::CANCEL)).clicked();
                });
            },
        );
        if !is_open || is_cancelled {
            self.split_window = None;
            return;
        }
        self.split_window = Some(window);
        if is_applied {
            self.apply_split_window();
        }
    }

    /// Applies the Split window as one undo step; refused blocks are selected instead.
    pub(super) fn apply_split_window(&mut self) {
        let (Some(window), Some(document)) = (self.split_window.clone(), &self.document) else {
            return;
        };
        if self.merges_coincident_points() {
            return;
        }
        let tolerance = self.shared_position_tolerance();
        let model = &document.model;
        let split = match commands_to_split(
            model,
            window.point,
            window.direction.vector(),
            &window.name,
            window.pair,
            tolerance,
        ) {
            Ok(split) => split,
            Err(problem) => {
                let keys = block_keys(model, &problem.blocks);
                self.notices.post(
                    Severity::Warning,
                    Message::new(report::split::NOT_SPLIT)
                        .with_text("problem", problem.message.clone()),
                );
                if !keys.is_empty() {
                    self.select_explicitly(ElementKind::Block, &keys);
                }
                return;
            }
        };
        self.split_window = None;
        let selection = Selection::default();
        let is_done = if self.has_step_tree {
            self.take_step(window.step())
        } else {
            self.apply_edit_selecting(Message::new(status::step::SPLIT), split.commands, selection)
        };
        if is_done {
            self.notices.post(
                Severity::Note,
                Message::new(report::split::SPLIT_DONE)
                    .with_text(
                        "blocks",
                        Message::new(report::count::BLOCKS).with("n", split.n_cut),
                    )
                    .with("first_patch", &split.patches[0])
                    .with("second_patch", &split.patches[1])
                    .with_text(
                        "faces",
                        Message::new(report::count::FACES).with("n", split.n_faces),
                    ),
            );
        }
    }

    /// Draws the Split window's plane with its handles, the cuts it would make and, in the
    /// warning colour, the blocks it crosses badly.
    pub(super) fn draw_split_preview(
        &self,
        painter: &egui::Painter,
        camera: &CameraState,
        rect: egui::Rect,
        visuals: &egui::Visuals,
    ) {
        let (Some(window), Some(document)) = (&self.split_window, &self.document) else {
            return;
        };
        let model = &document.model;
        let size = self
            .scene
            .bounds()
            .map_or(1.0, |(min, max)| (max - min).length().max(1e-6));
        let normal = window.direction.vector();
        self.draw_plane(
            painter,
            camera,
            rect,
            (window.point, normal, size * PLANE_HALF_SHARE),
        );
        let screen = |at: DVec3| screen_position(camera, rect, at);
        let (plan, refused) = plan_split(
            model,
            window.point,
            normal,
            self.shared_position_tolerance(),
        );
        let stroke = egui::Stroke::new(2.0 * self.gizmo_scale(), SELECTION_COLOUR);
        for ring in plan.ring_loops(model) {
            let points: Option<Vec<egui::Pos2>> = ring.iter().map(|p| screen(*p)).collect();
            if let Some(mut points) = points {
                points.push(points[0]);
                painter.add(egui::Shape::line(points, stroke));
            }
        }
        let warning = egui::Stroke::new(
            2.5 * self.gizmo_scale(),
            severity_colour(visuals, Severity::Warning),
        );
        for outline in block_outlines(model, &refused) {
            let points: Option<Vec<egui::Pos2>> = outline
                .iter()
                .map(|v| model.vertex(*v).and_then(|x| screen(x.world_position)))
                .collect();
            if let Some(mut points) = points {
                points.push(points[0]);
                painter.add(egui::Shape::line(points, warning));
            }
        }
        self.draw_guide_handles(painter, camera, rect);
        let _ = ReplicateMode::Mirror;
    }
}
