//! A small file dialog drawn with egui, so no system dialog library is needed: a folder
//! field, the folder's contents and a file-name field.

use crate::ui::help::HelpHover;
use crate::ui::widgets::button_if;
use std::path::{Path, PathBuf};

use foam_io::BLOCK_MESH_DICT_NAME;
use project_storage::user_home_folder;

use crate::compatibility::translation::drive_roots;
use crate::project::resolved_path;
use crate::reports::severity_colour;
use text_src::{LabelId, Message, help, labels, status};

/// Height of the folder listing, in points.
const LISTING_HEIGHT: f32 = 320.0;
/// Width of the dialog, in points.
const DIALOG_WIDTH: f32 = 560.0;

/// What the dialog is for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FileDialogPurpose {
    /// Choosing an existing dictionary to open.
    Open,
    /// Choosing where to write a dictionary.
    Export,
    /// Choosing a case folder; its blockMesh dictionaries are looked up afterwards.
    OpenCase,
    /// Choosing where a new dictionary from a template is written.
    NewFromTemplate,
    /// Choosing where a new, empty dictionary is written.
    NewEmpty,
    /// Choosing a surface file (STL or OBJ) to add as geometry.
    AddGeometry,
}

/// One entry of a folder.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FolderEntry {
    /// File or folder name.
    pub name: String,
    /// True for a folder.
    pub is_folder: bool,
}

/// What happened in the dialog this frame.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FileDialogOutcome {
    /// Still open.
    Pending,
    /// The user chose this file.
    Chosen(PathBuf),
    /// The user closed the dialog.
    Cancelled,
}

/// The contents of `folder`: sub-folders first, then files, each sorted by name ignoring
/// case. Hidden entries (starting with `.`) are left out.
///
/// # Errors
/// The folder cannot be read.
pub fn list_folder(folder: &Path) -> std::io::Result<Vec<FolderEntry>> {
    let mut entries: Vec<FolderEntry> = std::fs::read_dir(folder)?
        .flatten()
        .filter_map(|entry| {
            let name = entry.file_name().to_string_lossy().into_owned();
            if name.starts_with('.') {
                return None;
            }
            let is_folder = entry.path().is_dir();
            Some(FolderEntry { name, is_folder })
        })
        .collect();
    entries.sort_by(|a, b| {
        b.is_folder
            .cmp(&a.is_folder)
            .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
    });
    Ok(entries)
}

/// State of an open file dialog.
#[derive(Clone, Debug)]
pub struct FileDialog {
    purpose: FileDialogPurpose,
    folder: PathBuf,
    folder_text: String,
    file_name: String,
    entries: Vec<FolderEntry>,
    listing_error: Option<String>,
    /// Drive roots offered as buttons (Windows), read when the dialog opens.
    drives: Vec<PathBuf>,
}

impl FileDialog {
    /// A dialog for opening a dictionary, starting in `folder`.
    pub fn for_opening(folder: &Path) -> Self {
        Self::new(FileDialogPurpose::Open, folder, String::new())
    }

    /// A dialog for choosing a case folder, starting in `folder`.
    pub fn for_opening_case(folder: &Path) -> Self {
        Self::new(FileDialogPurpose::OpenCase, folder, String::new())
    }

    /// A dialog for choosing where to export, starting at `suggested`.
    pub fn for_exporting(suggested: &Path) -> Self {
        let folder = suggested.parent().unwrap_or(Path::new("."));
        let name = suggested
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_else(|| BLOCK_MESH_DICT_NAME.to_string());
        Self::new(FileDialogPurpose::Export, folder, name)
    }

    /// A dialog for choosing a surface file to add as geometry, starting in `folder`.
    pub fn for_adding_geometry(folder: &Path) -> Self {
        Self::new(FileDialogPurpose::AddGeometry, folder, String::new())
    }

    /// A dialog for choosing where a new dictionary goes, starting in `folder` with the name
    /// `blockMeshDict`.
    pub fn for_creating(folder: &Path) -> Self {
        Self::new(
            FileDialogPurpose::NewFromTemplate,
            folder,
            BLOCK_MESH_DICT_NAME.to_string(),
        )
    }

    /// A dialog for choosing where a new, empty dictionary goes, starting in `folder` with
    /// the name `blockMeshDict`.
    pub fn for_creating_empty(folder: &Path) -> Self {
        Self::new(
            FileDialogPurpose::NewEmpty,
            folder,
            BLOCK_MESH_DICT_NAME.to_string(),
        )
    }

    fn new(purpose: FileDialogPurpose, folder: &Path, file_name: String) -> Self {
        let mut dialog = Self {
            purpose,
            folder: PathBuf::new(),
            folder_text: String::new(),
            file_name,
            entries: Vec::new(),
            listing_error: None,
            drives: drive_roots(),
        };
        dialog.go_to(folder);
        dialog
    }

    /// What the dialog is for.
    pub fn purpose(&self) -> FileDialogPurpose {
        self.purpose
    }

    /// The folder shown.
    pub fn folder(&self) -> &Path {
        &self.folder
    }

    /// Shows the contents of `folder` (read once, not every frame).
    fn go_to(&mut self, folder: &Path) {
        let folder = resolved_path(folder);
        match list_folder(&folder) {
            Ok(entries) => {
                self.entries = entries;
                self.listing_error = None;
            }
            Err(error) => {
                self.entries.clear();
                self.listing_error = Some(
                    Message::new(status::window::file_dialog::FOLDER_UNREADABLE)
                        .with("error", error)
                        .resolve(),
                );
            }
        }
        self.folder_text = folder.display().to_string();
        self.folder = folder;
    }

    /// True for a file the dialog is after, shown in bold: surface files when adding
    /// geometry, else blockMesh dictionaries.
    fn is_highlighted(&self, name: &str) -> bool {
        if self.purpose == FileDialogPurpose::AddGeometry {
            use crate::project::geometry::{
                STEP_FILE_EXTENSIONS, SURFACE_FILE_EXTENSIONS, extension_of,
            };
            let extension = extension_of(Path::new(name));
            (SURFACE_FILE_EXTENSIONS.iter())
                .chain(&STEP_FILE_EXTENSIONS)
                .any(|known| *known == extension)
        } else {
            name.contains(BLOCK_MESH_DICT_NAME)
        }
    }

    /// The file the dialog would choose now, if a name is given.
    fn chosen_path(&self) -> Option<PathBuf> {
        let name = self.file_name.trim();
        (!name.is_empty()).then(|| self.folder.join(name))
    }

    /// Draws the dialog as a modal window.
    pub fn show(&mut self, ctx: &egui::Context) -> FileDialogOutcome {
        let mut outcome = FileDialogOutcome::Pending;
        let response = egui::Modal::new(egui::Id::new("file_dialog")).show(ctx, |ui| {
            crate::ui::help::window_area(ui, text_src::help::file_dialog::WINDOW);
            ui.set_width(DIALOG_WIDTH);
            let (title, confirm) = self.purpose.texts();
            ui.heading(text_src::label(title));
            let is_case = self.purpose == FileDialogPurpose::OpenCase;
            if is_case {
                ui.weak(text_src::label(
                    labels::file_dialog::GO_INTO_CASE_FOLDER_ONE,
                ));
            }
            ui.add_space(4.0);
            let mut next_folder = self.show_places(ui);
            if let Some(error) = &self.listing_error {
                let colour = severity_colour(ui.visuals(), diagnostics::Severity::Error);
                ui.colored_label(colour, error);
            }
            egui::Frame::group(ui.style()).show(ui, |ui| match self.show_listing(ui) {
                Some(Picked::Folder(name)) => next_folder = Some(self.folder.join(name)),
                Some(Picked::File(name)) => {
                    outcome = FileDialogOutcome::Chosen(self.folder.join(name));
                }
                None => {}
            });
            let mut is_confirmed = false;
            if !is_case {
                ui.horizontal(|ui| {
                    ui.label(text_src::label(labels::file_dialog::FILE_NAME));
                    let field = egui::TextEdit::singleline(&mut self.file_name)
                        .desired_width(f32::INFINITY);
                    is_confirmed = is_entered(ui, field);
                });
            }
            ui.add_space(6.0);
            let chosen = if is_case {
                Some(self.folder.clone())
            } else {
                self.chosen_path()
            };
            ui.horizontal(|ui| {
                is_confirmed |= button_if(ui, chosen.is_some(), confirm).clicked();
                if let Some(path) = chosen.filter(|_| is_confirmed) {
                    outcome = FileDialogOutcome::Chosen(path);
                }
                if ui.button(text_src::label(labels::common::CANCEL)).clicked() {
                    outcome = FileDialogOutcome::Cancelled;
                }
            });
            if let Some(folder) = next_folder {
                self.go_to(&folder);
            }
        });
        if outcome == FileDialogOutcome::Pending && response.should_close() {
            outcome = FileDialogOutcome::Cancelled;
        }
        outcome
    }

    /// The row of the folder (up, home, its path to type) and the drives of the computer. The
    /// folder to go to, if one was chosen.
    fn show_places(&mut self, ui: &mut egui::Ui) -> Option<PathBuf> {
        let mut next_folder = None;
        ui.horizontal(|ui| {
            let up = ui.button(text_src::label(labels::file_dialog::UP));
            if up.help(help::file_dialog::PARENT_FOLDER).clicked() {
                next_folder = self.folder.parent().map(Path::to_path_buf);
            }
            if let Some(home) = user_home_folder()
                && (ui.button(text_src::label(labels::file_dialog::HOME))).clicked()
            {
                next_folder = Some(home);
            }
            let field = egui::TextEdit::singleline(&mut self.folder_text)
                .desired_width(f32::INFINITY)
                .hint_text(text_src::label(labels::file_dialog::FOLDER));
            if is_entered(ui, field) {
                next_folder = Some(PathBuf::from(self.folder_text.trim()));
            }
        });
        if !self.drives.is_empty() {
            ui.horizontal_wrapped(|ui| {
                ui.label(text_src::label(labels::file_dialog::DRIVES));
                for drive in &self.drives {
                    if ui.button(drive.display().to_string()).clicked() {
                        next_folder = Some(drive.clone());
                    }
                }
            });
        }
        next_folder
    }

    /// The list of the folder. A click on a file puts its name in the field; the entry that
    /// was picked, if one was. Files are for orientation only when a case is opened.
    fn show_listing(&mut self, ui: &mut egui::Ui) -> Option<Picked> {
        let mut picked = None;
        let mut named = None;
        let row_height = ui.spacing().interact_size.y;
        egui::ScrollArea::vertical()
            .max_height(LISTING_HEIGHT)
            .min_scrolled_height(LISTING_HEIGHT)
            .auto_shrink([false, false])
            .show_rows(ui, row_height, self.entries.len(), |ui, rows| {
                for entry in &self.entries[rows] {
                    let name = &entry.name;
                    if entry.is_folder {
                        if ui.selectable_label(false, format!("{name}/")).clicked() {
                            picked = Some(Picked::Folder(name.clone()));
                        }
                        continue;
                    }
                    let text = egui::RichText::new(name);
                    let text = if self.is_highlighted(name) {
                        text.strong()
                    } else {
                        text.weak()
                    };
                    let row = ui.selectable_label(*name == self.file_name, text);
                    if self.purpose == FileDialogPurpose::OpenCase {
                        continue;
                    }
                    if row.double_clicked() {
                        picked = Some(Picked::File(name.clone()));
                    }
                    if row.clicked() {
                        named = Some(name.clone());
                    }
                }
                if self.entries.is_empty() && self.listing_error.is_none() {
                    ui.weak(text_src::label(labels::file_dialog::THIS_FOLDER_IS_EMPTY));
                }
            });
        if let Some(name) = named {
            self.file_name = name;
        }
        picked
    }
}

/// An entry of the listing that was picked: a folder to go into, or a file to take.
enum Picked {
    Folder(String),
    File(String),
}

/// Shows a text field; true if Enter was pressed in it.
fn is_entered(ui: &mut egui::Ui, field: egui::TextEdit) -> bool {
    ui.add(field).lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter))
}

impl FileDialogPurpose {
    /// The dialog's title and the text of the button that takes the file.
    fn texts(self) -> (LabelId, LabelId) {
        use FileDialogPurpose as Purpose;
        match self {
            Purpose::Open => (
                labels::file_dialog::OPEN_BLOCKMESHDICT,
                labels::file_dialog::OPEN,
            ),
            Purpose::Export => (
                labels::file_dialog::EXPORT_BLOCKMESHDICT_TO,
                labels::file_dialog::CHOOSE,
            ),
            Purpose::OpenCase => (
                labels::file_dialog::OPEN_CASE_FOLDER,
                labels::file_dialog::OPEN_THIS_FOLDER,
            ),
            Purpose::NewFromTemplate | Purpose::NewEmpty => (
                labels::file_dialog::WRITE_NEW_BLOCKMESHDICT_TO,
                labels::file_dialog::CREATE,
            ),
            Purpose::AddGeometry => (
                labels::file_dialog::ADD_SURFACE_FILE_STL_OR,
                labels::file_dialog::ADD,
            ),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn folders_come_first_and_hidden_entries_are_left_out() {
        let folder = std::env::temp_dir()
            .join("gui4blockmesh_file_dialog_tests")
            .join(std::process::id().to_string());
        let _ = std::fs::remove_dir_all(&folder);
        std::fs::create_dir_all(folder.join("system")).unwrap();
        std::fs::create_dir_all(folder.join("Constant")).unwrap();
        std::fs::write(folder.join("blockMeshDict"), "").unwrap();
        std::fs::write(folder.join("Allrun"), "").unwrap();
        std::fs::write(folder.join(".hidden"), "").unwrap();
        let names: Vec<(String, bool)> = list_folder(&folder)
            .unwrap()
            .into_iter()
            .map(|e| (e.name, e.is_folder))
            .collect();
        assert_eq!(
            names,
            [
                ("Constant".to_string(), true),
                ("system".to_string(), true),
                ("Allrun".to_string(), false),
                ("blockMeshDict".to_string(), false),
            ]
        );
    }

    #[test]
    fn an_export_dialog_starts_in_the_folder_of_the_suggested_file() {
        let folder = std::env::temp_dir();
        let dialog = FileDialog::for_exporting(&folder.join("blockMeshDict"));
        assert_eq!(dialog.purpose(), FileDialogPurpose::Export);
        assert_eq!(
            dialog.chosen_path().unwrap().file_name().unwrap(),
            "blockMeshDict"
        );
        assert_eq!(dialog.folder(), resolved_path(&folder).as_path());
    }
}
