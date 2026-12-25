//! The Extrude dialog: right after Extrude faces (`E`), the depth of the new blocks and their
//! cells along the extrusion, each applied as soon as it is typed, as a step to undo.
//!
//! It stays while the new outer faces stay picked, and closes when another pick is made, when
//! an undo takes the extrusion back, or with its close button.

use crate::ui::help::HelpHover;
use crate::ui::number_field::NumberField;
use mesh_model::{HEX_EDGE_CORNERS, VertexId};

use super::ViewportApp;
use crate::editing::extrude::{ExtrudedCorner, commands_to_set_depth, current_depth};
use crate::selection::Selection;
use diagnostics::Severity;
use text_src::{Message, help, labels, report, status};

/// The Extrude dialog's state.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct ExtrudeWindow {
    /// The corners of the extruded faces with their copies on the outer faces.
    pub(super) copies: Vec<ExtrudedCorner>,
    /// The new blocks, by their corners.
    pub(super) blocks: Vec<[VertexId; 8]>,
    /// The depth as typed, in the display unit (the depth as it stands while the field is
    /// not in use, so an undo shows too).
    pub(super) typed: f64,
    /// The cells along the extrusion as typed (the first new block's, while not in use).
    pub(super) cells: u32,
    /// The picks right after the extrusion: the dialog closes when they change.
    pub(super) picks: Selection,
}

/// The direction of `corners` (a block's) along the edge from `a` to `b`, if it has one.
fn direction_along(corners: &[VertexId; 8], a: VertexId, b: VertexId) -> Option<usize> {
    HEX_EDGE_CORNERS
        .iter()
        .position(|&[i, j]| {
            (corners[i] == a && corners[j] == b) || (corners[i] == b && corners[j] == a)
        })
        .map(|edge| edge / 4)
}

impl ViewportApp {
    /// The cells along the extrusion of each new block that still exists: its id, its
    /// direction along the extrusion and its count there.
    fn extruded_directions(&self) -> Vec<(mesh_model::BlockId, usize, u32)> {
        let (Some(window), Some(document)) = (&self.extrude_window, &self.document) else {
            return Vec::new();
        };
        let model = &document.model;
        window
            .blocks
            .iter()
            .filter_map(|corners| {
                let (id, block) = model
                    .iter_blocks()
                    .find(|(_, block)| block.vertices == *corners)?;
                let direction = window
                    .copies
                    .iter()
                    .find_map(|c| direction_along(corners, c.corner, c.copy))?;
                Some((id, direction, block.cells[direction]))
            })
            .collect()
    }

    /// Draws the Extrude dialog, docked in `dock` or floating.
    pub(super) fn show_extrude_window(&mut self, ctx: &egui::Context, dock: Option<&mut egui::Ui>) {
        let Some(mut window) = self.extrude_window.clone() else {
            return;
        };
        let Some(document) = &self.document else {
            return;
        };
        let standing = current_depth(&document.model, &window.copies);
        let directions = self.extruded_directions();
        if window.picks != self.selection || standing.is_none() || directions.is_empty() {
            self.extrude_window = None;
            return;
        }
        let depth = standing.unwrap_or(0.0);
        let standing_cells = directions[0].2;
        let factor = self.metres_per_unit();
        let unit = self.unit_label();
        let mut is_open = true;
        let (mut depth_commit, mut cells_commit) = (None, None);
        super::side_panel::dialog_frame(
            ctx,
            dock,
            text_src::label(labels::tools::EXTRUDE),
            egui::Id::new("extrude_window"),
            &mut is_open,
            egui::Align2::RIGHT_BOTTOM,
            |ui| {
                crate::ui::help::window_area(ui, help::extrude::WINDOW);
                egui::Grid::new("extrude_rows")
                    .num_columns(2)
                    .spacing([12.0, 6.0])
                    .show(ui, |ui| {
                        ui.label(text_src::label(labels::extrude::DEPTH))
                            .help(help::extrude::DEPTH);
                        let field = ui.add(
                            NumberField::new(&mut window.typed)
                                .range(1e-9..=1e9)
                                .speed(depth / factor / 100.0)
                                .max_decimals(6)
                                .suffix(format!(" {unit}"))
                                .length(),
                        );
                        let is_done = field.drag_stopped() || field.lost_focus();
                        if is_done && (window.typed * factor - depth).abs() > 1e-12 * depth {
                            depth_commit = Some(window.typed * factor);
                        } else if !field.has_focus() && !field.dragged() {
                            window.typed = depth / factor;
                        }
                        ui.end_row();
                        ui.label(text_src::label(labels::extrude::CELLS_ALONG))
                            .help(help::extrude::CELLS_ALONG);
                        let field = ui.add(NumberField::new(&mut window.cells).range(1..=10_000));
                        let is_done = field.drag_stopped() || field.lost_focus();
                        if is_done && window.cells != standing_cells {
                            cells_commit = Some(window.cells);
                        } else if !field.has_focus() && !field.dragged() {
                            window.cells = standing_cells;
                        }
                        ui.end_row();
                    });
            },
        );
        self.extrude_window = is_open.then_some(window);
        if let Some(depth) = depth_commit {
            self.set_extrusion_depth(depth);
        }
        if let Some(cells) = cells_commit {
            self.set_extrusion_cells(cells);
        }
    }

    /// Moves the outer faces of the extrusion the Extrude dialog shows to `depth` (metres) as
    /// one undoable step ("Extrude depth").
    pub(super) fn set_extrusion_depth(&mut self, depth: f64) {
        let (Some(window), Some(document)) = (&self.extrude_window, &self.document) else {
            return;
        };
        let commands = commands_to_set_depth(&document.model, &window.copies, depth);
        if commands.is_empty() {
            self.notices.post(
                Severity::Note,
                Message::new(report::blocks::EXTRUSION_CHANGED),
            );
            self.extrude_window = None;
            return;
        }
        self.apply_edit(Message::new(status::step::EXTRUDE_DEPTH), commands);
    }

    /// Gives the new blocks `cells` along the extrusion, carried on through every block
    /// sharing that direction, as one undoable step.
    pub(super) fn set_extrusion_cells(&mut self, cells: u32) {
        let Some(document) = &self.document else {
            return;
        };
        let mut scratch = document.model.clone();
        let mut commands = Vec::new();
        for (id, direction, _) in self.extruded_directions() {
            let Some(block) = scratch.block(id) else {
                continue;
            };
            if block.cells[direction] == cells {
                continue;
            }
            let mut counts = block.cells;
            counts[direction] = cells.max(1);
            match crate::editing::blocks::block_changes(&scratch, id, counts, &[None, None, None]) {
                Ok(changes) => {
                    let step: Vec<_> = changes
                        .into_iter()
                        .map(|(id, block)| mesh_model::ModelCommand::set_block(id, block))
                        .collect();
                    if crate::editing::apply_to_scratch(&mut scratch, &step).is_err() {
                        return;
                    }
                    commands.extend(step);
                }
                Err(problem) => {
                    self.notices.post(Severity::Warning, problem);
                    return;
                }
            }
        }
        if !commands.is_empty() {
            self.apply_edit(Message::new(status::step::EDIT_BLOCK), commands);
        }
    }
}
