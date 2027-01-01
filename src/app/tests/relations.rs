//! Relations and locks: adding them, edits kept to them, refusing and breaking,
//! locks, the marks and the check.

use crate::input::shortcuts::InputAction;
use crate::selection::ElementKind;
use mesh_model::{Axis, LockedElement, RelationKind};
use project_storage::RelationConflictSetting;

use super::*;
use crate::app::relations::RelationButton;
use crate::app::transform::Placement;
use crate::editing::PointMap;
use crate::editing::relations::ConflictPolicy;
use text_src::Message;

/// The variant_units cube (10 mm) and its eight corners in blockMesh order.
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

/// Picks the edge between `a` and `b` alone.
fn pick_edge(app: &mut ViewportApp, a: mesh_model::VertexId, b: mesh_model::VertexId) {
    app.select_explicitly(ElementKind::Line, &[crate::selection::element_key(&[a, b])]);
}

/// The cube with its top edge 3 → 2 along X, and point 3 picked alone.
fn cube_with_top_along_x(ctx: &egui::Context) -> (ViewportApp, [mesh_model::VertexId; 8]) {
    let (mut app, c) = cube(ctx);
    pick_edge(&mut app, c[3], c[2]);
    assert!(
        app.applicable_relation_kinds()
            .contains(&RelationKind::AlongAxis(Axis::X))
    );
    app.add_relation(RelationKind::AlongAxis(Axis::X));
    assert_eq!(app.document().unwrap().model.settings().relations.len(), 1);
    app.select_explicitly(ElementKind::Point, &[vec![c[3]]]);
    (app, c)
}

#[test]
fn a_relation_is_added_for_the_picks_and_undone_in_one_step() {
    let ctx = egui::Context::default();
    let (mut app, c) = cube(&ctx);
    pick_edge(&mut app, c[0], c[1]);
    let kinds = app.applicable_relation_kinds();
    assert!(kinds.contains(&RelationKind::FixedLength));
    assert!(!kinds.contains(&RelationKind::Parallel), "one edge");
    app.add_relation(RelationKind::FixedLength);
    let relation = &app.document().unwrap().model.settings().relations[0];
    assert!(
        (relation.value - 0.01).abs() < 1e-12,
        "the edge's own 10 mm"
    );
    assert_eq!(
        app.history
            .edits
            .labels()
            .last()
            .map(Message::resolve)
            .as_deref(),
        Some("Add relation")
    );
    app.add_relation(RelationKind::FixedLength);
    assert_eq!(
        app.notice_text().as_deref(),
        Some("That relation is there already."),
        "no twin"
    );
    app.handle_action(InputAction::Undo, &ctx);
    let _ = wait_until_idle(&ctx, &mut app, 200);
    assert!(
        app.document()
            .unwrap()
            .model
            .settings()
            .relations
            .is_empty()
    );
}

#[test]
fn moving_one_end_takes_the_other_along_and_a_locked_end_refuses_or_breaks() {
    let ctx = egui::Context::default();
    let (mut app, c) = cube_with_top_along_x(&ctx);
    let up = DVec3::new(0.0, 0.004, 0.0);
    let (start3, start2) = (position(&app, c[3]), position(&app, c[2]));
    app.move_selection_by(up, Placement::Dragged);
    assert_eq!(position(&app, c[3]), start3 + up);
    assert!(
        (position(&app, c[2]) - (start2 + up)).length() < 1e-12,
        "the other end rises straight after it"
    );
    // Lock the other end: now the relation stops the move.
    app.select_explicitly(ElementKind::Point, &[vec![c[2]]]);
    app.handle_action(InputAction::LockInPlace, &ctx);
    assert!(
        app.document()
            .unwrap()
            .model
            .settings()
            .locks
            .contains_key(&LockedElement::Point(c[2]))
    );
    app.select_explicitly(ElementKind::Point, &[vec![c[3]]]);
    let before = position(&app, c[3]);
    app.move_selection_by(up, Placement::Dragged);
    assert_eq!(position(&app, c[3]), before, "refused");
    let notice = app.notice_text().unwrap_or_default().to_string();
    assert!(
        notice.contains("Along X") && notice.contains("Preferences > Editing"),
        "{notice}"
    );
    // With Alt breaking relations, the relation goes and the point moves.
    let problem = app.settings.session.update_editing_preferences(|p| {
        p.relation_conflicts = RelationConflictSetting::BreakWithKey
    });
    assert!(problem.is_none());
    app.relations.is_alt_held = true;
    app.move_selection_by(up, Placement::Dragged);
    assert_eq!(position(&app, c[3]), before + up);
    assert!(
        app.document()
            .unwrap()
            .model
            .settings()
            .relations
            .is_empty()
    );
    assert!(
        app.notice_text()
            .unwrap_or_default()
            .starts_with("Broke 1 relation")
    );
}

#[test]
fn a_move_drag_stops_where_the_relations_stop_it() {
    let ctx = egui::Context::default();
    let (mut app, c) = cube_with_top_along_x(&ctx);
    app.select_explicitly(ElementKind::Point, &[vec![c[2]]]);
    app.handle_action(InputAction::LockInPlace, &ctx);
    app.select_explicitly(ElementKind::Point, &[vec![c[3]]]);
    app.handle_action(InputAction::SetStandardView(StandardView::Front), &ctx);
    run_frames_from(&ctx, &mut app, 20, 30);
    app.handle_action(InputAction::ToggleMoveTool, &ctx);
    run_frames_from(&ctx, &mut app, 50, 2);
    let start = position(&app, c[3]);
    let from = free_spot(&app);
    drag(
        &ctx,
        &mut app,
        egui::PointerButton::Primary,
        from,
        from + egui::vec2(0.0, -40.0),
        |_| {},
    );
    assert_eq!(
        position(&app, c[3]),
        start,
        "up is off the X line of a locked end"
    );
    assert!(
        app.notice_text()
            .unwrap_or_default()
            .starts_with("Stopped where the relations allow"),
        "{:?}",
        app.notice_text()
    );
}

#[test]
fn locked_coordinates_stay_and_unlock_frees_them() {
    let ctx = egui::Context::default();
    let (mut app, c) = cube(&ctx);
    app.select_explicitly(ElementKind::Point, &[vec![c[0]]]);
    app.lock_picked(Some(mesh_model::LockAxes {
        translation: [false, false, true],
        rotation: [true; 3],
    }));
    let lock = app.document().unwrap().model.settings().locks[&LockedElement::Point(c[0])];
    assert_eq!(lock.rotation, [false; 3], "points do not turn");
    let start = position(&app, c[0]);
    app.move_selection_by(DVec3::new(0.001, 0.0, 0.002), Placement::Dragged);
    assert_eq!(position(&app, c[0]), start + DVec3::new(0.001, 0.0, 0.0));
    assert!(
        app.notice_text()
            .unwrap_or_default()
            .contains("kept its place")
    );
    app.handle_action(InputAction::Unlock, &ctx);
    assert!(app.document().unwrap().model.settings().locks.is_empty());
}

#[test]
fn a_relation_that_does_not_hold_is_checked_marked_and_solved() {
    let ctx = egui::Context::default();
    let (mut app, c) = cube(&ctx);
    // Put a relation in that does not hold, as a file edited elsewhere would.
    let edge = app
        .document()
        .unwrap()
        .model
        .find_line_between(c[0], c[4])
        .unwrap();
    let command = crate::editing::relations::command_to_change_relations(
        &app.document().unwrap().model,
        |relations, _| {
            relations.push(mesh_model::Relation::new(
                RelationKind::AlongAxis(Axis::X),
                vec![edge],
                vec![],
            ));
        },
    );
    let document = app.document.as_mut().unwrap();
    mesh_model::History::new()
        .execute(&mut document.model, "test", vec![command])
        .unwrap();
    app.refresh_scene_and_check();
    assert_eq!(app.relations.met, vec![false]);
    assert!(
        app.reports()
            .iter()
            .any(|r| r.message.to_string().contains("does not hold")),
        "the check says so"
    );
    app.toggle_relations_window();
    run_frames_from(&ctx, &mut app, 20, 2);
    app.solve_relation(0);
    assert_eq!(app.relations.met, vec![true]);
    assert_eq!(
        app.history
            .edits
            .labels()
            .last()
            .map(Message::resolve)
            .as_deref(),
        Some("Solve relation")
    );
}

#[test]
fn a_point_and_an_edge_or_two_points_offer_the_package_b_relations() {
    let ctx = egui::Context::default();
    let (mut app, c) = cube(&ctx);
    pick_edge(&mut app, c[0], c[1]);
    app.pick.selection.add(ElementKind::Point, &[c[6]]);
    let kinds = app.applicable_relation_kinds();
    assert!(kinds.contains(&RelationKind::Midpoint) && kinds.contains(&RelationKind::Coincident));
    assert!(!kinds.contains(&RelationKind::Parallel));
    app.select_explicitly(ElementKind::Point, &[vec![c[0]], vec![c[1]]]);
    let kinds = app.applicable_relation_kinds();
    assert!(kinds.contains(&RelationKind::SymmetricAboutPlane(Axis::X)));
    app.add_relation(RelationKind::SymmetricAboutPlane(Axis::X));
    let model = &app.document().unwrap().model;
    let relation = &model.settings().relations[0];
    assert!(
        (relation.value - 0.005).abs() < 1e-12,
        "the plane x = 5 mm, between them"
    );
    assert_eq!(
        app.relations.met,
        vec![true],
        "they were mirror images already"
    );
}

#[test]
fn a_curved_edge_and_its_neighbour_offer_tangent_and_the_arc_bends_to_it() {
    let ctx = egui::Context::default();
    let (mut app, c) = cube(&ctx);
    let both = [
        crate::selection::element_key(&[c[0], c[1]]),
        crate::selection::element_key(&[c[1], c[2]]),
    ];
    app.select_explicitly(ElementKind::Line, &both);
    assert!(
        !app.applicable_relation_kinds()
            .contains(&RelationKind::Tangent),
        "two straight edges: nothing to be tangent to"
    );
    let model = &app.document().unwrap().model;
    let side = model.find_line_between(c[1], c[2]).unwrap();
    let mut arc = model.line(side).unwrap().clone();
    let (p1, p2) = (position(&app, c[1]), position(&app, c[2]));
    // Bulging out past the cube, off any tangent to its bottom edge.
    arc.shape = mesh_model::LineShape::ArcThroughPoint(
        p1.lerp(p2, 0.5) + (p1 - position(&app, c[0])).normalize() * 0.003,
    );
    change_file(
        &mut app,
        vec![mesh_model::ModelCommand::set_line(side, arc)],
    );
    app.select_explicitly(ElementKind::Line, &both);
    assert!(
        app.applicable_relation_kinds()
            .contains(&RelationKind::Tangent)
    );
    app.add_relation(RelationKind::Tangent);
    assert_eq!(app.relations.met, vec![true], "the arc bent to fit");
    assert_eq!(position(&app, c[1]), p1, "the corner stays, bit for bit");
}

#[test]
fn the_first_pick_stays_and_the_last_follows() {
    let ctx = egui::Context::default();
    let (mut app, c) = cube(&ctx);
    app.select_explicitly(ElementKind::Point, &[vec![c[3]]]);
    app.move_selection_by(DVec3::new(0.0, 0.002, 0.0), Placement::Dragged);
    let lifted = position(&app, c[3]);
    let start: Vec<DVec3> = c.iter().map(|p| position(&app, *p)).collect();
    let bottom = crate::selection::element_key(&[c[0], c[1]]);
    let top = crate::selection::element_key(&[c[3], c[2]]);
    // Bottom first: the top edge follows, swinging its v3 down about v2.
    app.select_explicitly(ElementKind::Line, std::slice::from_ref(&bottom));
    app.pick.selection.add(ElementKind::Line, &top);
    app.add_relation(RelationKind::Parallel);
    assert_eq!(app.relations.met, vec![true]);
    for i in [0, 1, 2, 4, 5, 6, 7] {
        assert_eq!(position(&app, c[i]), start[i], "corner {i} stays exactly");
    }
    assert!(position(&app, c[3]).distance(lifted) > 0.001);
    assert!(
        app.notice_text()
            .is_some_and(|text| text.contains("moved block corner")),
        "{:?}",
        app.notice_text()
    );
    // Top first, after undoing: now the bottom edge follows and the lifted corner stays.
    app.handle_action(InputAction::Undo, &ctx);
    let _ = wait_until_idle(&ctx, &mut app, 200);
    app.select_explicitly(ElementKind::Line, &[top]);
    app.pick.selection.add(ElementKind::Line, &bottom);
    app.add_relation(RelationKind::Parallel);
    assert_eq!(app.relations.met, vec![true]);
    assert_eq!(
        position(&app, c[3]),
        lifted,
        "the reference stays where it was lifted"
    );
    assert_eq!(position(&app, c[2]), start[2]);
    // Swap turns the roles round; it holds already, so nothing moves.
    let before: Vec<DVec3> = c.iter().map(|p| position(&app, *p)).collect();
    app.swap_relation(0);
    let after: Vec<DVec3> = c.iter().map(|p| position(&app, *p)).collect();
    assert_eq!(before, after);
    assert_eq!(
        app.history
            .edits
            .labels()
            .last()
            .map(Message::resolve)
            .as_deref(),
        Some("Swap relation roles")
    );
}

#[test]
fn the_window_counts_degrees_of_freedom_back_to_the_locks() {
    use mesh_model::RelatedElement;
    use mesh_model::relations::freedom::Definition;
    let ctx = egui::Context::default();
    let (mut app, c) = cube(&ctx);
    let edge = |a: usize, b: usize| crate::selection::element_key(&[c[a], c[b]]);
    app.select_explicitly(ElementKind::Line, &[edge(0, 1)]);
    app.pick.selection.add(ElementKind::Line, &edge(3, 2));
    app.add_relation(RelationKind::Parallel);
    assert!(
        app.relations.freedom.total_free > 0,
        "nothing is locked yet"
    );
    app.select_explicitly(ElementKind::Point, &[vec![c[0]], vec![c[1]]]);
    app.lock_picked_in_place();
    app.select_explicitly(ElementKind::Line, &[edge(0, 1)]);
    app.pick.selection.add(ElementKind::Line, &edge(1, 2));
    app.add_relation(RelationKind::Perpendicular);
    let freedom = &app.relations.freedom;
    let model = &app.document().unwrap().model;
    let bottom = model.find_line_between(c[0], c[1]).unwrap();
    assert_eq!(
        freedom.elements[&RelatedElement::Edge(bottom)],
        Definition::Fully
    );
    // v2 and v3: six coordinates, parallel takes two and perpendicular one.
    assert_eq!(freedom.total_free, 3);
    for definition in freedom.elements.values() {
        let free = match definition {
            Definition::Free(n) | Definition::Partly(n) => *n,
            Definition::Fully => 0,
        };
        assert!(free <= freedom.total_free, "{definition:?}");
    }
    assert_eq!(freedom.n_redundant(), 0);
}

fn is_anchored(app: &ViewportApp, id: mesh_model::VertexId) -> bool {
    app.document()
        .unwrap()
        .model
        .vertex(id)
        .unwrap()
        .is_anchored
}

#[test]
fn typed_and_snapped_placements_anchor_and_dragging_by_eye_does_not() {
    let ctx = egui::Context::default();
    let (mut app, c) = cube(&ctx);
    app.select_explicitly(ElementKind::Point, &[vec![c[3]]]);
    let up = DVec3::new(0.0, 0.004, 0.0);
    app.move_selection_by(up, Placement::Dragged);
    assert!(!is_anchored(&app, c[3]), "by eye: nothing deliberate");
    app.move_selection_by(up, Placement::Typed);
    assert!(is_anchored(&app, c[3]), "typed");
    app.handle_action(InputAction::Undo, &ctx);
    let _ = wait_until_idle(&ctx, &mut app, 200);
    assert!(
        !is_anchored(&app, c[3]) && (position(&app, c[3]).y - 0.014).abs() < 1e-12,
        "one undo step takes the move and the anchor back together"
    );
    app.move_selection_by(up, Placement::Snapped);
    assert!(is_anchored(&app, c[3]), "snapped");
    app.anchor_picked(false);
    assert!(!is_anchored(&app, c[3]), "released by hand");
    let problem = app
        .settings
        .session
        .update_editing_preferences(|p| p.anchors_placed_points = false);
    assert!(problem.is_none());
    app.move_selection_by(up, Placement::Typed);
    assert!(!is_anchored(&app, c[3]), "the preference is off");
    app.anchor_picked(true);
    assert!(is_anchored(&app, c[3]), "by hand it still works");
}

#[test]
fn a_typed_place_anchors_a_point_that_is_there_already() {
    use crate::app::element_section::Edit;
    let ctx = egui::Context::default();
    let (mut app, c) = cube(&ctx);
    let at = position(&app, c[3]);
    app.apply_element_edit(Edit::PointTo(c[3], at));
    assert!(is_anchored(&app, c[3]));
    assert_eq!(position(&app, c[3]), at);
    let n_steps = app.history.edits.steps().steps().len();
    app.apply_element_edit(Edit::PointTo(c[3], at));
    assert_eq!(
        app.history.edits.steps().steps().len(),
        n_steps,
        "once is enough"
    );
}

#[test]
fn moving_what_is_locked_makes_no_step_and_says_why() {
    let ctx = egui::Context::default();
    let (mut app, c) = cube(&ctx);
    app.select_explicitly(ElementKind::Point, &[vec![c[3]]]);
    app.lock_picked_in_place();
    let (at, n_steps) = (
        position(&app, c[3]),
        app.history.edits.steps().steps().len(),
    );
    app.move_selection_by(DVec3::new(0.0, 0.004, 0.0), Placement::Dragged);
    assert_eq!(position(&app, c[3]), at);
    assert_eq!(
        app.history.edits.steps().steps().len(),
        n_steps,
        "nothing happened"
    );
    let notice = app.notice_text().unwrap_or_default().to_string();
    assert!(notice.contains("lock"), "{notice}");
    // Something beside it that can move still makes one.
    app.select_explicitly(ElementKind::Point, &[vec![c[3]], vec![c[2]]]);
    app.move_selection_by(DVec3::new(0.0, 0.004, 0.0), Placement::Dragged);
    assert_eq!(app.history.edits.steps().steps().len(), n_steps + 1);
}

#[test]
fn an_anchored_end_stops_a_relation_move_and_breaking_lets_it_through() {
    let ctx = egui::Context::default();
    let (mut app, c) = cube_with_top_along_x(&ctx);
    app.select_explicitly(ElementKind::Point, &[vec![c[2]]]);
    app.anchor_picked(true);
    assert!(is_anchored(&app, c[2]));
    app.select_explicitly(ElementKind::Point, &[vec![c[3]]]);
    let (before, other) = (position(&app, c[3]), position(&app, c[2]));
    let up = DVec3::new(0.0, 0.004, 0.0);
    app.move_selection_by(up, Placement::Dragged);
    assert_eq!(position(&app, c[3]), before, "refused");
    assert_eq!(position(&app, c[2]), other, "the anchored end never moved");
    assert!(
        app.notice_text().unwrap_or_default().contains("Along X"),
        "{:?}",
        app.notice_text()
    );
    let problem = app.settings.session.update_editing_preferences(|p| {
        p.relation_conflicts = RelationConflictSetting::AlwaysBreak
    });
    assert!(problem.is_none());
    app.move_selection_by(up, Placement::Dragged);
    assert_eq!(position(&app, c[3]), before + up, "the relation broke");
    assert_eq!(position(&app, c[2]), other);
}

#[test]
fn turning_both_ends_of_a_fixed_direction_edge_is_refused_unless_breaking() {
    let ctx = egui::Context::default();
    let (mut app, c) = cube_with_top_along_x(&ctx);
    app.select_explicitly(ElementKind::Point, &[vec![c[3], c[2]]]);
    let turn = PointMap::Rotate {
        pivot: position(&app, c[3]),
        axis: Axis::Z.vector(),
        angle: 10f64.to_radians(),
    };
    let before = (position(&app, c[3]), position(&app, c[2]));
    app.transform_selection(turn, Placement::Typed);
    assert_eq!(
        (position(&app, c[3]), position(&app, c[2])),
        before,
        "refused: the edge must stay along X"
    );
    assert!(!is_anchored(&app, c[2]), "a refused edit anchors nothing");
    app.under_policy(ConflictPolicy::Break, |app| {
        app.transform_selection(turn, Placement::Typed)
    });
    assert_ne!(position(&app, c[2]), before.1, "broken, so it turned");
    assert!(
        app.document()
            .unwrap()
            .model
            .settings()
            .relations
            .is_empty()
    );
    assert!(is_anchored(&app, c[2]), "placed by typing");
}

#[test]
fn every_relation_kind_has_a_category_and_greyed_buttons_follow_the_picks() {
    use crate::app::relations::buttons::{RELATION_CATEGORIES, row_buttons};
    let shown: Vec<RelationButton> = RELATION_CATEGORIES
        .iter()
        .flat_map(|(_, rows)| rows.iter())
        .flat_map(|row| row_buttons(row).into_iter().map(|(button, _)| button))
        .collect();
    for kind in RelationKind::ALL {
        assert!(
            shown.contains(&RelationButton::Kind(kind)),
            "{} has no button",
            kind.label()
        );
    }
    let ctx = egui::Context::default();
    let (mut app, c) = cube(&ctx);
    pick_edge(&mut app, c[0], c[1]);
    let kinds = app.applicable_relation_kinds();
    assert!(kinds.contains(&RelationKind::FixedLength));
    assert!(
        !kinds.contains(&RelationKind::Midpoint),
        "no point picked: its button stays grey"
    );
}

#[test]
fn a_distance_between_two_points_drives_them_to_its_value() {
    let ctx = egui::Context::default();
    let (mut app, c) = cube(&ctx);
    app.select_explicitly(ElementKind::Point, &[vec![c[0]], vec![c[6]]]);
    let kinds = app.applicable_relation_kinds();
    assert!(kinds.contains(&RelationKind::Distance));
    assert!(kinds.contains(&RelationKind::DistanceAlong(Axis::Z)));
    app.add_relation(RelationKind::Distance);
    let value = app.document().unwrap().model.settings().relations[0].value;
    assert!(
        (value - 0.01 * 3f64.sqrt()).abs() < 1e-12,
        "the diagonal as it is"
    );
    app.set_relation_value(0, 0.05);
    let apart = position(&app, c[0]).distance(position(&app, c[6]));
    assert!((apart - 0.05).abs() < 1e-9, "driven to 50 mm: {apart}");

    app.select_explicitly(ElementKind::Point, &[vec![c[0]], vec![c[1]]]);
    app.add_relation(RelationKind::DistanceAlong(Axis::X));
    app.set_relation_value(1, -0.02);
    let dx = position(&app, c[1]).x - position(&app, c[0]).x;
    assert!(
        (dx + 0.02).abs() < 1e-9,
        "Δx driven to −20 mm, sign and all: {dx}"
    );
}

#[test]
fn an_angle_between_two_edges_drives_them_to_its_value() {
    let ctx = egui::Context::default();
    let (mut app, c) = cube(&ctx);
    app.select_explicitly(
        ElementKind::Line,
        &[
            crate::selection::element_key(&[c[0], c[1]]),
            crate::selection::element_key(&[c[0], c[3]]),
        ],
    );
    assert!(
        app.applicable_relation_kinds()
            .contains(&RelationKind::Angle)
    );
    app.add_relation(RelationKind::Angle);
    let value = app.document().unwrap().model.settings().relations[0].value;
    assert!(
        (value - std::f64::consts::FRAC_PI_2).abs() < 1e-9,
        "a right angle now"
    );
    app.set_relation_value(0, 60f64.to_radians());
    let along = |a, b| (position(&app, b) - position(&app, a)).normalize();
    let angle = along(c[0], c[1])
        .angle_between(along(c[0], c[3]))
        .to_degrees();
    assert!((angle - 60.0).abs() < 1e-6, "turned to 60°: {angle}");
}

#[test]
fn a_dimension_typed_in_the_view_moves_the_model_on_enter() {
    let ctx = egui::Context::default();
    let (mut app, c) = cube(&ctx);
    app.select_explicitly(ElementKind::Point, &[vec![c[0]], vec![c[1]]]);
    app.add_relation(RelationKind::Distance);
    app.relations.shows_marks = true;
    run_frames(&ctx, &mut app, 2);
    app.dimension.edit = Some(crate::app::dimension_view::DimensionEdit {
        index: 0,
        text: "50".to_string(),
    });
    app.dimension.is_new = true;
    run_frames_from(&ctx, &mut app, 2, 2);
    run_frame_with(
        &ctx,
        &mut app,
        4,
        vec![key_press(egui::Key::Enter, egui::Modifiers::NONE)],
    );
    assert!(app.dimension.edit.is_none(), "Enter ends the typing");
    let apart = position(&app, c[0]).distance(position(&app, c[1]));
    assert!((apart - 0.05).abs() < 1e-9, "50 mm apart now: {apart}");
}

#[test]
fn a_picked_face_takes_a_fixed_area_that_holds_and_refuses_squashing_the_face() {
    let ctx = egui::Context::default();
    let (mut app, c) = cube(&ctx);
    let bottom = [c[0], c[1], c[2], c[3]];
    app.select_explicitly(ElementKind::Face, &[crate::selection::element_key(&bottom)]);
    let buttons = app.applicable_relation_buttons();
    assert!(buttons.contains(&RelationButton::Kind(RelationKind::FixedArea)));
    assert!(
        !buttons.contains(&RelationButton::Kind(RelationKind::EqualArea)),
        "equal takes two faces at least"
    );
    app.add_relation(RelationKind::FixedArea);
    let model = &app.document().unwrap().model;
    let relation = &model.settings().relations[0];
    let area = |app: &ViewportApp| {
        let model = &app.document().unwrap().model;
        mesh_model::relations::measure::face_area(model, &model.settings().relations[0].points)
            .unwrap()
    };
    let start = area(&app);
    assert!((relation.value - start).abs() < 1e-15);
    assert!((start - 1e-4).abs() < 1e-12, "10 mm × 10 mm");
    // A small stretch keeps the area.
    app.select_explicitly(ElementKind::Point, &[vec![c[1]]]);
    let along = DVec3::new(0.002, 0.0, 0.0);
    let before = position(&app, c[1]);
    app.move_selection_by(along, Placement::Dragged);
    assert!((position(&app, c[1]) - (before + along)).length() < 1e-12);
    assert!((area(&app) - start).abs() < 1e-10);
    // One that would squash the face is refused, saying where the limits are.
    let before = position(&app, c[1]);
    app.move_selection_by(DVec3::new(5.0, 0.0, 0.0), Placement::Dragged);
    assert_eq!(position(&app, c[1]), before, "refused");
    let notice = app.notice_text().unwrap_or_default().to_string();
    assert!(
        notice.contains("Fixed area")
            && notice.contains("limit")
            && notice.contains("Preferences > Editing"),
        "{notice}"
    );
    // The project's own limit lets it through.
    app.settings.overrides.max_face_aspect_ratio = Some(1_000_000);
    app.settings.overrides.min_face_corner_angle = Some(0);
    app.move_selection_by(DVec3::new(5.0, 0.0, 0.0), Placement::Dragged);
    assert!((area(&app) - start).abs() < 1e-9);
}

#[test]
fn a_move_step_takes_the_followers_along_each_time_it_is_done() {
    let ctx = egui::Context::default();
    let (mut app, c) = cube_with_top_along_x(&ctx);
    let up = DVec3::new(0.0, 0.004, 0.0);
    let (start3, start2) = (position(&app, c[3]), position(&app, c[2]));
    for _ in 0..2 {
        app.move_selection_by(up, Placement::Dragged);
    }
    let tree = app.history.edits.steps();
    let own = tree.steps().len() - 1;
    let title = tree.steps()[own - 1].action.title();
    assert_ne!(
        tree.steps()[own].action.title(),
        title,
        "one step for both moves"
    );
    assert_eq!(position(&app, c[3]), start3 + 2.0 * up);
    assert!((position(&app, c[2]) - (start2 + 2.0 * up)).length() < 1e-12);
    super::step_tree::assert_steps_give_the_model(&app);
    app.suppress_step(own, true);
    assert_eq!(position(&app, c[2]), start2);

    // A deletion takes the relation with it, and suppressed it brings it back.
    app.select_explicitly(ElementKind::Point, &[vec![c[2]]]);
    app.handle_action(InputAction::DeleteSelection, &ctx);
    let n_relations = |app: &ViewportApp| {
        let model = &app.document().unwrap().model;
        model.settings().relations.len()
    };
    assert_eq!(n_relations(&app), 0);
    super::step_tree::assert_steps_give_the_model(&app);
    app.suppress_step(own + 1, true);
    assert_eq!(n_relations(&app), 1);
}
