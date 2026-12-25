//! The step tree: a square drawn as four vertices and four edges, closed automatically, and a
//! box beside it. Pictures of the tree, of what the pointer tells, the menu, a suppressed
//! step and an opened one. They go to `target/step-tree`: they are for looking at while the
//! tree is built up, not for the documentation yet.

use super::*;
use crate::app::step_rows::TreeRow;
use crate::app::step_tree::row_id;
use crate::editing::create::Corner;
use crate::editing::step_opened::OpenedKind;
use crate::editing::steps::{StepAction, StepCells, StepCorner};

/// Where the row of step `index` is on screen.
fn row(index: usize) -> impl Fn(&mut Stage<'_>) -> egui::Pos2 + 'static {
    move |stage| {
        let rect = stage.ctx.read_response(row_id(index)).expect("shown").rect;
        egui::pos2(rect.left() + 130.0, rect.center().y)
    }
}

/// Draws the square and the box.
fn draw(stage: &mut Stage<'_>) {
    let app = &mut stage.app;
    app.has_step_tree = true;
    app.project_overrides.closes_automatically = Some(true);
    let mut ids = Vec::new();
    for at in [(0.0, 0.0), (1.0, 0.0), (1.0, 1.0), (0.0, 1.0)] {
        let corner = app
            .step_corner(Corner::New(DVec3::new(at.0, at.1, 0.0)))
            .expect("open");
        ids.push(corner.point);
        app.take_step(StepAction::Vertex { corner });
    }
    for i in 0..4 {
        app.take_step(StepAction::Edge {
            corners: [ids[i], ids[(i + 1) % 4]].map(StepCorner::picked),
        });
    }
    let top = [(0.0, 0.0), (1.0, 0.0), (1.0, 1.0), (0.0, 1.0)]
        .map(|(x, y)| Corner::New(DVec3::new(x, y, 1.0)));
    let top = app.step_corners(top).expect("open");
    let corners = std::array::from_fn(|i| match i.checked_sub(4) {
        None => StepCorner::picked(ids[i]),
        Some(i) => top[i].clone(),
    });
    app.take_step(StepAction::Block {
        corners: Box::new(corners),
        faces: Vec::new(),
        cells: StepCells {
            fallback: 10,
            typed: None,
            links: Default::default(),
        },
    });
}

/// Extrudes the top and the right side of the box; then a block takes the place on the right.
fn extrude_two(stage: &mut Stage<'_>) {
    let app = &mut stage.app;
    app.suppress_step(4, false);
    app.hide_step(9, false);
    let step = app.history.steps().steps()[9].clone();
    let b: Vec<VertexId> = step.action.corners().iter().map(|c| c.point).collect();
    let keys = [[b[4], b[5], b[6], b[7]], [b[1], b[2], b[5], b[6]]]
        .map(|face| crate::selection::element_key(&face));
    app.select_explicitly(ElementKind::Face, &keys);
    app.extrude_faces();
    app.notices.clear();
}

/// Types `text` in field `index` of the active transform tool.
fn type_total(app: &mut crate::app::ViewportApp, index: usize, text: &str) {
    use crate::app::step_moves::{TypedChange, step_value};
    use crate::ui::number_field::{FieldUnit, read};
    app.sync_tool_step();
    let total = app.tool_total().expect("something is picked");
    let value = read(&app.field_variables(), text, FieldUnit::Length).expect("a number");
    let typed = match app.mouse_tool {
        crate::selection::MouseTool::Rotate => {
            TypedChange::Turn(total.axes.col(index), step_value(&value, 1.0))
        }
        _ => TypedChange::Distance(index, value, false),
    };
    app.take_typed_total(&total, typed);
}

/// Moves the block with a variable, turns what was extruded, and deletes the square's face.
fn move_and_turn(stage: &mut Stage<'_>) {
    let app = &mut stage.app;
    let block = app.history.steps().steps()[9].action.corners().to_vec();
    let block: Vec<VertexId> = block.iter().map(|c| c.point).collect();
    app.select_explicitly(ElementKind::Block, &[crate::selection::element_key(&block)]);
    app.mouse_tool = crate::selection::MouseTool::Move;
    type_total(app, 0, "0.5");
    type_total(app, 1, "0.25");
    let corner = crate::selection::element_key(&[block[6]]);
    app.select_explicitly(ElementKind::Point, &[corner]);
    type_total(app, 2, "0.3");
    app.select_explicitly(ElementKind::Block, &[crate::selection::element_key(&block)]);
    app.mouse_tool = crate::selection::MouseTool::Rotate;
    type_total(app, 2, "15");
    app.notices.clear();
}

/// Copies the box in a row, then cuts an edge of the first one.
fn copy_and_cut(stage: &mut Stage<'_>) {
    use crate::app::replicate_window::ReplicateMode;
    let app = &mut stage.app;
    for index in [10, 11, 12, 13] {
        app.suppress_step(index, true);
    }
    let block = app.history.steps().steps()[9].action.corners().to_vec();
    let block: Vec<VertexId> = block.iter().map(|c| c.point).collect();
    let pick = [crate::selection::element_key(&block)];
    app.leave_transform_tools();
    app.select_explicitly(ElementKind::Block, &pick);
    app.open_replicate_window(ReplicateMode::Polar);
    if let Some(window) = &mut app.replicate_window {
        window.point = DVec3::new(-0.5, 0.0, 0.0);
        window.copies = 4;
    }
    app.apply_replicate_window();
    app.cut_edge(block[0], block[4], 0.4);
    app.open_step(14);
    app.notices.clear();
}

/// Shapes, cells, a grading and a length on the box.
fn adjust(stage: &mut Stage<'_>) {
    let app = &mut stage.app;
    let step = app.history.steps().steps()[9].clone();
    let b: Vec<_> = step.action.corners().iter().map(|c| c.point).collect();
    let edge = |i: usize, j: usize| crate::selection::element_key(&[b[i], b[j]]);
    let mut new = 16;
    for (ends, choice) in [
        ((5, 6), crate::input::shortcuts::EdgeShapeChoice::Spline),
        ((4, 5), crate::input::shortcuts::EdgeShapeChoice::Arc),
    ] {
        app.select_explicitly(ElementKind::Line, &[edge(ends.0, ends.1)]);
        app.set_edge_shape(choice);
        new += 1;
    }
    let model = &app.document().expect("open").model;
    let curved = crate::editing::edge_shapes::edge_shape(model, b[4], b[5]).expect("there");
    let shape = crate::editing::edge_shapes::flipped_arc(curved.0, curved.1, &curved.2);
    let curve = crate::editing::step_adjustments::curve(model, b[4], b[5], &shape);
    app.take_adjustments(
        text_src::Message::new(text_src::status::step::SHAPE_EDGE),
        curve.into_iter().collect(),
    );
    let last = (app.document().expect("open").model.iter_blocks())
        .last()
        .expect("blocks")
        .1
        .vertices;
    app.open_block_window_on(last);
    if let Some(window) = &mut app.block_window {
        window.counts[0] = 24;
        window.gradings[1] = crate::app::block_window::DirectionGrading::Ratio(4.0);
    }
    app.apply_block_window();
    app.open_step(new + 1);
    app.notices.clear();
}

/// A patch, a plane above the box, and its dialog.
fn mark(stage: &mut Stage<'_>) {
    let app = &mut stage.app;
    let step = app.history.steps().steps()[9].clone();
    let b: Vec<_> = step.action.corners().iter().map(|c| c.point).collect();
    let front = crate::selection::element_key(&[b[4], b[5], b[6], b[7]]);
    app.assign_faces_to(
        std::slice::from_ref(&front),
        crate::editing::patches::PatchTarget::New {
            name: "lid".to_string(),
            patch_type: mesh_model::PatchType::Wall,
            groups: Vec::new(),
        },
    );
    app.select_explicitly(ElementKind::Face, &[front]);
    app.open_reference_window();
    app.take_reference_window();
    app.notices.clear();
}

/// Two edges of the box as long as each other, one of them moved.
fn relate(stage: &mut Stage<'_>) {
    let app = &mut stage.app;
    let step = app.history.steps().steps()[9].clone();
    let b: Vec<_> = step.action.corners().iter().map(|c| c.point).collect();
    let edge = |i: usize, j: usize| crate::selection::element_key(&[b[i], b[j]]);
    app.select_explicitly(ElementKind::Line, &[edge(0, 3)]);
    app.selection.add(ElementKind::Line, &edge(1, 2));
    app.add_relation(mesh_model::RelationKind::LengthRatio);
    app.set_typed_relation(0, "1.5");
    app.notices.clear();
}

/// An opened file: folded away by kind, its blocks unfolded with one off, and as a list.
fn opened() -> Vec<Step> {
    let mut steps = vec![
        open(MIXER),
        with(|stage| {
            stage.app.has_step_tree = true;
            stage.app.is_step_list = false;
            stage.quiet();
        }),
        act(InputAction::FitAll),
        Step::Wait(1.0),
    ];
    steps.extend(snap_as("../../../target/step-tree/opened"));
    steps.push(with(|stage| {
        let app = &mut stage.app;
        app.step_tree
            .toggled
            .insert(TreeRow::Kind(OpenedKind::Blocks));
        let steps = app.history.steps().steps();
        let block = (steps.iter())
            .position(|step| step.opened_kind() == Some(OpenedKind::Blocks))
            .expect("a block");
        app.suppress_step(block + 1, true);
        app.open_step(block);
        stage.quiet();
    }));
    steps.push(Step::Wait(1.0));
    steps.extend(snap_as("tools/step-tree-opened"));
    steps.push(with(|stage| stage.app.is_step_list = true));
    steps.push(Step::Wait(1.0));
    steps.extend(snap_as("../../../target/step-tree/opened-list"));
    steps
}

/// The pictures.
pub(super) fn step_tree() -> Vec<Step> {
    let mut steps = vec![
        with(|stage| new_dictionary(stage, "stepTree")),
        with(draw),
        act(InputAction::FitAll),
        with(|stage| stage.quiet()),
        pointer(row(4)),
        Step::Wait(1.0),
    ];
    steps.extend(snap_as("../../../target/step-tree/tree"));
    steps.push(click(egui::PointerButton::Secondary, row(0)));
    steps.push(Step::Wait(0.6));
    steps.extend(snap_as("../../../target/step-tree/menu"));
    steps.push(with(|stage| {
        stage.app.suppress_step(4, true);
        stage.app.hide_step(9, true);
    }));
    steps.push(click(egui::PointerButton::Primary, row(8)));
    steps.push(pointer(row(8)));
    steps.push(Step::Wait(1.0));
    steps.extend(snap_as("../../../target/step-tree/suppressed"));
    steps.push(with(extrude_two));
    steps.push(act(InputAction::FitAll));
    steps.push(pointer(row(10)));
    steps.push(Step::Wait(1.0));
    steps.extend(snap_as("../../../target/step-tree/extruded"));
    steps.push(with(move_and_turn));
    steps.push(act(InputAction::FitAll));
    steps.push(pointer(row(11)));
    steps.push(Step::Wait(1.0));
    steps.extend(snap_as("../../../target/step-tree/turned"));
    steps.push(click(egui::PointerButton::Primary, row(11)));
    steps.push(pointer(row(12)));
    steps.push(Step::Wait(1.0));
    steps.extend(snap_as("../../../target/step-tree/moved"));
    steps.push(with(copy_and_cut));
    steps.push(act(InputAction::FitAll));
    steps.push(pointer(row(14)));
    steps.push(Step::Wait(1.0));
    steps.extend(snap_as("tools/step-tree"));
    steps.push(with(|stage| stage.app.open_step(15)));
    steps.push(pointer(row(15)));
    steps.push(Step::Wait(1.0));
    steps.extend(snap_as("../../../target/step-tree/cut"));
    steps.push(with(adjust));
    steps.push(act(InputAction::FitAll));
    steps.push(pointer(row(19)));
    steps.push(Step::Wait(1.0));
    steps.extend(snap_as("../../../target/step-tree/cells"));
    steps.push(with(|stage| stage.app.open_step(18)));
    steps.push(pointer(row(18)));
    steps.push(Step::Wait(1.0));
    steps.extend(snap_as("../../../target/step-tree/curve"));
    steps.push(with(mark));
    steps.push(pointer(row(20)));
    steps.push(Step::Wait(1.0));
    steps.extend(snap_as("../../../target/step-tree/plane"));
    steps.push(with(|stage| stage.app.open_step(20)));
    steps.push(pointer(row(21)));
    steps.push(Step::Wait(1.0));
    steps.extend(snap_as("../../../target/step-tree/patch"));
    steps.push(with(relate));
    steps.push(pointer(row(22)));
    steps.push(Step::Wait(1.0));
    steps.extend(snap_as("../../../target/step-tree/relation"));
    steps.push(with(|stage| {
        stage.app.step_tree.open = None;
        stage.app.notices.clear();
    }));
    steps.push(act(InputAction::ShowRelations));
    steps.push(Step::Wait(1.0));
    steps.extend(snap_as("../../../target/step-tree/relations"));
    steps.push(with(|stage| {
        stage.app.leave_transform_tools();
        stage.app.is_step_list = true;
    }));
    steps.push(pointer(row(14)));
    steps.push(Step::Wait(1.0));
    steps.extend(snap_as("../../../target/step-tree/list"));
    steps.extend(opened());
    steps
}
