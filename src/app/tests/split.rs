//! Split for interfaces.

use super::*;
use crate::input::shortcuts::InputAction;
use crate::selection::ElementKind;

#[test]
fn split_is_off_while_coincident_points_merge() {
    let ctx = egui::Context::default();
    let mut app = app_with_open_fixture(&ctx);
    app.settings
        .session
        .update_settings(|s| s.editing.merges_coincident_points = true);
    app.handle_action(InputAction::SplitPlane, &ctx);
    assert!(app.windows.split.is_none());
    assert!(
        app.notice_text()
            .unwrap()
            .contains("Merge coincident points"),
        "{:?}",
        app.notice_text()
    );
}

#[test]
fn a_split_through_the_block_makes_a_patch_pair_in_one_undo_step() {
    let ctx = egui::Context::default();
    let mut app = app_with_open_fixture(&ctx);
    app.handle_action(InputAction::SplitPlane, &ctx);
    let window = app.windows.split.as_mut().expect("open");
    window.point = DVec3::new(0.004, 0.005, 0.005);
    run_frames_from(&ctx, &mut app, 10, 2);
    app.apply_split_window();
    assert!(app.windows.split.is_none());
    let model = &app.document().unwrap().model;
    assert_eq!(model.iter_blocks().count(), 2);
    assert_eq!(
        model.iter_vertices().count(),
        16,
        "four cut points and their twins"
    );
    let a = model.patch("interface_a").expect("near side");
    let b = model.patch("interface_b").expect("far side");
    assert_eq!((a.faces.len(), b.faces.len()), (1, 1));
    assert!(!model.is_face_internal(a.faces[0]));
    app.handle_action(InputAction::Undo, &ctx);
    let _ = wait_until_idle(&ctx, &mut app, 20);
    assert_eq!(n_blocks(&app), 1, "one undo step");
    assert!(app.document().unwrap().model.patch("interface_a").is_none());
}

#[test]
fn a_tilted_plane_is_refused_and_shows_the_block() {
    let ctx = egui::Context::default();
    let mut app = app_with_open_fixture(&ctx);
    app.handle_action(InputAction::SplitPlane, &ctx);
    let window = app.windows.split.as_mut().expect("open");
    window.point = DVec3::splat(0.005);
    window.direction =
        super::super::replicate_window::DirectionChoice::Typed(DVec3::new(1.0, 1.0, 0.0));
    run_frames_from(&ctx, &mut app, 10, 2);
    app.apply_split_window();
    assert!(app.windows.split.is_some(), "stays open");
    assert_eq!(n_blocks(&app), 1);
    assert_eq!(
        app.pick.selection.explicit(ElementKind::Block).len(),
        1,
        "the refused block is selected"
    );
}

#[test]
fn a_split_can_make_a_coupled_pair_that_the_patch_editor_recouples_as_walls() {
    use mesh_model::{CoupleTransform, PatchType};
    let ctx = egui::Context::default();
    let mut app = app_with_open_fixture(&ctx);
    app.handle_action(InputAction::SplitPlane, &ctx);
    let window = app.windows.split.as_mut().expect("open");
    window.point = DVec3::new(0.004, 0.005, 0.005);
    window.pair = crate::editing::patches::PairKind::Cyclic;
    run_frames_from(&ctx, &mut app, 10, 2);
    app.apply_split_window();
    let model = &app.document().unwrap().model;
    assert_eq!(
        model.patch("interface_a").unwrap().patch_type,
        PatchType::Cyclic {
            neighbour_patch: "interface_b".into(),
            transform: CoupleTransform::None,
        }
    );
    let coupling_errors: Vec<_> = crate::project::check_reports(model)
        .into_iter()
        .filter(|r| r.severity == Severity::Error)
        .collect();
    assert!(coupling_errors.is_empty(), "{coupling_errors:?}");

    // The editor on one side: mappedWall with "Couple both sides" turns the other too.
    let index = app
        .scene
        .patch_names()
        .iter()
        .position(|n| n == "interface_a")
        .unwrap();
    app.handle_legend_event(
        crate::viewport::scene::legend::LegendEvent::Edit(FaceRole::Patch(index)),
        false,
    );
    let editor = app.patching.editor.as_mut().expect("the editor opens");
    assert!(editor.does_couple_partner, "on by default");
    let walls = PatchType::MappedWall(mesh_model::MappedCoupling {
        neighbour_region: None,
        neighbour_patch: "interface_b".into(),
        transform: CoupleTransform::Automatic,
    });
    editor.patch_type = super::super::patch_types::TypeFields::of(&walls, 0.001);
    app.apply_patch_editor();
    assert!(app.patching.editor.is_none(), "applied");
    let model = &app.document().unwrap().model;
    assert_eq!(
        model.patch("interface_b").unwrap().patch_type,
        walls.partner_type("interface_a").unwrap()
    );
    assert!(
        app.notice_text()
            .unwrap()
            .contains("interface_b is coupled back"),
        "{:?}",
        app.notice_text()
    );
    app.handle_action(InputAction::Undo, &ctx);
    let _ = wait_until_idle(&ctx, &mut app, 30);
    assert!(
        app.document()
            .unwrap()
            .model
            .patch("interface_b")
            .unwrap()
            .patch_type
            .is_cyclic(),
        "both sides in one undo step"
    );
}

#[test]
fn work_out_fills_in_the_transform_of_a_split_pair() {
    use mesh_model::{CoupleTransform, PatchType};
    let ctx = egui::Context::default();
    let mut app = app_with_open_fixture(&ctx);
    app.handle_action(InputAction::SplitPlane, &ctx);
    app.windows.split.as_mut().unwrap().point = DVec3::new(0.004, 0.005, 0.005);
    run_frames_from(&ctx, &mut app, 10, 2);
    app.apply_split_window();
    run_frames_from(&ctx, &mut app, 12, 1);
    let index = app
        .scene
        .patch_names()
        .iter()
        .position(|n| n == "interface_a")
        .unwrap();
    app.handle_legend_event(
        crate::viewport::scene::legend::LegendEvent::Edit(FaceRole::Patch(index)),
        false,
    );
    let editor = app.patching.editor.as_mut().unwrap();
    editor.patch_type = super::super::patch_types::TypeFields::of(
        &PatchType::Cyclic {
            neighbour_patch: "interface_b".into(),
            transform: CoupleTransform::Automatic,
        },
        0.001,
    );
    app.work_out_editor_transform();
    let editor = app.patching.editor.as_ref().unwrap();
    assert_eq!(
        editor.patch_type.patch_type().unwrap().transform(),
        Some(&CoupleTransform::None),
        "coincident sides need no transform"
    );
}

#[test]
fn the_couples_window_adds_edits_and_removes_couples_one_undo_step_each() {
    use mesh_model::CoupleTransform;
    let ctx = egui::Context::default();
    let mut app = app_with_open_fixture(&ctx);
    app.handle_action(InputAction::SplitPlane, &ctx);
    let window = app.windows.split.as_mut().expect("open");
    window.point = DVec3::new(0.004, 0.005, 0.005);
    window.pair = crate::editing::patches::PairKind::NonConformal;
    run_frames_from(&ctx, &mut app, 10, 2);
    app.apply_split_window();
    let couples = |app: &ViewportApp| {
        app.document()
            .unwrap()
            .model
            .settings()
            .non_conformal
            .couples
            .clone()
    };
    let made = couples(&app);
    assert_eq!(made.len(), 1, "Split made the couple");
    assert_eq!(
        (
            made[0].owner_patch.as_str(),
            made[0].neighbour_patch.as_str()
        ),
        ("interface_a", "interface_b")
    );

    app.handle_action(InputAction::EditNonConformalCouples, &ctx);
    run_frames_from(&ctx, &mut app, 12, 2);
    let window = app.windows.couples.as_mut().expect("the window opens");
    assert_eq!(window.editing, Some(0), "on the first couple");
    window.fields.name = "slide".to_string();
    app.apply_couples_window();
    assert_eq!(couples(&app)[0].name, "slide");
    assert_eq!(couples(&app)[0].transform, CoupleTransform::Automatic);

    let window = app.windows.couples.as_mut().unwrap();
    *window = super::super::couples_window::CouplesWindow {
        editing: None,
        fields: super::super::couples_window::CoupleFields {
            name: "slide".to_string(),
            owner: "interface_b".to_string(),
            neighbour: "interface_a".to_string(),
            transform: window.fields.transform.clone(),
        },
    };
    app.apply_couples_window();
    assert_eq!(couples(&app).len(), 1, "a name used twice is refused");
    assert!(app.notice_text().unwrap().contains("exists already"));

    app.windows.couples.as_mut().unwrap().fields.name = "back".to_string();
    app.work_out_couple_transform();
    app.apply_couples_window();
    let now = couples(&app);
    assert_eq!(now.len(), 2);
    assert_eq!(
        now[1].transform,
        CoupleTransform::Automatic,
        "coincident sides: none, which a couple writes as no entry"
    );
    app.handle_action(InputAction::Undo, &ctx);
    let _ = wait_until_idle(&ctx, &mut app, 30);
    assert_eq!(couples(&app).len(), 1, "one undo step");
}
