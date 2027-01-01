//! Navigation, the panes of the quad view, the gizmos and the view keys.

use super::*;
use crate::input::shortcuts::InputAction;
use crate::viewport::camera::Projection;
use crate::viewport::gizmos::OrientationGizmo;
use crate::viewport::scene::DisplayMode;

#[test]
fn an_orbit_started_on_the_model_turns_around_the_point_under_the_cursor() {
    let ctx = egui::Context::default();
    let mut app = ViewportApp::default();
    assert!(app.open_path(&Path::new(FIXTURES).join("variant_units.blockMeshDict")));
    app.messages.panel.is_open = false;
    run_frames(&ctx, &mut app, 6);
    let start = egui::pos2(640.0, 380.0);
    let expected_pivot = app
        .scene
        .model_point_at(PaneId::Main.index(), start)
        .expect("the model is in the middle");
    let mut pivots = Vec::new();
    drag(
        &ctx,
        &mut app,
        egui::PointerButton::Secondary,
        start,
        start + egui::vec2(60.0, 25.0),
        |app| {
            pivots.push((app.view.orbiting_pane.is_some(), app.view.orbit_pivot));
        },
    );
    assert!(pivots.iter().all(|(is_orbiting, _)| *is_orbiting));
    assert!(
        pivots
            .iter()
            .all(|(_, pivot)| *pivot == Some(expected_pivot))
    );
    assert!(
        !app.view.orbiting_pane.is_some() && app.view.orbit_pivot.is_none(),
        "released"
    );
}

#[test]
fn shift_wheel_flies_along_the_view_without_zooming() {
    let ctx = egui::Context::default();
    let mut app = app_with_open_fixture(&ctx);
    let before = *app.view.panes.main();
    wheel(
        &ctx,
        &mut app,
        100,
        egui::pos2(640.0, 400.0),
        60.0,
        egui::Modifiers::SHIFT,
    );
    assert!(
        (app.view.panes.main().distance - before.distance).abs() < 1e-12,
        "no zoom"
    );
    let moved = app.view.panes.main().world_target - before.world_target;
    let forward = before.compute_basis().forward;
    assert!(moved.dot(forward) > 0.0, "wheel forward flies forward");
    assert!(
        (moved - forward * moved.dot(forward)).length() < 1e-9,
        "only along the view"
    );
}

#[test]
fn the_display_mode_and_toggles_come_back_with_the_view() {
    let folder = scratch_folder("display");
    let dict = place_dictionary(&folder, "case/system/blockMeshDict");
    let ctx = egui::Context::default();
    // On macOS egui names keys by symbols (⌘) only if the font has them, so the context
    // needs its fonts, which the first frame loads.
    ctx.run_ui(egui::RawInput::default(), |_| {})
        .textures_delta
        .clear();
    let mut app = ViewportApp::new(Some(StoreRoot::at(folder.join("store"))));
    assert!(app.open_path(&dict));
    app.handle_action(InputAction::SetDisplayMode(DisplayMode::XRay), &ctx);
    app.handle_action(InputAction::ToggleDivisions, &ctx);
    app.handle_action(InputAction::ToggleProjection, &ctx);
    app.close_document();
    let mut next_run = ViewportApp::new(Some(StoreRoot::at(folder.join("store"))));
    assert!(next_run.open_path(&dict));
    assert_eq!(next_run.view.options.mode, DisplayMode::XRay);
    assert!(next_run.view.options.show_divisions);
    assert_eq!(
        next_run.view.panes.main().projection,
        Projection::Orthographic
    );
}

#[test]
fn with_rotation_locked_right_drag_pans_and_in_orthographic_shift_wheel_zooms_finely() {
    let ctx = egui::Context::default();
    let mut app = app_with_open_fixture(&ctx);
    app.handle_action(InputAction::ToggleRotationLock, &ctx);
    let before = *app.view.panes.main();
    let start = egui::pos2(640.0, 380.0);
    drag(
        &ctx,
        &mut app,
        egui::PointerButton::Secondary,
        start,
        start + egui::vec2(60.0, 0.0),
        |app| {
            assert!(app.view.orbiting_pane.is_none(), "no orbit while locked");
        },
    );
    assert_eq!(app.view.panes.main().orientation, before.orientation);
    assert_ne!(
        app.view.panes.main().world_target,
        before.world_target,
        "panned"
    );

    app.handle_action(InputAction::ToggleProjection, &ctx);
    let before = *app.view.panes.main();
    wheel(&ctx, &mut app, 200, start, 60.0, egui::Modifiers::SHIFT);
    let fine = before.distance - app.view.panes.main().distance;
    let before = *app.view.panes.main();
    wheel(&ctx, &mut app, 300, start, 60.0, egui::Modifiers::NONE);
    let plain = before.distance - app.view.panes.main().distance;
    assert!(fine > 0.0 && plain > 0.0, "both zoom in: {fine}, {plain}");
    assert!(fine < plain / 5.0, "Shift zooms finely: {fine} vs {plain}");
}

#[test]
fn f_fits_the_highlight_and_shift_f_everything() {
    let ctx = egui::Context::default();
    let mut app = ViewportApp::default();
    let path = Path::new(FIXTURES).join("tutorials/rotatingCube.blockMeshDict");
    assert!(app.open_path(&path));
    run_frames(&ctx, &mut app, 4);
    app.handle_action(InputAction::FitAll, &ctx);
    let whole = app.view.panes.end_camera(PaneId::Main);
    let with_subject = (0..app.reports().len())
        .find(|i| app.reports().get(*i).is_some_and(|r| r.subject.is_some()))
        .unwrap();
    app.focus_report(with_subject, false);
    *app.view.panes.main_mut() = whole;
    app.handle_action(InputAction::FitView, &ctx);
    let fitted = app.view.panes.end_camera(PaneId::Main);
    assert!(fitted.distance < whole.distance, "F fits the highlight");
    app.handle_action(InputAction::FitAll, &ctx);
    assert!(
        (app.view.panes.end_camera(PaneId::Main).distance - whole.distance).abs() < 1e-9,
        "Shift+F fits all"
    );
}

#[test]
fn the_wheel_zooms_toward_the_point_under_the_cursor() {
    let ctx = egui::Context::default();
    let mut app = ViewportApp::default();
    // The view the full width of the window, as the rect below says.
    let _ = app
        .settings
        .session
        .update_viewport_preferences(|p| p.shows_side_panel = false);
    assert!(app.open_path(&Path::new(FIXTURES).join("variant_units.blockMeshDict")));
    app.messages.panel.is_open = false;
    run_frames(&ctx, &mut app, 6);
    let rect = egui::Rect::from_min_size(egui::pos2(0.0, 24.0), egui::vec2(1280.0, 670.0));
    let pointer = egui::pos2(700.0, 400.0);
    let point = app
        .scene
        .model_point_at(PaneId::Main.index(), pointer)
        .expect("the model is there");
    let centre = DVec2::new(rect.center().x as f64, rect.center().y as f64);
    let before = app
        .view
        .panes
        .main()
        .project_world_to_screen(point, centre, DEFAULT_FOCAL_LENGTH_PX)
        .unwrap();
    let distance = app.view.panes.main().distance;
    app.zoom_toward(PaneId::Main, Some(pointer), rect, 100.0);
    let after = app
        .view
        .panes
        .main()
        .project_world_to_screen(point, centre, DEFAULT_FOCAL_LENGTH_PX)
        .unwrap();
    assert!(app.view.panes.main().distance < distance);
    assert!(before.distance(after) < 1e-6, "{before} -> {after}");
}

#[test]
fn space_opens_the_quad_view_and_again_shows_the_pane_under_the_cursor() {
    let ctx = egui::Context::default();
    let mut app = app_with_open_fixture(&ctx);
    let over_front = app.view.rect.left_bottom() + egui::vec2(100.0, -100.0);
    let space = key_press(egui::Key::Space, egui::Modifiers::NONE);
    run_frame_with(
        &ctx,
        &mut app,
        10,
        vec![egui::Event::PointerMoved(over_front), space.clone()],
    );
    assert!(app.view.panes.is_quad());
    run_frames_from(&ctx, &mut app, 11, 2);
    assert_eq!(app.view.hovered_pane, Some(PaneId::Front));
    assert_eq!(app.view.panes.label(PaneId::Top), "Top · orthographic");
    assert!(
        app.scene
            .model_point_at(
                PaneId::Top.index(),
                app.view.rect.min + app.view.rect.size() / 4.0
            )
            .is_some(),
        "the side panes are fitted to the model when they first show"
    );
    run_frame_with(&ctx, &mut app, 13, vec![space]);
    assert_eq!(app.view.panes.layout(), PaneLayout::Single(PaneId::Front));
    run_frames_from(&ctx, &mut app, 14, 2);
}

#[test]
fn keys_act_on_the_pane_under_the_cursor_in_the_quad_view() {
    let ctx = egui::Context::default();
    let mut app = app_with_open_fixture(&ctx);
    // The panes laid out over the full width, where the pointer positions below expect them.
    app.handle_action(InputAction::ToggleSidePanel, &ctx);
    app.handle_action(InputAction::ToggleQuadView, &ctx);
    run_frames_from(&ctx, &mut app, 10, 2);
    let main_before = app.view.panes.end_camera(PaneId::Main);
    let over_right = egui::pos2(1000.0, 600.0);
    run_frame_with(
        &ctx,
        &mut app,
        12,
        vec![
            egui::Event::PointerMoved(over_right),
            key_press(egui::Key::Num3, egui::Modifiers::ALT),
        ],
    );
    run_frames_from(&ctx, &mut app, 13, 8);
    assert_eq!(app.view.panes.label(PaneId::Right), "Top · orthographic");
    assert_eq!(
        *app.view.panes.main(),
        main_before,
        "the 3D pane did not move"
    );
}

#[test]
fn side_panes_only_pan_in_the_quad_view_and_hand_over_to_the_3d_pane_when_shown_alone() {
    let ctx = egui::Context::default();
    let mut app = app_with_open_fixture(&ctx);
    app.handle_action(InputAction::ToggleQuadView, &ctx);
    run_frames_from(&ctx, &mut app, 10, 2);
    let from = app.view.rect.min + egui::vec2(150.0, 150.0);
    let to = from + egui::vec2(50.0, -50.0);
    let before = *app.view.panes.camera(PaneId::Top);
    drag(
        &ctx,
        &mut app,
        egui::PointerButton::Secondary,
        from,
        to,
        |_| {},
    );
    let after = *app.view.panes.camera(PaneId::Top);
    assert_eq!(app.view.panes.label(PaneId::Top), "Top · orthographic");
    assert_eq!(
        after.orientation, before.orientation,
        "no rotation in the quad view"
    );
    assert_ne!(after.world_target, before.world_target, "panned");

    // Top alone, then rotated: the 3D pane takes over where Top stood, in perspective.
    app.handle_action(InputAction::ToggleQuadView, &ctx);
    assert_eq!(app.view.panes.layout(), PaneLayout::Single(PaneId::Top));
    run_frames_from(&ctx, &mut app, 200, 2);
    let mut on_the_way = Vec::new();
    drag(
        &ctx,
        &mut app,
        egui::PointerButton::Secondary,
        from,
        to,
        |app| {
            on_the_way.push((app.view.panes.layout(), app.view.orbiting_pane));
        },
    );
    assert_eq!(app.view.panes.layout(), PaneLayout::Single(PaneId::Main));
    assert!(
        on_the_way
            .iter()
            .all(|(_, orbiting)| *orbiting == Some(PaneId::Main)),
        "the drag goes on orbiting in the 3D pane: {on_the_way:?}"
    );
    let main = *app.view.panes.main();
    assert_eq!(main.projection, Projection::Perspective);
    assert_ne!(
        main.orientation, after.orientation,
        "rotated from where Top stood"
    );
    assert!(
        main.compute_basis()
            .forward
            .dot(after.compute_basis().forward)
            > 0.9,
        "close to the Top direction it started from"
    );

    // Back to four: the side panes are aligned; the 3D pane keeps the new view.
    app.handle_action(InputAction::ToggleQuadView, &ctx);
    assert_eq!(app.view.panes.label(PaneId::Top), "Top · orthographic");
    assert_eq!(*app.view.panes.main(), main);

    // Kept fixed: Top alone pans instead.
    app.handle_action(InputAction::ToggleSideViewsFixed, &ctx);
    app.view.panes.toggle_quad(Some(PaneId::Top));
    run_frames_from(&ctx, &mut app, 300, 2);
    drag(
        &ctx,
        &mut app,
        egui::PointerButton::Secondary,
        from,
        to,
        |_| {},
    );
    assert_eq!(app.view.panes.layout(), PaneLayout::Single(PaneId::Top));
    assert_eq!(app.view.panes.label(PaneId::Top), "Top · orthographic");
}

#[test]
fn clicking_the_view_cube_near_an_edge_looks_from_that_edge() {
    let ctx = egui::Context::default();
    let mut app = app_with_open_fixture(&ctx);
    app.handle_action(InputAction::SetStandardView(StandardView::Front), &ctx);
    run_frames_from(&ctx, &mut app, 10, 8);
    let cube_centre = egui::pos2(
        app.view.rect.min.x + crate::ui::overlay::OVERLAY_MARGIN + VIEW_CUBE_SIZE_PX / 2.0,
        app.view.rect.min.y
            + crate::ui::overlay::OVERLAY_MARGIN
            + VIEW_CUBE_ARROW_ROW_PX
            + VIEW_CUBE_SIZE_PX / 2.0,
    );
    click(&ctx, &mut app, 20, cube_centre - egui::vec2(0.0, 16.0));
    run_frames_from(&ctx, &mut app, 22, 8);
    let forward = app.view.panes.main().compute_basis().forward;
    assert!(
        (forward + DVec3::new(0.0, 1.0, 1.0).normalize()).length() < 1e-9,
        "{forward}"
    );
    click(
        &ctx,
        &mut app,
        40,
        cube_centre
            + egui::vec2(
                VIEW_CUBE_SIZE_PX / 2.0 - 4.0,
                -VIEW_CUBE_SIZE_PX / 2.0 - 10.0,
            ),
    );
    run_frames_from(&ctx, &mut app, 42, 8);
    assert!(
        (app.view.panes.main().compute_basis().forward + DVec3::new(0.0, 1.0, 1.0).normalize())
            .length()
            < 1e-9,
        "the turn arrow keeps the direction"
    );
    assert!(
        (app.view.panes.main().compute_basis().right - DVec3::new(0.0, 1.0, -1.0).normalize())
            .length()
            < 1e-9,
        "and turns the scene clockwise"
    );
}

#[test]
fn the_view_ball_looks_from_a_clicked_axis_and_only_the_3d_view_shows_it() {
    let ctx = egui::Context::default();
    let mut app = app_with_open_fixture(&ctx);
    app.handle_action(
        InputAction::SetOrientationGizmo(OrientationGizmo::ViewBall),
        &ctx,
    );
    assert!(app.is_action_selected(InputAction::SetOrientationGizmo(OrientationGizmo::ViewBall)));
    app.handle_action(InputAction::SetStandardView(StandardView::Front), &ctx);
    run_frames_from(&ctx, &mut app, 10, 8);
    // The ball sits at the bottom of the controls side; with the view cube shown it has
    // no arrow row. Its +X bubble lies to the right of its middle in the front view.
    let viewport_bottom = app.view.rect.max.y;
    let ball_centre = egui::pos2(
        app.view.rect.min.x + crate::ui::overlay::OVERLAY_MARGIN + VIEW_BALL_SIZE_PX / 2.0,
        viewport_bottom - crate::ui::overlay::OVERLAY_MARGIN - VIEW_BALL_SIZE_PX / 2.0,
    );
    click(&ctx, &mut app, 20, ball_centre + egui::vec2(32.0, 0.0));
    run_frames_from(&ctx, &mut app, 22, 8);
    let forward = app.view.panes.main().compute_basis().forward;
    assert!(
        (forward + DVec3::X).length() < 1e-9,
        "looks from +X: {forward}"
    );
}

#[test]
fn alt_l_locks_rotation_and_alt_shift_l_changes_the_orbit_mode() {
    let ctx = egui::Context::default();
    let mut app = app_with_open_fixture(&ctx);
    run_frame_with(
        &ctx,
        &mut app,
        10,
        vec![key_press(egui::Key::L, egui::Modifiers::NONE)],
    );
    assert!(!app.view.is_rotation_locked, "plain L is free now");
    run_frame_held(
        &ctx,
        &mut app,
        11,
        vec![key_press(egui::Key::L, egui::Modifiers::ALT)],
        egui::Modifiers::ALT,
    );
    assert!(app.view.is_rotation_locked);
    let orbit_mode = app.view.panes.main().orbit_mode;
    let alt_shift = egui::Modifiers::ALT.plus(egui::Modifiers::SHIFT);
    run_frame_held(
        &ctx,
        &mut app,
        12,
        vec![key_press(egui::Key::L, alt_shift)],
        alt_shift,
    );
    assert_ne!(app.view.panes.main().orbit_mode, orbit_mode);
    assert!(
        app.view.is_rotation_locked,
        "Alt+Shift+L does not lock as well"
    );
}
