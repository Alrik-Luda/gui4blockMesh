//! The Mesh quality dialog: its values, when they are worked out, its list and its marks.

use super::variables::drawn_texts;
use super::*;
use crate::app::cell_quality::QualityOutcome;
use crate::input::shortcuts::InputAction;
use mesh_quality::Measure;

/// Two blocks, the second folded over at a corner; checkMesh's values for them are in the
/// tests of the crate `mesh_quality`.
const FOLDED: &str = include_str!("../../../crates/mesh_quality/tests/cases/folded.blockMeshDict");

/// The app with `text` open as a dictionary, its dialogs floating.
fn app_with(ctx: &egui::Context, name: &str, text: &str) -> ViewportApp {
    let path = scratch_folder(name).join("system/blockMeshDict");
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(&path, text).unwrap();
    let mut app = ViewportApp::default();
    assert!(app.open_path(&path));
    app.messages.panel.is_open = false;
    app.handle_action(InputAction::ToggleSidePanel, ctx);
    run_frames(ctx, &mut app, 6);
    app
}

/// A box of `cells` in each direction.
fn box_of(cells: u32) -> String {
    format!(
        "FoamFile {{ format ascii; class dictionary; object blockMeshDict; }}
scale 1;
vertices ( (0 0 0) (1 0 0) (1 1 0) (0 1 0) (0 0 1) (1 0 1) (1 1 1) (0 1 1) );
blocks ( hex (0 1 2 3 4 5 6 7) ({cells} {cells} {cells}) simpleGrading (1 1 1) );
"
    )
}

/// Draws frames from `frame` on until the values are those of the model; the next frame.
fn wait_for_values(ctx: &egui::Context, app: &mut ViewportApp, frame: usize) -> usize {
    for frame in frame..frame + 5000 {
        run_frame_with(ctx, app, frame, Vec::new());
        if !app.quality.is_outdated() && app.quality.outcome.is_some() {
            return frame + 1;
        }
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
    panic!("the values never came");
}

/// The values worked out last.
fn values(app: &ViewportApp) -> &mesh_quality::MeshQuality {
    match app.quality.outcome.as_ref() {
        Some(QualityOutcome::Values(quality)) => quality,
        other => panic!("no values: {other:?}"),
    }
}

/// Pulls the point the model lists first by `by`.
fn pull_first_point(app: &mut ViewportApp, by: DVec3) {
    let (id, at) = {
        let model = &app.document().unwrap().model;
        let (id, vertex) = model.iter_vertices().next().unwrap();
        (id, vertex.world_position)
    };
    assert!(place(app, "pulled", id, at + by));
}

#[test]
fn the_dialog_shows_what_checkmesh_reports() {
    let ctx = egui::Context::default();
    let mut app = app_with(&ctx, "quality_folded", FOLDED);
    app.handle_action(InputAction::MeshQuality, &ctx);
    assert!(app.is_action_selected(InputAction::MeshQuality));
    wait_for_values(&ctx, &mut app, 10);
    let summary = values(&app).summary;
    assert_eq!(summary.n_cells, 300);
    assert!(summary.n_negative_volumes > 0);
    let texts: Vec<String> = (drawn_texts(&ctx, &mut app).into_iter())
        .map(|(text, _)| text)
        .collect();
    let has = |wanted: &str| texts.iter().any(|text| text.contains(wanted));
    assert!(has("300") && has("Largest non-orthogonality"), "{texts:?}");
    assert!(has(&format!(
        "{} cells not above 0",
        summary.n_negative_volumes
    )));
    assert!(has("As checkMesh would say:") && !has("Mesh OK"));
    assert!(
        !has("Largest aspect ratio"),
        "left out while cells are inside out"
    );
}

#[test]
fn a_good_mesh_is_said_to_be_ok() {
    let ctx = egui::Context::default();
    let mut app = app_with(&ctx, "quality_ok", &box_of(4));
    app.handle_action(InputAction::MeshQuality, &ctx);
    wait_for_values(&ctx, &mut app, 10);
    let texts = drawn_texts(&ctx, &mut app);
    let has = |wanted: &str| texts.iter().any(|(text, _)| text.contains(wanted));
    assert!(has("Mesh OK") && has("Largest aspect ratio"), "{texts:?}");
    assert!(app.marked_cells().is_empty());
}

#[test]
fn nothing_is_worked_out_while_the_dialog_is_closed() {
    let ctx = egui::Context::default();
    let mut app = app_with(&ctx, "quality_closed", &box_of(4));
    pull_first_point(&mut app, DVec3::X * 0.1);
    run_frames_from(&ctx, &mut app, 10, 20);
    assert!(app.quality.outcome.is_none() && !app.quality.is_outdated());
    app.handle_action(InputAction::MeshQuality, &ctx);
    let frame = wait_for_values(&ctx, &mut app, 30);
    app.handle_action(InputAction::MeshQuality, &ctx);
    run_frame_with(&ctx, &mut app, frame, Vec::new());
    assert!(app.quality.outcome.is_none(), "closing lets go of them");
}

#[test]
fn an_edit_works_the_values_out_anew_after_a_pause_and_keeps_the_old_ones_until_then() {
    let ctx = egui::Context::default();
    let mut app = app_with(&ctx, "quality_edit", &box_of(4));
    app.handle_action(InputAction::MeshQuality, &ctx);
    let frame = wait_for_values(&ctx, &mut app, 10);
    let before = values(&app).summary;
    assert_eq!(before.max_non_orthogonality, 0.0);
    pull_first_point(&mut app, DVec3::new(0.4, 0.3, 0.0));
    // A frame is a twentieth of a second, the pause six of them.
    run_frames_from(&ctx, &mut app, frame, 4);
    assert!(app.quality.is_outdated());
    assert_eq!(values(&app).summary, before, "the old ones stay");
    wait_for_values(&ctx, &mut app, frame + 4);
    assert!(values(&app).summary.max_non_orthogonality > 5.0);
}

#[test]
fn a_large_mesh_is_worked_out_only_when_asked_for() {
    let ctx = egui::Context::default();
    let mut app = app_with(&ctx, "quality_large", &box_of(200));
    app.handle_action(InputAction::MeshQuality, &ctx);
    let frame = wait_for_values(&ctx, &mut app, 10);
    assert_eq!(
        app.quality.outcome,
        Some(QualityOutcome::TooManyCells(8_000_000))
    );
    let texts = drawn_texts(&ctx, &mut app);
    let (_, button) = (texts.iter())
        .find(|(text, _)| text == "Calculate")
        .unwrap_or_else(|| panic!("a button: {texts:?}"));
    click(&ctx, &mut app, frame, button.center());
    assert!(app.quality.is_outdated(), "it is worked out");
    // Closing the dialog stops the work.
    app.handle_action(InputAction::MeshQuality, &ctx);
    run_frame_with(&ctx, &mut app, frame + 4, Vec::new());
    assert!(!app.quality.is_outdated() && app.quality.outcome.is_none());
}

#[test]
fn a_mesh_beyond_the_memory_is_never_worked_out() {
    let ctx = egui::Context::default();
    let mut app = app_with(&ctx, "quality_too_large", &box_of(2000));
    app.handle_action(InputAction::MeshQuality, &ctx);
    wait_for_values(&ctx, &mut app, 10);
    let texts = drawn_texts(&ctx, &mut app);
    let has = |wanted: &str| texts.iter().any(|(text, _)| text.contains(wanted));
    assert!(has("too many to work out here") && !has("Calculate"));
}

#[test]
fn a_click_in_the_list_picks_the_block_and_the_marks_follow_their_box() {
    let ctx = egui::Context::default();
    let mut app = app_with(&ctx, "quality_list", FOLDED);
    app.handle_action(InputAction::MeshQuality, &ctx);
    let frame = wait_for_values(&ctx, &mut app, 10);
    let worst = values(&app).worst[0];
    assert!(
        values(&app)
            .worst
            .iter()
            .any(|c| c.measure == Measure::Volume)
    );
    assert_eq!(app.marked_cells().len(), values(&app).worst.len());
    let texts = drawn_texts(&ctx, &mut app);
    for measure in ["non-orthogonality", "skewness", "volume"] {
        let is_listed = |text: &str| text.starts_with("Block") && text.contains(measure);
        assert!(texts.iter().any(|(text, _)| is_listed(text)), "{measure}");
    }
    let row = |texts: Vec<(String, egui::Rect)>| {
        let start = format!("Block {}, cell ", worst.block);
        let found = texts.into_iter().find(|(text, _)| text.starts_with(&start));
        found.expect("a row for the worst cell").1.center()
    };
    let at = row(drawn_texts(&ctx, &mut app));
    click(&ctx, &mut app, frame, at);
    let model = &app.document().unwrap().model;
    let corners = model.block(worst.block).unwrap().vertices;
    let key = crate::selection::element_key(&corners);
    assert!((app.pick.selection.explicit(ElementKind::Block)).contains(&key));
    app.quality.shows_marks = false;
    assert!(app.marked_cells().is_empty());
}

#[test]
fn odd_numbers_end_the_work_once() {
    let ctx = egui::Context::default();
    for (name, number) in [("nan", "nan"), ("huge", "1e300"), ("tiny", "1e-320")] {
        let text = box_of(3).replacen("(1 1 1) (0 1 1)", &format!("({number} 1 1) (0 1 1)"), 1);
        assert!(text.contains(number));
        let mut app = app_with(&ctx, &format!("quality_{name}"), &text);
        app.handle_action(InputAction::MeshQuality, &ctx);
        let frame = wait_for_values(&ctx, &mut app, 10);
        run_frames_from(&ctx, &mut app, frame, 10);
        assert!(!app.quality.is_outdated(), "{name}: not over and over");
    }
}

#[test]
fn another_dictionary_starts_from_nothing() {
    let ctx = egui::Context::default();
    let mut app = app_with(&ctx, "quality_first", &box_of(4));
    app.handle_action(InputAction::MeshQuality, &ctx);
    let frame = wait_for_values(&ctx, &mut app, 10);
    let other = scratch_folder("quality_second").join("blockMeshDict");
    std::fs::write(&other, box_of(5)).unwrap();
    assert!(app.open_path(&other));
    assert!(app.quality.outcome.is_none() && app.quality.is_window_open);
    wait_for_values(&ctx, &mut app, frame);
    assert_eq!(values(&app).summary.n_cells, 125);
    app.close_document();
    run_frame_with(&ctx, &mut app, frame + 5001, Vec::new());
    assert!(!app.quality.is_window_open && app.quality.outcome.is_none());
}
