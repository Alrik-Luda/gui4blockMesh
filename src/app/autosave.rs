//! The autosave of work not yet exported, and its recovery.
//!
//! While the open model has changes that are not exported, it is autosaved every
//! `autosave_interval_seconds` of the user settings, and once more when the dictionary is
//! closed, another one is opened or the program quits. So work that was never exported is
//! not lost: when the dictionary is opened again, the recovery dialog offers to restore it,
//! and says so when the file has changed since the work began. An export, or closing with
//! nothing unexported, removes the autosave. The files live in the `project_storage` store
//! (`autosaves/<project-id>/guiDict.save`).

use diagnostics::Severity;
use project_storage::now_unix_seconds;
use text_src::{Message, labels, report, status};

use super::ViewportApp;
use crate::editing::history::EditHistory;
use crate::editing::steps::StepTree;
use crate::project::session::{Recovery, describe_age};
use crate::project::step_comments;
use foam_dict::NoIncludes;

/// Width of the recovery dialog, in points.
const RECOVERY_WIDTH: f32 = 420.0;

impl ViewportApp {
    /// Keeps the open model's unexported work: writes the autosave if there is any, else
    /// removes a leftover one. Called before the dictionary goes (close, open another, quit).
    pub(super) fn keep_unexported_work(&mut self) {
        let Some(document) = &self.document else {
            return;
        };
        let problem = if self.history.is_modified() {
            self.session.write_autosave(
                &document.path,
                &document.fingerprint,
                &document.model,
                self.history.steps(),
            )
        } else {
            self.session.discard_autosave(&document.path)
        };
        self.settle_save(report::program::AUTOSAVE_NOT_SAVED, problem);
        self.autosave_due_at = None;
    }

    /// Writes the autosave when it is due: every `autosave_interval_seconds` while there are
    /// unexported changes, not while an undo job runs. Asks for a repaint when it will be due,
    /// so an idle window still autosaves.
    pub(super) fn autosave_if_due(&mut self, ctx: &egui::Context) {
        let is_pending = self.document.is_some() && self.history.is_modified() && !self.is_busy();
        if !is_pending {
            if self.document.is_none() || !self.history.is_modified() {
                self.autosave_due_at = None;
            }
            return;
        }
        let now = ctx.input(|i| i.time);
        let interval = f64::from(self.session.settings().autosave_interval_seconds.max(1));
        let due = *self.autosave_due_at.get_or_insert(now + interval);
        if now < due {
            ctx.request_repaint_after(std::time::Duration::from_secs_f64(due - now));
            return;
        }
        if let Some(document) = &self.document
            && let Some(problem) = self.session.write_autosave(
                &document.path,
                &document.fingerprint,
                &document.model,
                self.history.steps(),
            )
        {
            self.notices
                .post(Severity::Warning, problem.message.clone());
            self.reports.push(problem);
        }
        self.autosave_due_at = Some(now + interval);
    }

    /// After a successful export: the work is in the file, so its autosave goes.
    pub(super) fn discard_exported_autosave(&mut self) {
        if let Some(document) = &self.document {
            let problem = self.session.discard_autosave(&document.path);
            self.reports.extend(problem);
        }
        self.autosave_due_at = None;
    }

    /// After a dictionary opened: looks for unexported work autosaved for it, to offer in
    /// the recovery dialog.
    pub(super) fn look_for_recovery(&mut self) {
        let Some(document) = &self.document else {
            return;
        };
        let (found, problem) = self.session.recovery(&document.path, &document.fingerprint);
        self.reports.extend(problem);
        self.recovery = found;
    }

    /// Whether the recovery dialog is shown.
    pub(super) fn is_recovery_open(&self) -> bool {
        self.recovery.is_some()
    }

    /// The recovery dialog: unexported work was found for the dictionary just opened.
    /// Restore puts it in place of the model read from the file, as unexported work; Discard
    /// removes the autosave. There is no third way, so the work can't be overwritten by the
    /// next autosave before the user has decided.
    pub(super) fn show_recovery_dialog(&mut self, ctx: &egui::Context) {
        let Some(recovery) = &self.recovery else {
            return;
        };
        let age = describe_age(now_unix_seconds(), recovery.saved_unix_seconds);
        let mut is_restored = false;
        let mut is_discarded = false;
        egui::Modal::new(egui::Id::new("recovery")).show(ctx, |ui| {
            crate::ui::help::window_area(ui, text_src::help::recovery::WINDOW);
            ui.set_width(RECOVERY_WIDTH);
            ui.heading(text_src::label(labels::recovery::UNEXPORTED_WORK_FOUND));
            ui.label(
                Message::new(status::window::recovery::FOUND)
                    .with("age", &age)
                    .resolve(),
            );
            if recovery.is_dict_changed {
                ui.add_space(4.0);
                let colour = crate::reports::severity_colour(ui.visuals(), Severity::Warning);
                ui.label(
                    egui::RichText::new(text_src::label(labels::recovery::FILE_CHANGED_SINCE))
                        .color(colour),
                );
            }
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                is_restored = ui
                    .button(text_src::label(labels::recovery::RESTORE))
                    .clicked();
                is_discarded = ui
                    .button(text_src::label(labels::recovery::DISCARD))
                    .clicked();
            });
        });
        if is_restored && let Some(recovery) = self.recovery.take() {
            self.restore(recovery, &age);
        } else if is_discarded && self.recovery.take().is_some() {
            if let Some(document) = &self.document {
                let problem = self.session.discard_autosave(&document.path);
                self.reports.extend(problem);
            }
            self.notices.post(
                Severity::Note,
                Message::new(report::program::WORK_DISCARDED).with("age", &age),
            );
        }
    }

    /// Puts the recovered model in place of the one read from the file, as unexported work.
    pub(super) fn restore(&mut self, recovery: Recovery, age: &str) {
        let Some(document) = &mut self.document else {
            return;
        };
        document.model = recovery.model;
        self.selection.clear();
        self.history = EditHistory::new(&self.selection);
        self.history
            .set_limit(self.session.settings().history_limit);
        let mut steps = StepTree::default();
        if let Some(read) = step_comments::read(&recovery.steps, &document.model, &NoIncludes) {
            document.model = read.model;
            steps = read.tree;
        }
        let model = document.model.clone();
        self.start_with_steps(steps, &model);
        self.step_tree = Default::default();
        self.history.mark_unsaved();
        self.refresh_after_model_change();
        self.is_fit_pending = true;
        self.notices.post(
            Severity::Note,
            Message::new(report::program::WORK_RESTORED).with("age", age),
        );
    }
}
