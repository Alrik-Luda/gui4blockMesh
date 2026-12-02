//! The Edit block window: the cell count and grading of each
//! direction of one block, and the marks of its directions on the block.
//!
//! A direction is graded with one expansion ratio, in segments (blockMesh's multi-grading
//! `(length share, cell share, ratio)`, with presets that refine one wall or both), or edge
//! by edge (`edgeGrading` with different edges, shown and kept but not edited here). The
//! window shows what blockMesh will make of it: the cells of each segment, the first and
//! last cell size, and the steepest step from one cell to the next. A change carries over
//! to every block that shares an edge with it (`block_changes`), and Apply makes all of it
//! one undo step.

use crate::ui::help::HelpHover;
use glam::DVec3;
use mesh_model::{
    Block, BlockId, BlockMeshModel, GradingEntry, GradingSegment, HEX_EDGE_CORNERS, ModelCommand,
    VertexId,
};

use super::ViewportApp;
use super::tool_dialog::field_text;
use crate::editing::blocks::block_changes;
use crate::editing::edges::edge_changes;
use crate::editing::extrude::{ExtrudedCorner, commands_to_set_depth, current_depth};
use crate::editing::grading::{Walls, wall_layout};
use crate::editing::regions::{region_name_problem, region_names};
use crate::reports::severity_colour;
use crate::selection::{ElementKind, element_key};
use crate::viewport::camera::CameraState;
use crate::viewport::screen_position;
use diagnostics::Severity;
use dialects::openfoam14::{STEEP_GRADING_FACTOR, steepest_step};
use text_src::{HelpMessage, Message, ReportId, help, labels, report, status};

/// The most cells the Edit block window takes in one direction.
const MAX_CELLS: u32 = 100_000;
/// The smallest and largest expansion ratio the Edit block window takes.
const RATIO_RANGE: std::ops::RangeInclusive<f64> = 0.001..=1000.0;
/// The smallest and largest length or cell share of a segment (blockMesh scales the shares
/// of a direction to add up to 1).
const SHARE_RANGE: std::ops::RangeInclusive<f64> = 0.0001..=1_000_000.0;
/// How far along its first edge a direction mark reaches, as a share of the edge.
const DIRECTION_MARK_SHARE: f64 = 0.6;
/// Width of a direction mark, in pixels (its dark halo is twice as wide).
const DIRECTION_MARK_WIDTH_PX: f32 = 2.0;

/// How one direction of the block is graded in the window.
#[derive(Clone, Debug, PartialEq)]
pub(super) enum DirectionGrading {
    /// One expansion ratio along the whole direction, the same on all four edges.
    Ratio(f64),
    /// Segments (multi-grading) as typed, the same on all four edges.
    Segments(Vec<GradingSegment>),
    /// The four edges are graded differently (`edgeGrading`): kept as it is.
    EdgeByEdge,
}

impl DirectionGrading {
    /// How the four edge `entries` of one direction are graded (one entry: one edge).
    pub(super) fn of(entries: &[GradingEntry]) -> Self {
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
    pub(super) fn entry(&self) -> Option<GradingEntry> {
        match self {
            DirectionGrading::Ratio(ratio) => Some(GradingEntry::Single(*ratio)),
            DirectionGrading::Segments(segments) => Some(GradingEntry::Multi(segments.clone())),
            DirectionGrading::EdgeByEdge => None,
        }
    }

    /// The same grading seen from the other end: a ratio inverted, segments in reverse
    /// order with their ratios inverted.
    pub(super) fn reversed(&self) -> Self {
        match self.entry() {
            Some(entry) => DirectionGrading::of(&[entry.reversed()]),
            None => DirectionGrading::EdgeByEdge,
        }
    }

    /// A short text of the grading for the direction marks and the notice: empty for a
    /// ratio of 1.
    pub(super) fn summary(&self) -> String {
        match self {
            DirectionGrading::Ratio(ratio) if (ratio - 1.0).abs() <= 1e-12 => String::new(),
            DirectionGrading::Ratio(ratio) => Message::new(status::window::edit_block::RATIO)
                .with("ratio", size_text(*ratio))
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

/// The Edit block window: the block it edits, and its counts and grading as typed.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct BlockWindow {
    /// The block.
    pub(super) block: BlockId,
    /// The counts in x1, x2 and x3 as edited.
    pub(super) counts: [u32; 3],
    /// The grading of x1, x2 and x3 as edited.
    pub(super) gradings: [DirectionGrading; 3],
    /// The gradings when the window opened: only changed ones are applied (and carried
    /// over), so a direction's own grading survives a change of its count.
    opening_gradings: [DirectionGrading; 3],
    /// The first cell of each direction's wall presets, in the display unit; 0 until the
    /// window first shows it (a tenth of a uniform cell then).
    pub(super) wall_cells: [f64; 3],
    /// The extrusion that made the block, while the window is open on it: its depth can be
    /// typed here.
    pub(super) extrusion: Option<ExtrusionDepth>,
    /// True while the directions are shown edge by edge (the "edge grading" toggle).
    pub(super) is_edge_grading: bool,
    /// The grading of each of the 12 edges as edited (applied only with the toggle on).
    pub(super) edge_gradings: [DirectionGrading; 12],
    /// The edge gradings when the window opened.
    opening_edge_gradings: [DirectionGrading; 12],
    /// The first cell of each edge's wall presets, as `wall_cells`.
    pub(super) edge_wall_cells: [f64; 12],
    /// The region (cell zone) as typed; empty for none.
    pub(super) region: String,
    /// The region when the window opened.
    opening_region: Option<String>,
}

/// An extrusion whose depth the Edit block window offers to change.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct ExtrusionDepth {
    /// The corners of the extruded faces with their copies on the outer faces.
    pub(super) copies: Vec<ExtrudedCorner>,
    /// The depth as typed, in the display unit (the depth as it stands while the field is
    /// not in use, so an undo shows too).
    pub(super) typed: f64,
}

impl BlockWindow {
    /// The window on `block` (with id `id`) as it is.
    pub(super) fn of(id: BlockId, block: &Block) -> Self {
        let entries = block.grading.edge_entries();
        let gradings: [DirectionGrading; 3] = std::array::from_fn(|direction| {
            DirectionGrading::of(&entries[direction * 4..direction * 4 + 4])
        });
        let edge_gradings: [DirectionGrading; 12] =
            std::array::from_fn(|edge| DirectionGrading::of(&entries[edge..=edge]));
        Self {
            block: id,
            counts: block.cells,
            opening_gradings: gradings.clone(),
            is_edge_grading: gradings.contains(&DirectionGrading::EdgeByEdge),
            gradings,
            wall_cells: [0.0; 3],
            extrusion: None,
            opening_edge_gradings: edge_gradings.clone(),
            edge_gradings,
            edge_wall_cells: [0.0; 12],
            region: block.zone.clone().unwrap_or_default(),
            opening_region: block.zone.clone(),
        }
    }

    /// The region as typed: `None` for an empty field.
    fn typed_region(&self) -> Option<String> {
        Some(self.region.trim().to_string()).filter(|r| !r.is_empty())
    }

    /// Switches between directions and edges, carrying what was edited over: a changed
    /// direction becomes its four edges; four edges alike become their direction again.
    pub(super) fn set_edge_grading(&mut self, is_on: bool) {
        if is_on == self.is_edge_grading {
            return;
        }
        self.is_edge_grading = is_on;
        for direction in 0..3 {
            let edges = direction * 4..direction * 4 + 4;
            if is_on {
                if self.gradings[direction] != self.opening_gradings[direction]
                    && self.gradings[direction].entry().is_some()
                {
                    for edge in edges {
                        self.edge_gradings[edge] = self.gradings[direction].clone();
                    }
                }
            } else {
                let entries: Option<Vec<GradingEntry>> =
                    edges.map(|e| self.edge_gradings[e].entry()).collect();
                if let Some(entries) = entries {
                    self.gradings[direction] = DirectionGrading::of(&entries);
                }
            }
        }
    }

    /// The gradings to apply: the changed directions' entries.
    pub(super) fn changed_gradings(&self) -> [Option<GradingEntry>; 3] {
        std::array::from_fn(|d| {
            (self.gradings[d] != self.opening_gradings[d])
                .then(|| self.gradings[d].entry())
                .flatten()
        })
    }
}

/// `value` to four significant digits, without trailing zeros: for cell sizes and ratios.
pub(super) fn size_text(value: f64) -> String {
    if value == 0.0 || !value.is_finite() {
        return format!("{value}");
    }
    let decimals = (3 - value.abs().log10().floor() as i32).max(0) as usize;
    let text = format!("{value:.decimals$}");
    if text.contains('.') {
        text.trim_end_matches('0').trim_end_matches('.').to_string()
    } else {
        text
    }
}

/// The ratio a typed `value` stands for: a negative number is the inverse of its size
/// (-2 gives 0.5), so shrinking cells can be typed as easily as growing ones; the result
/// is kept within the ratio range (0 gives the smallest ratio).
fn ratio_from_input(value: f64) -> f64 {
    let ratio = if value < 0.0 { 1.0 / -value } else { value };
    ratio.clamp(*RATIO_RANGE.start(), *RATIO_RANGE.end())
}

/// A field for an expansion ratio: dragging stays within the ratio range, a typed number
/// goes through [`ratio_from_input`].
fn ratio_field(ui: &mut egui::Ui, ratio: &mut f64) -> egui::Response {
    let mut shown = *ratio;
    let response = ui
        .add(
            egui::DragValue::new(&mut shown)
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
fn size_range_text(sizes: &[f64], unit: &str) -> String {
    match (sizes.first(), sizes.last()) {
        (Some(first), Some(last)) if (first - last).abs() > 1e-9 * first.abs().max(last.abs()) => {
            Message::new(labels::edit_block::SIZE_RANGE)
                .with("first", size_text(*first))
                .with("last", size_text(*last))
                .with("unit", unit)
                .resolve()
        }
        (Some(first), _) => format!("{} {unit}", size_text(*first)),
        _ => text_src::label(labels::edit_block::NO_CELLS).to_string(),
    }
}

/// The cell count shown at the head of a grading row.
pub(super) enum CountField<'a> {
    /// Editable (a direction of Edit block).
    Editable(&'a mut u32),
    /// Shown only (an edge: its count belongs to the direction).
    Shown(u32),
    /// Not shown (an edge row under its direction).
    Hidden(u32),
}

impl CountField<'_> {
    /// The count.
    fn value(&self) -> u32 {
        match self {
            CountField::Editable(count) => **count,
            CountField::Shown(count) | CountField::Hidden(count) => *count,
        }
    }
}

/// A grading row: its head (title, count, one ratio or segments, the ratio), what it gives
/// (length, cell sizes, steepest step), and for segments the segment table with its
/// presets. Shared by the directions and edges of Edit block and by Edit edge. A problem to
/// post as a warning (a preset that does not fit) comes back.
#[allow(clippy::too_many_arguments)]
pub(super) fn grading_ui(
    ui: &mut egui::Ui,
    salt: (&str, usize),
    title: &str,
    mut count: CountField<'_>,
    grading: &mut DirectionGrading,
    wall_cell: &mut f64,
    length: f64,
    unit: &str,
) -> Option<Message<ReportId>> {
    let mut problem = None;
    let warning = severity_colour(ui.visuals(), Severity::Warning);
    ui.horizontal(|ui| {
        ui.label(egui::RichText::new(title).strong());
        match &mut count {
            CountField::Editable(count) => {
                ui.add(
                    egui::DragValue::new(*count)
                        .range(1..=MAX_CELLS)
                        .speed(0.25)
                        .suffix(format!(
                            " {}",
                            text_src::label(labels::edit_block::CELLS_SUFFIX)
                        )),
                );
            }
            CountField::Shown(count) => {
                ui.label(
                    egui::RichText::new(
                        Message::new(report::count::CELLS)
                            .with("n", count)
                            .resolve(),
                    )
                    .weak(),
                )
                .help(help::edit_block::CELLS_BELONG_TO_DIRECTION);
            }
            CountField::Hidden(_) => {}
        }
        let label = match grading {
            DirectionGrading::Ratio(_) => text_src::label(labels::edit_block::ONE_RATIO),
            DirectionGrading::Segments(_) => text_src::label(labels::edit_block::SEGMENTS),
            DirectionGrading::EdgeByEdge => text_src::label(labels::edit_block::EDGE_BY_EDGE),
        };
        let count = count.value();
        egui::ComboBox::from_id_salt(("grading_mode", salt))
            .selected_text(label)
            .width(96.0)
            .show_ui(ui, |ui| {
                let is_ratio = matches!(grading, DirectionGrading::Ratio(_));
                if ui
                    .selectable_label(is_ratio, text_src::label(labels::edit_block::ONE_RATIO))
                    .clicked()
                    && !is_ratio
                {
                    *grading = DirectionGrading::Ratio(match &*grading {
                        DirectionGrading::Segments(segments) => {
                            let sizes =
                                GradingEntry::Multi(segments.clone()).cell_sizes(1.0, count);
                            match (sizes.first(), sizes.last()) {
                                (Some(first), Some(last)) if *first > 0.0 => last / first,
                                _ => 1.0,
                            }
                        }
                        _ => 1.0,
                    });
                }
                let is_segments = matches!(grading, DirectionGrading::Segments(_));
                if ui
                    .selectable_label(is_segments, text_src::label(labels::edit_block::SEGMENTS))
                    .clicked()
                    && !is_segments
                {
                    let ratio = match &*grading {
                        DirectionGrading::Ratio(ratio) => *ratio,
                        _ => 1.0,
                    };
                    *grading = DirectionGrading::Segments(vec![GradingSegment {
                        fraction: 1.0,
                        cells: 1.0,
                        expansion: ratio,
                    }]);
                }
                if matches!(grading, DirectionGrading::EdgeByEdge) {
                    ui.add_enabled(
                        false,
                        egui::Button::selectable(
                            true,
                            text_src::label(labels::edit_block::EDGE_BY_EDGE),
                        ),
                    )
                    .disabled_help(help::edit_block::EDGE_BY_EDGE);
                }
            });
        if let DirectionGrading::Ratio(ratio) = grading {
            ratio_field(ui, ratio);
        }
    });

    let count = count.value();
    let sizes = grading
        .entry()
        .map(|entry| entry.cell_sizes(length, count))
        .unwrap_or_default();
    let length_text = field_text(length);
    let long = Message::new(status::window::edit_block::LONG)
        .with("length", &length_text)
        .with("unit", unit);
    let detail = if matches!(grading, DirectionGrading::Segments(_)) {
        let smallest = sizes.iter().copied().fold(f64::INFINITY, f64::min);
        let largest = sizes.iter().copied().fold(0.0, f64::max);
        if smallest.is_finite() {
            Message::new(status::window::edit_block::LONG_CELLS_FROM)
                .with("length", &length_text)
                .with("unit", unit)
                .with("sizes", size_range_text(&[smallest, largest], unit))
        } else {
            long
        }
    } else if !sizes.is_empty() {
        Message::new(status::window::edit_block::LONG_CELLS)
            .with("length", &length_text)
            .with("unit", unit)
            .with("sizes", size_range_text(&sizes, unit))
    } else {
        long
    };
    let detail = detail.resolve();
    let steepest = steepest_step(&sizes);
    ui.horizontal(|ui| {
        ui.add_space(18.0);
        ui.label(egui::RichText::new(detail).small().weak());
        if steepest > STEEP_GRADING_FACTOR * (1.0 + 1e-9) {
            ui.label(
                egui::RichText::new(
                    Message::new(status::window::edit_block::STEPS_UP_TO)
                        .with("factor", format!("{steepest:.2}"))
                        .resolve(),
                )
                .small()
                .color(warning),
            )
            .help_message(
                &HelpMessage::new(help::edit_block::STEEP_GRADING)
                    .with("factor", STEEP_GRADING_FACTOR),
            );
        }
    });

    let DirectionGrading::Segments(segments) = grading else {
        return problem;
    };
    let section_cells = GradingEntry::Multi(segments.clone()).section_cells(count);
    let mut removed = None;
    ui.horizontal(|ui| {
        ui.add_space(18.0);
        egui::Grid::new(("grading_segments", salt))
            .num_columns(5)
            .spacing([6.0, 2.0])
            .show(ui, |ui| {
                ui.label(
                    egui::RichText::new(text_src::label(labels::edit_block::LENGTH))
                        .small()
                        .weak(),
                )
                .help(help::edit_block::SEGMENT_LENGTH);
                ui.label(
                    egui::RichText::new(text_src::label(labels::edit_block::CELLS))
                        .small()
                        .weak(),
                )
                .help(help::edit_block::SEGMENT_CELLS);
                ui.label(
                    egui::RichText::new(text_src::label(labels::edit_block::RATIO))
                        .small()
                        .weak(),
                )
                .help(help::edit_block::RATIO);
                ui.label("");
                ui.label("");
                ui.end_row();
                let mut start = 0;
                let n_segments = segments.len();
                for (index, segment) in segments.iter_mut().enumerate() {
                    ui.add(
                        egui::DragValue::new(&mut segment.fraction)
                            .range(SHARE_RANGE)
                            .speed(0.005)
                            .max_decimals(4),
                    );
                    ui.add(
                        egui::DragValue::new(&mut segment.cells)
                            .range(SHARE_RANGE)
                            .speed(0.005)
                            .max_decimals(4),
                    );
                    ratio_field(ui, &mut segment.expansion);
                    let n_cells = section_cells.get(index).copied().unwrap_or(0) as usize;
                    let own = sizes.get(start..start + n_cells).unwrap_or(&[]);
                    start += n_cells;
                    if n_cells == 0 {
                        ui.label(
                            egui::RichText::new(text_src::label(labels::edit_block::NO_CELLS))
                                .small()
                                .color(warning),
                        )
                        .help(help::edit_block::SEGMENT_NO_CELLS);
                    } else {
                        ui.label(
                            egui::RichText::new(
                                Message::new(status::window::edit_block::SEGMENT_CELLS)
                                    .with_text(
                                        "cells",
                                        Message::new(report::count::CELLS).with("n", n_cells),
                                    )
                                    .with("sizes", size_range_text(own, unit))
                                    .resolve(),
                            )
                            .small()
                            .weak(),
                        );
                    }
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
    });
    if let Some(index) = removed {
        segments.remove(index);
    }
    let length_per_cell = length / f64::from(count.max(1));
    if *wall_cell <= 0.0 {
        *wall_cell = length_per_cell / 10.0;
    }
    let mut preset = None;
    ui.horizontal(|ui| {
        ui.add_space(18.0);
        if ui
            .small_button(text_src::label(labels::edit_block::SEGMENT))
            .help(help::edit_block::SEGMENT_ADD)
            .clicked()
            && let Some(last) = segments.last().cloned()
        {
            segments.push(last);
        }
        ui.separator();
        ui.label(
            egui::RichText::new(text_src::label(labels::edit_block::REFINE_WITH_FIRST_CELL))
                .small()
                .weak(),
        );
        ui.add(
            egui::DragValue::new(wall_cell)
                .range(0.0..=length)
                .speed(length_per_cell / 200.0)
                .max_decimals(6)
                .suffix(format!(" {unit}")),
        );
        for (text, walls, hint_id) in [
            (
                labels::edit_block::AT_START,
                Walls::Start,
                help::edit_block::PRESET_START,
            ),
            (
                labels::edit_block::AT_BOTH,
                Walls::Both,
                help::edit_block::PRESET_BOTH,
            ),
            (
                labels::edit_block::AT_END,
                Walls::End,
                help::edit_block::PRESET_END,
            ),
        ] {
            if ui
                .small_button(text_src::label(text))
                .help(hint_id)
                .clicked()
            {
                preset = Some(walls);
            }
        }
    });
    if let Some(walls) = preset {
        match wall_layout(length, count, *wall_cell, walls) {
            Ok(GradingEntry::Multi(laid_out)) => *segments = laid_out,
            Ok(GradingEntry::Single(ratio)) => {
                *segments = vec![GradingSegment {
                    fraction: 1.0,
                    cells: 1.0,
                    expansion: ratio,
                }]
            }
            Err(text) => problem = Some(text),
        }
    }
    problem
}

/// Puts `block` as the change of `id` into `changes`, replacing an earlier one.
fn upsert(changes: &mut Vec<(BlockId, Block)>, id: BlockId, block: Block) {
    match changes.iter_mut().find(|(other, _)| *other == id) {
        Some((_, earlier)) => *earlier = block,
        None => changes.push((id, block)),
    }
}

/// Everything the Edit block window changes, carried over to the blocks sharing edges: the
/// counts and the changed direction gradings (`block_changes`), else the changed edges one by
/// one (`edge_changes`, with the toggle on), and the region of its one block. An error when
/// linked directions disagree or the region name is not one word.
pub(super) fn window_changes(
    model: &BlockMeshModel,
    window: &BlockWindow,
) -> Result<Vec<(BlockId, Block)>, Message<ReportId>> {
    let gradings = if window.is_edge_grading {
        [None, None, None]
    } else {
        window.changed_gradings()
    };
    let mut changes = block_changes(model, window.block, window.counts, &gradings)?;
    let mut scratch = model.clone();
    for (id, block) in &changes {
        ModelCommand::set_block(*id, block.clone())
            .apply(&mut scratch)
            .map_err(|error| error.message())?;
    }
    if window.is_edge_grading {
        for (edge, [a, b]) in HEX_EDGE_CORNERS.iter().enumerate() {
            if window.edge_gradings[edge] == window.opening_edge_gradings[edge] {
                continue;
            }
            let (Some(entry), Some(block)) = (
                window.edge_gradings[edge].entry(),
                scratch.block(window.block).cloned(),
            ) else {
                continue;
            };
            let (start, end) = (block.vertices[*a], block.vertices[*b]);
            if start == end {
                continue;
            }
            for (id, changed) in edge_changes(&scratch, start, end, &entry) {
                ModelCommand::set_block(id, changed.clone())
                    .apply(&mut scratch)
                    .map_err(|error| error.message())?;
                upsert(&mut changes, id, changed);
            }
        }
    }
    let region = window.typed_region();
    if region != window.opening_region {
        if let Some(problem) = region.as_deref().and_then(region_name_problem) {
            return Err(problem);
        }
        if let Some(block) = scratch.block(window.block) {
            let mut changed = block.clone();
            changed.zone = region;
            upsert(&mut changes, window.block, changed);
        }
    }
    changes.retain(|(id, block)| model.block(*id) != Some(block));
    Ok(changes)
}

impl ViewportApp {
    /// Moves the outer faces of the extrusion the Edit block window shows to `depth`
    /// (metres) as one undoable step ("Extrude depth").
    pub(super) fn set_extrusion_depth(&mut self, depth: f64) {
        let (Some(window), Some(document)) = (&self.block_window, &self.document) else {
            return;
        };
        let Some(extrusion) = window.extrusion.clone() else {
            return;
        };
        let commands = commands_to_set_depth(&document.model, &extrusion.copies, depth);
        if commands.is_empty() {
            self.notices.post(
                Severity::Note,
                Message::new(report::blocks::EXTRUSION_CHANGED),
            );
            if let Some(window) = &mut self.block_window {
                window.extrusion = None;
            }
            return;
        }
        self.apply_edit(Message::new(status::step::EXTRUDE_DEPTH), commands);
    }

    /// Opens the Edit block window on the block with exactly these `vertices`.
    pub(super) fn open_block_window_on(&mut self, vertices: [VertexId; 8]) {
        let Some(document) = &self.document else {
            return;
        };
        if let Some((id, block)) = document
            .model
            .iter_blocks()
            .find(|(_, block)| block.vertices == vertices)
        {
            self.block_window = Some(BlockWindow::of(id, block));
            self.edge_window = None;
            self.face_window = None;
        }
    }

    /// Create > Edit block…: opens the Edit block window on the one block selected (picked,
    /// or else implied by its selected corners); a note if there is not exactly one.
    pub(super) fn open_block_window(&mut self) {
        let Some(document) = &self.document else {
            return;
        };
        let picked: Vec<Vec<VertexId>> = self
            .selection
            .explicit(ElementKind::Block)
            .iter()
            .cloned()
            .collect();
        let candidates = if picked.is_empty() {
            self.scene
                .elements_of(ElementKind::Block)
                .into_iter()
                .filter(|key| self.selection.contains_all(key))
                .collect()
        } else {
            picked
        };
        let [key] = candidates.as_slice() else {
            self.notices.post(
                Severity::Note,
                Message::new(report::blocks::SELECT_ONE_BLOCK).with_text(
                    "blocks",
                    Message::new(report::count::BLOCKS_ARE).with("n", candidates.len()),
                ),
            );
            return;
        };
        if let Some((id, block)) = document
            .model
            .iter_blocks()
            .find(|(_, block)| element_key(&block.vertices) == *key)
        {
            self.block_window = Some(BlockWindow::of(id, block));
            self.edge_window = None;
            self.face_window = None;
        }
    }

    /// The length of each of the 12 edges of `block`, in the display unit (0 for a
    /// collapsed one).
    pub(super) fn edge_lengths(&self, block: &Block) -> [f64; 12] {
        let factor = self.metres_per_unit();
        let Some(document) = &self.document else {
            return [0.0; 12];
        };
        let model = &document.model;
        std::array::from_fn(|edge| {
            let [a, b] = HEX_EDGE_CORNERS[edge];
            match (
                model.vertex(block.vertices[a]),
                model.vertex(block.vertices[b]),
            ) {
                (Some(p), Some(q)) => p.world_position.distance(q.world_position) / factor,
                _ => 0.0,
            }
        })
    }

    /// The mean length of each direction of `block`, in the display unit (collapsed edges
    /// left out).
    fn direction_lengths(&self, block: &Block) -> [f64; 3] {
        let edges = self.edge_lengths(block);
        std::array::from_fn(|direction| {
            let lengths: Vec<f64> = edges[direction * 4..direction * 4 + 4]
                .iter()
                .copied()
                .filter(|length| *length > 0.0)
                .collect();
            lengths.iter().sum::<f64>() / lengths.len().max(1) as f64
        })
    }

    /// The Edit block window: the extrusion depth (right after an extrusion), the region,
    /// the edge grading toggle, each direction (see `grading_ui`) or with the toggle on each
    /// direction's count and its four edges, how many neighbouring blocks follow a change,
    /// Apply and Cancel. Closes by itself when its block is gone (an undo).
    pub(super) fn show_block_window(&mut self, ctx: &egui::Context) {
        let unit = self.unit_label();
        let factor = self.metres_per_unit();
        let Some(block_id) = self.block_window.as_ref().map(|window| window.block) else {
            return;
        };
        let Some(block) = self
            .document
            .as_ref()
            .and_then(|document| document.model.block(block_id))
            .cloned()
        else {
            self.block_window = None;
            return;
        };
        let lengths = self.direction_lengths(&block);
        let edge_lengths = self.edge_lengths(&block);
        let region_choices = self
            .document
            .as_ref()
            .map_or_else(Vec::new, |d| region_names(&d.model));
        let Some(window) = &mut self.block_window else {
            return;
        };
        let model = &self.document.as_ref().expect("checked above").model;
        let preview = window_changes(model, window);
        let mut problems = Vec::new();
        let mut depth_commit = None;
        let standing_depth = window
            .extrusion
            .as_ref()
            .and_then(|extrusion| current_depth(model, &extrusion.copies));
        if standing_depth.is_none() {
            window.extrusion = None;
        }
        let mut is_open = true;
        let mut is_applied = false;
        let mut is_cancelled = false;
        egui::Window::new(text_src::label(labels::edit_block::EDIT_BLOCK))
            .id(egui::Id::new("edit_block_window"))
            .open(&mut is_open)
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::RIGHT_BOTTOM, egui::vec2(-16.0, -16.0))
            .show(ctx, |ui| {
                crate::ui::help::window_area(ui, text_src::help::edit_block::WINDOW);
                if let Some(extrusion) = &mut window.extrusion {
                    ui.horizontal(|ui| {
                        ui.label(
                            egui::RichText::new(text_src::label(labels::edit_block::DEPTH))
                                .strong(),
                        )
                        .help(help::edit_block::DEPTH);
                        let depth = standing_depth.unwrap_or(0.0);
                        let field = ui.add(
                            egui::DragValue::new(&mut extrusion.typed)
                                .range(1e-9..=1e9)
                                .speed(depth / factor / 100.0)
                                .max_decimals(6)
                                .suffix(format!(" {unit}")),
                        );
                        let is_done = field.drag_stopped() || field.lost_focus();
                        if is_done && (extrusion.typed * factor - depth).abs() > 1e-12 * depth {
                            depth_commit = Some(extrusion.typed * factor);
                        } else if !field.has_focus() && !field.dragged() {
                            extrusion.typed = depth / factor;
                        }
                    });
                    ui.add_space(4.0);
                }
                ui.horizontal(|ui| {
                    ui.label(
                        egui::RichText::new(text_src::label(labels::edit_block::REGION)).strong(),
                    )
                    .help(help::edit_block::REGION);
                    ui.add(
                        egui::TextEdit::singleline(&mut window.region)
                            .desired_width(120.0)
                            .hint_text(text_src::label(labels::common::NONE_2)),
                    );
                    egui::ComboBox::from_id_salt("edit_block_region_pick")
                        .selected_text("")
                        .width(18.0)
                        .show_ui(ui, |ui| {
                            if ui
                                .selectable_label(
                                    window.region.is_empty(),
                                    text_src::label(labels::common::NONE_2),
                                )
                                .clicked()
                            {
                                window.region.clear();
                            }
                            for name in &region_choices {
                                if ui
                                    .selectable_label(window.region.trim() == name, name)
                                    .clicked()
                                {
                                    window.region = name.clone();
                                }
                            }
                        })
                        .response
                        .help(help::edit_block::REGION_PICK);
                    let mut is_edges = window.is_edge_grading;
                    if ui
                        .checkbox(
                            &mut is_edges,
                            text_src::label(labels::edit_block::EDGE_GRADING),
                        )
                        .help(help::edit_block::EDGE_GRADING)
                        .changed()
                    {
                        window.set_edge_grading(is_edges);
                    }
                });
                ui.add_space(4.0);
                let max_height = ctx.content_rect().height() * 0.6;
                egui::ScrollArea::vertical()
                    .max_height(max_height)
                    .auto_shrink([true, true])
                    .show(ui, |ui| {
                        for (direction, length) in lengths.into_iter().enumerate() {
                            let title = format!("x{}", direction + 1);
                            if window.is_edge_grading {
                                ui.horizontal(|ui| {
                                    ui.label(egui::RichText::new(&title).strong());
                                    ui.add(
                                        egui::DragValue::new(&mut window.counts[direction])
                                            .range(1..=MAX_CELLS)
                                            .speed(0.25)
                                            .suffix(format!(
                                                " {}",
                                                text_src::label(labels::edit_block::CELLS_SUFFIX)
                                            )),
                                    );
                                });
                                for edge in direction * 4..direction * 4 + 4 {
                                    let [a, b] = HEX_EDGE_CORNERS[edge];
                                    if block.vertices[a] == block.vertices[b] {
                                        continue;
                                    }
                                    ui.horizontal(|ui| {
                                        ui.add_space(14.0);
                                        ui.vertical(|ui| {
                                            problems.extend(grading_ui(
                                                ui,
                                                ("edit_block_edge", edge),
                                                &Message::new(labels::edit_block::EDGE_FROM_TO)
                                                    .with("first", a)
                                                    .with("last", b)
                                                    .resolve(),
                                                CountField::Hidden(window.counts[direction]),
                                                &mut window.edge_gradings[edge],
                                                &mut window.edge_wall_cells[edge],
                                                edge_lengths[edge],
                                                &unit,
                                            ));
                                        });
                                    });
                                }
                            } else {
                                problems.extend(grading_ui(
                                    ui,
                                    ("edit_block_direction", direction),
                                    &title,
                                    CountField::Editable(&mut window.counts[direction]),
                                    &mut window.gradings[direction],
                                    &mut window.wall_cells[direction],
                                    length,
                                    &unit,
                                ));
                            }
                            ui.add_space(4.0);
                        }
                    });
                match &preview {
                    Ok(changes) => {
                        let n_others = changes.iter().filter(|(id, _)| *id != block_id).count();
                        if n_others > 0 {
                            ui.label(
                                egui::RichText::new(
                                    Message::new(status::window::edit_block::OTHERS_FOLLOW)
                                        .with("n", n_others)
                                        .resolve(),
                                )
                                .small()
                                .weak(),
                            );
                        }
                    }
                    Err(problem) => {
                        let colour = severity_colour(ui.visuals(), Severity::Warning);
                        ui.label(egui::RichText::new(problem.resolve()).small().color(colour));
                    }
                }
                ui.horizontal(|ui| {
                    is_applied = ui.button(text_src::label(labels::common::APPLY)).clicked();
                    is_cancelled = ui.button(text_src::label(labels::common::CANCEL)).clicked();
                });
            });
        for problem in problems {
            self.notices.post(Severity::Warning, problem);
        }
        if let Some(depth) = depth_commit {
            self.set_extrusion_depth(depth);
        }
        if !is_open || is_cancelled {
            self.block_window = None;
            return;
        }
        if is_applied {
            self.apply_block_window();
        }
    }

    /// Sets the counts and changed gradings of the Edit block window, carried over to the
    /// blocks sharing edges, as one undo step; the window closes. A conflict leaves it open
    /// with a warning.
    pub(super) fn apply_block_window(&mut self) {
        let (Some(window), Some(document)) = (self.block_window.clone(), &self.document) else {
            return;
        };
        let changed: [bool; 3] = if window.is_edge_grading {
            std::array::from_fn(|d| {
                (d * 4..d * 4 + 4)
                    .any(|e| window.edge_gradings[e] != window.opening_edge_gradings[e])
            })
        } else {
            window.changed_gradings().map(|g| g.is_some())
        };
        let changes = match window_changes(&document.model, &window) {
            Ok(changes) => changes,
            Err(problem) => {
                self.notices.post(Severity::Warning, problem);
                return;
            }
        };
        if changes.is_empty() {
            self.block_window = None;
            return;
        }
        let n_others = changes.iter().filter(|(id, _)| *id != window.block).count();
        let commands: Vec<ModelCommand> = changes
            .into_iter()
            .map(|(id, block)| ModelCommand::set_block(id, block))
            .collect();
        if self.apply_edit(Message::new(status::step::EDIT_BLOCK), commands) {
            self.block_window = None;
            let [x1, x2, x3] = window.counts;
            let mut graded: Vec<Message<ReportId>> = (0..3)
                .filter(|d| changed[*d])
                .map(|d| {
                    let summary = window.gradings[d].summary();
                    let item = if window.is_edge_grading {
                        Message::new(report::blocks::DIRECTION_EDGE_BY_EDGE)
                    } else if summary.is_empty() {
                        Message::new(report::blocks::DIRECTION_UNIFORM)
                    } else {
                        Message::new(report::blocks::DIRECTION_GRADED).with("grading", summary)
                    };
                    item.with("direction", d + 1)
                })
                .collect();
            let region = window.typed_region();
            if region != window.opening_region {
                let item = match region {
                    Some(name) => Message::new(report::common::REGION_NAMED).with("name", name),
                    None => Message::new(report::common::NO_REGION),
                };
                graded.push(item);
            }
            let message_id = match (graded.is_empty(), n_others > 0) {
                (true, false) => report::blocks::BLOCK_SET,
                (false, false) => report::blocks::BLOCK_SET_GRADED,
                (true, true) => report::blocks::BLOCK_SET_OTHERS,
                (false, true) => report::blocks::BLOCK_SET_GRADED_OTHERS,
            };
            let mut message = Message::new(message_id)
                .with("x1", x1)
                .with("x2", x2)
                .with("x3", x3);
            if !graded.is_empty() {
                message = message.with_text(
                    "grading",
                    text_src::joined(graded, report::common::LIST_COMMA).expect("not empty"),
                );
            }
            if n_others > 0 {
                message = message.with_text(
                    "blocks",
                    Message::new(report::count::BLOCKS).with("n", n_others),
                );
            }
            self.notices.post(Severity::Note, message);
        }
    }

    /// Draws the directions the Edit block window edits (x1, x2, x3 along the first edge of
    /// each) or the Edit face window edits (its two directions along edges on the face),
    /// each labelled with its count and, unless uniform, its grading.
    pub(super) fn draw_block_directions(
        &self,
        painter: &egui::Painter,
        camera: &CameraState,
        rect: egui::Rect,
        ink: egui::Color32,
    ) {
        let Some(document) = &self.document else {
            return;
        };
        let label = |direction: usize, count: u32, grading: &DirectionGrading| {
            let summary = grading.summary();
            if summary.is_empty() {
                format!("x{} · {count}", direction + 1)
            } else {
                format!("x{} · {count} · {summary}", direction + 1)
            }
        };
        if let Some(window) = &self.block_window
            && let Some(block) = document.model.block(window.block)
        {
            let marks: Vec<(usize, String)> = (0..3)
                .filter_map(|direction| {
                    let edge = (direction * 4..direction * 4 + 4).find(|e| {
                        let [a, b] = HEX_EDGE_CORNERS[*e];
                        block.vertices[a] != block.vertices[b]
                    })?;
                    Some((
                        edge,
                        label(
                            direction,
                            window.counts[direction],
                            &window.gradings[direction],
                        ),
                    ))
                })
                .collect();
            self.draw_direction_marks(painter, camera, rect, ink, window.block, &marks);
        }
        if let Some(window) = &self.face_window
            && let Some(side) = &window.side
        {
            let marks: Vec<(usize, String)> = (0..2)
                .map(|k| {
                    (
                        side.edges[k],
                        label(side.directions[k], window.counts[k], &window.gradings[k]),
                    )
                })
                .collect();
            self.draw_direction_marks(painter, camera, rect, ink, side.block, &marks);
        }
    }

    /// Draws `marks` on block `block_id`: for each, an arrow along that edge of the block
    /// from its start, labelled with the text.
    pub(super) fn draw_direction_marks(
        &self,
        painter: &egui::Painter,
        camera: &CameraState,
        rect: egui::Rect,
        ink: egui::Color32,
        block_id: BlockId,
        marks: &[(usize, String)],
    ) {
        let Some(document) = &self.document else {
            return;
        };
        let Some(block) = document.model.block(block_id) else {
            return;
        };
        let position = |corner: usize| {
            document
                .model
                .vertex(block.vertices[corner])
                .map(|v| v.world_position)
        };
        let screen = |at: DVec3| screen_position(camera, rect, at);
        let halo = egui::Color32::from_black_alpha(160);
        let scale = self.gizmo_scale();
        for (edge, text) in marks {
            let [a, b] = HEX_EDGE_CORNERS[*edge];
            let (Some(from), Some(to)) = (position(a), position(b)) else {
                continue;
            };
            let tip = from + (to - from) * DIRECTION_MARK_SHARE;
            let (Some(start), Some(end)) = (screen(from), screen(tip)) else {
                continue;
            };
            if start.distance(end) < 2.0 {
                continue;
            }
            let along = (end - start).normalized();
            let across = egui::vec2(-along.y, along.x);
            let head = [
                end - (along * 9.0 - across * 5.0) * scale,
                end,
                end - (along * 9.0 + across * 5.0) * scale,
            ];
            for (width, colour) in [
                (DIRECTION_MARK_WIDTH_PX * 2.5 * scale, halo),
                (DIRECTION_MARK_WIDTH_PX * scale, ink),
            ] {
                let stroke = egui::Stroke::new(width, colour);
                painter.line_segment([start, end], stroke);
                painter.line(head.to_vec(), stroke);
            }
            let galley =
                painter.layout_no_wrap(text.clone(), egui::FontId::proportional(12.0 * scale), ink);
            let at =
                end + along * 8.0 * scale - galley.size() / 2.0 + along * galley.size().x / 2.0;
            let place = egui::Rect::from_min_size(at, galley.size()).expand(3.0);
            painter.rect_filled(place, 3.0, halo);
            painter.galley(at, galley, ink);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sizes_show_four_significant_digits() {
        assert_eq!(size_text(0.5433413), "0.5433");
        assert_eq!(size_text(1.630023), "1.63");
        assert_eq!(size_text(1.0), "1");
        assert_eq!(size_text(12345.6), "12346");
        assert_eq!(size_range_text(&[1.0, 1.0], "mm"), "1 mm");
        assert_eq!(size_range_text(&[0.5, 2.0], "mm"), "0.5 to 2 mm");
    }

    #[test]
    fn a_negative_ratio_is_taken_as_the_inverse() {
        assert_eq!(ratio_from_input(-2.0), 0.5);
        assert_eq!(ratio_from_input(-0.25), 4.0);
        assert_eq!(ratio_from_input(3.0), 3.0);
        assert_eq!(ratio_from_input(0.0), 0.001);
        assert_eq!(ratio_from_input(-1e9), 0.001);
        assert_eq!(ratio_from_input(5000.0), 1000.0);
    }

    #[test]
    fn a_direction_is_one_ratio_segments_or_edge_by_edge() {
        let single = GradingEntry::Single(2.0);
        assert_eq!(
            DirectionGrading::of(&[
                single.clone(),
                single.clone(),
                single.clone(),
                single.clone()
            ]),
            DirectionGrading::Ratio(2.0)
        );
        let walls = GradingEntry::Multi(vec![GradingSegment {
            fraction: 1.0,
            cells: 1.0,
            expansion: 3.0,
        }]);
        assert!(matches!(
            DirectionGrading::of(&[walls.clone(), walls.clone(), walls.clone(), walls]),
            DirectionGrading::Segments(_)
        ));
        let mixed = [
            single.clone(),
            single.clone(),
            single,
            GradingEntry::Single(1.0),
        ];
        assert_eq!(DirectionGrading::of(&mixed), DirectionGrading::EdgeByEdge);
        assert_eq!(DirectionGrading::EdgeByEdge.entry(), None);
    }
}
