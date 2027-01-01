//! Reference geometry: made in the dialog from the picks, moved and turned with the
//! transform tools (not scaled), picked from the view's list, deleted, undone.

use super::*;
use crate::app::transform::Placement;
use crate::editing::references::PlaneMethod;
use crate::editing::transform::PointMap;
use crate::input::shortcuts::InputAction;
use crate::selection::ElementKind;

/// The references of the open model.
fn references(app: &ViewportApp) -> Vec<mesh_model::Reference> {
    app.document().unwrap().model.settings().references.clone()
}

#[test]
fn a_plane_made_through_a_picked_point_moves_turns_but_does_not_scale_and_deletes() {
    let ctx = egui::Context::default();
    let mut app = app_with_open_fixture(&ctx);
    let point = app
        .document()
        .unwrap()
        .model
        .iter_vertices()
        .nth(3)
        .unwrap();
    let (point, at) = (point.0, point.1.world_position);
    app.pick.selection.replace(ElementKind::Point, &[point]);
    app.handle_action(InputAction::ReferenceGeometry, &ctx);
    let window = app.windows.reference.as_mut().expect("the dialog opens");
    window.plane_method = Some(PlaneMethod::World(2));
    let reference = app
        .reference_of(app.windows.reference.as_ref().unwrap())
        .expect("a world plane through the point");
    assert!((reference.origin() - at).length() < 1e-12);
    app.take_reference_window();
    assert!(app.windows.reference.is_none(), "Create closes the dialog");
    assert_eq!(references(&app).len(), 1);
    assert!(
        app.pick.selection.references().contains("Plane1"),
        "the new plane is picked"
    );

    app.move_selection_by(DVec3::Z, Placement::Dragged);
    assert!((references(&app)[0].origin() - (at + DVec3::Z)).length() < 1e-12);
    app.transform_selection(
        PointMap::Rotate {
            pivot: at + DVec3::Z,
            axis: DVec3::X,
            angle: std::f64::consts::FRAC_PI_2,
        },
        Placement::Dragged,
    );
    assert!((references(&app)[0].direction() - (-DVec3::Y)).length() < 1e-12);
    let before = references(&app);
    app.transform_selection(
        PointMap::Scale {
            pivot: DVec3::ZERO,
            factors: DVec3::splat(2.0),
        },
        Placement::Dragged,
    );
    assert_eq!(references(&app), before, "a scale leaves references");

    app.handle_action(InputAction::DeleteSelection, &ctx);
    assert!(references(&app).is_empty());
    assert!(
        app.pick.selection.references().is_empty(),
        "a deleted reference is no longer picked"
    );
    app.handle_action(InputAction::Undo, &ctx);
    let _ = wait_until_idle(&ctx, &mut app, 200);
    assert_eq!(references(&app).len(), 1, "undo brings it back");
}

#[test]
fn a_click_on_a_hovered_reference_picks_it_and_shift_takes_it_out() {
    let ctx = egui::Context::default();
    let mut app = app_with_open_fixture(&ctx);
    let plane = mesh_model::Reference::plane("Plane1", DVec3::ZERO, DVec3::Z).unwrap();
    add_plane(&mut app, plane);
    app.pick.selection.clear();
    app.pick.hovered_reference = Some("Plane1".to_string());
    assert!(app.click_reference(false));
    assert!(app.pick.selection.references().contains("Plane1"));
    assert!(app.click_reference(true));
    assert!(app.pick.selection.is_empty());
}

#[test]
fn points_locked_to_a_plane_follow_it_and_lose_the_lock_with_it() {
    let ctx = egui::Context::default();
    let mut app = app_with_open_fixture(&ctx);
    let plane = mesh_model::Reference::plane("Plane1", DVec3::Z * 0.3, DVec3::Z).unwrap();
    add_plane(&mut app, plane);
    // Three loose points, then the plane added with Shift.
    let model = &app.document().unwrap().model;
    let points: Vec<_> = model.iter_vertices().take(3).map(|(id, _)| id).collect();
    app.pick.selection.clear();
    for point in &points {
        app.pick.selection.add(ElementKind::Point, &[*point]);
    }
    app.pick.selection.toggle_reference("Plane1");
    assert!(app.is_action_enabled(InputAction::LockToPlane));
    app.handle_action(InputAction::LockToPlane, &ctx);
    let z_of = |app: &ViewportApp, id| {
        app.document()
            .unwrap()
            .model
            .vertex(id)
            .unwrap()
            .world_position
            .z
    };
    for point in &points {
        assert!(
            (z_of(&app, *point) - 0.3).abs() < 1e-9,
            "snapped onto z = 0.3"
        );
    }
    let relations = &app.document().unwrap().model.settings().relations;
    assert!(
        relations
            .iter()
            .any(|r| r.kind == mesh_model::RelationKind::OnPlane)
    );

    // Moving the plane takes the points along.
    app.pick.selection.replace_reference("Plane1");
    app.move_selection_by(DVec3::Z * 0.2, Placement::Dragged);
    for point in &points {
        assert!(
            (z_of(&app, *point) - 0.5).abs() < 1e-6,
            "followed to z = 0.5"
        );
    }

    // Deleting the plane removes the lock with a note.
    app.handle_action(InputAction::DeleteSelection, &ctx);
    let relations = &app.document().unwrap().model.settings().relations;
    assert!(
        relations
            .iter()
            .all(|r| r.kind != mesh_model::RelationKind::OnPlane)
    );
}

#[test]
fn a_reference_removed_by_another_step_leaves_the_selection_too() {
    let ctx = egui::Context::default();
    let mut app = app_with_open_fixture(&ctx);
    app.handle_action(InputAction::ReferenceGeometry, &ctx);
    let window = app.windows.reference.as_mut().expect("the dialog opens");
    window.plane_method = Some(PlaneMethod::World(2));
    app.take_reference_window();
    let index = app.step_tree.open.expect("its step");
    app.pick.selection.replace_reference("Plane1");
    app.suppress_step(index, true);
    assert!(references(&app).is_empty());
    assert!(
        app.pick.selection.references().is_empty(),
        "the removed reference is no longer picked"
    );
}
