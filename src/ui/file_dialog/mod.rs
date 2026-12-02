//! A small file dialog drawn with egui, so no system dialog library is needed: a folder
//! field, the folder's contents and a file-name field.

use crate::ui::help::HelpHover;
use std::path::{Path, PathBuf};

use foam_io::BLOCK_MESH_DICT_NAME;
use project_storage::user_home_folder;

use crate::compatibility::translation::drive_roots;
use crate::project::resolved_path;
use crate::reports::severity_colour;
use text_src::{Message, help, labels, status};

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
            let extension = Path::new(name)
                .extension()
                .map(|e| e.to_string_lossy().to_lowercase())
                .unwrap_or_default();
            crate::project::geometry::SURFACE_FILE_EXTENSIONS.contains(&extension.as_str())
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
            ui.heading(match self.purpose {
                FileDialogPurpose::Open => text_src::label(labels::file_dialog::OPEN_BLOCKMESHDICT),
                FileDialogPurpose::Export => {
                    text_src::label(labels::file_dialog::EXPORT_BLOCKMESHDICT_TO)
                }
                FileDialogPurpose::OpenCase => {
                    text_src::label(labels::file_dialog::OPEN_CASE_FOLDER)
                }
                FileDialogPurpose::NewFromTemplate | FileDialogPurpose::NewEmpty => {
                    text_src::label(labels::file_dialog::WRITE_NEW_BLOCKMESHDICT_TO)
                }
                FileDialogPurpose::AddGeometry => {
                    text_src::label(labels::file_dialog::ADD_SURFACE_FILE_STL_OR)
                }
            });
            if self.purpose == FileDialogPurpose::OpenCase {
                ui.weak(text_src::label(
                    labels::file_dialog::GO_INTO_CASE_FOLDER_ONE,
                ));
            }
            ui.add_space(4.0);
            let mut next_folder: Option<PathBuf> = None;
            ui.horizontal(|ui| {
                if ui
                    .button(text_src::label(labels::file_dialog::UP))
                    .help(help::file_dialog::PARENT_FOLDER)
                    .clicked()
                {
                    if let Some(parent) = self.folder.parent() {
                        next_folder = Some(parent.to_path_buf());
                    }
                }
                if let Some(home) = user_home_folder() {
                    if ui
                        .button(text_src::label(labels::file_dialog::HOME))
                        .clicked()
                    {
                        next_folder = Some(home);
                    }
                }
                let field = ui.add(
                    egui::TextEdit::singleline(&mut self.folder_text)
                        .desired_width(f32::INFINITY)
                        .hint_text(text_src::label(labels::file_dialog::FOLDER)),
                );
                if field.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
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
            if let Some(error) = &self.listing_error {
                ui.colored_label(
                    severity_colour(ui.visuals(), diagnostics::Severity::Error),
                    error,
                );
            }
            let row_height = ui.spacing().interact_size.y;
            egui::Frame::group(ui.style()).show(ui, |ui| {
                egui::ScrollArea::vertical()
                    .max_height(LISTING_HEIGHT)
                    .min_scrolled_height(LISTING_HEIGHT)
                    .auto_shrink([false, false])
                    .show_rows(ui, row_height, self.entries.len(), |ui, rows| {
                        for entry in &self.entries[rows] {
                            let text = if entry.is_folder {
                                egui::RichText::new(format!("{}/", entry.name))
                            } else if self.is_highlighted(&entry.name) {
                                egui::RichText::new(&entry.name).strong()
                            } else {
                                egui::RichText::new(&entry.name).weak()
                            };
                            let is_selected = !entry.is_folder && entry.name == self.file_name;
                            let row = ui.selectable_label(is_selected, text);
                            if entry.is_folder {
                                if row.clicked() {
                                    next_folder = Some(self.folder.join(&entry.name));
                                }
                            } else if self.purpose == FileDialogPurpose::OpenCase {
                                // Files are shown for orientation only.
                            } else if row.double_clicked() {
                                self.file_name = entry.name.clone();
                                outcome = FileDialogOutcome::Chosen(self.folder.join(&entry.name));
                            } else if row.clicked() {
                                self.file_name = entry.name.clone();
                            }
                        }
                        if self.entries.is_empty() && self.listing_error.is_none() {
                            ui.weak(text_src::label(labels::file_dialog::THIS_FOLDER_IS_EMPTY));
                        }
                    });
            });
            if self.purpose != FileDialogPurpose::OpenCase {
                ui.horizontal(|ui| {
                    ui.label(text_src::label(labels::file_dialog::FILE_NAME));
                    let field = ui.add(
                        egui::TextEdit::singleline(&mut self.file_name)
                            .desired_width(f32::INFINITY),
                    );
                    if field.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                        if let Some(path) = self.chosen_path() {
                            outcome = FileDialogOutcome::Chosen(path);
                        }
                    }
                });
            }
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                let label = match self.purpose {
                    FileDialogPurpose::Open => text_src::label(labels::file_dialog::OPEN),
                    FileDialogPurpose::Export => text_src::label(labels::file_dialog::CHOOSE),
                    FileDialogPurpose::OpenCase => {
                        text_src::label(labels::file_dialog::OPEN_THIS_FOLDER)
                    }
                    FileDialogPurpose::NewFromTemplate | FileDialogPurpose::NewEmpty => {
                        text_src::label(labels::file_dialog::CREATE)
                    }
                    FileDialogPurpose::AddGeometry => text_src::label(labels::file_dialog::ADD),
                };
                let chosen = if self.purpose == FileDialogPurpose::OpenCase {
                    Some(self.folder.clone())
                } else {
                    self.chosen_path()
                };
                if ui
                    .add_enabled(chosen.is_some(), egui::Button::new(label))
                    .clicked()
                {
                    if let Some(path) = chosen {
                        outcome = FileDialogOutcome::Chosen(path);
                    }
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
