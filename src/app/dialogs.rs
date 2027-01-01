//! The app's dialogs and screens around the viewport: the welcome screen, the file dialog and
//! the choice between a case's dictionaries.

use project_storage::now_unix_seconds;

use super::ViewportApp;
use crate::input::shortcuts::InputAction;
use crate::project::short_path;
use crate::ui::file_dialog::{FileDialogOutcome, FileDialogPurpose};
use crate::ui::welcome::{WelcomeChoice, WelcomeContent, show_welcome};
use text_src::{Message, labels, status};

/// Width of the dialog that picks one of several dictionaries in a case, in points.
const CASE_CHOICE_WIDTH: f32 = 420.0;

impl ViewportApp {
    /// The welcome screen in place of the viewport, and what its choice leads to. Returns the
    /// area it used.
    pub(super) fn show_welcome_screen(&mut self, ui: &mut egui::Ui) -> egui::Rect {
        let rect = ui.available_rect_before_wrap();
        let content = WelcomeContent {
            recent: self.settings.session.recent(),
            now_unix_seconds: now_unix_seconds(),
            store_folder: self.settings.session.store_folder(),
            open_dictionary_key: self
                .settings
                .keymap
                .key_text(ui.ctx(), InputAction::OpenDictionary),
            open_case_key: self
                .settings
                .keymap
                .key_text(ui.ctx(), InputAction::OpenCase),
            new_dictionary_key: self
                .settings
                .keymap
                .key_text(ui.ctx(), InputAction::NewDictionary),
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
                if let Some(problem) = self.settings.session.forget(&path) {
                    self.messages.reports.push(problem);
                }
            }
        }
    }

    /// Asks which dictionary of a case to open, when it has several.
    pub(super) fn show_case_choice(&mut self, ctx: &egui::Context) {
        let Some(case) = &self.files.case_choice else {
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
            self.files.case_choice = None;
        }
        if let Some(path) = chosen {
            self.open_path(&path);
        }
    }

    /// The file dialog, and what its outcome leads to.
    pub(super) fn show_file_dialog(&mut self, ctx: &egui::Context) {
        let Some(dialog) = &mut self.files.dialog else {
            return;
        };
        let outcome = dialog.show(ctx);
        let purpose = dialog.purpose();
        let folder = dialog.folder().to_path_buf();
        match outcome {
            FileDialogOutcome::Pending => {}
            FileDialogOutcome::Chosen(path) => {
                self.files.dialog = None;
                self.files.browse_folder = folder;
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
                    FileDialogPurpose::AddGeometry => self.begin_geometry_import(&path),
                }
            }
            FileDialogOutcome::Cancelled => {
                self.files.dialog = None;
                self.files.browse_folder = folder;
                if purpose == FileDialogPurpose::Export {
                    // Back to the export dialog with the previous target.
                    self.begin_export(None);
                }
            }
        }
    }
}
