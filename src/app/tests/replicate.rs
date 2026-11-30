//! Replicate and Merge points.

use super::*;
use crate::input::shortcuts::ReplicateKind;

/// Selects every point of the open model.
fn select_everything(app: &mut ViewportApp) {
    let points: Vec<Vec<mesh_model::VertexId>> = app.scene.elements_of(ElementKind::Point);
    app.select_explicitly(ElementKind::Point, &points);
}

#[test]
fn a_linear_pattern_one_instance_apart_is_one_undo_step_and_selects_the_copies() {
    let ctx = egui::Context::default();
    let mut app = app_with_open_fixture(&ctx);
    select_everything(&mut app);
    app.handle_action(InputAction::Replicate(ReplicateKind::Linear), &ctx);
    run_frames_from(&ctx, &mut app, 10, 2);
    let window = app.replicate_window.as_mut().unwrap();
    assert!(window.is_one_instance);
    window.copies = 3;
    app.apply_replicate_window();
    assert!(app.replicate_window.is_none());
    assert_eq!(n_blocks(&app), 4);
    assert_eq!(
        app.document().unwrap().model.iter_vertices().count(),
        8 + 3 * 4,
        "neighbouring copies share a face"
    );
    assert_eq!(
        app.selection.explicit(ElementKind::Block).len(),
        3,
        "the copies"
    );
    app.handle_action(InputAction::Undo, &ctx);
    let _ = wait_until_idle(&ctx, &mut app, 20);
    assert_eq!(n_blocks(&app), 1, "one undo step");
}

#[test]
fn a_mirror_can_replace_the_original_and_a_polar_ring_takes_its_axis_from_an_edge() {
    let ctx = egui::Context::default();
    let mut app = app_with_open_fixture(&ctx);
    select_everything(&mut app);
    app.handle_action(InputAction::Replicate(ReplicateKind::Mirror), &ctx);
    let window = app.replicate_window.as_mut().unwrap();
    window.point = DVec3::ZERO;
    window.removes_original = true;
    run_frames_from(&ctx, &mut app, 10, 2);
    app.apply_replicate_window();
    assert_eq!(n_blocks(&app), 1);
    let model = &app.document().unwrap().model;
    let min_x = model
        .iter_vertices()
        .map(|(_, v)| v.world_position.x)
        .fold(f64::INFINITY, f64::min);
    assert!(
        (min_x + 0.01).abs() < 1e-12,
        "the image lies on the other side: {min_x}"
    );

    let mut app = app_with_open_fixture(&ctx);
    let axis = points_at(&app, &[DVec3::ZERO, DVec3::new(0.0, 0.0, 0.01)]);
    select_everything(&mut app);
    app.selection
        .add(ElementKind::Line, &crate::selection::element_key(&axis));
    app.handle_action(InputAction::Replicate(ReplicateKind::Polar), &ctx);
    let window = app.replicate_window.as_ref().unwrap();
    assert_eq!(
        window
            .axis_edge
            .map(|(a, b)| crate::selection::element_key(&[a, b])),
        Some(crate::selection::element_key(&axis))
    );
    assert_eq!(window.copies, 3);
    run_frames_from(&ctx, &mut app, 10, 2);
    app.apply_replicate_window();
    assert_eq!(n_blocks(&app), 4, "a closed ring of four around the edge");
    let model = &app.document().unwrap().model;
    let internal = model
        .iter_faces()
        .filter(|(id, _)| model.is_face_internal(*id))
        .count();
    assert_eq!(internal, 4);
}

#[test]
fn merge_points_merges_into_one_and_refuses_flattening_a_block() {
    let ctx = egui::Context::default();
    let mut app = app_with_open_fixture(&ctx);
    let two = points_at(&app, &[DVec3::ZERO, DVec3::new(0.01, 0.0, 0.0)]);
    app.select_explicitly(ElementKind::Point, &[vec![two[0]], vec![two[1]]]);
    app.handle_action(InputAction::MergePoints, &ctx);
    app.merge_window.as_mut().unwrap().how = 1;
    run_frames_from(&ctx, &mut app, 10, 2);
    app.apply_merge_window();
    assert_eq!(app.document().unwrap().model.iter_vertices().count(), 7);
    assert_eq!(app.selection.points().len(), 1);

    let mut app = app_with_open_fixture(&ctx);
    let bottom = points_at(
        &app,
        &[
            DVec3::ZERO,
            DVec3::new(0.01, 0.0, 0.0),
            DVec3::new(0.01, 0.01, 0.0),
            DVec3::new(0.0, 0.01, 0.0),
        ],
    );
    let keys: Vec<Vec<mesh_model::VertexId>> = bottom.iter().map(|p| vec![*p]).collect();
    app.select_explicitly(ElementKind::Point, &keys);
    app.handle_action(InputAction::MergePoints, &ctx);
    app.apply_merge_window();
    assert!(app.merge_window.is_some(), "refused, the window stays");
    assert_eq!(app.document().unwrap().model.iter_vertices().count(), 8);
}

#[test]
fn the_handles_move_the_axis_point_and_turn_its_direction() {
    let ctx = egui::Context::default();
    let mut app = app_with_open_fixture(&ctx);
    select_everything(&mut app);
    app.handle_action(InputAction::Replicate(ReplicateKind::Polar), &ctx);
    run_frames_from(&ctx, &mut app, 10, 2);
    let (point, _) = app.replicate_handles().unwrap();
    let start = app.replicate_window.as_ref().unwrap().point;
    let from = screen_of(&app, point);
    drag(
        &ctx,
        &mut app,
        egui::PointerButton::Primary,
        from,
        from + egui::vec2(60.0, 0.0),
        |_| {},
    );
    let window = app.replicate_window.as_ref().unwrap();
    assert!(window.point.distance(start) > 1e-6, "the point moved");
    assert_eq!(window.direction.vector(), DVec3::Z, "the direction stayed");
    assert!(
        app.selection.points().len() == 8,
        "the drag did not touch the selection"
    );

    // A fresh app for the second drag: the frames' clock starts again.
    let ctx = egui::Context::default();
    let mut app = app_with_open_fixture(&ctx);
    select_everything(&mut app);
    app.handle_action(InputAction::Replicate(ReplicateKind::Polar), &ctx);
    run_frames_from(&ctx, &mut app, 10, 2);
    let (_, tip) = app.replicate_handles().unwrap();
    let from = screen_of(&app, tip);
    drag(
        &ctx,
        &mut app,
        egui::PointerButton::Primary,
        from,
        from + egui::vec2(0.0, 80.0),
        |_| {},
    );
    let direction = app.replicate_window.as_ref().unwrap().direction.vector();
    assert!(
        direction.distance(DVec3::Z) > 0.05,
        "the tip turned it: {direction}"
    );
    assert!((direction.length() - 1.0).abs() < 1e-9);
}

#[test]
fn a_region_row_lights_up_its_blocks() {
    let ctx = egui::Context::default();
    let mut app = app_with_open_fixture(&ctx);
    let model = &app.document().unwrap().model;
    assert!(!app.scene.highlight_of_region(model, None).is_empty());
    assert!(
        app.scene
            .highlight_of_region(model, Some("nothing"))
            .is_empty()
    );
    app.handle_legend_event(
        crate::viewport::scene::legend::LegendEvent::HoverRegion(None),
        false,
    );
    assert_eq!(app.legend_hover, Some(None));
    run_frames_from(&ctx, &mut app, 10, 1);
    assert_eq!(
        app.legend_hover, None,
        "taken for one frame, set again while hovered"
    );
}
