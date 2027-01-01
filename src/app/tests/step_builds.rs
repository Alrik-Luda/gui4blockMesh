//! Revolve, Pattern, Subdivide, Split, Join and Merge as steps: doing them again with other
//! values, what stands on them, elements that were divided or joined, and the file.

use super::step_moves::pick_block;
use super::step_tree::{
    active, app_with_tree, assert_steps_give_the_model, corners_of, draw_box, edge, exported,
    extrude, reopened, says, vertex,
};
use super::*;
use crate::app::replicate_window::DirectionChoice;
use crate::app::step_tree::Typed;
use crate::editing::step_builds::{Build, MergeInto, PatternKind};
use crate::editing::steps::{Origin, StepAction, StepOutcome, StepValue};
use crate::input::shortcuts::InputAction;
use crate::input::shortcuts::ReplicateKind;
use crate::selection::ElementKind;
use mesh_model::VertexId;

fn build_of(app: &ViewportApp, index: usize) -> Build {
    match &app.history.edits.steps().steps()[index].action {
        StepAction::Build(build) => build.as_ref().clone(),
        other => panic!("{other:?}"),
    }
}

/// Changes the build of step `index` as its dialog does.
fn change(app: &mut ViewportApp, index: usize, change: impl FnOnce(&mut Build)) {
    let mut build = build_of(app, index);
    change(&mut build);
    app.take_typed(index, Typed::Build(Box::new(build)));
}

fn n_steps(app: &ViewportApp) -> usize {
    app.history.edits.steps().steps().len()
}

/// The points of the block furthest in `direction`, at that end.
fn far_face(app: &ViewportApp, direction: DVec3) -> Vec<VertexId> {
    let model = &app.document().unwrap().model;
    let along = |id: VertexId| model.vertex(id).unwrap().world_position.dot(direction);
    let (_, block) = (model.iter_blocks())
        .max_by(|(_, a), (_, b)| {
            let sum =
                |block: &mesh_model::Block| block.vertices.iter().map(|v| along(*v)).sum::<f64>();
            sum(a).total_cmp(&sum(b))
        })
        .unwrap();
    let most = block
        .vertices
        .iter()
        .map(|v| along(*v))
        .fold(f64::MIN, f64::max);
    (block.vertices.iter().copied())
        .filter(|id| (along(*id) - most).abs() < 1e-9)
        .collect()
}

/// The furthest coordinate of the mesh along `axis`.
fn reach(app: &ViewportApp, axis: usize) -> f64 {
    let model = &app.document().unwrap().model;
    (model.iter_vertices()).fold(f64::MIN, |most, (_, v)| most.max(v.world_position[axis]))
}

/// The steps, written and read again, are the same file and give the same mesh.
pub(super) fn assert_travels(
    ctx: &egui::Context,
    app: &mut ViewportApp,
    name: &str,
) -> ViewportApp {
    assert_steps_give_the_model(app);
    let text = exported(app);
    let mut back = reopened(ctx, name, &text);
    assert!(
        says(&back, "steps read") || says(&back, "1 step read"),
        "{:?}\n{text}",
        back.notice_text()
    );
    assert_eq!(n_steps(&back), n_steps(app));
    assert_eq!(
        exported(&mut back),
        text,
        "written again, it is the same file"
    );
    assert_eq!(active(&back), active(app));
    assert_steps_give_the_model(&back);
    back
}

/// Opens the Pattern window on the block of step `index` and applies it after `set`.
fn pattern(
    app: &mut ViewportApp,
    index: usize,
    mode: ReplicateKind,
    set: impl FnOnce(&mut crate::app::replicate_window::ReplicateWindow),
) {
    pick_block(app, index);
    app.open_replicate_window(mode);
    set(app.windows.replicate.as_mut().unwrap());
    app.apply_replicate_window();
}

#[test]
fn a_pattern_gets_more_and_fewer_copies_and_what_stands_on_them_stays() {
    let ctx = egui::Context::default();
    let mut app = app_with_tree(&ctx, "pattern_step");
    draw_box(&mut app);
    pattern(&mut app, 9, ReplicateKind::Linear, |window| {
        window.copies = 2
    });
    assert_eq!(
        (n_steps(&app), n_blocks(&app)),
        (11, 3),
        "{:?}",
        app.notice_text()
    );
    assert_eq!(app.step_tree.open, Some(10));
    assert_eq!(app.pick.selection.explicit(ElementKind::Block).len(), 2);
    assert_steps_give_the_model(&app);
    // Something on the second copy.
    let end = far_face(&app, DVec3::X);
    extrude(&mut app, &[end]);
    assert_eq!(reach(&app, 0), 3.2);

    let copies = |app: &mut ViewportApp, n: StepValue| {
        change(app, 10, |build| match build {
            Build::Pattern {
                kind: PatternKind::Linear { copies, .. },
                ..
            } => *copies = n,
            _ => unreachable!(),
        });
    };
    copies(&mut app, StepValue::number(1.0));
    assert_eq!(
        active(&app).len(),
        11,
        "the extrusion stood on the second copy"
    );
    copies(
        &mut app,
        StepValue {
            value: 0.0,
            expression: Some("n - 5".to_string()),
        },
    );
    assert_eq!((active(&app).len(), n_blocks(&app)), (12, 4));
    assert_eq!(reach(&app, 0), 3.2, "it is back in its place");
    assert_steps_give_the_model(&app);

    // The box is moved: the pattern is made of it as it is then; a taller box makes taller
    // copies.
    for corner in 4..8 {
        super::step_tree::type_coordinate(&mut app, 9, corner, 2, "3");
    }
    assert_eq!(reach(&app, 2), 3.0);
    let model = &app.document().unwrap().model;
    assert_eq!(
        model
            .iter_vertices()
            .filter(|(_, v)| v.world_position.z == 3.0)
            .count(),
        10
    );
    let mut back = assert_travels(&ctx, &mut app, "pattern_back");
    back.suppress_step(10, true);
    assert_eq!(n_blocks(&back), 1);
    back.suppress_step(10, false);
    assert_eq!(n_blocks(&back), 4);
    run_frames_from(&ctx, &mut back, 40, 2);
}

#[test]
fn a_ring_a_mirror_image_and_a_pattern_about_a_picked_edge() {
    let ctx = egui::Context::default();
    let mut app = app_with_tree(&ctx, "ring_step");
    draw_box(&mut app);
    let b = corners_of(&app, 9);
    // About the edge from v1 to v5 (along z), a quarter apart: all the way round.
    let key = crate::selection::element_key(&[b[1], b[5]]);
    pick_block(&mut app, 9);
    app.pick.selection.add(ElementKind::Line, &key);
    app.open_replicate_window(ReplicateKind::Polar);
    app.apply_replicate_window();
    assert_eq!(
        (n_steps(&app), n_blocks(&app)),
        (11, 4),
        "{:?}",
        app.notice_text()
    );
    let Build::Pattern {
        kind: PatternKind::Polar { axis, angle, .. },
        ..
    } = build_of(&app, 10)
    else {
        panic!("a polar pattern");
    };
    assert!(axis.edge.is_some() && angle.is_none());
    let model = &app.document().unwrap().model;
    assert_eq!(
        model.iter_vertices().count(),
        18,
        "the copies share their points"
    );
    // The edge moves, and the axis with it; the corner stays common to all.
    app.select_explicitly(ElementKind::Line, &[key]);
    super::step_tree::type_coordinate(&mut app, 1, 0, 0, "3");
    super::step_tree::type_coordinate(&mut app, 9, 5, 0, "3");
    assert!(position_of(&app, b[1]).x == 3.0);
    assert_steps_give_the_model(&app);
    assert_travels(&ctx, &mut app, "ring_back");

    app.suppress_step(10, true);
    pattern(&mut app, 9, ReplicateKind::Mirror, |window| {
        window.point = DVec3::X * 5.0;
        window.removes_original = true;
    });
    assert_eq!(n_blocks(&app), 1, "{:?}", app.notice_text());
    let model = &app.document().unwrap().model;
    assert!(model.vertex(b[0]).is_none(), "the original is gone");
    assert_eq!(reach(&app, 0), 10.0);
    change(&mut app, 11, |build| match build {
        Build::Pattern {
            kind: PatternKind::Mirror {
                removes_original, ..
            },
            ..
        } => *removes_original = false,
        _ => unreachable!(),
    });
    assert_eq!(n_blocks(&app), 2);
    assert_travels(&ctx, &mut app, "mirror_back");
}

#[test]
fn a_revolve_takes_other_segments_and_angles() {
    let ctx = egui::Context::default();
    let mut app = app_with_tree(&ctx, "revolve_step");
    draw_box(&mut app);
    let b = corners_of(&app, 9);
    let key = crate::selection::element_key(&b[4..]);
    app.select_explicitly(ElementKind::Face, &[key]);
    app.handle_action(InputAction::RevolveFaces, &ctx);
    let window = app.windows.revolve.as_mut().expect("it is on");
    window.point = DVec3::new(-1.0, 0.0, 1.0);
    window.direction = DirectionChoice::Axis(1);
    window.is_full_rotation = false;
    window.angle_deg = -30.0;
    window.segments = 2;
    app.apply_revolve_window();
    assert_eq!(
        (n_steps(&app), n_blocks(&app)),
        (11, 3),
        "{:?}",
        app.notice_text()
    );
    assert_eq!(
        app.pick.selection.explicit(ElementKind::Face).len(),
        1,
        "its end"
    );
    assert_eq!(app.history.edits.steps().origins()[10].len(), 1);
    let end = app
        .pick
        .selection
        .explicit(ElementKind::Face)
        .iter()
        .next()
        .unwrap()
        .clone();
    change(&mut app, 10, |build| match build {
        Build::Revolve {
            segments, cells, ..
        } => {
            *segments = StepValue::number(4.0);
            *cells = StepValue {
                value: 0.0,
                expression: Some("n".to_string()),
            };
        }
        _ => unreachable!(),
    });
    assert_eq!(n_blocks(&app), 5);
    let model = &app.document().unwrap().model;
    assert_eq!(
        model
            .iter_blocks()
            .filter(|(_, b)| b.cells.contains(&7))
            .count(),
        4
    );
    assert!(
        end.iter().all(|id| model.vertex(*id).is_some()),
        "the same corners"
    );
    let mut back = assert_travels(&ctx, &mut app, "revolve_back");
    // More than a segment can turn: refused, and the old values stay.
    change(&mut back, 10, |build| match build {
        Build::Revolve { angle, .. } => *angle = Some(StepValue::number(200.0)),
        _ => unreachable!(),
    });
    assert!(back.notice_text().unwrap().contains("not changed"));
    assert_eq!(n_blocks(&back), 5);
}

#[test]
fn a_later_step_works_on_the_pieces_of_what_was_cut() {
    let ctx = egui::Context::default();
    let mut app = app_with_tree(&ctx, "cut_steps");
    draw_box(&mut app);
    let b = corners_of(&app, 9);
    app.subdivide.cuts = 1;
    app.cut_edge(b[0], b[1], 0.25);
    assert_eq!(
        (n_steps(&app), n_blocks(&app)),
        (11, 2),
        "{:?}",
        app.notice_text()
    );
    assert_eq!(app.pick.selection.explicit(ElementKind::Point).len(), 4);
    assert_steps_give_the_model(&app);
    // Without the cut, the top is one face: extruded, moved, and a corner joined to a point.
    app.suppress_step(10, true);
    extrude(&mut app, &[b[4..].to_vec()]);
    pick_block(&mut app, 9);
    app.type_in_tool(MouseTool::Move, 1, "2");
    let lone = vertex(&mut app, DVec3::splat(-1.0));
    edge(&mut app, b[0], lone);
    assert_eq!(n_blocks(&app), 2);
    app.suppress_step(10, false);
    assert_eq!(n_blocks(&app), 4, "both halves of the top grow");
    assert_eq!(active(&app).len(), 15);
    let steps = app.history.edits.steps().steps();
    assert_eq!(steps[11].n_left_out, 0);
    let model = &app.document().unwrap().model;
    let below = |y: f64| {
        model
            .iter_vertices()
            .filter(|(_, v)| v.world_position.y == y)
            .count()
    };
    assert_eq!(
        below(2.0),
        6,
        "both halves of the block moved, with the cut points"
    );
    let origins = app.history.edits.steps().origins();
    assert!(origins[11].contains(&Origin::Step(10)), "{:?}", origins[11]);
    assert_steps_give_the_model(&app);
    let mut back = assert_travels(&ctx, &mut app, "cut_back");

    // Three cuts instead of one: the pieces of pieces.
    change(&mut back, 10, |build| match build {
        Build::Subdivide { cuts, .. } => *cuts = StepValue::number(3.0),
        _ => unreachable!(),
    });
    assert_eq!(n_blocks(&back), 8);
    assert_eq!(active(&back).len(), 15);
    assert_travels(&ctx, &mut back, "cuts_back");
    // The edge that was cut cannot be cut again as a whole.
    back.suppress_step(10, true);
    back.subdivide.cuts = 1;
    back.cut_edge(b_of(&back)[0], b_of(&back)[1], 0.5);
    back.suppress_step(10, false);
    assert!(matches!(
        back.history.edits.steps().steps()[15].outcome,
        StepOutcome::Missing(_)
    ));
}

/// The corners of the box, the tenth step.
fn b_of(app: &ViewportApp) -> Vec<VertexId> {
    corners_of(app, 9)
}

#[test]
fn joined_blocks_and_merged_points_stand_in_for_what_they_were() {
    let ctx = egui::Context::default();
    let mut app = app_with_tree(&ctx, "join_steps");
    draw_box(&mut app);
    let b = corners_of(&app, 9);
    app.cut_edge(b[0], b[1], 0.5);
    let halves = app.scene.elements_of(ElementKind::Block);
    app.select_explicitly(ElementKind::Block, &halves);
    app.handle_action(InputAction::JoinBlocks, &ctx);
    assert_eq!(
        (n_steps(&app), n_blocks(&app)),
        (12, 1),
        "{:?}",
        app.notice_text()
    );
    app.suppress_step(11, true);
    // One half moved: once joined, it is the whole block.
    let half = app.scene.elements_of(ElementKind::Block)[0].clone();
    app.select_explicitly(ElementKind::Block, &[half]);
    app.type_in_tool(MouseTool::Move, 2, "1");
    app.suppress_step(11, false);
    assert_eq!(position_of(&app, b[0]).z, 1.0);
    assert_eq!(position_of(&app, b[1]).z, 1.0);
    assert_travels(&ctx, &mut app, "join_back");

    // Two points merged; an edge drawn to the one that went is one to the other.
    let far = vertex(&mut app, DVec3::new(5.0, 0.0, 0.0));
    let near = vertex(&mut app, DVec3::new(5.0, 0.0, 0.1));
    let lone = vertex(&mut app, DVec3::new(9.0, 0.0, 0.0));
    app.select_explicitly(ElementKind::Point, &[vec![far], vec![near]]);
    app.open_merge_window();
    app.windows.merge.as_mut().unwrap().how = 3;
    app.windows.merge.as_mut().unwrap().tolerance = 0.5;
    app.apply_merge_window();
    let merge = n_steps(&app) - 1;
    assert!(app.document().unwrap().model.vertex(near).is_none());
    app.suppress_step(merge, true);
    edge(&mut app, near, lone);
    app.suppress_step(merge, false);
    let model = &app.document().unwrap().model;
    assert!(model.find_line_between(far, lone).is_some());
    assert_travels(&ctx, &mut app, "merge_back");
    change(&mut app, merge, |build| match build {
        Build::Merge { into, .. } => *into = MergeInto::Closer(StepValue::number(0.01)),
        _ => unreachable!(),
    });
    assert!(
        app.notice_text().unwrap().contains("not changed"),
        "nothing is that close"
    );
}

#[test]
fn a_split_moves_its_plane_and_keeps_both_sides() {
    let ctx = egui::Context::default();
    let mut app = app_with_tree(&ctx, "split_step");
    draw_box(&mut app);
    let b = corners_of(&app, 9);
    app.handle_action(InputAction::SplitPlane, &ctx);
    app.windows.split.as_mut().unwrap().point = DVec3::X * 0.5;
    app.apply_split_window();
    assert_eq!(
        (n_steps(&app), n_blocks(&app)),
        (11, 2),
        "{:?}",
        app.notice_text()
    );
    let origins = app.history.edits.steps().origins();
    assert!(origins[10].contains(&Origin::Step(9)), "{:?}", origins[10]);
    extrude(&mut app, &[vec![b[0], b[3], b[4], b[7]]]);
    change(&mut app, 10, |build| match build {
        Build::Split { plane, name, .. } => {
            plane.at.position.x = 0.25;
            *name = "fan".to_string();
        }
        _ => unreachable!(),
    });
    let model = &app.document().unwrap().model;
    assert_eq!(
        model
            .iter_vertices()
            .filter(|(_, v)| v.world_position.x == 0.25)
            .count(),
        8
    );
    assert!(model.patch("fan_a").is_some() && model.patch("interface_a").is_none());
    assert_eq!(active(&app).len(), 12);
    assert_travels(&ctx, &mut app, "split_back");
    run_frames_from(&ctx, &mut app, 40, 2);
}

#[test]
fn points_that_land_on_others_merge_in_a_step_of_their_own() {
    let ctx = egui::Context::default();
    let mut app = app_with_tree(&ctx, "landing_steps");
    let a = vertex(&mut app, DVec3::ZERO);
    let b = vertex(&mut app, DVec3::X);
    let c = vertex(&mut app, DVec3::new(3.0, 0.0, 0.0));
    edge(&mut app, b, c);
    app.settings.overrides.merges_coincident_points = Some(true);
    app.select_explicitly(ElementKind::Point, &[vec![b]]);
    app.type_in_tool(MouseTool::Move, 0, "-1");
    assert_eq!(n_steps(&app), 6, "{:?}", app.notice_text());
    assert!(app.history.edits.steps().steps()[5].is_automatic);
    let model = &app.document().unwrap().model;
    assert!(model.vertex(b).is_none() && model.find_line_between(a, c).is_some());
    assert!(
        app.pick.selection.contains(a),
        "the picks are on the point it went into"
    );
    tap_and_wait(&ctx, &mut app, 20, egui::Key::Z, egui::Modifiers::COMMAND);
    assert_eq!(n_steps(&app), 4, "one undo for the move and the merge");
    assert_steps_give_the_model(&app);
}

#[test]
fn landing_that_would_flatten_a_block_says_why_nothing_merged() {
    let ctx = egui::Context::default();
    let mut app = app_with_tree(&ctx, "landing_flat");
    draw_box(&mut app);
    let b = super::step_tree::corners_of(&app, 9);
    app.settings.overrides.merges_coincident_points = Some(true);
    let top = crate::selection::element_key(&b[4..]);
    app.select_explicitly(ElementKind::Face, &[top]);
    app.type_in_tool(MouseTool::Move, 2, "-1");
    assert_eq!(position_of(&app, b[4]), position_of(&app, b[0]));
    let notice = app.notice_text().expect("told");
    assert!(notice.starts_with("Points not merged:"), "{notice}");
}

/// How long a large pattern takes again. Run it with `--release --ignored`.
#[test]
#[ignore = "a measurement"]
fn measure_doing_a_large_pattern_again() {
    let ctx = egui::Context::default();
    let mut app = app_with_tree(&ctx, "large_pattern");
    draw_box(&mut app);
    for n in [100, 500] {
        pattern(&mut app, 9, ReplicateKind::Linear, |window| {
            window.copies = n
        });
        let model = app.document().unwrap().model.clone();
        let start = std::time::Instant::now();
        let _ = app.history.edits.steps().redone(&model);
        eprintln!("{n} copies: {:?}", start.elapsed());
        app.suppress_step(n_steps(&app) - 1, true);
    }
}
