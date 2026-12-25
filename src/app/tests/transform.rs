//! The move tool: drags, locks, the pivot, the tool dialog, snapping and stacks.

use super::*;
use text_src::Message;

#[test]
fn a_move_drag_follows_the_cursor_in_the_view_plane_and_is_one_undo_step() {
    let ctx = egui::Context::default();
    let (mut app, id, start) = app_moving_first_point(&ctx);
    let from = free_spot(&app);
    let to = from + egui::vec2(60.0, -20.0);
    let mut is_shown_while_dragging = false;
    drag(
        &ctx,
        &mut app,
        egui::PointerButton::Primary,
        from,
        to,
        |app| {
            is_shown_while_dragging |= position_of(app, id) != start;
        },
    );
    assert!(
        is_shown_while_dragging,
        "the model shows the move during the drag"
    );
    let moved = position_of(&app, id);
    let on_screen = screen_of(&app, moved) - screen_of(&app, start);
    assert!(
        (on_screen - egui::vec2(60.0, -20.0)).length() < 0.5,
        "the point follows the cursor: {on_screen:?}"
    );
    let camera = app.panes.main();
    assert!(
        (camera.world_to_view(moved).z - camera.world_to_view(start).z).abs() < 1e-9,
        "no movement in depth"
    );
    assert_eq!(
        app.history.labels().last().map(Message::resolve).as_deref(),
        Some("Move points")
    );
    assert!(app.is_modified());
    tap_and_wait(&ctx, &mut app, 300, egui::Key::Z, egui::Modifiers::COMMAND);
    assert_eq!(position_of(&app, id), start);
}

#[test]
fn x_locks_the_move_to_the_x_axis_and_esc_cancels_a_drag_then_leaves_the_tool() {
    let ctx = egui::Context::default();
    let (mut app, id, start) = app_moving_first_point(&ctx);
    run_frame_with(
        &ctx,
        &mut app,
        11,
        vec![key_press(egui::Key::X, egui::Modifiers::NONE)],
    );
    assert!(
        app.selection_status_text(false)
            .starts_with("Tool: Move (X axis): ")
    );
    let from = free_spot(&app);
    drag(
        &ctx,
        &mut app,
        egui::PointerButton::Primary,
        from,
        from + egui::vec2(50.0, 40.0),
        |_| {},
    );
    let shift = position_of(&app, id) - start;
    assert!(shift.x.abs() > 0.0);
    assert!(shift.y.abs() < 1e-12 && shift.z.abs() < 1e-12, "{shift:?}");

    let moved = position_of(&app, id);
    let press = |pressed| egui::Event::PointerButton {
        pos: from,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: egui::Modifiers::NONE,
    };
    run_frame_with(
        &ctx,
        &mut app,
        200,
        vec![egui::Event::PointerMoved(from), press(true)],
    );
    for k in 1..=4 {
        let at = from + egui::vec2(10.0 * k as f32, 0.0);
        run_frame_with(&ctx, &mut app, 200 + k, vec![egui::Event::PointerMoved(at)]);
    }
    assert_ne!(position_of(&app, id), moved, "dragging");
    run_frame_with(
        &ctx,
        &mut app,
        205,
        vec![key_press(egui::Key::Escape, egui::Modifiers::NONE)],
    );
    assert_eq!(position_of(&app, id), moved, "Esc takes the drag back");
    assert_eq!(app.mouse_tool, MouseTool::Move, "and stays in the tool");
    run_frame_with(&ctx, &mut app, 206, vec![press(false)]);
    assert_eq!(position_of(&app, id), moved);
    run_frame_with(
        &ctx,
        &mut app,
        207,
        vec![key_press(egui::Key::Escape, egui::Modifiers::NONE)],
    );
    assert_eq!(app.mouse_tool, MouseTool::Select);
    assert_eq!(
        app.transform.constraint,
        crate::editing::TransformConstraint::Free,
        "leaving the tool forgets the lock"
    );
}

#[test]
fn the_dialog_moves_by_a_delta_or_to_a_position_in_the_dictionary_units() {
    let ctx = egui::Context::default();
    let (mut app, id, start) = app_moving_first_point(&ctx);
    assert_eq!(
        app.document().unwrap().model.settings().scaling,
        mesh_model::Scaling::Units("mm".to_string())
    );
    app.commit_dialog_value(0, "2");
    assert!((position_of(&app, id) - (start + DVec3::X * 0.002)).length() < 1e-12);
    app.transform.dialog.is_absolute = true;
    app.commit_dialog_value(1, "7,5");
    assert!((position_of(&app, id).y - 0.0075).abs() < 1e-12);
    let labels = app.history.labels();
    assert_eq!(
        labels[labels.len() - 2..]
            .iter()
            .map(Message::resolve)
            .collect::<Vec<_>>(),
        ["Move points", "Move points"]
    );

    run_frames_from(&ctx, &mut app, 20, 2);
    run_frame_with(
        &ctx,
        &mut app,
        22,
        vec![key_press(egui::Key::Tab, egui::Modifiers::NONE)],
    );
    run_frames_from(&ctx, &mut app, 23, 1);
    assert!(
        ctx.memory(|m| m.has_focus(crate::app::tool_dialog::field_id(0))),
        "Tab enters the dialog at x"
    );
    run_frame_with(
        &ctx,
        &mut app,
        24,
        vec![key_press(egui::Key::Escape, egui::Modifiers::NONE)],
    );
    run_frames_from(&ctx, &mut app, 25, 1);
    assert!(!ctx.memory(|m| m.has_focus(crate::app::tool_dialog::field_id(0))));
    assert_eq!(
        app.mouse_tool,
        MouseTool::Move,
        "the first Esc only leaves the dialog"
    );
}

#[test]
fn a_placed_pivot_moves_nothing_and_resets_when_the_selection_changes() {
    let ctx = egui::Context::default();
    let mut app = app_with_open_fixture(&ctx);
    let ids: Vec<mesh_model::VertexId> = app
        .document()
        .unwrap()
        .model
        .iter_vertices()
        .take(2)
        .map(|(id, _)| id)
        .collect();
    app.select_explicitly(
        ElementKind::Point,
        &ids.iter().map(|id| vec![*id]).collect::<Vec<_>>(),
    );
    let midpoint = (position_of(&app, ids[0]) + position_of(&app, ids[1])) / 2.0;
    run_frame_with(
        &ctx,
        &mut app,
        10,
        vec![key_press(egui::Key::M, egui::Modifiers::NONE)],
    );
    run_frame_with(
        &ctx,
        &mut app,
        11,
        vec![key_press(egui::Key::P, egui::Modifiers::NONE)],
    );
    assert_eq!(app.transform_pivot(), Some(midpoint));
    assert!(
        app.selection_status_text(false)
            .starts_with("Tool: Move pivot: ")
    );
    app.transform.dialog.is_absolute = true;
    app.commit_dialog_value(2, "40");
    assert!((app.transform_pivot().unwrap().z - 0.04).abs() < 1e-12);
    assert!(!app.is_modified(), "moving the pivot changes no point");

    run_frame_with(
        &ctx,
        &mut app,
        12,
        vec![key_press(egui::Key::P, egui::Modifiers::NONE)],
    );
    app.transform.dialog.is_absolute = false;
    app.commit_dialog_value(0, "1");
    assert!(
        (app.transform_pivot().unwrap().x - (midpoint.x + 0.001)).abs() < 1e-12,
        "the placed pivot moves with the selection"
    );
    app.select_explicitly(ElementKind::Point, &[vec![ids[0]]]);
    run_frames_from(&ctx, &mut app, 13, 1);
    assert_eq!(
        app.transform_pivot(),
        Some(position_of(&app, ids[0])),
        "a new selection has its own midpoint again"
    );
}

#[test]
fn ctrl_snaps_a_point_exactly_onto_another_and_the_stack_opens_a_disc() {
    let ctx = egui::Context::default();
    let mut app = app_with_open_fixture(&ctx);
    let [(moving, from), (target, at)] = two_points(&ctx, &app);
    app.select_explicitly(ElementKind::Point, &[vec![moving]]);
    run_frame_with(
        &ctx,
        &mut app,
        10,
        vec![key_press(egui::Key::M, egui::Modifiers::NONE)],
    );
    let frame = drag_held(
        &ctx,
        &mut app,
        11,
        from,
        at + egui::vec2(4.0, -3.0),
        egui::Modifiers::COMMAND,
    );
    assert_eq!(
        position_of(&app, moving),
        position_of(&app, target),
        "bit for bit the same position"
    );
    let stack = app
        .scene
        .stacks()
        .iter()
        .position(|s| s.kind == ElementKind::Point)
        .expect("the two points form a stack");
    assert_eq!(
        app.scene.stacks()[stack].members,
        [vec![moving.min(target)], vec![moving.max(target)]]
    );

    run_frame_with(
        &ctx,
        &mut app,
        frame,
        vec![key_press(egui::Key::Escape, egui::Modifiers::NONE)],
    );
    run_frames_from(&ctx, &mut app, frame + 1, 2);
    let ring = app
        .scene
        .stack_mark(PaneId::Main.index(), stack)
        .expect("the ring is drawn");
    let mut frame = frame + 3;
    for _ in 0..10 {
        run_frame_with(&ctx, &mut app, frame, vec![egui::Event::PointerMoved(ring)]);
        frame += 1;
    }
    assert!(app.stack_disc.open.is_none(), "not before 0.8 s");
    for _ in 0..12 {
        run_frame_with(&ctx, &mut app, frame, vec![egui::Event::PointerMoved(ring)]);
        frame += 1;
    }
    let open = app.stack_disc.open.clone().expect("the disc opens");
    let second = open.member_position(1);
    click(&ctx, &mut app, frame, second);
    assert_eq!(
        app.selection.points().iter().copied().collect::<Vec<_>>(),
        [moving.max(target)],
        "the clicked member is selected"
    );
    assert!(
        app.stack_disc.open.is_none(),
        "a plain click closes the disc"
    );
}

#[test]
fn with_an_axis_lock_ctrl_snaps_to_the_grid_of_that_axis() {
    let ctx = egui::Context::default();
    let (mut app, id, start) = app_moving_first_point(&ctx);
    run_frame_with(
        &ctx,
        &mut app,
        11,
        vec![key_press(egui::Key::X, egui::Modifiers::NONE)],
    );
    let from = free_spot(&app);
    drag_held(
        &ctx,
        &mut app,
        12,
        from,
        from + egui::vec2(47.0, 13.0),
        egui::Modifiers::COMMAND,
    );
    let moved = position_of(&app, id);
    let step = app.grid_step_at(app.panes.main(), start);
    assert!(moved.x != start.x);
    assert!(
        crate::editing::snap::is_multiple_of(moved.x, step),
        "x = {} on a grid of {step}",
        moved.x
    );
    assert_eq!((moved.y, moved.z), (start.y, start.z));
    let step_in_mm = step / 0.001;
    let decade = 10f64.powf(step_in_mm.log10().floor());
    assert!(
        [1.0, 5.0]
            .iter()
            .any(|m| (step_in_mm / decade - m).abs() < 1e-9),
        "a step of 1, ½ or ⅒ in the file's units: {step_in_mm}"
    );
}

#[test]
fn while_the_pivot_is_edited_only_move_is_open_to_it() {
    let ctx = egui::Context::default();
    let mut app = app_with_open_fixture(&ctx);
    app.handle_action(InputAction::SelectAll, &ctx);
    app.handle_action(InputAction::ToggleMoveTool, &ctx);
    assert!(app.is_action_enabled(InputAction::TogglePivotEditing));
    app.handle_action(InputAction::TogglePivotEditing, &ctx);
    assert!(app.transform.is_pivot_editing);
    assert!(app.is_action_enabled(InputAction::ToggleMoveTool));
    for action in [
        InputAction::ToggleRotateTool,
        InputAction::ToggleScaleTool,
        InputAction::ToggleSubdivideTool,
    ] {
        assert!(!app.is_action_enabled(action), "{action:?} greyed out");
    }
    app.handle_action(InputAction::TogglePivotEditing, &ctx);
    assert!(
        app.is_action_enabled(InputAction::ToggleRotateTool),
        "back in Geometry mode"
    );
}

#[test]
fn with_typed_values_waiting_for_apply_a_move_waits_and_applies_as_one_step() {
    let ctx = egui::Context::default();
    let mut app = app_with_open_fixture(&ctx);
    let problem = app
        .session
        .update_editing_preferences(|p| p.applies_typed_at_once = false);
    assert!(problem.is_none());
    let points: Vec<Vec<mesh_model::VertexId>> = app.scene.elements_of(ElementKind::Point);
    app.select_explicitly(ElementKind::Point, &points[..1]);
    app.handle_action(InputAction::ToggleMoveTool, &ctx);
    run_frames_from(&ctx, &mut app, 10, 3);
    let id = points[0][0];
    let before = app
        .document()
        .unwrap()
        .model
        .vertex(id)
        .unwrap()
        .world_position;
    let steps = app.history.labels().len();
    // Typed into x and y, as Tab would leave them.
    app.transform.dialog.pending = [Some("2".into()), Some("3".into()), None];
    app.transform.dialog.pending_for = Some(crate::viewport::gizmos::transform::GizmoKind::Move);
    run_frames_from(&ctx, &mut app, 13, 3);
    assert_eq!(
        app.document()
            .unwrap()
            .model
            .vertex(id)
            .unwrap()
            .world_position,
        before,
        "nothing moves before Apply"
    );
    app.apply_pending_dialog_values();
    let factor = app.metres_per_unit();
    let after = app
        .document()
        .unwrap()
        .model
        .vertex(id)
        .unwrap()
        .world_position;
    assert!((after - before - DVec3::new(2.0, 3.0, 0.0) * factor).length() < 1e-12);
    assert_eq!(app.history.labels().len(), steps + 1, "one step to undo");
    assert!(app.transform.dialog.pending.iter().all(Option::is_none));
}

#[test]
fn tab_after_the_last_field_reaches_apply_and_enter_applies() {
    let ctx = egui::Context::default();
    let mut app = app_with_open_fixture(&ctx);
    let _ = app
        .session
        .update_editing_preferences(|p| p.applies_typed_at_once = false);
    let points: Vec<Vec<mesh_model::VertexId>> = app.scene.elements_of(ElementKind::Point);
    app.select_explicitly(ElementKind::Point, &points[..1]);
    app.handle_action(InputAction::ToggleMoveTool, &ctx);
    run_frames_from(&ctx, &mut app, 10, 3);
    let id = points[0][0];
    let before = app
        .document()
        .unwrap()
        .model
        .vertex(id)
        .unwrap()
        .world_position;
    let mut frame = 13;
    let mut step = |app: &mut ViewportApp, events: Vec<egui::Event>| {
        run_frame_with(&ctx, app, frame, events);
        frame += 1;
        run_frame_with(&ctx, app, frame, vec![]);
        frame += 1;
    };
    // Tab into the dialog, then: 2, Tab, 3, Tab, Tab past z.
    step(
        &mut app,
        vec![key_press(egui::Key::Tab, egui::Modifiers::NONE)],
    );
    for events in [
        vec![
            egui::Event::Text("2".into()),
            key_press(egui::Key::Tab, egui::Modifiers::NONE),
        ],
        vec![
            egui::Event::Text("3".into()),
            key_press(egui::Key::Tab, egui::Modifiers::NONE),
        ],
        vec![key_press(egui::Key::Tab, egui::Modifiers::NONE)],
    ] {
        step(&mut app, events);
    }
    assert_eq!(
        app.document()
            .unwrap()
            .model
            .vertex(id)
            .unwrap()
            .world_position,
        before,
        "nothing moved yet"
    );
    let apply = app.transform.dialog.apply_id;
    assert!(
        apply.is_some() && ctx.memory(|m| m.focused()) == apply,
        "Apply has the focus"
    );
    step(
        &mut app,
        vec![key_press(egui::Key::Enter, egui::Modifiers::NONE)],
    );
    let factor = app.metres_per_unit();
    let after = app
        .document()
        .unwrap()
        .model
        .vertex(id)
        .unwrap()
        .world_position;
    assert!(
        (after - before - DVec3::new(2.0, 3.0, 0.0) * factor).length() < 1e-9,
        "moved by (2, 3, 0): {:?}",
        (after - before) / factor
    );
}

#[test]
fn tab_goes_from_field_to_field_and_applies_each_at_once() {
    let ctx = egui::Context::default();
    let mut app = app_with_open_fixture(&ctx);
    let points: Vec<Vec<mesh_model::VertexId>> = app.scene.elements_of(ElementKind::Point);
    app.select_explicitly(ElementKind::Point, &points[..1]);
    app.handle_action(InputAction::ToggleMoveTool, &ctx);
    run_frames_from(&ctx, &mut app, 10, 3);
    let id = points[0][0];
    let before = app
        .document()
        .unwrap()
        .model
        .vertex(id)
        .unwrap()
        .world_position;
    let mut frame = 13;
    let mut step = |app: &mut ViewportApp, events: Vec<egui::Event>| {
        run_frame_with(&ctx, app, frame, events);
        run_frame_with(&ctx, app, frame + 1, vec![]);
        frame += 2;
    };
    step(
        &mut app,
        vec![key_press(egui::Key::Tab, egui::Modifiers::NONE)],
    );
    step(
        &mut app,
        vec![
            egui::Event::Text("2".into()),
            key_press(egui::Key::Tab, egui::Modifiers::NONE),
        ],
    );
    assert!(
        ctx.memory(|m| m.has_focus(crate::app::tool_dialog::field_id(1))),
        "Tab from x goes to y, not further"
    );
    step(
        &mut app,
        vec![
            egui::Event::Text("3".into()),
            key_press(egui::Key::Tab, egui::Modifiers::NONE),
        ],
    );
    assert!(ctx.memory(|m| m.has_focus(crate::app::tool_dialog::field_id(2))));
    let factor = app.metres_per_unit();
    let after = app
        .document()
        .unwrap()
        .model
        .vertex(id)
        .unwrap()
        .world_position;
    assert!((after - before - DVec3::new(2.0, 3.0, 0.0) * factor).length() < 1e-9);
}
