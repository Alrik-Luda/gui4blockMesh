//! Reorder vertices: block by block, with the window that shows the directions.

use crate::app::ViewportApp;
use crate::editing::reorder::{block_axes, is_inside_out, reoriented, right_side_out};
use crate::editing::step_adjustments::Adjustment;
use crate::selection::{ElementKind, element_key};
use crate::viewport::camera::CameraState;
use diagnostics::Severity;
use glam::DVec3;
use mesh_model::{BlockId, HEX_EDGE_CORNERS};
use text_src::{Message, labels, report, status};

/// The Reorder vertices window's state.
#[derive(Clone, Debug, PartialEq)]
pub(in crate::app) struct ReorderWindow {
    /// The block.
    pub(in crate::app) block: BlockId,
    /// Where x1 is to run: an index into the world directions.
    pub(in crate::app) x1: usize,
    /// Where x2 is to run.
    pub(in crate::app) x2: usize,
}

/// The six signed world axes, with their names.
pub(in crate::app) const WORLD_DIRECTIONS: [(&str, DVec3); 6] = [
    ("+X", DVec3::X),
    ("−X", DVec3::NEG_X),
    ("+Y", DVec3::Y),
    ("−Y", DVec3::NEG_Y),
    ("+Z", DVec3::Z),
    ("−Z", DVec3::NEG_Z),
];

/// The name of the world direction nearest `v`.
pub(super) fn nearest_direction(v: DVec3) -> &'static str {
    WORLD_DIRECTIONS
        .iter()
        .max_by(|a, b| a.1.dot(v).total_cmp(&b.1.dot(v)))
        .map_or("", |(name, _)| *name)
}

/// The index of the world direction nearest `v`.
pub(in crate::app) fn nearest_index(v: DVec3) -> usize {
    (0..6)
        .max_by(|a, b| {
            WORLD_DIRECTIONS[*a]
                .1
                .dot(v)
                .total_cmp(&WORLD_DIRECTIONS[*b].1.dot(v))
        })
        .unwrap_or(0)
}

impl ViewportApp {
    /// The one block the selection names: the picked one, else the one whose corners are all
    /// selected.
    pub(super) fn single_selected_block(&self) -> Result<BlockId, usize> {
        let picked = self.picked_block_ids();
        let candidates: Vec<BlockId> = if picked.is_empty() {
            self.document.as_ref().map_or_else(Vec::new, |document| {
                document
                    .model
                    .iter_blocks()
                    .filter(|(_, b)| self.pick.selection.contains_all(&b.vertices))
                    .map(|(id, _)| id)
                    .collect()
            })
        } else {
            picked
        };
        match candidates.as_slice() {
            [one] => Ok(*one),
            others => Err(others.len()),
        }
    }

    /// Mesh > Reorder vertices: every selected block (picked, else with all corners selected)
    /// turned right side out and its corners ordered so x1, x2 and x3 run as near +X, +Y and
    /// +Z as the block allows, as one undo step; the advanced window chooses other axes.
    pub(in crate::app) fn reorder_selected_blocks(&mut self) {
        let Some(document) = &self.document else {
            return;
        };
        let picked = self.picked_block_ids();
        let ids: Vec<BlockId> = if picked.is_empty() {
            document
                .model
                .iter_blocks()
                .filter(|(_, b)| self.pick.selection.contains_all(&b.vertices))
                .map(|(id, _)| id)
                .collect()
        } else {
            picked
        };
        if ids.is_empty() {
            self.messages.notices.post(
                Severity::Note,
                Message::new(report::templates::SELECT_BLOCKS_TO_REORDER),
            );
            return;
        }
        let n_changed = (ids.iter())
            .filter_map(|id| document.model.block(*id))
            .filter(|block| reoriented(&document.model, block, DVec3::X, DVec3::Y).is_some())
            .count();
        if n_changed == 0 {
            self.messages.notices.post(
                Severity::Note,
                Message::new(report::templates::BLOCKS_IN_ORDER).with_text(
                    "blocks",
                    Message::new(report::count::BLOCKS_ARE).with("n", ids.len()),
                ),
            );
            return;
        }
        let label = Message::new(status::step::REORDER_VERTICES);
        let mut blocks = ids;
        blocks.sort();
        let toward = Some([DVec3::X, DVec3::Y]);
        if self.take_adjustments(label, vec![Adjustment::Reorder { blocks, toward }]) {
            self.messages.notices.post(
                Severity::Note,
                Message::new(report::templates::BLOCKS_REORDERED).with_text(
                    "blocks",
                    Message::new(report::count::BLOCKS).with("n", n_changed),
                ),
            );
        }
    }

    /// Mesh > Reorder vertices (advanced)…: opens the window on the one block selected; a
    /// note if there is not exactly one.
    pub(in crate::app) fn open_reorder_window(&mut self) {
        let Some(document) = &self.document else {
            return;
        };
        let block_id = match self.single_selected_block() {
            Ok(block) => block,
            Err(n) => {
                self.messages.notices.post(
                    Severity::Note,
                    Message::new(report::templates::SELECT_ONE_BLOCK_TO_REORDER).with_text(
                        "blocks",
                        Message::new(report::count::BLOCKS_ARE).with("n", n),
                    ),
                );
                return;
            }
        };
        let Some(block) = document.model.block(block_id) else {
            return;
        };
        let axes = block_axes(&document.model, block);
        let (x1, x2) = (nearest_index(axes[0]), nearest_index(axes[1]));
        self.close_tool_windows();
        self.windows.reorder = Some(ReorderWindow {
            block: block_id,
            x1,
            x2,
        });
    }

    /// The Reorder vertices window.
    pub(in crate::app) fn show_reorder_window(
        &mut self,
        ctx: &egui::Context,
        dock: Option<&mut egui::Ui>,
    ) {
        let Some(mut window) = self.windows.reorder.clone() else {
            return;
        };
        let Some(document) = &self.document else {
            return;
        };
        let Some(block) = document.model.block(window.block) else {
            self.windows.reorder = None;
            return;
        };
        let axes = block_axes(&document.model, block);
        let inside_out = is_inside_out(&document.model, block);
        let (mut is_open, mut is_applied, mut is_turned_out, mut is_cancelled) =
            (true, false, false, false);
        crate::app::side_panel::Dialog::new(
            "reorder_window",
            text_src::label(labels::templates::REORDER_VERTICES),
            text_src::help::templates::REORDER_WINDOW,
        )
        .show(ctx, dock, &mut is_open, |ui| {
            ui.label(
                egui::RichText::new(
                    Message::new(status::window::reorder::NOW)
                        .with("x1", nearest_direction(axes[0]))
                        .with("x2", nearest_direction(axes[1]))
                        .with("x3", nearest_direction(axes[2]))
                        .with("cells_1", block.cells[0])
                        .with("cells_2", block.cells[1])
                        .with("cells_3", block.cells[2])
                        .resolve(),
                )
                .small(),
            );
            if inside_out {
                let colour = crate::reports::severity_colour(ui.visuals(), Severity::Warning);
                ui.label(
                    egui::RichText::new(text_src::label(
                        labels::templates::THIS_BLOCK_IS_INSIDE_OUT,
                    ))
                    .small()
                    .color(colour),
                );
                is_turned_out = ui
                    .button(text_src::label(labels::templates::TURN_IT_RIGHT_SIDE_OUT))
                    .clicked();
            }
            ui.separator();
            for (label, choice) in [
                (text_src::label(labels::templates::X1_ALONG), &mut window.x1),
                (text_src::label(labels::templates::X2_ALONG), &mut window.x2),
            ] {
                ui.horizontal(|ui| {
                    ui.label(label);
                    for (i, (name, _)) in WORLD_DIRECTIONS.iter().enumerate() {
                        ui.selectable_value(choice, i, *name);
                    }
                });
            }
            ui.label(
                egui::RichText::new(text_src::label(
                    labels::templates::NOTHING_MOVES_CORNERS_ARE_TAKEN,
                ))
                .small()
                .weak(),
            );
            ui.horizontal(|ui| {
                is_applied = ui.button(text_src::label(labels::common::APPLY)).clicked();
                is_cancelled = ui.button(text_src::label(labels::common::CANCEL)).clicked();
            });
        });
        if !is_open || is_cancelled {
            self.windows.reorder = None;
            return;
        }
        self.windows.reorder = Some(window);
        if is_turned_out {
            self.apply_reorder(true);
        } else if is_applied {
            self.apply_reorder(false);
        }
    }

    /// Applies the Reorder vertices window (or, with `right_side_out_only`, only turns the
    /// block right side out) as one undo step; the window stays on the block.
    pub(in crate::app) fn apply_reorder(&mut self, right_side_out_only: bool) {
        let (Some(window), Some(document)) = (self.windows.reorder.clone(), &self.document) else {
            return;
        };
        let Some(block) = document.model.block(window.block) else {
            return;
        };
        let changed = if right_side_out_only {
            right_side_out(&document.model, block)
        } else {
            if WORLD_DIRECTIONS[window.x1]
                .1
                .cross(WORLD_DIRECTIONS[window.x2].1)
                .length()
                < 0.5
            {
                self.messages.notices.post(
                    Severity::Note,
                    Message::new(report::templates::AXES_MUST_DIFFER),
                );
                return;
            }
            reoriented(
                &document.model,
                block,
                WORLD_DIRECTIONS[window.x1].1,
                WORLD_DIRECTIONS[window.x2].1,
            )
        };
        let Some(changed) = changed else {
            self.messages.notices.post(
                Severity::Note,
                Message::new(report::templates::BLOCK_IN_ORDER),
            );
            return;
        };
        let key = element_key(&changed.vertices);
        let label = Message::new(status::step::REORDER_VERTICES);
        let toward = (!right_side_out_only)
            .then(|| [window.x1, window.x2].map(|axis| WORLD_DIRECTIONS[axis].1));
        let blocks = vec![window.block];
        if self.take_adjustments(label, vec![Adjustment::Reorder { blocks, toward }]) {
            self.select_explicitly(ElementKind::Block, &[key]);
            self.messages.notices.post(
                Severity::Note,
                Message::new(report::templates::BLOCK_REORDERED),
            );
        }
    }

    /// Draws x1, x2 and x3 on the block the Reorder vertices window works on.
    pub(in crate::app) fn draw_reorder_marks(
        &self,
        painter: &egui::Painter,
        camera: &CameraState,
        rect: egui::Rect,
        ink: egui::Color32,
    ) {
        let (Some(window), Some(document)) = (&self.windows.reorder, &self.document) else {
            return;
        };
        let Some(block) = document.model.block(window.block) else {
            return;
        };
        let marks: Vec<(usize, String)> = (0..3)
            .filter_map(|direction| {
                let edge = (direction * 4..direction * 4 + 4).find(|e| {
                    let [a, b] = HEX_EDGE_CORNERS[*e];
                    block.vertices[a] != block.vertices[b]
                })?;
                Some((edge, format!("x{}", direction + 1)))
            })
            .collect();
        self.draw_direction_marks(painter, camera, rect, ink, window.block, &marks);
    }
}
