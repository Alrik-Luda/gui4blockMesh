//! The pages of the Preferences window but the Keys page: a row for each setting.

use super::language_of;
use crate::input::navigation::NavigationPreset;
use crate::ui::help::HelpHover;
use crate::ui::number_field::NumberField;
use dialects::openfoam14::{KNOWN_UNITS, SIGNIFICANT_DIGITS_RANGE, unit_display_name};
use project_storage::{
    DialectSetting, GIZMO_SCALE_RANGE, INTERFACE_SCALE_RANGE, OrbitModeSetting,
    OrientationGizmoSetting, ProjectOverrides, RelationConflictSetting, ThemeSetting, UnitSetting,
    UpAxisSetting, UserSettings,
};
use text_src::{HelpId, LabelId, Message, help, labels, status};

/// What the pages edit: the user's settings, and the open project's overrides of them.
pub(super) struct Edited<'a> {
    pub(super) user: &'a mut UserSettings,
    pub(super) project: &'a mut ProjectOverrides,
    pub(super) has_project: bool,
}

/// The width of the lists of the pages, in points.
pub(super) const LIST_WIDTH: f32 = 170.0;

/// The name of a row, with its help.
pub(super) fn name_of_row(ui: &mut egui::Ui, name: LabelId, help: HelpId) {
    ui.label(text_src::label(name)).help(help);
}

/// A dropdown of `choices` for `value`, each called what `text` says.
pub(super) fn dropdown<T: PartialEq + Copy>(
    ui: &mut egui::Ui,
    id: &str,
    value: &mut T,
    choices: &[T],
    text: impl Fn(T) -> &'static str,
) {
    egui::ComboBox::from_id_salt(id)
        .selected_text(text(*value))
        .width(LIST_WIDTH)
        .show_ui(ui, |ui| {
            for choice in choices {
                ui.selectable_value(value, *choice, text(*choice));
            }
        });
}

/// Two choices of a switch beside each other, called `off` and `on`.
pub(super) fn either(ui: &mut egui::Ui, value: &mut bool, off: LabelId, on: LabelId) {
    ui.horizontal(|ui| {
        ui.selectable_value(value, false, text_src::label(off));
        ui.selectable_value(value, true, text_src::label(on));
    });
}

/// The General page: units, what an export writes, dialect, language, autosave, undo.
pub(super) fn general_page(ui: &mut egui::Ui, edited: &mut Edited) {
    let Edited { user, project, .. } = edited;
    let has_project = edited.has_project;
    name_of_row(
        ui,
        labels::preferences::DISPLAY_UNIT,
        help::preferences::DISPLAY_UNIT,
    );
    let (own, unit) = (&mut user.units.display, &mut project.display_unit);
    overridable(ui, has_project, own, unit, |ui, unit| {
        unit_combo(ui, "display_unit", unit);
    });
    ui.end_row();
    name_of_row(
        ui,
        labels::preferences::WRITE_BACK_UNIT,
        help::preferences::WRITE_BACK_UNIT,
    );
    let (own, unit) = (&mut user.units.write_back, &mut project.write_back_unit);
    overridable(ui, has_project, own, unit, |ui, unit| {
        unit_combo(ui, "write_back_unit", unit);
    });
    ui.end_row();
    name_of_row(
        ui,
        labels::preferences::SIGNIFICANT_DIGITS,
        help::preferences::SIGNIFICANT_DIGITS,
    );
    let (own, digits) = (
        &mut user.units.significant_digits,
        &mut project.significant_digits,
    );
    overridable(ui, has_project, own, digits, |ui, digits| {
        ui.add(
            NumberField::new(digits)
                .range(SIGNIFICANT_DIGITS_RANGE)
                .speed(0.1),
        );
    });
    ui.end_row();
    export_rows(ui, edited);
    let Edited { user, project, .. } = edited;
    ui.label(text_src::label(labels::preferences::OPENFOAM_DIALECT));
    overridable(
        ui,
        has_project,
        &mut user.dialect,
        &mut project.dialect,
        dialect_combo,
    );
    ui.end_row();
    ui.label(text_src::label(labels::preferences::LANGUAGE));
    let mut language = language_of(&user.language);
    dropdown(
        ui,
        "language",
        &mut language,
        &text_src::Language::ALL,
        |language| language.native_name(),
    );
    if language != language_of(&user.language) {
        user.language = language.code().to_string();
    }
    ui.end_row();
    ui.label(text_src::label(labels::preferences::AUTOSAVE_EVERY));
    let seconds = NumberField::new(&mut user.autosave_interval_seconds);
    ui.add(seconds.range(30..=3600).speed(5.0).suffix(" s"));
    ui.end_row();
    ui.label(text_src::label(labels::preferences::UNDO_STEPS_KEPT));
    ui.add(
        NumberField::new(&mut user.history_limit)
            .range(10..=10_000)
            .speed(1.0),
    );
    ui.end_row();
}

/// The rows on what an export writes: with variables, with the program's comments.
fn export_rows(ui: &mut egui::Ui, edited: &mut Edited) {
    let Edited { user, project, .. } = edited;
    let has_project = edited.has_project;
    name_of_row(
        ui,
        labels::preferences::VARIABLES_ON_EXPORT,
        help::preferences::VARIABLES_ON_EXPORT,
    );
    let own = &mut user.units.exports_numbers_only;
    overridable(
        ui,
        has_project,
        own,
        &mut project.exports_numbers_only,
        |ui, value| {
            dropdown(
                ui,
                "variables_on_export",
                value,
                &[false, true],
                |numbers_only| {
                    text_src::label(if numbers_only {
                        labels::preferences::EXPORT_NUMBERS_ONLY
                    } else {
                        labels::preferences::EXPORT_WITH_VARIABLES
                    })
                },
            );
        },
    );
    ui.end_row();
    name_of_row(
        ui,
        labels::preferences::COMMENTS_ON_EXPORT,
        help::preferences::COMMENTS_ON_EXPORT,
    );
    let own = &mut user.units.exports_without_comments;
    overridable(
        ui,
        has_project,
        own,
        &mut project.exports_without_comments,
        |ui, value| {
            dropdown(
                ui,
                "comments_on_export",
                value,
                &[false, true],
                |without_comments| {
                    text_src::label(if without_comments {
                        labels::preferences::EXPORT_WITHOUT_COMMENTS
                    } else {
                        labels::preferences::EXPORT_WITH_COMMENTS
                    })
                },
            );
        },
    );
    ui.end_row();
}

/// A dropdown of the OpenFOAM dialects; the ones that come later cannot be chosen.
pub(super) fn dialect_combo(ui: &mut egui::Ui, dialect: &mut DialectSetting) {
    egui::ComboBox::from_id_salt("dialect")
        .selected_text(match dialect {
            DialectSetting::OpenFoam14Foundation => "OpenFOAM 14 (Foundation)",
            DialectSetting::OpenFoamEsi => "OpenFOAM (ESI)",
        })
        .width(LIST_WIDTH)
        .show_ui(ui, |ui| {
            ui.selectable_value(
                dialect,
                DialectSetting::OpenFoam14Foundation,
                text_src::label(labels::preferences::OPENFOAM_14_FOUNDATION),
            );
            ui.add_enabled(false, egui::Button::selectable(false, "OpenFOAM (ESI)"))
                .disabled_help(help::common::LATER);
        });
}

/// The Appearance page: theme, sizes, what the view shows.
pub(super) fn appearance_page(ui: &mut egui::Ui, user: &mut UserSettings) {
    ui.label(text_src::label(labels::preferences::THEME));
    const THEMES: [ThemeSetting; 5] = [
        ThemeSetting::System,
        ThemeSetting::Dark,
        ThemeSetting::Light,
        ThemeSetting::DarkHighContrast,
        ThemeSetting::LightHighContrast,
    ];
    dropdown(ui, "theme", &mut user.appearance.theme, &THEMES, theme_text);
    ui.end_row();
    name_of_row(
        ui,
        labels::preferences::INTERFACE_SIZE,
        help::preferences::INTERFACE_SIZE,
    );
    let scale = &mut user.appearance.interface_scale;
    ui.add(
        egui::Slider::new(scale, INTERFACE_SCALE_RANGE)
            .step_by(0.05)
            .suffix("×"),
    );
    ui.end_row();
    name_of_row(
        ui,
        labels::preferences::GIZMO_SIZE,
        help::preferences::GIZMO_SIZE,
    );
    let scale = &mut user.appearance.gizmo_scale;
    ui.add(
        egui::Slider::new(scale, GIZMO_SCALE_RANGE)
            .step_by(0.05)
            .suffix("×"),
    );
    ui.end_row();
    ui.label(text_src::label(labels::preferences::CONTROLS));
    either(
        ui,
        &mut user.viewport.has_controls_on_right,
        labels::preferences::ON_LEFT,
        labels::preferences::ON_RIGHT,
    );
    ui.end_row();
    ui.label(text_src::label(labels::preferences::VIEW_CUBE));
    ui.checkbox(
        &mut user.viewport.shows_view_cube,
        text_src::label(labels::preferences::SHOWN),
    );
    ui.end_row();
    ui.label(text_src::label(labels::preferences::N_3D_VIEW_GIZMO));
    ui.horizontal(|ui| {
        for (gizmo, name) in [
            (OrientationGizmoSetting::Axes, labels::preferences::AXES),
            (
                OrientationGizmoSetting::ViewBall,
                labels::preferences::VIEW_BALL,
            ),
        ] {
            let chosen = &mut user.viewport.orientation_gizmo;
            ui.selectable_value(chosen, gizmo, text_src::label(name));
        }
    });
    ui.end_row();
    ui.label(text_src::label(labels::preferences::VIEW_CHANGES));
    ui.checkbox(
        &mut user.viewport.has_transitions,
        text_src::label(labels::preferences::ANIMATED),
    );
    ui.end_row();
    for (name, shown) in [
        (
            labels::preferences::COLOUR_BLIND_PALETTE,
            labels::preferences::NONE_LATER,
        ),
        (
            labels::preferences::PATCH_COLOURS,
            labels::preferences::STANDARD_LATER,
        ),
        (
            labels::preferences::LINE_WIDTH,
            labels::preferences::STANDARD_LATER,
        ),
        (
            labels::preferences::POINT_SIZE,
            labels::preferences::STANDARD_LATER,
        ),
    ] {
        placeholder(ui, text_src::label(name), text_src::label(shown));
    }
}

/// The Navigation page: the mouse, orbiting and the side views.
pub(super) fn navigation_page(ui: &mut egui::Ui, user: &mut UserSettings) {
    ui.label(text_src::label(labels::preferences::MOUSE));
    let mut preset = NavigationPreset::from_setting(user.viewport.navigation);
    ui.vertical(|ui| {
        dropdown(
            ui,
            "navigation_preset",
            &mut preset,
            &NavigationPreset::ALL,
            |preset| preset.label(),
        );
        ui.label(egui::RichText::new(preset.summary()).small().weak());
    });
    user.viewport.navigation = preset.to_setting();
    ui.end_row();
    ui.label(text_src::label(labels::preferences::ORBIT));
    const ORBITS: [OrbitModeSetting; 4] = [
        OrbitModeSetting::Trackball,
        OrbitModeSetting::TurntableX,
        OrbitModeSetting::TurntableY,
        OrbitModeSetting::TurntableZ,
    ];
    dropdown(
        ui,
        "orbit_mode",
        &mut user.viewport.orbit_mode,
        &ORBITS,
        orbit_text,
    );
    ui.end_row();
    ui.label(text_src::label(labels::preferences::UP_AXIS));
    let axis = match user.viewport.up_axis {
        UpAxisSetting::X => "X",
        UpAxisSetting::Y => "Y",
        UpAxisSetting::Z => "Z",
    };
    let up_axis = Message::new(status::window::preferences::UP_AXIS).with("axis", axis);
    ui.label(up_axis.resolve());
    ui.end_row();
    ui.label(text_src::label(labels::preferences::SIDE_VIEWS_SHOWN_ALONE));
    let is_locked = &mut user.viewport.is_orthographic_orbit_locked;
    ui.checkbox(
        is_locked,
        text_src::label(labels::preferences::STAY_FIXED_ORBITING_PANS),
    );
    ui.end_row();
}

/// The Editing page: how the tools behave.
pub(super) fn editing_page(ui: &mut egui::Ui, edited: &mut Edited) {
    let has_project = edited.has_project;
    let (user, project) = (&mut edited.user.editing, &mut *edited.project);
    let switches = [
        (
            (
                labels::preferences::CLOSE_FACES_AND_BLOCKS,
                help::preferences::CLOSE_AUTOMATICALLY,
            ),
            (
                &mut user.closes_automatically,
                &mut project.closes_automatically,
            ),
            labels::preferences::AUTOMATICALLY,
        ),
        (
            (
                labels::preferences::MERGE_COINCIDENT_POINTS,
                help::preferences::MERGE_COINCIDENT_POINTS,
            ),
            (
                &mut user.merges_coincident_points,
                &mut project.merges_coincident_points,
            ),
            labels::preferences::AUTOMATICALLY,
        ),
        (
            (
                labels::preferences::ANCHOR_PLACED_POINTS,
                help::preferences::ANCHOR_PLACED_POINTS,
            ),
            (
                &mut user.anchors_placed_points,
                &mut project.anchors_placed_points,
            ),
            labels::preferences::TYPED_OR_SNAPPED,
        ),
        (
            (
                labels::preferences::CHECK_WHILE_DRAGGING,
                help::preferences::CHECK_WHILE_DRAGGING,
            ),
            (&mut user.has_live_check, &mut project.has_live_check),
            labels::preferences::LIVE,
        ),
    ];
    for ((name, help), (own, projects), when_on) in switches {
        name_of_row(ui, name, help);
        overridable(ui, has_project, own, projects, |ui, value| {
            ui.checkbox(value, text_src::label(when_on));
        });
        ui.end_row();
    }
    name_of_row(
        ui,
        labels::preferences::CELLS_OF_NEW_BLOCK,
        help::preferences::CELLS_OF_NEW_BLOCK,
    );
    let (own, cells) = (
        &mut user.default_block_cells,
        &mut project.default_block_cells,
    );
    overridable(ui, has_project, own, cells, |ui, cells| {
        ui.add(NumberField::new(cells).range(1..=10_000).speed(0.25));
    });
    ui.end_row();
    name_of_row(
        ui,
        labels::preferences::EDITS_THAT_CONFLICT_WITH_RELATIONS,
        help::preferences::RELATION_CONFLICTS,
    );
    let (own, conflicts) = (
        &mut user.relation_conflicts,
        &mut project.relation_conflicts,
    );
    overridable(ui, has_project, own, conflicts, |ui, value| {
        egui::ComboBox::from_id_salt("relation_conflicts")
            .selected_text(value.label())
            .width(250.0)
            .show_ui(ui, |ui| {
                for choice in RelationConflictSetting::ALL {
                    ui.selectable_value(value, choice, choice.label());
                }
            });
    });
    ui.end_row();
    area_limit_rows(ui, edited);
}

/// The rows on the limits a new relation of areas gets.
fn area_limit_rows(ui: &mut egui::Ui, edited: &mut Edited) {
    let has_project = edited.has_project;
    let (user, project) = (&mut edited.user.editing, &mut *edited.project);
    name_of_row(
        ui,
        labels::preferences::FACE_ASPECT_RATIO_LIMIT,
        help::preferences::FACE_ASPECT_RATIO_LIMIT,
    );
    let (own, ratio) = (
        &mut user.max_face_aspect_ratio,
        &mut project.max_face_aspect_ratio,
    );
    overridable(ui, has_project, own, ratio, |ui, ratio| {
        ui.add(
            NumberField::new(ratio)
                .range(2..=1_000_000)
                .speed(1.0)
                .suffix(":1"),
        );
    });
    ui.end_row();
    name_of_row(
        ui,
        labels::preferences::FACE_CORNER_ANGLE_LIMIT,
        help::preferences::FACE_CORNER_ANGLE_LIMIT,
    );
    let (own, angle) = (
        &mut user.min_face_corner_angle,
        &mut project.min_face_corner_angle,
    );
    overridable(ui, has_project, own, angle, |ui, angle| {
        ui.add(
            NumberField::new(angle)
                .range(0..=89)
                .speed(0.25)
                .suffix("°"),
        );
    });
    ui.end_row();
}

/// The name of a unit setting in a list.
pub(super) fn unit_text(unit: &UnitSetting) -> String {
    match unit {
        UnitSetting::AsDictionary => {
            text_src::label(labels::preferences::AS_DICTIONARY_HAS_IT).to_string()
        }
        UnitSetting::Unit(name) => unit_display_name(name).to_string(),
    }
}

/// A dropdown of the units.
pub(super) fn unit_combo(ui: &mut egui::Ui, id: &str, unit: &mut UnitSetting) {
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
pub(super) fn overridable<T: Clone + PartialEq>(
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
pub(super) const SOURCE_MARK_SIZE: f32 = 12.0;

/// The mark after a project row: a tick while the project's own value
/// applies (a click drops it, so the default applies again), a cross while the default
/// applies. Drawn, as the font has no such glyphs.
pub(super) fn source_mark(ui: &mut egui::Ui, is_own: bool, is_same: bool) -> egui::Response {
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

/// A disabled row for a setting that comes later.
pub(super) fn placeholder(ui: &mut egui::Ui, label: &str, shown: &str) {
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

/// The name of a theme.
pub(super) fn theme_text(theme: ThemeSetting) -> &'static str {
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
pub(super) fn orbit_text(mode: OrbitModeSetting) -> &'static str {
    match mode {
        OrbitModeSetting::Trackball => "trackball",
        OrbitModeSetting::TurntableX => text_src::label(labels::preferences::TURNTABLE_X_UP),
        OrbitModeSetting::TurntableY => text_src::label(labels::preferences::TURNTABLE_Y_UP),
        OrbitModeSetting::TurntableZ => text_src::label(labels::preferences::TURNTABLE_Z_UP),
    }
}
