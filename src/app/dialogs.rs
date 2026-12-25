//! The app's dialogs and screens around the viewport: the welcome screen, the file dialog,
//! the export dialog with its check, and the choice between a case's dictionaries.

use std::path::PathBuf;

use diagnostics::{Report, ReportList, ReportSource, Severity};
use project_storage::now_unix_seconds;

use super::ViewportApp;
use crate::input::shortcuts::InputAction;
use crate::project::{prepare_export, resolved_path, short_path, write_companions, write_export};
use crate::reports::severity_colour;
use crate::ui::file_dialog::{FileDialog, FileDialogOutcome, FileDialogPurpose};
use crate::ui::help::HelpHover;
use crate::ui::welcome::{WelcomeChoice, WelcomeContent, show_welcome};
use text_src::{Message, ReportId, help, labels, report, status};

/// Width of the export dialog, in points.
const EXPORT_DIALOG_WIDTH: f32 = 540.0;

/// Width of the dialog that picks one of several dictionaries in a case, in points.
const CASE_CHOICE_WIDTH: f32 = 420.0;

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
            self.notices.post(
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
        match prepare_export(document, &target, &options, self.history.steps()) {
            Ok(preview) => {
                self.reports
                    .replace_source(ReportSource::Check, preview.reports.clone());
                if preview
                    .reports
                    .iter()
                    .any(|r| r.severity == Severity::Error)
                {
                    // The dialog points there.
                    self.reports_panel.is_open = true;
                }
                self.export_preview = Some(preview);
            }
            Err(error) => {
                let report = Report::new(
                    Severity::Error,
                    ReportSource::Export,
                    Message::new(report::program::EXPORT_IMPOSSIBLE).with("error", error),
                );
                self.notices.post(Severity::Error, report.message.clone());
                self.reports.replace_source(ReportSource::Export, [report]);
                self.reports_panel.is_open = true;
            }
        }
    }

    /// Writes the export shown in the export dialog.
    pub(super) fn finish_export(&mut self) {
        let Some(preview) = self.export_preview.take() else {
            return;
        };
        match write_export(&preview) {
            Ok(written) => {
                let mut message = match &written.backup {
                    Some(backup) => Message::new(report::export::EXPORTED_WITH_BACKUP)
                        .with("path", written.path.display())
                        .with("backup", backup.display()),
                    None => {
                        Message::new(report::export::EXPORTED).with("path", written.path.display())
                    }
                };
                // Further sentences follow the first in the same report.
                let followed_by = |first: Message<ReportId>, then: Message<ReportId>| {
                    diagnostics::joined_sentences([first, then]).expect("two sentences")
                };
                match write_companions(&preview) {
                    Ok(companions) => {
                        for companion in companions {
                            let also = match companion.backup {
                                Some(backup) => {
                                    Message::new(report::export::ALSO_WRITTEN_WITH_BACKUP)
                                        .with("path", companion.path.display())
                                        .with("backup", backup.display())
                                }
                                None => Message::new(report::export::ALSO_WRITTEN)
                                    .with("path", companion.path.display()),
                            };
                            message = followed_by(message, also);
                        }
                    }
                    Err(error) => {
                        let failed =
                            Message::new(report::export::COMPANIONS_FAILED).with("error", error);
                        message = followed_by(message, failed);
                        self.notices.post(Severity::Error, message.clone());
                    }
                }
                self.notices.post(
                    Severity::Note,
                    Message::new(report::export::WRITTEN).with("path", short_path(&written.path)),
                );
                self.reports.replace_source(
                    ReportSource::Export,
                    [Report::new(Severity::Note, ReportSource::Export, message)],
                );
                if let Some(document) = &mut self.document {
                    if resolved_path(&written.path) == resolved_path(&document.path) {
                        document.fingerprint =
                            project_storage::fingerprint_bytes(preview.text.as_bytes());
                    }
                    document.export_path = written.path;
                    document.model.mark_exported();
                    self.history.mark_saved();
                    self.is_title_stale = true;
                }
                self.discard_exported_autosave();
            }
            Err(error) => {
                let message = Message::new(report::program::WRITE_FAILED)
                    .with("file", preview.target.display())
                    .with("error", error);
                self.notices.post(Severity::Error, message.clone());
                self.reports.replace_source(
                    ReportSource::Export,
                    [Report::new(Severity::Error, ReportSource::Export, message)],
                );
                self.reports_panel.is_open = true;
            }
        }
    }

    /// The welcome screen in place of the viewport, and what its choice leads to. Returns the
    /// area it used.
    pub(super) fn show_welcome_screen(&mut self, ui: &mut egui::Ui) -> egui::Rect {
        let rect = ui.available_rect_before_wrap();
        let content = WelcomeContent {
            recent: self.session.recent(),
            now_unix_seconds: now_unix_seconds(),
            store_folder: self.session.store_folder(),
            open_dictionary_key: self.keymap.key_text(ui.ctx(), InputAction::OpenDictionary),
            open_case_key: self.keymap.key_text(ui.ctx(), InputAction::OpenCase),
            new_dictionary_key: self.keymap.key_text(ui.ctx(), InputAction::NewDictionary),
        };
        if let Some(choice) = show_welcome(ui, &content) {
            self.apply_welcome_choice(choice, &ui.ctx().clone());
        }
        rect
    }

    /// Does what was chosen on the welcome screen.
    pub(super) fn apply_welcome_choice(&mut self, choice: WelcomeChoice, ctx: &egui::Context) {
        match choice {
            WelcomeChoice::OpenDictionary => self.handle_action(InputAction::OpenDictionary, ctx),
            WelcomeChoice::OpenCase => self.handle_action(InputAction::OpenCase, ctx),
            WelcomeChoice::OpenRecent(path) => {
                self.open_path(&path);
            }
            WelcomeChoice::NewFromTemplate => self.open_new_template_window(),
            WelcomeChoice::NewDictionary => self.handle_action(InputAction::NewDictionary, ctx),
            WelcomeChoice::ForgetRecent(path) => {
                if let Some(problem) = self.session.forget(&path) {
                    self.reports.push(problem);
                }
            }
        }
    }

    /// Asks which dictionary of a case to open, when it has several.
    pub(super) fn show_case_choice(&mut self, ctx: &egui::Context) {
        let Some(case) = &self.case_choice else {
            return;
        };
        let mut chosen = None;
        let mut is_cancelled = false;
        let response = egui::Modal::new(egui::Id::new("case_choice")).show(ctx, |ui| {
            crate::ui::help::window_area(ui, text_src::help::file_dialog::CASE_CHOICE_WINDOW);
            ui.set_width(CASE_CHOICE_WIDTH);
            ui.heading(text_src::label(labels::export::WHICH_DICTIONARY));
            ui.label(
                Message::new(status::window::open::SEVERAL_DICTIONARIES)
                    .with("folder", case.case_folder.display())
                    .resolve(),
            );
            ui.add_space(6.0);
            for path in &case.dictionaries {
                let label = path
                    .strip_prefix(&case.case_folder)
                    .map_or_else(|_| short_path(path), |p| p.display().to_string());
                if ui
                    .button(label)
                    .on_hover_text(path.display().to_string())
                    .clicked()
                {
                    chosen = Some(path.clone());
                }
            }
            ui.add_space(6.0);
            if ui.button(text_src::label(labels::common::CANCEL)).clicked() {
                is_cancelled = true;
            }
        });
        if chosen.is_some() || is_cancelled || response.should_close() {
            self.case_choice = None;
        }
        if let Some(path) = chosen {
            self.open_path(&path);
        }
    }

    /// The export dialog: target, check summary, comment warning, Export or Cancel.
    pub(super) fn show_export_dialog(&mut self, ctx: &egui::Context) {
        let Some(preview) = &self.export_preview else {
            return;
        };
        let mut checked = ReportList::new();
        checked.extend(preview.reports.iter().cloned());
        let counts = checked.counts();
        let (n_relations, n_locks) = self.document.as_ref().map_or((0, 0), |d| {
            let settings = d.model.settings();
            (settings.relations.len(), settings.locks.len())
        });
        let mut choice = None;
        let response = egui::Modal::new(egui::Id::new("export_dialog")).show(ctx, |ui| {
            crate::ui::help::window_area(ui, text_src::help::export::WINDOW);
            ui.set_width(EXPORT_DIALOG_WIDTH);
            ui.heading(text_src::label(labels::export::EXPORT_BLOCKMESHDICT));
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                ui.label(text_src::label(labels::export::TO));
                ui.add(
                    egui::Label::new(
                        egui::RichText::new(preview.target.display().to_string()).monospace(),
                    )
                    .wrap(),
                );
            });
            if ui
                .button(text_src::label(labels::export::CHOOSE_ANOTHER_FILE))
                .clicked()
            {
                choice = Some(ExportChoice::ChangeTarget);
            }
            if preview.does_replace_file {
                let backup = preview
                    .backup_path()
                    .file_name()
                    .map(|n| n.to_string_lossy().into_owned())
                    .unwrap_or_default();
                ui.label(
                    Message::new(status::window::export::REPLACES_FILE)
                        .with("backup", backup)
                        .resolve(),
                );
            }
            for companion in &preview.companions {
                let name = companion
                    .target
                    .file_name()
                    .map(|n| n.to_string_lossy().into_owned())
                    .unwrap_or_default();
                let message_id = if companion.does_replace_file {
                    status::window::export::ALSO_WRITES_REPLACED
                } else {
                    status::window::export::ALSO_WRITES
                };
                ui.label(Message::new(message_id).with("name", name).resolve());
            }
            ui.separator();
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
            // Kept variables are written back; only evaluated expressions need the warning.
            if preview.has_parametric_expressions
                && (preview.evaluates_expressions || preview.n_variables == 0)
            {
                let message_id = if preview.does_replace_file {
                    status::window::export::PARAMETRIC_BACKUP
                } else {
                    status::window::export::PARAMETRIC
                };
                ui.colored_label(
                    severity_colour(ui.visuals(), Severity::Warning),
                    Message::new(message_id).resolve(),
                );
            }
            if preview.n_variables > 0 {
                let mut evaluates = preview.evaluates_expressions;
                let label = Message::new(status::window::export::EVALUATE_EXPRESSIONS)
                    .with_text(
                        "variables",
                        Message::new(report::count::VARIABLES).with("n", preview.n_variables),
                    )
                    .resolve();
                if ui
                    .checkbox(&mut evaluates, label)
                    .help(help::export::EVALUATE_EXPRESSIONS)
                    .changed()
                {
                    choice = Some(ExportChoice::EvaluateExpressions(evaluates));
                }
                let is_open_file = self
                    .document
                    .as_ref()
                    .is_some_and(|d| d.path == preview.target);
                if preview.evaluates_expressions && is_open_file {
                    ui.colored_label(
                        severity_colour(ui.visuals(), Severity::Warning),
                        text_src::label(labels::export::VARIABLES_LEAVE_THE_FILE),
                    );
                }
            }
            let n_loose = preview.n_loose_edges + preview.n_loose_faces;
            if preview.n_steps + n_loose + n_relations + n_locks > 0 {
                let mut leaves_out = preview.leaves_comments_out;
                let label = text_src::label(labels::export::LEAVE_COMMENTS_OUT);
                if ui
                    .checkbox(&mut leaves_out, label)
                    .help(help::export::LEAVE_COMMENTS_OUT)
                    .changed()
                {
                    choice = Some(ExportChoice::LeaveCommentsOut(leaves_out));
                }
                let is_open_file = self
                    .document
                    .as_ref()
                    .is_some_and(|d| d.path == preview.target);
                if preview.leaves_comments_out && is_open_file {
                    ui.colored_label(
                        severity_colour(ui.visuals(), Severity::Warning),
                        text_src::label(labels::export::COMMENTS_LEAVE_THE_FILE),
                    );
                }
            }
            if preview.n_steps > 0 && !preview.leaves_comments_out {
                ui.label(
                    egui::RichText::new(
                        Message::new(status::window::export::STEPS_KEPT)
                            .with("n", preview.n_steps)
                            .resolve(),
                    )
                    .small()
                    .weak(),
                );
            }
            if n_loose > 0 && !preview.leaves_comments_out {
                let mut keeps = preview.keeps_loose_geometry;
                let edges =
                    Message::new(report::count::LOOSE_EDGES).with("n", preview.n_loose_edges);
                let faces =
                    Message::new(report::count::LOOSE_FACES).with("n", preview.n_loose_faces);
                let what =
                    match (preview.n_loose_edges, preview.n_loose_faces) {
                        (0, _) => Message::new(status::window::export::KEEP_LOOSE)
                            .with_text("what", faces),
                        (_, 0) => Message::new(status::window::export::KEEP_LOOSE)
                            .with_text("what", edges),
                        (_, _) => Message::new(status::window::export::KEEP_LOOSE_BOTH)
                            .with_text("edges", edges)
                            .with_text("faces", faces),
                    };
                if ui.checkbox(&mut keeps, what.resolve()).changed() {
                    choice = Some(ExportChoice::KeepLooseGeometry(keeps));
                }
                ui.label(
                    egui::RichText::new(text_src::label(
                        labels::export::NO_BLOCK_USES_THEM_BLOCKMESH,
                    ))
                    .small()
                    .weak(),
                );
            }
            if n_relations + n_locks > 0 && !preview.leaves_comments_out {
                ui.label(
                    egui::RichText::new(
                        Message::new(status::window::export::RELATIONS_KEPT)
                            .with_text(
                                "relations",
                                Message::new(report::count::RELATIONS).with("n", n_relations),
                            )
                            .with_text(
                                "locks",
                                Message::new(report::count::LOCKS).with("n", n_locks),
                            )
                            .resolve(),
                    )
                    .small()
                    .weak(),
                );
            }
            if preview.n_comments_dropped > 0 {
                let message_id = if preview.does_replace_file {
                    status::window::export::COMMENTS_DROPPED_BACKUP
                } else {
                    status::window::export::COMMENTS_DROPPED
                };
                let comments =
                    Message::new(report::count::COMMENTS).with("n", preview.n_comments_dropped);
                ui.colored_label(
                    severity_colour(ui.visuals(), Severity::Warning),
                    Message::new(message_id)
                        .with_text("comments", comments)
                        .resolve(),
                );
            }
            ui.separator();
            ui.horizontal(|ui| {
                if ui.button(text_src::label(labels::export::EXPORT)).clicked() {
                    choice = Some(ExportChoice::Export);
                }
                if ui.button(text_src::label(labels::common::CANCEL)).clicked() {
                    choice = Some(ExportChoice::Cancel);
                }
            });
        });
        if choice.is_none() && response.should_close() {
            choice = Some(ExportChoice::Cancel);
        }
        match choice {
            Some(ExportChoice::Export) => {
                self.evaluates_expressions = None;
                self.exports_without_comments = None;
                self.finish_export();
            }
            Some(ExportChoice::ChangeTarget) => {
                let target = preview.target.clone();
                self.export_preview = None;
                self.file_dialog = Some(FileDialog::for_exporting(&target));
            }
            Some(ExportChoice::Cancel) => {
                self.evaluates_expressions = None;
                self.exports_without_comments = None;
                self.export_preview = None;
            }
            Some(ExportChoice::KeepLooseGeometry(keeps)) => {
                self.keeps_loose_geometry = keeps;
                let target = preview.target.clone();
                self.begin_export(Some(target));
            }
            Some(ExportChoice::LeaveCommentsOut(leaves_out)) => {
                self.exports_without_comments = Some(leaves_out);
                let target = preview.target.clone();
                self.begin_export(Some(target));
            }
            Some(ExportChoice::EvaluateExpressions(evaluates)) => {
                self.evaluates_expressions = Some(evaluates);
                let target = preview.target.clone();
                self.begin_export(Some(target));
            }
            None => {}
        }
    }

    /// The file dialog, and what its outcome leads to.
    pub(super) fn show_file_dialog(&mut self, ctx: &egui::Context) {
        let Some(dialog) = &mut self.file_dialog else {
            return;
        };
        let outcome = dialog.show(ctx);
        let purpose = dialog.purpose();
        let folder = dialog.folder().to_path_buf();
        match outcome {
            FileDialogOutcome::Pending => {}
            FileDialogOutcome::Chosen(path) => {
                self.file_dialog = None;
                self.browse_folder = folder;
                match purpose {
                    FileDialogPurpose::Open => {
                        self.open_path(&path);
                    }
                    FileDialogPurpose::OpenCase => self.open_case(&path),
                    FileDialogPurpose::Export => self.begin_export(Some(path)),
                    FileDialogPurpose::NewFromTemplate => {
                        self.create_from_template(&path);
                    }
                    FileDialogPurpose::NewEmpty => {
                        self.create_empty_dictionary(&path);
                    }
                    FileDialogPurpose::AddGeometry => self.add_surface_file(&path),
                }
            }
            FileDialogOutcome::Cancelled => {
                self.file_dialog = None;
                self.browse_folder = folder;
                if purpose == FileDialogPurpose::Export {
                    // Back to the export dialog with the previous target.
                    self.begin_export(None);
                }
            }
        }
    }
}
