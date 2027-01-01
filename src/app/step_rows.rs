//! The rows of the step panel: as a tree, with lines from each step to those that use what it
//! made, or as a list, with what each step does beside its name.
//!
//! The steps of an opened file ([`crate::editing::step_opened`]) stand first, folded away by
//! kind: a row for the file, below it one for its vertices, blocks and so on, and in those the
//! single steps. A line to a step that is folded away starts at its group. The rows of the
//! file hang on each other in file order; what uses what among them is not drawn, as every
//! block would draw eight lines.

use std::collections::BTreeSet;
use std::sync::Arc;

use mesh_model::BlockMeshModel;
use text_src::{HelpId, LabelId, Message, help, labels};

use super::ViewportApp;
use super::step_relations::told_texts;
use super::step_tree::{Choice, deed_text, row_id, row_text, standing_text};
use crate::editing::step_lanes::{StepLanes, lay_out};
use crate::editing::step_opened::OpenedKind;
use crate::editing::steps::{Origin, StepOutcome, StepTree};
use crate::ui::help::HelpHover;
use crate::viewport::scene::{SELECTION_COLOUR, draw_ring};

/// The height of a row, in points.
const ROW_HEIGHT: f32 = 26.0;
/// The width of a lane, in points.
const LANE_WIDTH: f32 = 16.0;
/// The least width the text of a row gets before the panel scrolls sideways, in points.
const MIN_TEXT_WIDTH: f32 = 140.0;
/// The room left of the first lane, for the ring around its steps, in points.
const LANE_MARGIN: f32 = 3.0;
/// The radius of a step's dot, in points.
const DOT_RADIUS: f32 = 4.5;
/// The radius of the ring around a step that is hovered or open, in points.
const RING_RADIUS: f32 = 8.5;
/// How far the rows in a group stand in, in points.
const INDENT: f32 = 12.0;
/// Where the text of the list starts, in points.
const LIST_TEXT_X: f32 = 6.0;
/// The colours of the lanes, in turn; they read on both themes.
const LANE_COLOURS: [egui::Color32; 6] = [
    egui::Color32::from_rgb(0x7F, 0x77, 0xDD),
    egui::Color32::from_rgb(0x1D, 0x9E, 0x75),
    egui::Color32::from_rgb(0xD8, 0x5A, 0x30),
    egui::Color32::from_rgb(0xD4, 0x53, 0x7E),
    egui::Color32::from_rgb(0x37, 0x8A, 0xDD),
    egui::Color32::from_rgb(0xBA, 0x75, 0x17),
];

/// A row of the panel.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub(super) enum TreeRow {
    /// What was in the file when it was opened.
    File,
    /// Its elements of one kind.
    Kind(OpenedKind),
    /// A step, by its place in the tree.
    Step(usize),
}

/// The rows of a tree and their lanes.
#[derive(Debug)]
pub(super) struct LaidOut {
    /// The tree they belong to: they change only with it.
    tree: StepTree,
    /// The rows in view.
    pub(super) rows: Vec<TreeRow>,
    lanes: StepLanes,
}

impl LaidOut {
    /// The row of `tree` step `index` stands in: its own, or that of its group.
    fn row_of(&self, index: usize) -> Option<usize> {
        let find = |row: TreeRow| self.rows.iter().position(|own| *own == row);
        let kind = self.tree.steps().get(index)?.opened_kind();
        find(TreeRow::Step(index))
            .or_else(|| find(TreeRow::Kind(kind?)))
            .or_else(|| find(TreeRow::File))
    }

    /// Lays out `tree`, the groups in `toggled` being the other way than at first.
    fn of(tree: &StepTree, toggled: &BTreeSet<TreeRow>) -> Self {
        let n_opened = tree.n_opened();
        let mut rows = Vec::new();
        if n_opened > 0 || tree.has_opened_elements() {
            rows.push(TreeRow::File);
        }
        let is_file_open = !toggled.contains(&TreeRow::File);
        let mut group = None;
        for (index, step) in tree.steps().iter().enumerate() {
            let Some(kind) = step.opened_kind() else {
                rows.push(TreeRow::Step(index));
                continue;
            };
            let row = TreeRow::Kind(kind);
            if is_file_open && group != Some(kind) {
                group = Some(kind);
                rows.push(row);
            }
            if is_file_open && toggled.contains(&row) {
                rows.push(TreeRow::Step(index));
            }
        }
        let mut laid_out = Self {
            tree: tree.clone(),
            rows,
            lanes: StepLanes::default(),
        };
        // Where each step of the file stands, once for all that use it.
        let row_of_opened: Vec<usize> = {
            let mut found = Vec::with_capacity(n_opened);
            let (mut in_group, mut row) = (None, 0);
            for (index, step) in tree.steps()[..n_opened].iter().enumerate() {
                let kind = step.opened_kind().map(TreeRow::Kind);
                let is_in_view = is_file_open && kind.is_some_and(|kind| toggled.contains(&kind));
                if in_group != step.opened_kind() || is_in_view {
                    in_group = step.opened_kind();
                    row = laid_out.row_of(index).unwrap_or(0);
                }
                found.push(row);
            }
            found
        };
        let n_above = laid_out.rows.len() - (tree.steps().len() - n_opened);
        let row = |index: usize| match row_of_opened.get(index) {
            Some(row) => *row,
            None => index - n_opened + n_above,
        };
        let mut parents: Vec<Vec<usize>> = (0..n_above)
            .map(|row| row.checked_sub(1).into_iter().collect())
            .collect();
        parents.extend(tree.origins()[n_opened..].iter().map(|origins| {
            let rows: BTreeSet<usize> = (origins.iter())
                .map(|origin| match origin {
                    Origin::OpenedFile => 0,
                    Origin::Step(index) => row(*index),
                })
                .collect();
            rows.into_iter().collect()
        }));
        laid_out.lanes = lay_out(&parents);
        laid_out
    }
}

/// The name of a group of an opened file.
fn kind_label(kind: OpenedKind) -> LabelId {
    match kind {
        OpenedKind::Vertices => labels::step_tree::VERTICES,
        OpenedKind::Blocks => labels::step_tree::BLOCKS,
        OpenedKind::Loose => labels::step_tree::LOOSE,
        OpenedKind::Shapes => labels::step_tree::SHAPES,
        OpenedKind::Patches => labels::step_tree::PATCHES,
        OpenedKind::Relations => labels::step_tree::RELATIONS,
        OpenedKind::Couples => labels::step_tree::COUPLES,
    }
}

/// How far a row stands in.
fn indent_of(tree: &StepTree, row: TreeRow) -> f32 {
    match row {
        TreeRow::File => 0.0,
        TreeRow::Kind(_) => INDENT,
        TreeRow::Step(index) if tree.steps()[index].opened_kind().is_some() => 2.0 * INDENT,
        TreeRow::Step(_) => 0.0,
    }
}

impl ViewportApp {
    /// Works the rows out again if the steps changed since the last time.
    pub(super) fn lay_out_steps(&mut self) {
        let tree = self.history.edits.steps();
        let is_laid_out =
            (self.step_tree.laid_out.as_ref()).is_some_and(|known| known.tree.is_same(tree));
        if !is_laid_out {
            let laid_out = LaidOut::of(tree, &self.step_tree.toggled);
            self.step_tree.laid_out = Some(Arc::new(laid_out));
        }
    }

    /// Draws the rows of `tree`, as a list or with their lanes; what was chosen, if anything.
    pub(super) fn show_step_rows(
        &self,
        ui: &mut egui::Ui,
        tree: &StepTree,
        is_list: bool,
    ) -> Option<Choice> {
        let laid_out = self.step_tree.laid_out.as_ref()?;
        let lanes = &laid_out.lanes;
        let text_x = if is_list {
            LIST_TEXT_X
        } else {
            LANE_MARGIN + LANE_WIDTH * (lanes.n_lanes as f32 + 0.5)
        };
        let n_rows = laid_out.rows.len();
        let mut choice = None;
        egui::ScrollArea::both()
            // New steps come at the end: stay with them, unless one scrolled up.
            .stick_to_bottom(true)
            .auto_shrink([false, false])
            .show_viewport(ui, |ui, shown| {
                let width = (text_x + MIN_TEXT_WIDTH).max(shown.width());
                let (area, _) = ui.allocate_exact_size(
                    egui::vec2(width, ROW_HEIGHT * n_rows as f32),
                    egui::Sense::hover(),
                );
                let first = (shown.top() / ROW_HEIGHT).floor().max(0.0) as usize;
                let last = ((shown.bottom() / ROW_HEIGHT).ceil() as usize).min(n_rows);
                let in_view = laid_out.rows.iter().enumerate().take(last).skip(first);
                for (row, own) in in_view {
                    let rect = egui::Rect::from_min_size(
                        area.min + egui::vec2(0.0, ROW_HEIGHT * row as f32),
                        egui::vec2(width, ROW_HEIGHT),
                    );
                    let own = *own;
                    let text_x = text_x + indent_of(tree, own);
                    let picked = match own {
                        TreeRow::Step(index) => {
                            self.show_step_row(ui, tree, index, rect, text_x, is_list)
                        }
                        group => self.show_group_row(ui, tree, group, rect, text_x),
                    };
                    choice = picked.or(choice.take());
                }
                if is_list {
                    return;
                }
                let is_off = |row: usize| match laid_out.rows[row] {
                    TreeRow::Step(index) => tree.steps()[index].outcome != StepOutcome::Active,
                    _ => false,
                };
                draw_lanes(ui, lanes, area.min, first..last, is_off);
                // The open step has its ring in the colour of a selection, the hovered one
                // in that of a hovered point, as points have in the view.
                let hovered = (first..last).find(|row| match laid_out.rows[*row] {
                    TreeRow::Step(index) => (ui.ctx().read_response(row_id(index)))
                        .is_some_and(|response| response.hovered()),
                    _ => false,
                });
                let open = self.step_tree.open.and_then(|index| laid_out.row_of(index));
                let accent = ui.visuals().selection.stroke.color;
                for (row, colour) in [
                    (open, SELECTION_COLOUR),
                    (hovered.filter(|row| open != Some(*row)), accent),
                ] {
                    if let Some(row) = row {
                        let at = dot_at(area.min, lanes.rows[row], row);
                        draw_ring(ui.painter(), at, RING_RADIUS, colour);
                    }
                }
            });
        choice
    }

    /// The row of the opened file or of one of its kinds of elements; a click folds it.
    fn show_group_row(
        &self,
        ui: &mut egui::Ui,
        tree: &StepTree,
        group: TreeRow,
        rect: egui::Rect,
        text_x: f32,
    ) -> Option<Choice> {
        let (name, tip): (LabelId, HelpId) = match group {
            TreeRow::Kind(kind) => (kind_label(kind), help::step_tree::OPENED_KIND),
            _ => (labels::step_tree::OPENED_FILE, help::step_tree::OPENED_FILE),
        };
        let members = tree.steps()[..tree.n_opened()].iter().filter(
            |step| !matches!(group, TreeRow::Kind(kind) if step.opened_kind() != Some(kind)),
        );
        let (n_all, n_off) = members.fold((0, 0), |(n_all, n_off), step| {
            let is_off = step.outcome != StepOutcome::Active;
            (n_all + 1, n_off + usize::from(is_off))
        });
        let can_fold = n_all > 0;
        let is_toggled = self.step_tree.toggled.contains(&group);
        let is_open = is_toggled != (group == TreeRow::File);
        let sense = if can_fold {
            egui::Sense::click()
        } else {
            egui::Sense::hover()
        };
        let id = ui.id().with(("step_group", group));
        let response = ui.interact(rect, id, sense);
        let visuals = ui.visuals();
        let colour = if response.hovered() && can_fold {
            visuals.strong_text_color()
        } else {
            visuals.text_color()
        };
        let mut x = rect.left() + text_x;
        if can_fold {
            let place = egui::Rect::from_center_size(
                egui::pos2(x + 4.0, rect.center().y),
                egui::Vec2::splat(8.0),
            );
            paint_fold(ui.painter(), place, is_open, colour);
            x += INDENT;
        }
        let mut text = text_src::label(name).to_string();
        if matches!(group, TreeRow::Kind(_)) {
            text = format!("{text} ({n_all})");
        }
        let end = ui.painter().text(
            egui::pos2(x, rect.center().y),
            egui::Align2::LEFT_CENTER,
            text,
            egui::TextStyle::Body.resolve(ui.style()),
            colour,
        );
        if n_off > 0 {
            ui.painter().text(
                egui::pos2(end.right() + 10.0, rect.center().y),
                egui::Align2::LEFT_CENTER,
                Message::new(labels::step_tree::N_OFF)
                    .with("n", n_off)
                    .resolve(),
                egui::TextStyle::Small.resolve(ui.style()),
                visuals.weak_text_color(),
            );
        }
        let is_clicked = response.clicked();
        response.help(tip);
        is_clicked.then_some(Choice::Toggle(group))
    }

    /// The text of the row of step `index`: its name (struck out if it is not carried out),
    /// notes on how it stands and, in the list, what it does.
    fn row_layout(
        &self,
        ui: &egui::Ui,
        tree: &StepTree,
        index: usize,
        is_list: bool,
    ) -> egui::text::LayoutJob {
        let step = &tree.steps()[index];
        let is_active = step.outcome == StepOutcome::Active;
        let (strong, weak) = (ui.visuals().text_color(), ui.visuals().weak_text_color());
        let mut text = egui::text::LayoutJob::default();
        let name = egui::TextFormat {
            font_id: egui::TextStyle::Body.resolve(ui.style()),
            color: if is_active { strong } else { weak },
            strikethrough: if is_active {
                egui::Stroke::NONE
            } else {
                egui::Stroke::new(1.0, weak)
            },
            ..Default::default()
        };
        text.append(&row_text(tree, index), 0.0, name);
        let small = egui::TextFormat {
            font_id: egui::TextStyle::Small.resolve(ui.style()),
            color: weak,
            valign: egui::Align::Center,
            ..Default::default()
        };
        let n_all = step.action.targets().len();
        let partly = Message::new(labels::step_tree::PARTLY)
            .with("n", n_all - step.n_left_out.min(n_all))
            .with("n_all", n_all);
        let automatic = Message::new(labels::step_tree::AUTOMATIC);
        let hidden = Message::new(labels::step_tree::HIDDEN);
        let notes = [
            (step.is_automatic, automatic),
            (is_active && step.n_left_out > 0, partly),
            (self.step_tree.hidden.contains(&index), hidden),
        ];
        for (_, note) in notes.into_iter().filter(|(applies, _)| *applies) {
            text.append(&note.resolve(), 10.0, small.clone());
        }
        if is_list && let Some(document) = &self.document {
            text.append(&self.short_deed(tree, index, &document.model), 10.0, small);
        }
        text
    }

    /// The row of step `index`, without its lane; what was chosen on it.
    fn show_step_row(
        &self,
        ui: &mut egui::Ui,
        tree: &StepTree,
        index: usize,
        rect: egui::Rect,
        text_x: f32,
        is_list: bool,
    ) -> Option<Choice> {
        let step = &tree.steps()[index];
        let is_hidden = self.step_tree.hidden.contains(&index);
        let name = step.action.title().resolve();
        let response = ui.interact(rect, row_id(index), egui::Sense::click());
        response.widget_info(|| {
            egui::WidgetInfo::selected(
                egui::WidgetType::SelectableLabel,
                true,
                self.step_tree.open == Some(index),
                &name,
            )
        });
        let visuals = ui.visuals();
        let mark = egui::Rect::from_min_max(
            egui::pos2(rect.left() + text_x - 4.0, rect.top()),
            rect.right_bottom(),
        )
        .shrink2(egui::vec2(0.0, 1.0));
        if self.step_tree.open == Some(index) {
            ui.painter()
                .rect_filled(mark, 4.0, visuals.selection.bg_fill);
        } else if response.hovered() || response.has_focus() {
            ui.painter()
                .rect_filled(mark, 4.0, visuals.widgets.hovered.weak_bg_fill);
        }
        let strong = visuals.text_color();
        let mut text = self.row_layout(ui, tree, index, is_list);
        if is_list {
            text.wrap = egui::text::TextWrapping::truncate_at_width(rect.width() - text_x);
        }
        let galley = ui.fonts_mut(|fonts| fonts.layout_job(text));
        let at = egui::pos2(
            rect.left() + text_x,
            rect.center().y - galley.size().y / 2.0,
        );
        ui.painter().galley(at, galley, strong);

        let response = response.on_hover_ui(|ui| {
            ui.label(egui::RichText::new(row_text(tree, index)).strong());
            if let Some(document) = &self.document {
                let (factor, unit) = (self.metres_per_unit(), self.unit_label());
                ui.label(deed_text(step, &document.model, factor, &unit).resolve());
            }
            for told in told_texts(&step.told) {
                ui.label(told.resolve());
            }
            if let Some(standing) = standing_text(tree, index) {
                ui.colored_label(ui.visuals().warn_fg_color, standing.resolve());
            }
        });
        let mut choice = response.clicked().then_some(Choice::Open(index));
        response.context_menu(|ui| {
            let mut item = |label, is_enabled, chosen| {
                let button = egui::Button::new(text_src::label(label));
                if ui.add_enabled(is_enabled, button).clicked() {
                    choice = Some(chosen);
                    ui.close();
                }
            };
            item(
                labels::step_tree::SUPPRESS,
                !step.is_suppressed,
                Choice::Suppress(index, true),
            );
            item(
                labels::step_tree::UNSUPPRESS,
                step.is_suppressed,
                Choice::Suppress(index, false),
            );
            let hide = if is_hidden {
                labels::step_tree::SHOW
            } else {
                labels::step_tree::HIDE
            };
            let can_hide = step.action.makes_elements();
            item(hide, can_hide, Choice::Hide(index, !is_hidden));
        });
        choice
    }

    /// What step `index` does, on one line.
    fn short_deed(&self, tree: &StepTree, index: usize, model: &BlockMeshModel) -> String {
        let (factor, unit) = (self.metres_per_unit(), self.unit_label());
        let deed = deed_text(&tree.steps()[index], model, factor, &unit).resolve();
        deed.replace('\n', " ")
    }
}

/// Where the dot of row `row` in `lane` is, the first row's top left being at `origin`.
fn dot_at(origin: egui::Pos2, lane: usize, row: usize) -> egui::Pos2 {
    origin
        + egui::vec2(
            LANE_MARGIN + LANE_WIDTH * (lane as f32 + 0.5),
            ROW_HEIGHT * (row as f32 + 0.5),
        )
}

/// Draws the lines and dots of the rows `shown`, the first row's top left at `origin`. Steps
/// that are not carried out (`is_off`) are hollow, and the lines to them faint.
fn draw_lanes(
    ui: &egui::Ui,
    lanes: &StepLanes,
    origin: egui::Pos2,
    shown: std::ops::Range<usize>,
    is_off: impl Fn(usize) -> bool,
) {
    let at = |lane: usize, row: usize| dot_at(origin, lane, row);
    let colour = |lane: usize| LANE_COLOURS[lane % LANE_COLOURS.len()];
    let painter = ui.painter();
    for wire in &lanes.wires {
        if wire.to < shown.start || wire.from >= shown.end {
            continue;
        }
        let mut colour = colour(lanes.rows[wire.from]);
        if is_off(wire.from) || is_off(wire.to) {
            colour = colour.gamma_multiply(0.35);
        }
        let stroke = egui::Stroke::new(2.0, colour);
        let (start, end) = (
            at(lanes.rows[wire.from], wire.from),
            at(lanes.rows[wire.to], wire.to),
        );
        let lane_x = at(wire.lane, wire.from).x;
        // Out of the first step into the lane within one row, down it, and into the last
        // step within one row.
        let down = egui::pos2(lane_x, (start.y + ROW_HEIGHT).min(end.y));
        let up = egui::pos2(lane_x, (end.y - ROW_HEIGHT).max(start.y));
        let bend = |from: egui::Pos2, to: egui::Pos2| {
            if (from.x - to.x).abs() < 0.5 {
                painter.line_segment([from, to], stroke);
                return;
            }
            let middle = (from.y + to.y) / 2.0;
            painter.add(egui::epaint::CubicBezierShape::from_points_stroke(
                [
                    from,
                    egui::pos2(from.x, middle),
                    egui::pos2(to.x, middle),
                    to,
                ],
                false,
                egui::Color32::TRANSPARENT,
                stroke,
            ));
        };
        if (start.x - lane_x).abs() < 0.5 {
            painter.line_segment([start, up], stroke);
            bend(up, end);
        } else {
            bend(start, down);
            if up.y > down.y {
                painter.line_segment([down, up], stroke);
            }
            bend(egui::pos2(lane_x, up.y.max(down.y)), end);
        }
    }
    for row in shown {
        let lane = lanes.rows[row];
        let fill = if is_off(row) {
            ui.visuals().panel_fill
        } else {
            colour(lane)
        };
        painter.circle(
            at(lane, row),
            DOT_RADIUS,
            fill,
            egui::Stroke::new(2.0, colour(lane)),
        );
    }
}

/// Draws the triangle of a group in `place`: down if it is open, to the right if not.
fn paint_fold(painter: &egui::Painter, place: egui::Rect, is_open: bool, colour: egui::Color32) {
    let points = if is_open {
        vec![place.left_top(), place.right_top(), place.center_bottom()]
    } else {
        vec![place.left_top(), place.right_center(), place.left_bottom()]
    };
    painter.add(egui::Shape::convex_polygon(
        points,
        colour,
        egui::Stroke::NONE,
    ));
}
