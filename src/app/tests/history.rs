//! Undo and redo, the History window and edits that fail.

use super::*;
use crate::input::shortcuts::InputAction;
use crate::project::check_reports;
use crate::selection::ElementKind;
use crate::selection::Selection;
use text_src::Message;

#[test]
fn ctrl_z_brings_back_a_lost_selection_and_ctrl_shift_z_redoes_the_loss() {
    let ctx = egui::Context::default();
    let mut app = app_with_open_fixture(&ctx);
    assert!(
        !app.is_action_enabled(InputAction::Undo),
        "nothing done yet"
    );
    let faces = app.scene.elements_of(ElementKind::Face);
    app.select_explicitly(ElementKind::Face, &faces[..3]);
    run_frames_from(&ctx, &mut app, 10, 1);
    app.select_explicitly(ElementKind::Face, &faces[3..4]);
    run_frames_from(&ctx, &mut app, 11, 1);
    assert!(app.is_action_enabled(InputAction::Undo));

    let frame = tap_and_wait(&ctx, &mut app, 12, egui::Key::Z, egui::Modifiers::COMMAND);
    assert_eq!(app.pick.selection.explicit(ElementKind::Face).len(), 3);
    assert!(app.notice_text().unwrap().starts_with("Undone: Selection"));
    let frame = tap_and_wait(
        &ctx,
        &mut app,
        frame,
        egui::Key::Z,
        egui::Modifiers::COMMAND,
    );
    assert_eq!(
        app.pick.selection.explicit(ElementKind::Face).len(),
        3,
        "the run was one step: nothing before it to undo"
    );
    assert_eq!(app.notice_text().as_deref(), Some("Nothing to undo."));

    tap_and_wait(
        &ctx,
        &mut app,
        frame,
        egui::Key::Z,
        egui::Modifiers::COMMAND | egui::Modifiers::SHIFT,
    );
    assert_eq!(app.pick.selection.explicit(ElementKind::Face).len(), 1);
}

#[test]
fn an_edit_is_checked_marks_the_title_and_undoes_with_ctrl_z() {
    let ctx = egui::Context::default();
    let (mut app, id, start) = app_with_moves(&ctx, 1);
    assert!(app.is_modified());
    let model = &app.document().unwrap().model;
    assert_eq!(
        model.vertex(id).unwrap().world_position,
        start + glam::DVec3::ONE
    );
    let checks: Vec<&Report> = app
        .reports()
        .iter()
        .filter(|r| r.source == ReportSource::Check)
        .collect();
    assert_eq!(
        checks,
        check_reports(model).iter().collect::<Vec<_>>(),
        "the check ran again on the edited model"
    );
    run_frames_from(&ctx, &mut app, 10, 1);

    let frame = tap_and_wait(&ctx, &mut app, 11, egui::Key::Z, egui::Modifiers::COMMAND);
    assert_eq!(
        app.document()
            .unwrap()
            .model
            .vertex(id)
            .unwrap()
            .world_position,
        start
    );
    assert!(!app.is_modified(), "back to the file as opened");
    assert!(app.notice_text().unwrap().starts_with("Undone: Move 1"));
    tap_and_wait(
        &ctx,
        &mut app,
        frame,
        egui::Key::Y,
        egui::Modifiers::COMMAND,
    );
    assert!(app.is_modified(), "Ctrl+Y redoes too");
}

#[test]
fn input_waits_while_an_undo_runs_and_the_next_undo_is_dropped() {
    let ctx = egui::Context::default();
    let (mut app, id, start) = app_with_moves(&ctx, 3);
    run_frames_from(&ctx, &mut app, 10, 1);
    let now = ctx.input(|i| i.time);
    app.request_history_steps(true, 1, now);
    assert!(app.is_busy());
    assert!(!app.is_action_enabled(InputAction::Undo));
    app.request_history_steps(true, 1, now);
    assert!(
        !place(&mut app, "Move 4", id, start),
        "no edit while an undo runs"
    );
    wait_until_idle(&ctx, &mut app, 11);
    assert_eq!(
        app.document()
            .unwrap()
            .model
            .vertex(id)
            .unwrap()
            .world_position,
        start + glam::DVec3::splat(2.0),
        "one step undone, the second request was dropped"
    );
}

#[test]
fn holding_the_undo_key_opens_the_history_instead_of_undoing() {
    let ctx = egui::Context::default();
    let (mut app, id, start) = app_with_moves(&ctx, 2);
    run_frames_from(&ctx, &mut app, 10, 1);
    let ctrl = egui::Modifiers::COMMAND;
    run_frame_held(
        &ctx,
        &mut app,
        11,
        vec![key_press(egui::Key::Z, ctrl)],
        ctrl,
    );
    for frame in 12..30 {
        let repeat = egui::Event::Key {
            key: egui::Key::Z,
            physical_key: Some(egui::Key::Z),
            pressed: true,
            repeat: true,
            modifiers: ctrl,
        };
        run_frame_held(&ctx, &mut app, frame, vec![repeat], ctrl);
    }
    assert!(app.history.is_window_open, "held for 0.9 s");
    run_frame_held(
        &ctx,
        &mut app,
        30,
        vec![key_release(egui::Key::Z, ctrl)],
        ctrl,
    );
    wait_until_idle(&ctx, &mut app, 31);
    assert_eq!(
        app.document()
            .unwrap()
            .model
            .vertex(id)
            .unwrap()
            .world_position,
        start + glam::DVec3::splat(2.0),
        "neither the press, the repeats nor the release undid anything"
    );
}

#[test]
fn a_jump_in_the_history_undoes_several_steps_in_one_job() {
    let ctx = egui::Context::default();
    let (mut app, id, start) = app_with_moves(&ctx, 4);
    run_frames_from(&ctx, &mut app, 10, 1);
    assert_eq!(
        app.history
            .edits
            .labels()
            .iter()
            .map(Message::resolve)
            .collect::<Vec<_>>(),
        ["Move 1", "Move 2", "Move 3", "Move 4"]
    );
    let now = ctx.input(|i| i.time);
    app.request_history_steps(true, 3, now);
    let frame = wait_until_idle(&ctx, &mut app, 11);
    assert_eq!(
        app.document()
            .unwrap()
            .model
            .vertex(id)
            .unwrap()
            .world_position,
        start + glam::DVec3::ONE
    );
    assert_eq!(app.history.edits.position(), 1);
    assert_eq!(app.notice_text().as_deref(), Some("Undone 3 steps."));
    app.request_history_steps(false, 10, ctx.input(|i| i.time));
    wait_until_idle(&ctx, &mut app, frame);
    assert_eq!(
        app.history.edits.position(),
        4,
        "a jump past the end stops at the end"
    );
}

#[test]
fn a_failing_edit_changes_nothing_and_says_so() {
    let ctx = egui::Context::default();
    let mut app = app_with_open_fixture(&ctx);
    let (id, vertex) = {
        let (id, vertex) = app
            .document()
            .unwrap()
            .model
            .iter_vertices()
            .next()
            .unwrap();
        (id, vertex.clone())
    };
    use crate::editing::steps::{NewSteps, Step, StepAction, StepCorner};
    let corner = StepCorner::new(id, vertex.world_position);
    let twice = NewSteps {
        commands: vec![mesh_model::ModelCommand::add_vertex(id, vertex)],
        steps: vec![Step::new(StepAction::Vertex { corner })],
        ..NewSteps::default()
    };
    let label = crate::editing::test_step("Add point");
    assert!(!app.apply_steps(label, twice, Selection::default()));
    assert!(!app.is_modified());
    assert!(!app.is_action_enabled(InputAction::Undo));
    assert!(app.notice_text().unwrap().starts_with("Add point failed"));
}

#[test]
fn the_history_window_scrolls_to_the_current_step_once_and_then_leaves_the_scroll_alone() {
    let ctx = egui::Context::default();
    let (mut app, _, _) = app_with_moves(&ctx, 3);
    run_frames_from(&ctx, &mut app, 10, 1);
    app.history.is_window_open = true;
    run_frames_from(&ctx, &mut app, 11, 1);
    let position = app.history.edits.position();
    assert_eq!(
        app.history.scrolled_to,
        Some(position),
        "scrolled on opening"
    );
    run_frames_from(&ctx, &mut app, 12, 3);
    assert_eq!(
        app.history.scrolled_to,
        Some(position),
        "no new scroll while the step stays the same, so the user's scrolling sticks"
    );
    app.history.is_window_open = false;
    run_frames_from(&ctx, &mut app, 15, 1);
    assert_eq!(app.history.scrolled_to, None, "opening again scrolls again");
}
