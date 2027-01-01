//! Preferences: project overrides over the user settings, the display unit,
//! the export options, merging coincident points, the close switch and the window.

use super::*;
use crate::input::keymap::KeymapPreset;
use crate::input::shortcuts::InputAction;
use crate::selection::ElementKind;
use project_storage::ThemeSetting;
use project_storage::{ProjectOverrides, UnitSetting};

#[test]
fn project_overrides_lie_over_the_user_settings_and_come_back_with_the_project() {
    let folder = scratch_folder("overrides");
    let dict = place_dictionary(&folder, "case/system/blockMeshDict");
    let ctx = egui::Context::default();
    let mut app = ViewportApp::new(Some(StoreRoot::at(folder.join("store"))));
    assert!(app.open_path(&dict));
    assert!(!app.merges_coincident_points(), "off by default");
    app.set_project_overrides(ProjectOverrides {
        merges_coincident_points: Some(true),
        default_block_cells: Some(4),
        ..ProjectOverrides::default()
    });
    assert!(app.merges_coincident_points());
    assert_eq!(app.default_block_cells(), 4);
    app.settings
        .session
        .update_settings(|settings| settings.editing.default_block_cells = 20);
    assert_eq!(app.default_block_cells(), 4, "the project's own value wins");
    run_frames(&ctx, &mut app, 2);
    app.handle_action(InputAction::CloseDictionary, &ctx);
    assert!(!app.merges_coincident_points(), "closed: the user's again");
    assert_eq!(app.default_block_cells(), 20);

    let mut next_run = ViewportApp::new(Some(StoreRoot::at(folder.join("store"))));
    assert_eq!(
        next_run.default_block_cells(),
        20,
        "the user's setting was saved"
    );
    assert!(next_run.open_path(&dict));
    assert!(next_run.merges_coincident_points());
    assert_eq!(next_run.default_block_cells(), 4);
}

#[test]
fn the_display_unit_converts_what_is_shown_and_typed() {
    let ctx = egui::Context::default();
    let mut app = app_with_open_fixture(&ctx);
    assert_eq!(app.unit_label(), "mm", "as the dictionary has it");
    assert!((app.metres_per_unit() - 1e-3).abs() < 1e-15);
    app.settings
        .session
        .update_settings(|s| s.units.display = UnitSetting::Unit("cm".to_string()));
    assert_eq!(app.unit_label(), "cm");
    assert!((app.metres_per_unit() - 1e-2).abs() < 1e-15);
    app.set_project_overrides(ProjectOverrides {
        display_unit: Some(UnitSetting::Unit("in".to_string())),
        ..ProjectOverrides::default()
    });
    assert_eq!(app.unit_label(), "in");
    assert!((app.metres_per_unit() - 0.0254).abs() < 1e-15);
}

#[test]
fn the_export_writes_back_in_the_unit_and_digits_in_force() {
    let ctx = egui::Context::default();
    let mut app = app_with_open_fixture(&ctx);
    let options = app.export_options();
    assert_eq!(options.scaling, None, "as the dictionary has it");
    assert_eq!(options.significant_digits, Some(12));
    app.set_project_overrides(ProjectOverrides {
        write_back_unit: Some(UnitSetting::Unit("m".to_string())),
        significant_digits: Some(6),
        ..ProjectOverrides::default()
    });
    let options = app.export_options();
    assert_eq!(
        options.scaling,
        Some(mesh_model::Scaling::Units("m".to_string()))
    );
    assert_eq!(options.significant_digits, Some(6));
    app.begin_export(None);
    let text = &app.export.preview.as_ref().unwrap().text;
    assert!(text.contains("0.01"), "{text}");
}

#[test]
fn a_point_moved_onto_another_merges_into_it_when_asked() {
    let ctx = egui::Context::default();
    for merges in [false, true] {
        let mut app = app_with_open_fixture(&ctx);
        app.settings
            .session
            .update_settings(|s| s.editing.merges_coincident_points = merges);
        let corner = DVec3::new(0.01, 0.01, 0.01);
        let target = points_at(&app, &[corner])[0];
        let loose = app.document.as_mut().unwrap().model.allocate_vertex_id();
        change_file(
            &mut app,
            vec![mesh_model::ModelCommand::add_vertex(
                loose,
                mesh_model::Vertex::at(DVec3::splat(0.02)),
            )],
        );
        app.select_explicitly(ElementKind::Point, &[vec![loose]]);
        let n_before = app.document().unwrap().model.iter_vertices().count();
        app.move_selection_by(
            corner - DVec3::splat(0.02),
            crate::app::transform::Placement::Snapped,
        );
        let model = &app.document().unwrap().model;
        if merges {
            assert_eq!(model.iter_vertices().count(), n_before - 1);
            assert!(model.vertex(loose).is_none());
            assert!(
                app.pick.selection.contains(target),
                "the selection went along"
            );
            app.handle_action(InputAction::Undo, &ctx);
            let _ = wait_until_idle(&ctx, &mut app, 20);
            assert!(
                app.document().unwrap().model.vertex(loose).is_some(),
                "move and merge are one undo step"
            );
            assert_eq!(
                position_of(&app, loose),
                DVec3::splat(0.02),
                "undone together"
            );
        } else {
            assert_eq!(model.iter_vertices().count(), n_before);
            assert_eq!(position_of(&app, loose), corner);
        }
    }
}

#[test]
fn the_close_switch_changes_the_open_project_and_else_the_default() {
    let ctx = egui::Context::default();
    let mut app = app_with_open_fixture(&ctx);
    assert!(!app.closes_automatically());
    app.handle_action(InputAction::ToggleAutoJoin, &ctx);
    assert!(app.closes_automatically());
    assert_eq!(app.settings.overrides.closes_automatically, Some(true));
    assert!(
        !app.settings.session.settings().editing.closes_automatically,
        "the default stays"
    );
    app.handle_action(InputAction::CloseDictionary, &ctx);
    assert!(!app.closes_automatically());
    app.handle_action(InputAction::ToggleAutoJoin, &ctx);
    assert!(
        app.settings.session.settings().editing.closes_automatically,
        "no project: the default"
    );
}

#[test]
fn a_page_applies_as_default_or_falls_back_to_the_defaults() {
    use super::super::preferences::PreferencesTab;
    let mut user = project_storage::UserSettings::default();
    let mut project = ProjectOverrides {
        display_unit: Some(UnitSetting::Unit("um".to_string())),
        default_block_cells: Some(3),
        ..ProjectOverrides::default()
    };
    super::super::preferences::apply_page_as_default(PreferencesTab::General, &project, &mut user);
    assert_eq!(user.units.display, UnitSetting::Unit("um".to_string()));
    assert_eq!(user.editing.default_block_cells, 10, "only the page's rows");
    super::super::preferences::clear_page(PreferencesTab::Editing, &mut project);
    assert_eq!(project.default_block_cells, None);
    assert!(
        project.display_unit.is_some(),
        "the other page keeps its own"
    );
}

#[test]
fn micrometres_show_as_mu_m_and_yards_and_miles_are_offered() {
    let ctx = egui::Context::default();
    let mut app = app_with_open_fixture(&ctx);
    app.set_project_overrides(ProjectOverrides {
        display_unit: Some(UnitSetting::Unit("um".to_string())),
        ..ProjectOverrides::default()
    });
    assert_eq!(app.unit_label(), "µm");
    assert!((app.metres_per_unit() - 1e-6).abs() < 1e-18);
    assert!(dialects::openfoam14::KNOWN_UNITS.contains(&"mi"));
    assert!(
        !dialects::openfoam14::KNOWN_UNITS.contains(&"dm"),
        "OpenFOAM has no dm"
    );
    assert_eq!(dialects::openfoam14::metres_per_unit("mi"), Some(1609.344));
    assert_eq!(dialects::openfoam14::metres_per_unit("yd"), Some(0.9144));
}

#[test]
fn the_preferences_window_opens_with_ctrl_comma_and_changes_apply_at_once() {
    let ctx = egui::Context::default();
    let mut app = app_with_open_fixture(&ctx);
    run_frame_with(
        &ctx,
        &mut app,
        10,
        vec![key_press(egui::Key::Comma, egui::Modifiers::COMMAND)],
    );
    assert!(app.settings.window.is_some());
    for tab in PreferencesTabForTests::ALL {
        app.settings.window.as_mut().unwrap().tab = tab;
        run_frames_from(&ctx, &mut app, 11, 2);
    }
    app.settings
        .session
        .update_settings(|s| s.appearance.theme = ThemeSetting::LightHighContrast);
    run_frames_from(&ctx, &mut app, 20, 2);
    assert_eq!(
        app.settings.applied_theme,
        Some(ThemeSetting::LightHighContrast)
    );
    assert_eq!(ctx.theme(), egui::Theme::Light);
    assert_eq!(
        ctx.style_of(egui::Theme::Light).visuals.panel_fill,
        egui::Color32::WHITE
    );
    app.handle_action(InputAction::ShowPreferences, &ctx);
    assert!(app.settings.window.is_none());
}

/// The tabs, reachable from the tests.
type PreferencesTabForTests = super::super::preferences::PreferencesTab;

/// The 3D camera's orientation and distance.
fn camera_pose(app: &ViewportApp) -> (glam::DQuat, f64) {
    let camera = app.view.panes.main();
    (camera.orientation, camera.distance)
}

#[test]
fn the_navigation_presets_move_the_camera_with_their_own_buttons() {
    use crate::input::navigation::NavigationPreset;
    let ctx = egui::Context::default();
    let mut app = app_with_open_fixture(&ctx);
    let from = free_spot(&app);
    let to = from + egui::vec2(60.0, 40.0);
    let (start, _) = camera_pose(&app);
    drag(
        &ctx,
        &mut app,
        egui::PointerButton::Middle,
        from,
        to,
        |_| {},
    );
    assert_eq!(
        camera_pose(&app).0,
        start,
        "gui4blockMesh: middle drag pans"
    );
    app.choose_navigation_preset(NavigationPreset::Blender);
    assert_eq!(app.keymap().preset(), KeymapPreset::Blender, "keys follow");
    drag(
        &ctx,
        &mut app,
        egui::PointerButton::Middle,
        from,
        to,
        |_| {},
    );
    assert_ne!(
        camera_pose(&app).0,
        start,
        "Blender-like: middle drag orbits"
    );

    app.choose_navigation_preset(NavigationPreset::ParaView);
    assert_eq!(app.keymap().preset(), KeymapPreset::ParaView);
    let (turned, distance) = camera_pose(&app);
    drag(
        &ctx,
        &mut app,
        egui::PointerButton::Primary,
        from,
        to,
        |_| {},
    );
    assert_ne!(
        camera_pose(&app).0,
        turned,
        "ParaView-like: left drag orbits"
    );
    let (turned, _) = camera_pose(&app);
    drag(
        &ctx,
        &mut app,
        egui::PointerButton::Secondary,
        from,
        from - egui::vec2(0.0, 80.0),
        |_| {},
    );
    let (same, closer) = camera_pose(&app);
    assert_eq!(same, turned, "right drag zooms, not orbits");
    assert!(closer < distance, "dragging up zooms in");
    app.pick.mouse_tool = MouseTool::Box(BoxMode::Replace);
    drag(
        &ctx,
        &mut app,
        egui::PointerButton::Primary,
        from,
        to,
        |_| {},
    );
    assert_eq!(
        camera_pose(&app).0,
        turned,
        "the box tool keeps the left button"
    );
}

#[test]
fn a_custom_keymap_keeps_its_keys_when_the_mouse_preset_changes() {
    use crate::input::navigation::NavigationPreset;
    let ctx = egui::Context::default();
    let mut app = app_with_open_fixture(&ctx);
    app.change_keymap(|keymap| {
        keymap.rebind(
            InputAction::ShowHistory,
            vec![crate::input::keymap::KeyChord::new(
                egui::Modifiers::NONE,
                egui::Key::F12,
            )],
        );
    });
    app.choose_navigation_preset(NavigationPreset::Blender);
    assert_eq!(app.keymap().preset(), KeymapPreset::Custom);
    assert_eq!(
        app.settings.session.settings().viewport.navigation,
        project_storage::NavigationPresetSetting::Blender
    );
}

#[test]
fn the_keys_tab_binds_the_next_key_pressed() {
    let ctx = egui::Context::default();
    let mut app = app_with_open_fixture(&ctx);
    app.toggle_preferences_window();
    let window = app.settings.window.as_mut().unwrap();
    window.tab = super::super::preferences::PreferencesTab::Keys;
    run_frames_from(&ctx, &mut app, 10, 2);
    app.settings.window.as_mut().unwrap().capturing = Some(InputAction::ShowHistory);
    run_frame_with(
        &ctx,
        &mut app,
        12,
        vec![key_press(egui::Key::F12, egui::Modifiers::NONE)],
    );
    assert!(
        !app.history.is_window_open,
        "the key was taken for the binding"
    );
    assert_eq!(app.settings.window.as_ref().unwrap().capturing, None);
    assert_eq!(app.keymap().preset(), KeymapPreset::Custom);
    assert_eq!(
        app.keymap()
            .primary_key(InputAction::ShowHistory)
            .map(|c| c.to_text()),
        Some("F12".to_string())
    );
    assert_eq!(
        app.settings.session.settings().keymap.custom_keys.len(),
        1,
        "saved"
    );
    app.settings.window = None;
    run_frame_with(
        &ctx,
        &mut app,
        13,
        vec![key_press(egui::Key::F12, egui::Modifiers::NONE)],
    );
    assert!(app.history.is_window_open, "F12 opens the History now");

    app.settings.window = Some(Default::default());
    app.settings.window.as_mut().unwrap().capturing = Some(InputAction::FitView);
    run_frame_with(
        &ctx,
        &mut app,
        14,
        vec![key_press(egui::Key::Escape, egui::Modifiers::NONE)],
    );
    assert_eq!(app.settings.window.as_ref().unwrap().capturing, None);
    assert_eq!(
        app.keymap()
            .primary_key(InputAction::FitView)
            .map(|c| c.to_text()),
        Some("F".to_string()),
        "Esc cancels"
    );
}

#[test]
fn lengths_are_always_shown_in_a_named_unit_metres_unless_one_is_named() {
    let mut app = ViewportApp::default();
    // A bare factor names no unit: metres, the default.
    assert!(app.open_path(&Path::new(FIXTURES).join("variant_scale.blockMeshDict")));
    assert_eq!(app.shown_unit(), "m");
    assert_eq!(app.metres_per_unit(), 1.0);
    // The dictionary's own unit.
    assert!(app.open_path(&Path::new(FIXTURES).join("variant_units.blockMeshDict")));
    assert_eq!(app.shown_unit(), "mm");
    assert_eq!(app.metres_per_unit(), 0.001);
    // One chosen beats both.
    app.set_display_unit(project_storage::UnitSetting::Unit("cm".to_string()));
    assert_eq!(app.shown_unit(), "cm");
    assert_eq!(app.unit_label(), "cm");
}

#[test]
fn an_export_starts_with_the_preference_for_variables_and_can_differ_once() {
    let ctx = egui::Context::default();
    let mut app = app_with_open_fixture(&ctx);
    app.apply_variable_edit(crate::app::variables_window::VariableEdit::Add);
    let has_variable = |app: &mut ViewportApp| {
        app.begin_export(None);
        let text = &app.export.preview.as_ref().unwrap().text;
        text.contains("var1 1;")
    };
    assert!(has_variable(&mut app), "written by default");
    app.set_project_overrides(ProjectOverrides {
        exports_numbers_only: Some(true),
        ..ProjectOverrides::default()
    });
    assert!(!has_variable(&mut app), "the preference");
    // The dialog's own choice holds until the dialog is done.
    app.export.evaluates_expressions = Some(false);
    assert!(has_variable(&mut app));
}

#[test]
fn an_empty_dictionary_takes_the_write_back_unit_so_variables_are_in_it() {
    let ctx = egui::Context::default();
    let folder = scratch_folder("write_back_unit");
    let mut app = ViewportApp::default();
    assert!(app.create_empty_dictionary(&folder.join("system/blockMeshDict")));
    app.set_project_overrides(ProjectOverrides {
        display_unit: Some(UnitSetting::Unit("mm".to_string())),
        write_back_unit: Some(UnitSetting::Unit("mm".to_string())),
        ..ProjectOverrides::default()
    });
    run_frames(&ctx, &mut app, 2);
    super::variables::set_variables(&mut app, &[("L", "20")]);
    app.handle_action(crate::input::shortcuts::InputAction::CreateVertex, &ctx);
    let id = app
        .document()
        .unwrap()
        .model
        .iter_vertices()
        .next()
        .unwrap()
        .0;
    app.apply_element_edit(crate::app::element_section::Edit::BindCoordinate(
        id,
        0,
        "L".into(),
    ));
    let x = |app: &ViewportApp| {
        app.document()
            .unwrap()
            .model
            .vertex(id)
            .unwrap()
            .world_position
            .x
    };
    assert!((x(&app) - 0.02).abs() < 1e-12, "20 mm");
    // Once there is something in it, the unit is only written.
    app.set_project_overrides(ProjectOverrides {
        write_back_unit: Some(UnitSetting::Unit("m".to_string())),
        ..ProjectOverrides::default()
    });
    run_frames(&ctx, &mut app, 2);
    assert_eq!(app.expression_factor(), 1e-3);
}
