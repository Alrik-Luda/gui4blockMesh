//! The app's undo history: model edits and selection changes in one order.
//!
//! Model edits are the steps of [`mesh_model::History`], which stores each edit's commands
//! with their exact inverses. This history keeps the order of those steps among the
//! selection steps, so `Ctrl+Z` goes back through both as they happened.
//!
//! Selection changes are folded per run: consecutive selection changes, with no model edit or
//! undo between them, are one step that holds only the last change. Undoing it brings back
//! the selection from before that last change (a misclick that lost a large selection); the
//! next undo goes to what came before the run. There is no undo click by click.
//!
//! The history also knows whether the model differs from the file last read or written
//! ([`EditHistory::is_modified`]): each model step gets a serial number, and the model is
//! unmodified while the newest applied step is the one that was current at the last export.
//!
//! It keeps at most a set number of steps ([`EditHistory::set_limit`], default 100 from the
//! user settings); the oldest are forgotten. The list of its steps ([`EditHistory::labels`],
//! [`EditHistory::position`]) is what the History window shows to jump to any of them.

use mesh_model::{BlockMeshModel, History, ModelCommand, StepError};

use super::steps::{Step, StepTree};
use crate::selection::Selection;
use text_src::{Message, StatusId, status};

/// One step of the history.
#[derive(Clone, Debug)]
enum HistoryEntry {
    /// A step of the model history; `serial` tells model states apart for
    /// [`EditHistory::is_modified`].
    Model {
        /// Unique number of the step, counting from 1 (0 is the model as opened).
        serial: u64,
        /// What the step did ("Move points").
        label: Message<StatusId>,
        /// A selection change bundled with the edit (a right-click that picked the faces it
        /// acts on): the selection before and after, brought back by undo and redo.
        selection_change: Option<Box<(Selection, Selection)>>,
        /// The step tree before and after.
        trees: Box<(StepTree, StepTree)>,
        /// The whole model before and after, for a step that made it again from the step
        /// tree; `None` for one the model history holds as commands.
        models: Option<Box<(BlockMeshModel, BlockMeshModel)>>,
    },
    /// The last selection change of a run: the selection before and after it.
    Selection {
        /// The selection undo brings back.
        before: Box<Selection>,
        /// The selection redo brings back.
        after: Box<Selection>,
    },
}

/// What an undo or redo did.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UndoOutcome {
    /// The step's name ("Move points", "Selection").
    pub label: Message<StatusId>,
    /// True if the model changed (the scene and the check must be refreshed); false for a
    /// selection step.
    pub is_model_changed: bool,
}

/// Undo and redo of model edits and selection changes, in the order they happened.
#[derive(Clone, Debug)]
pub struct EditHistory {
    /// The model steps with their commands and inverses.
    model_history: History,
    /// Steps that can be undone, oldest first.
    undo_entries: Vec<HistoryEntry>,
    /// Steps that were undone and can be redone, the next one last.
    redo_entries: Vec<HistoryEntry>,
    /// The selection as this history last saw it; a different selection is a change.
    recorded_selection: Selection,
    /// True while selection changes fold into the newest step: until a model edit, an undo
    /// or a redo.
    is_selection_run_open: bool,
    /// The serial number the next model step gets.
    next_serial: u64,
    /// The serial of the model state last read or written (0: as opened).
    saved_serial: u64,
    /// The serial of the model state below the oldest kept step: 0, or the newest model
    /// step forgotten because of the limit.
    base_serial: u64,
    /// How many steps are kept at most.
    limit: usize,
    /// The selection before a change that is held to be bundled with the next edit.
    held_before: Option<Selection>,
    /// The steps the model was made with.
    steps: StepTree,
}

impl HistoryEntry {
    /// The label shown for the step.
    fn label(&self) -> Message<StatusId> {
        match self {
            HistoryEntry::Model { label, .. } => label.clone(),
            HistoryEntry::Selection { .. } => Message::new(status::step::SELECTION),
        }
    }
}

impl Default for EditHistory {
    /// An empty history with nothing selected.
    fn default() -> Self {
        Self::new(&Selection::default())
    }
}

impl EditHistory {
    /// An empty history for a model just opened with `selection` (usually empty).
    pub fn new(selection: &Selection) -> Self {
        Self {
            model_history: History::new(),
            undo_entries: Vec::new(),
            redo_entries: Vec::new(),
            recorded_selection: selection.clone(),
            is_selection_run_open: false,
            next_serial: 1,
            saved_serial: 0,
            base_serial: 0,
            limit: project_storage::DEFAULT_HISTORY_LIMIT,
            held_before: None,
            steps: StepTree::default(),
        }
    }

    /// Keeps at most `limit` steps (at least one), forgetting the oldest ones now if needed.
    pub fn set_limit(&mut self, limit: usize) {
        self.limit = limit.max(1);
        self.trim_to_limit();
    }

    /// Adds an undoable step and forgets the oldest steps beyond the limit.
    fn push_undo(&mut self, entry: HistoryEntry) {
        self.undo_entries.push(entry);
        self.trim_to_limit();
    }

    /// Forgets the oldest steps while there are more than the limit.
    fn trim_to_limit(&mut self) {
        while self.undo_entries.len() > self.limit {
            if let HistoryEntry::Model { serial, models, .. } = self.undo_entries.remove(0) {
                if models.is_none() {
                    self.model_history.forget_oldest();
                }
                self.base_serial = serial;
            }
        }
    }

    /// The labels of all steps: the done ones oldest first, then the undone ones in the order
    /// redo would bring them back. The first [`EditHistory::position`] of them are done.
    pub fn labels(&self) -> Vec<Message<StatusId>> {
        self.undo_entries
            .iter()
            .chain(self.redo_entries.iter().rev())
            .map(HistoryEntry::label)
            .collect()
    }

    /// How many steps are kept at most.
    pub fn limit(&self) -> usize {
        self.limit
    }

    /// How many of the [`EditHistory::labels`] are done: the current position in the list.
    pub fn position(&self) -> usize {
        self.undo_entries.len()
    }

    /// The label of the step undo would undo next.
    pub fn next_undo_label(&self) -> Option<Message<StatusId>> {
        self.undo_entries.last().map(HistoryEntry::label)
    }

    /// The label of the step redo would redo next.
    pub fn next_redo_label(&self) -> Option<Message<StatusId>> {
        self.redo_entries.last().map(HistoryEntry::label)
    }

    /// The serial of the current model state: that of the newest model step not undone, or
    /// 0 for the model as opened.
    fn current_serial(&self) -> u64 {
        self.undo_entries
            .iter()
            .rev()
            .find_map(|entry| match entry {
                HistoryEntry::Model { serial, .. } => Some(*serial),
                HistoryEntry::Selection { .. } => None,
            })
            .unwrap_or(self.base_serial)
    }

    /// Forgets the undone steps: something new was done.
    fn forget_redo(&mut self) {
        self.redo_entries.clear();
        self.model_history.forget_redo();
    }

    /// Records a change of the selection to `current`, if it differs from the selection last
    /// seen. Within an open run the newest step is replaced, so only the last change of a run
    /// is kept. Called once per frame and before every model edit and undo.
    pub fn note_selection(&mut self, current: &Selection) {
        if *current == self.recorded_selection {
            return;
        }
        let recorded = self.recorded_selection.clone();
        self.release_held_selection(&recorded);
        let before = std::mem::replace(&mut self.recorded_selection, current.clone());
        let entry = HistoryEntry::Selection {
            before: Box::new(before),
            after: Box::new(current.clone()),
        };
        let is_folded = self.is_selection_run_open
            && matches!(
                self.undo_entries.last(),
                Some(HistoryEntry::Selection { .. })
            );
        if is_folded {
            *self.undo_entries.last_mut().expect("checked above") = entry;
        } else {
            self.push_undo(entry);
        }
        self.is_selection_run_open = true;
        self.forget_redo();
    }

    /// Takes `current` as seen without making it a step yet: the change from the selection
    /// seen before is held and bundled with the next edit (undoing that edit brings the old
    /// selection back too). A right-click that picks the faces its menu acts on does this.
    pub fn hold_selection(&mut self, current: &Selection) {
        if *current == self.recorded_selection {
            return;
        }
        if self.held_before.is_none() {
            self.held_before = Some(self.recorded_selection.clone());
        }
        self.recorded_selection = current.clone();
    }

    /// Ends a held selection change without an edit (the menu was closed): it becomes an
    /// ordinary selection step, from the selection before it to `current`.
    pub fn release_held_selection(&mut self, current: &Selection) {
        let Some(before) = self.held_before.take() else {
            return;
        };
        if before == *current {
            return;
        }
        self.push_undo(HistoryEntry::Selection {
            before: Box::new(before),
            after: Box::new(current.clone()),
        });
        self.is_selection_run_open = false;
        self.forget_redo();
    }

    /// Drops a held selection change as if it never happened: the selection seen is the one
    /// from before it again (an edit that was to take it along failed).
    pub fn cancel_held_selection(&mut self) {
        if let Some(before) = self.held_before.take() {
            self.recorded_selection = before;
        }
    }

    /// Applies `commands` to `model` as one undoable step called `label`. A selection change
    /// not yet noted is recorded first; afterwards the selection drops the points the edit
    /// removed.
    ///
    /// # Errors
    /// [`StepError`] if a command fails; the model and the history are then unchanged.
    pub fn execute(
        &mut self,
        model: &mut BlockMeshModel,
        selection: &mut Selection,
        label: Message<StatusId>,
        commands: Vec<ModelCommand>,
    ) -> Result<(), StepError> {
        self.execute_steps(model, selection, label, commands, Vec::new())
    }

    /// [`Self::execute`] of `commands` that carried out `new_steps` of the step tree. An edit
    /// without steps starts the tree afresh from the model it leaves: it could not be done
    /// again.
    ///
    /// # Errors
    /// As [`Self::execute`].
    pub fn execute_steps(
        &mut self,
        model: &mut BlockMeshModel,
        selection: &mut Selection,
        label: Message<StatusId>,
        commands: Vec<ModelCommand>,
        new_steps: Vec<Step>,
    ) -> Result<(), StepError> {
        self.note_selection(selection);
        let after = if new_steps.is_empty() {
            StepTree::default()
        } else {
            self.steps.with_new(model, new_steps)
        };
        self.model_history
            .execute(model, label.id().key(), commands)?;
        self.push_model_entry(model, selection, label, after, None);
        Ok(())
    }

    /// Takes `redone`, a changed step tree and the model its steps make ([`StepTree::redone`]):
    /// `model` becomes that one, as one undoable step called `label`.
    pub fn carry_out_again(
        &mut self,
        model: &mut BlockMeshModel,
        selection: &mut Selection,
        label: Message<StatusId>,
        redone: (StepTree, BlockMeshModel),
    ) {
        self.note_selection(selection);
        let (after, made) = redone;
        let before = std::mem::replace(model, made);
        self.model_history.forget_redo();
        let models = Some(Box::new((before, model.clone())));
        self.push_model_entry(model, selection, label, after, models);
    }

    /// Takes over the steps read with the model from its file.
    pub fn start_with_steps(&mut self, steps: StepTree) {
        self.steps = steps;
    }

    /// The steps the model was made with.
    pub fn steps(&self) -> &StepTree {
        &self.steps
    }

    /// Notes a model edit just done: its undo entry, the step tree `after` it, and the
    /// selection with what it still has.
    fn push_model_entry(
        &mut self,
        model: &BlockMeshModel,
        selection: &mut Selection,
        label: Message<StatusId>,
        after: StepTree,
        models: Option<Box<(BlockMeshModel, BlockMeshModel)>>,
    ) {
        let before = std::mem::replace(&mut self.steps, after.clone());
        self.redo_entries.clear();
        let held_before = self.held_before.take();
        self.settle_selection(model, selection);
        self.push_undo(HistoryEntry::Model {
            serial: self.next_serial,
            label,
            selection_change: held_before.map(|before| Box::new((before, selection.clone()))),
            trees: Box::new((before, after)),
            models,
        });
        self.next_serial += 1;
        self.is_selection_run_open = false;
    }

    /// Keeps only selected points and reference planes and axes that still exist, and
    /// records the result as seen.
    fn settle_selection(&mut self, model: &BlockMeshModel, selection: &mut Selection) {
        selection.retain_points(|point| model.vertex(point).is_some());
        let references = &model.settings().references;
        selection.retain_references(|name| references.iter().any(|r| r.name == name));
        self.recorded_selection = selection.clone();
    }

    /// True if undo would do something: a step to undo, or a selection change not yet noted
    /// (which is noted and then undone).
    pub fn can_undo(&self, current: &Selection) -> bool {
        !self.undo_entries.is_empty() || *current != self.recorded_selection
    }

    /// True if there is an undone step to redo (a selection change not yet noted would
    /// forget it, so there is none then).
    pub fn can_redo(&self, current: &Selection) -> bool {
        !self.redo_entries.is_empty() && *current == self.recorded_selection
    }

    /// Undoes the newest step: a model edit, or the last change of a selection run. `None`
    /// if there is nothing to undo.
    pub fn undo(
        &mut self,
        model: &mut BlockMeshModel,
        selection: &mut Selection,
    ) -> Option<UndoOutcome> {
        self.note_selection(selection);
        let recorded = self.recorded_selection.clone();
        self.release_held_selection(&recorded);
        let entry = self.undo_entries.pop()?;
        self.is_selection_run_open = false;
        let outcome = match &entry {
            HistoryEntry::Model {
                selection_change,
                trees,
                models,
                ..
            } => {
                match models {
                    Some(models) => *model = models.0.clone(),
                    None => {
                        self.model_history
                            .undo(model)
                            .expect("each model entry has a model step");
                    }
                }
                self.steps = trees.0.clone();
                let label = entry.label();
                if let Some(change) = selection_change {
                    *selection = change.0.clone();
                }
                UndoOutcome {
                    label,
                    is_model_changed: true,
                }
            }
            HistoryEntry::Selection { before, .. } => {
                *selection = (**before).clone();
                UndoOutcome {
                    label: Message::new(status::step::SELECTION),
                    is_model_changed: false,
                }
            }
        };
        self.redo_entries.push(entry);
        self.settle_selection(model, selection);
        Some(outcome)
    }

    /// Redoes the newest undone step. `None` if there is nothing to redo.
    pub fn redo(
        &mut self,
        model: &mut BlockMeshModel,
        selection: &mut Selection,
    ) -> Option<UndoOutcome> {
        self.note_selection(selection);
        let entry = self.redo_entries.pop()?;
        self.is_selection_run_open = false;
        let outcome = match &entry {
            HistoryEntry::Model {
                selection_change,
                trees,
                models,
                ..
            } => {
                match models {
                    Some(models) => *model = models.1.clone(),
                    None => {
                        self.model_history
                            .redo(model)
                            .expect("each undone model entry has an undone model step");
                    }
                }
                self.steps = trees.1.clone();
                let label = entry.label();
                if let Some(change) = selection_change {
                    *selection = change.1.clone();
                }
                UndoOutcome {
                    label,
                    is_model_changed: true,
                }
            }
            HistoryEntry::Selection { after, .. } => {
                *selection = (**after).clone();
                UndoOutcome {
                    label: Message::new(status::step::SELECTION),
                    is_model_changed: false,
                }
            }
        };
        self.undo_entries.push(entry);
        self.settle_selection(model, selection);
        Some(outcome)
    }

    /// True if the model differs from the file it was last read from or written to.
    pub fn is_modified(&self) -> bool {
        self.current_serial() != self.saved_serial
    }

    /// The model was just written: the current state is the saved one. Undo stays possible
    /// past this point; undoing then makes the model modified again.
    pub fn mark_saved(&mut self) {
        self.saved_serial = self.current_serial();
    }

    /// The model holds work that no file has: restored from an autosave. It counts as
    /// modified until the next [`EditHistory::mark_saved`], whatever is undone.
    pub fn mark_unsaved(&mut self) {
        self.saved_serial = u64::MAX;
    }
}

#[cfg(test)]
mod tests {
    use glam::DVec3;
    use mesh_model::{Vertex, VertexId};

    use super::*;
    use crate::selection::ElementKind;

    /// A model with points 0 and 1, and an empty history for it.
    fn two_points() -> (BlockMeshModel, EditHistory, Selection) {
        let mut model = BlockMeshModel::new();
        let mut setup = History::new();
        let commands = (0..2)
            .map(|i| {
                let id = model.allocate_vertex_id();
                ModelCommand::add_vertex(id, Vertex::at(DVec3::X * i as f64))
            })
            .collect();
        setup.execute(&mut model, "setup", commands).unwrap();
        let selection = Selection::default();
        (model, EditHistory::new(&selection), selection)
    }

    /// Commands that move point `id` to `to`.
    fn move_to(model: &BlockMeshModel, id: u64, to: DVec3) -> Vec<ModelCommand> {
        let mut vertex = model.vertex(VertexId(id)).unwrap().clone();
        vertex.world_position = to;
        vec![ModelCommand::set_vertex(VertexId(id), vertex)]
    }

    /// A selection of the points `ids`.
    fn points(ids: &[u64]) -> Selection {
        let mut selection = Selection::default();
        for id in ids {
            selection.add(ElementKind::Point, &[VertexId(*id)]);
        }
        selection
    }

    #[test]
    fn a_run_of_selection_changes_undoes_only_its_last_change() {
        let (mut model, mut history, _) = two_points();
        let mut selection = Selection::default();
        for ids in [&[0][..], &[0, 1], &[1]] {
            selection = points(ids);
            history.note_selection(&selection);
        }
        let outcome = history.undo(&mut model, &mut selection).unwrap();
        assert_eq!(outcome.label, Message::new(status::step::SELECTION));
        assert!(!outcome.is_model_changed);
        assert_eq!(
            selection,
            points(&[0, 1]),
            "the selection before the last change"
        );
        assert!(
            history.undo(&mut model, &mut selection).is_none(),
            "the run was one step"
        );
        history.redo(&mut model, &mut selection).unwrap();
        assert_eq!(selection, points(&[1]));
    }

    #[test]
    fn model_steps_and_selection_runs_undo_in_the_order_they_happened() {
        let (mut model, mut history, _) = two_points();
        let mut selection = points(&[0]);
        let commands = move_to(&model, 0, DVec3::Y);
        history
            .execute(
                &mut model,
                &mut selection,
                Message::new(status::step::MOVE_POINTS),
                commands,
            )
            .unwrap();
        assert!(history.is_modified());
        selection = points(&[1]);
        history.note_selection(&selection);

        assert_eq!(
            history.undo(&mut model, &mut selection).unwrap().label,
            Message::new(status::step::SELECTION)
        );
        assert_eq!(selection, points(&[0]));
        let outcome = history.undo(&mut model, &mut selection).unwrap();
        assert_eq!(outcome.label, Message::new(status::step::MOVE_POINTS));
        assert!(outcome.is_model_changed);
        assert_eq!(
            model.vertex(VertexId(0)).unwrap().world_position,
            DVec3::ZERO
        );
        assert!(!history.is_modified());
        assert_eq!(
            history.undo(&mut model, &mut selection).unwrap().label,
            Message::new(status::step::SELECTION),
            "the selection change made before the move"
        );
        assert!(selection.is_empty());

        history.redo(&mut model, &mut selection).unwrap();
        history.redo(&mut model, &mut selection).unwrap();
        assert_eq!(model.vertex(VertexId(0)).unwrap().world_position, DVec3::Y);
        assert!(history.is_modified());
    }

    #[test]
    fn a_new_change_after_an_undo_forgets_the_redo_steps() {
        let (mut model, mut history, mut selection) = two_points();
        let commands = move_to(&model, 1, DVec3::Z);
        history
            .execute(
                &mut model,
                &mut selection,
                Message::new(status::step::MOVE_POINTS),
                commands,
            )
            .unwrap();
        history.undo(&mut model, &mut selection).unwrap();
        assert!(history.can_redo(&selection));
        selection = points(&[0]);
        assert!(
            !history.can_redo(&selection),
            "a pending change ends the redo"
        );
        history.note_selection(&selection);
        assert!(history.redo(&mut model, &mut selection).is_none());
        assert_eq!(model.vertex(VertexId(1)).unwrap().world_position, DVec3::X);
    }

    #[test]
    fn a_removed_point_leaves_the_selection() {
        let (mut model, mut history, _) = two_points();
        let mut selection = points(&[0, 1]);
        history
            .execute(
                &mut model,
                &mut selection,
                crate::editing::test_step("Delete points"),
                vec![ModelCommand::RemoveVertex { id: VertexId(1) }],
            )
            .unwrap();
        assert_eq!(selection, points(&[0]));
        history.undo(&mut model, &mut selection).unwrap();
        assert!(model.vertex(VertexId(1)).is_some());
        assert_eq!(
            selection,
            points(&[0]),
            "undoing the removal does not reselect it"
        );
        assert_eq!(
            history.undo(&mut model, &mut selection).unwrap().label,
            Message::new(status::step::SELECTION)
        );
        assert!(selection.is_empty());
    }

    #[test]
    fn saving_and_undoing_past_it_marks_the_model_modified_again() {
        let (mut model, mut history, mut selection) = two_points();
        assert!(!history.is_modified());
        let commands = move_to(&model, 0, DVec3::Y);
        history
            .execute(
                &mut model,
                &mut selection,
                Message::new(status::step::MOVE_POINTS),
                commands,
            )
            .unwrap();
        history.mark_saved();
        assert!(!history.is_modified());
        history.undo(&mut model, &mut selection).unwrap();
        assert!(history.is_modified());
        history.redo(&mut model, &mut selection).unwrap();
        assert!(!history.is_modified());
    }

    #[test]
    fn a_failing_edit_changes_nothing() {
        let (mut model, mut history, mut selection) = two_points();
        let error = history.execute(
            &mut model,
            &mut selection,
            crate::editing::test_step("Add point"),
            vec![ModelCommand::add_vertex(
                VertexId(0),
                Vertex::at(DVec3::ONE),
            )],
        );
        assert!(error.is_err());
        assert!(!history.can_undo(&selection));
        assert!(!history.is_modified());
    }

    #[test]
    fn the_history_keeps_only_its_limit_and_still_knows_the_model_is_modified() {
        let (mut model, mut history, mut selection) = two_points();
        history.set_limit(3);
        for k in 1..=5 {
            let commands = move_to(&model, 0, DVec3::Y * k as f64);
            history
                .execute(
                    &mut model,
                    &mut selection,
                    crate::editing::test_step(&format!("Move {k}")),
                    commands,
                )
                .unwrap();
        }
        assert_eq!(
            history
                .labels()
                .iter()
                .map(Message::resolve)
                .collect::<Vec<_>>(),
            ["Move 3", "Move 4", "Move 5"]
        );
        for _ in 0..3 {
            history.undo(&mut model, &mut selection).unwrap();
        }
        assert!(history.undo(&mut model, &mut selection).is_none());
        assert_eq!(
            model.vertex(VertexId(0)).unwrap().world_position,
            DVec3::Y * 2.0
        );
        assert!(
            history.is_modified(),
            "the oldest kept state is not the file as opened"
        );
        assert_eq!(history.position(), 0);
        assert_eq!(
            history.next_redo_label(),
            Some(crate::editing::test_step("Move 3"))
        );
    }

    #[test]
    fn the_labels_list_done_steps_then_undone_ones_in_redo_order() {
        let (mut model, mut history, mut selection) = two_points();
        for k in 1..=3 {
            let commands = move_to(&model, 1, DVec3::Z * k as f64);
            history
                .execute(
                    &mut model,
                    &mut selection,
                    crate::editing::test_step(&format!("Move {k}")),
                    commands,
                )
                .unwrap();
        }
        history.undo(&mut model, &mut selection).unwrap();
        history.undo(&mut model, &mut selection).unwrap();
        assert_eq!(
            history
                .labels()
                .iter()
                .map(Message::resolve)
                .collect::<Vec<_>>(),
            ["Move 1", "Move 2", "Move 3"]
        );
        assert_eq!(history.position(), 1);
        assert_eq!(
            history.next_undo_label(),
            Some(crate::editing::test_step("Move 1"))
        );
        assert_eq!(
            history.next_redo_label(),
            Some(crate::editing::test_step("Move 2"))
        );
    }

    #[test]
    fn a_held_selection_change_is_undone_together_with_the_next_edit() {
        let (mut model, mut history, _) = two_points();
        let mut selection = points(&[0]);
        history.note_selection(&selection);
        selection = points(&[1]);
        history.hold_selection(&selection);
        let commands = move_to(&model, 1, DVec3::Y);
        history
            .execute(
                &mut model,
                &mut selection,
                Message::new(status::step::MOVE_POINTS),
                commands,
            )
            .unwrap();
        history.undo(&mut model, &mut selection).unwrap();
        assert_eq!(selection, points(&[0]), "one undo: the edit and the pick");
        assert_eq!(model.vertex(VertexId(1)).unwrap().world_position, DVec3::X);
        history.redo(&mut model, &mut selection).unwrap();
        assert_eq!(selection, points(&[1]));

        selection = points(&[0]);
        history.hold_selection(&selection);
        history.release_held_selection(&selection);
        assert_eq!(
            history.undo(&mut model, &mut selection).unwrap().label,
            Message::new(status::step::SELECTION),
            "a held change without an edit is a step of its own"
        );
        assert_eq!(selection, points(&[1]));
    }
}
