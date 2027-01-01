//! Replicate and Merge points.

use super::*;
use crate::input::shortcuts::InputAction;
use crate::input::shortcuts::ReplicateKind;
use crate::selection::ElementKind;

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
    let window = app.windows.replicate.as_mut().unwrap();
    assert!(window.is_one_instance);
    window.copies = 3;
    app.apply_replicate_window();
    assert!(app.windows.replicate.is_none());
    assert_eq!(n_blocks(&app), 4);
    assert_eq!(
        app.document().unwrap().model.iter_vertices().count(),
        8 + 3 * 4,
        "neighbouring copies share a face"
    );
    assert_eq!(
        app.pick.selection.explicit(ElementKind::Block).len(),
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
    let window = app.windows.replicate.as_mut().unwrap();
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
    app.pick
        .selection
        .add(ElementKind::Line, &crate::selection::element_key(&axis));
    app.handle_action(InputAction::Replicate(ReplicateKind::Polar), &ctx);
    let window = app.windows.replicate.as_ref().unwrap();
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
    app.windows.merge.as_mut().unwrap().how = 1;
    run_frames_from(&ctx, &mut app, 10, 2);
    app.apply_merge_window();
    assert_eq!(app.document().unwrap().model.iter_vertices().count(), 7);
    assert_eq!(app.pick.selection.points().len(), 1);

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
    assert!(app.windows.merge.is_some(), "refused, the window stays");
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
    let start = app.windows.replicate.as_ref().unwrap().point;
    let from = screen_of(&app, point);
    drag(
        &ctx,
        &mut app,
        egui::PointerButton::Primary,
        from,
        from + egui::vec2(60.0, 0.0),
        |_| {},
    );
    let window = app.windows.replicate.as_ref().unwrap();
    assert!(window.point.distance(start) > 1e-6, "the point moved");
    assert_eq!(window.direction.vector(), DVec3::Z, "the direction stayed");
    assert!(
        app.pick.selection.points().len() == 8,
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
    let direction = app.windows.replicate.as_ref().unwrap().direction.vector();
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
    assert_eq!(app.pick.legend_region, Some(None));
    run_frames_from(&ctx, &mut app, 10, 1);
    assert_eq!(
        app.pick.legend_region, None,
        "taken for one frame, set again while hovered"
    );
}

/// A core of 6 × 10 cells and an outer block on its 10-cell side, written to a scratch
/// case and opened.
fn app_with_core_and_outer(ctx: &egui::Context) -> ViewportApp {
    let path = scratch_folder("core-and-outer").join("system/blockMeshDict");
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(
        &path,
        "FoamFile { version 2.0; format ascii; class dictionary; object blockMeshDict; }
        vertices ((0 0 0) (1 0 0) (1 1 0) (0 1 0) (0 0 1) (1 0 1) (1 1 1) (0 1 1)
            (2 0 0) (2 1 0) (2 0 1) (2 1 1));
        blocks (hex (0 1 2 3 4 5 6 7) (6 10 1) simpleGrading (1 1 1)
                hex (1 8 9 2 5 10 11 6) (3 10 1) simpleGrading (1 1 1));",
    )
    .unwrap();
    let mut app = ViewportApp::default();
    assert!(app.open_path(&path));
    app.messages.panel.is_open = false;
    run_frames(ctx, &mut app, 6);
    app
}

#[test]
fn a_mirror_onto_other_cell_counts_asks_first_and_then_resolves() {
    let ctx = egui::Context::default();
    let mut app = app_with_core_and_outer(&ctx);
    let outer = app
        .document()
        .unwrap()
        .model
        .iter_blocks()
        .nth(1)
        .unwrap()
        .1
        .vertices;
    app.select_explicitly(ElementKind::Block, &[crate::selection::element_key(&outer)]);
    app.handle_action(InputAction::Replicate(ReplicateKind::Mirror), &ctx);
    let window = app.windows.replicate.as_mut().unwrap();
    window.point = DVec3::ZERO;
    window.direction =
        super::super::replicate_window::DirectionChoice::Typed(DVec3::new(1.0, -1.0, 0.0));
    run_frames_from(&ctx, &mut app, 10, 2);
    app.apply_replicate_window();
    assert_eq!(n_blocks(&app), 2, "nothing applied yet");
    let window = app
        .windows
        .replicate
        .as_ref()
        .expect("the window stays open");
    assert_eq!(window.mismatches.len(), 1, "it lists the face");
    run_frames_from(&ctx, &mut app, 20, 2);
    app.apply_replicate_window_resolving(crate::editing::replicate::JoinChoice::AdaptCopy);
    assert!(app.windows.replicate.is_none());
    assert_eq!(n_blocks(&app), 3);
    let model = &app.document().unwrap().model;
    assert_eq!(model.iter_blocks().next().unwrap().1.cells, [6, 10, 1]);
    let copy = model.iter_blocks().nth(2).unwrap().1;
    assert!(
        copy.cells.contains(&6),
        "the copy took the core's 6: {:?}",
        copy.cells
    );
    // The mirror across a 45° plane leaves no rounding dust in the written dictionary.
    use dialects::Dialect as _;
    let written = dialects::openfoam14::OpenFoam14
        .write(model, &dialects::ExportOptions::default())
        .unwrap()
        .text;
    let longest_number = written
        .split(|c: char| !(c.is_ascii_digit() || c == '.'))
        .map(|n| n.chars().filter(char::is_ascii_digit).count())
        .max()
        .unwrap_or(0);
    assert!(longest_number <= 12, "{written}");
    // One undo step takes the copy and its counts back.
    app.handle_action(InputAction::Undo, &ctx);
    let _ = wait_until_idle(&ctx, &mut app, 40);
    assert_eq!(n_blocks(&app), 2);
}

#[test]
fn the_polar_axis_is_picked_from_an_edge_clicked_in_the_view() {
    let ctx = egui::Context::default();
    let mut app = app_with_open_fixture(&ctx);
    select_everything(&mut app);
    app.handle_action(InputAction::Replicate(ReplicateKind::Polar), &ctx);
    app.windows.replicate.as_mut().unwrap().is_picking_axis = true;
    assert!(app.is_picking_pattern_axis());

    // A click on nothing leaves it waiting.
    app.pick_pattern_axis(None);
    assert!(app.is_picking_pattern_axis());

    // A click on an edge along x through (0, 0.01, 0) takes its line as the axis.
    let edge = points_at(
        &app,
        &[DVec3::new(0.0, 0.01, 0.0), DVec3::new(0.01, 0.01, 0.0)],
    );
    let hovered = crate::viewport::scene::Hovered::Line(crate::viewport::scene::HoveredLine {
        ends: (edge[0], edge[1]),
    });
    app.pick_pattern_axis(Some(&hovered));
    let window = app.windows.replicate.as_ref().unwrap();
    assert!(!window.is_picking_axis, "picking ends");
    assert_eq!(window.direction.vector(), DVec3::X);
    assert_eq!(window.point, DVec3::new(0.0, 0.01, 0.0));
    assert!(window.axis_edge.is_some());
}
