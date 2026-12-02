//! The welcome screen, shown while no dictionary is open: the ways to start and the recently
//! opened dictionaries.

use crate::ui::help::HelpHover;
use std::path::{Path, PathBuf};

use project_storage::RecentProject;
use text_src::{HelpId, Message, help, labels, status};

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
fn start_button(ui: &mut egui::Ui, label: &str, hint_id: HelpId) -> bool {
    ui.add(egui::Button::new(label).min_size(START_BUTTON_SIZE))
        .help(hint_id)
        .clicked()
}

/// A disabled start button for a way that is planned; the help text `when_id` says so on hover.
fn later_button(ui: &mut egui::Ui, label: &str, when_id: HelpId) {
    ui.add_enabled(false, egui::Button::new(label).min_size(START_BUTTON_SIZE))
        .disabled_help(when_id);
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
                ui.heading(
                    egui::RichText::new(text_src::label(labels::welcome::GUI4BLOCKMESH)).size(28.0),
                );
                ui.label(text_src::label(
                    labels::welcome::BUILD_AND_CHECK_OPENFOAM_14,
                ));
                ui.add_space(28.0);
            });
            ui.vertical_centered(|ui| {
                ui.set_max_width(WELCOME_MAX_WIDTH);
                ui.columns(2, |columns| {
                    let start = &mut columns[0];
                    start.strong(text_src::label(labels::welcome::START));
                    start.add_space(6.0);
                    if start_button(
                        start,
                        &with_key(
                            text_src::label(labels::welcome::OPEN_A_DICTIONARY),
                            &content.open_dictionary_key,
                        ),
                        help::welcome::OPEN_DICTIONARY,
                    ) {
                        choice = Some(WelcomeChoice::OpenDictionary);
                    }
                    if start_button(
                        start,
                        &with_key(
                            text_src::label(labels::welcome::OPEN_A_CASE_FOLDER),
                            &content.open_case_key,
                        ),
                        help::welcome::OPEN_CASE,
                    ) {
                        choice = Some(WelcomeChoice::OpenCase);
                    }
                    if start_button(
                        start,
                        &with_key(
                            text_src::label(labels::welcome::NEW_DICTIONARY),
                            &content.new_dictionary_key,
                        ),
                        help::welcome::NEW_DICTIONARY,
                    ) {
                        choice = Some(WelcomeChoice::NewDictionary);
                    }
                    if start_button(
                        start,
                        text_src::label(labels::welcome::NEW_FROM_TEMPLATE),
                        help::welcome::NEW_FROM_TEMPLATE,
                    ) {
                        choice = Some(WelcomeChoice::NewFromTemplate);
                    }
                    later_button(
                        start,
                        text_src::label(labels::welcome::VIEW_MESH_FROM_CONSTANT),
                        help::welcome::VIEW_CONSTANT_LATER,
                    );

                    let recent = &mut columns[1];
                    recent.strong(text_src::label(labels::welcome::RECENT));
                    recent.add_space(6.0);
                    if content.recent.is_empty() {
                        recent.weak(text_src::label(
                            labels::welcome::DICTIONARIES_YOU_OPEN_ARE_LISTED,
                        ));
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
                    Some(folder) => ui.weak(
                        Message::new(status::window::welcome::KEPT_IN)
                            .with("folder", folder.display())
                            .resolve(),
                    ),
                    None => ui.weak(text_src::label(labels::welcome::NO_HOME_FOLDER_WAS_FOUND)),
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
            ui.weak(
                Message::new(status::window::welcome::NOT_FOUND)
                    .with("path", short_path(&path))
                    .resolve(),
            )
            .on_hover_text(&project.dict_path);
            if ui
                .small_button(text_src::label(labels::welcome::REMOVE_RECENT))
                .help(help::welcome::REMOVE_RECENT)
                .clicked()
            {
                choice = Some(WelcomeChoice::ForgetRecent(project.dict_path.clone()));
            }
        }
    });
    choice
}
