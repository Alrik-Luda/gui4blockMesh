//! The geometry of a case: read when its dictionary opens, reported, and dropped on closing.

use super::*;
use crate::input::shortcuts::InputAction;
use crate::project::geometry::GeometryState;
use crate::selection::ElementKind;
use crate::viewport::scene::ViewOptions;
use crate::viewport::scene::{EDGE_PREVIEW_POINTS, ModelScene};
use ::geometry::Surface;

/// A case folder holding the swept-cone fixture as `system/blockMeshDict`; its `cone.obj`
/// goes into `constant/<geometry_folder>` when one is named.
pub(super) fn cone_case(name: &str, geometry_folder: Option<&str>) -> PathBuf {
    let case = scratch_folder(name);
    std::fs::create_dir_all(case.join("system")).unwrap();
    std::fs::create_dir_all(case.join("constant")).unwrap();
    std::fs::copy(
        Path::new(FIXTURES).join("variant_external_sweep_cone.blockMeshDict"),
        case.join("system/blockMeshDict"),
    )
    .unwrap();
    if let Some(folder) = geometry_folder {
        let target = case.join("constant").join(folder);
        std::fs::create_dir_all(&target).unwrap();
        std::fs::copy(
            Path::new(FIXTURES).join("geometry/cone.obj"),
            target.join("cone.obj"),
        )
        .unwrap();
    }
    case
}

fn geometry_messages(app: &ViewportApp) -> Vec<String> {
    app.messages
        .reports
        .iter()
        .filter(|r| r.source == ReportSource::Geometry)
        .map(|r| r.message.to_string())
        .collect()
}

#[test]
fn opening_a_case_reads_its_surface_file_from_constant_geometry() {
    let case = cone_case("geometry_read", Some("geometry"));
    let mut app = ViewportApp::default();
    app.open_case(&case);
    app.finish_geometry_job();
    assert!(!app.is_reading_geometry());
    let Some(Surface::Triangles(cone)) = app.geometry().surface("cone").map(|s| s.as_ref()) else {
        panic!("the cone was not read: {:?}", geometry_messages(&app));
    };
    assert!(cone.surface().n_triangles() > 10);
    let messages = geometry_messages(&app);
    assert_eq!(messages.len(), 1);
    assert!(
        messages[0].starts_with("Geometry `cone`: read cone.obj (OBJ, ")
            && messages[0].ends_with("from constant/geometry."),
        "{}",
        messages[0]
    );
    let ctx = egui::Context::default();
    run_frames(&ctx, &mut app, 3);
    let _ = std::fs::remove_dir_all(&case);
}

#[test]
fn the_older_tri_surface_folder_is_read_when_there_is_no_geometry_folder() {
    let case = cone_case("geometry_older", Some("triSurface"));
    let mut app = ViewportApp::default();
    app.open_case(&case);
    app.finish_geometry_job();
    assert!(app.geometry().surface("cone").is_some());
    assert!(geometry_messages(&app)[0].ends_with("from constant/triSurface."));
    let _ = std::fs::remove_dir_all(&case);
}

#[test]
fn a_case_without_the_file_reports_it_and_closing_drops_the_geometry() {
    let case = cone_case("geometry_missing", None);
    let mut app = ViewportApp::default();
    app.open_case(&case);
    app.finish_geometry_job();
    assert!(matches!(
        app.geometry().items()[0].state,
        GeometryState::Failed(_)
    ));
    let messages = geometry_messages(&app);
    assert!(
        messages[0].contains("cone.obj does not exist; blockMesh stops"),
        "{}",
        messages[0]
    );
    assert!(app.messages.panel.is_open, "an error opens the reports");
    app.close_document();
    assert!(app.geometry().is_empty());
    assert!(geometry_messages(&app).is_empty());
    let _ = std::fs::remove_dir_all(&case);
}

#[test]
fn the_geometry_arrives_while_frames_are_drawn() {
    let case = cone_case("geometry_frames", Some("geometry"));
    let mut app = ViewportApp::default();
    app.open_case(&case);
    let ctx = egui::Context::default();
    for frame in 0..200 {
        run_frame_with(&ctx, &mut app, frame, Vec::new());
        if !app.is_reading_geometry() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    assert!(app.geometry().surface("cone").is_some());
    let _ = std::fs::remove_dir_all(&case);
}

#[test]
fn shapes_of_the_dictionary_need_no_file() {
    let mut app = ViewportApp::default();
    assert!(app.open_path(&Path::new(FIXTURES).join("master.blockMeshDict")));
    app.finish_geometry_job();
    let shown: Vec<(&str, &str, bool)> = app
        .geometry()
        .items()
        .iter()
        .map(|item| {
            (
                item.name.as_str(),
                item.type_word.as_str(),
                item.surface().is_some(),
            )
        })
        .collect();
    assert_eq!(
        shown,
        [
            ("projSphere", "sphere", true),
            ("projCylinder", "cylinder", true),
            ("projBox", "box", true),
            ("projPlate", "plate", false),
        ]
    );
    assert!(geometry_messages(&app).is_empty());
}

#[test]
fn the_surfaces_are_drawn_and_alt_g_hides_and_shows_them() {
    let case = cone_case("geometry_toggle", Some("geometry"));
    let mut app = ViewportApp::default();
    app.open_case(&case);
    app.finish_geometry_job();
    let ctx = egui::Context::default();
    run_frames(&ctx, &mut app, 3);
    assert_eq!(app.geometry.layer.surfaces().len(), 1);
    assert!(app.geometry.layer.surfaces()[0].n_triangles() > 10);
    assert!(app.view.options.show_geometry, "shown unless switched off");
    assert!(app.is_action_selected(InputAction::ToggleGeometry));

    run_frame_held(
        &ctx,
        &mut app,
        10,
        vec![egui::Event::Key {
            key: egui::Key::G,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::ALT,
        }],
        egui::Modifiers::ALT,
    );
    assert!(!app.view.options.show_geometry);
    assert!(
        app.notice_text()
            .unwrap()
            .starts_with("Geometry surfaces hidden")
    );
    run_frames(&ctx, &mut app, 2);
    app.handle_action(InputAction::ToggleGeometry, &ctx);
    assert!(app.view.options.show_geometry);
    let _ = std::fs::remove_dir_all(&case);
}

#[test]
fn the_geometry_window_lists_every_entry_and_each_surface_has_its_switch() {
    let mut app = ViewportApp::default();
    assert!(app.open_path(&Path::new(FIXTURES).join("master.blockMeshDict")));
    app.finish_geometry_job();
    let ctx = egui::Context::default();
    app.handle_action(InputAction::ShowGeometry, &ctx);
    assert!(app.is_action_selected(InputAction::ShowGeometry));
    run_frames(&ctx, &mut app, 3);
    let names: Vec<&str> = app
        .geometry
        .layer
        .surfaces()
        .iter()
        .map(|s| s.name.as_str())
        .collect();
    assert_eq!(names, ["projSphere", "projCylinder", "projBox"]);
    app.geometry.layer.set_shown(0, false);
    run_frames(&ctx, &mut app, 2);
    assert!(!app.geometry.layer.is_shown(0) && app.geometry.layer.is_shown(1));
    app.close_document();
    assert!(!app.geometry.is_window_open);
    assert!(app.geometry.layer.surfaces().is_empty());
    run_frames(&ctx, &mut app, 2);
}

#[test]
fn hidden_geometry_is_remembered_with_the_view() {
    let options = ViewOptions {
        show_geometry: false,
        ..ViewOptions::default()
    };
    let state = view_state_of(&CameraState::home(), &options);
    assert!(!options_of(&state, ViewOptions::default()).show_geometry);
}

/// A unit block at the origin with a box of geometry beside it, from x = 3 to 4.
const BLOCK_BESIDE_A_BOX: &str =
    "FoamFile { format ascii; class dictionary; object blockMeshDict; }
vertices ( (0 0 0) (1 0 0) (1 1 0) (0 1 0) (0 0 1) (1 0 1) (1 1 1) (0 1 1) );
blocks ( hex (0 1 2 3 4 5 6 7) (2 2 2) simpleGrading (1 1 1) );
geometry { crate { type box; min (3 0 0); max (4 1 1); } }
edges ();
boundary ();
";

const CRATE_MIN: DVec3 = DVec3::new(3.0, 0.0, 0.0);
const CRATE_MAX: DVec3 = DVec3::new(4.0, 1.0, 1.0);

/// The app with [`BLOCK_BESIDE_A_BOX`] open, the camera on both the block and the box, the
/// point at (1, 0, 0) selected and the move tool on. Returns the app and that point.
fn app_moving_a_point_beside_the_crate(
    ctx: &egui::Context,
    name: &str,
) -> (ViewportApp, mesh_model::VertexId, PathBuf) {
    let case = scratch_folder(name);
    std::fs::create_dir_all(case.join("system")).unwrap();
    std::fs::write(case.join("system/blockMeshDict"), BLOCK_BESIDE_A_BOX).unwrap();
    let mut app = ViewportApp::default();
    app.open_case(&case);
    app.finish_geometry_job();
    app.messages.panel.is_open = false;
    run_frames(ctx, &mut app, 6);
    let camera = app.view.panes.main_mut();
    camera.world_target = DVec3::new(2.0, 0.5, 0.5);
    camera.distance = 14.0;
    run_frames_from(ctx, &mut app, 6, 3);
    let (moving, _) = app
        .document()
        .unwrap()
        .model
        .iter_vertices()
        .find(|(_, v)| v.world_position == DVec3::X)
        .unwrap();
    app.select_explicitly(ElementKind::Point, &[vec![moving]]);
    run_frame_with(
        ctx,
        &mut app,
        10,
        vec![key_press(egui::Key::M, egui::Modifiers::NONE)],
    );
    (app, moving, case)
}

/// The corners of the crate, the one nearest to the eye first: that one is surely seen.
fn crate_corners_by_distance(app: &ViewportApp) -> Vec<DVec3> {
    let eye = app.view.panes.main().compute_eye_position();
    let mut corners: Vec<DVec3> = (0..8)
        .map(|i| {
            DVec3::new(
                if i & 1 == 0 { CRATE_MIN.x } else { CRATE_MAX.x },
                if i & 2 == 0 { CRATE_MIN.y } else { CRATE_MAX.y },
                if i & 4 == 0 { CRATE_MIN.z } else { CRATE_MAX.z },
            )
        })
        .collect();
    corners.sort_by(|a, b| a.distance(eye).total_cmp(&b.distance(eye)));
    corners
}

/// True if `point` lies on the surface of the crate.
fn is_on_the_crate(point: DVec3) -> bool {
    let inside = point.cmpge(CRATE_MIN - 1e-9).all() && point.cmple(CRATE_MAX + 1e-9).all();
    let on_a_side = (0..3).any(|axis| {
        (point[axis] - CRATE_MIN[axis]).abs() < 1e-9 || (point[axis] - CRATE_MAX[axis]).abs() < 1e-9
    });
    inside && on_a_side
}

#[test]
fn ctrl_snaps_a_dragged_point_onto_a_vertex_of_a_geometry_surface() {
    let ctx = egui::Context::default();
    let (mut app, moving, case) = app_moving_a_point_beside_the_crate(&ctx, "snap_vertex");
    let corner = crate_corners_by_distance(&app)[0];
    let from = screen_of(&app, DVec3::X);
    let to = screen_of(&app, corner) + egui::vec2(4.0, -3.0);
    drag_held(&ctx, &mut app, 11, from, to, egui::Modifiers::COMMAND);
    assert_eq!(
        position_of(&app, moving),
        corner,
        "bit for bit on the corner"
    );
    let _ = std::fs::remove_dir_all(&case);
}

#[test]
fn ctrl_snaps_onto_an_edge_and_else_onto_the_face_under_the_cursor() {
    let ctx = egui::Context::default();
    let (mut app, moving, case) = app_moving_a_point_beside_the_crate(&ctx, "snap_edge_face");
    let corners = crate_corners_by_distance(&app);
    // An edge from the nearest corner: to the nearest of the corners that differ from it in
    // one coordinate.
    let nearest = corners[0];
    let along_edge = *corners[1..]
        .iter()
        .find(|c| (0..3).filter(|axis| c[*axis] != nearest[*axis]).count() == 1)
        .unwrap();
    let on_edge = nearest.lerp(along_edge, 0.4);
    let from = screen_of(&app, DVec3::X);
    let to = screen_of(&app, on_edge) + egui::vec2(3.0, 2.0);
    let frame = drag_held(&ctx, &mut app, 11, from, to, egui::Modifiers::COMMAND);
    let landed = position_of(&app, moving);
    let axis = (0..3).find(|a| along_edge[*a] != nearest[*a]).unwrap();
    for other in (0..3).filter(|a| *a != axis) {
        assert_eq!(landed[other], nearest[other], "on the line of the edge");
    }
    assert!(
        (landed[axis] - on_edge[axis]).abs() < 0.05,
        "near where the cursor was"
    );

    // The middle of a face at the nearest corner: between two of its neighbours along
    // edges. Nothing but the face is in reach there.
    let neighbours: Vec<DVec3> = corners[1..]
        .iter()
        .copied()
        .filter(|c| (0..3).filter(|axis| c[*axis] != nearest[*axis]).count() == 1)
        .collect();
    let face_middle = (neighbours[0] + neighbours[1]) / 2.0;
    let from = screen_of(&app, landed);
    let to = screen_of(&app, face_middle);
    drag_held(&ctx, &mut app, frame, from, to, egui::Modifiers::COMMAND);
    let landed = position_of(&app, moving);
    assert!(is_on_the_crate(landed), "{landed} is on the crate");
    assert!(
        corners.iter().all(|c| c.distance(landed) > 0.1),
        "on a face, away from the corners"
    );
    let _ = std::fs::remove_dir_all(&case);
}

#[test]
fn without_the_switch_or_with_the_surfaces_hidden_nothing_snaps_onto_them() {
    for hides_surfaces in [false, true] {
        let ctx = egui::Context::default();
        let (mut app, moving, case) = app_moving_a_point_beside_the_crate(
            &ctx,
            if hides_surfaces {
                "snap_hidden"
            } else {
                "snap_off"
            },
        );
        if hides_surfaces {
            app.handle_action(InputAction::ToggleGeometry, &ctx);
        } else {
            app.transform.dialog.snaps_to_geometry = false;
        }
        let corner = crate_corners_by_distance(&app)[0];
        let from = screen_of(&app, DVec3::X);
        let to = screen_of(&app, corner) + egui::vec2(4.0, -3.0);
        drag_held(&ctx, &mut app, 11, from, to, egui::Modifiers::COMMAND);
        let landed = position_of(&app, moving);
        assert_ne!(landed, DVec3::X, "the point was dragged");
        assert_ne!(landed, corner, "but not onto the corner");
        let _ = std::fs::remove_dir_all(&case);
    }
}

#[test]
fn an_axis_lock_takes_only_that_coordinate_of_the_surface_point() {
    let ctx = egui::Context::default();
    let (mut app, moving, case) = app_moving_a_point_beside_the_crate(&ctx, "snap_locked");
    run_frame_with(
        &ctx,
        &mut app,
        11,
        vec![key_press(egui::Key::X, egui::Modifiers::NONE)],
    );
    let corner = crate_corners_by_distance(&app)[0];
    // From a free spot: a drag from the gizmo's middle would run free of the lock.
    let from = free_spot(&app);
    let to = screen_of(&app, corner) + egui::vec2(2.0, 2.0);
    drag_held(&ctx, &mut app, 12, from, to, egui::Modifiers::COMMAND);
    assert_eq!(
        position_of(&app, moving),
        DVec3::new(corner.x, 0.0, 0.0),
        "the corner's x, the point's own y and z"
    );
    let _ = std::fs::remove_dir_all(&case);
}

/// A cube inside a sphere of radius 1, with its corners, four of its edges and one of its
/// faces projected onto the sphere, as in OpenFOAM's `sphere` tutorial.
const CUBE_IN_A_BALL: &str = "FoamFile { format ascii; class dictionary; object blockMeshDict; }
geometry { ball { type sphere; centre (0 0 0); radius 1; } }
vertices (
    project (-0.5 -0.5 -0.5) (ball) project (0.5 -0.5 -0.5) (ball)
    project (0.5 0.5 -0.5) (ball) project (-0.5 0.5 -0.5) (ball)
    project (-0.5 -0.5 0.5) (ball) project (0.5 -0.5 0.5) (ball)
    project (0.5 0.5 0.5) (ball) project (-0.5 0.5 0.5) (ball)
);
blocks ( hex (0 1 2 3 4 5 6 7) (4 4 4) simpleGrading (1 1 1) );
edges ( project 0 1 (ball) project 1 2 (ball) project 2 3 (ball) project 3 0 (ball) );
faces ( project (0 3 2 1) ball );
boundary ();
";

fn app_with_dictionary(name: &str, text: &str) -> (ViewportApp, PathBuf) {
    let case = scratch_folder(name);
    std::fs::create_dir_all(case.join("system")).unwrap();
    std::fs::write(case.join("system/blockMeshDict"), text).unwrap();
    let mut app = ViewportApp::default();
    app.open_case(&case);
    (app, case)
}

fn id_at(app: &ViewportApp, written: DVec3) -> mesh_model::VertexId {
    app.document()
        .unwrap()
        .model
        .iter_vertices()
        .find(|(_, v)| v.world_position == written)
        .unwrap()
        .0
}

#[test]
fn projected_points_edges_and_faces_are_drawn_where_blockmesh_will_put_them() {
    let (mut app, case) = app_with_dictionary("projection_preview", CUBE_IN_A_BALL);
    let (a, b) = (
        id_at(&app, DVec3::new(-0.5, -0.5, -0.5)),
        id_at(&app, DVec3::new(0.5, -0.5, -0.5)),
    );
    // Until the geometry is read the projected edge is a straight, dashed stand-in.
    let unread = ModelScene::from_model(&app.document().unwrap().model);
    let (points, is_stand_in) = unread.line_between(a, b).unwrap();
    assert!(is_stand_in && points.len() == 2);
    assert!(unread.moved_by_projection().is_empty());

    app.finish_geometry_job();
    let corner = DVec3::splat(1.0 / 3f64.sqrt());
    let moved = app.scene.moved_by_projection();
    assert_eq!(moved.len(), 8);
    for (_, written, on_ball) in &moved {
        assert!((on_ball.length() - 1.0).abs() < 1e-12, "on the sphere");
        assert!(
            (on_ball.abs() - corner).length() < 1e-12,
            "straight out from the centre"
        );
        assert_eq!(written.abs(), DVec3::splat(0.5));
    }
    let (points, is_stand_in) = app.scene.line_between(a, b).unwrap();
    assert!(!is_stand_in);
    assert_eq!(points.len(), EDGE_PREVIEW_POINTS);
    assert!(points.iter().all(|p| (p.length() - 1.0).abs() < 1e-3));
    assert_eq!(
        points[0],
        app.scene.point_position(a).unwrap(),
        "from the moved corner"
    );
    // An edge that is not projected runs straight between the moved corners.
    let above = id_at(&app, DVec3::new(-0.5, -0.5, 0.5));
    let (straight, is_stand_in) = app.scene.line_between(a, above).unwrap();
    assert!(!is_stand_in);
    assert_eq!(straight.first().copied(), app.scene.point_position(a));
    assert_eq!(straight.last().copied(), app.scene.point_position(above));

    let ctx = egui::Context::default();
    app.handle_action(InputAction::ToggleDivisions, &ctx);
    run_frames(&ctx, &mut app, 4);
    // Undo and redo rebuild the scene on a worker with the same preview.
    assert!(!app.geometry.projections.is_empty());
    let _ = std::fs::remove_dir_all(&case);
}

#[test]
fn a_projection_onto_geometry_that_is_not_shown_stays_a_dashed_stand_in() {
    let text = CUBE_IN_A_BALL.replace(
        "type sphere; centre (0 0 0); radius 1;",
        "type plate; origin (0 0 0); span (1 1 0);",
    );
    let (mut app, case) = app_with_dictionary("projection_stand_in", &text);
    app.finish_geometry_job();
    let (a, b) = (
        id_at(&app, DVec3::new(-0.5, -0.5, -0.5)),
        id_at(&app, DVec3::new(0.5, -0.5, -0.5)),
    );
    assert!(app.scene.moved_by_projection().is_empty());
    assert!(app.scene.line_between(a, b).unwrap().1);
    let ctx = egui::Context::default();
    run_frames(&ctx, &mut app, 3);
    let _ = std::fs::remove_dir_all(&case);
}

#[test]
fn the_project_edges_window_previews_the_edges_on_the_chosen_geometry() {
    let ctx = egui::Context::default();
    // The crate's near side half a unit from the block's edge along y at x = 1, z = 0.
    let near = BLOCK_BESIDE_A_BOX.replace("min (3 0 0)", "min (1.5 -1 -1)");
    let (mut app, case) = app_with_dictionary("project_window", &near);
    app.finish_geometry_job();
    run_frames(&ctx, &mut app, 4);
    let (a, b) = (
        id_at(&app, DVec3::X),
        id_at(&app, DVec3::new(1.0, 1.0, 0.0)),
    );
    app.edge_tools.project_window = Some(super::super::edge_tools::ProjectWindow {
        edges: vec![(a, b)],
        first: "crate".to_string(),
        ..Default::default()
    });
    let preview = app.project_window_preview();
    assert_eq!(preview.len(), 1);
    assert_eq!(preview[0].len(), EDGE_PREVIEW_POINTS);
    assert_eq!(
        preview[0][0],
        DVec3::X,
        "the ends stay where the points are"
    );
    let middle = preview[0][EDGE_PREVIEW_POINTS / 2];
    assert!(
        (middle - DVec3::new(1.5, 0.5, 0.0)).length() < 1e-9,
        "{middle}"
    );
    run_frames_from(&ctx, &mut app, 40, 3);

    let window = app.edge_tools.project_window.as_mut().unwrap();
    window.is_curve = true;
    assert!(app.project_window_preview().is_empty());
    run_frames_from(&ctx, &mut app, 50, 2);
    let _ = std::fs::remove_dir_all(&case);
}

#[test]
fn an_edge_farther_from_the_geometry_than_its_own_length_stays_straight_as_in_blockmesh() {
    // blockMesh's projectEdge searches no farther than the edge is long: the crate two
    // units away from an edge of length one is out of reach.
    let (mut app, case) = app_with_dictionary("project_far", BLOCK_BESIDE_A_BOX);
    app.finish_geometry_job();
    let (a, b) = (
        id_at(&app, DVec3::X),
        id_at(&app, DVec3::new(1.0, 1.0, 0.0)),
    );
    app.edge_tools.project_window = Some(super::super::edge_tools::ProjectWindow {
        edges: vec![(a, b)],
        first: "crate".to_string(),
        ..Default::default()
    });
    let preview = app.project_window_preview();
    let middle = preview[0][EDGE_PREVIEW_POINTS / 2];
    assert!((middle - DVec3::new(1.0, 0.5, 0.0)).length() < 1e-12);
    let _ = std::fs::remove_dir_all(&case);
}

#[test]
fn a_picked_surface_file_becomes_an_entry_copied_into_the_case_and_undo_removes_the_entry() {
    let case = scratch_folder("geometry_added");
    place_dictionary(&case, "system/blockMeshDict");
    std::fs::create_dir_all(case.join("constant")).unwrap();
    let outside = scratch_folder("geometry_added_source");
    let picked = outside.join("cone.obj");
    std::fs::copy(Path::new(FIXTURES).join("geometry/cone.obj"), &picked).unwrap();
    let ctx = egui::Context::default();
    let mut app = ViewportApp::default();
    app.open_case(&case);
    let entries = |app: &ViewportApp| app.document().unwrap().model.settings().geometry.clone();
    let n_before = entries(&app).len();
    import(&mut app, &picked);
    app.apply_geometry_import();
    let copy = case.join("constant/geometry/cone.obj");
    assert!(copy.is_file(), "copied to where blockMesh looks");
    assert_eq!(entries(&app).len(), n_before + 1);
    assert_eq!(entries(&app).last().unwrap().name, "cone");
    assert!(
        app.notice_text()
            .unwrap_or_default()
            .contains("was copied to"),
        "{:?}",
        app.notice_text()
    );
    app.request_geometry();
    app.finish_geometry_job();
    assert!(
        app.geometry().surface("cone").is_some(),
        "{:?}",
        geometry_messages(&app)
    );
    app.handle_action(InputAction::Undo, &ctx);
    let _ = wait_until_idle(&ctx, &mut app, 200);
    assert_eq!(entries(&app).len(), n_before);
    assert!(copy.is_file(), "undo takes the entry back, not the copy");
    import(&mut app, &outside.join("cone.txt"));
    assert!(
        app.notice_text()
            .unwrap_or_default()
            .starts_with("Not added"),
        "{:?}",
        app.notice_text()
    );
    let _ = std::fs::remove_dir_all(&case);
    let _ = std::fs::remove_dir_all(&outside);
}

/// Reads the file at `path` to import it.
fn import(app: &mut ViewportApp, path: &Path) {
    app.begin_geometry_import(path);
    app.finish_reading_import();
}

/// A case with an empty dictionary in mm, opened with the step tree on.
fn empty_case_in_mm(name: &str) -> (std::path::PathBuf, ViewportApp) {
    let case = scratch_folder(name);
    std::fs::create_dir_all(case.join("system")).unwrap();
    std::fs::create_dir_all(case.join("constant")).unwrap();
    let text = "FoamFile { format ascii; class dictionary; object blockMeshDict; }\n\
                units [mm];\nvertices (); edges (); blocks (); boundary ();\n";
    std::fs::write(case.join("system/blockMeshDict"), text).unwrap();
    let mut app = ViewportApp::default();
    app.open_path(&case.join("system/blockMeshDict"));
    (case, app)
}

/// The size of the geometry `name`, in metres, once it is read.
fn size_of(app: &mut ViewportApp, name: &str) -> DVec3 {
    app.request_geometry();
    app.finish_geometry_job();
    let surface = (app.geometry().surface(name)).unwrap_or_else(|| {
        panic!("no `{name}`: {:?}", geometry_messages(app));
    });
    let (low, high) = surface.bounds().expect("bounds");
    high - low
}

#[test]
fn a_step_file_is_converted_into_the_case_at_its_own_size() {
    let (case, mut app) = empty_case_in_mm("import_step");
    let fixtures = Path::new(env!("CARGO_MANIFEST_DIR")).join("crates/step/tests/fixtures");
    import(&mut app, &fixtures.join("inches.step"));
    app.apply_geometry_import();
    assert!(app.geometry.import.is_none(), "{:?}", app.notice_text());
    let obj = std::fs::read_to_string(case.join("constant/geometry/inches.obj")).expect("written");
    assert!(obj.starts_with("# Converted by gui4blockMesh from inches.step"));
    let size = size_of(&mut app, "inches") * 1000.0;
    assert!(
        (size - DVec3::new(25.4, 50.8, 25.4)).length() < 1e-6,
        "{size}"
    );
    let entry = app.document().unwrap().model.settings().geometry[0].clone();
    let ::geometry::GeometryShape::External { entries, .. } = entry.shape else {
        panic!("a file");
    };
    assert_eq!(entries[1], ("scale".to_string(), "25.4".to_string()));

    // Again, finer and under another name: the first file stays.
    import(&mut app, &fixtures.join("inches.step"));
    let read = |app: &ViewportApp| app.geometry.import.as_ref().unwrap().read.clone().unwrap();
    assert_eq!(app.geometry.import.as_ref().unwrap().name, "inches_2");
    let n_before = read(&app).n_triangles;
    app.convert_import(1e-5);
    app.finish_reading_import();
    assert!(read(&app).n_triangles > n_before);
    app.apply_geometry_import();
    assert!(case.join("constant/geometry/inches_2.obj").is_file());
    assert_eq!(app.history.edits.steps().steps().len(), 2, "each a step");
    let _ = std::fs::remove_dir_all(&case);
}

#[test]
fn a_surface_file_gets_the_unit_it_was_drawn_in() {
    let (case, mut app) = empty_case_in_mm("import_unit");
    let outside = scratch_folder("import_unit_source");
    std::fs::write(
        outside.join("part.obj"),
        "v 0 0 0\nv 2 0 0\nv 0 3 0\nf 1 2 3\n",
    )
    .unwrap();
    import(&mut app, &outside.join("part.obj"));
    let import_of = |app: &mut ViewportApp, metres: f64| {
        let import = app.geometry.import.as_mut().unwrap();
        assert_eq!(
            import.metres_per_file_unit, 0.001,
            "the dictionary's at first"
        );
        import.metres_per_file_unit = metres;
    };
    import_of(&mut app, 0.01);
    app.apply_geometry_import();
    let size = size_of(&mut app, "part");
    assert!(
        (size - DVec3::new(0.02, 0.03, 0.0)).length() < 1e-12,
        "{size}"
    );
    // The same file in its first unit is the same file: no copy, and no `scale`.
    import(&mut app, &outside.join("part.obj"));
    app.apply_geometry_import();
    let size = size_of(&mut app, "part_2");
    assert!(
        (size - DVec3::new(0.002, 0.003, 0.0)).length() < 1e-12,
        "{size}"
    );
    let _ = std::fs::remove_dir_all(&case);
    let _ = std::fs::remove_dir_all(&outside);
}

#[test]
fn the_import_window_is_drawn_and_closed() {
    let (case, mut app) = empty_case_in_mm("import_window");
    let ctx = egui::Context::default();
    let fixtures = Path::new(env!("CARGO_MANIFEST_DIR")).join("crates/step/tests/fixtures");
    app.begin_geometry_import(&fixtures.join("flange.step"));
    run_frames(&ctx, &mut app, 1);
    app.finish_reading_import();
    run_frames(&ctx, &mut app, 1);
    run_frames(&ctx, &mut app, 1);
    let import = app.geometry.import.as_ref().expect("still there");
    assert!(
        import
            .read
            .as_ref()
            .is_some_and(|read| read.edges.len() > 100)
    );
    app.geometry.is_window_open = false;
    run_frames(&ctx, &mut app, 1);
    assert!(app.geometry.import.is_none(), "closed with its window");
    let _ = std::fs::remove_dir_all(&case);
}
