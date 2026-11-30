//! Preferences and user settings in the app: the settings in force (the
//! user's, with the open project's overrides laid over them), the theme, and the
//! preferences window (Edit > Preferences…).
//!
//! Every change in the window applies at once. User settings go to `settings.ron`; a row
//! with a "this project" switch can be set for the open project alone, in its sidecar.
//! What can be overridden per project: everything about tool behaviour, units and what is
//! written to the dictionary; appearance, view, navigation and keys are the user's alone.

use mesh_model::Scaling;
use project_storage::{
    DialectSetting, GIZMO_SCALE_RANGE, OrbitModeSetting, OrientationGizmoSetting, ProjectOverrides,
    RelationConflictSetting, ThemeSetting, UnitSetting, UpAxisSetting, UserSettings,
};

use super::ViewportApp;
use super::key_bindings::show_keys_tab;
use super::records::{orbit_mode_of, up_axis_setting_of};
use crate::input::keymap::KeymapPreset;
use crate::input::navigation::NavigationPreset;
use crate::input::shortcuts::InputAction;
use diagnostics::Severity;
use dialects::openfoam14::{
    KNOWN_UNITS, SIGNIFICANT_DIGITS_RANGE, metres_per_unit, unit_display_name,
};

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
            PreferencesTab::General => "General",
            PreferencesTab::Appearance => "Appearance",
            PreferencesTab::Navigation => "Navigation",
            PreferencesTab::Editing => "Editing",
            PreferencesTab::Keys => "Keys",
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

/// The name of a unit setting in a list.
fn unit_text(unit: &UnitSetting) -> String {
    match unit {
        UnitSetting::AsDictionary => "as the dictionary has it".to_string(),
        UnitSetting::Unit(name) => unit_display_name(name).to_string(),
    }
}

/// A dropdown of the units.
fn unit_combo(ui: &mut egui::Ui, id: &str, unit: &mut UnitSetting) {
    egui::ComboBox::from_id_salt(id)
        .selected_text(unit_text(unit))
        .width(170.0)
        .show_ui(ui, |ui| {
            ui.selectable_value(
                unit,
                UnitSetting::AsDictionary,
                unit_text(&UnitSetting::AsDictionary),
            );
            for name in KNOWN_UNITS {
                ui.selectable_value(
                    unit,
                    UnitSetting::Unit(name.to_string()),
                    unit_display_name(name),
                );
            }
        });
}

/// A row the open project can set for itself: it shows the
/// value in force; a change goes to the project while a dictionary is open (the page's
/// "Apply as default" makes it the user's default too), else to the user's default.
fn overridable<T: Clone + PartialEq>(
    ui: &mut egui::Ui,
    has_project: bool,
    user: &mut T,
    project: &mut Option<T>,
    widget: impl FnOnce(&mut egui::Ui, &mut T),
) {
    let shown = project.clone().unwrap_or_else(|| user.clone());
    let mut value = shown.clone();
    ui.horizontal(|ui| {
        widget(ui, &mut value);
        if has_project {
            let is_own = project.is_some();
            let is_same = project.as_ref() == Some(user);
            if source_mark(ui, is_own, is_same).clicked() && is_own {
                *project = None;
            }
        }
    });
    if value != shown {
        if has_project {
            *project = Some(value);
        } else {
            *user = value;
        }
    }
}

/// Side of the mark that says where a row's value comes from, in points.
const SOURCE_MARK_SIZE: f32 = 12.0;

/// The mark after a project row: a tick while the project's own value
/// applies (a click drops it, so the default applies again), a cross while the default
/// applies. Drawn, as the font has no such glyphs.
fn source_mark(ui: &mut egui::Ui, is_own: bool, is_same: bool) -> egui::Response {
    let (rect, response) =
        ui.allocate_exact_size(egui::Vec2::splat(SOURCE_MARK_SIZE), egui::Sense::click());
    let visuals = ui.visuals();
    let colour = if is_own {
        if response.hovered() {
            visuals.selection.stroke.color
        } else {
            visuals.strong_text_color()
        }
    } else {
        visuals.weak_text_color()
    };
    let stroke = egui::Stroke::new(if is_own { 2.0 } else { 1.5 }, colour);
    let r = rect.shrink(2.0);
    if is_own {
        ui.painter().add(egui::Shape::line(
            vec![
                egui::pos2(r.left(), r.center().y),
                egui::pos2(r.left() + r.width() * 0.4, r.bottom()),
                egui::pos2(r.right(), r.top()),
            ],
            stroke,
        ));
    } else {
        ui.painter()
            .line_segment([r.left_top(), r.right_bottom()], stroke);
        ui.painter()
            .line_segment([r.right_top(), r.left_bottom()], stroke);
    }
    let text = match (is_own, is_same) {
        (true, false) => "This project's own value applies. Click to use your default instead.",
        (true, true) => {
            "This project's own value applies (the same as your default). Click to follow \
             your default."
        }
        (false, _) => "Your default applies. Change the value to set this project's own.",
    };
    if is_own && response.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    response.on_hover_text(text)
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
            project.dialect = None;
        }
        PreferencesTab::Editing => {
            project.closes_automatically = None;
            project.merges_coincident_points = None;
            project.anchors_placed_points = None;
            project.has_live_check = None;
            project.default_block_cells = None;
            project.relation_conflicts = None;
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
            egui::RichText::new("No dictionary open: changes here are your defaults.")
                .small()
                .weak(),
        );
        return;
    }
    let scope = match tab {
        PreferencesTab::General => {
            "Units and dialect: changes apply to the open project only (kept in its sidecar). \
             Language, autosave and undo are always your defaults."
        }
        _ => "Changes on this page apply to the open project only (kept in its sidecar).",
    };
    ui.label(egui::RichText::new(scope).small().weak());
    let has_own = page_has_overrides(tab, project);
    ui.horizontal(|ui| {
        if ui
            .add_enabled(has_own, egui::Button::new("Apply as default"))
            .on_hover_text("Make this page's values your defaults for every project")
            .clicked()
        {
            apply_page_as_default(tab, project, user);
        }
        if ui
            .add_enabled(has_own, egui::Button::new("Use defaults"))
            .on_hover_text("This project follows your defaults again on this page")
            .clicked()
        {
            clear_page(tab, project);
        }
    });
}

/// A disabled row for a setting that comes later.
fn placeholder(ui: &mut egui::Ui, label: &str, shown: &str) {
    ui.label(label);
    ui.add_enabled_ui(false, |ui| {
        egui::ComboBox::from_id_salt(("placeholder", label))
            .selected_text(shown)
            .width(170.0)
            .show_ui(ui, |_| {});
    })
    .response
    .on_hover_text("Later");
    ui.end_row();
}

/// The visuals of a high-contrast theme: black on white or white on black, with strong
/// outlines.
pub(super) fn high_contrast_visuals(is_dark: bool) -> egui::Visuals {
    let mut visuals = if is_dark {
        egui::Visuals::dark()
    } else {
        egui::Visuals::light()
    };
    let (background, ink) = if is_dark {
        (egui::Color32::BLACK, egui::Color32::WHITE)
    } else {
        (egui::Color32::WHITE, egui::Color32::BLACK)
    };
    let raised = if is_dark {
        egui::Color32::from_gray(40)
    } else {
        egui::Color32::from_gray(215)
    };
    visuals.override_text_color = Some(ink);
    visuals.panel_fill = background;
    visuals.window_fill = background;
    visuals.extreme_bg_color = background;
    visuals.faint_bg_color = raised;
    visuals.window_stroke = egui::Stroke::new(1.5, ink);
    for widget in [
        &mut visuals.widgets.noninteractive,
        &mut visuals.widgets.inactive,
        &mut visuals.widgets.hovered,
        &mut visuals.widgets.active,
        &mut visuals.widgets.open,
    ] {
        widget.fg_stroke = egui::Stroke::new(1.5, ink);
        widget.bg_stroke = egui::Stroke::new(1.0, ink);
    }
    // `bg_fill` of inactive widgets is also the rail of sliders and the box of check boxes,
    // so it must stand out from the background; buttons use `weak_bg_fill`.
    visuals.widgets.inactive.bg_fill = if is_dark {
        egui::Color32::from_gray(80)
    } else {
        egui::Color32::from_gray(175)
    };
    visuals.widgets.inactive.weak_bg_fill = background;
    visuals.widgets.hovered.bg_fill = raised;
    visuals.widgets.hovered.weak_bg_fill = raised;
    visuals.widgets.hovered.bg_stroke = egui::Stroke::new(2.0, ink);
    visuals.widgets.active.bg_fill = raised;
    visuals.widgets.active.weak_bg_fill = raised;
    visuals.selection.bg_fill = if is_dark {
        egui::Color32::from_rgb(0, 90, 200)
    } else {
        egui::Color32::from_rgb(255, 210, 0)
    };
    visuals.selection.stroke = egui::Stroke::new(2.0, ink);
    visuals.hyperlink_color = ink;
    visuals
}

impl ViewportApp {
    /// The unit everything is shown and typed in.
    pub(super) fn display_unit(&self) -> UnitSetting {
        self.project_overrides
            .display_unit
            .clone()
            .unwrap_or_else(|| self.session.settings().units.display.clone())
    }

    /// The scaling the dictionary gets on export: `None` keeps the model's own.
    pub(super) fn write_back_scaling(&self) -> Option<Scaling> {
        let unit = self
            .project_overrides
            .write_back_unit
            .clone()
            .unwrap_or_else(|| self.session.settings().units.write_back.clone());
        match unit {
            UnitSetting::AsDictionary => None,
            UnitSetting::Unit(name) => Some(Scaling::Units(name)),
        }
    }

    /// How an export writes: loose geometry as the export dialog left it, the write-back
    /// unit and the significant digits in force.
    pub(super) fn export_options(&self) -> dialects::ExportOptions {
        dialects::ExportOptions {
            scaling: self.write_back_scaling(),
            keeps_loose_geometry: self.keeps_loose_geometry,
            significant_digits: Some(self.significant_digits()),
        }
    }

    /// Significant digits of written coordinates.
    pub(super) fn significant_digits(&self) -> u32 {
        self.project_overrides
            .significant_digits
            .unwrap_or(self.session.settings().units.significant_digits)
    }

    /// True to close faces and blocks automatically.
    pub(super) fn closes_automatically(&self) -> bool {
        self.project_overrides
            .closes_automatically
            .unwrap_or(self.session.settings().editing.closes_automatically)
    }

    /// True to merge points that land exactly on another point.
    pub(super) fn merges_coincident_points(&self) -> bool {
        self.project_overrides
            .merges_coincident_points
            .unwrap_or(self.session.settings().editing.merges_coincident_points)
    }

    /// True if typed and snapped points are anchored.
    pub(super) fn anchors_placed_points(&self) -> bool {
        self.project_overrides
            .anchors_placed_points
            .unwrap_or(self.session.settings().editing.anchors_placed_points)
    }

    /// True to run the check on every change while dragging.
    pub(super) fn has_live_check(&self) -> bool {
        self.project_overrides
            .has_live_check
            .unwrap_or(self.session.settings().editing.has_live_check)
    }

    /// What happens to edits the relations do not allow, in force for the open project.
    pub(super) fn relation_conflicts(&self) -> RelationConflictSetting {
        self.project_overrides
            .relation_conflicts
            .unwrap_or(self.session.settings().editing.relation_conflicts)
    }

    /// Cells per direction of a new block where no neighbour decides.
    pub(super) fn default_block_cells(&self) -> u32 {
        self.project_overrides
            .default_block_cells
            .unwrap_or(self.session.settings().editing.default_block_cells)
            .max(1)
    }

    /// The gizmo magnifier.
    pub(super) fn gizmo_scale(&self) -> f32 {
        self.session
            .settings()
            .appearance
            .gizmo_scale
            .clamp(*GIZMO_SCALE_RANGE.start(), *GIZMO_SCALE_RANGE.end())
    }

    /// Metres per display unit: the display unit's, or the dictionary's when it shows the
    /// dictionary's own.
    pub(super) fn metres_per_unit(&self) -> f64 {
        if let UnitSetting::Unit(name) = self.display_unit()
            && let Some(factor) = metres_per_unit(&name)
        {
            return factor;
        }
        self.document.as_ref().map_or(1.0, |document| {
            dialects::openfoam14::metres_per_dictionary_unit(&document.model.settings().scaling)
        })
    }

    /// The display unit's name as shown (`µm` for `um`): the chosen one, else the
    /// dictionary's (`mm`), `m` without scaling, or nothing for a bare factor.
    pub(super) fn unit_label(&self) -> String {
        if let UnitSetting::Unit(name) = self.display_unit()
            && metres_per_unit(&name).is_some()
        {
            return unit_display_name(&name).to_string();
        }
        match self.document.as_ref().map(|d| &d.model.settings().scaling) {
            Some(Scaling::Units(unit)) => unit_display_name(unit).to_string(),
            Some(Scaling::None) | None => "m".to_string(),
            Some(_) => String::new(),
        }
    }

    /// Edit > Close faces and blocks automatically: switches it, for the open project (like
    /// every change in the preferences), else for the user, and says so.
    pub(super) fn toggle_auto_join(&mut self) {
        let is_on = !self.closes_automatically();
        if self.document.is_some() {
            let mut overrides = self.project_overrides.clone();
            overrides.closes_automatically = Some(is_on);
            self.set_project_overrides(overrides);
        } else {
            let problem = self
                .session
                .update_editing_preferences(|p| p.closes_automatically = is_on);
            self.reports.extend(problem);
        }
        let state = if is_on {
            "on: a new edge that closes a loop makes the face, a new face that closes a shell \
             makes the block"
        } else {
            "off"
        };
        self.notices.post(
            Severity::Note,
            format!("Closing faces and blocks automatically is {state}."),
        );
    }

    /// Makes `overrides` the open project's and saves them in its sidecar.
    pub(super) fn set_project_overrides(&mut self, overrides: ProjectOverrides) {
        if overrides == self.project_overrides {
            return;
        }
        self.project_overrides = overrides;
        if let Some(document) = &self.document
            && let Some(problem) = self
                .session
                .save_overrides(&document.path, &self.project_overrides)
        {
            self.reports.push(problem);
        }
    }

    /// Sets egui's theme from the preference when it changed.
    pub(super) fn apply_theme(&mut self, ctx: &egui::Context) {
        let theme = self.session.settings().appearance.theme;
        if self.applied_theme == Some(theme) {
            return;
        }
        self.applied_theme = Some(theme);
        let (preference, dark, light) = match theme {
            ThemeSetting::System => (
                egui::ThemePreference::System,
                egui::Visuals::dark(),
                egui::Visuals::light(),
            ),
            ThemeSetting::Dark => (
                egui::ThemePreference::Dark,
                egui::Visuals::dark(),
                egui::Visuals::light(),
            ),
            ThemeSetting::Light => (
                egui::ThemePreference::Light,
                egui::Visuals::dark(),
                egui::Visuals::light(),
            ),
            ThemeSetting::DarkHighContrast => (
                egui::ThemePreference::Dark,
                high_contrast_visuals(true),
                egui::Visuals::light(),
            ),
            ThemeSetting::LightHighContrast => (
                egui::ThemePreference::Light,
                egui::Visuals::dark(),
                high_contrast_visuals(false),
            ),
        };
        ctx.set_visuals_of(egui::Theme::Dark, dark);
        ctx.set_visuals_of(egui::Theme::Light, light);
        ctx.set_theme(preference);
    }

    /// Edit > Preferences…: opens the preferences window, or closes it.
    pub(super) fn toggle_preferences_window(&mut self) {
        self.preferences_window = match self.preferences_window.take() {
            Some(_) => None,
            None => Some(PreferencesWindow::default()),
        };
    }

    /// The preferences window (see the module). Changes apply at once: the user's go to
    /// `settings.ron`, the project's to its sidecar.
    pub(super) fn show_preferences_window(&mut self, ctx: &egui::Context) {
        let Some(mut window) = self.preferences_window.take() else {
            return;
        };
        let has_project = self.document.is_some();
        let before = self.session.settings().clone();
        let mut user = before.clone();
        let mut project = self.project_overrides.clone();
        let mut keymap = self.keymap.clone();
        let mut is_open = true;
        egui::Window::new("Preferences")
            .id(egui::Id::new("preferences_window"))
            .open(&mut is_open)
            .collapsible(false)
            .resizable(false)
            .default_width(520.0)
            .show(ctx, |ui| {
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
                egui::Grid::new(("preferences_grid", window.tab as u8))
                    .num_columns(2)
                    .spacing([12.0, 6.0])
                    .show(ui, |ui| match window.tab {
                        PreferencesTab::General => {
                            ui.label("Display unit").on_hover_text(
                                "What you see and type in everywhere; the model stays in \
                                 metres underneath",
                            );
                            overridable(
                                ui,
                                has_project,
                                &mut user.units.display,
                                &mut project.display_unit,
                                |ui, unit| unit_combo(ui, "display_unit", unit),
                            );
                            ui.end_row();
                            ui.label("Write-back unit")
                                .on_hover_text("The scale the dictionary gets on export");
                            overridable(
                                ui,
                                has_project,
                                &mut user.units.write_back,
                                &mut project.write_back_unit,
                                |ui, unit| unit_combo(ui, "write_back_unit", unit),
                            );
                            ui.end_row();
                            ui.label("Significant digits").on_hover_text(
                                "Digits kept of every written coordinate; relative, so small \
                                 geometry keeps its detail in any unit",
                            );
                            overridable(
                                ui,
                                has_project,
                                &mut user.units.significant_digits,
                                &mut project.significant_digits,
                                |ui, digits| {
                                    ui.add(
                                        egui::DragValue::new(digits)
                                            .range(SIGNIFICANT_DIGITS_RANGE)
                                            .speed(0.1),
                                    );
                                },
                            );
                            ui.end_row();
                            ui.label("OpenFOAM dialect");
                            overridable(
                                ui,
                                has_project,
                                &mut user.dialect,
                                &mut project.dialect,
                                |ui, dialect| {
                                    egui::ComboBox::from_id_salt("dialect")
                                        .selected_text(match dialect {
                                            DialectSetting::OpenFoam14Foundation => {
                                                "OpenFOAM 14 (Foundation)"
                                            }
                                            DialectSetting::OpenFoamEsi => "OpenFOAM (ESI)",
                                        })
                                        .width(170.0)
                                        .show_ui(ui, |ui| {
                                            ui.selectable_value(
                                                dialect,
                                                DialectSetting::OpenFoam14Foundation,
                                                "OpenFOAM 14 (Foundation)",
                                            );
                                            ui.add_enabled(
                                                false,
                                                egui::Button::selectable(false, "OpenFOAM (ESI)"),
                                            )
                                            .on_disabled_hover_text("Later");
                                        });
                                },
                            );
                            ui.end_row();
                            ui.label("Language");
                            egui::ComboBox::from_id_salt("language")
                                .selected_text("English")
                                .width(170.0)
                                .show_ui(ui, |ui| {
                                    ui.selectable_value(
                                        &mut user.locale,
                                        "en".to_string(),
                                        "English",
                                    );
                                    ui.add_enabled(
                                        false,
                                        egui::Button::selectable(false, "Deutsch"),
                                    )
                                    .on_disabled_hover_text("Later");
                                });
                            ui.end_row();
                            ui.label("Autosave every");
                            ui.add(
                                egui::DragValue::new(&mut user.autosave_interval_seconds)
                                    .range(30..=3600)
                                    .speed(5.0)
                                    .suffix(" s"),
                            );
                            ui.end_row();
                            ui.label("Undo steps kept");
                            ui.add(
                                egui::DragValue::new(&mut user.history_limit)
                                    .range(10..=10_000)
                                    .speed(1.0),
                            );
                            ui.end_row();
                        }
                        PreferencesTab::Appearance => {
                            ui.label("Theme");
                            egui::ComboBox::from_id_salt("theme")
                                .selected_text(theme_text(user.appearance.theme))
                                .width(170.0)
                                .show_ui(ui, |ui| {
                                    for theme in [
                                        ThemeSetting::System,
                                        ThemeSetting::Dark,
                                        ThemeSetting::Light,
                                        ThemeSetting::DarkHighContrast,
                                        ThemeSetting::LightHighContrast,
                                    ] {
                                        ui.selectable_value(
                                            &mut user.appearance.theme,
                                            theme,
                                            theme_text(theme),
                                        );
                                    }
                                });
                            ui.end_row();
                            ui.label("Gizmo size").on_hover_text(
                                "A magnifier for the transform gizmo, the view axes, view cube \
                                 and view ball, and the direction marks",
                            );
                            ui.add(
                                egui::Slider::new(
                                    &mut user.appearance.gizmo_scale,
                                    GIZMO_SCALE_RANGE,
                                )
                                .step_by(0.05)
                                .suffix("×"),
                            );
                            ui.end_row();
                            ui.label("Controls");
                            ui.horizontal(|ui| {
                                ui.selectable_value(
                                    &mut user.viewport.has_controls_on_right,
                                    false,
                                    "on the left",
                                );
                                ui.selectable_value(
                                    &mut user.viewport.has_controls_on_right,
                                    true,
                                    "on the right",
                                );
                            });
                            ui.end_row();
                            ui.label("View cube");
                            ui.checkbox(&mut user.viewport.shows_view_cube, "shown");
                            ui.end_row();
                            ui.label("3D view gizmo");
                            ui.horizontal(|ui| {
                                ui.selectable_value(
                                    &mut user.viewport.orientation_gizmo,
                                    OrientationGizmoSetting::Axes,
                                    "axes",
                                );
                                ui.selectable_value(
                                    &mut user.viewport.orientation_gizmo,
                                    OrientationGizmoSetting::ViewBall,
                                    "view ball",
                                );
                            });
                            ui.end_row();
                            ui.label("View changes");
                            ui.checkbox(&mut user.viewport.has_transitions, "animated");
                            ui.end_row();
                            placeholder(ui, "Colour-blind palette", "none (later)");
                            placeholder(ui, "Patch colours", "standard (later)");
                            placeholder(ui, "Line width", "standard (later)");
                            placeholder(ui, "Point size", "standard (later)");
                        }
                        PreferencesTab::Navigation => {
                            ui.label("Mouse");
                            let mut preset =
                                NavigationPreset::from_setting(user.viewport.navigation);
                            ui.vertical(|ui| {
                                egui::ComboBox::from_id_salt("navigation_preset")
                                    .selected_text(preset.label())
                                    .width(170.0)
                                    .show_ui(ui, |ui| {
                                        for option in NavigationPreset::ALL {
                                            ui.selectable_value(
                                                &mut preset,
                                                option,
                                                option.label(),
                                            );
                                        }
                                    });
                                ui.label(egui::RichText::new(preset.summary()).small().weak());
                            });
                            user.viewport.navigation = preset.to_setting();
                            ui.end_row();
                            ui.label("Orbit");
                            egui::ComboBox::from_id_salt("orbit_mode")
                                .selected_text(orbit_text(user.viewport.orbit_mode))
                                .width(170.0)
                                .show_ui(ui, |ui| {
                                    for mode in [
                                        OrbitModeSetting::Trackball,
                                        OrbitModeSetting::TurntableX,
                                        OrbitModeSetting::TurntableY,
                                        OrbitModeSetting::TurntableZ,
                                    ] {
                                        ui.selectable_value(
                                            &mut user.viewport.orbit_mode,
                                            mode,
                                            orbit_text(mode),
                                        );
                                    }
                                });
                            ui.end_row();
                            ui.label("Up axis");
                            ui.label(format!(
                                "{} (the axis of the last turntable; the trackball keeps it)",
                                match user.viewport.up_axis {
                                    UpAxisSetting::X => "X",
                                    UpAxisSetting::Y => "Y",
                                    UpAxisSetting::Z => "Z",
                                }
                            ));
                            ui.end_row();
                            ui.label("Side views shown alone");
                            ui.checkbox(
                                &mut user.viewport.is_orthographic_orbit_locked,
                                "stay fixed (orbiting pans)",
                            );
                            ui.end_row();
                        }
                        PreferencesTab::Editing => {
                            ui.label("Close faces and blocks").on_hover_text(
                                "A new edge that closes a loop makes the face, a new face that \
                                 closes a shell makes the block",
                            );
                            overridable(
                                ui,
                                has_project,
                                &mut user.editing.closes_automatically,
                                &mut project.closes_automatically,
                                |ui, value| {
                                    ui.checkbox(value, "automatically");
                                },
                            );
                            ui.end_row();
                            ui.label("Merge coincident points").on_hover_text(
                                "A point dropped exactly onto another (as a Ctrl snap does) \
                                 merges into the one already there",
                            );
                            overridable(
                                ui,
                                has_project,
                                &mut user.editing.merges_coincident_points,
                                &mut project.merges_coincident_points,
                                |ui, value| {
                                    ui.checkbox(value, "automatically");
                                },
                            );
                            ui.end_row();
                            ui.label("Anchor placed points").on_hover_text(
                                "A point you type or snap into place is anchored: relations \
                                 never move it, only you do. Anchor and release by hand in \
                                 the Relations window",
                            );
                            overridable(
                                ui,
                                has_project,
                                &mut user.editing.anchors_placed_points,
                                &mut project.anchors_placed_points,
                                |ui, value| {
                                    ui.checkbox(value, "typed or snapped");
                                },
                            );
                            ui.end_row();
                            ui.label("Check while dragging").on_hover_text(
                                "Off: the check runs when the drag ends (faster on big models)",
                            );
                            overridable(
                                ui,
                                has_project,
                                &mut user.editing.has_live_check,
                                &mut project.has_live_check,
                                |ui, value| {
                                    ui.checkbox(value, "live");
                                },
                            );
                            ui.end_row();
                            ui.label("Cells of a new block").on_hover_text(
                                "Per direction, where no neighbouring block decides",
                            );
                            overridable(
                                ui,
                                has_project,
                                &mut user.editing.default_block_cells,
                                &mut project.default_block_cells,
                                |ui, value| {
                                    ui.add(
                                        egui::DragValue::new(value).range(1..=10_000).speed(0.25),
                                    );
                                },
                            );
                            ui.end_row();
                            ui.label("Edits that conflict with relations")
                                .on_hover_text(
                                    "When the relations between edges cannot give way to an edit. \
                                 A broken relation is removed (undo brings it back), and the \
                                 notice names it. Locks never break.",
                                );
                            overridable(
                                ui,
                                has_project,
                                &mut user.editing.relation_conflicts,
                                &mut project.relation_conflicts,
                                |ui, value| {
                                    egui::ComboBox::from_id_salt("relation_conflicts")
                                        .selected_text(value.label())
                                        .width(250.0)
                                        .show_ui(ui, |ui| {
                                            for choice in RelationConflictSetting::ALL {
                                                ui.selectable_value(value, choice, choice.label());
                                            }
                                        });
                                },
                            );
                            ui.end_row();
                        }
                        PreferencesTab::Keys => {}
                    });
                if has_project_rows(window.tab) {
                    project_page_foot(ui, window.tab, has_project, &mut user, &mut project);
                }
            });
        if is_open {
            self.preferences_window = Some(window);
        }
        let chosen_navigation = user.viewport.navigation;
        user.viewport.navigation = before.viewport.navigation;
        if keymap != self.keymap {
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
        let problem = self
            .session
            .update_viewport_preferences(|p| p.navigation = preset.to_setting());
        self.reports.extend(problem);
        let matching = preset.matching_keymap();
        if self.keymap.preset() == KeymapPreset::Custom {
            self.notices.post(
                Severity::Note,
                format!(
                    "Mouse: {}. Your own keys stay; the {} keymap is in the Keys tab.",
                    preset.label(),
                    matching.label()
                ),
            );
        } else {
            if self.keymap.preset() != matching {
                self.change_keymap(|keymap| keymap.set_preset(matching));
            }
            self.notices.post(
                Severity::Note,
                format!(
                    "Mouse: {}, with the {} keys.",
                    preset.label(),
                    matching.label()
                ),
            );
        }
    }

    /// Stores changed user settings and carries out what follows from them right away.
    fn apply_user_settings(&mut self, before: &UserSettings, user: UserSettings) {
        let orbit_changed = user.viewport.orbit_mode != before.viewport.orbit_mode;
        let history_limit = user.history_limit;
        let mut user = user;
        if orbit_changed {
            self.panes
                .set_orbit_mode(orbit_mode_of(user.viewport.orbit_mode));
            user.viewport.up_axis = up_axis_setting_of(self.panes.main().up_axis);
        }
        let problem = self.session.update_settings(|stored| *stored = user);
        self.reports.extend(problem);
        if history_limit != before.history_limit {
            self.history.set_limit(history_limit);
        }
    }
}

/// The name of a theme.
fn theme_text(theme: ThemeSetting) -> &'static str {
    match theme {
        ThemeSetting::System => "as the system",
        ThemeSetting::Dark => "dark",
        ThemeSetting::Light => "light",
        ThemeSetting::DarkHighContrast => "dark, high contrast",
        ThemeSetting::LightHighContrast => "light, high contrast",
    }
}

/// The name of an orbit mode.
fn orbit_text(mode: OrbitModeSetting) -> &'static str {
    match mode {
        OrbitModeSetting::Trackball => "trackball",
        OrbitModeSetting::TurntableX => "turntable, X up",
        OrbitModeSetting::TurntableY => "turntable, Y up",
        OrbitModeSetting::TurntableZ => "turntable, Z up",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn high_contrast_is_black_on_white_or_white_on_black() {
        let dark = high_contrast_visuals(true);
        assert_eq!(dark.panel_fill, egui::Color32::BLACK);
        assert_eq!(dark.override_text_color, Some(egui::Color32::WHITE));
        let light = high_contrast_visuals(false);
        assert_eq!(light.panel_fill, egui::Color32::WHITE);
        assert_eq!(light.override_text_color, Some(egui::Color32::BLACK));
    }
}
