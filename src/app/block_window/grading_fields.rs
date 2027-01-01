//! The rows that show and edit how something is graded: one ratio or segments, what comes out
//! of it, and presets that refine toward a wall. Shared by the editors of blocks, faces and edges.

use super::{RATIO_RANGE, SHARE_RANGE};
use crate::app::tool_dialog::field_text;
use crate::editing::grading::{Walls, wall_layout};
use crate::reports::severity_colour;
use crate::ui::help::HelpHover;
use crate::ui::number_field::NumberField;
use crate::ui::widgets::remark;
use diagnostics::Severity;
use dialects::openfoam14::{STEEP_GRADING_FACTOR, steepest_step};
use mesh_model::{GradingEntry, GradingSegment};
use text_src::{HelpMessage, Message, ReportId, help, labels, report, status};

/// How one direction of the block is graded in the window.
#[derive(Clone, Debug, PartialEq)]
pub(in crate::app) enum DirectionGrading {
    /// One expansion ratio along the whole direction, the same on all four edges.
    Ratio(f64),
    /// Segments (multi-grading) as typed, the same on all four edges.
    Segments(Vec<GradingSegment>),
    /// The four edges are graded differently (`edgeGrading`): kept as it is.
    EdgeByEdge,
}

impl DirectionGrading {
    /// How the four edge `entries` of one direction are graded (one entry: one edge).
    pub(in crate::app) fn of(entries: &[GradingEntry]) -> Self {
        let first = &entries[0];
        if !entries.iter().all(|entry| entry.is_close_to(first)) {
            return DirectionGrading::EdgeByEdge;
        }
        match first {
            GradingEntry::Single(ratio) => DirectionGrading::Ratio(*ratio),
            GradingEntry::Multi(segments) => DirectionGrading::Segments(segments.clone()),
        }
    }

    /// The grading of every edge of the direction, unless it is graded edge by edge.
    pub(in crate::app) fn entry(&self) -> Option<GradingEntry> {
        match self {
            DirectionGrading::Ratio(ratio) => Some(GradingEntry::Single(*ratio)),
            DirectionGrading::Segments(segments) => Some(GradingEntry::Multi(segments.clone())),
            DirectionGrading::EdgeByEdge => None,
        }
    }

    /// The same grading seen from the other end: a ratio inverted, segments in reverse
    /// order with their ratios inverted.
    pub(in crate::app) fn reversed(&self) -> Self {
        match self.entry() {
            Some(entry) => DirectionGrading::of(&[entry.reversed()]),
            None => DirectionGrading::EdgeByEdge,
        }
    }

    /// A short text of the grading for the direction marks and the notice: empty for a
    /// ratio of 1.
    pub(in crate::app) fn summary(&self) -> String {
        match self {
            DirectionGrading::Ratio(ratio) if (ratio - 1.0).abs() <= 1e-12 => String::new(),
            DirectionGrading::Ratio(ratio) => Message::new(status::window::edit_block::RATIO)
                .with("ratio", text_src::numbers::significant(*ratio, 4))
                .resolve(),
            DirectionGrading::Segments(segments) => Message::new(report::count::SEGMENTS)
                .with("n", segments.len())
                .resolve(),
            DirectionGrading::EdgeByEdge => {
                Message::new(status::window::edit_block::EDGE_BY_EDGE).resolve()
            }
        }
    }
}

/// The ratio a typed `value` stands for: a negative number is the inverse of its size
/// (-2 gives 0.5), so shrinking cells can be typed as easily as growing ones; the result
/// is kept within the ratio range (0 gives the smallest ratio).
pub(super) fn ratio_from_input(value: f64) -> f64 {
    let ratio = if value < 0.0 { 1.0 / -value } else { value };
    ratio.clamp(*RATIO_RANGE.start(), *RATIO_RANGE.end())
}

/// A field for an expansion ratio: dragging stays within the ratio range, a typed number
/// goes through [`ratio_from_input`].
pub(super) fn ratio_field(ui: &mut egui::Ui, ratio: &mut f64) -> egui::Response {
    let mut shown = *ratio;
    let response = ui
        .add(
            NumberField::new(&mut shown)
                .range(-*RATIO_RANGE.end()..=*RATIO_RANGE.end())
                .speed(0.01)
                .max_decimals(4),
        )
        .help(help::edit_block::RATIO);
    if response.changed() {
        *ratio = if response.dragged() {
            shown.clamp(*RATIO_RANGE.start(), *RATIO_RANGE.end())
        } else {
            ratio_from_input(shown)
        };
    }
    response
}

/// "a to b unit", or "a unit" when both are the same: the first and last of `sizes`.
pub(super) fn size_range_text(sizes: &[f64], unit: &str) -> String {
    match (sizes.first(), sizes.last()) {
        (Some(first), Some(last)) if (first - last).abs() > 1e-9 * first.abs().max(last.abs()) => {
            Message::new(labels::edit_block::SIZE_RANGE)
                .with("first", text_src::numbers::significant(*first, 4))
                .with("last", text_src::numbers::significant(*last, 4))
                .with("unit", unit)
                .resolve()
        }
        (Some(first), _) => format!("{} {unit}", text_src::numbers::significant(*first, 4)),
        _ => text_src::label(labels::edit_block::NO_CELLS).to_string(),
    }
}

/// The cell count shown at the head of a grading row.
pub(in crate::app) enum CountField<'a> {
    /// Editable (a direction of Edit block), with the expression that gives it, if one does.
    Editable(&'a mut u32, &'a mut Option<String>),
    /// Shown only (an edge: its count belongs to the direction).
    Shown(u32),
    /// Not shown (an edge row under its direction).
    Hidden(u32),
}

impl CountField<'_> {
    /// The count.
    fn value(&self) -> u32 {
        match self {
            CountField::Editable(count, _) => **count,
            CountField::Shown(count) | CountField::Hidden(count) => *count,
        }
    }
}

/// A grading row: its head (title, count, one ratio or segments, the ratio), what it gives
/// (length, cell sizes, steepest step), and for segments the segment table with its
/// presets. Shared by the directions and edges of Edit block and by Edit edge.
pub(in crate::app) struct GradingFields<'a> {
    /// What tells this row's widgets from those of others.
    pub(in crate::app) salt: (&'a str, usize),
    /// What it is about: a direction or an edge.
    pub(in crate::app) title: &'a str,
    pub(in crate::app) count: CountField<'a>,
    pub(in crate::app) grading: &'a mut DirectionGrading,
    /// The first cell of the wall presets, in the unit shown; 0 until the row is shown.
    pub(in crate::app) wall_cell: &'a mut f64,
    /// The length of what is graded, in the unit shown.
    pub(in crate::app) length: f64,
    /// That unit.
    pub(in crate::app) unit: &'a str,
}

impl GradingFields<'_> {
    /// Shows it. A problem to post as a warning (a preset that does not fit) comes back.
    pub(in crate::app) fn show(mut self, ui: &mut egui::Ui) -> Option<Message<ReportId>> {
        self.show_head(ui);
        let count = self.count.value();
        let sizes = self
            .grading
            .entry()
            .map(|entry| entry.cell_sizes(self.length, count))
            .unwrap_or_default();
        self.show_result(ui, &sizes);
        let (salt, unit) = (self.salt, self.unit);
        let DirectionGrading::Segments(segments) = &mut *self.grading else {
            return None;
        };
        ui.horizontal(|ui| {
            ui.add_space(ROW_INDENT);
            show_segments(ui, salt, segments, count, &sizes, unit);
        });
        self.show_presets(ui)
    }

    /// The title, the count and how it is graded: a dropdown, and the ratio if it is one.
    fn show_head(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.label(egui::RichText::new(self.title).strong());
            match &mut self.count {
                CountField::Editable(count, link) => cell_count_field(ui, count, link),
                CountField::Shown(count) => {
                    let cells = Message::new(report::count::CELLS).with("n", count);
                    ui.label(egui::RichText::new(cells.resolve()).weak())
                        .help(help::edit_block::CELLS_BELONG_TO_DIRECTION);
                }
                CountField::Hidden(_) => {}
            }
            grading_mode_combo(ui, self.salt, self.grading, self.count.value());
            if let DirectionGrading::Ratio(ratio) = self.grading {
                ratio_field(ui, ratio);
            }
        });
    }

    /// The length and the cell `sizes` it gives, and a warning if a step is steep.
    fn show_result(&self, ui: &mut egui::Ui, sizes: &[f64]) {
        let shown = match self.grading {
            DirectionGrading::Segments(_) if !sizes.is_empty() => {
                let smallest = sizes.iter().copied().fold(f64::INFINITY, f64::min);
                let largest = sizes.iter().copied().fold(0.0, f64::max);
                let range = size_range_text(&[smallest, largest], self.unit);
                Message::new(status::window::edit_block::LONG_CELLS_FROM).with("sizes", range)
            }
            _ if !sizes.is_empty() => Message::new(status::window::edit_block::LONG_CELLS)
                .with("sizes", size_range_text(sizes, self.unit)),
            _ => Message::new(status::window::edit_block::LONG),
        };
        let shown = (shown.with("length", field_text(self.length))).with("unit", self.unit);
        let steepest = steepest_step(sizes);
        ui.horizontal(|ui| {
            ui.add_space(ROW_INDENT);
            remark(ui, shown.resolve());
            if steepest > STEEP_GRADING_FACTOR * (1.0 + 1e-9) {
                let steps = Message::new(status::window::edit_block::STEPS_UP_TO)
                    .with("factor", text_src::numbers::decimals(steepest, 2));
                let warning = severity_colour(ui.visuals(), Severity::Warning);
                ui.label(egui::RichText::new(steps.resolve()).small().color(warning))
                    .help_message(
                        &HelpMessage::new(help::edit_block::STEEP_GRADING)
                            .with("factor", STEEP_GRADING_FACTOR),
                    );
            }
        });
    }

    /// The row that adds a segment, and the presets that refine toward one end or both.
    fn show_presets(self, ui: &mut egui::Ui) -> Option<Message<ReportId>> {
        let DirectionGrading::Segments(segments) = self.grading else {
            return None;
        };
        let count = self.count.value();
        let length_per_cell = self.length / f64::from(count.max(1));
        if *self.wall_cell <= 0.0 {
            *self.wall_cell = length_per_cell / 10.0;
        }
        let mut preset = None;
        ui.horizontal(|ui| {
            ui.add_space(ROW_INDENT);
            if ui
                .small_button(text_src::label(labels::edit_block::SEGMENT))
                .help(help::edit_block::SEGMENT_ADD)
                .clicked()
                && let Some(last) = segments.last().cloned()
            {
                segments.push(last);
            }
            ui.separator();
            let refine = labels::edit_block::REFINE_WITH_FIRST_CELL;
            remark(ui, text_src::label(refine));
            ui.add(
                NumberField::new(self.wall_cell)
                    .range(0.0..=self.length)
                    .speed(length_per_cell / 200.0)
                    .max_decimals(6)
                    .suffix(format!(" {}", self.unit))
                    .length(),
            );
            use help::edit_block::{PRESET_BOTH, PRESET_END, PRESET_START};
            for (name, walls, hint) in [
                (labels::edit_block::AT_START, Walls::Start, PRESET_START),
                (labels::edit_block::AT_BOTH, Walls::Both, PRESET_BOTH),
                (labels::edit_block::AT_END, Walls::End, PRESET_END),
            ] {
                let button = ui.small_button(text_src::label(name));
                if button.help(hint).clicked() {
                    preset = Some(walls);
                }
            }
        });
        match wall_layout(self.length, count, *self.wall_cell, preset?) {
            Ok(GradingEntry::Multi(laid_out)) => *segments = laid_out,
            Ok(GradingEntry::Single(ratio)) => *segments = vec![whole_segment(ratio)],
            Err(problem) => return Some(problem),
        }
        None
    }
}

/// How far the lines below the head of a grading row are moved in, in points.
pub(super) const ROW_INDENT: f32 = 18.0;

/// The field of a direction's cell count, with the expression that gives it.
pub(in crate::app) fn cell_count_field(
    ui: &mut egui::Ui,
    count: &mut u32,
    link: &mut Option<String>,
) {
    let cells = text_src::label(labels::edit_block::CELLS_SUFFIX);
    ui.add(
        NumberField::new(count)
            .link(link)
            .range(1..=mesh_model::MOST_CELLS_ALONG)
            .speed(0.25)
            .suffix(format!(" {cells}")),
    );
}

/// The one segment that is graded like `ratio` alone.
pub(super) fn whole_segment(ratio: f64) -> GradingSegment {
    GradingSegment {
        fraction: 1.0,
        cells: 1.0,
        expansion: ratio,
    }
}

/// The dropdown between one ratio and segments. Either takes over what it can of the other:
/// segments become the ratio of their last to their first of `count` cells.
pub(super) fn grading_mode_combo(
    ui: &mut egui::Ui,
    salt: (&str, usize),
    grading: &mut DirectionGrading,
    count: u32,
) {
    let name = match grading {
        DirectionGrading::Ratio(_) => labels::edit_block::ONE_RATIO,
        DirectionGrading::Segments(_) => labels::edit_block::SEGMENTS,
        DirectionGrading::EdgeByEdge => labels::edit_block::EDGE_BY_EDGE,
    };
    egui::ComboBox::from_id_salt(("grading_mode", salt))
        .selected_text(text_src::label(name))
        .width(96.0)
        .show_ui(ui, |ui| {
            let mut is_chosen = |is_now: bool, name| {
                let item = ui.selectable_label(is_now, text_src::label(name));
                item.clicked() && !is_now
            };
            let is_ratio = matches!(grading, DirectionGrading::Ratio(_));
            if is_chosen(is_ratio, labels::edit_block::ONE_RATIO) {
                let sizes = match &*grading {
                    DirectionGrading::Segments(_) => grading.entry(),
                    _ => None,
                }
                .map_or(Vec::new(), |entry| entry.cell_sizes(1.0, count));
                *grading = DirectionGrading::Ratio(match (sizes.first(), sizes.last()) {
                    (Some(first), Some(last)) if *first > 0.0 => last / first,
                    _ => 1.0,
                });
            }
            let is_segments = matches!(grading, DirectionGrading::Segments(_));
            if is_chosen(is_segments, labels::edit_block::SEGMENTS) {
                let ratio = match &*grading {
                    DirectionGrading::Ratio(ratio) => *ratio,
                    _ => 1.0,
                };
                *grading = DirectionGrading::Segments(vec![whole_segment(ratio)]);
            }
            if matches!(grading, DirectionGrading::EdgeByEdge) {
                let edge_by_edge = text_src::label(labels::edit_block::EDGE_BY_EDGE);
                ui.add_enabled(false, egui::Button::selectable(true, edge_by_edge))
                    .disabled_help(help::edit_block::EDGE_BY_EDGE);
            }
        });
}

/// The table of the segments: the share of the length and of the `count` cells, the ratio,
/// what comes out of it, and a button to remove one of several. `sizes` are those of all cells.
pub(super) fn show_segments(
    ui: &mut egui::Ui,
    salt: (&str, usize),
    segments: &mut Vec<GradingSegment>,
    count: u32,
    sizes: &[f64],
    unit: &str,
) {
    let section_cells = GradingEntry::Multi(segments.clone()).section_cells(count);
    let n_segments = segments.len();
    let mut removed = None;
    egui::Grid::new(("grading_segments", salt))
        .num_columns(5)
        .spacing([6.0, 2.0])
        .show(ui, |ui| {
            for (name, hint) in [
                (labels::edit_block::LENGTH, help::edit_block::SEGMENT_LENGTH),
                (labels::edit_block::CELLS, help::edit_block::SEGMENT_CELLS),
                (labels::edit_block::RATIO, help::edit_block::RATIO),
            ] {
                remark(ui, text_src::label(name)).help(hint);
            }
            ui.label("");
            ui.label("");
            ui.end_row();
            let mut start = 0;
            for (index, segment) in segments.iter_mut().enumerate() {
                for share in [&mut segment.fraction, &mut segment.cells] {
                    let field = NumberField::new(share).range(SHARE_RANGE);
                    ui.add(field.speed(0.005).max_decimals(4));
                }
                ratio_field(ui, &mut segment.expansion);
                let n_cells = section_cells.get(index).copied().unwrap_or(0) as usize;
                show_segment_cells(ui, sizes.get(start..start + n_cells).unwrap_or(&[]), unit);
                start += n_cells;
                if n_segments > 1
                    && ui
                        .small_button("🗑")
                        .help(help::edit_block::SEGMENT_REMOVE)
                        .clicked()
                {
                    removed = Some(index);
                }
                ui.end_row();
            }
        });
    if let Some(index) = removed {
        segments.remove(index);
    }
}

/// How many cells a segment gets and of what `sizes`; a warning if it gets none.
pub(super) fn show_segment_cells(ui: &mut egui::Ui, sizes: &[f64], unit: &str) {
    if sizes.is_empty() {
        let warning = severity_colour(ui.visuals(), Severity::Warning);
        let none = egui::RichText::new(text_src::label(labels::edit_block::NO_CELLS));
        ui.label(none.small().color(warning))
            .help(help::edit_block::SEGMENT_NO_CELLS);
        return;
    }
    let cells = Message::new(report::count::CELLS).with("n", sizes.len());
    let shown = Message::new(status::window::edit_block::SEGMENT_CELLS)
        .with_text("cells", cells)
        .with("sizes", size_range_text(sizes, unit));
    remark(ui, shown.resolve());
}
