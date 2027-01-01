//! Edge shapes, cells, grading and block lengths as steps: each tool, doing them again after
//! earlier steps changed, elements that were cut, and the file.

use super::step_builds::assert_travels;
use super::step_moves::pick_block;
use super::step_tree::{
    active, app_with_tree, assert_steps_give_the_model, corners_of, draw_box, exported, extrude,
    reopened, says, type_coordinate,
};
use super::*;
use crate::app::block_window::DirectionGrading;
use crate::app::edge_shape_fields::{EdgePlace, ShapeFields};
use crate::app::element_section::Edit;
use crate::app::step_tree::Typed;
use crate::editing::edge_shapes::{ShapeKind, edge_shape};
use crate::editing::step_adjustments::{Adjustment, CellSettings};
use crate::editing::steps::{Origin, StepAction, StepOutcome, StepValue};
use crate::input::shortcuts::EdgeShapeChoice;
use crate::input::shortcuts::InputAction;
use crate::selection::ElementKind;
use crate::selection::{ControlPoint, element_key};
use mesh_model::{GradingEntry, LineShape, VertexId};

fn adjustment(app: &ViewportApp, index: usize) -> Adjustment {
    match &app.history.edits.steps().steps()[index].action {
        StepAction::Adjust(adjustment) => adjustment.as_ref().clone(),
        other => panic!("{other:?}"),
    }
}

/// Changes step `index` as its dialog does.
fn change(app: &mut ViewportApp, index: usize, change: impl FnOnce(&mut Adjustment)) {
    let mut own = adjustment(app, index);
    change(&mut own);
    app.take_typed(index, Typed::Adjust(Box::new(own)));
}

fn n_steps(app: &ViewportApp) -> usize {
    app.history.edits.steps().steps().len()
}

fn shape(app: &ViewportApp, a: VertexId, b: VertexId) -> LineShape {
    let model = &app.document().unwrap().model;
    edge_shape(model, a, b).expect("an edge").2
}

fn arc_point(app: &ViewportApp, a: VertexId, b: VertexId) -> DVec3 {
    match shape(app, a, b) {
        LineShape::ArcThroughPoint(point) => point,
        other => panic!("{other:?}"),
    }
}

fn at(app: &ViewportApp, id: VertexId) -> DVec3 {
    let model = &app.document().unwrap().model;
    model.vertex(id).unwrap().world_position
}

fn pick_edges(app: &mut ViewportApp, edges: &[(VertexId, VertexId)]) {
    let keys: Vec<_> = edges.iter().map(|(a, b)| element_key(&[*a, *b])).collect();
    app.select_explicitly(ElementKind::Line, &keys);
}

fn give_shape(
    ctx: &egui::Context,
    app: &mut ViewportApp,
    edges: &[(VertexId, VertexId)],
    choice: EdgeShapeChoice,
) {
    pick_edges(app, edges);
    app.handle_action(InputAction::SetEdgeShape(choice), ctx);
}

/// The cells of the block furthest along x.
fn cells(app: &ViewportApp, index: usize) -> [u32; 3] {
    let model = &app.document().unwrap().model;
    model.iter_blocks().nth(index).unwrap().1.cells
}

/// Types counts into Edit block on the block of step `index` and applies them.
fn edit_block(
    app: &mut ViewportApp,
    index: usize,
    edit: impl FnOnce(&mut crate::app::block_window::BlockWindow),
) {
    pick_block(app, index);
    app.open_block_window();
    edit(app.windows.block.as_mut().unwrap());
    app.apply_block_window();
}

#[test]
fn an_arc_follows_its_edge_and_is_made_again_where_it_is_by_then() {
    let ctx = egui::Context::default();
    let mut app = app_with_tree(&ctx, "arc_step");
    draw_box(&mut app);
    let b = corners_of(&app, 9);
    give_shape(&ctx, &mut app, &[(b[4], b[5])], EdgeShapeChoice::Arc);
    assert_eq!(n_steps(&app), 11, "{:?}", app.notice_text());
    assert_eq!(app.step_tree.open, Some(10));
    let first = arc_point(&app, b[4], b[5]);
    assert!(first.y < 0.0 && first.z > 1.0, "{first}");
    assert_eq!(
        app.history.edits.steps().origins()[10],
        [Origin::Step(9)].into()
    );

    // Its point is typed in Edit edge: a step of its own, and typed again the same one.
    let typed = |app: &mut ViewportApp, to: DVec3| {
        pick_edges(app, &[(b[4], b[5])]);
        app.open_edge_window();
        let place = EdgePlace {
            start: at(app, b[4]),
            end: at(app, b[5]),
            side: DVec3::Z,
        };
        let factor = app.metres_per_unit();
        let window = app.windows.edge.as_mut().unwrap();
        window.shape = ShapeFields::of(&place, &LineShape::ArcThroughPoint(to), factor);
        app.apply_edge_window();
    };
    typed(&mut app, DVec3::new(0.5, -0.25, 1.0));
    typed(&mut app, DVec3::new(0.5, -0.5, 1.0));
    assert_eq!(n_steps(&app), 12, "{:?}", app.notice_text());
    assert_eq!(
        app.history.edits.steps().origins()[11],
        [Origin::Step(10)].into()
    );
    assert_steps_give_the_model(&app);

    // The box is made elsewhere, and higher: both shapes go along.
    for corner in 4..8 {
        type_coordinate(&mut app, 9, corner, 2, "3");
    }
    assert_eq!(arc_point(&app, b[4], b[5]), DVec3::new(0.5, -0.5, 3.0));
    let mut back = assert_travels(&ctx, &mut app, "arc_back");
    let b = corners_of(&back, 9);
    back.suppress_step(11, true);
    let again = arc_point(&back, b[4], b[5]);
    assert!((again.z - 3.0).abs() > 0.1 && again.y < 0.0, "{again}");
    back.suppress_step(10, true);
    assert_eq!(shape(&back, b[4], b[5]), LineShape::Straight);
    back.suppress_step(11, false);
    assert_eq!(arc_point(&back, b[4], b[5]), DVec3::new(0.5, -0.5, 3.0));
    // The dialogs draw.
    for index in [10, 11] {
        back.open_step(index);
        run_frames_from(&ctx, &mut back, 40 + 4 * index, 2);
    }
}

#[test]
fn a_curve_turns_with_a_block_that_was_turned_before_it() {
    let ctx = egui::Context::default();
    let mut app = app_with_tree(&ctx, "curve_turns");
    draw_box(&mut app);
    let b = corners_of(&app, 9);
    pick_block(&mut app, 9);
    app.type_in_tool(MouseTool::Rotate, 2, "0.001");
    app.pick.mouse_tool = MouseTool::Select;
    // An upright edge, along the axis of the turn.
    give_shape(&ctx, &mut app, &[(b[0], b[4])], EdgeShapeChoice::Arc);
    let key = ControlPoint::new(b[0], b[4], 0);
    app.pick.selection.replace_control_points(&[key]);
    app.move_selection_by(
        DVec3::new(-0.1, -0.1, 0.0),
        crate::app::transform::Placement::Dragged,
    );
    assert_eq!(n_steps(&app), 13, "{:?}", app.notice_text());
    let centre = DVec3::new(0.5, 0.5, 0.5);
    let before = arc_point(&app, b[0], b[4]) - centre;
    app.take_typed(
        10,
        Typed::Change(crate::app::step_moves::TypedChange::Angle(
            crate::ui::number_field::read(
                &app.field_variables(),
                "90",
                crate::ui::number_field::FieldUnit::Plain,
            )
            .unwrap(),
        )),
    );
    let after = arc_point(&app, b[0], b[4]) - centre;
    let expected = DVec3::new(-before.y, before.x, before.z);
    assert!(after.distance(expected) < 1e-4, "{before} {after}");
    assert_steps_give_the_model(&app);
    assert_travels(&ctx, &mut app, "curve_turns_back");
}

#[test]
fn a_cut_edge_takes_a_straight_shape_but_no_curve() {
    let ctx = egui::Context::default();
    let mut app = app_with_tree(&ctx, "cut_edge_shapes");
    draw_box(&mut app);
    let b = corners_of(&app, 9);
    // A cut that is off while the edges are shaped.
    app.cut_edge(b[0], b[1], 0.5);
    assert_eq!(n_steps(&app), 11);
    app.suppress_step(10, true);
    give_shape(&ctx, &mut app, &[(b[4], b[5])], EdgeShapeChoice::Spline);
    give_shape(&ctx, &mut app, &[(b[4], b[5])], EdgeShapeChoice::Straight);
    edit_block(&mut app, 9, |window| window.counts = [12, 10, 10]);
    assert_eq!((n_steps(&app), active(&app).len()), (14, 13));
    app.suppress_step(10, false);
    let outcome =
        |app: &ViewportApp, i: usize| app.history.edits.steps().steps()[i].outcome.clone();
    assert!(matches!(outcome(&app, 11), StepOutcome::Missing(_)));
    assert_eq!(outcome(&app, 12), StepOutcome::Active);
    assert!(
        matches!(outcome(&app, 13), StepOutcome::Missing(_)),
        "the count was that of the whole block"
    );
    assert_steps_give_the_model(&app);
    app.suppress_step(10, true);
    assert_eq!(cells(&app, 0), [12, 10, 10]);
    assert_travels(&ctx, &mut app, "cut_edge_back");
}

#[test]
fn points_of_a_curve_are_added_taken_out_copied_and_flipped() {
    let ctx = egui::Context::default();
    let mut app = app_with_tree(&ctx, "edge_points");
    draw_box(&mut app);
    let b = corners_of(&app, 9);
    let n_points = |app: &ViewportApp| {
        let shape = shape(app, b[4], b[5]);
        crate::editing::edge_shapes::interior_points(&shape).map_or(0, <[DVec3]>::len)
    };
    give_shape(&ctx, &mut app, &[(b[4], b[5])], EdgeShapeChoice::PolyLine);
    assert_eq!(n_points(&app), 3);
    use crate::editing::step_adjustments::PointEdit;
    assert!(app.take_point_edit((b[4], b[5]), PointEdit::Insert(3)));
    assert!(app.take_point_edit((b[4], b[5]), PointEdit::Remove(0)));
    assert_eq!((n_steps(&app), n_points(&app)), (13, 3));
    app.pick
        .selection
        .replace_control_points(&[0, 2].map(|i| ControlPoint::new(b[4], b[5], i)));
    app.handle_action(InputAction::DeleteSelection, &ctx);
    assert_eq!(
        (n_steps(&app), n_points(&app)),
        (14, 1),
        "{:?}",
        app.notice_text()
    );
    pick_edges(&mut app, &[(b[4], b[5])]);
    app.handle_action(InputAction::CopyEdgeShape, &ctx);
    assert_eq!(n_steps(&app), 15, "{:?}", app.notice_text());
    assert!(matches!(shape(&app, b[7], b[6]), LineShape::PolyLine(_)));
    assert_steps_give_the_model(&app);
    let mut back = assert_travels(&ctx, &mut app, "edge_points_back");
    for index in 10..15 {
        back.open_step(index);
        run_frames_from(&ctx, &mut back, 40 + 4 * index, 2);
    }

    // The shape is an arc instead: its one point can be neither the fourth nor go first.
    change(&mut app, 10, |own| match own {
        Adjustment::Shape { kind, .. } => *kind = ShapeKind::Arc,
        _ => unreachable!(),
    });
    let off: Vec<usize> = (0..15).filter(|i| !active(&app).contains(i)).collect();
    assert_eq!(off, [11, 12]);
    assert_steps_give_the_model(&app);

    let mut app = app_with_tree(&ctx, "flip_step");
    draw_box(&mut app);
    let b = corners_of(&app, 9);
    give_shape(&ctx, &mut app, &[(b[4], b[5])], EdgeShapeChoice::Arc);
    let out = arc_point(&app, b[4], b[5]);
    assert!(app.take_point_edit((b[5], b[4]), PointEdit::Flip));
    assert!(arc_point(&app, b[4], b[5]).y > 0.0 && out.y < 0.0);
    change(&mut app, 10, |own| match own {
        Adjustment::Shape { kind, .. } => *kind = ShapeKind::Straight,
        _ => unreachable!(),
    });
    assert!(matches!(
        app.history.edits.steps().steps()[11].outcome,
        StepOutcome::Refused(_)
    ));
}

#[test]
fn edit_edge_is_up_to_three_steps_and_one_undo() {
    let ctx = egui::Context::default();
    let mut app = app_with_tree(&ctx, "edit_edge_steps");
    draw_box(&mut app);
    let b = corners_of(&app, 9);
    pick_edges(&mut app, &[(b[0], b[1])]);
    app.open_edge_window();
    let (start, end) = {
        let window = app.windows.edge.as_ref().unwrap();
        (window.start, window.end)
    };
    let place = EdgePlace {
        start: at(&app, start),
        end: at(&app, end),
        side: -DVec3::Y,
    };
    let factor = app.metres_per_unit();
    let window = app.windows.edge.as_mut().unwrap();
    let arc = LineShape::ArcThroughPoint(DVec3::new(0.5, -0.3, 0.0));
    window.shape = ShapeFields::of(&place, &arc, factor);
    window.copies_to_matching = true;
    window.grading = Some(DirectionGrading::Ratio(3.0));
    app.apply_edge_window();
    assert_eq!(n_steps(&app), 13, "{:?}", app.notice_text());
    let model = &app.document().unwrap().model;
    let entries = model.iter_blocks().next().unwrap().1.grading.edge_entries();
    assert_eq!(entries[0], GradingEntry::Single(3.0));
    assert_eq!(entries[1], GradingEntry::Single(1.0));
    assert!(matches!(
        shape(&app, b[4], b[5]),
        LineShape::ArcThroughPoint(_)
    ));
    assert_steps_give_the_model(&app);
    let mut back = assert_travels(&ctx, &mut app, "edit_edge_back");
    for index in 10..13 {
        back.open_step(index);
        run_frames_from(&ctx, &mut back, 40 + 4 * index, 2);
    }
    app.handle_action(InputAction::Undo, &ctx);
    let _ = wait_until_idle(&ctx, &mut app, 200);
    assert_eq!(n_steps(&app), 10);
}

#[test]
fn cells_keep_only_what_was_changed_and_add_up() {
    let ctx = egui::Context::default();
    let mut app = app_with_tree(&ctx, "cells_step");
    draw_box(&mut app);
    edit_block(&mut app, 9, |window| {
        window.counts[0] = 14;
        window.links[0] = Some("2*n".to_string());
        window.gradings[1] = DirectionGrading::Ratio(5.0);
    });
    assert_eq!(n_steps(&app), 11, "{:?}", app.notice_text());
    assert_eq!(app.step_tree.open, None, "the Element section shows it");
    app.open_step(10);
    assert!(
        app.has_fields_of_editor(),
        "and with the step open, that does"
    );
    edit_block(&mut app, 9, |window| window.counts[2] = 6);
    assert_eq!(n_steps(&app), 11, "the same step goes on");
    let Adjustment::Cells { settings, .. } = adjustment(&app, 10) else {
        panic!("cells");
    };
    let expression = |d: usize| settings.counts[d].as_ref().map(|c| c.expression.clone());
    assert_eq!(expression(0), Some(Some("2*n".to_string())));
    assert_eq!((expression(1), expression(2)), (None, Some(None)));
    assert_eq!(cells(&app, 0), [14, 10, 6]);

    // The other count still is that of the block's own step.
    let input = crate::ui::number_field::read(
        &app.field_variables(),
        "8",
        crate::ui::number_field::FieldUnit::Plain,
    )
    .unwrap();
    app.take_typed(9, Typed::Cells(1, input));
    assert_eq!(cells(&app, 0), [14, 8, 6]);
    assert_steps_give_the_model(&app);

    // A block that grew on it, whose cells reach back through the face they share.
    let b = corners_of(&app, 9);
    extrude(&mut app, &[vec![b[4], b[5], b[6], b[7]]]);
    let model = &app.document().unwrap().model;
    let upper = model.iter_blocks().last().unwrap().1.vertices;
    app.open_block_window_on(upper);
    let window = app.windows.block.as_mut().unwrap();
    let d = window.counts.iter().position(|n| *n == 14).unwrap();
    (window.counts[d], window.links[d]) = (20, None);
    app.apply_block_window();
    assert_eq!((n_steps(&app), cells(&app, 0)[0]), (13, 20));
    // Typed in the first step again, it wins over the later one.
    change(&mut app, 10, |own| match own {
        Adjustment::Cells { settings, .. } => settings.counts[0] = Some(StepValue::number(9.0)),
        _ => unreachable!(),
    });
    assert_eq!(cells(&app, 0)[0], 9);
    assert!(cells(&app, 1).contains(&9));
    assert_steps_give_the_model(&app);
    let mut back = assert_travels(&ctx, &mut app, "cells_back");
    back.open_step(10);
    run_frames_from(&ctx, &mut back, 40, 2);
}

#[test]
fn a_block_gets_a_length_and_edges_are_graded_one_by_one() {
    let ctx = egui::Context::default();
    let mut app = app_with_tree(&ctx, "length_step");
    draw_box(&mut app);
    let block = app
        .document()
        .unwrap()
        .model
        .iter_blocks()
        .next()
        .unwrap()
        .0;
    let long = |value: f64, expression: Option<&str>| StepValue {
        value,
        expression: expression.map(str::to_string),
    };
    app.apply_element_edit(Edit::BlockLength(block, 0, long(2.0, None)));
    app.apply_element_edit(Edit::BlockLength(block, 0, long(0.0, Some("n/2"))));
    assert_eq!(n_steps(&app), 11, "{:?}", app.notice_text());
    let b = corners_of(&app, 9);
    // The dictionary divides whole numbers as whole numbers.
    assert_eq!(at(&app, b[1]).x, 3.0);
    edit_block(&mut app, 9, |window| {
        window.set_edge_grading(true);
        window.edge_gradings[1] = DirectionGrading::Ratio(2.0);
    });
    let Adjustment::Cells { settings, .. } = adjustment(&app, 11) else {
        panic!("cells");
    };
    assert_eq!(settings.edges.keys().copied().collect::<Vec<_>>(), [1]);
    change(&mut app, 10, |own| match own {
        Adjustment::Length { length, .. } => *length = StepValue::number(-1.0),
        _ => unreachable!(),
    });
    assert!(app.notice_text().unwrap().contains("above 0"));
    assert_eq!(at(&app, b[1]).x, 3.0, "it keeps what it had");
    assert_steps_give_the_model(&app);
    let mut back = assert_travels(&ctx, &mut app, "length_back");
    for index in [10, 11] {
        back.open_step(index);
        run_frames_from(&ctx, &mut back, 40 + 4 * index, 2);
    }
}

#[test]
fn a_file_with_other_shapes_cells_and_gradings_gets_steps_that_set_them() {
    let ctx = egui::Context::default();
    let mut app = app_with_tree(&ctx, "outside_sets");
    draw_box(&mut app);
    // Copies: their cells are no step's own value.
    pick_block(&mut app, 9);
    app.open_replicate_window(crate::input::shortcuts::ReplicateKind::Linear);
    let window = app.windows.replicate.as_mut().unwrap();
    (window.is_one_instance, window.spacing) = (false, 5.0);
    app.apply_replicate_window();
    let b = corners_of(&app, 9);
    give_shape(&ctx, &mut app, &[(b[4], b[5])], EdgeShapeChoice::Arc);
    let text = exported(&mut app);
    let n = n_steps(&app);
    let changed = |from: &str, to: &str| {
        let is_own = |line: &str| !line.trim_start().starts_with("//");
        let mut lines: Vec<String> = text.lines().map(str::to_string).collect();
        let line = (lines.iter_mut())
            .filter(|line| is_own(line) && line.contains(from))
            .last()
            .unwrap_or_else(|| panic!("{from} in\n{text}"));
        *line = line.replacen(from, to, 1);
        lines.join("\n") + "\n"
    };
    for (name, from, to) in [
        ("cells", "(10 10 10)", "(10 7 10)"),
        ("grading", "simpleGrading (1 1 1)", "simpleGrading (1 4 1)"),
        ("arc", "arc ", "// arc "),
    ] {
        let edited = changed(from, to);
        let mut back = reopened(&ctx, &format!("outside_set_{name}"), &edited);
        assert!(
            says(&back, "other values"),
            "{name}: {:?}",
            back.notice_text()
        );
        assert_eq!(n_steps(&back), n + 1, "{name}");
        assert_steps_give_the_model(&back);
        let again = exported(&mut back);
        let back = reopened(&ctx, &format!("outside_set_{name}_again"), &again);
        assert!(says(&back, "steps read"), "{name}");
    }
}

#[test]
fn a_handle_is_dragged_and_a_projection_chosen_with_the_tree_on() {
    let ctx = egui::Context::default();
    let mut app = ViewportApp::default();
    let folder = scratch_folder("tree_handles");
    let path = folder.join("blockMeshDict");
    std::fs::copy(Path::new(FIXTURES).join("master.blockMeshDict"), &path).unwrap();
    assert!(app.open_path(&path));
    run_frames(&ctx, &mut app, 3);
    let (a, b) = (app.document().unwrap().model.iter_lines())
        .find(|(_, l)| l.shape == LineShape::Straight)
        .map(|(_, l)| (l.start, l.end))
        .unwrap();
    let n = app.history.edits.steps().n_opened();
    pick_edges(&mut app, &[(a, b)]);
    app.handle_action(InputAction::SetEdgeShape(EdgeShapeChoice::Project), &ctx);
    app.apply_project_window();
    assert_eq!(n_steps(&app), n + 1, "{:?}", app.notice_text());
    assert!(matches!(shape(&app, a, b), LineShape::Project(_)));
    app.open_step(n);
    run_frames_from(&ctx, &mut app, 10, 2);
    give_shape(&ctx, &mut app, &[(a, b)], EdgeShapeChoice::Arc);
    run_frames_from(&ctx, &mut app, 20, 2);
    let point = arc_point(&app, a, b);
    let from = screen_of(&app, point);
    drag(
        &ctx,
        &mut app,
        egui::PointerButton::Primary,
        from,
        from + egui::vec2(20.0, 12.0),
        |_| {},
    );
    assert_eq!(n_steps(&app), n + 3, "{:?}", app.notice_text());
    assert!(arc_point(&app, a, b).distance(point) > 1e-9);
    assert_eq!(app.pick.selection.control_points().len(), 1);
    assert_steps_give_the_model(&app);
}

/// How long shapes, cells and lengths take again on a large mesh. Run it with
/// `--release --ignored`.
#[test]
#[ignore = "a measurement"]
fn measure_doing_many_adjustments_again() {
    let ctx = egui::Context::default();
    let mut app = app_with_tree(&ctx, "measure_adjustments");
    draw_box(&mut app);
    pick_block(&mut app, 9);
    app.open_replicate_window(crate::input::shortcuts::ReplicateKind::Linear);
    let window = app.windows.replicate.as_mut().unwrap();
    (window.copies, window.is_one_instance, window.spacing) = (999, false, 2.0);
    app.apply_replicate_window();
    let model = app.document().unwrap().model.clone();
    let mut tree = app.history.edits.steps().clone();
    let mut new = Vec::new();
    for (block, own) in model.iter_blocks() {
        let (a, b) = (own.vertices[4], own.vertices[5]);
        let edge = crate::editing::step_adjustments::EdgeFrom::between(&model, a, b).unwrap();
        let mut settings = crate::editing::step_adjustments::CellSettings::default();
        settings.counts[0] = Some(StepValue::number(12.0));
        for adjustment in [
            Adjustment::Shape {
                edges: vec![edge.line],
                kind: ShapeKind::Arc,
                geometry: Vec::new(),
                side: DVec3::Z,
            },
            Adjustment::Cells { block, settings },
            Adjustment::Length {
                block,
                direction: 0,
                length: StepValue::number(1.5),
            },
        ] {
            let action = StepAction::Adjust(Box::new(adjustment));
            new.push(crate::editing::steps::Step::new(action));
        }
    }
    tree = tree.with_new(&model, new);
    let start = std::time::Instant::now();
    let (done, _) = tree.redone(&model);
    let time = start.elapsed();
    let is_active =
        |step: &&std::sync::Arc<crate::editing::steps::Step>| step.outcome == StepOutcome::Active;
    let n = done.steps().iter().filter(is_active).count();
    println!(
        "{n} of {} steps on 1000 blocks: {time:?}",
        done.steps().len()
    );
}

#[test]
fn a_cell_step_that_sets_nothing_itself_is_read_again() {
    let ctx = egui::Context::default();
    let mut app = app_with_tree(&ctx, "cells_without_settings");
    draw_box(&mut app);
    let block = app
        .document()
        .unwrap()
        .model
        .iter_blocks()
        .next()
        .unwrap()
        .0;
    let evens_out = Adjustment::Cells {
        block,
        settings: CellSettings::default(),
    };
    assert!(app.take_adjustments(evens_out.title(), vec![evens_out]));
    let text = exported(&mut app);
    let back = reopened(&ctx, "cells_without_settings_again", &text);
    assert_eq!(n_steps(&back), n_steps(&app), "{:?}", back.notice_text());
}
