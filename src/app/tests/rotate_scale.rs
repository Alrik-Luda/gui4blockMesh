//! Rotate and scale, and the gizmo of the transform tools.

use super::*;
use crate::editing::{Axis, PointMap, TransformConstraint, turn_to_angle};
use crate::selection::ElementKind;
use crate::viewport::gizmos::transform::GizmoHandle;
use crate::viewport::panes::PaneId;
use text_src::Message;

/// The fixture open with all its points selected and `key` pressed (`R`, `S` or `M`); the
/// points with their positions, and the pivot.
fn app_with_all_points_and(
    ctx: &egui::Context,
    key: egui::Key,
) -> (ViewportApp, Vec<(mesh_model::VertexId, DVec3)>, DVec3) {
    let mut app = app_with_open_fixture(ctx);
    let points: Vec<(mesh_model::VertexId, DVec3)> = app
        .document()
        .unwrap()
        .model
        .iter_vertices()
        .map(|(id, v)| (id, v.world_position))
        .collect();
    let keys: Vec<Vec<mesh_model::VertexId>> = points.iter().map(|(id, _)| vec![*id]).collect();
    app.select_explicitly(ElementKind::Point, &keys);
    run_frame_with(
        ctx,
        &mut app,
        10,
        vec![key_press(key, egui::Modifiers::NONE)],
    );
    let pivot = app.resting_pivot().unwrap();
    (app, points, pivot)
}

/// A left drag through `path` (one frame per point) with `modifiers` held, from frame
/// `frame` on; returns the next frame.
fn drag_along(
    ctx: &egui::Context,
    app: &mut ViewportApp,
    frame: usize,
    path: &[egui::Pos2],
    modifiers: egui::Modifiers,
) -> usize {
    let button = |at, pressed| egui::Event::PointerButton {
        pos: at,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers,
    };
    run_frame_held(
        ctx,
        app,
        frame,
        vec![egui::Event::PointerMoved(path[0]), button(path[0], true)],
        modifiers,
    );
    for (k, at) in path.iter().enumerate().skip(1) {
        run_frame_held(
            ctx,
            app,
            frame + k,
            vec![egui::Event::PointerMoved(*at)],
            modifiers,
        );
    }
    let last = *path.last().unwrap();
    run_frame_held(
        ctx,
        app,
        frame + path.len(),
        vec![button(last, false)],
        modifiers,
    );
    frame + path.len() + 1
}

/// Points on a circle of `radius` around `centre` from `from_deg` to `to_deg` (screen
/// angles, clockwise as y runs down), in steps.
fn arc_path(centre: egui::Pos2, radius: f32, from_deg: f32, to_deg: f32) -> Vec<egui::Pos2> {
    (0..=10)
        .map(|i| {
            let t = (from_deg + (to_deg - from_deg) * i as f32 / 10.0).to_radians();
            centre + egui::vec2(t.cos(), t.sin()) * radius
        })
        .collect()
}

/// True if every point went where `map` takes it.
fn all_mapped(app: &ViewportApp, points: &[(mesh_model::VertexId, DVec3)], map: &PointMap) -> bool {
    points.iter().all(|(id, start)| {
        let expected = map.apply(*start);
        (position_of(app, *id) - expected).length() < 1e-9 * (1.0 + expected.length())
    })
}

#[test]
fn a_free_rotate_drag_turns_the_selection_the_way_the_cursor_circles_the_pivot() {
    let ctx = egui::Context::default();
    let (mut app, points, pivot) = app_with_all_points_and(&ctx, egui::Key::R);
    assert_eq!(app.pick.mouse_tool, MouseTool::Rotate);
    assert!(
        app.selection_status_text(false)
            .starts_with("Tool: Rotate: ")
    );
    let centre = screen_of(&app, pivot);
    drag_along(
        &ctx,
        &mut app,
        100,
        &arc_path(centre, 120.0, 0.0, 90.0),
        egui::Modifiers::NONE,
    );
    let forward = app.view.panes.main().compute_basis().forward;
    let map = PointMap::Rotate {
        pivot,
        axis: -forward,
        angle: -std::f64::consts::FRAC_PI_2,
    };
    assert!(
        all_mapped(&app, &points, &map),
        "a quarter turn clockwise as seen"
    );
    assert_eq!(
        app.history
            .edits
            .labels()
            .last()
            .map(Message::resolve)
            .as_deref(),
        Some("Rotate 8 points")
    );
    tap_and_wait(&ctx, &mut app, 300, egui::Key::Z, egui::Modifiers::COMMAND);
    assert!(points.iter().all(|(id, at)| position_of(&app, *id) == *at));
}

#[test]
fn a_rotate_drag_locked_to_z_with_ctrl_turns_about_z_in_steps_of_15_degrees() {
    let ctx = egui::Context::default();
    let (mut app, points, pivot) = app_with_all_points_and(&ctx, egui::Key::R);
    run_frame_with(
        &ctx,
        &mut app,
        11,
        vec![key_press(egui::Key::Z, egui::Modifiers::NONE)],
    );
    let centre = screen_of(&app, pivot);
    drag_along(
        &ctx,
        &mut app,
        100,
        &arc_path(centre, 120.0, 0.0, 50.0),
        egui::Modifiers::CTRL,
    );
    let forward = app.view.panes.main().compute_basis().forward;
    let angle = turn_to_angle(45f64.to_radians(), DVec3::Z, forward);
    let map = PointMap::Rotate {
        pivot,
        axis: DVec3::Z,
        angle,
    };
    assert!(all_mapped(&app, &points, &map), "50° snaps to 45°");
}

#[test]
fn a_scale_drag_away_from_the_pivot_scales_by_the_distance_and_never_below_the_floor() {
    let ctx = egui::Context::default();
    let (mut app, points, pivot) = app_with_all_points_and(&ctx, egui::Key::S);
    assert_eq!(app.pick.mouse_tool, MouseTool::Scale);
    let centre = screen_of(&app, pivot);
    let out: Vec<egui::Pos2> = (0..=6)
        .map(|i| centre + egui::vec2(-100.0 - 100.0 * i as f32 / 6.0, 30.0))
        .collect();
    let start = out[0].distance(centre);
    let end = out[6].distance(centre);
    let frame = drag_along(&ctx, &mut app, 100, &out, egui::Modifiers::NONE);
    let factor = 1.0 + f64::from((end - start) / start);
    let map = PointMap::Scale {
        pivot,
        factors: DVec3::splat(factor),
    };
    assert!(all_mapped(&app, &points, &map), "scaled by {factor}");
    assert_eq!(
        app.history
            .edits
            .labels()
            .last()
            .map(Message::resolve)
            .as_deref(),
        Some("Scale 8 points")
    );

    // Locked to x and dragged onto the pivot: x shrinks to the floor, y and z stay.
    let scaled: Vec<(mesh_model::VertexId, DVec3)> = points
        .iter()
        .map(|(id, _)| (*id, position_of(&app, *id)))
        .collect();
    run_frame_with(
        &ctx,
        &mut app,
        frame,
        vec![key_press(egui::Key::X, egui::Modifiers::NONE)],
    );
    let from = centre + egui::vec2(-150.0, 30.0);
    let path: Vec<egui::Pos2> = (0..=6)
        .map(|i| from + (centre - from) * (i as f32 / 6.0))
        .collect();
    drag_along(&ctx, &mut app, frame + 1, &path, egui::Modifiers::NONE);
    for (id, before) in &scaled {
        let now = position_of(&app, *id);
        assert!((now.x - pivot.x).abs() <= 1e-5 * (before.x - pivot.x).abs() + 1e-15);
        assert_eq!((now.y, now.z), (before.y, before.z));
    }
}

#[test]
fn a_drag_on_a_gizmo_axis_runs_under_its_lock_and_a_click_there_keeps_the_selection() {
    let ctx = egui::Context::default();
    let (mut app, points, _) = app_with_all_points_and(&ctx, egui::Key::M);
    let gizmo = app.transform_gizmo(PaneId::Main, app.view.rect).unwrap();
    let spot = gizmo.handle_spot(GizmoHandle::Axis(Axis::X)).unwrap();
    let selection = app.pick.selection.clone();
    click(&ctx, &mut app, 50, spot);
    assert_eq!(
        app.pick.selection, selection,
        "a click on a handle selects nothing"
    );

    let mut is_locked_while_dragging = false;
    drag(
        &ctx,
        &mut app,
        egui::PointerButton::Primary,
        spot,
        spot + egui::vec2(50.0, 30.0),
        |app| {
            is_locked_while_dragging |= app
                .selection_status_text(false)
                .starts_with("Tool: Move (X axis): ");
        },
    );
    assert!(is_locked_while_dragging);
    let (id, start) = points[0];
    let shift = position_of(&app, id) - start;
    assert!(shift.x.abs() > 0.0, "{shift:?}");
    assert!(shift.y == 0.0 && shift.z == 0.0, "{shift:?}");
    assert_eq!(
        app.transform.constraint,
        TransformConstraint::Free,
        "the keys' lock is untouched"
    );
}

#[test]
fn rotate_and_scale_take_typed_values_and_projected_points_stay() {
    let ctx = egui::Context::default();
    let (mut app, points, pivot) = app_with_all_points_and(&ctx, egui::Key::R);
    let (held, held_at) = points[0];
    let mut projected = app.document().unwrap().model.vertex(held).unwrap().clone();
    projected.projection_geometry = vec!["sphere".to_string()];
    change_file(
        &mut app,
        vec![mesh_model::ModelCommand::set_vertex(held, projected)],
    );
    run_frame_with(
        &ctx,
        &mut app,
        11,
        vec![key_press(egui::Key::Z, egui::Modifiers::NONE)],
    );
    // The z field turns about z whatever the lock (z here so scale keeps it below).
    app.commit_dialog_value(2, "90");
    let map = PointMap::Rotate {
        pivot,
        axis: DVec3::Z,
        angle: std::f64::consts::FRAC_PI_2,
    };
    assert!(all_mapped(&app, &points[1..], &map));
    assert_eq!(
        position_of(&app, held),
        held_at,
        "the projected point stays"
    );
    assert!(
        app.notice_text()
            .unwrap()
            .contains("1 point projected onto geometry stayed on it")
    );

    let turned: Vec<(mesh_model::VertexId, DVec3)> = points[1..]
        .iter()
        .map(|(id, _)| (*id, position_of(&app, *id)))
        .collect();
    app.commit_dialog_value(0, "-30");
    let about_x = PointMap::Rotate {
        pivot,
        axis: DVec3::X,
        angle: (-30f64).to_radians(),
    };
    assert!(
        all_mapped(&app, &turned, &about_x),
        "the x field turns about x"
    );
    assert_eq!(
        app.history
            .edits
            .labels()
            .last()
            .map(Message::resolve)
            .as_deref(),
        Some("Rotate 8 points")
    );

    run_frame_with(
        &ctx,
        &mut app,
        12,
        vec![key_press(egui::Key::S, egui::Modifiers::NONE)],
    );
    assert_eq!(app.pick.mouse_tool, MouseTool::Scale);
    assert_eq!(
        app.transform.constraint,
        TransformConstraint::Axis(Axis::Z),
        "switching tools keeps the lock"
    );
    let pivot = app.resting_pivot().unwrap();
    let before: Vec<DVec3> = points[1..]
        .iter()
        .map(|(id, _)| position_of(&app, *id))
        .collect();
    app.commit_dialog_value(0, "2");
    for ((id, _), was) in points[1..].iter().zip(&before) {
        let now = position_of(&app, *id);
        assert!((now.x - (pivot.x + 2.0 * (was.x - pivot.x))).abs() < 1e-12);
        assert_eq!((now.y, now.z), (was.y, was.z));
    }
    app.messages.notices.clear();
    app.commit_dialog_value(1, "-1");
    assert!(app.notice_text().is_some());
    for ((id, _), was) in points[1..].iter().zip(&before) {
        assert_eq!(position_of(&app, *id).y, was.y, "refused, so it stays");
    }

    run_frame_with(
        &ctx,
        &mut app,
        13,
        vec![key_press(egui::Key::S, egui::Modifiers::NONE)],
    );
    assert_eq!(app.pick.mouse_tool, MouseTool::Select, "S again leaves");
}
