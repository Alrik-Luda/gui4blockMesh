//! Exporting: the check before it, the export dialog and writing the files.

use std::path::{Path, PathBuf};

use diagnostics::{Report, ReportList, ReportSource, Severity};
use text_src::{HelpId, LabelId, Message, ReportId, StatusId, help, labels, report, status};

use super::ViewportApp;
use crate::project::{
    ExportPreview, prepare_export, resolved_path, short_path, write_companions, write_export,
};
use crate::reports::severity_colour;
use crate::ui::file_dialog::FileDialog;
use crate::ui::help::HelpHover;
use crate::ui::widgets::remark;

/// Width of the export dialog, in points.
const EXPORT_DIALOG_WIDTH: f32 = 540.0;

/// What the user chose in the export dialog.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ExportChoice {
    /// Write the file.
    Export,
    /// Pick another file to write.
    ChangeTarget,
    /// Close the dialog without writing.
    Cancel,
    /// Keep the loose edges and faces as comments (true) or leave them out (false); the
    /// text is prepared again.
    KeepLooseGeometry(bool),
    /// Write numbers only, without variables (true), or the variables and their uses
    /// (false); the text is prepared again.
    EvaluateExpressions(bool),
    /// Leave the program's own comments out (true) or write them (false); the text is
    /// prepared again.
    LeaveCommentsOut(bool),
}

impl ViewportApp {
    /// Checks the model and shows the export dialog for `target` (the last export target,
    /// or the opened file, if `None`).
    pub(super) fn begin_export(&mut self, target: Option<PathBuf>) {
        let Some(document) = &self.document else {
            self.messages.notices.post(
                Severity::Note,
                Message::new(report::program::NO_DICTIONARY_OPEN),
            );
            return;
        };
        let target = target.unwrap_or_else(|| document.export_path.clone());
        let options = self.export_options();
        let Some(document) = &self.document else {
            return;
        };
        match prepare_export(document, &target, &options, self.history.edits.steps()) {
            Ok(preview) => {
                self.messages
                    .reports
                    .replace_source(ReportSource::Check, preview.reports.clone());
                if preview
                    .reports
                    .iter()
                    .any(|r| r.severity == Severity::Error)
                {
                    // The dialog points there.
                    self.messages.panel.is_open = true;
                }
                self.export.preview = Some(preview);
            }
            Err(error) => {
                let report = Report::new(
                    Severity::Error,
                    ReportSource::Export,
                    Message::new(report::program::EXPORT_IMPOSSIBLE).with("error", error),
                );
                self.messages
                    .notices
                    .post(Severity::Error, report.message.clone());
                self.messages
                    .reports
                    .replace_source(ReportSource::Export, [report]);
                self.messages.panel.is_open = true;
            }
        }
    }

    /// Writes the export shown in the export dialog.
    pub(super) fn finish_export(&mut self) {
        let Some(preview) = self.export.preview.take() else {
            return;
        };
        let written = match write_export(&preview) {
            Ok(written) => written,
            Err(error) => {
                let message = Message::new(report::program::WRITE_FAILED)
                    .with("file", preview.target.display())
                    .with("error", error);
                self.messages.notices.post(Severity::Error, message.clone());
                self.messages.reports.replace_source(
                    ReportSource::Export,
                    [Report::new(Severity::Error, ReportSource::Export, message)],
                );
                self.messages.panel.is_open = true;
                return;
            }
        };
        let ids = (
            report::export::EXPORTED,
            report::export::EXPORTED_WITH_BACKUP,
        );
        let mut sentences = vec![written_message(
            ids,
            &written.path,
            written.backup.as_deref(),
        )];
        match write_companions(&preview) {
            Ok(companions) => {
                let ids = (
                    report::export::ALSO_WRITTEN,
                    report::export::ALSO_WRITTEN_WITH_BACKUP,
                );
                sentences.extend(
                    (companions.iter()).map(|c| written_message(ids, &c.path, c.backup.as_deref())),
                );
            }
            Err(error) => {
                sentences
                    .push(Message::new(report::export::COMPANIONS_FAILED).with("error", error));
                if let Some(message) = diagnostics::joined_sentences(sentences.clone()) {
                    self.messages.notices.post(Severity::Error, message);
                }
            }
        }
        self.messages.notices.post(
            Severity::Note,
            Message::new(report::export::WRITTEN).with("path", short_path(&written.path)),
        );
        let all = diagnostics::joined_sentences(sentences)
            .map(|message| Report::new(Severity::Note, ReportSource::Export, message));
        self.messages
            .reports
            .replace_source(ReportSource::Export, all);
        if let Some(document) = &mut self.document {
            if resolved_path(&written.path) == resolved_path(&document.path) {
                document.fingerprint = project_storage::fingerprint_bytes(preview.text.as_bytes());
            }
            document.export_path = written.path;
            self.history.edits.mark_saved();
            self.files.is_title_stale = true;
        }
        self.discard_exported_autosave();
    }

    /// The export dialog: target, check summary, comment warning, Export or Cancel.
    pub(super) fn show_export_dialog(&mut self, ctx: &egui::Context) {
        let Some(preview) = &self.export.preview else {
            return;
        };
        let content = ExportContent {
            preview,
            n_relations: (self.document.as_ref()).map_or(0, |d| d.model.settings().relations.len()),
            n_locks: (self.document.as_ref()).map_or(0, |d| d.model.settings().locks.len()),
            is_open_file: (self.document.as_ref()).is_some_and(|d| d.path == preview.target),
        };
        let response =
            egui::Modal::new(egui::Id::new("export_dialog")).show(ctx, |ui| content.show(ui));
        let is_closing = response.should_close();
        let choice = (response.inner).or(is_closing.then_some(ExportChoice::Cancel));
        let target = preview.target.clone();
        if matches!(choice, Some(ExportChoice::Export | ExportChoice::Cancel)) {
            self.export.evaluates_expressions = None;
            self.export.leaves_out_comments = None;
        }
        match choice {
            Some(ExportChoice::Export) => self.finish_export(),
            Some(ExportChoice::Cancel) => self.export.preview = None,
            Some(ExportChoice::ChangeTarget) => {
                self.export.preview = None;
                self.files.dialog = Some(FileDialog::for_exporting(&target));
            }
            Some(ExportChoice::KeepLooseGeometry(keeps)) => {
                self.export.keeps_loose_geometry = keeps;
                self.begin_export(Some(target));
            }
            Some(ExportChoice::LeaveCommentsOut(leaves_out)) => {
                self.export.leaves_out_comments = Some(leaves_out);
                self.begin_export(Some(target));
            }
            Some(ExportChoice::EvaluateExpressions(evaluates)) => {
                self.export.evaluates_expressions = Some(evaluates);
                self.begin_export(Some(target));
            }
            None => {}
        }
    }
}

/// The sentence that `path` was written, with the first of `ids`, or with the second if the
/// file before it was kept as `backup`.
fn written_message(
    ids: (ReportId, ReportId),
    path: &Path,
    backup: Option<&Path>,
) -> Message<ReportId> {
    match backup {
        Some(backup) => {
            (Message::new(ids.1).with("path", path.display())).with("backup", backup.display())
        }
        None => Message::new(ids.0).with("path", path.display()),
    }
}

/// The last part of a path as text.
fn file_name(path: &Path) -> String {
    (path.file_name()).map_or_else(String::new, |n| n.to_string_lossy().into_owned())
}

/// What the export dialog shows.
struct ExportContent<'a> {
    preview: &'a ExportPreview,
    n_relations: usize,
    n_locks: usize,
    /// True if the export replaces the dictionary that is open.
    is_open_file: bool,
}

impl ExportContent<'_> {
    fn show(&self, ui: &mut egui::Ui) -> Option<ExportChoice> {
        crate::ui::help::window_area(ui, help::export::WINDOW);
        ui.set_width(EXPORT_DIALOG_WIDTH);
        ui.heading(text_src::label(labels::export::EXPORT_BLOCKMESHDICT));
        ui.add_space(4.0);
        let mut choice = self.show_targets(ui);
        ui.separator();
        self.show_check(ui);
        choice = self.show_variables(ui).or(choice);
        choice = self.show_comments(ui).or(choice);
        ui.separator();
        ui.horizontal(|ui| {
            if ui.button(text_src::label(labels::export::EXPORT)).clicked() {
                choice = Some(ExportChoice::Export);
            }
            if ui.button(text_src::label(labels::common::CANCEL)).clicked() {
                choice = Some(ExportChoice::Cancel);
            }
        });
        choice
    }

    /// The files that are written.
    fn show_targets(&self, ui: &mut egui::Ui) -> Option<ExportChoice> {
        let preview = self.preview;
        ui.horizontal(|ui| {
            ui.label(text_src::label(labels::export::TO));
            let target = egui::RichText::new(preview.target.display().to_string()).monospace();
            ui.add(egui::Label::new(target).wrap());
        });
        let is_changing = ui
            .button(text_src::label(labels::export::CHOOSE_ANOTHER_FILE))
            .clicked();
        if preview.does_replace_file {
            let backup = file_name(&preview.backup_path());
            ui.label(
                Message::new(status::window::export::REPLACES_FILE)
                    .with("backup", backup)
                    .resolve(),
            );
        }
        for companion in &preview.companions {
            let message_id = if companion.does_replace_file {
                status::window::export::ALSO_WRITES_REPLACED
            } else {
                status::window::export::ALSO_WRITES
            };
            let name = file_name(&companion.target);
            ui.label(Message::new(message_id).with("name", name).resolve());
        }
        is_changing.then_some(ExportChoice::ChangeTarget)
    }

    /// What the check found.
    fn show_check(&self, ui: &mut egui::Ui) {
        let mut checked = ReportList::new();
        checked.extend(self.preview.reports.iter().cloned());
        let counts = checked.counts();
        ui.label(
            Message::new(status::window::export::CHECK)
                .with_text("reports", counts.summary_message())
                .resolve(),
        );
        if counts.n_errors > 0 {
            ui.colored_label(
                severity_colour(ui.visuals(), Severity::Error),
                text_src::label(labels::export::BLOCKMESH_WILL_PROBABLY_STOP_ON),
            );
        }
    }

    /// Whether variables are written as such or as their numbers.
    fn show_variables(&self, ui: &mut egui::Ui) -> Option<ExportChoice> {
        let preview = self.preview;
        // Kept variables are written back; only evaluated expressions need the warning.
        if preview.has_parametric_expressions
            && (preview.evaluates_expressions || preview.n_variables == 0)
        {
            let message_id = self.with_backup(
                status::window::export::PARAMETRIC,
                status::window::export::PARAMETRIC_BACKUP,
            );
            warn(ui, Message::new(message_id).resolve());
        }
        if preview.n_variables == 0 {
            return None;
        }
        let label = Message::new(status::window::export::EVALUATE_EXPRESSIONS)
            .with_text(
                "variables",
                Message::new(report::count::VARIABLES).with("n", preview.n_variables),
            )
            .resolve();
        self.show_choice(
            ui,
            preview.evaluates_expressions,
            label,
            help::export::EVALUATE_EXPRESSIONS,
            labels::export::VARIABLES_LEAVE_THE_FILE,
        )
        .map(ExportChoice::EvaluateExpressions)
    }

    /// The comments of the program: steps, loose edges and faces, relations and locks; and
    /// those of the file that are lost.
    fn show_comments(&self, ui: &mut egui::Ui) -> Option<ExportChoice> {
        let preview = self.preview;
        let n_loose = preview.n_loose_edges + preview.n_loose_faces;
        let n_relations = self.n_relations + self.n_locks;
        let mut choice = None;
        if preview.n_steps + n_loose + n_relations > 0 {
            choice = self
                .show_choice(
                    ui,
                    preview.leaves_comments_out,
                    text_src::label(labels::export::LEAVE_COMMENTS_OUT).to_string(),
                    help::export::LEAVE_COMMENTS_OUT,
                    labels::export::COMMENTS_LEAVE_THE_FILE,
                )
                .map(ExportChoice::LeaveCommentsOut);
        }
        if preview.n_steps > 0 && !preview.leaves_comments_out {
            let kept = Message::new(status::window::export::STEPS_KEPT);
            remark(ui, kept.with("n", preview.n_steps).resolve());
        }
        if n_loose > 0 && !preview.leaves_comments_out {
            choice = self.show_loose_geometry(ui).or(choice);
        }
        if n_relations > 0 && !preview.leaves_comments_out {
            let relations = Message::new(report::count::RELATIONS).with("n", self.n_relations);
            let locks = Message::new(report::count::LOCKS).with("n", self.n_locks);
            let kept = Message::new(status::window::export::RELATIONS_KEPT)
                .with_text("relations", relations)
                .with_text("locks", locks);
            remark(ui, kept.resolve());
        }
        if preview.n_comments_dropped > 0 {
            let message_id = self.with_backup(
                status::window::export::COMMENTS_DROPPED,
                status::window::export::COMMENTS_DROPPED_BACKUP,
            );
            let comments =
                Message::new(report::count::COMMENTS).with("n", preview.n_comments_dropped);
            warn(
                ui,
                (Message::new(message_id).with_text("comments", comments)).resolve(),
            );
        }
        choice
    }

    /// Whether edges and faces of no block are kept as comments.
    fn show_loose_geometry(&self, ui: &mut egui::Ui) -> Option<ExportChoice> {
        let preview = self.preview;
        let mut keeps = preview.keeps_loose_geometry;
        let edges = Message::new(report::count::LOOSE_EDGES).with("n", preview.n_loose_edges);
        let faces = Message::new(report::count::LOOSE_FACES).with("n", preview.n_loose_faces);
        let what = match (preview.n_loose_edges, preview.n_loose_faces) {
            (0, _) => Message::new(status::window::export::KEEP_LOOSE).with_text("what", faces),
            (_, 0) => Message::new(status::window::export::KEEP_LOOSE).with_text("what", edges),
            (_, _) => Message::new(status::window::export::KEEP_LOOSE_BOTH)
                .with_text("edges", edges)
                .with_text("faces", faces),
        };
        let is_changed = ui.checkbox(&mut keeps, what.resolve()).changed();
        remark(
            ui,
            text_src::label(labels::export::NO_BLOCK_USES_THEM_BLOCKMESH),
        );
        is_changed.then_some(ExportChoice::KeepLooseGeometry(keeps))
    }

    /// A check box for something that leaves the file, with the warning `consequence` if that
    /// is the open dictionary. Returns the new state if it was changed.
    fn show_choice(
        &self,
        ui: &mut egui::Ui,
        mut is_on: bool,
        label: String,
        explanation: HelpId,
        consequence: LabelId,
    ) -> Option<bool> {
        let was_on = is_on;
        let response = ui.checkbox(&mut is_on, label).help(explanation);
        if was_on && self.is_open_file {
            warn(ui, text_src::label(consequence));
        }
        response.changed().then_some(is_on)
    }

    /// The second text if the export keeps a backup of the file it replaces.
    fn with_backup(&self, without: StatusId, with: StatusId) -> StatusId {
        if self.preview.does_replace_file {
            with
        } else {
            without
        }
    }
}

/// A line in the colour of a warning.
fn warn(ui: &mut egui::Ui, text: impl Into<String>) {
    let colour = severity_colour(ui.visuals(), Severity::Warning);
    ui.colored_label(colour, text.into());
}
