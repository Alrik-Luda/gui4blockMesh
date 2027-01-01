//! The Variables dialog with the step tree: new values and names go through all steps.

use super::step_builds::assert_travels;
use super::step_tree::{
    active, app_with_tree, assert_steps_give_the_model, corners_of, draw_box, extrude,
    type_coordinate,
};
use super::variables::set_variables;
use super::*;
use crate::app::step_tree::Typed;
use crate::app::variables_window::VariableEdit;
use crate::editing::steps::StepOutcome;
use crate::input::shortcuts::InputAction;
use crate::selection::ElementKind;
use crate::selection::element_key;
use crate::ui::number_field::{FieldUnit, read};
use mesh_model::{RelationKind, VertexId};

fn at(app: &ViewportApp, id: VertexId) -> DVec3 {
    let model = &app.document().unwrap().model;
    model.vertex(id).unwrap().world_position
}

fn cells(app: &ViewportApp) -> Vec<[u32; 3]> {
    let model = &app.document().unwrap().model;
    model.iter_blocks().map(|(_, block)| block.cells).collect()
}

fn type_cells(app: &mut ViewportApp, index: usize, direction: usize, text: &str) {
    let input = read(&app.field_variables(), text, FieldUnit::Plain).unwrap();
    app.take_typed(index, Typed::Cells(direction, input));
}

fn undo(ctx: &egui::Context, app: &mut ViewportApp) {
    app.handle_action(InputAction::Undo, ctx);
    let _ = wait_until_idle(ctx, app, 200);
}

#[test]
fn a_new_value_goes_through_all_steps_and_back_with_one_undo() {
    let ctx = egui::Context::default();
    let mut app = app_with_tree(&ctx, "variable_steps");
    draw_box(&mut app);
    type_coordinate(&mut app, 1, 0, 0, "L");
    type_cells(&mut app, 9, 0, "n");
    let b = corners_of(&app, 9);
    extrude(&mut app, &[element_key(&[b[4], b[5], b[6], b[7]])]);
    app.type_depth(10, "0.5 * L");
    let steps = app.history.edits.steps().steps();
    let upper = steps[10].made.blocks.keys().next().unwrap().clone();
    app.select_explicitly(ElementKind::Block, &[upper]);
    app.type_in_tool(MouseTool::Move, 1, "2 * L");
    app.select_explicitly(ElementKind::Line, &[element_key(&[b[0], b[3]])]);
    app.add_relation(RelationKind::FixedLength);
    app.set_typed_relation(0, "0.25 * L");
    let n = app.history.edits.steps().steps().len();
    assert_eq!(active(&app).len(), n, "{:?}", app.notice_text());
    let top = *app.history.edits.steps().steps()[10]
        .made
        .copies
        .values()
        .next()
        .unwrap();
    let before = at(&app, top);
    assert_eq!(at(&app, b[1]).x, 2.0);

    set_variables(&mut app, &[("L", "3"), ("n", "4")]);
    assert_eq!(active(&app).len(), n, "{:?}", app.notice_text());
    assert_eq!(at(&app, b[1]).x, 3.0);
    let moved = at(&app, top) - before;
    assert!(
        (moved - DVec3::new(0.0, 2.0, 0.5)).length() < 1e-9,
        "{moved}"
    );
    assert!((at(&app, b[0]).distance(at(&app, b[3])) - 0.75).abs() < 1e-9);
    assert!(
        cells(&app).iter().all(|cells| cells[0] == 4),
        "the block on top too"
    );
    assert_steps_give_the_model(&app);
    undo(&ctx, &mut app);
    assert!(cells(&app).iter().all(|cells| cells[0] == 7));
    undo(&ctx, &mut app);
    assert_eq!(at(&app, top), before);
    assert_steps_give_the_model(&app);

    // A new name goes into every step; the mesh stays.
    app.apply_variable_edit(VariableEdit::Name(0, "Length".to_string()));
    app.apply_variable_edit(VariableEdit::Name(1, "count".to_string()));
    assert_eq!(at(&app, top), before);
    assert_eq!(active(&app).len(), n);
    let steps = app.history.edits.steps();
    assert_eq!(steps.first_use_of_variable("L"), None);
    assert_eq!(steps.first_use_of_variable("n"), None);
    assert_eq!(steps.first_use_of_variable("Length"), Some(1));
    assert_eq!(steps.first_use_of_variable("count"), Some(9));
    assert_travels(&ctx, &mut app, "variable_steps_back");
}

#[test]
fn a_variable_a_step_uses_stays_and_a_value_that_does_not_fit_suppresses() {
    let ctx = egui::Context::default();
    let mut app = app_with_tree(&ctx, "variable_removed");
    draw_box(&mut app);
    let b = corners_of(&app, 9);
    extrude(&mut app, &[element_key(&[b[4], b[5], b[6], b[7]])]);
    app.type_depth(10, "L - 1");
    app.suppress_step(10, true);
    let variables = |app: &ViewportApp| {
        let model = &app.document().unwrap().model;
        model.settings().variables.len()
    };
    app.apply_variable_edit(VariableEdit::Remove(0));
    assert_eq!(variables(&app), 2);
    let notice = app.notice_text().unwrap();
    assert!(
        notice.contains("step 11 (Extrude faces) uses it"),
        "{notice}"
    );
    app.apply_variable_edit(VariableEdit::Remove(1));
    assert_eq!(variables(&app), 1, "nothing uses n");

    app.suppress_step(10, false);
    set_variables(&mut app, &[("L", "1")]);
    assert!(matches!(
        app.history.edits.steps().steps()[10].outcome,
        StepOutcome::Refused(_)
    ));
    assert!(app.notice_text().unwrap().contains('1'));
    set_variables(&mut app, &[("L", "4")]);
    assert_eq!(active(&app).len(), 11, "it comes back by itself");
    assert_steps_give_the_model(&app);
}

#[test]
fn a_plain_count_given_later_to_a_neighbour_does_not_win_over_the_variable() {
    let ctx = egui::Context::default();
    let mut app = app_with_tree(&ctx, "variable_counts");
    draw_box(&mut app);
    let b = corners_of(&app, 9);
    extrude(&mut app, &[element_key(&[b[4], b[5], b[6], b[7]])]);
    let upper = {
        let steps = app.history.edits.steps().steps();
        let id = *steps[10].made.blocks.values().next().unwrap();
        app.document().unwrap().model.block(id).unwrap().vertices
    };
    app.open_block_window_on(upper);
    let window = app.windows.block.as_mut().unwrap();
    window.counts = window.counts.map(|count| count + 3);
    app.apply_block_window();
    type_cells(&mut app, 9, 0, "n");
    assert!(
        cells(&app).iter().all(|cells| cells[0] == 7),
        "{:?}",
        cells(&app)
    );
    set_variables(&mut app, &[("n", "9")]);
    assert!(
        cells(&app).iter().all(|cells| cells[0] == 9),
        "{:?}",
        cells(&app)
    );
    set_variables(&mut app, &[("n", "5")]);
    assert!(
        cells(&app).iter().all(|cells| cells[0] == 5),
        "the link holds"
    );
    assert_travels(&ctx, &mut app, "variable_counts_back");
}

#[test]
fn an_opened_file_follows_its_own_variables_under_the_steps() {
    let ctx = egui::Context::default();
    let mut app = super::step_tree::reopened(
        &ctx,
        "variable_file",
        "FoamFile { format ascii; class dictionary; object blockMeshDict; }\n\
         L 2; n 6;\n\
         vertices ((0 0 0) ($L 0 0) ($L 1 0) (0 1 0) (0 0 1) ($L 0 1) ($L 1 1) (0 1 1));\n\
         blocks (hex (0 1 2 3 4 5 6 7) ($n 5 5) simpleGrading (1 1 1));\n\
         edges (); boundary ();\n",
    );
    let corner = |app: &ViewportApp| {
        let model = &app.document().unwrap().model;
        model.iter_vertices().nth(1).unwrap().0
    };
    let id = corner(&app);
    set_variables(&mut app, &[("L", "3")]);
    assert_eq!(at(&app, id).x, 3.0, "without a step");
    app.select_explicitly(ElementKind::Point, &[vec![id]]);
    app.type_in_tool(MouseTool::Move, 1, "L");
    set_variables(&mut app, &[("L", "4"), ("n", "8")]);
    assert_eq!(at(&app, id), DVec3::new(4.0, 4.0, 0.0));
    assert_eq!(cells(&app), [[8, 5, 5]]);
    assert_steps_give_the_model(&app);
    assert_travels(&ctx, &mut app, "variable_file_back");
}
