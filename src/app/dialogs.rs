//! The app's dialogs and screens around the viewport: the welcome screen, the file dialog,
//! the export dialog with its check, and the choice between a case's dictionaries.

use std::path::PathBuf;

use diagnostics::{Report, ReportList, ReportSource, Severity, count_text};
use project_storage::now_unix_seconds;

use super::ViewportApp;
use crate::input::shortcuts::InputAction;
use crate::project::{prepare_export, resolved_path, short_path, write_companions, write_export};
use crate::reports::severity_colour;
use crate::ui::file_dialog::{FileDialog, FileDialogOutcome, FileDialogPurpose};
use crate::ui::welcome::{WelcomeChoice, WelcomeContent, show_welcome};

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
}

impl ViewportApp {
    /// Checks the model and shows the export dialog for `target` (the last export target,
    /// or the opened file, if `None`).
    pub(super) fn begin_export(&mut self, target: Option<PathBuf>) {
        let Some(document) = &self.document else {
            self.notices
                .post(Severity::Note, "Open a blockMeshDict first.");
            return;
        };
        let target = target.unwrap_or_else(|| document.export_path.clone());
        let options = self.export_options();
        let Some(document) = &self.document else {
            return;
        };
        match prepare_export(document, &target, &options) {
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
                    format!("Nothing can be exported: {error}."),
                );
                self.notices.post(Severity::Error, report.message.clone());
                self.reports.replace_source(ReportSource::Export, [report]);
                self.reports_panel.is_open = true;
            }
        }
    }

    /// Writes the export shown in the export dialog.
    fn finish_export(&mut self) {
        let Some(preview) = self.export_preview.take() else {
            return;
        };
        match write_export(&preview) {
            Ok(written) => {
                let mut message = match &written.backup {
                    Some(backup) => format!(
                        "Exported to {}; the previous version is kept as {}.",
                        written.path.display(),
                        backup.display()
                    ),
                    None => format!("Exported to {}.", written.path.display()),
                };
                match write_companions(&preview) {
                    Ok(companions) => {
                        for companion in companions {
                            message += &format!(" Also written: {}", companion.path.display());
                            if let Some(backup) = companion.backup {
                                message +=
                                    &format!(" (previous version kept as {})", backup.display());
                            }
                            message.push('.');
                        }
                    }
                    Err(error) => {
                        message +=
                            &format!(" The dictionaries beside it could not be written: {error}.");
                        self.notices.post(Severity::Error, message.clone());
                    }
                }
                self.notices
                    .post(Severity::Note, short_path(&written.path) + " written.");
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
            }
            Err(error) => {
                let message = format!(
                    "{} could not be written: {error}. Nothing was changed.",
                    preview.target.display()
                );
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
            ui.set_width(CASE_CHOICE_WIDTH);
            ui.heading("Which dictionary?");
            ui.label(format!(
                "{} has several blockMesh dictionaries.",
                case.case_folder.display()
            ));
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
            if ui.button("Cancel").clicked() {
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
            ui.set_width(EXPORT_DIALOG_WIDTH);
            ui.heading("Export blockMeshDict");
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                ui.label("To:");
                ui.add(
                    egui::Label::new(
                        egui::RichText::new(preview.target.display().to_string()).monospace(),
                    )
                    .wrap(),
                );
            });
            if ui.button("Choose another file…").clicked() {
                choice = Some(ExportChoice::ChangeTarget);
            }
            if preview.does_replace_file {
                ui.label(format!(
                    "The file exists and is replaced. Its current version is kept as {}.",
                    preview
                        .backup_path()
                        .file_name()
                        .map(|n| n.to_string_lossy().into_owned())
                        .unwrap_or_default()
                ));
            }
            for companion in &preview.companions {
                let name = companion
                    .target
                    .file_name()
                    .map(|n| n.to_string_lossy().into_owned())
                    .unwrap_or_default();
                let replaced = if companion.does_replace_file {
                    " (it exists: replaced, its current version kept as a backup)"
                } else {
                    ""
                };
                ui.label(format!("Also writes {name} beside it{replaced}."));
            }
            ui.separator();
            ui.label(format!("Check before export: {}.", counts.summary_text()));
            if counts.n_errors > 0 {
                ui.colored_label(
                    severity_colour(ui.visuals(), Severity::Error),
                    "blockMesh will probably stop on the errors. They are listed in the reports \
                     panel; the file can be written anyway.",
                );
            }
            if preview.has_parametric_expressions {
                let kept = if preview.does_replace_file {
                    " The original, with its variables, stays in the backup."
                } else {
                    ""
                };
                ui.colored_label(
                    severity_colour(ui.visuals(), Severity::Warning),
                    format!(
                        "The original uses parametric expressions ($variables, #calc, \
                         #include, ...). They are written as plain numbers, without the \
                         variables.{kept}"
                    ),
                );
            }
            let n_loose = preview.n_loose_edges + preview.n_loose_faces;
            if n_loose > 0 {
                let mut keeps = preview.keeps_loose_geometry;
                let what = match (preview.n_loose_edges, preview.n_loose_faces) {
                    (0, n_faces) => count_text(n_faces, "loose face", "loose faces"),
                    (n_edges, 0) => count_text(n_edges, "loose edge", "loose edges"),
                    (n_edges, n_faces) => format!(
                        "{} and {}",
                        count_text(n_edges, "loose edge", "loose edges"),
                        count_text(n_faces, "loose face", "loose faces")
                    ),
                };
                if ui
                    .checkbox(&mut keeps, format!("Keep {what} as comments"))
                    .changed()
                {
                    choice = Some(ExportChoice::KeepLooseGeometry(keeps));
                }
                ui.label(
                    egui::RichText::new(
                        "No block uses them. blockMesh ignores the comments; gui4blockMesh \
                         reads them back when the file is opened again. Left out, they are \
                         not in the file.",
                    )
                    .small()
                    .weak(),
                );
            }
            if n_relations + n_locks > 0 {
                ui.label(
                    egui::RichText::new(format!(
                        "{} and {} are kept as comments: blockMesh ignores them, gui4blockMesh \
                         reads them back. Those on edges that are not written go with them.",
                        count_text(n_relations, "relation", "relations"),
                        count_text(n_locks, "lock", "locks")
                    ))
                    .small()
                    .weak(),
                );
            }
            if preview.n_comments_dropped > 0 {
                let kept = if preview.does_replace_file {
                    " They stay in the backup."
                } else {
                    ""
                };
                ui.colored_label(
                    severity_colour(ui.visuals(), Severity::Warning),
                    format!(
                        "The original has {}. Comments are not kept yet, so the exported \
                         file has none.{kept}",
                        count_text(preview.n_comments_dropped, "comment", "comments")
                    ),
                );
            }
            ui.separator();
            ui.horizontal(|ui| {
                if ui.button("Export").clicked() {
                    choice = Some(ExportChoice::Export);
                }
                if ui.button("Cancel").clicked() {
                    choice = Some(ExportChoice::Cancel);
                }
            });
        });
        if choice.is_none() && response.should_close() {
            choice = Some(ExportChoice::Cancel);
        }
        match choice {
            Some(ExportChoice::Export) => self.finish_export(),
            Some(ExportChoice::ChangeTarget) => {
                let target = preview.target.clone();
                self.export_preview = None;
                self.file_dialog = Some(FileDialog::for_exporting(&target));
            }
            Some(ExportChoice::Cancel) => self.export_preview = None,
            Some(ExportChoice::KeepLooseGeometry(keeps)) => {
                self.keeps_loose_geometry = keeps;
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
