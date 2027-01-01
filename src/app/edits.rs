//! How an edit reaches the model: [`ViewportApp::apply_steps`] is the only way, and everything
//! that follows from a changed model is refreshed after it.

use super::ViewportApp;
use crate::editing::delete::commands_to_delete;
use crate::editing::steps::{StepAction, StepTree};
use crate::project::check_reports;
use crate::selection::{ElementKind, Selection};
use crate::viewport::scene::Highlight;
use diagnostics::{Report, ReportSource, Severity};
use text_src::{Message, StatusId, report};

impl ViewportApp {
    /// Takes over the `steps` of the file just opened, or makes its elements steps.
    pub(crate) fn start_with_steps(&mut self, steps: StepTree, model: &mesh_model::BlockMeshModel) {
        let steps = steps.or_file_as_steps(model);
        self.history.edits.start_with_steps(steps);
    }

    /// Applies steps of the step tree just worked out as one undoable step called `label`
    /// that also makes `selection_after` the selection, then redraws the model and checks it
    /// again: the entry point of every editing tool. The relations and locks had their say
    /// when the steps were worked out. Returns false, with a notice, if a command fails;
    /// nothing changes then.
    pub(crate) fn apply_steps(
        &mut self,
        label: Message<StatusId>,
        new: crate::editing::steps::NewSteps,
        selection_after: Selection,
    ) -> bool {
        // An edit that is no step would be lost when the steps are carried out again.
        if self.is_busy() || new.steps.is_empty() {
            return false;
        }
        let is_done = self.with_selection_after(selection_after, |app| {
            app.execute_steps(label, new.commands, new.steps)
        });
        if is_done {
            self.post_told(&new.told);
        }
        is_done
    }

    /// Runs `commands`, which carry out `steps`, on the open model as one undo step; false,
    /// with a notice, if one fails.
    pub(super) fn execute_steps(
        &mut self,
        label: Message<StatusId>,
        commands: Vec<mesh_model::ModelCommand>,
        steps: Vec<crate::editing::steps::Step>,
    ) -> bool {
        let Some(document) = &mut self.document else {
            return false;
        };
        let result = self.history.edits.execute_steps(
            &mut document.model,
            &mut self.pick.selection,
            label.clone(),
            commands,
            steps,
        );
        let Err(error) = result else {
            self.refresh_after_model_change();
            return true;
        };
        let message = Message::new(report::program::EDIT_FAILED)
            .with_text("label", label)
            .with_text("error", error.message());
        self.messages.notices.post(Severity::Error, message.clone());
        self.messages
            .reports
            .push(Report::new(Severity::Error, ReportSource::Program, message));
        false
    }

    /// Runs `edit` with `selection_after` as the selection, bundled into its undo step; the
    /// selection from before stays if the edit is not done.
    pub(crate) fn with_selection_after(
        &mut self,
        selection_after: Selection,
        edit: impl FnOnce(&mut Self) -> bool,
    ) -> bool {
        let before = self.pick.selection.clone();
        self.history.edits.note_selection(&self.pick.selection);
        self.pick.selection = selection_after;
        self.history.edits.hold_selection(&self.pick.selection);
        if edit(self) {
            true
        } else {
            self.pick.selection = before;
            self.history.edits.cancel_held_selection();
            false
        }
    }

    /// Edit > Delete (`Delete`): removes the picked elements with what needs them (see
    /// [`commands_to_delete`]) as one undo step, which also takes back the selection, and
    /// says what went.
    pub(super) fn delete_selection(&mut self) {
        if self.pick.selection.points().is_empty()
            && !self.pick.selection.control_points().is_empty()
        {
            self.delete_control_points();
            return;
        }
        let Some(document) = &self.document else {
            return;
        };
        let picked = |kind: ElementKind| -> Vec<Vec<mesh_model::VertexId>> {
            self.pick.selection.explicit(kind).iter().cloned().collect()
        };
        let mut deletion = commands_to_delete(
            &document.model,
            &picked(ElementKind::Point),
            &picked(ElementKind::Line),
            &picked(ElementKind::Face),
            &picked(ElementKind::Block),
        );
        // The picked reference planes and axes go too, after the elements (their settings
        // step is worked out on the model the element deletion leaves).
        let n_references = self.pick.selection.references().len();
        if n_references > 0 {
            let mut after = document.model.clone();
            let _ = crate::editing::apply_to_scratch(&mut after, &deletion.commands);
            deletion
                .commands
                .extend(crate::editing::references::command_to_remove_references(
                    &after,
                    self.pick.selection.references(),
                ));
        }
        if deletion.commands.is_empty() {
            self.messages.notices.post(
                Severity::Note,
                Message::new(report::program::SELECT_TO_DELETE),
            );
            return;
        }
        let mut parts = Vec::new();
        for (n, count_id) in [
            (deletion.n_blocks, report::count::BLOCKS),
            (deletion.n_faces, report::count::FACES),
            (deletion.n_lines, report::count::EDGES),
            (deletion.n_points, report::count::POINTS),
            (n_references, report::count::REFERENCES),
        ] {
            if n > 0 {
                parts.push(Message::new(count_id).with("n", n));
            }
        }
        let Some(picked) = self.picked_parts() else {
            return;
        };
        let references = self.picked_references();
        if self.take_step(StepAction::Delete { picked, references }) {
            self.messages.notices.post(
                Severity::Note,
                Message::new(report::program::DELETED).with_text(
                    "parts",
                    text_src::joined(parts, report::common::LIST_COMMA).expect("not empty"),
                ),
            );
        }
    }

    /// Rebuilds what is derived from the model after it changed: the scene, the check
    /// results (the import findings stay), and the window title's modified mark.
    pub(super) fn refresh_after_model_change(&mut self) {
        self.refresh_scene_and_check();
        self.files.is_title_stale = true;
    }

    /// Rebuilds the scene and runs the check again (also while a drag shows its move).
    pub(super) fn refresh_scene_and_check(&mut self) {
        let Some(document) = &self.document else {
            return;
        };
        self.messages
            .reports
            .replace_source(ReportSource::Check, check_reports(&document.model));
        self.drop_reports_about_gone_elements();
        self.refresh_scene();
    }

    /// Rebuilds the scene alone: while a drag shows its move with the live check off.
    pub(super) fn refresh_scene(&mut self) {
        let Some(document) = &self.document else {
            return;
        };
        self.scene = self.scene_of(&document.model);
        self.preview.commands = None;
        self.messages.panel.clear_selection();
        self.pick.highlight = Highlight::default();
        self.pick.hovered = None;
        self.request_geometry();
        self.refresh_relation_states();
    }
}
