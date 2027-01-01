//! The edge tools: Mesh > Edge shape, the handles, the edge editor's
//! shape, copying to the matching edges and projecting.

use crate::input::shortcuts::InputAction;
use crate::selection::ElementKind;
use crate::selection::SelectionFilter;
use mesh_model::LineShape;

use super::*;
use crate::input::shortcuts::EdgeShapeChoice;
use text_src::Message;

/// The variant_units cube with its edge 0 → 1 picked; the edge's ends.
fn app_with_picked_edge(
    ctx: &egui::Context,
) -> (ViewportApp, mesh_model::VertexId, mesh_model::VertexId) {
    let mut app = app_with_open_fixture(ctx);
    let corners = app
        .document()
        .unwrap()
        .model
        .iter_blocks()
        .next()
        .unwrap()
        .1
        .vertices;
    let (a, b) = (corners[0], corners[1]);
    app.select_explicitly(ElementKind::Line, &[crate::selection::element_key(&[a, b])]);
    run_frames_from(ctx, &mut app, 10, 1);
    (app, a, b)
}

fn shape_of(app: &ViewportApp, a: mesh_model::VertexId, b: mesh_model::VertexId) -> LineShape {
    crate::editing::edge_shapes::edge_shape(&app.document().unwrap().model, a, b)
        .unwrap()
        .2
}

#[test]
fn arc_from_the_menu_bulges_out_and_its_handle_drags_it_in_one_undo_step() {
    let ctx = egui::Context::default();
    let (mut app, a, b) = app_with_picked_edge(&ctx);
    app.handle_action(InputAction::SetEdgeShape(EdgeShapeChoice::Arc), &ctx);
    let LineShape::ArcThroughPoint(point) = shape_of(&app, a, b) else {
        panic!("an arc through a point");
    };
    let model = &app.document().unwrap().model;
    let (pa, pb) = (
        model.vertex(a).unwrap().world_position,
        model.vertex(b).unwrap().world_position,
    );
    let middle_of_cube = model
        .iter_vertices()
        .map(|(_, v)| v.world_position)
        .sum::<DVec3>()
        / 8.0;
    assert!(
        (point - (pa + pb) / 2.0).dot((pa + pb) / 2.0 - middle_of_cube) > 0.0,
        "it bulges away from the block"
    );
    assert_eq!(
        app.history
            .edits
            .labels()
            .last()
            .map(Message::resolve)
            .as_deref(),
        Some("Edge shape: Arc")
    );
    let n_steps = app.history.edits.labels().len();

    // Drag the diamond 30 px to the right in the select tool: it slides along the arc,
    // which keeps its circle.
    run_frames_from(&ctx, &mut app, 20, 2);
    let from = screen_of(&app, point);
    drag(
        &ctx,
        &mut app,
        egui::PointerButton::Primary,
        from,
        from + egui::vec2(30.0, 0.0),
        |_| {},
    );
    let LineShape::ArcThroughPoint(moved) = shape_of(&app, a, b) else {
        panic!("still an arc");
    };
    assert!(moved.distance(point) > 1e-6, "the handle slid");
    let circle = |through: DVec3| {
        mesh_model::arc_geometry(pa, pb, &LineShape::ArcThroughPoint(through)).unwrap()
    };
    let (before, after) = (circle(point), circle(moved));
    assert!(
        before.centre.distance(after.centre) < 1e-9 && (before.radius - after.radius).abs() < 1e-9
    );
    assert!(app.history.edits.labels().len() > n_steps);
    assert_eq!(
        app.history
            .edits
            .labels()
            .last()
            .map(Message::resolve)
            .as_deref(),
        Some("Shape edge")
    );
    assert_eq!(
        app.pick.selection.control_points().len(),
        1,
        "the dragged control point is picked"
    );
    app.handle_action(InputAction::Undo, &ctx);
    let _ = wait_until_idle(&ctx, &mut app, 200);
    assert_eq!(shape_of(&app, a, b), LineShape::ArcThroughPoint(point));
}

#[test]
fn control_points_are_picked_by_click_and_box_and_moved_by_the_move_tool_under_its_lock() {
    let ctx = egui::Context::default();
    let (mut app, a, b) = app_with_picked_edge(&ctx);
    app.handle_action(InputAction::SetEdgeShape(EdgeShapeChoice::Spline), &ctx);
    run_frames_from(&ctx, &mut app, 20, 2);
    let LineShape::Spline(points) = shape_of(&app, a, b) else {
        panic!("a spline");
    };
    // A click on the middle diamond picks it alone.
    let at = screen_of(&app, points[1]);
    click(&ctx, &mut app, 30, at);
    let picked: Vec<_> = app
        .pick
        .selection
        .control_points()
        .iter()
        .copied()
        .collect();
    assert_eq!(picked, [crate::selection::ControlPoint::new(a, b, 1)]);
    assert!(app.pick.selection.points().is_empty());
    assert_eq!(
        app.resting_pivot(),
        Some(points[1]),
        "the pivot is the control point"
    );
    // A box around all three takes them (the handles stay shown through the picked one).
    app.pick.mouse_tool = MouseTool::Box(BoxMode::Replace);
    let corners: Vec<egui::Pos2> = points.iter().map(|p| screen_of(&app, *p)).collect();
    let area = egui::Rect::from_points(&corners).expand(8.0);
    let frame = drag_held(
        &ctx,
        &mut app,
        40,
        area.min,
        area.max,
        egui::Modifiers::NONE,
    );
    assert_eq!(
        app.pick.selection.control_points().len(),
        3,
        "the box takes them all"
    );
    // The move tool moves the picked one along x only with X locked.
    app.pick.mouse_tool = MouseTool::Select;
    let at = screen_of(&app, points[1]);
    click(&ctx, &mut app, frame, at);
    run_frame_with(
        &ctx,
        &mut app,
        frame + 2,
        vec![key_press(egui::Key::M, egui::Modifiers::NONE)],
    );
    run_frame_with(
        &ctx,
        &mut app,
        frame + 3,
        vec![key_press(egui::Key::X, egui::Modifiers::NONE)],
    );
    // Away from the gizmo, whose handles bring their own locks.
    let from = free_spot(&app);
    drag_held(
        &ctx,
        &mut app,
        frame + 4,
        from,
        from + egui::vec2(25.0, 20.0),
        egui::Modifiers::NONE,
    );
    let LineShape::Spline(moved) = shape_of(&app, a, b) else {
        panic!("a spline");
    };
    let shift = moved[1] - points[1];
    assert!(shift.x.abs() > 1e-9, "moved along x");
    assert!(shift.y.abs() < 1e-12 && shift.z.abs() < 1e-12, "{shift}");
    assert_eq!(
        (moved[0], moved[2]),
        (points[0], points[2]),
        "only the picked one"
    );
    assert_eq!(
        app.history
            .edits
            .labels()
            .last()
            .map(Message::resolve)
            .as_deref(),
        Some("Shape edge")
    );
    // Delete takes it out of the spline.
    app.handle_action(InputAction::DeleteSelection, &ctx);
    let LineShape::Spline(left) = shape_of(&app, a, b) else {
        panic!("a spline");
    };
    assert_eq!(left.len(), 2);
}

#[test]
fn a_spline_from_the_menu_takes_three_points_and_straight_takes_them_away() {
    let ctx = egui::Context::default();
    let (mut app, a, b) = app_with_picked_edge(&ctx);
    app.handle_action(InputAction::SetEdgeShape(EdgeShapeChoice::Spline), &ctx);
    let LineShape::Spline(points) = shape_of(&app, a, b) else {
        panic!("a spline");
    };
    assert_eq!(points.len(), 3);
    app.handle_action(InputAction::SetEdgeShape(EdgeShapeChoice::Straight), &ctx);
    assert_eq!(shape_of(&app, a, b), LineShape::Straight);
}

#[test]
fn edit_edge_sets_the_shape_and_copies_it_to_the_matching_edges() {
    let ctx = egui::Context::default();
    let (mut app, a, b) = app_with_picked_edge(&ctx);
    app.handle_action(InputAction::EditEdge, &ctx);
    run_frames_from(&ctx, &mut app, 11, 1);
    let model = app.document().unwrap().model.clone();
    let window = app.windows.edge.as_mut().expect("open");
    let (start, end) = (window.start, window.end);
    let p = |id| model.vertex(id).unwrap().world_position;
    let place = super::super::edge_shape_fields::EdgePlace {
        start: p(start),
        end: p(end),
        side: DVec3::Y,
    };
    let middle = (p(start) + p(end)) / 2.0;
    let wanted = LineShape::ArcThroughPoint(middle - DVec3::Y * 0.002);
    window.shape = super::super::edge_shape_fields::ShapeFields::of(&place, &wanted, 0.001);
    window.copies_to_matching = true;
    app.apply_edge_window();
    assert!(app.windows.edge.is_none());
    let (a2, b2) = if start == a { (a, b) } else { (b, a) };
    assert!(matches!(
        shape_of(&app, a2, b2),
        LineShape::ArcThroughPoint(_)
    ));
    let n_arcs = app
        .document()
        .unwrap()
        .model
        .iter_lines()
        .filter(|(_, l)| matches!(l.shape, LineShape::ArcThroughPoint(_)))
        .count();
    assert_eq!(n_arcs, 4, "the edge and its three matching edges");
    assert_eq!(
        app.history
            .edits
            .labels()
            .last()
            .map(Message::resolve)
            .as_deref(),
        Some("Edit edge"),
        "one step"
    );
    assert!(
        app.notice_text().unwrap().contains("3 matching edges"),
        "{:?}",
        app.notice_text()
    );
}

#[test]
fn the_check_finds_an_arc_point_on_the_edge_line() {
    let ctx = egui::Context::default();
    let (mut app, a, b) = app_with_picked_edge(&ctx);
    let model = &app.document().unwrap().model;
    let middle =
        (model.vertex(a).unwrap().world_position + model.vertex(b).unwrap().world_position) / 2.0;
    let command = crate::editing::edge_shapes::command_to_set_shape(
        model,
        a,
        b,
        &LineShape::ArcThroughPoint(middle),
    )
    .unwrap();
    change_file(&mut app, vec![command]);
    let reports = crate::project::check_reports(&app.document().unwrap().model);
    assert!(
        reports
            .iter()
            .any(|r| r.severity == Severity::Error
                && r.message.to_string().contains("lies on the line")),
        "{reports:?}"
    );
}

#[test]
fn project_asks_for_geometry_and_projects_the_picked_edges() {
    let ctx = egui::Context::default();
    let mut app = ViewportApp::default();
    assert!(app.open_path(&Path::new(FIXTURES).join("master.blockMeshDict")));
    run_frames(&ctx, &mut app, 3);
    let (a, b) = app
        .document()
        .unwrap()
        .model
        .iter_lines()
        .find(|(_, l)| l.shape == LineShape::Straight)
        .map(|(_, l)| (l.start, l.end))
        .unwrap();
    app.select_explicitly(ElementKind::Line, &[crate::selection::element_key(&[a, b])]);
    app.handle_action(InputAction::SetEdgeShape(EdgeShapeChoice::Project), &ctx);
    let window = app
        .edge_tools
        .project_window
        .as_ref()
        .expect("the Project edges window opens");
    let first = window.first.clone();
    assert!(!first.is_empty(), "the first geometry is preset");
    app.apply_project_window();
    assert_eq!(shape_of(&app, a, b), LineShape::Project(vec![first]));
}

#[test]
fn diamonds_show_on_one_edge_only_and_a_box_with_a_point_takes_just_the_point() {
    let ctx = egui::Context::default();
    let (mut app, a, b) = app_with_picked_edge(&ctx);
    app.handle_action(InputAction::SetEdgeShape(EdgeShapeChoice::Spline), &ctx);
    run_frames_from(&ctx, &mut app, 20, 2);
    assert_eq!(app.edges_with_handles().len(), 1);
    let corners = app
        .document()
        .unwrap()
        .model
        .iter_blocks()
        .next()
        .unwrap()
        .1
        .vertices;
    app.pick.selection.add(
        ElementKind::Line,
        &crate::selection::element_key(&[corners[3], corners[2]]),
    );
    assert!(
        app.edges_with_handles().is_empty(),
        "two picked edges show none"
    );
    app.select_explicitly(ElementKind::Line, &[crate::selection::element_key(&[a, b])]);
    run_frames_from(&ctx, &mut app, 30, 2);
    let LineShape::Spline(points) = shape_of(&app, a, b) else {
        panic!("a spline");
    };
    // A box over the start point and the first diamond.
    app.pick.filter = SelectionFilter::Only(ElementKind::Point);
    app.view.options.mode = crate::viewport::scene::DisplayMode::XRay;
    app.pick.mouse_tool = MouseTool::Box(BoxMode::Replace);
    let start = app
        .document()
        .unwrap()
        .model
        .vertex(a)
        .unwrap()
        .world_position;
    let area =
        egui::Rect::from_points(&[screen_of(&app, start), screen_of(&app, points[0])]).expand(6.0);
    drag_held(
        &ctx,
        &mut app,
        40,
        area.min,
        area.max,
        egui::Modifiers::NONE,
    );
    assert!(
        app.pick.selection.points().contains(&a),
        "the point is taken"
    );
    assert!(
        app.pick.selection.control_points().is_empty(),
        "the diamond is not"
    );
}
