//! The autosave of unexported work: written while there is some, kept through closing and
//! offered back on opening, removed by an export or a discard.

use super::*;
use crate::input::shortcuts::InputAction;

/// Whether the store under `folder` holds an autosave for `dict`.
fn has_autosave(folder: &Path, dict: &Path) -> bool {
    let store = project_storage::ProjectStore::new(StoreRoot::at(folder.join("store")));
    let id = project_storage::ProjectId::for_path(&crate::project::resolved_path(dict));
    store.read_autosave(&id).unwrap().is_some()
}

/// An app on the store under `folder` with `dict` open and one point created (unexported).
fn app_with_unexported_point(ctx: &egui::Context, folder: &Path, dict: &Path) -> ViewportApp {
    let mut app = ViewportApp::new(Some(StoreRoot::at(folder.join("store"))));
    assert!(app.open_path(dict));
    run_frames(ctx, &mut app, 2);
    app.handle_action(InputAction::CreateVertex, ctx);
    assert!(app.is_modified());
    app
}

/// How many points the open model has.
fn n_points(app: &ViewportApp) -> usize {
    app.document().unwrap().model.iter_vertices().count()
}

#[test]
fn unexported_work_survives_closing_and_can_be_restored() {
    let folder = scratch_folder("autosave_restore");
    let dict = place_dictionary(&folder, "case/system/blockMeshDict");
    let ctx = egui::Context::default();
    let mut app = app_with_unexported_point(&ctx, &folder, &dict);
    let with_point = n_points(&app);
    app.close_document();
    assert!(has_autosave(&folder, &dict), "closing keeps the work");

    let mut next_run = ViewportApp::new(Some(StoreRoot::at(folder.join("store"))));
    assert!(next_run.open_path(&dict));
    let recovery = next_run
        .files
        .recovery
        .as_ref()
        .expect("the work is offered");
    assert!(!recovery.is_dict_changed);
    assert_eq!(
        n_points(&next_run),
        with_point - 1,
        "the file is read first"
    );
    run_frames(&ctx, &mut next_run, 2);
    assert!(
        next_run.files.recovery.is_some(),
        "the dialog waits for a choice"
    );

    let restored = next_run.files.recovery.take().unwrap();
    next_run.restore(restored, "just now");
    assert_eq!(n_points(&next_run), with_point);
    assert!(next_run.is_modified(), "restored work counts as unexported");
}

#[test]
fn an_export_or_a_discard_removes_the_autosave() {
    let folder = scratch_folder("autosave_export");
    let dict = place_dictionary(&folder, "case/system/blockMeshDict");
    let ctx = egui::Context::default();
    let mut app = app_with_unexported_point(&ctx, &folder, &dict);
    app.keep_unexported_work();
    assert!(has_autosave(&folder, &dict));
    app.handle_action(InputAction::ExportDictionary, &ctx);
    app.finish_export();
    assert!(!app.is_modified());
    assert!(
        !has_autosave(&folder, &dict),
        "the export holds the work now"
    );

    app.handle_action(InputAction::CreateVertex, &ctx);
    app.close_document();
    assert!(has_autosave(&folder, &dict));
    let mut next_run = ViewportApp::new(Some(StoreRoot::at(folder.join("store"))));
    assert!(next_run.open_path(&dict));
    assert!(next_run.files.recovery.is_some());
    next_run.files.recovery = None;
    next_run.settings.session.discard_autosave(&dict);
    next_run.close_document();
    assert!(
        !has_autosave(&folder, &dict),
        "nothing unexported, nothing kept"
    );
}

#[test]
fn the_autosave_is_written_when_it_is_due() {
    let folder = scratch_folder("autosave_due");
    let dict = place_dictionary(&folder, "case/system/blockMeshDict");
    let ctx = egui::Context::default();
    let mut app = app_with_unexported_point(&ctx, &folder, &dict);
    let interval = app.settings.session.settings().autosave_interval_seconds as usize;
    // Frames are 0.05 s apart (`run_frame_held`).
    run_frames_from(&ctx, &mut app, 10, 3);
    assert!(!has_autosave(&folder, &dict), "not due yet");
    run_frame_with(&ctx, &mut app, 10 + interval * 20 + 40, Vec::new());
    assert!(has_autosave(&folder, &dict), "written once due");
}

#[test]
fn a_file_changed_since_the_work_began_is_said() {
    let folder = scratch_folder("autosave_changed");
    let dict = place_dictionary(&folder, "case/system/blockMeshDict");
    let ctx = egui::Context::default();
    let mut app = app_with_unexported_point(&ctx, &folder, &dict);
    app.close_document();
    std::fs::write(
        &dict,
        std::fs::read_to_string(&dict).unwrap() + "\n// edited elsewhere\n",
    )
    .unwrap();
    let mut next_run = ViewportApp::new(Some(StoreRoot::at(folder.join("store"))));
    assert!(next_run.open_path(&dict));
    assert!(next_run.files.recovery.as_ref().unwrap().is_dict_changed);
    run_frames(&ctx, &mut next_run, 2);
}
