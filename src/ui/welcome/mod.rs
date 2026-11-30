//! The welcome screen, shown while no dictionary is open: the ways to start and the recently
//! opened dictionaries.

use std::path::{Path, PathBuf};

use project_storage::RecentProject;

use crate::project::session::describe_age;
use crate::project::short_path;

/// Widest the welcome screen gets, in points.
const WELCOME_MAX_WIDTH: f32 = 820.0;
/// Size of the start buttons, in points.
const START_BUTTON_SIZE: egui::Vec2 = egui::vec2(300.0, 30.0);

/// What the user chose on the welcome screen.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum WelcomeChoice {
    /// Choose a blockMeshDict file.
    OpenDictionary,
    /// Choose a case folder.
    OpenCase,
    /// Open a recently opened dictionary.
    OpenRecent(PathBuf),
    /// Remove an entry (whose file is gone) from the recent list.
    ForgetRecent(String),
    /// Start a new dictionary from a template.
    NewFromTemplate,
    /// Start a new, empty dictionary.
    NewDictionary,
}

/// What the welcome screen shows.
#[derive(Clone, Debug)]
pub struct WelcomeContent<'a> {
    /// Recently opened dictionaries, newest first.
    pub recent: &'a [RecentProject],
    /// Now, in seconds since 1970, to say how long ago each was opened.
    pub now_unix_seconds: u64,
    /// Where settings and the recent list are kept, if anywhere.
    pub store_folder: Option<&'a Path>,
    /// The key that opens a dictionary in the active keymap; empty without one.
    pub open_dictionary_key: String,
    /// The key that opens a case folder in the active keymap; empty without one.
    pub open_case_key: String,
    /// The key that starts a new dictionary in the active keymap; empty without one.
    pub new_dictionary_key: String,
}

/// A start button label with its key, if it has one.
fn with_key(label: &str, key: &str) -> String {
    if key.is_empty() {
        label.to_string()
    } else {
        format!("{label}   ({key})")
    }
}

/// A start button that works.
fn start_button(ui: &mut egui::Ui, label: &str, hint: &str) -> bool {
    ui.add(egui::Button::new(label).min_size(START_BUTTON_SIZE))
        .on_hover_text(hint)
        .clicked()
}

/// A disabled start button for a way that is planned; `when` says so on hover.
fn later_button(ui: &mut egui::Ui, label: &str, when: &str) {
    ui.add_enabled(false, egui::Button::new(label).min_size(START_BUTTON_SIZE))
        .on_disabled_hover_text(when);
}

/// Draws the welcome screen into the viewport area and returns the user's choice, if any.
pub fn show_welcome(ui: &mut egui::Ui, content: &WelcomeContent) -> Option<WelcomeChoice> {
    let mut choice = None;
    egui::ScrollArea::vertical()
        .auto_shrink([false, false])
        .show(ui, |ui| {
            ui.vertical_centered(|ui| {
                ui.set_max_width(WELCOME_MAX_WIDTH);
                ui.add_space(40.0);
                ui.heading(egui::RichText::new("gui4blockMesh").size(28.0));
                ui.label("Build and check OpenFOAM 14 blockMeshDict files.");
                ui.add_space(28.0);
            });
            ui.vertical_centered(|ui| {
                ui.set_max_width(WELCOME_MAX_WIDTH);
                ui.columns(2, |columns| {
                    let start = &mut columns[0];
                    start.strong("Start");
                    start.add_space(6.0);
                    if start_button(
                        start,
                        &with_key("Open a blockMeshDict…", &content.open_dictionary_key),
                        "Any blockMeshDict: system/, system/<region>/, constant/polyMesh/, or a \
                         file meant for blockMesh -dict.",
                    ) {
                        choice = Some(WelcomeChoice::OpenDictionary);
                    }
                    if start_button(
                        start,
                        &with_key("Open a case folder…", &content.open_case_key),
                        "Choose the case folder; its blockMesh dictionaries are found for you.",
                    ) {
                        choice = Some(WelcomeChoice::OpenCase);
                    }
                    if start_button(
                        start,
                        &with_key("New blockMeshDict…", &content.new_dictionary_key),
                        "An empty dictionary, written where you choose; then build it with \
                         Mesh > Create.",
                    ) {
                        choice = Some(WelcomeChoice::NewDictionary);
                    }
                    if start_button(
                        start,
                        "New from a template…",
                        "A box, channel, O-grid, pipe or wedge to start from, written where you \
                         choose.",
                    ) {
                        choice = Some(WelcomeChoice::NewFromTemplate);
                    }
                    later_button(
                        start,
                        "View a mesh from constant/",
                        "Planned: reading meshes from constant/polyMesh.",
                    );

                    let recent = &mut columns[1];
                    recent.strong("Recent");
                    recent.add_space(6.0);
                    if content.recent.is_empty() {
                        recent.weak("Dictionaries you open are listed here.");
                    }
                    for project in content.recent {
                        if let Some(row_choice) =
                            recent_row(recent, project, content.now_unix_seconds)
                        {
                            choice = Some(row_choice);
                        }
                    }
                });
                ui.add_space(24.0);
                match content.store_folder {
                    Some(folder) => ui.weak(format!(
                        "Settings and the recent list are kept in {}.",
                        folder.display()
                    )),
                    None => {
                        ui.weak("No home folder was found, so nothing is remembered between runs.")
                    }
                };
            });
        });
    choice
}

/// One recent dictionary: its short path as a button, then the full path and its age. A
/// dictionary whose file is gone is greyed out and can be removed from the list.
fn recent_row(
    ui: &mut egui::Ui,
    project: &RecentProject,
    now_unix_seconds: u64,
) -> Option<WelcomeChoice> {
    let path = PathBuf::from(&project.dict_path);
    let age = describe_age(now_unix_seconds, project.last_opened_unix_seconds);
    let mut choice = None;
    ui.horizontal(|ui| {
        if path.is_file() {
            if ui
                .add(egui::Button::new(short_path(&path)).frame(false))
                .on_hover_text(&project.dict_path)
                .clicked()
            {
                choice = Some(WelcomeChoice::OpenRecent(path.clone()));
            }
            ui.weak(age);
        } else {
            ui.weak(format!("{} (not found)", short_path(&path)))
                .on_hover_text(&project.dict_path);
            if ui
                .small_button("Remove")
                .on_hover_text("Remove it from the recent list")
                .clicked()
            {
                choice = Some(WelcomeChoice::ForgetRecent(project.dict_path.clone()));
            }
        }
    });
    choice
}
