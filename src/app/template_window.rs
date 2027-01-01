//! The Templates window (Mesh > Templates…) and the Reorder vertices window (Mesh > Reorder
//! vertices…).
//!
//! Templates lists the templates by group and, greyed under "Planned", those to come in each;
//! resting the pointer on a name shows a turning preview of its mesh. The chosen one is shown
//! with its sizes and inserted at a point (the pivot, or typed) as one undo step, its blocks
//! selected. Reorder vertices works on the one block selected: it
//! names where x1, x2 and x3 run (marked on the block in the view), turns the block so x1
//! and x2 run along the chosen world axes, and turns an inside-out block right side out.

mod reorder;

use crate::ui::help::HelpHover;
use crate::ui::number_field::NumberField;
use crate::ui::widgets::button_if;
use glam::DVec3;

pub(super) use self::reorder::{ReorderWindow, WORLD_DIRECTIONS, nearest_index};
use super::ViewportApp;
use super::replicate_window::vector_fields;
use super::step_builds::placed;
use super::template_preview::show_template_preview;
use crate::editing::step_builds::{Build, TEMPLATE_SIZES, TemplateValue};
use crate::editing::steps::{StepAction, StepValue};
use crate::editing::templates::{
    PLANNED_TEMPLATES, TemplateGroup, TemplateKind, TemplateSize, commands_to_insert,
    template_model,
};
use diagnostics::Severity;
use text_src::{Message, help, labels, report};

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

impl TemplateWindow {
    /// The sizes the chosen template uses.
    fn show_sizes(&mut self, ui: &mut egui::Ui, factor: f64, unit: &str) {
        let used = self.kind.used_sizes();
        let length_name = match self.kind {
            TemplateKind::Annulus | TemplateKind::Reducer => labels::templates::LENGTH_Z,
            _ => labels::templates::LENGTH_X,
        };
        let height_name = match self.kind {
            TemplateKind::TJunction => labels::templates::DUCT_WIDTH,
            _ => labels::templates::HEIGHT_Y,
        };
        let size = &mut self.size;
        let grid = egui::Grid::new("template_sizes")
            .num_columns(2)
            .spacing([10.0, 4.0]);
        grid.show(ui, |ui| {
            if let Some(name) = used.scale {
                length_field(ui, text_src::label(name), &mut size.scale, factor, unit);
            }
            if used.angle {
                ui.label(text_src::label(labels::templates::BEND_ANGLE));
                ui.add(
                    NumberField::new(&mut size.angle_deg)
                        .range(1.0..=180.0)
                        .suffix("°"),
                );
                ui.end_row();
            }
            for (is_used, name, value) in [
                (used.length, length_name, &mut size.length),
                (used.height, height_name, &mut size.height),
                (used.depth, labels::templates::DEPTH_Z, &mut size.depth),
                (used.radius, labels::templates::RADIUS, &mut size.radius),
            ] {
                if is_used {
                    length_field(ui, text_src::label(name), value, factor, unit);
                }
            }
            ui.label(text_src::label(labels::templates::CELLS_PER_DIRECTION));
            ui.add(NumberField::new(&mut size.cells).range(1..=1000));
            ui.end_row();
        });
    }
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
        self.windows.template = Some(TemplateWindow {
            group: TemplateGroup::BuildingBlocks,
            kind: TemplateKind::Box,
            size,
            at,
            is_new: false,
        });
    }

    /// New from a template (the welcome screen): the Templates window for a new dictionary.
    pub(super) fn open_new_template_window(&mut self) {
        self.windows.template = Some(TemplateWindow {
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
        let Some(window) = self.windows.template.take() else {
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
                self.messages.notices.post(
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
            self.messages.notices.post(
                Severity::Warning,
                Message::new(report::templates::NOT_CREATED_EXISTS).with("path", path.display()),
            );
            return false;
        }
        if let Some(folder) = path.parent()
            && let Err(error) = std::fs::create_dir_all(folder)
        {
            self.messages.notices.post(
                Severity::Error,
                Message::new(report::templates::NOT_CREATED_PATH)
                    .with("path", folder.display())
                    .with("error", error),
            );
            return false;
        }
        if let Err(error) = foam_io::write_dictionary_file(path, text) {
            self.messages.notices.post(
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
        let Some(mut window) = self.windows.template.clone() else {
            return;
        };
        let unit = self.unit_label();
        let factor = self.metres_per_unit();
        let pivot = self.resting_pivot();
        let (mut is_open, mut is_inserted, mut is_cancelled) = (true, false, false);
        super::side_panel::Dialog::new(
            "template_window",
            text_src::label(labels::templates::TEMPLATES),
            text_src::help::templates::WINDOW,
        )
        .show(ctx, dock, &mut is_open, |ui| {
            template_list(ui, &mut window);
            ui.separator();
            window.show_sizes(ui, factor, &unit);
            if !window.is_new {
                ui.horizontal(|ui| {
                    ui.label(text_src::label(labels::templates::INSERT_AT));
                    let at_pivot = button_if(ui, pivot.is_some(), labels::templates::PIVOT);
                    if at_pivot.clicked()
                        && let Some(pivot) = pivot
                    {
                        window.at = pivot;
                    }
                    let at_origin = ui.button(text_src::label(labels::templates::ORIGIN));
                    if at_origin.clicked() {
                        window.at = DVec3::ZERO;
                    }
                });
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
        });
        if !is_open || is_cancelled {
            self.windows.template = None;
            return;
        }
        let is_new = window.is_new;
        self.windows.template = Some(window);
        if is_inserted && is_new {
            self.files.dialog = Some(crate::ui::file_dialog::FileDialog::for_creating(
                &self.files.browse_folder,
            ));
        } else if is_inserted {
            self.insert_template();
        }
    }

    /// Inserts the Templates window's template as one undo step and selects its blocks; the
    /// window closes.
    pub(super) fn insert_template(&mut self) {
        let (Some(window), Some(document)) = (self.windows.template.clone(), &self.document) else {
            return;
        };
        let template = match template_model(window.kind, &window.size) {
            Ok(template) => template,
            Err(problem) => {
                self.messages.notices.post(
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
                self.messages.notices.post(
                    Severity::Warning,
                    Message::new(report::templates::NOT_INSERTED).with_text("problem", problem),
                );
                return;
            }
        };
        self.windows.template = None;
        let is_done = self.take_step(StepAction::Build(Box::new(Build::Template {
            kind: window.kind,
            sizes: TEMPLATE_SIZES.map(|value| StepValue::number(value.of(&window.size))),
            at: placed(window.at),
            tolerance,
        })));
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
            self.messages.notices.post(
                Severity::Note,
                message
                    .with("template", window.kind.label())
                    .with_text("blocks", blocks),
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::template_window::reorder::nearest_direction;

    #[test]
    fn directions_are_named_by_the_nearest_world_axis() {
        assert_eq!(nearest_direction(DVec3::new(0.1, -0.9, 0.0)), "−Y");
        assert_eq!(nearest_index(DVec3::new(0.0, 0.0, 2.0)), 4);
    }
}
