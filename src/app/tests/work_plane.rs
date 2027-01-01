//! The work plane: new geometry goes under the cursor on it, snapped to its grid, and
//! lines up with its axes; a picked reference plane can be one, and leaves with it.

use super::*;
use crate::input::shortcuts::InputAction;
use crate::input::shortcuts::WorkPlaneChoice;

#[test]
fn a_new_vertex_lands_on_the_work_plane_snapped_and_a_reference_plane_can_be_one() {
    let ctx = egui::Context::default();
    let mut app = app_with_open_fixture(&ctx);
    app.pick.selection.clear();
    app.handle_action(InputAction::SetWorkPlane(WorkPlaneChoice::World(2)), &ctx);
    assert!(app.is_work_plane(WorkPlaneChoice::World(2)));
    let frame = app.create_frame().unwrap();
    assert!(
        frame.point.z.abs() < 1e-12,
        "on the XY plane: {}",
        frame.point
    );
    let step = app.grid_step_at(app.view.panes.camera(app.view.panes.active()), frame.point);
    let on_grid = |x: f64| ((x / step).round() * step - x).abs() < 1e-9;
    assert!(
        on_grid(frame.point.x) && on_grid(frame.point.y),
        "snapped: {}",
        frame.point
    );
    assert_eq!(
        frame.world_axes()[2].abs(),
        DVec3::Z,
        "squares lie in the plane"
    );

    // A tilted reference plane: picked, made the work plane, then deleted.
    let tilted = DVec3::new(0.0, 1.0, 1.0).normalize();
    let plane = mesh_model::Reference::plane("Plane1", DVec3::X, tilted).unwrap();
    add_plane(&mut app, plane);
    assert!(app.is_action_enabled(InputAction::SetWorkPlane(WorkPlaneChoice::PickedPlane)));
    app.handle_action(
        InputAction::SetWorkPlane(WorkPlaneChoice::PickedPlane),
        &ctx,
    );
    app.pick.selection.clear();
    let frame = app.create_frame().unwrap();
    assert!(
        (frame.point - DVec3::X).dot(tilted).abs() < 1e-9,
        "on the tilted plane"
    );
    app.pick.selection.replace_reference("Plane1");
    app.handle_action(InputAction::DeleteSelection, &ctx);
    assert!(
        app.placed_work_plane().is_none(),
        "the plane took the work plane with it"
    );
}

#[test]
fn the_work_plane_view_looks_straight_at_a_tilted_plane_in_orthographic() {
    let ctx = egui::Context::default();
    let mut app = app_with_open_fixture(&ctx);
    assert!(
        !app.is_action_enabled(InputAction::LookAtWorkPlane),
        "no work plane yet"
    );
    let tilted = DVec3::new(0.0, 1.0, 1.0).normalize();
    let plane = mesh_model::Reference::plane("Plane1", DVec3::ZERO, tilted).unwrap();
    add_plane(&mut app, plane);
    app.handle_action(
        InputAction::SetWorkPlane(WorkPlaneChoice::PickedPlane),
        &ctx,
    );
    app.handle_action(InputAction::LookAtWorkPlane, &ctx);
    let (_, camera) = app.active_end_camera();
    assert_eq!(
        camera.projection,
        crate::viewport::camera::Projection::Orthographic
    );
    let along = camera.compute_eye_direction().dot(tilted).abs();
    assert!(
        (along - 1.0).abs() < 1e-9,
        "looking along the normal: {along}"
    );
}

#[test]
fn a_side_pane_shows_a_reference_plane_follows_it_and_goes_back_once_it_is_gone() {
    use crate::viewport::panes::{PaneId, SideView};
    let ctx = egui::Context::default();
    let mut app = app_with_open_fixture(&ctx);
    let tilted = DVec3::new(0.0, 1.0, 1.0).normalize();
    let plane = mesh_model::Reference::plane("Plane1", DVec3::ZERO, tilted).unwrap();
    add_plane(&mut app, plane);
    let view = app
        .plane_side_view(Some("Plane1"), DVec3::Z)
        .expect("the plane is there");
    app.show_side_view(PaneId::Top, view);
    assert!(app.view.panes.label(PaneId::Top).starts_with("Plane1"));
    let eye = app
        .view
        .panes
        .end_camera(PaneId::Top)
        .compute_eye_direction();
    assert!(
        (eye.dot(tilted).abs() - 1.0).abs() < 1e-9,
        "looking along its normal"
    );

    // Turned about x: the pane turns along.
    app.pick.selection.replace_reference("Plane1");
    app.transform_selection(
        crate::editing::transform::PointMap::Rotate {
            pivot: DVec3::ZERO,
            axis: DVec3::X,
            angle: std::f64::consts::FRAC_PI_4,
        },
        crate::app::transform::Placement::Dragged,
    );
    app.refresh_plane_views();
    let eye = app
        .view
        .panes
        .end_camera(PaneId::Top)
        .compute_eye_direction();
    assert!(
        eye.dot(DVec3::Z).abs() > 1.0 - 1e-9,
        "the plane now faces z"
    );

    // Deleted: the default Top view again.
    app.handle_action(InputAction::DeleteSelection, &ctx);
    app.refresh_plane_views();
    assert_eq!(
        app.view.panes.side_view_of(PaneId::Top),
        Some(&SideView::Standard(
            crate::viewport::camera::StandardView::Top
        ))
    );
}
