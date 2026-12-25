//! Preferences and user settings in the app: the settings in force (the
//! user's, with the open project's overrides laid over them), the theme, and the
//! preferences window (Edit > Preferences…).
//!
//! Every change in the window applies at once. User settings go to `settings.ron`; a row
//! with a "this project" switch can be set for the open project alone, in its sidecar.
//! What can be overridden per project: everything about tool behaviour, units and what is
//! written to the dictionary; appearance, view, navigation and keys are the user's alone.

use crate::ui::help::HelpHover;
use crate::ui::number_field::{FieldVariables, NumberField};
use mesh_model::Scaling;
use project_storage::{
    DialectSetting, GIZMO_SCALE_RANGE, INTERFACE_SCALE_RANGE, OrbitModeSetting,
    OrientationGizmoSetting, ProjectOverrides, RelationConflictSetting, ThemeSetting, UnitSetting,
    UpAxisSetting, UserSettings,
};

use super::ViewportApp;
use super::key_bindings::show_keys_tab;
use super::records::{orbit_mode_of, orbit_setting_of, up_axis_setting_of};
use crate::input::keymap::KeymapPreset;
use crate::input::navigation::NavigationPreset;
use crate::input::shortcuts::InputAction;
use crate::viewport::camera::UpAxis;
use diagnostics::Severity;
use dialects::openfoam14::{
    KNOWN_UNITS, SIGNIFICANT_DIGITS_RANGE, metres_per_unit, unit_display_name,
};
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

/// The name of a unit setting in a list.
fn unit_text(unit: &UnitSetting) -> String {
    match unit {
        UnitSetting::AsDictionary => {
            text_src::label(labels::preferences::AS_DICTIONARY_HAS_IT).to_string()
        }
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
    let tip_id = match (is_own, is_same) {
        (true, false) => help::preferences::SOURCE_MARK_OWN,
        (true, true) => help::preferences::SOURCE_MARK_OWN_SAME,
        (false, _) => help::preferences::SOURCE_MARK_DEFAULT,
    };
    if is_own && response.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    response.help(tip_id)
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
            if let Some(value) = project.applies_typed_at_once {
                user.editing.applies_typed_at_once = value;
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
            project.applies_typed_at_once = None;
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
    .help(help::common::LATER);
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

    /// How an export writes: loose geometry and expressions as the export dialog left them,
    /// the write-back unit and the significant digits in force.
    pub(super) fn export_options(&self) -> dialects::ExportOptions {
        dialects::ExportOptions {
            scaling: self.write_back_scaling(),
            keeps_loose_geometry: self.keeps_loose_geometry,
            significant_digits: Some(self.significant_digits()),
            leaves_comments_out: self
                .exports_without_comments
                .unwrap_or_else(|| self.exports_without_comments()),
            evaluates_expressions: self
                .evaluates_expressions
                .unwrap_or_else(|| self.exports_numbers_only()),
        }
    }

    /// True to export numbers only, without the variables, unless the Export dialog says
    /// otherwise.
    pub(super) fn exports_numbers_only(&self) -> bool {
        self.project_overrides
            .exports_numbers_only
            .unwrap_or(self.session.settings().units.exports_numbers_only)
    }

    /// True to export without the program's own comments (steps, relations, locks, loose
    /// geometry), unless the Export dialog says otherwise.
    pub(super) fn exports_without_comments(&self) -> bool {
        self.project_overrides
            .exports_without_comments
            .unwrap_or(self.session.settings().units.exports_without_comments)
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

    /// True if a value typed in a transform tool's dialog applies when its field is left;
    /// false to keep typed values until Apply.
    pub(super) fn applies_typed_at_once(&self) -> bool {
        self.project_overrides
            .applies_typed_at_once
            .unwrap_or(self.session.settings().editing.applies_typed_at_once)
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

    /// How far the area relations may reshape a face, in force for the open project.
    pub(super) fn area_limits(&self) -> mesh_model::AreaLimits {
        // With the tree on, the relations keep the limits they were made with.
        if self.has_step_tree {
            return mesh_model::AreaLimits::default();
        }
        self.preferred_area_limits()
    }

    /// The limits a new relation of areas gets.
    pub(super) fn preferred_area_limits(&self) -> mesh_model::AreaLimits {
        let user = &self.session.settings().editing;
        let project = &self.project_overrides;
        project_storage::EditingPreferences {
            max_face_aspect_ratio: project
                .max_face_aspect_ratio
                .unwrap_or(user.max_face_aspect_ratio),
            min_face_corner_angle: project
                .min_face_corner_angle
                .unwrap_or(user.min_face_corner_angle),
            ..project_storage::EditingPreferences::default()
        }
        .area_limits()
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

    /// Metres per unit of expressions and variables: the dictionary's own unit, as they are
    /// written into it (`L 2;` in a file in mm is 2 mm), whatever unit is shown.
    pub(super) fn expression_factor(&self) -> f64 {
        self.document.as_ref().map_or(1.0, |document| {
            dialects::openfoam14::metres_per_dictionary_unit(&document.model.settings().scaling)
        })
    }

    /// Works the variables out if they changed since the last time.
    pub(super) fn work_out_variables(&mut self) {
        let variables = self
            .document
            .as_ref()
            .map_or(&[][..], |d| d.model.settings().variables.as_slice());
        if self.variable_values.0 != variables {
            let values = crate::editing::variables::variable_values(variables).unwrap_or_default();
            self.variable_values = (variables.to_vec(), values);
        }
    }

    /// What number fields need to read an expression: the values of the model's variables
    /// and the units.
    pub(super) fn field_variables(&self) -> FieldVariables {
        let values = self.variable_values.1.clone();
        FieldVariables {
            values,
            metres_per_dictionary_unit: self.expression_factor(),
            metres_per_shown_unit: self.metres_per_unit(),
        }
    }

    /// Metres per display unit: the display unit's, or the dictionary's when it shows the
    /// dictionary's own.
    pub(super) fn metres_per_unit(&self) -> f64 {
        metres_per_unit(&self.shown_unit()).unwrap_or(1.0)
    }

    /// The name of the unit lengths are shown in, always a real unit: the one chosen, else
    /// the dictionary's own (`units [mm];` gives `mm`), else metres, the default (a bare
    /// factor such as `scale 0.1` names no unit).
    pub(super) fn shown_unit(&self) -> String {
        if let UnitSetting::Unit(name) = self.display_unit()
            && metres_per_unit(&name).is_some()
        {
            return name;
        }
        match self.document.as_ref().map(|d| &d.model.settings().scaling) {
            Some(Scaling::Units(unit)) if metres_per_unit(unit).is_some() => unit.clone(),
            _ => "m".to_string(),
        }
    }

    /// The display unit's name as shown (`µm` for `um`): see [`Self::shown_unit`].
    pub(super) fn unit_label(&self) -> String {
        unit_display_name(&self.shown_unit()).to_string()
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
            self.settle_save(report::program::SETTINGS_NOT_SAVED, problem);
        }
        let message_id = if is_on {
            report::preferences::CLOSING_ON
        } else {
            report::preferences::CLOSING_OFF
        };
        self.notices.post(Severity::Note, Message::new(message_id));
    }

    /// Makes `axis` the up axis of every pane and the user's default, with a notice.
    pub(super) fn set_up_axis(&mut self, axis: UpAxis) {
        self.panes.set_up_axis(axis);
        let orbit_mode = self.panes.main().orbit_mode;
        let problem = self.session.update_viewport_preferences(|p| {
            p.orbit_mode = orbit_setting_of(orbit_mode);
            p.up_axis = up_axis_setting_of(axis);
        });
        self.settle_save(report::program::SETTINGS_NOT_SAVED, problem);
        self.notices.post(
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
            let mut overrides = self.project_overrides.clone();
            overrides.display_unit = Some(unit);
            self.set_project_overrides(overrides);
        } else {
            let problem = self
                .session
                .update_settings(|stored| stored.units.display = unit);
            self.settle_save(report::program::SETTINGS_NOT_SAVED, problem);
        }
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

    /// Sizes the whole interface from the preference when it changed; the stored value is
    /// held to [`INTERFACE_SCALE_RANGE`]. Not while the pointer is down, so a drag of the
    /// slider is not resized under the pointer.
    pub(super) fn apply_interface_scale(&mut self, ctx: &egui::Context) {
        let scale = self
            .session
            .settings()
            .appearance
            .interface_scale
            .clamp(*INTERFACE_SCALE_RANGE.start(), *INTERFACE_SCALE_RANGE.end());
        if self.applied_interface_scale == Some(scale) || ctx.input(|i| i.pointer.any_down()) {
            return;
        }
        self.applied_interface_scale = Some(scale);
        ctx.set_zoom_factor(scale);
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
                egui::Grid::new(("preferences_grid", window.tab as u8))
                    .num_columns(2)
                    .spacing([12.0, 6.0])
                    .show(ui, |ui| match window.tab {
                        PreferencesTab::General => {
                            ui.label(text_src::label(labels::preferences::DISPLAY_UNIT))
                                .help(help::preferences::DISPLAY_UNIT);
                            overridable(
                                ui,
                                has_project,
                                &mut user.units.display,
                                &mut project.display_unit,
                                |ui, unit| unit_combo(ui, "display_unit", unit),
                            );
                            ui.end_row();
                            ui.label(text_src::label(labels::preferences::WRITE_BACK_UNIT))
                                .help(help::preferences::WRITE_BACK_UNIT);
                            overridable(
                                ui,
                                has_project,
                                &mut user.units.write_back,
                                &mut project.write_back_unit,
                                |ui, unit| unit_combo(ui, "write_back_unit", unit),
                            );
                            ui.end_row();
                            ui.label(text_src::label(labels::preferences::SIGNIFICANT_DIGITS))
                                .help(help::preferences::SIGNIFICANT_DIGITS);
                            overridable(
                                ui,
                                has_project,
                                &mut user.units.significant_digits,
                                &mut project.significant_digits,
                                |ui, digits| {
                                    ui.add(
                                        NumberField::new(digits)
                                            .range(SIGNIFICANT_DIGITS_RANGE)
                                            .speed(0.1),
                                    );
                                },
                            );
                            ui.end_row();
                            ui.label(text_src::label(labels::preferences::VARIABLES_ON_EXPORT))
                                .help(help::preferences::VARIABLES_ON_EXPORT);
                            overridable(
                                ui,
                                has_project,
                                &mut user.units.exports_numbers_only,
                                &mut project.exports_numbers_only,
                                |ui, numbers_only| {
                                    let name = |numbers_only: bool| {
                                        text_src::label(if numbers_only {
                                            labels::preferences::EXPORT_NUMBERS_ONLY
                                        } else {
                                            labels::preferences::EXPORT_WITH_VARIABLES
                                        })
                                    };
                                    egui::ComboBox::from_id_salt("variables_on_export")
                                        .selected_text(name(*numbers_only))
                                        .show_ui(ui, |ui| {
                                            for value in [false, true] {
                                                ui.selectable_value(
                                                    numbers_only,
                                                    value,
                                                    name(value),
                                                );
                                            }
                                        });
                                },
                            );
                            ui.end_row();
                            ui.label(text_src::label(labels::preferences::COMMENTS_ON_EXPORT))
                                .help(help::preferences::COMMENTS_ON_EXPORT);
                            overridable(
                                ui,
                                has_project,
                                &mut user.units.exports_without_comments,
                                &mut project.exports_without_comments,
                                |ui, without_comments| {
                                    let name = |without_comments: bool| {
                                        text_src::label(if without_comments {
                                            labels::preferences::EXPORT_WITHOUT_COMMENTS
                                        } else {
                                            labels::preferences::EXPORT_WITH_COMMENTS
                                        })
                                    };
                                    egui::ComboBox::from_id_salt("comments_on_export")
                                        .selected_text(name(*without_comments))
                                        .show_ui(ui, |ui| {
                                            for value in [false, true] {
                                                ui.selectable_value(
                                                    without_comments,
                                                    value,
                                                    name(value),
                                                );
                                            }
                                        });
                                },
                            );
                            ui.end_row();
                            ui.label(text_src::label(labels::preferences::OPENFOAM_DIALECT));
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
                                                text_src::label(
                                                    labels::preferences::OPENFOAM_14_FOUNDATION,
                                                ),
                                            );
                                            ui.add_enabled(
                                                false,
                                                egui::Button::selectable(false, "OpenFOAM (ESI)"),
                                            )
                                            .disabled_help(help::common::LATER);
                                        });
                                },
                            );
                            ui.end_row();
                            ui.label(text_src::label(labels::preferences::LANGUAGE));
                            let shown_language = language_of(&user.language);
                            egui::ComboBox::from_id_salt("language")
                                .selected_text(shown_language.native_name())
                                .width(170.0)
                                .show_ui(ui, |ui| {
                                    for language in text_src::Language::ALL {
                                        ui.selectable_value(
                                            &mut user.language,
                                            language.code().to_string(),
                                            language.native_name(),
                                        );
                                    }
                                    ui.add_enabled(
                                        false,
                                        egui::Button::selectable(false, "Deutsch"),
                                    )
                                    .disabled_help(help::common::LATER);
                                });
                            ui.end_row();
                            ui.label(text_src::label(labels::preferences::AUTOSAVE_EVERY));
                            ui.add(
                                NumberField::new(&mut user.autosave_interval_seconds)
                                    .range(30..=3600)
                                    .speed(5.0)
                                    .suffix(" s"),
                            );
                            ui.end_row();
                            ui.label(text_src::label(labels::preferences::UNDO_STEPS_KEPT));
                            ui.add(
                                NumberField::new(&mut user.history_limit)
                                    .range(10..=10_000)
                                    .speed(1.0),
                            );
                            ui.end_row();
                        }
                        PreferencesTab::Appearance => {
                            ui.label(text_src::label(labels::preferences::THEME));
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
                            ui.label(text_src::label(labels::preferences::INTERFACE_SIZE))
                                .help(help::preferences::INTERFACE_SIZE);
                            ui.add(
                                egui::Slider::new(
                                    &mut user.appearance.interface_scale,
                                    INTERFACE_SCALE_RANGE,
                                )
                                .step_by(0.05)
                                .suffix("×"),
                            );
                            ui.end_row();
                            ui.label(text_src::label(labels::preferences::GIZMO_SIZE))
                                .help(help::preferences::GIZMO_SIZE);
                            ui.add(
                                egui::Slider::new(
                                    &mut user.appearance.gizmo_scale,
                                    GIZMO_SCALE_RANGE,
                                )
                                .step_by(0.05)
                                .suffix("×"),
                            );
                            ui.end_row();
                            ui.label(text_src::label(labels::preferences::CONTROLS));
                            ui.horizontal(|ui| {
                                ui.selectable_value(
                                    &mut user.viewport.has_controls_on_right,
                                    false,
                                    text_src::label(labels::preferences::ON_LEFT),
                                );
                                ui.selectable_value(
                                    &mut user.viewport.has_controls_on_right,
                                    true,
                                    text_src::label(labels::preferences::ON_RIGHT),
                                );
                            });
                            ui.end_row();
                            ui.label(text_src::label(labels::preferences::VIEW_CUBE));
                            ui.checkbox(
                                &mut user.viewport.shows_view_cube,
                                text_src::label(labels::preferences::SHOWN),
                            );
                            ui.end_row();
                            ui.label(text_src::label(labels::preferences::N_3D_VIEW_GIZMO));
                            ui.horizontal(|ui| {
                                ui.selectable_value(
                                    &mut user.viewport.orientation_gizmo,
                                    OrientationGizmoSetting::Axes,
                                    text_src::label(labels::preferences::AXES),
                                );
                                ui.selectable_value(
                                    &mut user.viewport.orientation_gizmo,
                                    OrientationGizmoSetting::ViewBall,
                                    text_src::label(labels::preferences::VIEW_BALL),
                                );
                            });
                            ui.end_row();
                            ui.label(text_src::label(labels::preferences::VIEW_CHANGES));
                            ui.checkbox(
                                &mut user.viewport.has_transitions,
                                text_src::label(labels::preferences::ANIMATED),
                            );
                            ui.end_row();
                            placeholder(
                                ui,
                                text_src::label(labels::preferences::COLOUR_BLIND_PALETTE),
                                text_src::label(labels::preferences::NONE_LATER),
                            );
                            placeholder(
                                ui,
                                text_src::label(labels::preferences::PATCH_COLOURS),
                                text_src::label(labels::preferences::STANDARD_LATER),
                            );
                            placeholder(
                                ui,
                                text_src::label(labels::preferences::LINE_WIDTH),
                                text_src::label(labels::preferences::STANDARD_LATER),
                            );
                            placeholder(
                                ui,
                                text_src::label(labels::preferences::POINT_SIZE),
                                text_src::label(labels::preferences::STANDARD_LATER),
                            );
                        }
                        PreferencesTab::Navigation => {
                            ui.label(text_src::label(labels::preferences::MOUSE));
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
                            ui.label(text_src::label(labels::preferences::ORBIT));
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
                            ui.label(text_src::label(labels::preferences::UP_AXIS));
                            ui.label(
                                Message::new(status::window::preferences::UP_AXIS)
                                    .with(
                                        "axis",
                                        match user.viewport.up_axis {
                                            UpAxisSetting::X => "X",
                                            UpAxisSetting::Y => "Y",
                                            UpAxisSetting::Z => "Z",
                                        },
                                    )
                                    .resolve(),
                            );
                            ui.end_row();
                            ui.label(text_src::label(labels::preferences::SIDE_VIEWS_SHOWN_ALONE));
                            ui.checkbox(
                                &mut user.viewport.is_orthographic_orbit_locked,
                                text_src::label(labels::preferences::STAY_FIXED_ORBITING_PANS),
                            );
                            ui.end_row();
                        }
                        PreferencesTab::Editing => {
                            ui.label(text_src::label(labels::preferences::CLOSE_FACES_AND_BLOCKS))
                                .help(help::preferences::CLOSE_AUTOMATICALLY);
                            overridable(
                                ui,
                                has_project,
                                &mut user.editing.closes_automatically,
                                &mut project.closes_automatically,
                                |ui, value| {
                                    ui.checkbox(
                                        value,
                                        text_src::label(labels::preferences::AUTOMATICALLY),
                                    );
                                },
                            );
                            ui.end_row();
                            ui.label(text_src::label(
                                labels::preferences::MERGE_COINCIDENT_POINTS,
                            ))
                            .help(help::preferences::MERGE_COINCIDENT_POINTS);
                            overridable(
                                ui,
                                has_project,
                                &mut user.editing.merges_coincident_points,
                                &mut project.merges_coincident_points,
                                |ui, value| {
                                    ui.checkbox(
                                        value,
                                        text_src::label(labels::preferences::AUTOMATICALLY),
                                    );
                                },
                            );
                            ui.end_row();
                            ui.label(text_src::label(labels::preferences::ANCHOR_PLACED_POINTS))
                                .help(help::preferences::ANCHOR_PLACED_POINTS);
                            overridable(
                                ui,
                                has_project,
                                &mut user.editing.anchors_placed_points,
                                &mut project.anchors_placed_points,
                                |ui, value| {
                                    ui.checkbox(
                                        value,
                                        text_src::label(labels::preferences::TYPED_OR_SNAPPED),
                                    );
                                },
                            );
                            ui.end_row();
                            ui.label(text_src::label(labels::preferences::CHECK_WHILE_DRAGGING))
                                .help(help::preferences::CHECK_WHILE_DRAGGING);
                            overridable(
                                ui,
                                has_project,
                                &mut user.editing.has_live_check,
                                &mut project.has_live_check,
                                |ui, value| {
                                    ui.checkbox(value, text_src::label(labels::preferences::LIVE));
                                },
                            );
                            ui.end_row();
                            ui.label(text_src::label(labels::preferences::TYPED_TOOL_VALUES))
                                .help(help::preferences::TYPED_TOOL_VALUES);
                            overridable(
                                ui,
                                has_project,
                                &mut user.editing.applies_typed_at_once,
                                &mut project.applies_typed_at_once,
                                |ui, value| {
                                    ui.checkbox(
                                        value,
                                        text_src::label(labels::preferences::APPLY_AT_ONCE),
                                    );
                                },
                            );
                            ui.end_row();
                            ui.label(text_src::label(labels::preferences::CELLS_OF_NEW_BLOCK))
                                .help(help::preferences::CELLS_OF_NEW_BLOCK);
                            overridable(
                                ui,
                                has_project,
                                &mut user.editing.default_block_cells,
                                &mut project.default_block_cells,
                                |ui, value| {
                                    ui.add(NumberField::new(value).range(1..=10_000).speed(0.25));
                                },
                            );
                            ui.end_row();
                            ui.label(text_src::label(
                                labels::preferences::EDITS_THAT_CONFLICT_WITH_RELATIONS,
                            ))
                            .help(help::preferences::RELATION_CONFLICTS);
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
                            ui.label(text_src::label(
                                labels::preferences::FACE_ASPECT_RATIO_LIMIT,
                            ))
                            .help(help::preferences::FACE_ASPECT_RATIO_LIMIT);
                            overridable(
                                ui,
                                has_project,
                                &mut user.editing.max_face_aspect_ratio,
                                &mut project.max_face_aspect_ratio,
                                |ui, value| {
                                    ui.add(
                                        NumberField::new(value)
                                            .range(2..=1_000_000)
                                            .speed(1.0)
                                            .suffix(":1"),
                                    );
                                },
                            );
                            ui.end_row();
                            ui.label(text_src::label(
                                labels::preferences::FACE_CORNER_ANGLE_LIMIT,
                            ))
                            .help(help::preferences::FACE_CORNER_ANGLE_LIMIT);
                            overridable(
                                ui,
                                has_project,
                                &mut user.editing.min_face_corner_angle,
                                &mut project.min_face_corner_angle,
                                |ui, value| {
                                    ui.add(
                                        NumberField::new(value)
                                            .range(0..=89)
                                            .speed(0.25)
                                            .suffix("°"),
                                    );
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
        self.settle_save(report::program::SETTINGS_NOT_SAVED, problem);
        let matching = preset.matching_keymap();
        if self.keymap.preset() == KeymapPreset::Custom {
            self.notices.post(
                Severity::Note,
                Message::new(report::preferences::MOUSE_PRESET_OWN_KEYS)
                    .with("preset", preset.label())
                    .with("matching", matching.label()),
            );
        } else {
            if self.keymap.preset() != matching {
                self.change_keymap(|keymap| keymap.set_preset(matching));
            }
            self.notices.post(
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
            self.panes
                .set_orbit_mode(orbit_mode_of(user.viewport.orbit_mode));
            user.viewport.up_axis = up_axis_setting_of(self.panes.main().up_axis);
        }
        let problem = self.session.update_settings(|stored| *stored = user);
        self.settle_save(report::program::SETTINGS_NOT_SAVED, problem);
        if history_limit != before.history_limit {
            self.history.set_limit(history_limit);
        }
    }
}

/// The interface language a settings code names; English for a code no language has.
pub(super) fn language_of(code: &str) -> text_src::Language {
    text_src::Language::from_code(code).unwrap_or_default()
}

/// The name of a theme.
fn theme_text(theme: ThemeSetting) -> &'static str {
    match theme {
        ThemeSetting::System => text_src::label(labels::preferences::AS_SYSTEM),
        ThemeSetting::Dark => "dark",
        ThemeSetting::Light => "light",
        ThemeSetting::DarkHighContrast => text_src::label(labels::preferences::DARK_HIGH_CONTRAST),
        ThemeSetting::LightHighContrast => {
            text_src::label(labels::preferences::LIGHT_HIGH_CONTRAST)
        }
    }
}

/// The name of an orbit mode.
fn orbit_text(mode: OrbitModeSetting) -> &'static str {
    match mode {
        OrbitModeSetting::Trackball => "trackball",
        OrbitModeSetting::TurntableX => text_src::label(labels::preferences::TURNTABLE_X_UP),
        OrbitModeSetting::TurntableY => text_src::label(labels::preferences::TURNTABLE_Y_UP),
        OrbitModeSetting::TurntableZ => text_src::label(labels::preferences::TURNTABLE_Z_UP),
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
