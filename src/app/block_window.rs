//! The block editor: the cell count and grading of each
//! direction of one block, and the marks of its directions on the block.
//!
//! A direction is graded with one expansion ratio, in segments (blockMesh's multi-grading
//! `(length share, cell share, ratio)`, with presets that refine one wall or both), or edge
//! by edge (`edgeGrading` with different edges, shown and kept but not edited here). The
//! window shows what blockMesh will make of it: the cells of each segment, the first and
//! last cell size, and the steepest step from one cell to the next. A change carries over
//! to every block that shares an edge with it (`block_changes`), and Apply makes all of it
//! one undo step.

mod grading_fields;

use std::collections::BTreeMap;

use crate::editing::variables::{cell_links, command_to_link_cells};
use crate::ui::help::HelpHover;
use crate::ui::widgets::remark;
use glam::DVec3;
use mesh_model::{
    Block, BlockId, BlockMeshModel, GradingEntry, HEX_EDGE_CORNERS, ModelCommand, VertexId,
};

pub(super) use self::grading_fields::{
    CountField, DirectionGrading, GradingFields, cell_count_field,
};
use super::ViewportApp;
use crate::editing::blocks::block_changes;
use crate::editing::edges::edge_changes;
use crate::editing::steps::StepValue;
use crate::reports::severity_colour;
use crate::selection::{ElementKind, element_key};
use crate::viewport::camera::CameraState;
use crate::viewport::screen_position;
use diagnostics::Severity;
use text_src::{Message, ReportId, help, labels, report, status};

/// The smallest and largest expansion ratio the block editor takes.
const RATIO_RANGE: std::ops::RangeInclusive<f64> = 0.001..=1000.0;
/// The smallest and largest length or cell share of a segment (blockMesh scales the shares
/// of a direction to add up to 1).
const SHARE_RANGE: std::ops::RangeInclusive<f64> = 0.0001..=1_000_000.0;
/// How far along its first edge a direction mark reaches, as a share of the edge.
const DIRECTION_MARK_SHARE: f64 = 0.6;
/// Width of a direction mark, in pixels (its dark halo is twice as wide).
const DIRECTION_MARK_WIDTH_PX: f32 = 2.0;

/// The block editor: the block it edits, and its counts and grading as typed.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct BlockWindow {
    /// The block.
    pub(super) block: BlockId,
    /// The counts in x1, x2 and x3 as edited.
    pub(super) counts: [u32; 3],
    /// The counts when the editor opened.
    opening_counts: [u32; 3],
    /// The expressions of variables that give the counts, as edited.
    pub(super) links: [Option<String>; 3],
    /// Those when the editor opened.
    pub(super) opening_links: [Option<String>; 3],
    /// The grading of x1, x2 and x3 as edited.
    pub(super) gradings: [DirectionGrading; 3],
    /// The gradings when the window opened: only changed ones are applied (and carried
    /// over), so a direction's own grading survives a change of its count.
    opening_gradings: [DirectionGrading; 3],
    /// The first cell of each direction's wall presets, in the display unit; 0 until the
    /// window first shows it (a tenth of a uniform cell then).
    pub(super) wall_cells: [f64; 3],
    /// True while the directions are shown edge by edge (the "edge grading" toggle).
    pub(super) is_edge_grading: bool,
    /// The grading of each of the 12 edges as edited (applied only with the toggle on).
    pub(super) edge_gradings: [DirectionGrading; 12],
    /// The edge gradings when the window opened.
    opening_edge_gradings: [DirectionGrading; 12],
    /// The first cell of each edge's wall presets, as `wall_cells`.
    pub(super) edge_wall_cells: [f64; 12],
}

impl BlockWindow {
    /// The window on `block` (with id `id`) of `model` as it is.
    pub(super) fn of(model: &BlockMeshModel, id: BlockId, block: &Block) -> Self {
        let links = cell_links(model, id);
        let entries = block.grading.edge_entries();
        let gradings: [DirectionGrading; 3] = std::array::from_fn(|direction| {
            DirectionGrading::of(&entries[direction * 4..direction * 4 + 4])
        });
        let edge_gradings: [DirectionGrading; 12] =
            std::array::from_fn(|edge| DirectionGrading::of(&entries[edge..=edge]));
        Self {
            block: id,
            counts: block.cells,
            opening_counts: block.cells,
            opening_links: links.clone(),
            links,
            opening_gradings: gradings.clone(),
            is_edge_grading: gradings.contains(&DirectionGrading::EdgeByEdge),
            gradings,
            wall_cells: [0.0; 3],
            opening_edge_gradings: edge_gradings.clone(),
            edge_gradings,
            edge_wall_cells: [0.0; 12],
        }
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

    /// True while nothing is edited: counts and gradings as the editor opened with them. The preset fields and the edge grading toggle do not count.
    pub(super) fn is_untouched(&self) -> bool {
        self.counts == self.opening_counts
            && self.links == self.opening_links
            && self.gradings == self.opening_gradings
            && self.edge_gradings == self.opening_edge_gradings
    }

    /// Takes over from `old`, the editor on the same block before it was filled from the
    /// model again, what is typed outside the edits: the preset fields and the edge grading
    /// toggle.
    pub(super) fn keep_typing_of(&mut self, old: &Self) {
        self.wall_cells = old.wall_cells;
        self.edge_wall_cells = old.edge_wall_cells;
        self.set_edge_grading(old.is_edge_grading);
    }

    /// The count of direction `d` with its expression, if it was changed.
    pub(super) fn changed_count(&self, d: usize) -> Option<StepValue> {
        changed_count(
            (self.counts[d], &self.links[d]),
            (self.opening_counts[d], &self.opening_links[d]),
        )
    }

    /// The entries of the edges graded otherwise than the window opened with.
    pub(super) fn changed_edges(&self) -> BTreeMap<usize, GradingEntry> {
        (0..12)
            .filter(|edge| self.edge_gradings[*edge] != self.opening_edge_gradings[*edge])
            .filter_map(|edge| Some((edge, self.edge_gradings[edge].entry()?)))
            .collect()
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

/// The count `now` with its expression, as a step keeps it, if it is not as `opening`.
pub(super) fn changed_count(
    now: (u32, &Option<String>),
    opening: (u32, &Option<String>),
) -> Option<StepValue> {
    (now != opening).then(|| StepValue {
        value: f64::from(now.0),
        expression: now.1.clone(),
    })
}

/// The count of one direction of `block` and the grading of each of its four edges, which
/// are `lengths` long; the problems to post.
fn show_edges_of_direction(
    ui: &mut egui::Ui,
    window: &mut BlockWindow,
    block: &Block,
    direction: usize,
    lengths: &[f64],
    unit: &str,
) -> Vec<Message<ReportId>> {
    ui.horizontal(|ui| {
        ui.label(egui::RichText::new(format!("x{}", direction + 1)).strong());
        let link = &mut window.links[direction];
        cell_count_field(ui, &mut window.counts[direction], link);
    });
    let mut problems = Vec::new();
    for (edge, length) in (direction * 4..).zip(lengths) {
        let [a, b] = HEX_EDGE_CORNERS[edge];
        if block.vertices[a] == block.vertices[b] {
            continue;
        }
        let title = Message::new(labels::edit_block::EDGE_FROM_TO)
            .with("first", a)
            .with("last", b);
        let row = GradingFields {
            salt: ("edit_block_edge", edge),
            title: &title.resolve(),
            count: CountField::Hidden(window.counts[direction]),
            grading: &mut window.edge_gradings[edge],
            wall_cell: &mut window.edge_wall_cells[edge],
            length: *length,
            unit,
        };
        ui.horizontal(|ui| {
            ui.add_space(14.0);
            ui.vertical(|ui| problems.extend(row.show(ui)));
        });
    }
    problems
}

/// Puts `block` as the change of `id` into `changes`, replacing an earlier one.
fn upsert(changes: &mut Vec<(BlockId, Block)>, id: BlockId, block: Block) {
    match changes.iter_mut().find(|(other, _)| *other == id) {
        Some((_, earlier)) => *earlier = block,
        None => changes.push((id, block)),
    }
}

/// Everything the block editor changes, carried over to the blocks sharing edges: the
/// counts and the changed direction gradings (`block_changes`), else the changed edges one by
/// one (`edge_changes`, with the toggle on). An error when linked directions disagree.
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
    changes.retain(|(id, block)| model.block(*id) != Some(block));
    Ok(changes)
}

impl ViewportApp {
    /// Opens the block editor on the block with exactly these `vertices`.
    pub(super) fn open_block_window_on(&mut self, vertices: [VertexId; 8]) {
        let Some(document) = &self.document else {
            return;
        };
        if let Some((id, block)) = document
            .model
            .iter_blocks()
            .find(|(_, block)| block.vertices == vertices)
        {
            self.windows.block = Some(BlockWindow::of(&document.model, id, block));
            self.windows.edge = None;
            self.windows.face = None;
        }
    }

    /// Create > Edit block…: opens the block editor on the one block selected (picked,
    /// or else implied by its selected corners); a note if there is not exactly one.
    pub(super) fn open_block_window(&mut self) {
        let Some(document) = &self.document else {
            return;
        };
        let picked: Vec<Vec<VertexId>> = self
            .pick
            .selection
            .explicit(ElementKind::Block)
            .iter()
            .cloned()
            .collect();
        let candidates = if picked.is_empty() {
            self.scene
                .elements_of(ElementKind::Block)
                .into_iter()
                .filter(|key| self.pick.selection.contains_all(key))
                .collect()
        } else {
            picked
        };
        let [key] = candidates.as_slice() else {
            self.messages.notices.post(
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
            self.windows.block = Some(BlockWindow::of(&document.model, id, block));
            self.windows.edge = None;
            self.windows.face = None;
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

    /// The block editor in the Element section: the edge grading toggle, each direction (see `grading_ui`) or with the
    /// toggle on each direction's count and its four edges, how many neighbouring blocks
    /// follow a change, and Apply and Cancel while something is pending. Closes by itself
    /// when its block is gone (an undo).
    pub(super) fn show_block_editor(&mut self, ui: &mut egui::Ui) {
        let is_pending = self.section.is_pending;
        let unit = self.unit_label();
        let Some(block_id) = self.windows.block.as_ref().map(|window| window.block) else {
            return;
        };
        let Some(block) = self
            .document
            .as_ref()
            .and_then(|document| document.model.block(block_id))
            .cloned()
        else {
            self.windows.block = None;
            return;
        };
        let lengths = self.direction_lengths(&block);
        let edge_lengths = self.edge_lengths(&block);
        let Some(window) = &mut self.windows.block else {
            return;
        };
        let shows_preview = &mut self.preview.is_wanted;
        let model = &self.document.as_ref().expect("checked above").model;
        let preview = window_changes(model, window);
        let mut problems = Vec::new();
        let mut is_applied = false;
        let mut is_cancelled = false;
        ui.push_id("edit_block_window", |ui| {
            crate::ui::help::window_area(ui, text_src::help::edit_block::WINDOW);
            ui.horizontal(|ui| {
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
            // The side panel scrolls, so the directions take the height they need.
            for (direction, length) in lengths.into_iter().enumerate() {
                if window.is_edge_grading {
                    let edges = &edge_lengths[direction * 4..direction * 4 + 4];
                    problems.extend(show_edges_of_direction(
                        ui, window, &block, direction, edges, &unit,
                    ));
                } else {
                    let row = GradingFields {
                        salt: ("edit_block_direction", direction),
                        title: &format!("x{}", direction + 1),
                        count: CountField::Editable(
                            &mut window.counts[direction],
                            &mut window.links[direction],
                        ),
                        grading: &mut window.gradings[direction],
                        wall_cell: &mut window.wall_cells[direction],
                        length,
                        unit: &unit,
                    };
                    problems.extend(row.show(ui));
                }
                ui.add_space(4.0);
            }
            match &preview {
                Ok(changes) => {
                    let n_others = changes.iter().filter(|(id, _)| *id != block_id).count();
                    if n_others > 0 {
                        let follow = status::window::edit_block::OTHERS_FOLLOW;
                        remark(ui, Message::new(follow).with("n", n_others).resolve());
                    }
                }
                Err(problem) => {
                    let colour = severity_colour(ui.visuals(), Severity::Warning);
                    ui.label(egui::RichText::new(problem.resolve()).small().color(colour));
                }
            }
            ui.checkbox(
                shows_preview,
                text_src::label(labels::edit_block::PREVIEW_IN_THE_VIEW),
            )
            .help(text_src::help::edit_block::PREVIEW);
            if is_pending {
                (is_applied, is_cancelled) = super::element_section::pending_bar(ui);
            }
        });
        for problem in problems {
            self.messages.notices.post(Severity::Warning, problem);
        }
        if is_cancelled {
            self.windows.block = None;
            return;
        }
        if is_applied {
            self.apply_block_window();
        }
    }

    /// Sets the counts and changed gradings of the block editor, carried over to the
    /// blocks sharing edges, as one undo step; the window closes. A conflict leaves it open
    /// with a warning.
    pub(super) fn apply_block_window(&mut self) {
        let (Some(window), Some(document)) = (self.windows.block.clone(), &self.document) else {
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
                self.messages.notices.post(Severity::Warning, problem);
                return;
            }
        };
        let link =
            command_to_link_cells(&document.model, window.block, &window.links, window.counts);
        if changes.is_empty() && link.is_none() {
            self.windows.block = None;
            return;
        }
        let n_others = changes.iter().filter(|(id, _)| *id != window.block).count();
        let is_done = self.take_block_window(&window);
        if is_done {
            self.windows.block = None;
            let [x1, x2, x3] = window.counts;
            let graded: Vec<Message<ReportId>> = (0..3)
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
            self.messages.notices.post(Severity::Note, message);
        }
    }

    /// Draws the directions the block editor edits (x1, x2, x3 along the first edge of
    /// each) or the face editor edits (its two directions along edges on the face),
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
        if let Some(window) = &self.windows.block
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
        if let Some(window) = &self.windows.face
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
    use crate::app::block_window::grading_fields::ratio_from_input;
    use crate::app::block_window::grading_fields::size_range_text;
    use mesh_model::GradingSegment;

    #[test]
    fn sizes_show_four_significant_digits() {
        assert_eq!(text_src::numbers::significant(0.5433413, 4), "0.5433");
        assert_eq!(text_src::numbers::significant(1.630023, 4), "1.63");
        assert_eq!(text_src::numbers::significant(1.0, 4), "1");
        assert_eq!(text_src::numbers::significant(12345.6, 4), "12346");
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
