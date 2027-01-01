//! Relations, locks, Lock to plane and non-conformal couples as steps: each edit, what an
//! edit ends, doing it all again, and the file.

use super::step_builds::assert_travels;
use super::step_tree::{
    active, app_with_tree, assert_steps_give_the_model, corners_of, draw_box, exported, reopened,
    says, type_coordinate,
};
use super::*;
use crate::app::step_tree::Typed;
use crate::app::transform::Placement;
use crate::editing::Axis;
use crate::editing::step_relations::{Relate, RelationChange};
use crate::editing::steps::{Origin, StepAction, StepOutcome};
use crate::input::shortcuts::InputAction;
use crate::selection::ElementKind;
use crate::selection::element_key;
use mesh_model::{LockAxes, LockedElement, Relation, RelationKind, VertexId};
use project_storage::RelationConflictSetting;

fn n_steps(app: &ViewportApp) -> usize {
    app.history.edits.steps().steps().len()
}

fn titles(app: &ViewportApp, from: usize) -> Vec<String> {
    (app.history.edits.steps().steps()[from..].iter())
        .map(|step| step.action.title().resolve())
        .collect()
}

fn relate(app: &ViewportApp, index: usize) -> Relate {
    match &app.history.edits.steps().steps()[index].action {
        StepAction::Relate(relate) => relate.as_ref().clone(),
        other => panic!("{other:?}"),
    }
}

/// Changes the relation or lock of step `index` as its dialog does.
fn change(app: &mut ViewportApp, index: usize, change: impl FnOnce(&mut Relate)) {
    let mut own = relate(app, index);
    change(&mut own);
    app.take_typed(index, Typed::Relate(Box::new(own)));
}

fn relations(app: &ViewportApp) -> Vec<Relation> {
    app.document().unwrap().model.settings().relations.clone()
}

fn at(app: &ViewportApp, id: VertexId) -> DVec3 {
    let model = &app.document().unwrap().model;
    model.vertex(id).unwrap().world_position
}

fn is_near(a: DVec3, b: DVec3) -> bool {
    a.distance(b) < 1e-9
}

fn pick_points(app: &mut ViewportApp, points: &[VertexId]) {
    let keys: Vec<Vec<VertexId>> = points.iter().map(|id| vec![*id]).collect();
    app.select_explicitly(ElementKind::Point, &keys);
}

fn pick_edges(app: &mut ViewportApp, edges: &[[VertexId; 2]]) {
    let mut edges = edges.iter().map(|edge| element_key(edge));
    app.select_explicitly(ElementKind::Line, &[edges.next().unwrap()]);
    for edge in edges {
        app.pick.selection.add(ElementKind::Line, &edge);
    }
}

/// Moves `points` by `delta`, as a drag does.
fn shift(app: &mut ViewportApp, points: &[VertexId], delta: DVec3) {
    pick_points(app, points);
    app.move_selection_by(delta, Placement::Dragged);
}

/// A box of ten steps and its corners.
fn with_box(ctx: &egui::Context, name: &str) -> (ViewportApp, Vec<VertexId>) {
    let mut app = app_with_tree(ctx, name);
    draw_box(&mut app);
    let corners = corners_of(&app, 9);
    (app, corners)
}

/// Lets the dialogs of the steps draw.
fn draw_dialogs(ctx: &egui::Context, app: &mut ViewportApp, steps: std::ops::Range<usize>) {
    for index in steps {
        app.open_step(index);
        run_frames_from(ctx, app, 40 + 4 * index, 2);
    }
}

#[test]
fn a_relation_acts_on_later_steps_and_suppressed_they_stay() {
    let ctx = egui::Context::default();
    let (mut app, b) = with_box(&ctx, "relation_steps");
    // The top edge x, kept as long as the bottom one.
    pick_edges(&mut app, &[[b[0], b[1]], [b[4], b[5]]]);
    app.add_relation(RelationKind::EqualLength);
    assert_eq!(n_steps(&app), 11, "{:?}", app.notice_text());
    assert_eq!(app.step_tree.open, Some(10));
    shift(&mut app, &[b[1]], DVec3::X);
    let length = |app: &ViewportApp| at(app, b[4]).distance(at(app, b[5]));
    assert!((length(&app) - 2.0).abs() < 1e-9);
    assert!(
        !app.history.edits.steps().steps()[11]
            .told
            .moved_corners
            .is_empty(),
        "the step says what went along"
    );
    assert_steps_give_the_model(&app);
    let origins = app.history.edits.steps().origins();
    assert_eq!(
        origins[11],
        [Origin::Step(10)].into(),
        "it acts on the move"
    );

    // Off, the move stays and the follower does not move.
    app.suppress_step(10, true);
    assert_eq!(active(&app).len(), 11);
    assert!((length(&app) - 1.0).abs() < 1e-12);
    assert_eq!(at(&app, b[1]), DVec3::new(2.0, 0.0, 0.0));
    app.suppress_step(10, false);
    assert!((length(&app) - 2.0).abs() < 1e-9);

    // An earlier step changes what the relation finds.
    type_coordinate(&mut app, 1, 0, 0, "1.5");
    assert!((length(&app) - 2.5).abs() < 1e-9);
    let mut back = assert_travels(&ctx, &mut app, "relation_steps_back");
    draw_dialogs(&ctx, &mut back, 10..12);

    // Without the block its edge is missing, and with it the relation.
    back.suppress_step(9, true);
    assert!(matches!(
        back.history.edits.steps().steps()[10].outcome,
        StepOutcome::Missing(_)
    ));
}

#[test]
fn a_value_goes_into_the_relation_and_follows_a_variable() {
    let ctx = egui::Context::default();
    let (mut app, b) = with_box(&ctx, "relation_value");
    pick_edges(&mut app, &[[b[0], b[1]]]);
    app.add_relation(RelationKind::FixedLength);
    app.set_typed_relation(0, "3");
    assert_eq!(n_steps(&app), 11, "the value of the step just made");
    app.set_typed_relation(0, "L");
    assert_eq!(n_steps(&app), 11);
    let length = |app: &ViewportApp| at(app, b[0]).distance(at(app, b[1]));
    assert!((length(&app) - 2.0).abs() < 1e-9);
    assert_eq!(relations(&app)[0].expression.as_deref(), Some("L"));

    // After a step on the same edge it is a step of its own, and later ones add up in it.
    shift(&mut app, &[b[0]], DVec3::new(0.0, 0.5, 0.0));
    app.set_typed_relation(0, "2.5");
    app.set_typed_relation(0, "4");
    assert_eq!(
        titles(&app, 10),
        ["Add relation", "Move 1 point", "Set relation value"]
    );
    assert!((length(&app) - 4.0).abs() < 1e-9);
    assert_steps_give_the_model(&app);
    let mut back = assert_travels(&ctx, &mut app, "relation_value_back");
    draw_dialogs(&ctx, &mut back, 10..13);
    change(&mut back, 12, |own| match own {
        Relate::Change { to, .. } => to.value = 5.0,
        _ => unreachable!(),
    });
    assert!((length(&back) - 5.0).abs() < 1e-9);
    back.suppress_step(12, true);
    assert!((length(&back) - 2.0).abs() < 1e-9);
}

#[test]
fn relations_are_meant_by_what_they_join_not_by_their_place() {
    let ctx = egui::Context::default();
    let (mut app, b) = with_box(&ctx, "relation_places");
    pick_edges(&mut app, &[[b[0], b[1]]]);
    app.add_relation(RelationKind::AlongAxis(Axis::X));
    pick_edges(&mut app, &[[b[0], b[3]], [b[1], b[2]]]);
    app.add_relation(RelationKind::Parallel);
    app.swap_relation(1);
    app.remove_relation(1);
    assert_eq!(
        titles(&app, 10),
        [
            "Add relation",
            "Add relation",
            "Swap relation roles",
            "Remove relation"
        ]
    );
    // Without the first one the others are still about the same.
    app.suppress_step(10, true);
    assert!(relations(&app).is_empty());
    app.suppress_step(13, true);
    let kept = relations(&app);
    assert_eq!(kept.len(), 1);
    assert_eq!(kept[0].kind, RelationKind::Parallel);
    let swapped = match relate(&app, 12) {
        Relate::Change { change, to } => {
            assert_eq!(change, RelationChange::Swap);
            to
        }
        other => panic!("{other:?}"),
    };
    assert_eq!(kept[0].elements(), swapped.elements());
    // Without the relation there is nothing to swap or remove.
    app.suppress_step(13, false);
    app.suppress_step(11, true);
    for index in [12, 13] {
        let StepOutcome::Refused(reason) = &app.history.edits.steps().steps()[index].outcome else {
            panic!("refused");
        };
        assert!(reason.resolve().contains("not there"));
    }
    app.suppress_step(11, false);
    assert_travels(&ctx, &mut app, "relation_places_back");
}

#[test]
fn a_relation_an_edit_ends_is_removed_by_a_step_before_it() {
    let ctx = egui::Context::default();
    let (mut app, b) = with_box(&ctx, "relation_ended");
    let edge = [b[4], b[5]];
    pick_edges(&mut app, &[edge]);
    let arc = crate::input::shortcuts::EdgeShapeChoice::Arc;
    app.handle_action(InputAction::SetEdgeShape(arc), &ctx);
    pick_edges(&mut app, &[edge]);
    app.add_relation(RelationKind::FixedRadius);
    assert_eq!(relations(&app).len(), 1, "{:?}", app.notice_text());
    let straight = crate::input::shortcuts::EdgeShapeChoice::Straight;
    pick_edges(&mut app, &[edge]);
    app.handle_action(InputAction::SetEdgeShape(straight), &ctx);
    assert!(relations(&app).is_empty());
    let steps = app.history.edits.steps().steps();
    let removal = steps.len() - 2;
    assert_eq!(steps[removal].action.title().resolve(), "Remove relation");
    assert!(steps[removal].is_automatic);
    assert!(says(&app, "no longer fit"));
    assert_steps_give_the_model(&app);
    assert_travels(&ctx, &mut app, "relation_ended_back");

    // Without the edit and without the removal it is there again.
    app.suppress_step(removal + 1, true);
    app.suppress_step(removal, true);
    assert_eq!(relations(&app).len(), 1);

    // What is deleted takes its relations along; that is no step.
    pick_edges(&mut app, &[edge]);
    let n = n_steps(&app);
    app.handle_action(InputAction::DeleteSelection, &ctx);
    assert_eq!(n_steps(&app), n + 1);
    assert!(relations(&app).is_empty());
    assert_steps_give_the_model(&app);
}

#[test]
fn a_relation_in_the_way_refuses_or_is_broken_as_a_step() {
    let ctx = egui::Context::default();
    let (mut app, b) = with_box(&ctx, "relation_broken");
    pick_points(&mut app, &[b[0]]);
    app.lock_picked_in_place();
    pick_edges(&mut app, &[[b[0], b[1]]]);
    app.add_relation(RelationKind::AlongAxis(Axis::X));
    assert_eq!(n_steps(&app), 12, "{:?}", app.notice_text());
    app.settings.overrides.relation_conflicts = Some(RelationConflictSetting::BreakWithKey);
    let before = at(&app, b[1]);
    shift(&mut app, &[b[1]], DVec3::Y * 0.25);
    assert_eq!(at(&app, b[1]), before);
    assert_eq!(n_steps(&app), 12);
    let notice = app.notice_text().unwrap();
    assert!(notice.contains("Alt"), "{notice}");

    app.relations.is_alt_held = true;
    shift(&mut app, &[b[1]], DVec3::Y * 0.25);
    app.relations.is_alt_held = false;
    assert_eq!(at(&app, b[1]), before + DVec3::Y * 0.25);
    assert_eq!(titles(&app, 12), ["Remove relation", "Move 1 point"]);
    assert_steps_give_the_model(&app);
    // With the relation back the move is refused again, whatever the preference says.
    app.suppress_step(12, true);
    assert!(matches!(
        app.history.edits.steps().steps()[13].outcome,
        StepOutcome::Refused(_)
    ));
    app.suppress_step(12, false);
    assert_eq!(active(&app).len(), 14);
    assert_travels(&ctx, &mut app, "relation_broken_back");
}

#[test]
fn locks_and_anchors_add_up_hold_and_come_back() {
    let ctx = egui::Context::default();
    let (mut app, b) = with_box(&ctx, "lock_steps");
    let flat = LockAxes {
        translation: [false, false, true],
        rotation: [false; 3],
    };
    pick_points(&mut app, &[b[4]]);
    app.lock_picked(Some(flat));
    pick_points(&mut app, &[b[5]]);
    app.lock_picked(Some(flat));
    assert_eq!(titles(&app, 10), ["Lock"], "locked the same way: one step");
    shift(&mut app, &[b[4]], DVec3::new(0.25, 0.0, 0.5));
    assert!(is_near(at(&app, b[4]), DVec3::new(0.25, 0.0, 1.0)));
    app.anchor_picked(true);
    pick_points(&mut app, &[b[5]]);
    app.unlock_picked();
    let model = &app.document().unwrap().model;
    assert_eq!(model.settings().locks.len(), 1);
    assert!(model.vertex(b[4]).unwrap().is_anchored);
    assert_eq!(
        titles(&app, 10),
        ["Lock", "Move 1 point", "Anchor", "Unlock"]
    );
    let mut back = assert_travels(&ctx, &mut app, "lock_steps_back");
    draw_dialogs(&ctx, &mut back, 10..14);

    // Another lock in the step, and the move goes as far as that lets it.
    change(&mut app, 10, |own| match own {
        Relate::Lock { axes, .. } => axes.translation = [true, false, false],
        _ => unreachable!(),
    });
    assert!(is_near(at(&app, b[4]), DVec3::new(0.0, 0.0, 1.5)));
    app.suppress_step(10, true);
    assert!(is_near(at(&app, b[4]), DVec3::new(0.25, 0.0, 1.5)));
    assert_eq!(active(&app).len(), 13);

    // A block that is cut is locked in all its pieces.
    app.suppress_step(10, false);
    let steps = app.history.edits.steps().clone();
    let block = *steps.steps()[9].made.blocks.values().next().unwrap();
    app.take_lock(
        crate::editing::test_step("Lock"),
        &[LockedElement::Block(block)],
        flat,
    );
    let locks = &app.document().unwrap().model.settings().locks;
    assert!(locks.contains_key(&LockedElement::Block(block)));
}

#[test]
fn points_locked_to_a_plane_go_with_it() {
    let ctx = egui::Context::default();
    let (mut app, b) = with_box(&ctx, "plane_lock");
    app.select_explicitly(ElementKind::Face, &[element_key(&[b[0], b[1], b[2], b[3]])]);
    app.open_reference_window();
    app.take_reference_window();
    let name = (app.document().unwrap().model.settings().references[0].name).clone();
    pick_points(&mut app, &[b[4], b[5]]);
    app.pick.selection.toggle_reference(&name);
    // Not onto the points below them.
    shift(&mut app, &[b[4], b[5]], DVec3::new(0.0, -0.5, 0.0));
    app.pick.selection.toggle_reference(&name);
    app.handle_action(InputAction::LockToPlane, &ctx);
    assert_eq!(
        titles(&app, 12),
        [format!("Lock to {name}")],
        "{:?}",
        app.notice_text()
    );
    let plane = app.document().unwrap().model.settings().references[0].origin();
    assert!(
        is_near(at(&app, b[4]), DVec3::new(0.0, -0.5, plane.z)),
        "{plane}"
    );
    assert_eq!(relations(&app)[0].kind, RelationKind::OnPlane);
    let origins = app.history.edits.steps().origins();
    assert!(origins[12].contains(&Origin::Step(10)), "{origins:?}");

    // The plane moves: the points go with it.
    app.pick.selection.clear();
    app.pick.selection.toggle_reference(&name);
    app.move_selection_by(DVec3::Z * -1.0, Placement::Dragged);
    assert!(is_near(
        at(&app, b[4]),
        DVec3::new(0.0, -0.5, plane.z - 1.0)
    ));
    assert_steps_give_the_model(&app);
    let mut back = assert_travels(&ctx, &mut app, "plane_lock_back");
    draw_dialogs(&ctx, &mut back, 10..14);
    // Another name for the plane goes on into the relation.
    let mut own = match &back.history.edits.steps().steps()[10].action {
        StepAction::Mark(mark) => mark.as_ref().clone(),
        other => panic!("{other:?}"),
    };
    if let crate::editing::step_marks::Mark::Reference(reference) = &mut own {
        reference.name = "floor".to_string();
    }
    back.take_typed(10, Typed::Mark(Box::new(own)));
    assert_eq!(relations(&back)[0].plane.as_deref(), Some("floor"));
    assert_eq!(active(&back).len(), n_steps(&back));
}

#[test]
fn a_relation_of_areas_keeps_its_own_limits() {
    let ctx = egui::Context::default();
    let (mut app, b) = with_box(&ctx, "area_steps");
    app.settings.overrides.max_face_aspect_ratio = Some(20);
    app.select_explicitly(ElementKind::Face, &[element_key(&[b[4], b[5], b[6], b[7]])]);
    app.add_relation(RelationKind::FixedArea);
    let limits = relations(&app)[0].limits.expect("its own");
    assert_eq!(limits.max_aspect_ratio, 20.0);
    // The preference is for the next one: this one stays as it is.
    app.settings.overrides.max_face_aspect_ratio = Some(1_000_000);
    let before = at(&app, b[5]);
    shift(&mut app, &[b[5]], DVec3::X * 50.0);
    assert_eq!(at(&app, b[5]), before, "{:?}", app.notice_text());
    let mut back = assert_travels(&ctx, &mut app, "area_steps_back");
    draw_dialogs(&ctx, &mut back, 10..11);
    change(&mut app, 10, |own| match own {
        Relate::Add(relations) => {
            relations[0].limits.as_mut().unwrap().max_aspect_ratio = 1e6;
            relations[0].limits.as_mut().unwrap().min_corner_angle_deg = 0.0;
        }
        _ => unreachable!(),
    });
    shift(&mut app, &[b[5]], DVec3::X * 50.0);
    assert_eq!(
        at(&app, b[5]),
        before + DVec3::X * 50.0,
        "{:?}",
        app.notice_text()
    );
    assert_steps_give_the_model(&app);
}

#[test]
fn moves_beside_each_other_stay_apart_where_a_relation_joins_them() {
    let ctx = egui::Context::default();
    let (mut app, b) = with_box(&ctx, "relation_moves");
    pick_edges(&mut app, &[[b[0], b[1]], [b[4], b[5]]]);
    app.add_relation(RelationKind::EqualLength);
    shift(&mut app, &[b[1]], DVec3::X);
    shift(&mut app, &[b[1]], DVec3::X);
    assert_eq!(n_steps(&app), 12, "one move after the other is one");
    shift(&mut app, &[b[2]], DVec3::X);
    shift(&mut app, &[b[1]], DVec3::X);
    assert_eq!(
        n_steps(&app),
        13,
        "a point nothing joins to them in between"
    );
    shift(&mut app, &[b[5]], DVec3::new(0.0, 0.5, 0.0));
    let before = [b[1], b[4], b[5]].map(|id| at(&app, id));
    shift(&mut app, &[b[1]], DVec3::X);
    assert!(is_near(at(&app, b[1]), before[0] + DVec3::X));
    assert_steps_give_the_model(&app);
}

#[test]
fn relations_changed_in_the_file_become_steps() {
    let ctx = egui::Context::default();
    let (mut app, b) = with_box(&ctx, "relation_file");
    pick_edges(&mut app, &[[b[0], b[1]]]);
    app.add_relation(RelationKind::FixedLength);
    pick_edges(&mut app, &[[b[0], b[3]], [b[1], b[2]]]);
    app.add_relation(RelationKind::Parallel);
    pick_points(&mut app, &[b[6]]);
    app.lock_picked_in_place();
    let text = exported(&mut app);
    let line = |word: &str| {
        (text.lines())
            .find(|line| line.starts_with(&format!("// gui4blockMesh {word}")))
            .unwrap_or_else(|| panic!("{word}:\n{text}"))
            .to_string()
    };
    let changed = text
        .replace(
            &(line("relation parallel") + "\n"),
            "// gui4blockMesh relation along-x (0 1)\n// gui4blockMesh anchor 0\n",
        )
        .replace(
            &(line("lock point") + "\n"),
            "// gui4blockMesh lock point 5 x\n",
        );
    let back = reopened(&ctx, "relation_file_back", &changed);
    assert!(says(&back, "changed outside"), "{:?}", back.notice_text());
    assert_eq!(
        titles(&back, 13),
        [
            "Remove relation",
            "Add relation",
            "Unlock",
            "Lock",
            "Anchor"
        ]
    );
    assert_eq!(relations(&back).len(), 2);
    assert_steps_give_the_model(&back);
}

#[test]
fn couples_are_steps_and_follow_the_names_of_their_patches() {
    use crate::editing::patches::PatchTarget;
    let ctx = egui::Context::default();
    let (mut app, b) = with_box(&ctx, "couple_steps");
    let target = |name: &str| PatchTarget::New {
        name: name.to_string(),
        patch_type: mesh_model::PatchType::Patch,
        groups: Vec::new(),
    };
    app.assign_faces_to(&[vec![b[0], b[1], b[2], b[3]]], target("low"));
    app.assign_faces_to(&[vec![b[4], b[5], b[6], b[7]]], target("high"));
    run_frames_from(&ctx, &mut app, 20, 2);
    app.handle_action(InputAction::EditNonConformalCouples, &ctx);
    let fields = &mut app.windows.couples.as_mut().expect("open").fields;
    fields.name = "slide".to_string();
    (fields.owner, fields.neighbour) = ("low".to_string(), "high".to_string());
    app.work_out_couple_transform();
    app.apply_couples_window();
    let couples = |app: &ViewportApp| {
        let model = &app.document().unwrap().model;
        model.settings().non_conformal.couples.clone()
    };
    assert_eq!(couples(&app).len(), 1, "{:?}", app.notice_text());
    assert!(app.windows.couples.is_some(), "it stays for the next one");
    app.windows.couples.as_mut().unwrap().fields.name = "glide".to_string();
    app.apply_couples_window();
    assert_eq!(titles(&app, 12), ["Add couple glide"], "one step");
    let mut own = match &app.history.edits.steps().steps()[10].action {
        StepAction::Mark(mark) => mark.as_ref().clone(),
        other => panic!("{other:?}"),
    };
    if let crate::editing::step_marks::Mark::Faces {
        to: Some(PatchTarget::New { name, .. }),
        ..
    } = &mut own
    {
        *name = "bottom".to_string();
    }
    app.take_typed(10, Typed::Mark(Box::new(own)));
    assert_eq!(couples(&app)[0].owner_patch, "bottom");
    draw_dialogs(&ctx, &mut app, 12..13);
    assert_steps_give_the_model(&app);

    // Written, the steps have the couple the dictionary itself does not hold.
    let model = app.document().unwrap().model.clone();
    let text = exported(&mut app);
    let read = crate::project::step_comments::read(&text, &model, &foam_dict::NoIncludes).unwrap();
    assert_eq!(read.tree.steps().len(), 13);
    assert_eq!(
        read.model.settings().non_conformal,
        model.settings().non_conformal
    );

    app.suppress_step(12, true);
    assert!(couples(&app).is_empty());
    app.suppress_step(12, false);
    app.suppress_step(11, true);
    assert!(couples(&app).is_empty(), "a patch it needs is gone");
}

#[test]
fn a_point_typed_in_the_step_that_makes_it_is_anchored() {
    let ctx = egui::Context::default();
    let mut app = app_with_tree(&ctx, "typed_point_anchored");
    let anchored = |app: &ViewportApp| -> Vec<(DVec3, bool)> {
        let model = &app.document().unwrap().model;
        (model.iter_vertices())
            .map(|(_, v)| (v.world_position, v.is_anchored))
            .collect()
    };
    super::step_tree::vertex(&mut app, 9.0 * DVec3::X);
    let b = super::step_tree::vertex(&mut app, 9.0 * DVec3::Y);
    super::step_tree::vertex(&mut app, 9.0 * DVec3::Z);
    assert!(anchored(&app).iter().all(|(_, is)| !is), "not typed yet");
    type_coordinate(&mut app, 0, 0, 0, "3");
    app.select_explicitly(ElementKind::Point, &[vec![b]]);
    app.move_selection_by(DVec3::Y, Placement::Dragged);
    // `Enter` on the place the point has by the move: it stays there.
    type_coordinate(&mut app, 1, 0, 1, "10");
    let _ = app
        .settings
        .session
        .update_editing_preferences(|p| p.anchors_placed_points = false);
    type_coordinate(&mut app, 2, 0, 2, "5");
    let expected = [
        (DVec3::new(3.0, 0.0, 0.0), true),
        (DVec3::new(0.0, 10.0, 0.0), true),
        (DVec3::new(0.0, 0.0, 5.0), false),
    ];
    assert_eq!(anchored(&app), expected);

    // Only a dictionary with a block can be exported.
    draw_box(&mut app);
    let text = exported(&mut app);
    let mut back = reopened(&ctx, "typed_point_anchored_back", &text);
    assert_eq!(anchored(&back)[..3], expected);
    assert_steps_give_the_model(&back);
    assert_eq!(exported(&mut back), text);
}
