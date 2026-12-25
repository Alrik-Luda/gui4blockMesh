//! The Templates window (Mesh > Templates…) and the Reorder vertices window (Mesh > Reorder
//! vertices…).
//!
//! Templates lists the templates by group and, greyed under "Planned", those to come in each;
//! resting the pointer on a name shows a turning preview of its mesh. The chosen one is shown
//! with its sizes and inserted at a point (the pivot, or typed) as one undo step, its blocks
//! selected. Reorder vertices works on the one block selected: it
//! names where x1, x2 and x3 run (marked on the block in the view), turns the block so x1
//! and x2 run along the chosen world axes, and turns an inside-out block right side out.

use crate::ui::help::HelpHover;
use crate::ui::number_field::NumberField;
use glam::DVec3;
use mesh_model::{BlockId, HEX_EDGE_CORNERS, ModelCommand, VertexId};

use super::ViewportApp;
use super::replicate_window::vector_fields;
use super::step_builds::placed;
use super::template_preview::show_template_preview;
use crate::editing::reorder::{block_axes, is_inside_out, reoriented, right_side_out};
use crate::editing::step_adjustments::Adjustment;
use crate::editing::step_builds::{Build, TEMPLATE_SIZES, TemplateValue};
use crate::editing::steps::{StepAction, StepValue};
use crate::editing::templates::{
    PLANNED_TEMPLATES, TemplateGroup, TemplateKind, TemplateSize, commands_to_insert,
    template_model,
};
use crate::selection::{ElementKind, Selection, element_key};
use crate::viewport::camera::CameraState;
use diagnostics::Severity;
use text_src::{Message, help, labels, report, status};

/// The six signed world axes, with their names.
pub(super) const WORLD_DIRECTIONS: [(&str, DVec3); 6] = [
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
    /// The group shown.
    pub(super) group: TemplateGroup,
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

/// The sizes the template `kind` uses, with their names, in the order they are shown.
pub(super) fn template_sizes(kind: TemplateKind) -> Vec<(TemplateValue, text_src::LabelId)> {
    let used = kind.used_sizes();
    let length = match kind {
        TemplateKind::Annulus | TemplateKind::Reducer => labels::templates::LENGTH_Z,
        _ => labels::templates::LENGTH_X,
    };
    let height = match kind {
        TemplateKind::TJunction => labels::templates::DUCT_WIDTH,
        _ => labels::templates::HEIGHT_Y,
    };
    let own = |is_used: bool, label| is_used.then_some(label);
    [
        (TemplateValue::Scale, used.scale),
        (
            TemplateValue::Angle,
            own(used.angle, labels::templates::BEND_ANGLE),
        ),
        (TemplateValue::Length, own(used.length, length)),
        (TemplateValue::Height, own(used.height, height)),
        (
            TemplateValue::Depth,
            own(used.depth, labels::templates::DEPTH_Z),
        ),
        (
            TemplateValue::Radius,
            own(used.radius, labels::templates::RADIUS),
        ),
        (
            TemplateValue::Cells,
            Some(labels::templates::CELLS_PER_DIRECTION),
        ),
    ]
    .into_iter()
    .filter_map(|(value, label)| Some((value, label?)))
    .collect()
}

/// The name of the world direction nearest `v`.
fn nearest_direction(v: DVec3) -> &'static str {
    WORLD_DIRECTIONS
        .iter()
        .max_by(|a, b| a.1.dot(v).total_cmp(&b.1.dot(v)))
        .map_or("", |(name, _)| *name)
}

/// The index of the world direction nearest `v`.
pub(super) fn nearest_index(v: DVec3) -> usize {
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
            NumberField::new(&mut shown)
                .range(1e-9..=f64::MAX)
                .speed(0.01)
                .max_decimals(6)
                .suffix(format!(" {unit}"))
                .length(),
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

/// The groups on the left; on the right the templates of the group shown (a preview on
/// hover) and its planned ones greyed; below, what the chosen template is and the
/// publication it follows.
fn template_list(ui: &mut egui::Ui, window: &mut TemplateWindow) {
    let before = window.kind;
    ui.horizontal_top(|ui| {
        ui.vertical(|ui| {
            ui.set_width(130.0);
            for group in TemplateGroup::ALL {
                ui.selectable_value(&mut window.group, group, group.label());
            }
        });
        ui.add_space(8.0);
        ui.vertical(|ui| {
            egui::ScrollArea::vertical()
                .id_salt("template_list")
                .max_height(300.0)
                .auto_shrink([false, true])
                .show(ui, |ui| template_names(ui, window));
        });
    });
    if window.kind != before {
        window.size.scale = window.kind.default_scale();
    }
    ui.add_space(4.0);
    ui.label(egui::RichText::new(window.kind.label()).strong());
    ui.label(egui::RichText::new(window.kind.description()).weak());
    if let Some(reference) = window.kind.reference() {
        ui.label(
            egui::RichText::new(format!(
                "{}: {reference}",
                text_src::label(labels::templates::REFERENCE)
            ))
            .weak()
            .italics(),
        );
    }
}

/// The templates of the group shown, each with its preview on hover, then the planned ones
/// of the group, greyed.
fn template_names(ui: &mut egui::Ui, window: &mut TemplateWindow) {
    for kind in TemplateKind::ALL
        .into_iter()
        .filter(|kind| kind.group() == window.group)
    {
        let size = TemplateSize {
            scale: if kind == window.kind {
                window.size.scale
            } else {
                kind.default_scale()
            },
            ..window.size
        };
        ui.selectable_value(&mut window.kind, kind, kind.label())
            .on_hover_ui(|ui| show_template_preview(ui, kind, &size));
    }
    let planned: Vec<_> = PLANNED_TEMPLATES
        .iter()
        .filter(|(group, _)| *group == window.group)
        .collect();
    if planned.is_empty() {
        return;
    }
    ui.add_space(6.0);
    ui.label(egui::RichText::new(text_src::label(labels::templates::PLANNED)).small());
    ui.add_enabled_ui(false, |ui| {
        for (_, name) in planned {
            ui.label(text_src::label(*name));
        }
    });
}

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
            group: TemplateGroup::BuildingBlocks,
            kind: TemplateKind::Box,
            size,
            at,
            is_new: false,
        });
    }

    /// New from a template (the welcome screen): the Templates window for a new dictionary.
    pub(super) fn open_new_template_window(&mut self) {
        self.template_window = Some(TemplateWindow {
            group: TemplateGroup::BuildingBlocks,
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
                .map_err(|error| error.message())
        });
        let text = match written {
            Ok(output) => output.text,
            Err(problem) => {
                self.notices.post(
                    Severity::Error,
                    Message::new(report::templates::NOT_CREATED).with_text("problem", problem),
                );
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
                Message::new(report::templates::NOT_CREATED_EXISTS).with("path", path.display()),
            );
            return false;
        }
        if let Some(folder) = path.parent()
            && let Err(error) = std::fs::create_dir_all(folder)
        {
            self.notices.post(
                Severity::Error,
                Message::new(report::templates::NOT_CREATED_PATH)
                    .with("path", folder.display())
                    .with("error", error),
            );
            return false;
        }
        if let Err(error) = foam_io::write_dictionary_file(path, text) {
            self.notices.post(
                Severity::Error,
                Message::new(report::templates::NOT_CREATED_PATH)
                    .with("path", path.display())
                    .with("error", error),
            );
            return false;
        }
        self.open_path(path)
    }

    /// The Templates window.
    pub(super) fn show_template_window(
        &mut self,
        ctx: &egui::Context,
        dock: Option<&mut egui::Ui>,
    ) {
        let Some(mut window) = self.template_window.clone() else {
            return;
        };
        let unit = self.unit_label();
        let factor = self.metres_per_unit();
        let pivot = self.resting_pivot();
        let (mut is_open, mut is_inserted, mut is_cancelled) = (true, false, false);
        super::side_panel::dialog_frame(
            ctx,
            dock,
            text_src::label(labels::templates::TEMPLATES),
            egui::Id::new("template_window"),
            &mut is_open,
            egui::Align2::RIGHT_BOTTOM,
            |ui| {
                crate::ui::help::window_area(ui, text_src::help::templates::WINDOW);
                template_list(ui, &mut window);
                ui.separator();
                let used = window.kind.used_sizes();
                egui::Grid::new("template_sizes")
                    .num_columns(2)
                    .spacing([10.0, 4.0])
                    .show(ui, |ui| {
                        if let Some(name) = used.scale {
                            length_field(
                                ui,
                                text_src::label(name),
                                &mut window.size.scale,
                                factor,
                                &unit,
                            );
                        }
                        if used.angle {
                            ui.label(text_src::label(labels::templates::BEND_ANGLE));
                            ui.add(
                                NumberField::new(&mut window.size.angle_deg)
                                    .range(1.0..=180.0)
                                    .suffix("°"),
                            );
                            ui.end_row();
                        }
                        if used.length {
                            let runs_along_z = matches!(
                                window.kind,
                                TemplateKind::Annulus | TemplateKind::Reducer
                            );
                            let label = if runs_along_z {
                                text_src::label(labels::templates::LENGTH_Z)
                            } else {
                                text_src::label(labels::templates::LENGTH_X)
                            };
                            length_field(ui, label, &mut window.size.length, factor, &unit);
                        }
                        if used.height {
                            let label = if window.kind == TemplateKind::TJunction {
                                labels::templates::DUCT_WIDTH
                            } else {
                                labels::templates::HEIGHT_Y
                            };
                            length_field(
                                ui,
                                text_src::label(label),
                                &mut window.size.height,
                                factor,
                                &unit,
                            );
                        }
                        if used.depth {
                            length_field(
                                ui,
                                text_src::label(labels::templates::DEPTH_Z),
                                &mut window.size.depth,
                                factor,
                                &unit,
                            );
                        }
                        if used.radius {
                            length_field(
                                ui,
                                text_src::label(labels::templates::RADIUS),
                                &mut window.size.radius,
                                factor,
                                &unit,
                            );
                        }
                        ui.label(text_src::label(labels::templates::CELLS_PER_DIRECTION));
                        ui.add(NumberField::new(&mut window.size.cells).range(1..=1000));
                        ui.end_row();
                    });
                if !window.is_new {
                    ui.horizontal(|ui| {
                        ui.label(text_src::label(labels::templates::INSERT_AT));
                        if ui
                            .add_enabled(
                                pivot.is_some(),
                                egui::Button::new(text_src::label(labels::templates::PIVOT)),
                            )
                            .clicked()
                            && let Some(pivot) = pivot
                        {
                            window.at = pivot;
                        }
                        if ui
                            .button(text_src::label(labels::templates::ORIGIN))
                            .clicked()
                        {
                            window.at = DVec3::ZERO;
                        }
                    });
                }
                if !window.is_new {
                    vector_fields(ui, &mut window.at, factor, &unit);
                }
                ui.horizontal(|ui| {
                    let label = if window.is_new {
                        text_src::label(labels::templates::CREATE)
                    } else {
                        text_src::label(labels::templates::INSERT)
                    };
                    is_inserted = ui
                        .button(label)
                        .help(if window.is_new {
                            help::templates::CREATE_NEW
                        } else {
                            help::templates::INSERT
                        })
                        .clicked();
                    is_cancelled = ui.button(text_src::label(labels::common::CANCEL)).clicked();
                });
            },
        );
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
                self.notices.post(
                    Severity::Error,
                    Message::new(report::templates::NOT_INSERTED).with_text("problem", problem),
                );
                return;
            }
        };
        let tolerance = self.shared_position_tolerance();
        let inserted = match commands_to_insert(&document.model, &template, window.at, tolerance) {
            Ok(inserted) => inserted,
            Err(problem) => {
                self.notices.post(
                    Severity::Warning,
                    Message::new(report::templates::NOT_INSERTED).with_text("problem", problem),
                );
                return;
            }
        };
        let mut selection = Selection::default();
        let keys: Vec<Vec<VertexId>> = inserted.blocks.iter().map(|b| element_key(b)).collect();
        selection.replace_all(ElementKind::Block, &keys);
        self.template_window = None;
        let label =
            Message::new(status::step::INSERT_TEMPLATE).with("template", window.kind.label());
        let is_done = if self.has_step_tree {
            self.take_step(StepAction::Build(Box::new(Build::Template {
                kind: window.kind,
                sizes: TEMPLATE_SIZES.map(|value| StepValue::number(value.of(&window.size))),
                at: placed(window.at),
                tolerance,
            })))
        } else {
            self.apply_edit_selecting(label, inserted.commands, selection)
        };
        if is_done {
            let blocks = Message::new(report::count::BLOCKS).with("n", inserted.blocks.len());
            let message = if inserted.n_shared > 0 {
                Message::new(report::templates::INSERTED_SHARED).with_text(
                    "points",
                    Message::new(report::count::POINTS).with("n", inserted.n_shared),
                )
            } else {
                Message::new(report::templates::INSERTED)
            };
            self.notices.post(
                Severity::Note,
                message
                    .with("template", window.kind.label())
                    .with_text("blocks", blocks),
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
                Message::new(report::templates::SELECT_BLOCKS_TO_REORDER),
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
                Message::new(report::templates::BLOCKS_IN_ORDER).with_text(
                    "blocks",
                    Message::new(report::count::BLOCKS_ARE).with("n", ids.len()),
                ),
            );
            return;
        }
        let mut selection = Selection::default();
        selection.replace_all(ElementKind::Block, &keys);
        let label = Message::new(status::step::REORDER_VERTICES);
        let is_done = if self.has_step_tree {
            let mut blocks = ids.clone();
            blocks.sort();
            let toward = Some([DVec3::X, DVec3::Y]);
            self.take_adjustments(label, vec![Adjustment::Reorder { blocks, toward }])
        } else {
            self.apply_edit_selecting(label, commands, selection)
        };
        if is_done {
            self.notices.post(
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
    pub(super) fn open_reorder_window(&mut self) {
        let Some(document) = &self.document else {
            return;
        };
        let block_id = match self.single_selected_block() {
            Ok(block) => block,
            Err(n) => {
                self.notices.post(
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
        self.reorder_window = Some(ReorderWindow {
            block: block_id,
            x1,
            x2,
        });
    }

    /// The Reorder vertices window.
    pub(super) fn show_reorder_window(&mut self, ctx: &egui::Context, dock: Option<&mut egui::Ui>) {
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
        super::side_panel::dialog_frame(
            ctx,
            dock,
            text_src::label(labels::templates::REORDER_VERTICES),
            egui::Id::new("reorder_window"),
            &mut is_open,
            egui::Align2::RIGHT_BOTTOM,
            |ui| {
                crate::ui::help::window_area(ui, text_src::help::templates::REORDER_WINDOW);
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
            },
        );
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
            self.notices.post(
                Severity::Note,
                Message::new(report::templates::BLOCK_IN_ORDER),
            );
            return;
        };
        let key = element_key(&changed.vertices);
        let label = Message::new(status::step::REORDER_VERTICES);
        let is_done = if self.has_step_tree {
            let toward = (!right_side_out_only)
                .then(|| [window.x1, window.x2].map(|axis| WORLD_DIRECTIONS[axis].1));
            let blocks = vec![window.block];
            self.take_adjustments(label, vec![Adjustment::Reorder { blocks, toward }])
        } else {
            self.apply_edit(label, vec![ModelCommand::set_block(window.block, changed)])
        };
        if is_done {
            self.select_explicitly(ElementKind::Block, &[key]);
            self.notices.post(
                Severity::Note,
                Message::new(report::templates::BLOCK_REORDERED),
            );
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
