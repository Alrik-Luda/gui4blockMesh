//! Move, Rotate, Scale and Delete as steps: adding up, following what they were given, the
//! tool and the dialog, and the file.

use super::step_tree::{
    active, app_with_tree, assert_steps_give_the_model, corners_of, draw_box, edge, exported,
    extrude, reopened, says, type_coordinate, type_depth, vertex,
};
use super::*;
use crate::app::step_moves::TypedChange;
use crate::app::step_tree::{Typed, row_id};
use crate::app::transform::{Placement, SnapMark};
use crate::editing::step_changes::{Change, MoveAlong, StepPivot, Transform};
use crate::editing::steps::{Origin, StepAction, StepOutcome, StepValue};
use crate::editing::{Axis, PointMap, TransformConstraint};
use crate::ui::number_field::{FieldInput, FieldUnit, read};
use mesh_model::VertexId;

/// Picks the block of step `index`.
pub(super) fn pick_block(app: &mut ViewportApp, index: usize) {
    let key = crate::selection::element_key(&corners_of(app, index));
    app.select_explicitly(ElementKind::Block, &[key]);
}

/// The transform of step `index`.
fn transform_of(app: &ViewportApp, index: usize) -> Transform {
    match &app.history.steps().steps()[index].action {
        StepAction::Transform(transform) => transform.as_ref().clone(),
        other => panic!("{other:?}"),
    }
}

/// Moves what is picked by `delta`, as a drag does.
fn shift(app: &mut ViewportApp, delta: DVec3) {
    app.move_selection_by(delta, Placement::Dragged, app.relation_policy());
}

/// Types `text` in field `index` of the dialog of `tool`, which shows the total.
pub(super) fn type_in_tool(app: &mut ViewportApp, tool: MouseTool, index: usize, text: &str) {
    app.mouse_tool = tool;
    app.sync_tool_step();
    let total = app.tool_total().unwrap();
    let typed = match (&total.transform.change, total.index) {
        (Change::Move { along, .. }, _) => {
            let is_to_place = matches!(along[index], MoveAlong::To(_));
            TypedChange::Distance(index, input(app, text, FieldUnit::Length), is_to_place)
        }
        (Change::Rotate { axis, .. }, Some(_)) if axis[index] == 1.0 => {
            TypedChange::Angle(input(app, text, FieldUnit::Plain))
        }
        (Change::Rotate { .. }, _) => {
            let value = input(app, text, FieldUnit::Plain);
            let value = crate::app::step_moves::step_value(&value, 1.0);
            TypedChange::Turn(total.axes.col(index), value)
        }
        (Change::Scale { .. }, _) => TypedChange::Factor(index, input(app, text, FieldUnit::Plain)),
    };
    app.take_typed_total(&total, typed);
}

fn input(app: &ViewportApp, text: &str, unit: FieldUnit) -> FieldInput {
    read(&app.field_variables(), text, unit).unwrap()
}

fn n_steps(app: &ViewportApp) -> usize {
    app.history.steps().steps().len()
}

#[test]
fn moving_four_times_is_one_step_until_something_is_built_on_it() {
    let ctx = egui::Context::default();
    let mut app = app_with_tree(&ctx, "move_steps");
    draw_box(&mut app);
    let b = corners_of(&app, 9);
    pick_block(&mut app, 9);
    for _ in 0..4 {
        shift(&mut app, DVec3::X * 0.25);
    }
    assert_eq!(n_steps(&app), 11, "ten steps for the box, one move");
    assert_eq!(position_of(&app, b[0]), DVec3::X);
    let title =
        |app: &ViewportApp, i: usize| app.history.steps().steps()[i].action.title().resolve();
    assert_eq!(title(&app, 10), "Move 1 block");
    assert_eq!(app.step_tree.open, Some(10), "its dialog is open");
    assert_eq!(app.selection.explicit(ElementKind::Block).len(), 1);
    assert_steps_give_the_model(&app);

    // Each of the four can still be undone.
    tap_and_wait(&ctx, &mut app, 20, egui::Key::Z, egui::Modifiers::COMMAND);
    assert_eq!(position_of(&app, b[0]).x, 0.75);
    assert_eq!(n_steps(&app), 11);
    tap_and_wait(&ctx, &mut app, 30, egui::Key::Y, egui::Modifiers::COMMAND);

    // A step on other elements in between does not matter, an extrusion of the block does.
    let far = vertex(&mut app, DVec3::splat(9.0));
    pick_block(&mut app, 9);
    shift(&mut app, DVec3::Y);
    assert_eq!(n_steps(&app), 12);
    extrude(&mut app, &[b[4..].to_vec()]);
    pick_block(&mut app, 9);
    shift(&mut app, DVec3::Z);
    assert_eq!(
        n_steps(&app),
        14,
        "the block moves again after the extrusion"
    );
    assert_steps_give_the_model(&app);
    let origins = app.history.steps().origins();
    let of = |i: usize| origins[i].iter().copied().collect::<Vec<_>>();
    assert_eq!(of(10), [Origin::Step(9)]);
    assert_eq!(
        of(12),
        [Origin::Step(10)],
        "the face was moved last by the move"
    );
    assert_eq!(of(13), [Origin::Step(10)]);

    // The first move as an expression; the extrusion rides along, the lone vertex does not.
    let typed = input(&app, "L * 2", FieldUnit::Length);
    app.take_typed(10, Typed::Change(TypedChange::Distance(0, typed, false)));
    assert_eq!(position_of(&app, b[0]), DVec3::new(4.0, 1.0, 1.0));
    assert_eq!(position_of(&app, far), DVec3::splat(9.0));
    let outer = app.history.steps().steps()[12].made.outer[0].clone();
    assert!(outer.iter().all(|id| position_of(&app, *id).x >= 4.0));
    app.suppress_step(10, true);
    assert_eq!(position_of(&app, b[0]), DVec3::Z);
    assert_eq!(active(&app).len(), 13, "nothing needs the move");
    assert_steps_give_the_model(&app);
}

#[test]
fn a_place_is_kept_and_a_variable_goes_into_the_dictionary() {
    let ctx = egui::Context::default();
    let mut app = app_with_tree(&ctx, "move_to_steps");
    let ids = draw_box(&mut app);
    app.select_explicitly(ElementKind::Point, &[vec![ids[1]]]);
    app.transform.dialog.goes_to_place[0] = true;
    type_in_tool(&mut app, MouseTool::Move, 0, "L");
    assert_eq!(n_steps(&app), 11);
    assert_eq!(position_of(&app, ids[1]), DVec3::X * 2.0);
    let model = &app.document().unwrap().model;
    assert!(
        model.vertex(ids[1]).unwrap().is_anchored,
        "placed on purpose"
    );
    let bound = &model.settings().point_expressions[&ids[1]];
    assert_eq!(bound[0].as_ref().unwrap().expression, "L");
    // Wherever the point is made, it goes to L.
    type_coordinate(&mut app, 1, 0, 0, "0.5");
    assert_eq!(position_of(&app, ids[1]), DVec3::X * 2.0);

    // Typed in the Element section: the same step, the last value counts.
    app.apply_element_edit(crate::app::element_section::Edit::PointTo(
        ids[1],
        DVec3::new(3.0, 0.0, 0.0),
    ));
    assert_eq!(n_steps(&app), 11);
    assert_eq!(position_of(&app, ids[1]).x, 3.0);
    let model = &app.document().unwrap().model;
    assert!(model.settings().point_expressions.is_empty());
    assert_steps_give_the_model(&app);

    // From a place to a distance in the dialog: nothing moves, and it adds up again.
    app.take_typed(10, Typed::Change(TypedChange::IsToPlace(0, false)));
    assert_eq!(position_of(&app, ids[1]).x, 3.0);
    let Change::Move { along: [x, ..], .. } = transform_of(&app, 10).change else {
        panic!("a move");
    };
    assert_eq!(x, MoveAlong::By(StepValue::number(2.5)));
    let model = &app.document().unwrap().model;
    let block = model.iter_blocks().next().unwrap().0;
    let length = |value| crate::app::element_section::Edit::BlockLength(block, 0, value);
    app.apply_element_edit(length(StepValue::number(0.0)));
    assert!(app.notice_text().unwrap().contains("above 0"));
    app.apply_element_edit(length(StepValue::number(5.0)));
    assert_eq!(app.history.steps().steps().len(), 12);
}

#[test]
fn a_point_snapped_onto_another_stays_on_it() {
    let ctx = egui::Context::default();
    let mut app = app_with_tree(&ctx, "snap_steps");
    let goal = vertex(&mut app, DVec3::new(2.0, 3.0, 4.0));
    let point = vertex(&mut app, DVec3::ZERO);
    app.select_explicitly(ElementKind::Point, &[vec![point]]);
    let snap = |app: &mut ViewportApp, constraint| {
        let at = position_of(app, goal);
        let map = PointMap::Translate(at - position_of(app, point));
        app.take_map(
            map,
            Some(SnapMark::Point(at)),
            constraint,
            Placement::Snapped,
        );
    };
    snap(&mut app, TransformConstraint::Free);
    assert_eq!(position_of(&app, point), DVec3::new(2.0, 3.0, 4.0));
    type_coordinate(&mut app, 0, 0, 2, "7");
    assert_eq!(position_of(&app, point), DVec3::new(2.0, 3.0, 7.0));
    let origins = app.history.steps().origins();
    assert_eq!(origins[2].len(), 2, "it hangs on both points");
    assert_steps_give_the_model(&app);
    // Without that point it stays where it was last.
    app.suppress_step(0, true);
    assert_eq!(position_of(&app, point), DVec3::new(2.0, 3.0, 7.0));
    assert_eq!(app.history.steps().steps()[2].outcome, StepOutcome::Active);
    app.suppress_step(0, false);
    run_frames_from(&ctx, &mut app, 40, 2);
}

#[test]
fn turns_and_scales_add_up_about_the_middle_and_about_a_point() {
    let ctx = egui::Context::default();
    let mut app = app_with_tree(&ctx, "turn_steps");
    draw_box(&mut app);
    let b = corners_of(&app, 9);
    pick_block(&mut app, 9);
    type_in_tool(&mut app, MouseTool::Rotate, 2, "30");
    type_in_tool(&mut app, MouseTool::Rotate, 2, "90");
    assert_eq!(n_steps(&app), 11, "the field holds the total");
    assert!(position_of(&app, b[0]).distance(DVec3::X) < 1e-12);
    type_in_tool(&mut app, MouseTool::Rotate, 0, "10");
    assert_eq!(n_steps(&app), 12, "about another axis it is a new step");
    tap_and_wait(&ctx, &mut app, 20, egui::Key::Z, egui::Modifiers::COMMAND);
    type_in_tool(&mut app, MouseTool::Scale, 0, "2");
    type_in_tool(&mut app, MouseTool::Scale, 0, "3");
    assert_eq!(n_steps(&app), 12);
    assert!(
        (position_of(&app, b[0]).x - 2.0).abs() < 1e-12,
        "3 wide about 0.5"
    );
    assert_steps_give_the_model(&app);

    // About a corner: it is the corner that counts, not where it was.
    let selection = app.selection.clone();
    let corner = position_of(&app, b[3]);
    app.transform.set_pivot(corner, &selection);
    type_in_tool(&mut app, MouseTool::Rotate, 2, "90");
    assert_eq!(transform_of(&app, 12).pivot, StepPivot::Point(b[3]));
    app.suppress_step(11, true);
    app.suppress_step(10, true);
    assert_eq!(position_of(&app, b[3]), DVec3::Y, "the corner stays put");
    assert!(position_of(&app, b[0]).distance(DVec3::new(1.0, 1.0, 0.0)) < 1e-12);

    // A factor that would flatten the block is refused, and the old one stays.
    app.suppress_step(11, false);
    let typed = input(&app, "0", FieldUnit::Plain);
    app.take_typed(11, Typed::Change(TypedChange::Factor(0, typed)));
    assert!(app.notice_text().unwrap().contains("not changed"));
    assert_eq!(active(&app).len(), 12);
    // A turn dragged against the axis takes away from it.
    pick_block(&mut app, 9);
    app.transform_selection(
        PointMap::Rotate {
            pivot: DVec3::splat(0.5),
            axis: -DVec3::X,
            angle: 15_f64.to_radians(),
        },
        Placement::Dragged,
        app.relation_policy(),
    );
    let Change::Rotate { axis, angle } = transform_of(&app, 13).change else {
        panic!("a turn");
    };
    assert_eq!((axis, angle.value), (DVec3::X, -15.0));
    assert_steps_give_the_model(&app);
}

#[test]
fn a_deletion_is_a_step_and_says_what_it_took_from_the_later_ones() {
    let ctx = egui::Context::default();
    let mut app = app_with_tree(&ctx, "delete_steps");
    draw_box(&mut app);
    let b = corners_of(&app, 9);
    extrude(&mut app, &[b[4..].to_vec()]);
    let n_blocks = |app: &ViewportApp| app.document().unwrap().model.iter_blocks().count();
    assert_eq!(n_blocks(&app), 2);
    pick_block(&mut app, 9);
    assert!(app.is_action_enabled(InputAction::DeleteSelection));
    app.handle_action(InputAction::DeleteSelection, &ctx);
    assert_eq!((n_blocks(&app), n_steps(&app)), (1, 12));
    assert!(app.notice_text().unwrap().contains("1 block"));
    assert_eq!(app.step_tree.open, None);
    assert!(app.selection.is_empty());
    assert_steps_give_the_model(&app);

    // Deleted earlier than it is used: the later step says so, and comes back.
    app.suppress_step(11, true);
    assert_eq!(n_blocks(&app), 2);
    let new = vertex(&mut app, DVec3::splat(5.0));
    edge(&mut app, b[0], new);
    assert_eq!(active(&app).len(), 13);
    app.suppress_step(11, false);
    assert_eq!(active(&app).len(), 13, "the edge has lost its corner");
    let StepOutcome::Missing(parts) = &app.history.steps().steps()[13].outcome else {
        panic!("it needs the corner");
    };
    assert_eq!(app.history.steps().removers(13, parts), [11]);
    run_frames_from(&ctx, &mut app, 30, 2);
    app.suppress_step(11, true);
    assert_eq!(active(&app).len(), 13);
    assert_steps_give_the_model(&app);
}

#[test]
fn moves_and_deletions_travel_with_the_file() {
    let ctx = egui::Context::default();
    let mut app = app_with_tree(&ctx, "moves_in_file");
    draw_box(&mut app);
    let b = corners_of(&app, 9);
    extrude(&mut app, &[b[4..].to_vec()]);
    type_depth(&mut app, 10, "L");
    pick_block(&mut app, 9);
    type_in_tool(&mut app, MouseTool::Move, 0, "L * (1 + 1)");
    app.selection.add(ElementKind::Point, &[b[0]]);
    type_in_tool(&mut app, MouseTool::Rotate, 2, "n");
    let goal = vertex(&mut app, DVec3::splat(6.0));
    app.select_explicitly(ElementKind::Point, &[vec![b[6]]]);
    let map = PointMap::Translate(DVec3::Z * (6.0 - position_of(&app, b[6]).z));
    app.take_map(
        map,
        Some(SnapMark::Point(position_of(&app, goal))),
        TransformConstraint::Axis(Axis::Z),
        Placement::Snapped,
    );
    let key = crate::selection::element_key(&[b[4], b[5]]);
    app.select_explicitly(ElementKind::Line, &[key]);
    let selection = app.selection.clone();
    app.transform
        .set_pivot(DVec3::new(0.1, 0.2, 0.3), &selection);
    type_in_tool(&mut app, MouseTool::Scale, 1, "1.25");
    let upper = app.history.steps().steps()[10]
        .made
        .blocks
        .keys()
        .next()
        .unwrap()
        .clone();
    app.select_explicitly(ElementKind::Block, &[upper]);
    app.handle_action(InputAction::DeleteSelection, &ctx);
    assert_eq!(n_steps(&app), 17);
    assert_eq!(active(&app).len(), 17);
    assert_steps_give_the_model(&app);

    let text = exported(&mut app);
    for word in [
        "step move x by 4=L~*",
        "onto 14.1",
        "step rotate 7=n",
        "pivot at (0.1",
        "anchored",
        "step delete blocks 11",
    ] {
        assert!(text.contains(word), "{word}: {text}");
    }
    let mut back = reopened(&ctx, "moves_back", &text);
    assert!(says(&back, "17 steps read"), "{:?}", back.notice_text());
    assert_eq!(
        exported(&mut back),
        text,
        "written again, it is the same file"
    );
    assert_eq!(
        back.history.steps().origins(),
        app.history.steps().origins()
    );
    assert_steps_give_the_model(&back);
    back.suppress_step(16, true);
    assert_eq!(back.document().unwrap().model.iter_blocks().count(), 2);

    // Changed outside: what a step deleted is not missed, a moved point is.
    let at = "    (6 6 6)\n";
    assert!(text.contains(at), "{text}");
    let changed = text.replacen(at, "    (6.5 6 6)\n", 1);
    let back = reopened(&ctx, "moves_outside", &changed);
    assert!(says(&back, "1 point moved"), "{:?}", back.notice_text());
    assert_eq!(active(&back).len(), 18);
    assert_steps_give_the_model(&back);
}

#[test]
fn a_click_on_a_step_takes_its_tool_up_again_and_dragging_goes_on_with_it() {
    let ctx = egui::Context::default();
    let mut app = app_with_tree(&ctx, "take_up_tool");
    draw_box(&mut app);
    let b = corners_of(&app, 9);
    pick_block(&mut app, 9);
    let selection = app.selection.clone();
    app.transform.set_pivot(DVec3::splat(3.0), &selection);
    type_in_tool(&mut app, MouseTool::Rotate, 2, "90");
    app.selection.clear();
    app.leave_transform_tools();
    run_frames_from(&ctx, &mut app, 10, 3);
    let click = |app: &mut ViewportApp, index: usize, frame: usize| {
        let row = ctx.read_response(row_id(index)).unwrap().rect;
        let at = egui::pos2(row.left() + 24.0, row.center().y);
        super::click(&ctx, app, frame, at);
        run_frames_from(&ctx, app, frame + 4, 2);
    };
    click(&mut app, 10, 20);
    assert_eq!(app.mouse_tool, MouseTool::Rotate);
    assert_eq!(app.selection.explicit(ElementKind::Block).len(), 1);
    assert_eq!(app.resting_pivot(), Some(DVec3::splat(3.0)));
    type_in_tool(&mut app, MouseTool::Rotate, 2, "0");
    assert_eq!(n_steps(&app), 11, "it goes on with the step");
    assert!(position_of(&app, b[0]).length() < 1e-12);
    // Rotate about a fixed pivot, moved in the dialog.
    type_in_tool(&mut app, MouseTool::Rotate, 2, "180");
    let typed = input(&app, "1", FieldUnit::Length);
    app.take_typed(10, Typed::Change(TypedChange::Pivot(0, typed)));
    assert!(position_of(&app, b[0]).distance(DVec3::new(2.0, 6.0, 0.0)) < 1e-12);
    click(&mut app, 9, 40);
    assert_eq!(
        app.mouse_tool,
        MouseTool::Select,
        "Create block has no tool to go on with"
    );
    assert_steps_give_the_model(&app);
}

#[test]
fn a_dragged_move_ends_as_a_step() {
    let ctx = egui::Context::default();
    let mut app = app_with_tree(&ctx, "dragged_step");
    let ids: Vec<VertexId> = draw_box(&mut app).to_vec();
    app.select_explicitly(ElementKind::Point, &[vec![ids[2]]]);
    app.handle_action(InputAction::ToggleMoveTool, &ctx);
    assert_eq!(app.mouse_tool, MouseTool::Move);
    app.handle_action(InputAction::FitAll, &ctx);
    run_frames_from(&ctx, &mut app, 10, 3);
    let start = free_spot(&app);
    let by = egui::vec2(60.0, 0.0);
    let button = egui::PointerButton::Primary;
    super::drag(&ctx, &mut app, button, start, start + by, |_| {});
    assert_eq!(n_steps(&app), 11, "{:?}", app.notice_text());
    assert_ne!(position_of(&app, ids[2]), DVec3::new(1.0, 1.0, 0.0));
    assert!(!transform_of(&app, 10).is_anchored, "placed by eye");
    assert_steps_give_the_model(&app);
}

#[test]
fn the_tools_dialog_shows_the_total_and_the_keyboard_goes_through_it() {
    let ctx = egui::Context::default();
    let mut app = app_with_tree(&ctx, "tool_total");
    draw_box(&mut app);
    let b = corners_of(&app, 9);
    pick_block(&mut app, 9);
    run_frames_from(&ctx, &mut app, 10, 2);
    let mut frame = 20;
    let mut press = |app: &mut ViewportApp, key| {
        let down = key_press(key, egui::Modifiers::NONE);
        run_frame_with(&ctx, app, frame, vec![down]);
        run_frame_with(
            &ctx,
            app,
            frame + 1,
            vec![key_release(key, egui::Modifiers::NONE)],
        );
        run_frames_from(&ctx, app, frame + 2, 2);
        frame += 5;
    };
    press(&mut app, egui::Key::M);
    assert_eq!(app.mouse_tool, MouseTool::Move);
    let write = |app: &mut ViewportApp, frame: usize, text: &str| {
        let all = egui::Modifiers::COMMAND;
        run_frame_held(&ctx, app, frame, vec![key_press(egui::Key::A, all)], all);
        run_frame_with(
            &ctx,
            app,
            frame + 1,
            vec![egui::Event::Text(text.to_string())],
        );
    };
    press(&mut app, egui::Key::Tab);
    write(&mut app, 300, "0.5");
    press(&mut app, egui::Key::Tab);
    assert_eq!(
        position_of(&app, b[0]),
        DVec3::X * 0.5,
        "{:?}",
        app.notice_text()
    );
    write(&mut app, 310, "L");
    press(&mut app, egui::Key::Enter);
    assert_eq!(position_of(&app, b[0]), DVec3::new(0.5, 2.0, 0.0));
    assert_eq!(n_steps(&app), 11, "both went into one step");

    // Dragged on: the total goes with it, and one dialog shows it.
    shift(&mut app, DVec3::X);
    run_frames_from(&ctx, &mut app, 400, 2);
    let total = app.tool_total().unwrap();
    assert_eq!(total.index, Some(10));
    let Change::Move {
        along: [x, y, _], ..
    } = &total.transform.change
    else {
        panic!("a move");
    };
    let value = |along: &MoveAlong| match along {
        MoveAlong::By(value) => (value.value, value.expression.clone()),
        other => panic!("{other:?}"),
    };
    assert_eq!(value(x), (1.5, None));
    assert_eq!(value(y), (2.0, Some("L".to_string())));

    // Other picks start at nothing; back on the block the total is there again.
    app.select_explicitly(ElementKind::Point, &[vec![b[6]]]);
    run_frames_from(&ctx, &mut app, 410, 2);
    assert_eq!(app.tool_total().unwrap().index, None);
    assert_eq!(app.step_tree.open, None);
    pick_block(&mut app, 9);
    run_frames_from(&ctx, &mut app, 420, 2);
    assert_eq!(app.step_tree.open, Some(10));
    app.handle_action(InputAction::LeaveTool, &ctx);
    app.handle_action(InputAction::LeaveTool, &ctx);
    assert_eq!(
        (app.mouse_tool, app.step_tree.open),
        (MouseTool::Select, None)
    );
}

#[test]
fn a_move_in_local_coordinates_keeps_its_axes_and_its_variable() {
    let ctx = egui::Context::default();
    let mut app = app_with_tree(&ctx, "local_step");
    draw_box(&mut app);
    let b = corners_of(&app, 9);
    pick_block(&mut app, 9);
    type_in_tool(&mut app, MouseTool::Rotate, 2, "90");
    let key = crate::selection::element_key(&[b[1], b[2], b[5], b[6]]);
    app.select_explicitly(ElementKind::Face, &[key]);
    app.mouse_tool = MouseTool::Move;
    app.toggle_local_frame();
    let before = position_of(&app, b[1]);
    for text in ["1", "L"] {
        type_in_tool(&mut app, MouseTool::Move, 1, text);
    }
    assert_eq!(n_steps(&app), 12);
    let by = position_of(&app, b[1]) - before;
    assert!(
        (by.abs() - DVec3::Y * 2.0).length() < 1e-9,
        "along the turned normal: {by}"
    );
    assert_steps_give_the_model(&app);
    let text = exported(&mut app);
    assert!(text.contains("y by 2=L z by 0 axes ("), "{text}");
    let mut back = reopened(&ctx, "local_back", &text);
    assert_eq!(exported(&mut back), text);
    assert_steps_give_the_model(&back);
}
