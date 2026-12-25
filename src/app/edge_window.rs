//! The edge editor and Edit element.
//!
//! Edit edge shows one picked edge: its shape (straight, arc, spline, poly-line, B-spline,
//! projected; see [`super::edge_shape_fields`]) and, for an edge of blocks, its grading: the
//! same row as a direction of Edit block (one ratio or segments, presets, cell sizes), the
//! count shown only (it belongs to the direction: Edit block). Applying sets the shape on
//! the line and the grading in every block that uses the edge, reversed where a block runs
//! it the other way (`edge_changes`), as one undo step; "also the matching edges" copies the
//! shape to the other edges of its direction in the same step. An arrow on the edge shows
//! which way the grading runs; Flip turns the grading round. An edge in no block has a shape
//! but no grading.
//!
//! When the shape changes outside the window (a handle dragged, an undo) while its fields
//! are untouched, they follow.
//!
//! Edit element (`F2`) opens the editor of what is selected: Edit block for a block, else
//! Edit face for a face, else Edit edge for an edge.

use crate::ui::help::HelpHover;
use glam::DVec3;
use mesh_model::{LineShape, ModelCommand, VertexId};

use super::ViewportApp;
use super::block_window::{CountField, DirectionGrading, grading_ui};
use super::edge_shape_fields::{EdgePlace, ShapeFields};
use crate::editing::edge_shapes::{
    command_to_set_shape, commands_to_copy_to_matching, edge_shape, matching_edges,
    outward_direction,
};
use crate::editing::edges::{blocks_on_edge, edge_changes, edge_grading};
use crate::editing::step_adjustments::{Adjustment, EdgeFrom, curve};
use crate::selection::{ElementKind, element_key};
use crate::viewport::camera::CameraState;
use crate::viewport::screen_position;
use diagnostics::Severity;
use text_src::{Message, help, labels, report, status};

/// Width of the edge arrow, in pixels (its dark halo is wider).
const EDGE_ARROW_WIDTH_PX: f32 = 2.5;

/// The edge editor: the edge, its shape and its grading as edited and as they were.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct EdgeWindow {
    /// The edge's start: the grading runs from here (as the first block using it runs it),
    /// and the shape is seen from here.
    pub(super) start: VertexId,
    /// The edge's end.
    pub(super) end: VertexId,
    /// The grading as edited, seen from `start`; `None` for an edge in no block.
    pub(super) grading: Option<DirectionGrading>,
    /// The grading when the window opened.
    opening: Option<DirectionGrading>,
    /// The first cell of the wall presets, in the display unit.
    wall_cell: f64,
    /// The shape as edited.
    pub(super) shape: ShapeFields,
    /// The shape in the model the fields were last filled from.
    shape_shown: LineShape,
    /// The fields as last filled from the model (untouched since if equal to `shape`).
    shape_filled: ShapeFields,
    /// "Also the matching edges": Apply copies the shape to them.
    pub(super) copies_to_matching: bool,
}

impl EdgeWindow {
    /// True while nothing is edited: shape and grading as the editor opened with them, and
    /// the matching-edges box clear.
    pub(super) fn is_untouched(&self) -> bool {
        self.grading == self.opening && self.shape == self.shape_filled && !self.copies_to_matching
    }

    /// Takes over the preset field of `old`, the editor on the same edge before it was
    /// filled from the model again.
    pub(super) fn keep_typing_of(&mut self, old: &Self) {
        self.wall_cell = old.wall_cell;
    }
}

impl ViewportApp {
    /// Mesh > Edit element… (`F2`): Edit block for a selected block, else Edit face for a
    /// selected face, else Edit edge for a selected edge; a note if none is selected.
    pub(super) fn edit_element(&mut self) {
        let has = |kind: ElementKind| {
            !self.selection.explicit(kind).is_empty()
                || self
                    .scene
                    .elements_of(kind)
                    .iter()
                    .any(|key| self.selection.contains_all(key))
        };
        if has(ElementKind::Block) {
            self.open_block_window();
        } else if has(ElementKind::Face) {
            self.open_face_window();
        } else if has(ElementKind::Line) {
            self.open_edge_window();
        } else {
            self.notices
                .post(Severity::Note, Message::new(report::edges::SELECT_TO_EDIT));
        }
    }

    /// Where the edge lies for the shape fields: its ends from `start`, and the side a new
    /// arc bulges to.
    fn edge_place(&self, start: VertexId, end: VertexId) -> Option<EdgePlace> {
        let model = &self.document.as_ref()?.model;
        let (p, q, _) = edge_shape(model, start, end)?;
        let side = outward_direction(model, start, end).unwrap_or_else(|| self.arc_side(p, q));
        Some(EdgePlace {
            start: p,
            end: q,
            side,
        })
    }

    /// Mesh > Edit edge…: opens the edge editor on the one edge selected (picked, or
    /// else implied by its two points); a note if there is not exactly one.
    pub(super) fn open_edge_window(&mut self) {
        let edges = self.selected_edges();
        let [(a, b)] = edges.as_slice() else {
            self.notices.post(
                Severity::Note,
                Message::new(report::edges::SELECT_ONE_EDGE).with_text(
                    "edges",
                    Message::new(report::count::EDGES_ARE).with("n", edges.len()),
                ),
            );
            return;
        };
        let (a, b) = (*a, *b);
        self.open_edge_window_on(a, b);
    }

    /// Opens the edge editor on the edge between `a` and `b`.
    pub(super) fn open_edge_window_on(&mut self, a: VertexId, b: VertexId) {
        let Some(document) = &self.document else {
            return;
        };
        let model = &document.model;
        let (start, end) = match blocks_on_edge(model, a, b).first() {
            Some(first) if first.is_reversed => (b, a),
            _ => (a, b),
        };
        let grading =
            edge_grading(model, start, end).map(|(entry, _)| DirectionGrading::of(&[entry]));
        let (Some(place), Some((_, _, shape))) =
            (self.edge_place(start, end), edge_shape(model, start, end))
        else {
            self.notices
                .post(Severity::Note, Message::new(report::edges::NO_EDGE_BETWEEN));
            return;
        };
        let fields = ShapeFields::of(&place, &shape, self.metres_per_unit());
        self.block_window = None;
        self.face_window = None;
        self.edge_window = Some(EdgeWindow {
            start,
            end,
            opening: grading.clone(),
            grading,
            wall_cell: 0.0,
            shape_filled: fields.clone(),
            shape: fields,
            shape_shown: shape,
            copies_to_matching: false,
        });
    }

    /// The edge editor in the Element section (see the module), with Apply and Cancel while
    /// something is pending. Closes by itself when the edge goes (an undo).
    pub(super) fn show_edge_editor(&mut self, ui: &mut egui::Ui) {
        let is_pending = self.is_editor_pending;
        let unit = self.unit_label();
        let factor = self.metres_per_unit();
        let Some(window) = &self.edge_window else {
            return;
        };
        let (start, end) = (window.start, window.end);
        let Some(document) = &self.document else {
            return;
        };
        let model = &document.model;
        let Some((_, _, model_shape)) = edge_shape(model, start, end) else {
            self.edge_window = None;
            return;
        };
        let Some(place) = self.edge_place(start, end) else {
            self.edge_window = None;
            return;
        };
        let uses = blocks_on_edge(model, start, end);
        let cells = edge_grading(model, start, end).map(|(_, cells)| cells);
        let (Some(p), Some(q)) = (model.vertex(start), model.vertex(end)) else {
            self.edge_window = None;
            return;
        };
        let length = p.world_position.distance(q.world_position) / factor;
        let first_block = uses.first().map(|u| u.block);
        let n_matching = matching_edges(model, start, end).len();
        let geometry: Vec<String> = model
            .settings()
            .geometry
            .iter()
            .map(|g| g.name.clone())
            .collect();
        let ends_text = Message::new(labels::edit_edge::FROM_TO)
            .with(
                "start",
                crate::viewport::scene::point_label(start, p.name.as_deref()),
            )
            .with(
                "end",
                crate::viewport::scene::point_label(end, q.name.as_deref()),
            )
            .resolve();
        let Some(window) = &mut self.edge_window else {
            return;
        };
        // The fields follow a shape changed elsewhere while they are untouched.
        if model_shape != window.shape_shown {
            if window.shape == window.shape_filled {
                window.shape = ShapeFields::of(&place, &model_shape, factor);
                window.shape_filled = window.shape.clone();
            }
            window.shape_shown = model_shape;
        }
        let mut problems = Vec::new();
        let (mut is_applied, mut is_cancelled, mut is_block_asked) = (false, false, false);
        ui.push_id("edit_edge_window", |ui| {
            crate::ui::help::window_area(ui, text_src::help::edit_edge::WINDOW);
            ui.label(egui::RichText::new(&ends_text).small().weak())
                .help(help::edit_edge::ARROW);
            problems.extend(window.shape.show(ui, &place, &geometry, &unit));
            if n_matching > 0 {
                ui.checkbox(
                    &mut window.copies_to_matching,
                    Message::new(status::window::edit_edge::ALSO_MATCHING)
                        .with("n_matching", n_matching)
                        .resolve(),
                );
            }
            ui.separator();
            match (&mut window.grading, cells) {
                (Some(grading), Some(cells)) => {
                    problems.extend(grading_ui(
                        ui,
                        ("edit_edge", 0),
                        "edge",
                        CountField::Shown(cells),
                        grading,
                        &mut window.wall_cell,
                        length,
                        &unit,
                    ));
                    ui.horizontal(|ui| {
                        if ui
                            .small_button(text_src::label(labels::common::FLIP))
                            .help(help::edit_edge::FLIP)
                            .clicked()
                        {
                            *grading = grading.reversed();
                        }
                        is_block_asked = ui
                            .small_button(text_src::label(labels::edit_edge::EDIT_BLOCK))
                            .help(help::edit_edge::EDIT_BLOCK)
                            .clicked();
                    });
                    ui.label(
                        egui::RichText::new(
                            Message::new(status::window::edit_edge::USED_BY)
                                .with_text(
                                    "blocks",
                                    Message::new(report::count::BLOCKS).with("n", uses.len()),
                                )
                                .resolve(),
                        )
                        .small()
                        .weak(),
                    );
                }
                _ => {
                    ui.label(
                        egui::RichText::new(text_src::label(
                            labels::edit_edge::THIS_EDGE_BELONGS_TO_NO,
                        ))
                        .small()
                        .weak(),
                    );
                }
            }
            if is_pending {
                (is_applied, is_cancelled) = super::element_section::pending_bar(ui);
            }
        });
        for problem in problems {
            self.notices.post(Severity::Warning, problem);
        }
        if is_cancelled {
            self.edge_window = None;
            return;
        }
        if is_block_asked && let Some(block) = first_block {
            let vertices = self
                .document
                .as_ref()
                .and_then(|d| d.model.block(block))
                .map(|b| b.vertices);
            // The block becomes the picked element, so the Element section shows it.
            self.edge_window = None;
            self.is_editor_pending = false;
            if let Some(vertices) = vertices {
                self.select_explicitly(ElementKind::Block, &[element_key(&vertices)]);
            }
            return;
        }
        if is_applied {
            self.apply_edge_window();
        }
    }

    /// Sets the edge's shape on its line, its grading in every block using it and, if
    /// asked, the shape on the matching edges, as one undo step ("Edit edge"); the window
    /// closes. A shape that cannot be read keeps the window open with a warning.
    pub(super) fn apply_edge_window(&mut self) {
        let (Some(window), Some(document)) = (self.edge_window.clone(), &self.document) else {
            return;
        };
        let shape = match window.shape.value() {
            Ok(shape) => shape,
            Err(problem) => {
                self.notices.post(Severity::Warning, problem);
                return;
            }
        };
        let model = &document.model;
        let mut commands: Vec<ModelCommand> = Vec::new();
        // The same as steps, for the step tree.
        let mut steps: Vec<Adjustment> = Vec::new();
        let edge = EdgeFrom::between(model, window.start, window.end);
        let mut scratch = model.clone();
        if let Some(command) = command_to_set_shape(model, window.start, window.end, &shape) {
            let _ = command.apply(&mut scratch);
            commands.push(command);
            steps.extend(curve(model, window.start, window.end, &shape));
        }
        let mut n_copied = 0;
        if window.copies_to_matching {
            let (copies, n) = commands_to_copy_to_matching(&scratch, window.start, window.end);
            commands.extend(copies);
            n_copied = n;
            steps.extend(edge.filter(|_| n > 0).map(Adjustment::CopyShape));
        }
        let mut n_graded = 0;
        if let Some(grading) = &window.grading
            && window.grading != window.opening
            && let Some(entry) = grading.entry()
        {
            let changes = edge_changes(model, window.start, window.end, &entry);
            n_graded = changes.len();
            steps.extend(edge.map(|edge| Adjustment::Grade { edge, entry }));
            commands.extend(
                changes
                    .into_iter()
                    .map(|(id, block)| ModelCommand::set_block(id, block)),
            );
        }
        self.edge_window = None;
        if commands.is_empty() {
            return;
        }
        let label = Message::new(status::step::EDIT_EDGE);
        let is_done = if self.has_step_tree {
            self.take_edited(label, steps)
        } else {
            self.apply_edit(label, commands)
        };
        if is_done {
            let mut parts = Vec::new();
            if n_graded > 0 {
                let summary = window
                    .grading
                    .as_ref()
                    .map(|g| g.summary())
                    .unwrap_or_default();
                let blocks = Message::new(report::count::BLOCKS).with("n", n_graded);
                parts.push(if summary.is_empty() {
                    Message::new(report::edges::GRADED_UNIFORM).with_text("blocks", blocks)
                } else {
                    Message::new(report::edges::GRADED)
                        .with("grading", summary)
                        .with_text("blocks", blocks)
                });
            }
            if n_copied > 0 {
                parts.push(Message::new(report::edges::SHAPE_WENT_TO).with_text(
                    "edges",
                    Message::new(report::count::MATCHING_EDGES).with("n", n_copied),
                ));
            }
            if let Some(message) = diagnostics::joined_sentences(parts) {
                self.notices.post(Severity::Note, message);
            }
        }
    }

    /// Draws the edge the edge editor edits: an arrow from its start to its end, with
    /// the grading as a label (an edge in no block has no label).
    pub(super) fn draw_edge_direction(
        &self,
        painter: &egui::Painter,
        camera: &CameraState,
        rect: egui::Rect,
        ink: egui::Color32,
    ) {
        let (Some(window), Some(document)) = (&self.edge_window, &self.document) else {
            return;
        };
        let position = |id: VertexId| document.model.vertex(id).map(|v| v.world_position);
        let (Some(from), Some(to)) = (position(window.start), position(window.end)) else {
            return;
        };
        let screen = |at: DVec3| screen_position(camera, rect, at);
        let (Some(start), Some(end)) = (screen(from), screen(to)) else {
            return;
        };
        if start.distance(end) < 4.0 {
            return;
        }
        let scale = self.gizmo_scale();
        let along = (end - start).normalized();
        let across = egui::vec2(-along.y, along.x);
        let tip = end - along * 6.0;
        let head = [
            tip - (along * 11.0 - across * 6.0) * scale,
            tip,
            tip - (along * 11.0 + across * 6.0) * scale,
        ];
        let halo = egui::Color32::from_black_alpha(160);
        let accent = crate::viewport::scene::SELECTION_COLOUR;
        for (width, colour) in [
            (EDGE_ARROW_WIDTH_PX * 2.4 * scale, halo),
            (EDGE_ARROW_WIDTH_PX * scale, accent),
        ] {
            let stroke = egui::Stroke::new(width, colour);
            painter.line_segment([start + along * 6.0, tip], stroke);
            painter.line(head.to_vec(), stroke);
        }
        let Some(grading) = &window.grading else {
            return;
        };
        let summary = grading.summary();
        let text = if summary.is_empty() {
            "uniform".to_string()
        } else {
            summary
        };
        let galley = painter.layout_no_wrap(text, egui::FontId::proportional(12.0 * scale), ink);
        let middle = start + (end - start) * 0.5 + across * 14.0 * scale - galley.size() / 2.0;
        let place = egui::Rect::from_min_size(middle, galley.size()).expand(3.0);
        painter.rect_filled(place, 3.0, halo);
        painter.galley(middle, galley, ink);
    }
}
