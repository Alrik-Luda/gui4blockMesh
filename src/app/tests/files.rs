//! Opening dictionaries and case folders, the dialogs, the welcome screen, remembered views
//! and exporting.

use super::*;
use crate::input::shortcuts::InputAction;
use crate::viewport::camera::Projection;

#[test]
fn opening_the_master_fixture_draws_and_fits_it() {
    let ctx = egui::Context::default();
    let mut app = ViewportApp::default();
    assert!(app.open_path(&Path::new(FIXTURES).join("master.blockMeshDict")));
    run_frames(&ctx, &mut app, 10);
    assert!(
        !app.view.is_fit_pending,
        "the camera was fitted once the reports panel had opened"
    );
    assert!(app.notice_text().unwrap().starts_with("Opened"));
    assert!(
        app.messages.panel.is_open,
        "the master fixture has a warning"
    );
}

#[test]
fn clicking_a_report_highlights_its_element() {
    let ctx = egui::Context::default();
    let mut app = ViewportApp::default();
    let path = Path::new(FIXTURES).join("tutorials/rotatingCube.blockMeshDict");
    assert!(app.open_path(&path));
    run_frames(&ctx, &mut app, 2);
    let with_subject = (0..app.reports().len())
        .find(|i| app.reports().get(*i).is_some_and(|r| r.subject.is_some()))
        .expect("the check reports the coincident points");
    let target_before = app.view.panes.main().world_target;
    app.focus_report(with_subject, false);
    assert!(!app.pick.highlight.is_empty());
    assert_eq!(
        app.view.panes.main().world_target,
        target_before,
        "the camera glides there over the next frames"
    );
    run_frames(&ctx, &mut app, 10);
    assert_ne!(
        app.view.panes.main().world_target,
        target_before,
        "the camera moved onto it"
    );
    assert_eq!(
        *app.view.panes.main(),
        app.view.panes.end_camera(PaneId::Main)
    );
}

#[test]
fn both_dialogs_draw_and_close() {
    let ctx = egui::Context::default();
    let mut app = ViewportApp::default();
    app.handle_action(InputAction::ExportDictionary, &ctx);
    assert!(app.export.preview.is_none(), "nothing to export yet");
    assert!(app.open_path(&Path::new(FIXTURES).join("variant_units.blockMeshDict")));

    app.handle_action(InputAction::OpenDictionary, &ctx);
    run_frames(&ctx, &mut app, 2);
    assert!(app.files.dialog.is_some());
    app.files.dialog = None;

    app.handle_action(InputAction::ExportDictionary, &ctx);
    assert!(app.export.preview.is_some());
    run_frames(&ctx, &mut app, 2);
    assert!(
        app.export.preview.is_some(),
        "the dialog waits for a choice"
    );
}

#[test]
fn a_file_that_cannot_be_opened_is_reported_and_the_open_one_stays() {
    let mut app = ViewportApp::default();
    assert!(app.open_path(&Path::new(FIXTURES).join("variant_units.blockMeshDict")));
    assert!(!app.open_path(&Path::new(FIXTURES).join("no_such_file")));
    assert!(app.document().is_some());
    assert_eq!(app.reports().counts().n_errors, 1);
    assert!(app.notice_text().unwrap().contains("could not be read"));
}

#[test]
fn the_welcome_screen_shows_until_a_dictionary_opens_and_after_it_closes() {
    let folder = scratch_folder("welcome");
    let dict = place_dictionary(&folder, "case/system/blockMeshDict");
    let ctx = egui::Context::default();
    let mut app = ViewportApp::new(Some(StoreRoot::at(folder.join("store"))));
    run_frames(&ctx, &mut app, 2);
    assert!(app.document().is_none());

    app.apply_welcome_choice(WelcomeChoice::OpenDictionary, &ctx);
    assert!(app.files.dialog.is_some());
    app.files.dialog = None;

    assert!(app.open_path(&dict));
    run_frames(&ctx, &mut app, 2);
    app.handle_action(InputAction::CloseDictionary, &ctx);
    assert!(app.document().is_none());
    assert!(app.reports().is_empty());
    assert_eq!(
        app.settings.session.recent().len(),
        1,
        "it is listed as recent"
    );
    run_frames(&ctx, &mut app, 2);

    app.apply_welcome_choice(WelcomeChoice::OpenRecent(dict), &ctx);
    assert!(app.document().is_some());
}

#[test]
fn a_dictionary_opens_in_the_view_it_was_left_in() {
    let folder = scratch_folder("view");
    let dict = place_dictionary(&folder, "case/system/blockMeshDict");
    let ctx = egui::Context::default();
    let mut app = ViewportApp::new(Some(StoreRoot::at(folder.join("store"))));
    assert!(app.open_path(&dict));
    run_frames(&ctx, &mut app, 4);
    app.view
        .panes
        .main_mut()
        .orbit(DVec2::new(250.0, 0.0), 0.005);
    app.view.panes.main_mut().distance *= 3.0;
    let left_in = *app.view.panes.main();
    app.close_document();

    let mut next_run = ViewportApp::new(Some(StoreRoot::at(folder.join("store"))));
    assert!(next_run.open_path(&dict));
    assert!(
        !next_run.view.is_fit_pending,
        "the saved view is used, not a fit"
    );
    let restored = *next_run.view.panes.main();
    assert!(restored.world_target.distance(left_in.world_target) < 1e-12);
    assert!((restored.distance - left_in.distance).abs() < 1e-12);
    assert!(restored.orientation.abs_diff_eq(left_in.orientation, 1e-12));

    std::fs::write(
        &dict,
        std::fs::read_to_string(&dict).unwrap() + "\n// edited elsewhere\n",
    )
    .unwrap();
    next_run.close_document();
    let mut after_edit = ViewportApp::new(Some(StoreRoot::at(folder.join("store"))));
    assert!(after_edit.open_path(&dict));
    assert!(
        after_edit.view.is_fit_pending,
        "a changed file is fitted afresh"
    );
    assert!(
        after_edit
            .reports()
            .iter()
            .any(|r| r.message.to_string().contains("changed outside"))
    );
}

#[test]
fn a_case_folder_opens_its_dictionary_or_asks_which_one() {
    let folder = scratch_folder("case");
    let ctx = egui::Context::default();
    let mut app = ViewportApp::default();

    app.open_case(&folder);
    assert!(app.document().is_none());
    assert_eq!(app.reports().counts().n_errors, 1, "no dictionary found");

    place_dictionary(&folder, "system/blockMeshDict");
    app.open_case(&folder);
    assert!(app.document().is_some());
    assert!(app.files.case_choice.is_none());

    place_dictionary(&folder, "system/rotor/blockMeshDict");
    app.open_case(&folder);
    assert_eq!(
        app.files.case_choice.as_ref().map(|c| c.dictionaries.len()),
        Some(2)
    );
    run_frames(&ctx, &mut app, 2);
    assert!(
        app.files.case_choice.is_some(),
        "the chooser waits for a choice"
    );
}

#[test]
fn short_paths_keep_the_case_name() {
    assert_eq!(
        short_path(Path::new("/home/u/run/pitzDaily/system/blockMeshDict")),
        "pitzDaily/system/blockMeshDict"
    );
}

#[test]
fn closing_while_a_side_view_is_shown_alone_saves_it_as_the_3d_view() {
    let folder =
        std::env::temp_dir().join(format!("gui4blockmesh-side-save-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).unwrap();
    let dict = folder.join("blockMeshDict");
    std::fs::copy(
        Path::new(FIXTURES).join("variant_units.blockMeshDict"),
        &dict,
    )
    .unwrap();
    let ctx = egui::Context::default();
    let mut app = ViewportApp::new(Some(StoreRoot::at(folder.join("store"))));
    assert!(app.open_path(&dict));
    run_frames(&ctx, &mut app, 6);
    app.handle_action(InputAction::ToggleQuadView, &ctx);
    app.view.panes.toggle_quad(Some(PaneId::Top));
    let top = *app.view.panes.camera(PaneId::Top);
    app.close_document();

    let mut next_run = ViewportApp::new(Some(StoreRoot::at(folder.join("store"))));
    assert!(next_run.open_path(&dict));
    assert_eq!(
        next_run.view.panes.layout(),
        PaneLayout::Single(PaneId::Main),
        "always the 3D view"
    );
    let main = next_run.view.panes.main();
    assert!(main.orientation.abs_diff_eq(top.orientation, 1e-12));
    assert_eq!(
        main.projection,
        Projection::Perspective,
        "the 3D projection"
    );
    let _ = std::fs::remove_dir_all(&folder);
}

#[test]
fn an_export_keeps_loose_geometry_as_comments_that_come_back_on_opening() {
    let ctx = egui::Context::default();
    let mut app = app_with_open_fixture(&ctx);
    let at = free_spot(&app);
    press_with_cursor_at(&ctx, &mut app, 10, at, egui::Key::F, egui::Modifiers::ALT);
    let folder = scratch_folder("loose_export");
    let target = folder.join("blockMeshDict");
    app.begin_export(Some(target.clone()));
    let preview = app.export.preview.clone().unwrap();
    assert_eq!((preview.n_loose_edges, preview.n_loose_faces), (0, 1));
    assert!(
        preview.keeps_loose_geometry,
        "kept unless the user says otherwise"
    );
    assert!(preview.text.contains("// gui4blockMesh loose-face ("));

    app.export.keeps_loose_geometry = false;
    app.begin_export(Some(target.clone()));
    assert!(
        !app.export
            .preview
            .as_ref()
            .unwrap()
            .text
            .contains("loose-face")
    );

    app.export.keeps_loose_geometry = true;
    app.begin_export(Some(target.clone()));
    crate::project::write_export(app.export.preview.as_ref().unwrap()).unwrap();
    assert!(app.open_path(&target));
    assert_eq!(app.scene.faces_with_role(&FaceRole::Loose).len(), 1);
    assert_eq!(app.document().unwrap().n_comments_dropped, 0);
}
