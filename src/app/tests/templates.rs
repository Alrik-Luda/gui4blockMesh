//! Templates and Reorder vertices.

use super::*;
use crate::editing::templates::TemplateKind;
use crate::input::shortcuts::InputAction;
use crate::selection::ElementKind;

#[test]
fn a_template_inserts_where_asked_in_one_undo_step() {
    let ctx = egui::Context::default();
    let mut app = app_with_open_fixture(&ctx);
    app.handle_action(InputAction::SelectNone, &ctx);
    app.handle_action(InputAction::InsertTemplate, &ctx);
    let window = app.windows.template.as_mut().expect("open");
    window.kind = TemplateKind::OGrid;
    window.at = DVec3::new(0.05, 0.0, 0.0);
    run_frames_from(&ctx, &mut app, 10, 2);
    app.insert_template();
    assert!(app.windows.template.is_none());
    assert_eq!(n_blocks(&app), 6);
    assert_eq!(
        app.pick.selection.explicit(ElementKind::Block).len(),
        5,
        "the new blocks"
    );
    let model = &app.document().unwrap().model;
    assert!(
        ["inlet", "outlet", "wall"]
            .iter()
            .all(|name| model.patch(name).is_some())
    );
    let errors = crate::project::check_reports(model)
        .into_iter()
        .filter(|r| r.severity == Severity::Error)
        .count();
    assert_eq!(errors, 0);
    app.handle_action(InputAction::Undo, &ctx);
    let _ = wait_until_idle(&ctx, &mut app, 20);
    assert_eq!(n_blocks(&app), 1);
    assert!(app.document().unwrap().model.patch("wall").is_none());
}

#[test]
fn reorder_turns_the_selected_block_and_esc_closes_the_window() {
    let ctx = egui::Context::default();
    let mut app = app_with_open_fixture(&ctx);
    let points = app.scene.elements_of(ElementKind::Point);
    app.select_explicitly(ElementKind::Point, &points);
    app.handle_action(InputAction::ReorderVerticesAdvanced, &ctx);
    let window = app.windows.reorder.as_mut().expect("open on the one block");
    assert_eq!((window.x1, window.x2), (0, 2), "+X and +Y now");
    window.x1 = 4;
    window.x2 = 0;
    run_frames_from(&ctx, &mut app, 10, 2);
    app.apply_reorder(false);
    let model = &app.document().unwrap().model;
    let (_, block) = model.iter_blocks().next().unwrap();
    let axes = crate::editing::reorder::block_axes(model, block);
    assert!(axes[0].normalize().dot(DVec3::Z) > 0.999);
    app.handle_action(InputAction::LeaveTool, &ctx);
    assert!(app.windows.reorder.is_none());

    app.handle_action(InputAction::SelectNone, &ctx);
    app.handle_action(InputAction::ReorderVerticesAdvanced, &ctx);
    assert!(app.windows.reorder.is_none(), "no block selected");
}

#[test]
fn new_from_a_template_writes_and_opens_a_dictionary_at_the_origin() {
    let folder = scratch_folder("new_from_template");
    let ctx = egui::Context::default();
    let mut app = ViewportApp::default();
    app.apply_welcome_choice(crate::ui::welcome::WelcomeChoice::NewFromTemplate, &ctx);
    let window = app.windows.template.as_mut().expect("the Templates window");
    assert!(window.is_new);
    window.kind = TemplateKind::OGrid;
    run_frames(&ctx, &mut app, 2);
    let path = folder.join("case/system/blockMeshDict");
    assert!(app.create_from_template(&path));
    assert!(path.exists());
    assert_eq!(n_blocks(&app), 5);
    let model = &app.document().unwrap().model;
    let min_z = model
        .iter_vertices()
        .map(|(_, v)| v.world_position.z)
        .fold(f64::INFINITY, f64::min);
    assert_eq!(min_z, 0.0, "it starts at the origin");
    assert!(model.patch("inlet").is_some() && model.patch("outlet").is_some());
    assert!(app.windows.template.is_none());
}

#[test]
fn reorder_vertices_puts_a_turned_block_back_in_one_click() {
    let ctx = egui::Context::default();
    let mut app = app_with_open_fixture(&ctx);
    let (id, block) = {
        let (id, b) = app.document().unwrap().model.iter_blocks().next().unwrap();
        (id, b.clone())
    };
    let turned = crate::editing::replicate::reordered_block(&block, [1, 2, 3, 0, 5, 6, 7, 4]);
    change_file(
        &mut app,
        vec![mesh_model::ModelCommand::set_block(id, turned)],
    );
    let points = app.scene.elements_of(ElementKind::Point);
    app.select_explicitly(ElementKind::Point, &points);
    app.handle_action(InputAction::ReorderVertices, &ctx);
    let model = &app.document().unwrap().model;
    let block = model.block(id).unwrap();
    let axes = crate::editing::reorder::block_axes(model, block);
    assert!(axes[0].normalize().dot(DVec3::X) > 0.999);
    assert!(axes[1].normalize().dot(DVec3::Y) > 0.999);
    app.handle_action(InputAction::ReorderVertices, &ctx);
    assert!(app.notice_text().unwrap().contains("nothing changed"));
}

#[test]
fn a_new_empty_dictionary_is_written_opened_and_can_be_built_on() {
    let folder = scratch_folder("new_empty");
    let ctx = egui::Context::default();
    let mut app = ViewportApp::default();
    app.apply_welcome_choice(crate::ui::welcome::WelcomeChoice::NewDictionary, &ctx);
    assert_eq!(
        app.files.dialog.as_ref().map(|d| d.purpose()),
        Some(crate::ui::file_dialog::FileDialogPurpose::NewEmpty)
    );
    let path = folder.join("case/system/blockMeshDict");
    assert!(app.create_empty_dictionary(&path));
    assert!(path.exists());
    let model = &app.document().unwrap().model;
    assert_eq!(model.iter_vertices().count(), 0);
    assert_eq!(n_blocks(&app), 0);
    assert_eq!(
        app.messages.reports.counts().n_errors,
        1,
        "only the reminder that blockMesh needs a block: {:?}",
        app.messages.reports
    );
    run_frames(&ctx, &mut app, 2);
    app.handle_action(InputAction::CreateBlock, &ctx);
    assert_eq!(
        n_blocks(&app),
        1,
        "a block can be created in the new dictionary"
    );
    assert_eq!(
        app.messages.reports.counts().n_errors,
        0,
        "{:?}",
        app.messages.reports
    );
}

#[test]
fn a_new_dictionary_never_replaces_an_existing_file() {
    let folder = scratch_folder("new_over_existing");
    let path = folder.join("blockMeshDict");
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::write(&path, "earlier work").unwrap();
    let mut app = ViewportApp::default();
    assert!(!app.create_empty_dictionary(&path));
    assert_eq!(std::fs::read_to_string(&path).unwrap(), "earlier work");
    assert!(app.document().is_none());
}
