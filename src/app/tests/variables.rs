//! Variables: set in the dialog, used by coordinates and dimensions, changed in one step.

use super::*;
use crate::app::element_section::Edit;
use crate::app::variables_window::VariableEdit;
use crate::input::shortcuts::InputAction;
use crate::input::shortcuts::ReplicateKind;
use crate::selection::ElementKind;
use mesh_model::{Axis, RelationKind};

/// The corners of the fixture's block (a 10 mm cube in a dictionary in mm).
fn cube(ctx: &egui::Context) -> (ViewportApp, [mesh_model::VertexId; 8]) {
    let app = app_with_open_fixture(ctx);
    let corners = app
        .document()
        .unwrap()
        .model
        .iter_blocks()
        .next()
        .unwrap()
        .1
        .vertices;
    (app, corners)
}

fn position(app: &ViewportApp, id: mesh_model::VertexId) -> DVec3 {
    app.document()
        .unwrap()
        .model
        .vertex(id)
        .unwrap()
        .world_position
}

/// Adds `rows` to the variables through the dialog's edits, or changes those that are there.
pub(super) fn set_variables(app: &mut ViewportApp, rows: &[(&str, &str)]) {
    for (name, expression) in rows {
        let names: Vec<String> = app
            .document()
            .unwrap()
            .model
            .settings()
            .variables
            .iter()
            .map(|v| v.name.clone())
            .collect();
        let index = names.iter().position(|n| n == name).unwrap_or_else(|| {
            app.apply_variable_edit(VariableEdit::Add);
            app.apply_variable_edit(VariableEdit::Name(names.len(), name.to_string()));
            names.len()
        });
        app.apply_variable_edit(VariableEdit::Expression(index, expression.to_string()));
    }
}

/// Every text drawn in a frame, with where it is.
pub(super) fn drawn_texts(ctx: &egui::Context, app: &mut ViewportApp) -> Vec<(String, egui::Rect)> {
    fn collect(shape: &egui::Shape, found: &mut Vec<(String, egui::Rect)>) {
        match shape {
            egui::Shape::Text(text) => {
                found.push((text.galley.text().to_string(), text.visual_bounding_rect()));
            }
            egui::Shape::Vec(shapes) => shapes.iter().for_each(|s| collect(s, found)),
            _ => {}
        }
    }
    let input = egui::RawInput {
        screen_rect: Some(egui::Rect::from_min_size(
            egui::Pos2::ZERO,
            egui::vec2(1280.0, 720.0),
        )),
        ..Default::default()
    };
    let mut output = ctx.run_ui(input, |ui| app.show(ui));
    output.textures_delta.clear();
    let mut found = Vec::new();
    for clipped in &output.shapes {
        collect(&clipped.shape, &mut found);
    }
    found
}

/// How a field is left.
#[derive(Clone, Copy, PartialEq)]
enum Leave {
    Enter,
    Tab,
    Click,
    Escape,
}

/// Types `text` over what the field holds that is drawn `offset` texts after the last
/// `label`, and leaves it.
fn type_into(
    ctx: &egui::Context,
    app: &mut ViewportApp,
    (label, offset): (&str, usize),
    text: &str,
    leave: Leave,
) {
    // The helpers count frames of 0.05 s: go on from the last one.
    let start = (ctx.input(|i| i.time) / 0.05) as usize + 2;
    run_frames_from(ctx, app, start, 3);
    let texts = drawn_texts(ctx, app);
    let row = texts
        .iter()
        .rposition(|(t, _)| t == label)
        .unwrap_or_else(|| panic!("{label} is not drawn: {texts:?}"));
    click(ctx, app, start + 5, texts[row + offset].1.center());
    let select_all = egui::Event::Key {
        key: egui::Key::A,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: egui::Modifiers::COMMAND,
    };
    run_frame_held(
        ctx,
        app,
        start + 25,
        vec![select_all],
        egui::Modifiers::COMMAND,
    );
    // Letter by letter, as from a keyboard.
    for (i, letter) in text.chars().enumerate() {
        run_frame_with(
            ctx,
            app,
            start + 26 + i,
            vec![egui::Event::Text(letter.into())],
        );
    }
    let end = start + 26 + text.len();
    let key = match leave {
        Leave::Enter => egui::Key::Enter,
        Leave::Tab => egui::Key::Tab,
        Leave::Escape => egui::Key::Escape,
        Leave::Click => {
            // A free spot of the menu bar.
            click(ctx, app, end, egui::pos2(1000.0, 5.0));
            run_frames_from(ctx, app, end + 20, 2);
            return;
        }
    };
    run_frame_with(ctx, app, end, vec![key_press(key, egui::Modifiers::NONE)]);
    run_frames_from(ctx, app, end + 1, 2);
}

/// The notice shown, if it is an error.
fn error_shown(app: &ViewportApp) -> Option<String> {
    app.messages.notices.current_error()
}

/// The expression that gives the x of a point.
fn x_link(app: &ViewportApp, id: mesh_model::VertexId) -> Option<String> {
    let settings = app.document().unwrap().model.settings();
    let bound = settings.point_expressions.get(&id)?[0].as_ref()?;
    Some(bound.expression.clone())
}

#[test]
fn a_typed_variable_gives_a_points_position_however_the_field_is_left() {
    for leave in [Leave::Enter, Leave::Tab, Leave::Click] {
        for (text, x) in [("L", 20.0), ("$L", 20.0), ("2*$L + 1", 41.0)] {
            let ctx = egui::Context::default();
            let (mut app, c) = cube(&ctx);
            set_variables(&mut app, &[("L", "20")]);
            app.select_explicitly(ElementKind::Point, &[vec![c[1]]]);
            type_into(&ctx, &mut app, ("Position", 2), text, leave);
            assert!((position(&app, c[1]).x - x * 1e-3).abs() < 1e-12, "{text}");
            assert_eq!(x_link(&app, c[1]), Some(text.replace('$', "")));
            assert_eq!(error_shown(&app), None);
        }
    }
}

#[test]
fn what_is_no_number_variable_or_expression_is_refused_and_the_value_stays() {
    let ctx = egui::Context::default();
    let (mut app, c) = cube(&ctx);
    app.select_explicitly(ElementKind::Point, &[vec![c[1]]]);
    let before = position(&app, c[1]);
    for wrong in ["L", "2*", "10 mm"] {
        app.messages.notices.clear();
        type_into(&ctx, &mut app, ("Position", 2), wrong, Leave::Enter);
        assert_eq!(position(&app, c[1]), before, "{wrong}");
        assert!(
            error_shown(&app).is_some_and(|e| e.contains(wrong)),
            "{wrong}"
        );
    }
    // Esc drops the text without a word.
    app.messages.notices.clear();
    type_into(&ctx, &mut app, ("Position", 2), "15", Leave::Escape);
    assert_eq!(position(&app, c[1]), before);
    assert_eq!(error_shown(&app), None);
    // An expression without variables is the number, and links nothing.
    type_into(&ctx, &mut app, ("Position", 2), "30/2", Leave::Enter);
    assert!((position(&app, c[1]).x - 15e-3).abs() < 1e-12);
    assert_eq!(x_link(&app, c[1]), None);
}

#[test]
fn a_field_left_for_the_one_before_it_keeps_what_was_typed() {
    let ctx = egui::Context::default();
    let (mut app, c) = cube(&ctx);
    app.select_explicitly(ElementKind::Point, &[vec![c[1]]]);
    run_frames_from(&ctx, &mut app, 10, 3);
    let texts = drawn_texts(&ctx, &mut app);
    let row = texts.iter().rposition(|(t, _)| t == "Position").unwrap();
    let (x, y) = (texts[row + 2].1.center(), texts[row + 4].1.center());
    click(&ctx, &mut app, 20, y);
    run_frame_with(&ctx, &mut app, 40, vec![egui::Event::Text("7".into())]);
    let typed = drawn_texts(&ctx, &mut app)
        .iter()
        .rfind(|(_, rect)| rect.contains(y))
        .and_then(|(t, _)| t.parse::<f64>().ok())
        .expect("a number is typed");
    click(&ctx, &mut app, 41, x);
    run_frames_from(&ctx, &mut app, 60, 2);
    assert!((position(&app, c[1]).y - typed * 1e-3).abs() < 1e-12);
}

#[test]
fn the_cells_field_takes_a_variable_and_follows_it() {
    let ctx = egui::Context::default();
    let (mut app, c) = cube(&ctx);
    set_variables(&mut app, &[("n", "3")]);
    let key = crate::selection::element_key(&c);
    app.select_explicitly(ElementKind::Block, &[key]);
    let cells = |app: &ViewportApp| {
        let model = &app.document().unwrap().model;
        model.iter_blocks().next().unwrap().1.cells
    };
    let before = cells(&app);
    type_into(&ctx, &mut app, ("x2", 1), "n*4", Leave::Enter);
    assert!(app.section.is_pending, "Apply and Cancel are offered");
    app.apply_block_window();
    assert_eq!(cells(&app), [before[0], 12, before[2]]);
    set_variables(&mut app, &[("n", "5")]);
    assert_eq!(cells(&app)[1], 20, "the count follows");
    let texts = drawn_texts(&ctx, &mut app);
    assert!(
        texts.iter().any(|(t, _)| t.contains("n*4 = 20")),
        "{texts:?}"
    );
    // Refused: the count and its expression stay.
    type_into(&ctx, &mut app, ("x2", 1), "n*m", Leave::Enter);
    assert!(error_shown(&app).is_some());
    assert!(!app.section.is_pending);
    // A number ends the link.
    type_into(&ctx, &mut app, ("x2", 1), "8", Leave::Tab);
    app.apply_block_window();
    assert_eq!(cells(&app)[1], 8);
    let settings = app.document().unwrap().model.settings();
    assert!(settings.cell_expressions.is_empty());
}

#[test]
fn the_move_dialog_takes_variables_and_links_a_single_point_in_absolute_mode() {
    let ctx = egui::Context::default();
    let (mut app, c) = cube(&ctx);
    set_variables(&mut app, &[("L", "4")]);
    app.select_explicitly(ElementKind::Point, &[vec![c[1]]]);
    app.handle_action(InputAction::ToggleMoveTool, &ctx);
    app.transform.dialog.is_absolute = false;
    app.commit_dialog_value(0, "L/2");
    assert!((position(&app, c[1]).x - 12e-3).abs() < 1e-12, "moved by 2");
    assert_eq!(x_link(&app, c[1]), None, "a move is calculated once");
    app.transform.dialog.goes_to_place[0] = true;
    app.select_explicitly(ElementKind::Point, &[vec![c[4]]]);
    let c = [c[0], c[4], c[2], c[3]];
    app.commit_dialog_value(0, "L*5");
    assert!((position(&app, c[1]).x - 20e-3).abs() < 1e-12);
    assert_eq!(x_link(&app, c[1]).as_deref(), Some("L*5"));
    app.messages.notices.clear();
    app.commit_dialog_value(0, "Q");
    assert!(error_shown(&app).is_some());
    assert!((position(&app, c[1]).x - 20e-3).abs() < 1e-12);
    // Several points: calculated once.
    app.select_explicitly(ElementKind::Point, &[vec![c[2]], vec![c[3]]]);
    run_frames_from(&ctx, &mut app, 10, 2);
    app.commit_dialog_value(2, "L");
    assert!((position(&app, c[2]).z - 4e-3).abs() < 1e-12);
    let settings = app.document().unwrap().model.settings();
    assert_eq!(settings.point_expressions.len(), 1, "only the single point");
}

#[test]
fn a_dialogs_field_calculates_a_variable_and_refuses_the_rest() {
    let ctx = egui::Context::default();
    let (mut app, c) = cube(&ctx);
    set_variables(&mut app, &[("n", "3")]);
    app.select_explicitly(ElementKind::Block, &[crate::selection::element_key(&c)]);
    app.handle_action(InputAction::Replicate(ReplicateKind::Linear), &ctx);
    type_into(&ctx, &mut app, ("Copies", 1), "2*n+1", Leave::Enter);
    assert_eq!(app.windows.replicate.as_ref().unwrap().copies, 7);
    // While typing, 2*n can be read, but what is left cannot: back to 7.
    type_into(&ctx, &mut app, ("Copies", 1), "2*nn", Leave::Click);
    assert_eq!(app.windows.replicate.as_ref().unwrap().copies, 7);
    assert!(error_shown(&app).is_some_and(|e| e.contains("nn")));
}

#[test]
fn the_dialog_applies_a_variable_when_its_field_is_left() {
    let ctx = egui::Context::default();
    let (mut app, c) = cube(&ctx);
    app.handle_action(InputAction::Variables, &ctx);
    app.apply_variable_edit(VariableEdit::Add);
    type_into(&ctx, &mut app, ("var1", 0), "L", Leave::Tab);
    type_into(&ctx, &mut app, ("L", 1), "20", Leave::Enter);
    app.apply_element_edit(Edit::BindCoordinate(c[1], 0, "L".into()));
    type_into(&ctx, &mut app, ("L", 1), "25", Leave::Click);
    assert!((position(&app, c[1]).x - 25e-3).abs() < 1e-12);
    assert!(app.variables.is_window_open, "the dialog stays open");
    // A new name is carried into what uses it.
    type_into(&ctx, &mut app, ("L", 0), "width", Leave::Enter);
    assert_eq!(x_link(&app, c[1]).as_deref(), Some("width"));
    // Refused: the value stays.
    type_into(&ctx, &mut app, ("width", 1), "Q", Leave::Enter);
    assert!(error_shown(&app).is_some());
    let variables = &app.document().unwrap().model.settings().variables;
    assert_eq!(variables[0].expression, "25");
}

#[test]
fn a_variable_drives_a_coordinate_and_a_dimension_and_changes_in_one_undo_step() {
    let ctx = egui::Context::default();
    let (mut app, c) = cube(&ctx);
    set_variables(&mut app, &[("L", "20")]);
    let mm = 1e-3;

    // A coordinate given by an expression, in the dictionary's millimetres.
    app.apply_element_edit(Edit::BindCoordinate(c[1], 0, "L".into()));
    assert!((position(&app, c[1]).x - 20.0 * mm).abs() < 1e-12);

    // A dimension given by an expression.
    app.select_explicitly(ElementKind::Point, &[vec![c[0]], vec![c[3]]]);
    app.add_relation(RelationKind::DistanceAlong(Axis::Y));
    app.set_relation_expression(0, "L/2");
    let dy = position(&app, c[3]).y - position(&app, c[0]).y;
    assert!((dy - 10.0 * mm).abs() < 1e-9, "{dy}");
    assert_eq!(
        app.document().unwrap().model.settings().relations[0]
            .expression
            .as_deref(),
        Some("L/2")
    );

    // Changing the variable moves both, as one undo step.
    set_variables(&mut app, &[("L", "40")]);
    assert!((position(&app, c[1]).x - 40.0 * mm).abs() < 1e-9);
    let dy = position(&app, c[3]).y - position(&app, c[0]).y;
    assert!((dy - 20.0 * mm).abs() < 1e-9, "{dy}");
    app.handle_action(InputAction::Undo, &ctx);
    wait_until_idle(&ctx, &mut app, 0);
    assert!((position(&app, c[1]).x - 20.0 * mm).abs() < 1e-9);

    // A typed number ends the expression.
    app.apply_element_edit(Edit::BindCoordinate(c[1], 0, "15".into()));
    let model = &app.document().unwrap().model;
    assert!(!model.settings().point_expressions.contains_key(&c[1]));
    assert!((position(&app, c[1]).x - 15.0 * mm).abs() < 1e-12);
}

#[test]
fn an_unknown_name_is_refused_and_nothing_changes() {
    let ctx = egui::Context::default();
    let (mut app, c) = cube(&ctx);
    set_variables(&mut app, &[("L", "20")]);
    let before = position(&app, c[1]);
    app.apply_element_edit(Edit::BindCoordinate(c[1], 0, "Q*2".into()));
    assert_eq!(position(&app, c[1]), before);
    assert!(
        app.document()
            .unwrap()
            .model
            .settings()
            .point_expressions
            .is_empty()
    );
    // Removing a variable something uses is refused with the reason, and it stays.
    app.apply_element_edit(Edit::BindCoordinate(c[1], 0, "L".into()));
    app.apply_variable_edit(VariableEdit::Remove(0));
    assert!(error_shown(&app).is_some());
    let settings = app.document().unwrap().model.settings();
    assert_eq!(settings.variables.len(), 1);
}

#[test]
fn the_move_dialogs_field_applies_when_left_but_not_with_esc() {
    let ctx = egui::Context::default();
    let (mut app, c) = cube(&ctx);
    app.select_explicitly(ElementKind::Point, &[vec![c[1]]]);
    app.handle_action(InputAction::ToggleMoveTool, &ctx);
    app.transform.dialog.goes_to_place[0] = true;
    run_frames_from(&ctx, &mut app, 10, 3);
    let title = app.transform_title();
    eprintln!(
        "TEXTS {:?}",
        drawn_texts(&ctx, &mut app)
            .iter()
            .map(|t| t.0.clone())
            .collect::<Vec<_>>()
    );
    // The title, then the x and its field.
    let texts = drawn_texts(&ctx, &mut app);
    let row = texts.iter().rposition(|(t, _)| *t == title).unwrap();
    let field = (row..row + 6).find(|i| texts[*i].0 == "10").unwrap() - row;
    type_into(&ctx, &mut app, (title, field), "13", Leave::Escape);
    assert!((position(&app, c[1]).x - 10e-3).abs() < 1e-12);
    type_into(&ctx, &mut app, (title, field), "13", Leave::Click);
    assert!((position(&app, c[1]).x - 13e-3).abs() < 1e-12);
}

#[test]
fn a_count_given_by_an_expression_shows_in_the_block_and_the_face_editor() {
    let ctx = egui::Context::default();
    let (mut app, c) = cube(&ctx);
    set_variables(&mut app, &[("n", "7"), ("m", "7.0")]);
    app.select_explicitly(ElementKind::Block, &[crate::selection::element_key(&c)]);
    for (field, text) in [("x1", "n / 2"), ("x2", "m / 2")] {
        type_into(&ctx, &mut app, (field, 1), text, Leave::Enter);
        app.apply_block_window();
    }
    let cells = |app: &ViewportApp| {
        let model = &app.document().unwrap().model;
        model.iter_blocks().next().unwrap().1.cells
    };
    assert_eq!(cells(&app)[..2], [3, 4], "whole: cut off; decimal: rounded");
    // The face with x1 and x2, the block's first four corners.
    let face = crate::selection::element_key(&c[..4]);
    app.select_explicitly(ElementKind::Face, &[face]);
    run_frames_from(&ctx, &mut app, 400, 3);
    let texts = drawn_texts(&ctx, &mut app);
    for shown in ["n / 2 = 3", "m / 2 = 4"] {
        assert!(
            texts.iter().any(|(t, _)| t.contains(shown)),
            "{shown}: {texts:?}"
        );
    }
}

#[test]
fn an_edit_waiting_for_apply_follows_the_variables() {
    let ctx = egui::Context::default();
    let (mut app, c) = cube(&ctx);
    set_variables(&mut app, &[("var1", "12")]);
    app.select_explicitly(ElementKind::Block, &[crate::selection::element_key(&c)]);
    type_into(&ctx, &mut app, ("x1", 1), "var1", Leave::Enter);
    assert!(app.section.is_pending, "not applied");
    set_variables(&mut app, &[("var1", "55")]);
    type_into(&ctx, &mut app, ("x2", 1), "var1", Leave::Enter);
    let texts = drawn_texts(&ctx, &mut app);
    let shown = |text: &str| texts.iter().filter(|(t, _)| t.contains(text)).count();
    assert_eq!((shown("var1 = 55"), shown("var1 = 12")), (2, 0));
    // A new name reaches it too.
    app.apply_variable_edit(VariableEdit::Name(0, "n".into()));
    run_frames_from(&ctx, &mut app, 2000, 2);
    app.apply_block_window();
    let model = &app.document().unwrap().model;
    let (id, block) = model.iter_blocks().next().unwrap();
    assert_eq!(block.cells[..2], [55, 55]);
    let bounds = &model.settings().cell_expressions[&id];
    for bound in bounds.iter().flatten() {
        assert_eq!((bound.expression.as_str(), bound.value), ("n", 55.0));
    }
}

#[test]
fn an_edit_waiting_for_apply_keeps_the_number_of_a_variable_that_is_removed() {
    let ctx = egui::Context::default();
    let (mut app, c) = cube(&ctx);
    set_variables(&mut app, &[("var1", "12")]);
    app.select_explicitly(ElementKind::Block, &[crate::selection::element_key(&c)]);
    type_into(&ctx, &mut app, ("x1", 1), "var1", Leave::Enter);
    app.apply_variable_edit(VariableEdit::Remove(0));
    run_frames_from(&ctx, &mut app, 2000, 2);
    app.apply_block_window();
    let model = &app.document().unwrap().model;
    assert_eq!(model.iter_blocks().next().unwrap().1.cells[0], 12);
    assert!(model.settings().cell_expressions.is_empty());
}

#[test]
fn enter_on_the_place_a_point_has_anchors_it() {
    let ctx = egui::Context::default();
    let (mut app, c) = cube(&ctx);
    let is_anchored = |app: &ViewportApp| {
        let model = &app.document().unwrap().model;
        model.vertex(c[1]).unwrap().is_anchored
    };
    app.select_explicitly(ElementKind::Point, &[vec![c[1]]]);
    type_into(&ctx, &mut app, ("Position", 2), "10", Leave::Tab);
    assert!(!is_anchored(&app), "only looked at");
    type_into(&ctx, &mut app, ("Position", 2), "10", Leave::Enter);
    assert!(is_anchored(&app));
}

#[test]
fn a_control_point_picked_on_its_own_goes_where_it_is_typed() {
    let ctx = egui::Context::default();
    let (mut app, c) = cube(&ctx);
    let edge = crate::selection::element_key(&[c[0], c[1]]);
    app.select_explicitly(ElementKind::Line, std::slice::from_ref(&edge));
    let spline = crate::input::shortcuts::EdgeShapeChoice::Spline;
    app.handle_action(InputAction::SetEdgeShape(spline), &ctx);
    let point = crate::selection::ControlPoint::new(edge[0], edge[1], 1);
    app.pick.selection.replace_control_points(&[point]);
    // In the Element section, then in the options of the Move tool above it.
    for (y, with_tool) in [(4.0, false), (-3.0, true)] {
        if with_tool {
            app.handle_action(InputAction::ToggleMoveTool, &ctx);
        }
        let at = app.single_control_point().expect("still picked").1;
        type_into(
            &ctx,
            &mut app,
            ("Position", 4),
            &y.to_string(),
            Leave::Enter,
        );
        let now = app.single_control_point().expect("still picked").1;
        assert!((now.y - y * 1e-3).abs() < 1e-12, "{now}");
        assert!((now.x - at.x).abs() < 1e-12 && (now.z - at.z).abs() < 1e-12);
    }
}
