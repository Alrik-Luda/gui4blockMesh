//! The step tree in the app: the panel on the left with every step and what builds on it,
//! its right-click menu (suppress, unsuppress, hide), and the dialog a step opens in.
//!
//! The rows ([`super::step_rows`]) are the steps of [`crate::editing::steps`], as a tree or as
//! a list. A click opens a step as if its tool had just run: what it made is selected, and its
//! dialog shows its values. A new value carries all steps out again.
//!
//! With the tree on, an edit that is no step is refused where all edits pass.

mod dialog;

use std::collections::BTreeSet;
use std::sync::Arc;

use diagnostics::Severity;
use mesh_model::{BlockMeshModel, VertexId};
use text_src::{Message, ReportId, StatusId, help, labels, report, status};

pub(super) use self::dialog::{Typed, placed_fields};
use super::ViewportApp;
use super::step_adjustments::{StepEditor, adjustment_text};
use super::step_builds::build_text;
use super::step_marks::{MarkEditor, mark_text};
use super::step_moves::transform_text;
use super::step_relations::relate_text;
use super::step_rows::{LaidOut, TreeRow};
use crate::editing::steps::{Origin, Step, StepAction, StepOutcome, StepTree, picks_text};
use crate::selection::{ElementKind, Selection};
use crate::ui::help::HelpHover;
use crate::viewport::scene::{HiddenElements, point_label};

/// The panel's width when it first opens, in points.
const PANEL_WIDTH: f32 = 300.0;
/// The narrowest and widest the panel can be dragged, in points.
const PANEL_WIDTHS: std::ops::RangeInclusive<f32> = 160.0..=640.0;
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
        let n = self.history.edits.steps().steps().len();
        self.step_tree.hidden.retain(|index| *index < n);
        self.step_tree.open = self.step_tree.open.filter(|index| *index < n);
    }

    /// What the hidden steps made.
    pub(super) fn hidden_elements(&self) -> HiddenElements {
        let mut hidden = HiddenElements::default();
        let steps = self.history.edits.steps().steps();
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
        row_text(self.history.edits.steps(), index)
    }

    /// Opens step `index` as if its tool had just run: what it made is selected (nothing, if
    /// it is not carried out or hidden), and its dialog opens.
    pub(super) fn open_step(&mut self, index: usize) {
        let Some(step) = self.history.edits.steps().steps().get(index).cloned() else {
            return;
        };
        self.close_tool_windows();
        self.step_tree.open = Some(index);
        if step.outcome == StepOutcome::Active && !self.step_tree.hidden.contains(&index) {
            let model = self.document.as_ref().map(|document| &document.model);
            let mut elements = model
                .map_or_else(Vec::new, |m| step.elements(m))
                .into_iter();
            self.pick.selection.clear();
            if let Some((kind, first)) = elements.next() {
                self.select_explicitly(kind, &first);
            }
            for (kind, more) in elements {
                for key in &more {
                    self.pick.selection.add(kind, key);
                }
            }
            self.select_references_of(index);
        } else {
            self.pick.selection.clear();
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
            let picked = self.pick.selection.explicit(kind);
            if picked.iter().any(|key| !shown.contains(key)) {
                self.pick.selection = Selection::default();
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
        let before = self.history.edits.steps().clone();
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
        self.messages.notices.post(Severity::Note, message);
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
        self.history.edits.carry_out_again(
            &mut document.model,
            &mut self.pick.selection,
            label,
            redone,
        );
        self.refresh_after_model_change();
        true
    }

    /// Says why step `index` keeps its old values.
    fn note_not_changed(&mut self, index: usize, reason: Message<ReportId>) {
        self.messages.notices.post(
            Severity::Error,
            numbered(
                report::steps::NOT_CHANGED,
                self.history.edits.steps(),
                index,
            )
            .with_text("reason", reason),
        );
    }

    /// The panel on the left with the step tree; call before the side panel and the view, so
    /// that they get the rest of the window.
    pub(super) fn show_step_tree(&mut self, ui: &mut egui::Ui) {
        if self.document.is_none() {
            return;
        }
        self.forget_undone_steps();
        self.lay_out_steps();
        let mut choice = None;
        let mut is_list = self.side_panel.is_step_list;
        // The side panel takes the left while the controls are on the right.
        let panel = if self
            .settings
            .session
            .settings()
            .viewport
            .has_controls_on_right
        {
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
                let tree = self.history.edits.steps();
                if tree.steps().is_empty() && !tree.has_opened_elements() {
                    ui.label(
                        egui::RichText::new(text_src::label(labels::step_tree::NO_STEPS)).weak(),
                    );
                    ui.allocate_space(ui.available_size());
                    return;
                }
                choice = self.show_step_rows(ui, tree, is_list);
            });
        self.side_panel.is_step_list = is_list;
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
}
