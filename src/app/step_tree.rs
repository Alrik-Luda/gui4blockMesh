//! The step tree in the app: the panel on the left with every step and what builds on it,
//! its right-click menu (suppress, unsuppress, hide), and the dialog a step opens in.
//!
//! The rows ([`super::step_rows`]) are the steps of [`crate::editing::steps`], as a tree or as
//! a list. A click opens a step as if its tool had just run: what it made is selected, and its
//! dialog shows its values. A new value carries all steps out again.
//!
//! With the tree on, an edit that is no step is refused where all edits pass.

use std::collections::BTreeSet;
use std::sync::Arc;

use diagnostics::Severity;
use glam::DVec3;
use mesh_model::{BlockMeshModel, VertexId};
use text_src::{Message, ReportId, StatusId, help, labels, report, status};

use super::ViewportApp;
use super::step_adjustments::{StepEditor, adjustment_text, is_plain_deed};
use super::step_builds::{BuildRows, build_text};
use super::step_marks::{MarkEditor, mark_text};
use super::step_moves::{
    ShownTransform, TotalFields, change_transform, transform_rows, transform_text,
};
use super::step_relations::{relate_rows, relate_text};
use super::step_rows::{LaidOut, TreeRow};
use crate::editing::step_adjustments::Adjustment;
use crate::editing::step_builds::Build;
use crate::editing::step_marks::Mark;
use crate::editing::step_relations::Relate;
use crate::editing::steps::{
    Origin, Placed, Step, StepAction, StepCells, StepOutcome, StepTree, direction_along, picks_text,
};
use crate::selection::{ElementKind, Selection};
use crate::ui::help::HelpHover;
use crate::ui::number_field::{FieldInput, FieldUnit, typed_number};
use crate::viewport::scene::{HiddenElements, point_label};

/// The panel's width when it first opens, in points.
const PANEL_WIDTH: f32 = 300.0;
/// The narrowest and widest the panel can be dragged, in points.
const PANEL_WIDTHS: std::ops::RangeInclusive<f32> = 160.0..=640.0;
/// The most cells a direction can have here.
const MAX_CELLS: u32 = 10_000;
/// The width of a coordinate's field, so three fit beside each other.
const POSITION_FIELD_WIDTH: f32 = 72.0;
/// The width of the names beside the fields.
const NAME_WIDTH: f32 = 72.0;
/// What the step tree shows besides the steps themselves, by the steps' places in the tree.
#[derive(Clone, Debug, Default)]
pub(super) struct StepTreeState {
    /// The step whose dialog is open.
    pub(super) open: Option<usize>,
    /// The steps whose elements are hidden in the view.
    pub(super) hidden: BTreeSet<usize>,
    /// The rows as last laid out.
    pub(super) laid_out: Option<Arc<LaidOut>>,
    /// The groups of the opened file that are the other way than at first: the file itself is
    /// open at first, the kinds of its elements are not.
    pub(super) toggled: BTreeSet<TreeRow>,
    /// The picks as the active transform tool sees them.
    pub(super) tool: Option<super::step_tool::ToolPicks>,
    /// The fields of the open step that wait for Apply.
    editor: Option<StepEditor>,
    /// The same for a step about patches.
    mark_editor: Option<MarkEditor>,
}

/// What was chosen in the panel this frame.
pub(super) enum Choice {
    /// A click on a step.
    Open(usize),
    /// Suppress (true) or unsuppress a step.
    Suppress(usize, bool),
    /// Hide (true) what a step made, or show it.
    Hide(usize, bool),
    /// Fold or unfold a group of the opened file.
    Toggle(TreeRow),
}

/// A value typed in the dialog of a step.
pub(super) enum Typed {
    /// A coordinate: the corner, the axis and what was typed.
    Coordinate(usize, usize, FieldInput),
    /// A cell count: the direction and what was typed.
    Cells(usize, FieldInput),
    /// The depth of an extrusion.
    Depth(FieldInput),
    /// The cells along an extrusion.
    Along(FieldInput),
    /// A value of a move, a turn or a scale.
    Change(super::step_moves::TypedChange),
    /// A revolve, pattern, cut or merge with a value changed.
    Build(Box<Build>),
    /// An edge shape, cells, a grading or a length with a value changed.
    Adjust(Box<Adjustment>),
    /// A patch, a region or a reference with something changed.
    Mark(Box<Mark>),
    /// A relation or a lock with something changed.
    Relate(Box<Relate>),
}

/// The id of the row of step `index`.
pub(super) fn row_id(index: usize) -> egui::Id {
    egui::Id::new(("step_tree_row", index))
}

/// The number of step `index` as the user counts: his own steps from 1; those of the opened
/// file by their kind from 0, as the dictionary numbers its vertices and blocks.
fn number_of(tree: &StepTree, index: usize) -> usize {
    let steps = tree.steps();
    match steps[index].opened_kind() {
        Some(kind) => {
            let is_before = |step: &&Arc<Step>| step.opened_kind() == Some(kind);
            steps[..index].iter().rev().take_while(is_before).count()
        }
        None => index + 1 - tree.n_opened(),
    }
}

/// `id` with the number step `index` has ([`number_of`]).
fn numbered<Id>(id: Id, tree: &StepTree, index: usize) -> Message<Id>
where
    Id: text_src::TextId,
{
    let number = number_of(tree, index);
    if tree.steps()[index].opened_kind().is_some() {
        let of_file = Message::new(report::steps::OF_FILE).with("number", number);
        Message::new(id).with_text("number", of_file)
    } else {
        Message::new(id).with("number", number)
    }
}

/// The number and name of step `index`: "3  Create edge".
pub(super) fn row_text(tree: &StepTree, index: usize) -> String {
    Message::new(labels::step_tree::ROW)
        .with("number", number_of(tree, index))
        .with_text("step", tree.steps()[index].action.title())
        .resolve()
}

/// Step `index` in words: "step 3 (Create edge)".
pub(super) fn step_text(tree: &StepTree, index: usize) -> Message<ReportId> {
    numbered(report::steps::STEP_WITH_NUMBER, tree, index)
        .with_text("step", tree.steps()[index].action.title())
}

/// What `step` does, in words, naming its points in `model`; lengths in units of `factor`
/// metres called `unit`.
pub(super) fn deed_text(
    step: &Step,
    model: &BlockMeshModel,
    factor: f64,
    unit: &str,
) -> Message<ReportId> {
    let names: Vec<String> = step
        .action
        .corners()
        .iter()
        .map(|c| point_label(c.point, None))
        .collect();
    let points =
        || text_src::joined_names(&names, report::common::LIST_AND).expect("a step has corners");
    match step.action {
        StepAction::Vertex { .. } => {
            Message::new(report::steps::MAKES_VERTEX).with("point", &names[0])
        }
        StepAction::Edge { .. } => {
            Message::new(report::steps::MAKES_EDGE).with_text("points", points())
        }
        StepAction::Face { .. } => {
            Message::new(report::steps::MAKES_FACE).with_text("points", points())
        }
        StepAction::Block { .. } => {
            Message::new(report::steps::MAKES_BLOCK).with_text("points", points())
        }
        StepAction::Extrude { ref faces, .. } => {
            let n = faces.len() - step.n_left_out.min(faces.len());
            let faces = Message::new(report::count::FACES).with("n", n);
            Message::new(report::steps::EXTRUDES).with_text("faces", faces)
        }
        StepAction::Transform(ref transform) => transform_text(transform, factor, unit),
        StepAction::Build(ref build) => build_text(build),
        StepAction::Adjust(ref adjustment) => adjustment_text(adjustment, factor, unit),
        StepAction::Mark(ref mark) => mark_text(mark),
        StepAction::Relate(ref relate) => relate_text(relate, model, factor, unit),
        StepAction::Delete {
            ref picked,
            ref references,
        } => Message::new(report::steps::DELETES)
            .with_text("elements", picks_text(picked, references.len())),
        StepAction::Outside { .. } => {
            Message::new(report::steps::MOVED_OUTSIDE).with_text("points", points())
        }
    }
}

/// Why step `index` is not carried out, or not for all it was given, in words; `None` if it
/// is.
pub(super) fn standing_text(tree: &StepTree, index: usize) -> Option<Message<ReportId>> {
    let step = &tree.steps()[index];
    match &step.outcome {
        StepOutcome::Active if step.n_left_out > 0 => {
            let n_all = step.action.targets().len();
            Some(
                Message::new(report::steps::PARTLY)
                    .with("n", n_all - step.n_left_out.min(n_all))
                    .with("n_all", n_all),
            )
        }
        StepOutcome::Active => None,
        StepOutcome::Suppressed => Some(Message::new(report::steps::SUPPRESSED_BY_HAND)),
        StepOutcome::Refused(reason) => {
            Some(Message::new(report::steps::REFUSED).with_text("reason", reason.clone()))
        }
        StepOutcome::Missing(parts) => {
            let removers = tree.removers(index, parts).into_iter();
            let removers = removers
                .map(|index| step_text(tree, index))
                .collect::<Vec<_>>();
            if let Some(steps) = text_src::joined(removers, report::common::LIST_AND) {
                return Some(Message::new(report::steps::REMOVED_BEFORE).with_text("steps", steps));
            }
            let steps: Vec<Message<ReportId>> = tree
                .origins_of_parts(parts)
                .into_iter()
                .filter_map(|origin| match origin {
                    Origin::Step(index) => Some(step_text(tree, index)),
                    Origin::OpenedFile => None,
                })
                .collect();
            let steps = text_src::joined(steps, report::common::LIST_AND)?;
            Some(Message::new(report::steps::MISSING).with_text("steps", steps))
        }
    }
}

/// How many steps of `tree` are carried out.
pub(super) fn n_active(tree: &StepTree) -> usize {
    let is_active = |step: &&Arc<Step>| step.outcome == StepOutcome::Active;
    tree.steps().iter().filter(is_active).count()
}

impl ViewportApp {
    /// Forgets what the panel shows of steps an undo took away.
    pub(super) fn forget_undone_steps(&mut self) {
        let n = self.history.steps().steps().len();
        self.step_tree.hidden.retain(|index| *index < n);
        self.step_tree.open = self.step_tree.open.filter(|index| *index < n);
    }

    /// What the hidden steps made.
    pub(super) fn hidden_elements(&self) -> HiddenElements {
        let mut hidden = HiddenElements::default();
        let steps = self.history.steps().steps();
        for step in self.step_tree.hidden.iter().filter_map(|i| steps.get(*i)) {
            hidden.points.extend(step.new_points());
            hidden.lines.extend(step.made.lines.keys().cloned());
            hidden.faces.extend(step.made.faces.keys().cloned());
            hidden.blocks.extend(step.made.blocks.keys().cloned());
        }
        if self.step_tree.hidden.is_empty() {
            return hidden;
        }
        // An edge or a face that a step in view has too stays in view.
        let shown = steps.iter().enumerate().filter(|(index, step)| {
            step.outcome == StepOutcome::Active && !self.step_tree.hidden.contains(index)
        });
        for (_, step) in shown.filter(|(_, step)| step.opened_kind().is_some()) {
            for key in step.made.lines.keys() {
                hidden.lines.remove(key);
            }
            for key in step.made.faces.keys() {
                hidden.faces.remove(key);
            }
        }
        hidden
    }

    /// The number and name of step `index`, as the title of its dialog.
    pub(super) fn step_title(&self, index: usize) -> String {
        row_text(self.history.steps(), index)
    }

    /// Opens step `index` as if its tool had just run: what it made is selected (nothing, if
    /// it is not carried out or hidden), and its dialog opens.
    pub(super) fn open_step(&mut self, index: usize) {
        let Some(step) = self.history.steps().steps().get(index).cloned() else {
            return;
        };
        self.close_tool_windows();
        self.step_tree.open = Some(index);
        if step.outcome == StepOutcome::Active && !self.step_tree.hidden.contains(&index) {
            let model = self.document.as_ref().map(|document| &document.model);
            let mut elements = model
                .map_or_else(Vec::new, |m| step.elements(m))
                .into_iter();
            self.selection.clear();
            if let Some((kind, first)) = elements.next() {
                self.select_explicitly(kind, &first);
            }
            for (kind, more) in elements {
                for key in &more {
                    self.selection.add(kind, key);
                }
            }
            self.select_references_of(index);
        } else {
            self.selection.clear();
        }
    }

    /// Hides what step `index` made, or shows it. Hidden elements stay in the mesh and
    /// cannot be picked, so they leave the selection.
    pub(super) fn hide_step(&mut self, index: usize, is_hidden: bool) {
        if is_hidden {
            self.step_tree.hidden.insert(index);
        } else {
            self.step_tree.hidden.remove(&index);
        }
        self.refresh_scene();
        for kind in [
            ElementKind::Point,
            ElementKind::Line,
            ElementKind::Face,
            ElementKind::Block,
        ] {
            let shown: BTreeSet<Vec<VertexId>> = self.scene.elements_of(kind).into_iter().collect();
            let picked = self.selection.explicit(kind);
            if picked.iter().any(|key| !shown.contains(key)) {
                self.selection = Selection::default();
                break;
            }
        }
    }

    /// Suppresses step `index` or carries it out again, as one undoable step, and says how
    /// many others go or come with it.
    pub(super) fn suppress_step(&mut self, index: usize, is_suppressed: bool) {
        let Some(document) = &self.document else {
            return;
        };
        let before = self.history.steps().clone();
        let tree = before.with_suppressed(index, is_suppressed);
        let redone = tree.redone(&document.model);
        // The step itself is one of those that changed.
        let n_with = n_active(&before)
            .abs_diff(n_active(&redone.0))
            .saturating_sub(1);
        let (label, alone, with_others) = if is_suppressed {
            (
                status::step::SUPPRESS_STEP,
                report::steps::SUPPRESSED,
                report::steps::SUPPRESSED_WITH,
            )
        } else {
            (
                status::step::UNSUPPRESS_STEP,
                report::steps::UNSUPPRESSED,
                report::steps::UNSUPPRESSED_WITH,
            )
        };
        // What was picked may be gone.
        let is_done = self.with_selection_after(Selection::default(), |app| {
            app.take_redone_steps(numbered(label, &before, index), redone)
        });
        if !is_done {
            return;
        }
        let message = if n_with == 0 {
            numbered(alone, &before, index)
        } else {
            numbered(with_others, &before, index).with("n", n_with)
        };
        self.notices.post(Severity::Note, message);
    }

    /// Makes `redone`, the steps carried out again, the model as one undoable step.
    pub(super) fn take_redone_steps(
        &mut self,
        label: Message<StatusId>,
        redone: (StepTree, mesh_model::BlockMeshModel),
    ) -> bool {
        if self.is_busy() {
            return false;
        }
        let Some(document) = &mut self.document else {
            return false;
        };
        self.history
            .carry_out_again(&mut document.model, &mut self.selection, label, redone);
        self.refresh_after_model_change();
        true
    }

    /// Gives step `index` the changed `tree`, as one undoable step. If the step itself could
    /// not be done with its new values, it keeps the old ones, and a notice says why.
    fn edit_step(&mut self, index: usize, tree: &StepTree) {
        let Some(document) = &self.document else {
            return;
        };
        let before = n_active(self.history.steps());
        let was_active = self.history.steps().steps()[index].outcome == StepOutcome::Active;
        let redone = tree.redone(&document.model);
        if let StepOutcome::Refused(reason) = &redone.0.steps()[index].outcome
            && was_active
        {
            return self.note_not_changed(index, reason.clone());
        }
        let n_lost = before.saturating_sub(n_active(&redone.0));
        if self.take_redone_steps(numbered(status::step::EDIT_STEP, tree, index), redone)
            && n_lost > 0
        {
            self.notices.post(
                Severity::Warning,
                Message::new(report::steps::STEPS_LOST).with("n", n_lost),
            );
        }
    }

    /// Says why step `index` keeps its old values.
    fn note_not_changed(&mut self, index: usize, reason: Message<ReportId>) {
        self.notices.post(
            Severity::Error,
            numbered(report::steps::NOT_CHANGED, self.history.steps(), index)
                .with_text("reason", reason),
        );
    }

    /// Takes a value typed in the dialog of step `index` over into the step.
    pub(super) fn take_typed(&mut self, index: usize, typed: Typed) {
        let factor = self.metres_per_unit();
        let anchors = self.anchors_placed_points();
        let Some(document) = &self.document else {
            return;
        };
        let steps = self.history.steps();
        let tree = match typed {
            Typed::Coordinate(corner, axis, input) => steps.with_changed(index, |step| {
                let corner = &mut step.action.corners_mut()[corner];
                if let Some(Placed {
                    position,
                    expressions,
                }) = &mut corner.placed
                {
                    expressions[axis] = input.expression().map(str::to_string);
                    position[axis] = input.value() * factor;
                }
            }),
            Typed::Change(typed) => steps.with_changed(index, |step| {
                let pivot = step.made.pivot;
                if let StepAction::Transform(transform) = &mut step.action {
                    change_transform(transform, &typed, factor, pivot, anchors);
                }
            }),
            Typed::Build(build) => steps.with_action(index, StepAction::Build(build)),
            Typed::Mark(mark) => steps.with_action(index, StepAction::Mark(mark)),
            Typed::Relate(relate) => steps.with_action(index, StepAction::Relate(relate)),
            Typed::Depth(input) => steps.with_changed(index, |step| {
                if let StepAction::Extrude { depth, .. } = &mut step.action {
                    depth.value = input.value() * factor;
                    depth.expression = input.expression().map(str::to_string);
                }
            }),
            Typed::Along(input) => {
                let count = input.value().round().clamp(1.0, f64::from(MAX_CELLS)) as u32;
                let link = input.expression().map(str::to_string);
                match steps.with_count_along(index, count, link, &document.model) {
                    Ok(tree) => tree,
                    Err(reason) => return self.note_not_changed(index, reason),
                }
            }
            Typed::Adjust(adjustment) => {
                match steps.with_adjustment(index, *adjustment, &document.model) {
                    Ok(tree) => tree,
                    Err(reason) => return self.note_not_changed(index, reason),
                }
            }
            Typed::Cells(direction, input) => {
                let Some((mut cells, mut links)) = self.cells_of_step(index) else {
                    return;
                };
                cells[direction] = input.value().round().clamp(1.0, f64::from(MAX_CELLS)) as u32;
                links[direction] = input.expression().map(str::to_string);
                match steps.with_cells(index, cells, links, &document.model) {
                    Ok(tree) => tree,
                    Err(reason) => return self.note_not_changed(index, reason),
                }
            }
        };
        self.edit_step(index, &tree);
    }

    /// The cells of the block step `index` makes, and the expressions that give them: as the
    /// model has them, or as the step keeps them while it is not carried out.
    fn cells_of_step(&self, index: usize) -> Option<([u32; 3], [Option<String>; 3])> {
        let step = self.history.steps().steps().get(index)?;
        let StepAction::Block {
            cells:
                StepCells {
                    fallback,
                    typed,
                    links,
                },
            ..
        } = &step.action
        else {
            return None;
        };
        let model = &self.document.as_ref()?.model;
        let standing = (step.made.blocks.values().next())
            .and_then(|id| Some((model.block(*id)?.cells, *id)))
            .map(|(cells, id)| (cells, crate::editing::variables::cell_links(model, id)));
        Some(standing.unwrap_or_else(|| (typed.unwrap_or([*fallback; 3]), links.clone())))
    }

    /// The cells along the extrusion of step `index`, and the expression that gives them: as
    /// the model has them, or as the step keeps them while it is not carried out.
    fn count_along_step(&self, index: usize) -> Option<(u32, Option<String>)> {
        let step = self.history.steps().steps().get(index)?;
        let StepAction::Extrude { along, .. } = &step.action else {
            return None;
        };
        let model = &self.document.as_ref()?.model;
        let standing = step.made.blocks.values().find_map(|id| {
            let block = model.block(*id)?;
            let direction = direction_along(&block.vertices, &step.made.copies)?;
            let link = crate::editing::variables::cell_links(model, *id)[direction].clone();
            Some((block.cells[direction], link))
        });
        Some(standing.unwrap_or_else(|| {
            let count = along.typed.unwrap_or(along.fallback);
            (count, along.link.clone())
        }))
    }

    /// The panel on the left with the step tree; call before the side panel and the view, so
    /// that they get the rest of the window.
    pub(super) fn show_step_tree(&mut self, ui: &mut egui::Ui) {
        if !self.has_step_tree || self.document.is_none() {
            return;
        }
        self.forget_undone_steps();
        self.lay_out_steps();
        let mut choice = None;
        let mut is_list = self.is_step_list;
        // The side panel takes the left while the controls are on the right.
        let panel = if self.session.settings().viewport.has_controls_on_right {
            egui::Panel::right("step_tree_panel")
        } else {
            egui::Panel::left("step_tree_panel")
        };
        panel
            .resizable(true)
            .default_size(PANEL_WIDTH)
            .size_range(PANEL_WIDTHS)
            .show(ui, |ui| {
                crate::ui::help::panel_area(ui, help::step_tree::WINDOW);
                ui.add_space(4.0);
                ui.horizontal(|ui| {
                    ui.label(
                        egui::RichText::new(text_src::label(labels::step_tree::STEPS)).strong(),
                    );
                    for (label, tip, value) in [
                        (labels::step_tree::AS_TREE, help::step_tree::AS_TREE, false),
                        (labels::step_tree::AS_LIST, help::step_tree::AS_LIST, true),
                    ] {
                        ui.selectable_value(&mut is_list, value, text_src::label(label))
                            .help(tip);
                    }
                });
                ui.add_space(4.0);
                let tree = self.history.steps();
                if tree.steps().is_empty() && !tree.has_opened_elements() {
                    ui.label(
                        egui::RichText::new(text_src::label(labels::step_tree::NO_STEPS)).weak(),
                    );
                    ui.allocate_space(ui.available_size());
                    return;
                }
                choice = self.show_step_rows(ui, tree, is_list);
            });
        self.is_step_list = is_list;
        if self.is_busy() {
            return;
        }
        match choice {
            Some(Choice::Open(index)) => self.click_step(index),
            Some(Choice::Suppress(index, is_suppressed)) => {
                self.suppress_step(index, is_suppressed);
            }
            Some(Choice::Hide(index, is_hidden)) => self.hide_step(index, is_hidden),
            Some(Choice::Toggle(group)) => {
                if !self.step_tree.toggled.remove(&group) {
                    self.step_tree.toggled.insert(group);
                }
                self.step_tree.laid_out = None;
            }
            None => {}
        }
    }

    /// The dialog of the open step: its new points' positions and a block's cells, as fields
    /// that apply when they are left; its picked points for information.
    pub(super) fn show_step_dialog(&mut self, ctx: &egui::Context, dock: Option<&mut egui::Ui>) {
        let Some(index) = self.step_tree.open else {
            return;
        };
        // The tool's own dialog shows it.
        if self.has_tool_total() && self.active_transform(index).is_some() {
            return;
        }
        let tree = self.history.steps();
        let (Some(step), Some(document)) =
            (tree.steps().get(index).cloned(), self.document.as_ref())
        else {
            self.step_tree.open = None;
            return;
        };
        let title = row_text(tree, index);
        let standing = standing_text(tree, index);
        let has_no_values = match &step.action {
            StepAction::Delete { .. } => true,
            StepAction::Adjust(adjustment) => is_plain_deed(adjustment),
            StepAction::Mark(mark) => super::step_marks::is_plain_deed(mark),
            StepAction::Relate(relate) => super::step_relations::is_plain_deed(relate),
            _ => false,
        };
        let (factor, unit) = (self.metres_per_unit(), self.unit_label());
        let deed = has_no_values.then(|| deed_text(&step, &document.model, factor, &unit));
        let cells = self.cells_of_step(index);
        let along = self.count_along_step(index);
        let position_of = |id: VertexId, placed: Option<&Placed>| -> Option<DVec3> {
            (document.model.vertex(id).map(|v| v.world_position))
                .or_else(|| placed.map(|p| p.position))
        };
        let mut editor = match &step.action {
            StepAction::Adjust(own) => Some(
                (self.step_tree.editor.clone())
                    .filter(|editor| editor.is_of(index, own))
                    .unwrap_or_else(|| StepEditor::of(index, own, factor)),
            ),
            _ => None,
        };
        let block_lengths = match &step.action {
            StepAction::Adjust(own) => match **own {
                Adjustment::Cells { block, .. } => document.model.block(block),
                _ => None,
            },
            _ => None,
        }
        .map_or([0.0; 12], |block| self.edge_lengths(block));
        let mut mark_editor = match &step.action {
            StepAction::Mark(own) => Some(
                (self.step_tree.mark_editor.clone())
                    .filter(|editor| editor.is_of(index, own))
                    .unwrap_or_else(|| MarkEditor::of(index, own, factor)),
            ),
            _ => None,
        };
        let patches = self.scene.patch_names();
        let groups = Self::known_groups(&document.model);
        let mut problems = Vec::new();
        let (mut is_open, mut typed) = (true, None);
        super::side_panel::dialog_frame(
            ctx,
            dock,
            title,
            egui::Id::new("step_dialog"),
            &mut is_open,
            egui::Align2::RIGHT_BOTTOM,
            |ui| {
                crate::ui::help::window_area(ui, help::step_tree::STEP);
                if let Some(standing) = standing {
                    ui.colored_label(ui.visuals().warn_fg_color, standing.resolve());
                }
                if let Some(deed) = deed {
                    ui.label(deed.resolve());
                    return;
                }
                if let Some(editor) = &mut editor {
                    let rows = BuildRows {
                        key: format!("step.{index}"),
                        model: &document.model,
                        factor,
                        unit: &unit,
                    };
                    let (changed, told) = editor.show(ui, &rows, &block_lengths);
                    typed = changed.map(|new| Typed::Adjust(Box::new(new)));
                    problems = told;
                    return;
                }
                if let Some(editor) = &mut mark_editor {
                    let rows = BuildRows {
                        key: format!("step.{index}"),
                        model: &document.model,
                        factor,
                        unit: &unit,
                    };
                    let (changed, told) = editor.show(ui, &rows, &patches, &groups);
                    typed = changed.map(|new| Typed::Mark(Box::new(new)));
                    problems = told;
                    return;
                }
                if let StepAction::Relate(relate) = &step.action {
                    let rows = BuildRows {
                        key: format!("step.{index}"),
                        model: &document.model,
                        factor,
                        unit: &unit,
                    };
                    let changed = relate_rows(ui, &rows, relate);
                    typed = changed.map(|new| Typed::Relate(Box::new(new)));
                    return;
                }
                egui::Grid::new(("step_rows", index))
                    .num_columns(2)
                    .spacing([8.0, 6.0])
                    .min_col_width(NAME_WIDTH)
                    .show(ui, |ui| {
                        for (corner_index, corner) in step.action.corners().iter().enumerate() {
                            ui.label(point_label(corner.point, None));
                            let at = position_of(corner.point, corner.placed.as_ref());
                            ui.horizontal(|ui| match (&corner.placed, at) {
                                (Some(placed), Some(at)) => {
                                    let key = format!("step.{index}.{corner_index}");
                                    if let Some((axis, input)) =
                                        placed_fields(ui, &key, at / factor, placed, &unit)
                                    {
                                        typed = Some(Typed::Coordinate(corner_index, axis, input));
                                    }
                                }
                                _ => {
                                    ui.weak(text_src::label(labels::step_tree::PICKED));
                                }
                            });
                            ui.end_row();
                        }
                        if let (StepAction::Extrude { depth, .. }, Some((count, link))) =
                            (&step.action, &along)
                        {
                            ui.label(text_src::label(labels::extrude::DEPTH))
                                .help(help::extrude::DEPTH);
                            ui.horizontal(|ui| {
                                let input = typed_number(
                                    ui,
                                    &format!("step.{index}.depth"),
                                    depth.value / factor,
                                    depth.expression.as_deref(),
                                    POSITION_FIELD_WIDTH,
                                    FieldUnit::Length,
                                );
                                typed = input.map(Typed::Depth).or(typed.take());
                                ui.weak(&unit);
                            });
                            ui.end_row();
                            ui.label(text_src::label(labels::extrude::CELLS_ALONG))
                                .help(help::extrude::CELLS_ALONG);
                            let input = typed_number(
                                ui,
                                &format!("step.{index}.along"),
                                f64::from(*count),
                                link.as_deref(),
                                POSITION_FIELD_WIDTH,
                                FieldUnit::Plain,
                            );
                            typed = input.map(Typed::Along).or(typed.take());
                            ui.end_row();
                        }
                        if let StepAction::Transform(transform) = &step.action {
                            let shown = ShownTransform {
                                key: &format!("step.{index}"),
                                transform,
                                pivot: step.made.pivot,
                                tool_axes: None,
                                has_step: true,
                            };
                            let fields = &mut TotalFields::default();
                            typed = transform_rows(ui, &shown, factor, &unit, fields)
                                .map(Typed::Change)
                                .or(typed.take());
                        }
                        if let StepAction::Build(build) = &step.action {
                            let rows = BuildRows {
                                key: format!("step.{index}"),
                                model: &document.model,
                                factor,
                                unit: &unit,
                            };
                            let changed = rows.show(ui, build);
                            typed = changed
                                .map(|build| Typed::Build(Box::new(build)))
                                .or(typed.take());
                        }
                        let Some((cells, links)) = &cells else {
                            return;
                        };
                        for direction in 0..3 {
                            ui.label(
                                Message::new(labels::step_tree::CELLS)
                                    .with("direction", format!("x{}", direction + 1))
                                    .resolve(),
                            );
                            let input = typed_number(
                                ui,
                                &format!("step.{index}.cells.{direction}"),
                                f64::from(cells[direction]),
                                links[direction].as_deref(),
                                POSITION_FIELD_WIDTH,
                                FieldUnit::Plain,
                            );
                            if let Some(input) = input {
                                typed = Some(Typed::Cells(direction, input));
                            }
                            ui.end_row();
                        }
                    });
            },
        );
        self.step_tree.editor = editor.filter(|_| is_open);
        self.step_tree.mark_editor = mark_editor.filter(|_| is_open);
        for problem in problems {
            self.notices.post(Severity::Warning, problem);
        }
        if !is_open {
            self.step_tree.open = None;
        }
        if let Some(typed) = typed {
            self.take_typed(index, typed);
        }
    }
}

/// The x, y and z fields of a point a step places (`at` in the shown unit); the axis and
/// what was typed, once one is left.
pub(super) fn placed_fields(
    ui: &mut egui::Ui,
    key: &str,
    at: DVec3,
    placed: &Placed,
    unit: &str,
) -> Option<(usize, FieldInput)> {
    let mut typed = None;
    for (axis, name) in ["x", "y", "z"].into_iter().enumerate() {
        ui.label(
            egui::RichText::new(name).color(crate::viewport::gizmos::axes::axis_colour(
                mesh_model::Axis::ALL[axis],
            )),
        );
        let input = typed_number(
            ui,
            &format!("{key}.{name}"),
            at[axis],
            placed.expressions[axis].as_deref(),
            POSITION_FIELD_WIDTH,
            FieldUnit::Length,
        );
        if let Some(input) = input {
            typed = Some((axis, input));
        }
    }
    ui.weak(unit);
    typed
}
