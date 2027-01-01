//! Preferences and user settings in the app: the settings in force (the
//! user's, with the open project's overrides laid over them), the theme, and the
//! preferences window (Edit > Preferences…).
//!
//! Every change in the window applies at once. User settings go to `settings.ron`; a row
//! with a "this project" switch can be set for the open project alone, in its sidecar.
//! What can be overridden per project: everything about tool behaviour, units and what is
//! written to the dictionary; appearance, view, navigation and keys are the user's alone.

mod in_force;
mod pages;
mod theme;

use crate::ui::help::HelpHover;
use project_storage::{ProjectOverrides, UnitSetting, UserSettings};

use self::pages::{Edited, appearance_page, editing_page, general_page, navigation_page};
use super::ViewportApp;
use super::key_bindings::show_keys_tab;
use super::records::{orbit_mode_of, orbit_setting_of, up_axis_setting_of};
use crate::input::keymap::KeymapPreset;
use crate::input::navigation::NavigationPreset;
use crate::input::shortcuts::InputAction;
use crate::viewport::camera::UpAxis;
use diagnostics::Severity;
use text_src::{Message, help, labels, report, status};

/// The tabs of the preferences window.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum PreferencesTab {
    /// Units, dialect, language, autosave, undo.
    #[default]
    General,
    /// Theme, gizmo size, overlays, placeholders for colours.
    Appearance,
    /// Orbiting and the side views.
    Navigation,
    /// How the editing tools behave.
    Editing,
    /// The keymap.
    Keys,
}

impl PreferencesTab {
    /// All tabs, in order.
    pub(super) const ALL: [PreferencesTab; 5] = [
        PreferencesTab::General,
        PreferencesTab::Appearance,
        PreferencesTab::Navigation,
        PreferencesTab::Editing,
        PreferencesTab::Keys,
    ];

    /// Its name.
    fn label(self) -> &'static str {
        match self {
            PreferencesTab::General => text_src::label(labels::preferences::GENERAL),
            PreferencesTab::Appearance => text_src::label(labels::preferences::APPEARANCE),
            PreferencesTab::Navigation => text_src::label(labels::preferences::NAVIGATION),
            PreferencesTab::Editing => text_src::label(labels::preferences::EDITING),
            PreferencesTab::Keys => text_src::label(labels::preferences::KEYS),
        }
    }
}

/// The preferences window's state.
#[derive(Clone, Debug, Default)]
pub(super) struct PreferencesWindow {
    /// The tab shown.
    pub(super) tab: PreferencesTab,
    /// The action whose new key the Keys tab waits for.
    pub(super) capturing: Option<InputAction>,
    /// The Keys tab's filter.
    pub(super) key_filter: String,
}

/// True if `tab` has rows a project can set for itself.
fn has_project_rows(tab: PreferencesTab) -> bool {
    matches!(tab, PreferencesTab::General | PreferencesTab::Editing)
}

/// "Apply as default": makes the project's own values of the rows on `tab` the user's
/// defaults (the project keeps them).
pub(super) fn apply_page_as_default(
    tab: PreferencesTab,
    project: &ProjectOverrides,
    user: &mut UserSettings,
) {
    match tab {
        PreferencesTab::General => {
            if let Some(unit) = &project.display_unit {
                user.units.display = unit.clone();
            }
            if let Some(unit) = &project.write_back_unit {
                user.units.write_back = unit.clone();
            }
            if let Some(digits) = project.significant_digits {
                user.units.significant_digits = digits;
            }
            if let Some(value) = project.exports_numbers_only {
                user.units.exports_numbers_only = value;
            }
            if let Some(value) = project.exports_without_comments {
                user.units.exports_without_comments = value;
            }
            if let Some(dialect) = project.dialect {
                user.dialect = dialect;
            }
        }
        PreferencesTab::Editing => {
            if let Some(value) = project.closes_automatically {
                user.editing.closes_automatically = value;
            }
            if let Some(value) = project.merges_coincident_points {
                user.editing.merges_coincident_points = value;
            }
            if let Some(value) = project.anchors_placed_points {
                user.editing.anchors_placed_points = value;
            }
            if let Some(value) = project.has_live_check {
                user.editing.has_live_check = value;
            }
            if let Some(cells) = project.default_block_cells {
                user.editing.default_block_cells = cells;
            }
            if let Some(value) = project.relation_conflicts {
                user.editing.relation_conflicts = value;
            }
            if let Some(value) = project.max_face_aspect_ratio {
                user.editing.max_face_aspect_ratio = value;
            }
            if let Some(value) = project.min_face_corner_angle {
                user.editing.min_face_corner_angle = value;
            }
        }
        _ => {}
    }
}

/// "Use defaults": the project gives up its own values of the rows on `tab`.
pub(super) fn clear_page(tab: PreferencesTab, project: &mut ProjectOverrides) {
    match tab {
        PreferencesTab::General => {
            project.display_unit = None;
            project.write_back_unit = None;
            project.significant_digits = None;
            project.exports_numbers_only = None;
            project.exports_without_comments = None;
            project.dialect = None;
        }
        PreferencesTab::Editing => {
            project.closes_automatically = None;
            project.merges_coincident_points = None;
            project.anchors_placed_points = None;
            project.has_live_check = None;
            project.default_block_cells = None;
            project.relation_conflicts = None;
            project.max_face_aspect_ratio = None;
            project.min_face_corner_angle = None;
        }
        _ => {}
    }
}

/// True if the project has its own value for a row on `tab`.
fn page_has_overrides(tab: PreferencesTab, project: &ProjectOverrides) -> bool {
    let mut cleared = project.clone();
    clear_page(tab, &mut cleared);
    cleared != *project
}

/// The foot of a page with project rows: what a change applies to, and with an open
/// dictionary "Apply as default" and "Use defaults".
fn project_page_foot(
    ui: &mut egui::Ui,
    tab: PreferencesTab,
    has_project: bool,
    user: &mut UserSettings,
    project: &mut ProjectOverrides,
) {
    ui.separator();
    if !has_project {
        ui.label(
            egui::RichText::new(text_src::label(
                labels::preferences::NO_DICTIONARY_OPEN_CHANGES_HERE,
            ))
            .small()
            .weak(),
        );
        return;
    }
    let scope = match tab {
        PreferencesTab::General => {
            text_src::label(labels::preferences::UNITS_AND_DIALECT_CHANGES_APPLY)
        }
        _ => text_src::label(labels::preferences::CHANGES_ON_THIS_PAGE_APPLY),
    };
    ui.label(egui::RichText::new(scope).small().weak());
    let has_own = page_has_overrides(tab, project);
    ui.horizontal(|ui| {
        if ui
            .add_enabled(
                has_own,
                egui::Button::new(text_src::label(labels::preferences::APPLY_AS_DEFAULT)),
            )
            .help(help::preferences::APPLY_AS_DEFAULT)
            .clicked()
        {
            apply_page_as_default(tab, project, user);
        }
        if ui
            .add_enabled(
                has_own,
                egui::Button::new(text_src::label(labels::preferences::USE_DEFAULTS)),
            )
            .help(help::preferences::USE_DEFAULTS)
            .clicked()
        {
            clear_page(tab, project);
        }
    });
}

impl ViewportApp {
    /// Edit > Close faces and blocks automatically: switches it, for the open project (like
    /// every change in the preferences), else for the user, and says so.
    pub(super) fn toggle_auto_join(&mut self) {
        let is_on = !self.closes_automatically();
        if self.document.is_some() {
            let mut overrides = self.settings.overrides.clone();
            overrides.closes_automatically = Some(is_on);
            self.set_project_overrides(overrides);
        } else {
            let problem = self
                .settings
                .session
                .update_editing_preferences(|p| p.closes_automatically = is_on);
            self.settle_save(report::program::SETTINGS_NOT_SAVED, problem);
        }
        let message_id = if is_on {
            report::preferences::CLOSING_ON
        } else {
            report::preferences::CLOSING_OFF
        };
        self.messages
            .notices
            .post(Severity::Note, Message::new(message_id));
    }

    /// Makes `axis` the up axis of every pane and the user's default, with a notice.
    pub(super) fn set_up_axis(&mut self, axis: UpAxis) {
        self.view.panes.set_up_axis(axis);
        let orbit_mode = self.view.panes.main().orbit_mode;
        self.change_viewport_preferences(|p| {
            p.orbit_mode = orbit_setting_of(orbit_mode);
            p.up_axis = up_axis_setting_of(axis);
        });
        self.messages.notices.post(
            Severity::Note,
            Message::new(report::view::UP_AXIS).with(
                "axis",
                Message::new(status::bar::UP_AXIS)
                    .with("axis", axis.label())
                    .resolve(),
            ),
        );
    }

    /// Shows lengths in `unit`: the open project's own unit, as the Preferences' General
    /// page sets it, or the user's default while no dictionary is open.
    pub(super) fn set_display_unit(&mut self, unit: UnitSetting) {
        if self.document.is_some() {
            let mut overrides = self.settings.overrides.clone();
            overrides.display_unit = Some(unit);
            self.set_project_overrides(overrides);
        } else {
            let problem = self
                .settings
                .session
                .update_settings(|stored| stored.units.display = unit);
            self.settle_save(report::program::SETTINGS_NOT_SAVED, problem);
        }
    }

    /// Makes `overrides` the open project's and saves them in its sidecar.
    pub(super) fn set_project_overrides(&mut self, overrides: ProjectOverrides) {
        if overrides == self.settings.overrides {
            return;
        }
        self.settings.overrides = overrides;
        if let Some(document) = &self.document
            && let Some(problem) = self
                .settings
                .session
                .save_overrides(&document.path, &self.settings.overrides)
        {
            self.messages.reports.push(problem);
        }
    }

    /// Edit > Preferences…: opens the preferences window, or closes it.
    pub(super) fn toggle_preferences_window(&mut self) {
        self.settings.window = match self.settings.window.take() {
            Some(_) => None,
            None => Some(PreferencesWindow::default()),
        };
    }

    /// The preferences window (see the module). Changes apply at once: the user's go to
    /// `settings.ron`, the project's to its sidecar.
    pub(super) fn show_preferences_window(&mut self, ctx: &egui::Context) {
        let Some(mut window) = self.settings.window.take() else {
            return;
        };
        let has_project = self.document.is_some();
        let before = self.settings.session.settings().clone();
        let mut user = before.clone();
        let mut project = self.settings.overrides.clone();
        let mut keymap = self.settings.keymap.clone();
        let mut is_open = true;
        egui::Window::new(text_src::label(labels::preferences::PREFERENCES))
            .id(egui::Id::new("preferences_window"))
            .open(&mut is_open)
            .collapsible(false)
            .resizable(true)
            .default_width(520.0)
            .show(ctx, |ui| {
                crate::ui::help::window_area(ui, text_src::help::preferences::WINDOW);
                ui.horizontal(|ui| {
                    for tab in PreferencesTab::ALL {
                        ui.selectable_value(&mut window.tab, tab, tab.label());
                    }
                });
                ui.separator();
                if window.tab == PreferencesTab::Keys {
                    show_keys_tab(ui, &mut keymap, &mut window);
                    return;
                }
                let mut edited = Edited {
                    user: &mut user,
                    project: &mut project,
                    has_project,
                };
                egui::Grid::new(("preferences_grid", window.tab as u8))
                    .num_columns(2)
                    .spacing([12.0, 6.0])
                    .show(ui, |ui| match window.tab {
                        PreferencesTab::General => general_page(ui, &mut edited),
                        PreferencesTab::Appearance => appearance_page(ui, edited.user),
                        PreferencesTab::Navigation => navigation_page(ui, edited.user),
                        PreferencesTab::Editing => editing_page(ui, &mut edited),
                        PreferencesTab::Keys => {}
                    });
                if has_project_rows(window.tab) {
                    project_page_foot(ui, window.tab, has_project, &mut user, &mut project);
                }
            });
        if is_open {
            self.settings.window = Some(window);
        }
        let chosen_navigation = user.viewport.navigation;
        user.viewport.navigation = before.viewport.navigation;
        if keymap != self.settings.keymap {
            self.change_keymap(|current| *current = keymap);
        }
        if user != before {
            self.apply_user_settings(&before, user);
        }
        if chosen_navigation != before.viewport.navigation {
            self.choose_navigation_preset(NavigationPreset::from_setting(chosen_navigation));
        }
        self.set_project_overrides(project);
    }

    /// Makes `preset` the navigation preset and saves it; the keymap follows to the matching
    /// one, unless the user has their own keys (then a note says so).
    pub(super) fn choose_navigation_preset(&mut self, preset: NavigationPreset) {
        self.change_viewport_preferences(|p| p.navigation = preset.to_setting());
        let matching = preset.matching_keymap();
        if self.settings.keymap.preset() == KeymapPreset::Custom {
            self.messages.notices.post(
                Severity::Note,
                Message::new(report::preferences::MOUSE_PRESET_OWN_KEYS)
                    .with("preset", preset.label())
                    .with("matching", matching.label()),
            );
        } else {
            if self.settings.keymap.preset() != matching {
                self.change_keymap(|keymap| keymap.set_preset(matching));
            }
            self.messages.notices.post(
                Severity::Note,
                Message::new(report::preferences::MOUSE_PRESET)
                    .with("preset", preset.label())
                    .with("matching", matching.label()),
            );
        }
    }

    /// Stores changed user settings and carries out what follows from them right away.
    fn apply_user_settings(&mut self, before: &UserSettings, user: UserSettings) {
        let orbit_changed = user.viewport.orbit_mode != before.viewport.orbit_mode;
        if user.language != before.language {
            text_src::set_language(language_of(&user.language));
        }
        let history_limit = user.history_limit;
        let mut user = user;
        if orbit_changed {
            self.view
                .panes
                .set_orbit_mode(orbit_mode_of(user.viewport.orbit_mode));
            user.viewport.up_axis = up_axis_setting_of(self.view.panes.main().up_axis);
        }
        let problem = self
            .settings
            .session
            .update_settings(|stored| *stored = user);
        self.settle_save(report::program::SETTINGS_NOT_SAVED, problem);
        if history_limit != before.history_limit {
            self.history.edits.set_limit(history_limit);
        }
    }
}

/// The interface language a settings code names; English for a code no language has.
pub(super) fn language_of(code: &str) -> text_src::Language {
    text_src::Language::from_code(code).unwrap_or_default()
}
