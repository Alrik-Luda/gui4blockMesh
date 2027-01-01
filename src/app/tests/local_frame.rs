//! Local coordinates in the transform tools: a face's frame, the pivot at its centre, a Δ
//! along its normal.

use super::*;
use crate::input::shortcuts::InputAction;
use crate::selection::ElementKind;

#[test]
fn a_typed_local_y_move_takes_a_face_along_its_normal() {
    let ctx = egui::Context::default();
    let mut app = app_with_open_fixture(&ctx);
    let model = &app.document().unwrap().model;
    let (loop_ids, corners) = model
        .iter_faces()
        .find(|(id, _)| model.find_blocks_using_face(*id).len() == 1)
        .map(|(_, f)| {
            let corners: Vec<DVec3> = f
                .vertices
                .iter()
                .map(|v| model.vertex(*v).unwrap().world_position)
                .collect();
            (f.vertices.clone(), corners)
        })
        .expect("an outer face");
    let normal = mesh_model::loop_normal(&corners).unwrap();
    let centre = corners.iter().sum::<DVec3>() / corners.len() as f64;
    app.pick.selection.replace(ElementKind::Face, &loop_ids);
    app.handle_action(InputAction::ToggleMoveTool, &ctx);
    assert!(app.is_action_enabled(InputAction::ToggleLocalFrame));
    app.handle_action(InputAction::ToggleLocalFrame, &ctx);
    assert!(app.is_transform_local());
    let up = app.transform_axes().col(1);
    assert!(
        (up.dot(normal).abs() - 1.0).abs() < 1e-9,
        "local y along the normal"
    );
    assert!(
        (app.resting_pivot().unwrap() - centre).length() < 1e-9,
        "pivot at the centre"
    );

    app.commit_dialog_value(1, "0.1");
    let moved = app
        .document()
        .unwrap()
        .model
        .vertex(loop_ids[0])
        .unwrap()
        .world_position;
    let step = 0.1 * app.metres_per_unit();
    assert!(
        (moved - (corners[0] + up * step)).length() < 1e-9,
        "moved along the normal: {moved}"
    );

    // Points alone give no frame: world coordinates.
    app.pick
        .selection
        .replace(ElementKind::Point, &[loop_ids[0]]);
    assert!(!app.is_transform_local());
    assert_eq!(app.transform_axes(), glam::DMat3::IDENTITY);
}
