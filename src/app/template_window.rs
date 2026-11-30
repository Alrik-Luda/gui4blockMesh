//! The Templates window (Mesh > Templates…) and the Reorder vertices window (Mesh > Reorder
//! vertices…).
//!
//! Templates lists the templates there are and, greyed with "Add later", those to come; the
//! chosen one is shown with its sizes and inserted at a point (the pivot, or typed) as one
//! undo step, its blocks selected. Reorder vertices works on the one block selected: it
//! names where x1, x2 and x3 run (marked on the block in the view), turns the block so x1
//! and x2 run along the chosen world axes, and turns an inside-out block right side out.

use glam::DVec3;
use mesh_model::{BlockId, HEX_EDGE_CORNERS, ModelCommand, VertexId};

use super::ViewportApp;
use super::replicate_window::vector_fields;
use crate::editing::reorder::{block_axes, is_inside_out, reoriented, right_side_out};
use crate::editing::templates::{
    LATER_TEMPLATES, TemplateKind, TemplateSize, commands_to_insert, template_model,
};
use crate::selection::{ElementKind, Selection, element_key};
use crate::viewport::camera::CameraState;
use diagnostics::{Severity, count_text};

/// The six signed world axes, with their names.
const WORLD_DIRECTIONS: [(&str, DVec3); 6] = [
    ("+X", DVec3::X),
    ("−X", DVec3::NEG_X),
    ("+Y", DVec3::Y),
    ("−Y", DVec3::NEG_Y),
    ("+Z", DVec3::Z),
    ("−Z", DVec3::NEG_Z),
];

/// The Templates window's state.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct TemplateWindow {
    /// The template chosen.
    pub(super) kind: TemplateKind,
    /// Its sizes.
    pub(super) size: TemplateSize,
    /// Where its origin goes (metres).
    pub(super) at: DVec3,
    /// True for File > New from a template (the welcome screen): it becomes a new dictionary,
    /// at the origin, so there is nothing to place.
    pub(super) is_new: bool,
}

/// The Reorder vertices window's state.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct ReorderWindow {
    /// The block.
    pub(super) block: BlockId,
    /// Where x1 is to run: an index into the world directions.
    pub(super) x1: usize,
    /// Where x2 is to run.
    pub(super) x2: usize,
}

/// The name of the world direction nearest `v`.
fn nearest_direction(v: DVec3) -> &'static str {
    WORLD_DIRECTIONS
        .iter()
        .max_by(|a, b| a.1.dot(v).total_cmp(&b.1.dot(v)))
        .map_or("", |(name, _)| *name)
}

/// The index of the world direction nearest `v`.
fn nearest_index(v: DVec3) -> usize {
    (0..6)
        .max_by(|a, b| {
            WORLD_DIRECTIONS[*a]
                .1
                .dot(v)
                .total_cmp(&WORLD_DIRECTIONS[*b].1.dot(v))
        })
        .unwrap_or(0)
}

/// A length field shown in `factor` metres per unit.
fn length_field(ui: &mut egui::Ui, label: &str, value: &mut f64, factor: f64, unit: &str) {
    ui.label(label);
    let mut shown = *value / factor;
    if ui
        .add(
            egui::DragValue::new(&mut shown)
                .range(1e-9..=f64::MAX)
                .speed(0.01)
                .max_decimals(6)
                .suffix(format!(" {unit}")),
        )
        .changed()
    {
        *value = shown * factor;
    }
    ui.end_row();
}

/// A new dictionary without blocks, as File > New blockMeshDict… writes it. The exporter
/// writes only dictionaries blockMesh can mesh (at least one block), so the skeleton of the
/// empty one is written here; the first export after building on it replaces it.
const EMPTY_DICTIONARY_TEXT: &str = "FoamFile
{
    format      ascii;
    class       dictionary;
    object      blockMeshDict;
}

scale   1;

vertices
(
);

blocks
(
);

edges
(
);

boundary
(
);
";

impl ViewportApp {
    /// Mesh > Templates…: opens the window, sized after the open model (as long as it is
    /// big, 0.4 of that across; the defaults in an empty one), inserting at the pivot or the
    /// origin.
    pub(super) fn open_template_window(&mut self) {
        if self.document.is_none() {
            return;
        }
        let mut size = TemplateSize::default();
        if let Some((min, max)) = self.scene.bounds() {
            let extent = (max - min).max_element();
            if extent > 0.0 {
                size.length = extent;
                size.height = extent * 0.4;
                size.depth = extent * 0.4;
                size.radius = extent * 0.4;
            }
        }
        let at = self.resting_pivot().unwrap_or(DVec3::ZERO);
        self.close_tool_windows();
        self.template_window = Some(TemplateWindow {
            kind: TemplateKind::Box,
            size,
            at,
            is_new: false,
        });
    }

    /// New from a template (the welcome screen): the Templates window for a new dictionary.
    pub(super) fn open_new_template_window(&mut self) {
        self.template_window = Some(TemplateWindow {
            kind: TemplateKind::Box,
            size: TemplateSize::default(),
            at: DVec3::ZERO,
            is_new: true,
        });
    }

    /// Writes the template of the Templates window to `path` as a new dictionary and opens it.
    /// Returns true if it opened.
    pub(super) fn create_from_template(&mut self, path: &std::path::Path) -> bool {
        let Some(window) = self.template_window.take() else {
            return false;
        };
        use dialects::Dialect;
        let written = template_model(window.kind, &window.size).and_then(|model| {
            dialects::openfoam14::OpenFoam14
                .write(&model, &dialects::ExportOptions::default())
                .map_err(|error| format!("{error}"))
        });
        let text = match written {
            Ok(output) => output.text,
            Err(problem) => {
                self.notices
                    .post(Severity::Error, format!("Not created: {problem}."));
                return false;
            }
        };
        self.write_new_dictionary(path, &text)
    }

    /// Starts a new, empty dictionary at `path` (File > New blockMeshDict…): written there
    /// and opened, so that exporting later writes back to it. False, with a notice, if it
    /// cannot be written.
    pub(super) fn create_empty_dictionary(&mut self, path: &std::path::Path) -> bool {
        self.write_new_dictionary(path, EMPTY_DICTIONARY_TEXT)
    }

    /// Writes `text` as a new dictionary at `path`, creating its folders, and opens it. An
    /// existing file is never replaced, so a new project cannot overwrite earlier work.
    fn write_new_dictionary(&mut self, path: &std::path::Path, text: &str) -> bool {
        if path.exists() {
            self.notices.post(
                Severity::Warning,
                format!(
                    "Not created: {} already exists. Choose another folder or name, or open it.",
                    path.display()
                ),
            );
            return false;
        }
        if let Some(folder) = path.parent()
            && let Err(error) = std::fs::create_dir_all(folder)
        {
            self.notices.post(
                Severity::Error,
                format!("Not created: {} ({error}).", folder.display()),
            );
            return false;
        }
        if let Err(error) = foam_io::write_dictionary_file(path, text) {
            self.notices.post(
                Severity::Error,
                format!("Not created: {} ({error}).", path.display()),
            );
            return false;
        }
        self.open_path(path)
    }

    /// The Templates window.
    pub(super) fn show_template_window(&mut self, ctx: &egui::Context) {
        let Some(mut window) = self.template_window.clone() else {
            return;
        };
        let unit = self.unit_label();
        let factor = self.metres_per_unit();
        let pivot = self.resting_pivot();
        let (mut is_open, mut is_inserted, mut is_cancelled) = (true, false, false);
        egui::Window::new("Templates")
            .id(egui::Id::new("template_window"))
            .open(&mut is_open)
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::RIGHT_BOTTOM, egui::vec2(-16.0, -16.0))
            .show(ctx, |ui| {
                ui.horizontal_wrapped(|ui| {
                    for kind in TemplateKind::ALL {
                        ui.selectable_value(&mut window.kind, kind, kind.label());
                    }
                });
                ui.label(
                    egui::RichText::new(window.kind.description())
                        .small()
                        .weak(),
                );
                ui.separator();
                let used = window.kind.used_sizes();
                egui::Grid::new("template_sizes")
                    .num_columns(2)
                    .spacing([10.0, 4.0])
                    .show(ui, |ui| {
                        if used.length {
                            let label = if window.kind == TemplateKind::Pipe {
                                "Length (z)"
                            } else {
                                "Length (x)"
                            };
                            length_field(ui, label, &mut window.size.length, factor, &unit);
                        }
                        if used.height {
                            length_field(ui, "Height (y)", &mut window.size.height, factor, &unit);
                        }
                        if used.depth {
                            length_field(ui, "Depth (z)", &mut window.size.depth, factor, &unit);
                        }
                        if used.radius {
                            length_field(ui, "Radius", &mut window.size.radius, factor, &unit);
                        }
                        ui.label("Cells per direction");
                        ui.add(egui::DragValue::new(&mut window.size.cells).range(1..=1000));
                        ui.end_row();
                    });
                if !window.is_new {
                    ui.horizontal(|ui| {
                        ui.label("Insert at");
                        if ui
                            .add_enabled(pivot.is_some(), egui::Button::new("the pivot"))
                            .clicked()
                            && let Some(pivot) = pivot
                        {
                            window.at = pivot;
                        }
                        if ui.button("the origin").clicked() {
                            window.at = DVec3::ZERO;
                        }
                    });
                }
                if !window.is_new {
                    vector_fields(ui, &mut window.at, factor, &unit);
                }
                ui.horizontal(|ui| {
                    let label = if window.is_new { "Create…" } else { "Insert" };
                    is_inserted = ui
                        .button(label)
                        .on_hover_text(if window.is_new {
                            "Choose where the new blockMeshDict goes; it opens at once"
                        } else {
                            "Put it into the open model, one undo step"
                        })
                        .clicked();
                    is_cancelled = ui.button("Cancel").clicked();
                });
                ui.separator();
                ui.label(egui::RichText::new("Add later").small().weak());
                ui.add_enabled_ui(false, |ui| {
                    ui.horizontal_wrapped(|ui| {
                        for name in LATER_TEMPLATES {
                            ui.add(egui::Button::new(egui::RichText::new(name).small()));
                        }
                    });
                });
            });
        if !is_open || is_cancelled {
            self.template_window = None;
            return;
        }
        let is_new = window.is_new;
        self.template_window = Some(window);
        if is_inserted && is_new {
            self.file_dialog = Some(crate::ui::file_dialog::FileDialog::for_creating(
                &self.browse_folder,
            ));
        } else if is_inserted {
            self.insert_template();
        }
    }

    /// Inserts the Templates window's template as one undo step and selects its blocks; the
    /// window closes.
    pub(super) fn insert_template(&mut self) {
        let (Some(window), Some(document)) = (self.template_window.clone(), &self.document) else {
            return;
        };
        let template = match template_model(window.kind, &window.size) {
            Ok(template) => template,
            Err(problem) => {
                self.notices
                    .post(Severity::Error, format!("Not inserted: {problem}."));
                return;
            }
        };
        let tolerance = self.shared_position_tolerance();
        let inserted = match commands_to_insert(&document.model, &template, window.at, tolerance) {
            Ok(inserted) => inserted,
            Err(problem) => {
                self.notices
                    .post(Severity::Warning, format!("Not inserted: {problem}."));
                return;
            }
        };
        let mut selection = Selection::default();
        let keys: Vec<Vec<VertexId>> = inserted.blocks.iter().map(|b| element_key(b)).collect();
        selection.replace_all(ElementKind::Block, &keys);
        self.template_window = None;
        let label = format!("Insert {}", window.kind.label());
        if self.apply_edit_selecting(&label, inserted.commands, selection) {
            let shared = if inserted.n_shared > 0 {
                format!(
                    "; {} shared with what was there",
                    count_text(inserted.n_shared, "point", "points")
                )
            } else {
                String::new()
            };
            self.notices.post(
                Severity::Note,
                format!(
                    "{}: {}{shared}.",
                    window.kind.label(),
                    count_text(inserted.blocks.len(), "block", "blocks")
                ),
            );
        }
    }

    /// The one block the selection names: the picked one, else the one whose corners are all
    /// selected.
    fn single_selected_block(&self) -> Result<BlockId, usize> {
        let picked = self.picked_block_ids();
        let candidates: Vec<BlockId> = if picked.is_empty() {
            self.document.as_ref().map_or_else(Vec::new, |document| {
                document
                    .model
                    .iter_blocks()
                    .filter(|(_, b)| self.selection.contains_all(&b.vertices))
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
    pub(super) fn reorder_selected_blocks(&mut self) {
        let Some(document) = &self.document else {
            return;
        };
        let picked = self.picked_block_ids();
        let ids: Vec<BlockId> = if picked.is_empty() {
            document
                .model
                .iter_blocks()
                .filter(|(_, b)| self.selection.contains_all(&b.vertices))
                .map(|(id, _)| id)
                .collect()
        } else {
            picked
        };
        if ids.is_empty() {
            self.notices.post(
                Severity::Note,
                "Select the blocks to reorder (the block filter helps).".to_string(),
            );
            return;
        }
        let mut commands = Vec::new();
        let mut keys = Vec::new();
        for id in &ids {
            let Some(block) = document.model.block(*id) else {
                continue;
            };
            match reoriented(&document.model, block, DVec3::X, DVec3::Y) {
                Some(changed) => {
                    keys.push(element_key(&changed.vertices));
                    commands.push(ModelCommand::set_block(*id, changed));
                }
                None => keys.push(element_key(&block.vertices)),
            }
        }
        let n_changed = commands.len();
        if n_changed == 0 {
            self.notices.post(
                Severity::Note,
                format!(
                    "{} in order already (x1, x2, x3 along +X, +Y, +Z); nothing changed.",
                    count_text(ids.len(), "block is", "blocks are")
                ),
            );
            return;
        }
        let mut selection = Selection::default();
        selection.replace_all(ElementKind::Block, &keys);
        if self.apply_edit_selecting("Reorder vertices", commands, selection) {
            self.notices.post(
                Severity::Note,
                format!(
                    "{} reordered: right side out, x1, x2, x3 along +X, +Y, +Z as near as \
                     each allows (Reorder vertices (advanced) chooses other axes).",
                    count_text(n_changed, "block", "blocks")
                ),
            );
        }
    }

    /// Mesh > Reorder vertices (advanced)…: opens the window on the one block selected; a
    /// note if there is not exactly one.
    pub(super) fn open_reorder_window(&mut self) {
        let Some(document) = &self.document else {
            return;
        };
        let block_id = match self.single_selected_block() {
            Ok(block) => block,
            Err(n) => {
                self.notices.post(
                    Severity::Note,
                    format!(
                        "Select one block to reorder (the block filter helps); {} selected.",
                        count_text(n, "block is", "blocks are")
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
        self.reorder_window = Some(ReorderWindow {
            block: block_id,
            x1,
            x2,
        });
    }

    /// The Reorder vertices window.
    pub(super) fn show_reorder_window(&mut self, ctx: &egui::Context) {
        let Some(mut window) = self.reorder_window.clone() else {
            return;
        };
        let Some(document) = &self.document else {
            return;
        };
        let Some(block) = document.model.block(window.block) else {
            self.reorder_window = None;
            return;
        };
        let axes = block_axes(&document.model, block);
        let inside_out = is_inside_out(&document.model, block);
        let (mut is_open, mut is_applied, mut is_turned_out, mut is_cancelled) =
            (true, false, false, false);
        egui::Window::new("Reorder vertices")
            .id(egui::Id::new("reorder_window"))
            .open(&mut is_open)
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::RIGHT_BOTTOM, egui::vec2(-16.0, -16.0))
            .show(ctx, |ui| {
                ui.label(
                    egui::RichText::new(format!(
                        "Now: x1 runs {}, x2 {}, x3 {} (marked on the block). Cells {} × {} × {}.",
                        nearest_direction(axes[0]),
                        nearest_direction(axes[1]),
                        nearest_direction(axes[2]),
                        block.cells[0],
                        block.cells[1],
                        block.cells[2]
                    ))
                    .small(),
                );
                if inside_out {
                    let colour = crate::reports::severity_colour(ui.visuals(), Severity::Warning);
                    ui.label(
                        egui::RichText::new("This block is inside out (left-handed).")
                            .small()
                            .color(colour),
                    );
                    is_turned_out = ui.button("Turn it right side out").clicked();
                }
                ui.separator();
                for (label, choice) in [("x1 along", &mut window.x1), ("x2 along", &mut window.x2)]
                {
                    ui.horizontal(|ui| {
                        ui.label(label);
                        for (i, (name, _)) in WORLD_DIRECTIONS.iter().enumerate() {
                            ui.selectable_value(choice, i, *name);
                        }
                    });
                }
                ui.label(
                    egui::RichText::new(
                        "Nothing moves: the corners are taken in another order, and the cell \
                         counts and grading go with their directions.",
                    )
                    .small()
                    .weak(),
                );
                ui.horizontal(|ui| {
                    is_applied = ui.button("Apply").clicked();
                    is_cancelled = ui.button("Cancel").clicked();
                });
            });
        if !is_open || is_cancelled {
            self.reorder_window = None;
            return;
        }
        self.reorder_window = Some(window);
        if is_turned_out {
            self.apply_reorder(true);
        } else if is_applied {
            self.apply_reorder(false);
        }
    }

    /// Applies the Reorder vertices window (or, with `right_side_out_only`, only turns the
    /// block right side out) as one undo step; the window stays on the block.
    pub(super) fn apply_reorder(&mut self, right_side_out_only: bool) {
        let (Some(window), Some(document)) = (self.reorder_window.clone(), &self.document) else {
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
                self.notices.post(
                    Severity::Note,
                    "x1 and x2 must run along different axes.".to_string(),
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
            self.notices.post(
                Severity::Note,
                "The block runs that way already; nothing changed.".to_string(),
            );
            return;
        };
        let key = element_key(&changed.vertices);
        if self.apply_edit(
            "Reorder vertices",
            vec![ModelCommand::set_block(window.block, changed)],
        ) {
            self.select_explicitly(ElementKind::Block, &[key]);
            self.notices
                .post(Severity::Note, "Block reordered.".to_string());
        }
    }

    /// Draws x1, x2 and x3 on the block the Reorder vertices window works on.
    pub(super) fn draw_reorder_marks(
        &self,
        painter: &egui::Painter,
        camera: &CameraState,
        rect: egui::Rect,
        ink: egui::Color32,
    ) {
        let (Some(window), Some(document)) = (&self.reorder_window, &self.document) else {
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn directions_are_named_by_the_nearest_world_axis() {
        assert_eq!(nearest_direction(DVec3::new(0.1, -0.9, 0.0)), "−Y");
        assert_eq!(nearest_index(DVec3::new(0.0, 0.0, 2.0)), 4);
    }
}
