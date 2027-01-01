//! The Mesh quality dialog and its marks in the view: what checkMesh would report for the
//! mesh blockMesh would make, and where the worst cells are.
//!
//! It shows what [`super::cell_quality`] works out while the dialog is open: the values with
//! what is beyond checkMesh's limits, the worst cells as a list whose rows bring their block
//! into view, and those cells' outlines over the model.

use diagnostics::Severity;
use mesh_model::{ElementKey, HEX_EDGE_CORNERS};
use mesh_quality::{Limits, Measure, MeshQuality, Summary, WorstCell};
use text_src::numbers::{compact, decimals};
use text_src::{HelpId, LabelId, Message, StatusId, help, labels, status};

use super::ViewportApp;
use super::cell_quality::{MOST_CELLS, QualityOutcome};
use crate::ui::help::HelpHover;
use crate::viewport::WorldPainter;

/// The most cells listed; the others are counted.
const MAX_LISTED: usize = 10;
/// The digits a value is shown with.
const DIGITS: usize = 4;
/// A cell smaller than this on screen, in points, gets a ring around it.
const SMALL_ON_SCREEN: f32 = 8.0;

/// The colour of the marks of cells found poor for `measure`: none of the errors, the
/// warnings, the selection or the patches has it.
fn colour_of(measure: Measure) -> egui::Color32 {
    match measure {
        Measure::NonOrthogonality => egui::Color32::from_rgb(255, 40, 190),
        Measure::Skewness => egui::Color32::from_rgb(0, 205, 255),
        Measure::AspectRatio => egui::Color32::from_rgb(245, 225, 30),
        Measure::Volume => egui::Color32::from_rgb(240, 45, 45),
    }
}

/// What `measure` is called, and what explains it.
fn name_of(measure: Measure) -> (LabelId, HelpId) {
    match measure {
        Measure::NonOrthogonality => (
            labels::mesh_quality::NON_ORTHOGONALITY,
            help::glossary::NON_ORTHOGONALITY,
        ),
        Measure::Skewness => (labels::mesh_quality::SKEWNESS, help::glossary::SKEWNESS),
        Measure::AspectRatio => (
            labels::mesh_quality::ASPECT_RATIO,
            help::glossary::ASPECT_RATIO,
        ),
        Measure::Volume => (labels::mesh_quality::VOLUME, help::mesh_quality::VOLUME),
    }
}

/// `value` as the dialog writes it, with its unit.
fn value_text(measure: Measure, value: f64) -> String {
    match measure {
        Measure::NonOrthogonality => format!("{}°", decimals(value, 2)),
        Measure::Skewness | Measure::AspectRatio => compact(value, DIGITS),
        Measure::Volume => format!("{} m³", compact(value, DIGITS)),
    }
}

/// A line of the values: its name, what explains it, the value, and what is beyond a limit.
struct ValueRow {
    name: LabelId,
    help: HelpId,
    value: String,
    beyond: Option<(Severity, Message<StatusId>)>,
}

/// `n` things beyond `limit`, if there are any, as `severity`.
fn beyond(
    severity: Severity,
    message: StatusId,
    n: usize,
    limit: f64,
) -> Option<(Severity, Message<StatusId>)> {
    let text = || Message::new(message).with("n", n).with("limit", limit);
    (n > 0).then(|| (severity, text()))
}

/// The lines of the values. The aspect ratio of a cell turned inside out means nothing, so
/// it is left out while there are any.
fn value_rows(summary: &Summary, limits: &Limits) -> Vec<ValueRow> {
    let row = |measure: Measure, name: LabelId, value: f64| ValueRow {
        name,
        help: name_of(measure).1,
        value: value_text(measure, value),
        beyond: None,
    };
    let mut rows = vec![
        ValueRow {
            beyond: beyond(
                Severity::Error,
                status::window::mesh_quality::FACES_OVER_ANGLE,
                summary.n_non_orthogonality_errors as usize,
                90.0,
            )
            .or(beyond(
                Severity::Warning,
                status::window::mesh_quality::FACES_OVER_ANGLE,
                summary.n_severely_non_orthogonal as usize,
                limits.non_orthogonality,
            )),
            ..row(
                Measure::NonOrthogonality,
                labels::mesh_quality::LARGEST_NON_ORTHOGONALITY,
                summary.max_non_orthogonality,
            )
        },
        row(
            Measure::NonOrthogonality,
            labels::mesh_quality::AVERAGE_NON_ORTHOGONALITY,
            summary.average_non_orthogonality,
        ),
        ValueRow {
            beyond: beyond(
                Severity::Error,
                status::window::mesh_quality::FACES_OVER,
                summary.n_skew as usize,
                limits.skewness,
            ),
            ..row(
                Measure::Skewness,
                labels::mesh_quality::LARGEST_SKEWNESS,
                summary.max_skewness,
            )
        },
    ];
    if summary.n_negative_volumes == 0 {
        rows.push(ValueRow {
            beyond: beyond(
                Severity::Error,
                status::window::mesh_quality::CELLS_OVER,
                summary.n_long as usize,
                limits.aspect_ratio,
            ),
            ..row(
                Measure::AspectRatio,
                labels::mesh_quality::LARGEST_ASPECT_RATIO,
                summary.max_aspect_ratio,
            )
        });
    }
    rows.push(ValueRow {
        beyond: beyond(
            Severity::Error,
            status::window::mesh_quality::CELLS_NOT_ABOVE_ZERO,
            summary.n_negative_volumes as usize,
            0.0,
        ),
        ..row(
            Measure::Volume,
            labels::mesh_quality::SMALLEST_VOLUME,
            summary.min_volume,
        )
    });
    rows
}

/// How many of the checks checkMesh makes on the shape of the cells fail: the angles over 90°,
/// the skewness, the aspect ratio, the volumes, the areas and the way the faces point.
fn n_failed_checks(summary: &Summary) -> usize {
    [
        summary.n_non_orthogonality_errors > 0,
        summary.n_skew > 0,
        summary.n_long > 0,
        summary.n_negative_volumes > 0,
        summary.min_face_area < f64::MIN_POSITIVE,
        summary.n_wrongly_oriented > 0,
    ]
    .into_iter()
    .filter(|is_failed| *is_failed)
    .count()
}

/// What was clicked in the dialog.
#[derive(Default)]
struct Clicked {
    /// The block of a cell in the list.
    block: Option<mesh_model::BlockId>,
    /// Calculate, for this many cells.
    n_cells: Option<u64>,
}

/// The colour a finding of `severity` is written in.
fn colour_of_severity(ui: &egui::Ui, severity: Severity) -> egui::Color32 {
    match severity {
        Severity::Error => ui.visuals().error_fg_color,
        Severity::Warning => ui.visuals().warn_fg_color,
        Severity::Note => ui.visuals().text_color(),
    }
}

/// The values, and in one line what checkMesh would say.
fn show_values(ui: &mut egui::Ui, summary: &Summary) {
    egui::Grid::new("mesh_quality_values")
        .num_columns(3)
        .striped(true)
        .show(ui, |ui| {
            ui.label(text_src::label(labels::mesh_quality::CELLS));
            ui.label(summary.n_cells.to_string());
            ui.end_row();
            for row in value_rows(summary, &Limits::default()) {
                ui.label(text_src::label(row.name)).help(row.help);
                ui.label(row.value);
                if let Some((severity, message)) = row.beyond {
                    ui.colored_label(colour_of_severity(ui, severity), message.resolve());
                }
                ui.end_row();
            }
        });
    ui.add_space(4.0);
    let (severity, message) = match n_failed_checks(summary) {
        0 => (
            Severity::Note,
            Message::new(status::window::mesh_quality::MESH_OK),
        ),
        n => (
            Severity::Error,
            Message::new(status::window::mesh_quality::CHECKS_FAILED).with("n", n),
        ),
    };
    let text = egui::RichText::new(message.resolve()).strong();
    ui.colored_label(colour_of_severity(ui, severity), text)
        .help(help::mesh_quality::VERDICT);
}

/// What the values leave out.
fn show_notes(ui: &mut egui::Ui, quality: &MeshQuality) {
    if !quality.unknown_surfaces.is_empty() {
        let message = Message::new(status::window::mesh_quality::UNKNOWN_SURFACES)
            .with("names", quality.unknown_surfaces.join(", "));
        ui.colored_label(ui.visuals().warn_fg_color, message.resolve());
    }
    if quality.has_unmerged_patches {
        let text = text_src::label(labels::mesh_quality::UNMERGED_PATCHES);
        ui.colored_label(ui.visuals().warn_fg_color, text);
    }
}

/// What the list says of `cell`: its block, its place in it counted from 1, and the value.
fn cell_text(cell: &WorstCell) -> Message<StatusId> {
    let [i, j, k] = cell.cell.map(|at| at + 1);
    Message::new(status::window::mesh_quality::CELL)
        .with("block", cell.block)
        .with("i", i)
        .with("j", j)
        .with("k", k)
        .with("measure", text_src::label(name_of(cell.measure).0))
        .with("value", value_text(cell.measure, cell.value))
}

/// The cells of `worst` that the list shows: the worst for each measure, then the second worst
/// for each, and so on, as far as there is room.
fn listed(worst: &[WorstCell]) -> Vec<&WorstCell> {
    let mut ranked: Vec<(usize, &WorstCell)> = Vec::with_capacity(worst.len());
    for (index, cell) in worst.iter().enumerate() {
        let before = worst[..index].iter().filter(|c| c.measure == cell.measure);
        ranked.push((before.count(), cell));
    }
    ranked.sort_by_key(|(rank, _)| *rank);
    (ranked.into_iter().map(|(_, cell)| cell))
        .take(MAX_LISTED)
        .collect()
}

/// The worst cells, each in the colour of its marks; the block of the one clicked.
fn show_worst_cells(ui: &mut egui::Ui, worst: &[WorstCell]) -> Option<mesh_model::BlockId> {
    let mut clicked = None;
    for cell in listed(worst) {
        ui.horizontal(|ui| {
            let (swatch, _) = ui.allocate_exact_size(egui::vec2(10.0, 10.0), egui::Sense::hover());
            (ui.painter()).rect_filled(swatch, 2.0, colour_of(cell.measure));
            let row = ui.selectable_label(false, cell_text(cell).resolve());
            if row.help(help::mesh_quality::WORST_CELL).clicked() {
                clicked = Some(cell.block);
            }
        });
    }
    if let Some(n) = worst.len().checked_sub(MAX_LISTED).filter(|n| *n > 0) {
        let more = Message::new(status::window::mesh_quality::MORE).with("n", n);
        ui.weak(more.resolve());
    }
    clicked
}

/// What was found, or why there is nothing to show; what was clicked in it.
fn show_outcome(ui: &mut egui::Ui, outcome: &QualityOutcome, shows_marks: &mut bool) -> Clicked {
    let mut clicked = Clicked::default();
    match outcome {
        QualityOutcome::Values(quality) if quality.summary.n_cells == 0 => {
            ui.weak(text_src::label(labels::mesh_quality::NO_BLOCKS));
        }
        QualityOutcome::Values(quality) => {
            show_values(ui, &quality.summary);
            show_notes(ui, quality);
            ui.add_space(4.0);
            ui.checkbox(
                shows_marks,
                text_src::label(labels::mesh_quality::SHOW_MARKS),
            )
            .help(help::mesh_quality::SHOW_MARKS);
            clicked.block = show_worst_cells(ui, &quality.worst);
        }
        QualityOutcome::TooManyCells(n) if *n > MOST_CELLS => {
            let message = Message::new(status::window::mesh_quality::FAR_TOO_MANY_CELLS);
            ui.label(message.with("n", n).resolve());
        }
        QualityOutcome::TooManyCells(n) => {
            let message = Message::new(status::window::mesh_quality::TOO_MANY_CELLS);
            ui.label(message.with("n", n).resolve());
            let button = ui.button(text_src::label(labels::mesh_quality::CALCULATE));
            if button.help(help::mesh_quality::CALCULATE).clicked() {
                clicked.n_cells = Some(*n);
            }
        }
        QualityOutcome::NoMesh => {
            ui.label(text_src::label(labels::mesh_quality::NO_MESH));
        }
        QualityOutcome::Failed => {
            ui.label(text_src::label(labels::mesh_quality::FAILED));
        }
    }
    clicked
}

impl ViewportApp {
    /// Opens the Mesh quality dialog, or closes it.
    pub(super) fn toggle_quality_window(&mut self) {
        self.quality.is_window_open = !self.quality.is_window_open && self.document.is_some();
    }

    /// The Mesh quality dialog. Values of the model as it was before the last change are pale.
    pub(super) fn show_quality_window(&mut self, ctx: &egui::Context, dock: Option<&mut egui::Ui>) {
        if self.document.is_none() {
            self.quality.is_window_open = false;
        }
        if !self.quality.is_window_open {
            return;
        }
        let is_outdated = self.quality.is_outdated();
        let mut is_open = true;
        let mut shows_marks = self.quality.shows_marks;
        let outcome = &self.quality.outcome;
        let clicked = super::side_panel::Dialog::new(
            "mesh_quality_window",
            text_src::label(labels::mesh_quality::TITLE),
            help::mesh_quality::WINDOW,
        )
        .show(ctx, dock, &mut is_open, |ui| {
            let shown = outcome.as_ref().map(|outcome| {
                let pale = |ui: &mut egui::Ui| {
                    if is_outdated {
                        ui.multiply_opacity(0.5);
                    }
                    show_outcome(ui, outcome, &mut shows_marks)
                };
                ui.scope(pale).inner
            });
            if is_outdated || outcome.is_none() {
                ui.weak(text_src::label(labels::mesh_quality::WORKING));
            }
            shown.unwrap_or_default()
        })
        .unwrap_or_default();
        self.quality.is_window_open = is_open;
        self.quality.shows_marks = shows_marks;
        if let Some(n_cells) = clicked.n_cells {
            self.quality.allow(n_cells);
            ctx.request_repaint();
        }
        if let Some(block) = clicked.block.filter(|_| !self.is_busy()) {
            self.focus_subject(&ElementKey::Block(block), false);
        }
    }

    /// The worst cells to mark in the view: none while the dialog is closed or its box is off.
    pub(super) fn marked_cells(&self) -> &[WorstCell] {
        match &self.quality.outcome {
            Some(QualityOutcome::Values(quality))
                if self.quality.is_window_open && self.quality.shows_marks =>
            {
                &quality.worst
            }
            _ => &[],
        }
    }

    /// Draws the outlines of the worst cells over the model; cells that are small on screen
    /// get rings, so that they are found.
    pub(super) fn draw_worst_cells(&self, world: &WorldPainter) {
        // The very worst last, on top of the others.
        for cell in self.marked_cells().iter().rev() {
            let stroke = egui::Stroke::new(2.0, colour_of(cell.measure));
            for [a, b] in HEX_EDGE_CORNERS {
                world.line(cell.corners[a], cell.corners[b], stroke);
            }
        }
        // The worst first: a ring that would run into one before says nothing new.
        let mut ringed: Vec<egui::Pos2> = Vec::new();
        for cell in self.marked_cells() {
            let Some(centre) = world.at(cell.centre) else {
                continue;
            };
            let corners = cell.corners.iter().filter_map(|corner| world.at(*corner));
            let reach = corners.fold(0.0_f32, |most, at| most.max(at.distance(centre)));
            let is_free = |other: &egui::Pos2| other.distance(centre) > 2.0 * SMALL_ON_SCREEN;
            if reach < SMALL_ON_SCREEN && ringed.iter().all(is_free) {
                let stroke = egui::Stroke::new(2.0, colour_of(cell.measure));
                world.ring(centre, SMALL_ON_SCREEN, stroke);
                ringed.push(centre);
            }
        }
    }
}
