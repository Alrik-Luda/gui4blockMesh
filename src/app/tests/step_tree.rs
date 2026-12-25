//! The step tree: recording what the create tools do, suppressing, hiding, editing and
//! undoing steps, and the tools that are off while it is built up.

use super::*;
use crate::app::step_tree::{Typed, row_id};
use crate::editing::steps::{Origin, StepAction, StepCells, StepCorner, StepOutcome};
use mesh_model::VertexId;

/// The app with the step tree on and an empty dictionary open.
pub(super) fn app_with_tree(ctx: &egui::Context, name: &str) -> ViewportApp {
    let folder = scratch_folder(name);
    let path = folder.join("blockMeshDict");
    std::fs::write(
        &path,
        "FoamFile { format ascii; class dictionary; object blockMeshDict; }\n\
         vertices (); edges (); blocks (); boundary ();\n",
    )
    .unwrap();
    let mut app = ViewportApp::default().with_step_tree();
    assert!(app.open_path(&path), "{:?}", app.notice_text());
    super::variables::set_variables(&mut app, &[("L", "2"), ("n", "7")]);
    run_frames(ctx, &mut app, 2);
    app
}

/// Creates a vertex at `at` as a step; its point.
pub(super) fn vertex(app: &mut ViewportApp, at: DVec3) -> VertexId {
    let corner = app
        .step_corner(crate::editing::create::Corner::New(at))
        .unwrap();
    let id = corner.point;
    app.take_step(StepAction::Vertex { corner });
    id
}

/// Creates the edge between `a` and `b` as a step.
pub(super) fn edge(app: &mut ViewportApp, a: VertexId, b: VertexId) {
    app.take_step(StepAction::Edge {
        corners: [a, b].map(StepCorner::picked),
    });
}

/// A square drawn as four vertices and four edges, closed automatically: nine steps.
pub(super) fn draw_square(app: &mut ViewportApp) -> [VertexId; 4] {
    app.project_overrides.closes_automatically = Some(true);
    let ids =
        [DVec3::ZERO, DVec3::X, DVec3::new(1.0, 1.0, 0.0), DVec3::Y].map(|at| vertex(app, at));
    for i in 0..4 {
        edge(app, ids[i], ids[(i + 1) % 4]);
    }
    ids
}

/// The active steps, by place.
pub(super) fn active(app: &ViewportApp) -> Vec<usize> {
    (app.history.steps().steps().iter().enumerate())
        .filter(|(_, step)| step.outcome == StepOutcome::Active)
        .map(|(index, _)| index)
        .collect()
}

/// Every step carried out again gives the model as it is.
pub(super) fn assert_steps_give_the_model(app: &ViewportApp) {
    let model = &app.document().unwrap().model;
    let (tree, made) = app.history.steps().redone(model);
    let elements = |m: &mesh_model::BlockMeshModel| {
        format!(
            "{:?}\n{:?}\n{:?}\n{:?}\n{:?}",
            m.iter_vertices().collect::<Vec<_>>(),
            m.iter_lines().collect::<Vec<_>>(),
            m.iter_faces().collect::<Vec<_>>(),
            m.iter_blocks().collect::<Vec<_>>(),
            m.settings()
        )
    };
    assert_eq!(elements(model), elements(&made));
    assert_eq!(tree.steps(), app.history.steps().steps());
}

#[test]
fn a_square_is_nine_steps_and_suppressing_takes_only_what_is_missing() {
    let ctx = egui::Context::default();
    let mut app = app_with_tree(&ctx, "square_steps");
    draw_square(&mut app);
    assert_eq!(app.history.steps().steps().len(), 9);
    assert_eq!(element_counts(&app), (4, 4, 1));
    assert!(app.history.steps().steps()[8].is_automatic);
    let origins = app.history.steps().origins();
    assert!(origins[0].is_empty(), "a vertex starts a branch");
    assert_eq!(
        origins[4].iter().copied().collect::<Vec<_>>(),
        [Origin::Step(0), Origin::Step(1)]
    );
    assert_eq!(
        origins[8].iter().copied().collect::<Vec<_>>(),
        [4, 5, 6, 7].map(Origin::Step),
        "the face hangs on the edges"
    );
    assert_steps_give_the_model(&app);

    let whole = app.document().unwrap().model.clone();
    app.suppress_step(0, true);
    assert_eq!(active(&app), [1, 2, 3, 5, 6], "two edges and the face go");
    assert_eq!(element_counts(&app), (3, 2, 0));
    assert!(app.notice_text().unwrap().contains("3 steps"));
    assert_steps_give_the_model(&app);
    app.suppress_step(0, false);
    assert_eq!(active(&app).len(), 9);
    let ids = |m: &mesh_model::BlockMeshModel| {
        (
            m.iter_lines().map(|(id, _)| id).collect::<Vec<_>>(),
            m.iter_faces().map(|(id, _)| id).collect::<Vec<_>>(),
        )
    };
    assert_eq!(
        ids(&app.document().unwrap().model),
        ids(&whole),
        "everything is itself again"
    );

    app.suppress_step(8, true);
    app.suppress_step(4, true);
    app.suppress_step(4, false);
    assert_eq!(
        element_counts(&app),
        (4, 4, 0),
        "the preference stays quiet"
    );
}

#[test]
fn undo_takes_back_suppressing_and_editing_and_the_steps_with_the_model() {
    let ctx = egui::Context::default();
    let mut app = app_with_tree(&ctx, "undo_steps");
    draw_square(&mut app);
    app.suppress_step(4, true);
    assert_eq!(active(&app).len(), 7);
    tap_and_wait(&ctx, &mut app, 20, egui::Key::Z, egui::Modifiers::COMMAND);
    assert_eq!(active(&app).len(), 9);
    assert_eq!(element_counts(&app), (4, 4, 1));
    tap_and_wait(&ctx, &mut app, 30, egui::Key::Z, egui::Modifiers::COMMAND);
    assert_eq!(
        app.history.steps().steps().len(),
        7,
        "the last edge and the face it closed go together"
    );
    assert_eq!(element_counts(&app), (4, 3, 0));
    assert_steps_give_the_model(&app);
    tap_and_wait(&ctx, &mut app, 40, egui::Key::Y, egui::Modifiers::COMMAND);
    assert_eq!(app.history.steps().steps().len(), 9);
    assert_steps_give_the_model(&app);
}

/// Types `text` into the coordinate `axis` of corner `corner` of step `index`.
pub(super) fn type_coordinate(
    app: &mut ViewportApp,
    index: usize,
    corner: usize,
    axis: usize,
    text: &str,
) {
    let input = crate::ui::number_field::read(
        &app.field_variables(),
        text,
        crate::ui::number_field::FieldUnit::Length,
    )
    .unwrap();
    app.take_typed(index, Typed::Coordinate(corner, axis, input));
}

#[test]
fn a_new_value_carries_the_later_steps_along_and_an_impossible_one_is_refused() {
    let ctx = egui::Context::default();
    let mut app = app_with_tree(&ctx, "edit_steps");
    let ids = draw_square(&mut app);
    type_coordinate(&mut app, 2, 0, 0, "$L * 2");
    assert_eq!(position_of(&app, ids[2]), DVec3::new(4.0, 1.0, 0.0));
    assert_eq!(active(&app).len(), 9);
    assert_steps_give_the_model(&app);
    let model = &app.document().unwrap().model;
    let bound = &model.settings().point_expressions[&ids[2]];
    assert_eq!(bound[0].as_ref().unwrap().expression, "L * 2");

    type_coordinate(&mut app, 2, 0, 0, "3");
    let model = &app.document().unwrap().model;
    assert_eq!(position_of(&app, ids[2]).x, 3.0);
    assert!(model.settings().point_expressions.is_empty());

    // All four on a line: the edges stay, the face cannot be.
    type_coordinate(&mut app, 2, 0, 1, "0");
    type_coordinate(&mut app, 3, 0, 1, "0");
    assert_eq!(active(&app), (0..8).collect::<Vec<_>>());
    assert!(app.notice_text().unwrap().contains("1 later step"));
    type_coordinate(&mut app, 3, 0, 1, "1");
    assert_eq!(active(&app).len(), 9, "and it comes back by itself");

    // A face step of its own refuses what makes no face.
    app.project_overrides.closes_automatically = Some(false);
    let corners = [
        DVec3::new(0.0, 0.0, 5.0),
        DVec3::new(1.0, 0.0, 5.0),
        DVec3::new(0.0, 1.0, 5.0),
    ]
    .map(crate::editing::create::Corner::New);
    let corners = app.step_corners(corners).unwrap().to_vec();
    app.take_step(StepAction::Face {
        corners,
        edges: Vec::new(),
    });
    let before = app.document().unwrap().model.clone();
    type_coordinate(&mut app, 9, 2, 1, "0");
    assert_eq!(app.document().unwrap().model, before);
    assert!(app.notice_text().unwrap().contains("not changed"));
}

#[test]
fn cells_go_on_through_the_blocks_beside_whichever_step_they_are_typed_in() {
    let ctx = egui::Context::default();
    let mut app = app_with_tree(&ctx, "cell_steps");
    let block = |app: &mut ViewportApp, corners: [StepCorner; 8]| {
        app.take_step(StepAction::Block {
            corners: Box::new(corners),
            faces: Vec::new(),
            cells: StepCells {
                fallback: 10,
                typed: None,
                links: Default::default(),
            },
        });
    };
    let at = |x: f64, y: f64, z: f64| crate::editing::create::Corner::New(DVec3::new(x, y, z));
    let first = app
        .step_corners([
            at(0.0, 0.0, 0.0),
            at(1.0, 0.0, 0.0),
            at(1.0, 1.0, 0.0),
            at(0.0, 1.0, 0.0),
            at(0.0, 0.0, 1.0),
            at(1.0, 0.0, 1.0),
            at(1.0, 1.0, 1.0),
            at(0.0, 1.0, 1.0),
        ])
        .unwrap();
    let ids = first.each_ref().map(|c| c.point);
    block(&mut app, first);
    let far = app
        .step_corners([
            at(2.0, 0.0, 0.0),
            at(2.0, 1.0, 0.0),
            at(2.0, 0.0, 1.0),
            at(2.0, 1.0, 1.0),
        ])
        .unwrap();
    let near = |i: usize| StepCorner::picked(ids[i]);
    let [a, b, c, d] = far;
    block(&mut app, [near(1), a, b, near(2), near(5), c, d, near(6)]);
    assert_eq!(app.document().unwrap().model.iter_blocks().count(), 2);
    assert_steps_give_the_model(&app);

    let type_cells = |app: &mut ViewportApp, index: usize, direction: usize, text: &str| {
        let input = crate::ui::number_field::read(
            &app.field_variables(),
            text,
            crate::ui::number_field::FieldUnit::Plain,
        )
        .unwrap();
        app.take_typed(index, Typed::Cells(direction, input));
    };
    let cells = |app: &ViewportApp| -> Vec<[u32; 3]> {
        (app.document().unwrap().model.iter_blocks())
            .map(|(_, b)| b.cells)
            .collect()
    };
    type_cells(&mut app, 1, 1, "4");
    assert_eq!(cells(&app), [[10, 4, 10], [10, 4, 10]]);
    type_cells(&mut app, 0, 1, "n");
    assert_eq!(
        cells(&app),
        [[10, 7, 10], [10, 7, 10]],
        "the earlier step wins too"
    );
    type_cells(&mut app, 1, 0, "3");
    assert_eq!(cells(&app), [[10, 7, 10], [3, 7, 10]]);
    assert_steps_give_the_model(&app);

    app.suppress_step(0, true);
    assert_eq!(
        app.document().unwrap().model.iter_blocks().count(),
        0,
        "the second block stands on points of the first"
    );
    app.suppress_step(0, false);
    assert_eq!(cells(&app), [[10, 7, 10], [3, 7, 10]]);
}

#[test]
fn hidden_steps_stay_in_the_mesh_but_are_neither_drawn_nor_picked() {
    let ctx = egui::Context::default();
    let mut app = app_with_tree(&ctx, "hide_steps");
    draw_square(&mut app);
    app.open_step(8);
    assert_eq!(app.selection.explicit(ElementKind::Face).len(), 1);
    app.hide_step(8, true);
    assert!(app.scene.elements_of(ElementKind::Face).is_empty());
    assert_eq!(app.scene.elements_of(ElementKind::Line).len(), 4);
    assert!(app.selection.is_empty(), "what is hidden is not picked");
    assert_eq!(element_counts(&app).2, 1, "it is in the mesh");
    app.suppress_step(0, true);
    app.suppress_step(0, false);
    assert!(
        app.scene.elements_of(ElementKind::Face).is_empty(),
        "still hidden"
    );
    app.hide_step(8, false);
    assert_eq!(app.scene.elements_of(ElementKind::Face).len(), 1);
}

#[test]
fn a_click_opens_the_step_and_an_edit_that_is_no_step_is_refused() {
    let ctx = egui::Context::default();
    let mut app = app_with_tree(&ctx, "click_step");
    let ids = draw_square(&mut app);
    run_frames_from(&ctx, &mut app, 10, 2);
    app.step_tree.open = None;
    app.selection.clear();
    let row = ctx.read_response(row_id(1)).unwrap().rect;
    let at = egui::pos2(row.left() + 24.0, row.center().y);
    let button = |button, pressed| egui::Event::PointerButton {
        pos: at,
        button,
        pressed,
        modifiers: egui::Modifiers::NONE,
    };
    let left = egui::PointerButton::Primary;
    run_frame_with(&ctx, &mut app, 14, vec![egui::Event::PointerMoved(at)]);
    run_frame_with(&ctx, &mut app, 15, vec![button(left, true)]);
    run_frame_with(&ctx, &mut app, 16, vec![button(left, false)]);
    assert!(app.is_dialog_open(side_panel::DockedDialog::Step));
    assert_eq!(
        app.selection.explicit(ElementKind::Point).iter().next(),
        Some(&vec![ids[1]])
    );
    run_frames_from(&ctx, &mut app, 20, 2);

    assert!(app.is_action_enabled(InputAction::Variables));
    assert!(app.is_action_enabled(InputAction::ShowRelations));
    assert_eq!(app.mouse_tool, MouseTool::Select);
    assert!(app.is_action_enabled(InputAction::CreateFace));
    let before = app.document().unwrap().model.clone();
    let commands = crate::editing::commands_to_move(&before, app.selection.points(), DVec3::X);
    app.apply_edit(crate::editing::test_step("Merge"), commands);
    assert_eq!(app.document().unwrap().model, before, "no way around");
    assert!(app.notice_text().unwrap().contains("cannot be a step"));
}

#[test]
fn an_opened_file_is_where_steps_on_its_elements_come_from() {
    let ctx = egui::Context::default();
    let mut app = app_with_open_fixture(&ctx);
    app.has_step_tree = true;
    let key = app.scene.elements_of(ElementKind::Point)[0].clone();
    let new = vertex(&mut app, DVec3::splat(9.0));
    edge(&mut app, key[0], new);
    let tree = app.history.steps();
    assert!(tree.has_opened_elements());
    assert_eq!(
        tree.origins()[1].iter().copied().collect::<Vec<_>>(),
        [Origin::OpenedFile, Origin::Step(0)]
    );
    assert_steps_give_the_model(&app);
    run_frames_from(&ctx, &mut app, 10, 3);
}

/// How long all steps take again on a large mesh. Run it with `--release --ignored`.
#[test]
#[ignore = "a measurement"]
fn measure_doing_many_steps_again() {
    let ctx = egui::Context::default();
    for n in [100, 300, 1000] {
        let mut app = app_with_tree(&ctx, "many_steps");
        let mut model = app.document().unwrap().model.clone();
        let mut steps = Vec::new();
        for i in 0..n {
            let corner = |x: f64, y: f64, z: f64, model: &mut mesh_model::BlockMeshModel| {
                let id = model.allocate_vertex_id();
                StepCorner::new(id, DVec3::new(2.0 * f64::from(i) + x, y, z))
            };
            let mut at = |x, y, z| corner(x, y, z, &mut model);
            let corners = [
                at(0.0, 0.0, 0.0),
                at(1.0, 0.0, 0.0),
                at(1.0, 1.0, 0.0),
                at(0.0, 1.0, 0.0),
                at(0.0, 0.0, 1.0),
                at(1.0, 0.0, 1.0),
                at(1.0, 1.0, 1.0),
                at(0.0, 1.0, 1.0),
            ];
            steps.push(crate::editing::steps::Step::new(StepAction::Block {
                corners: Box::new(corners),
                faces: Vec::new(),
                cells: StepCells {
                    fallback: 10,
                    typed: None,
                    links: Default::default(),
                },
            }));
        }
        let tree = app.history.steps().with_new(&model, steps);
        let start = std::time::Instant::now();
        let (_, made) = tree.redone(&model);
        eprintln!("{n} blocks: {:?}", start.elapsed());
        assert_eq!(made.iter_blocks().count(), n as usize);
        app.selection.clear();
    }
}

/// The block of the tests, standing on a square drawn step by step: ten steps.
pub(super) fn draw_box(app: &mut ViewportApp) -> [VertexId; 4] {
    let ids = draw_square(app);
    let top = [(0.0, 0.0), (1.0, 0.0), (1.0, 1.0), (0.0, 1.0)]
        .map(|(x, y)| crate::editing::create::Corner::New(DVec3::new(x, y, 1.0)));
    let top = app.step_corners(top).unwrap();
    let corners = std::array::from_fn(|i| match i.checked_sub(4) {
        None => StepCorner::picked(ids[i]),
        Some(i) => top[i].clone(),
    });
    app.take_step(StepAction::Block {
        corners: Box::new(corners),
        faces: Vec::new(),
        cells: StepCells {
            fallback: 10,
            typed: None,
            links: Default::default(),
        },
    });
    ids
}

/// Types `text` as the cells of step `index` in `direction`.
fn type_cells(app: &mut ViewportApp, index: usize, direction: usize, text: &str) {
    let input = crate::ui::number_field::read(
        &app.field_variables(),
        text,
        crate::ui::number_field::FieldUnit::Plain,
    )
    .unwrap();
    app.take_typed(index, Typed::Cells(direction, input));
}

/// The dictionary `app` would write now.
pub(super) fn exported(app: &mut ViewportApp) -> String {
    app.begin_export(None);
    let preview = app.export_preview.take();
    preview.expect("it can be exported").text
}

/// `text` as a file, opened in a new app with the step tree on.
pub(super) fn reopened(ctx: &egui::Context, name: &str, text: &str) -> ViewportApp {
    let path = scratch_folder(name).join("blockMeshDict");
    std::fs::write(&path, text).unwrap();
    let mut app = ViewportApp::default().with_step_tree();
    assert!(app.open_path(&path), "{:?}", app.notice_text());
    run_frames(ctx, &mut app, 2);
    app
}

/// True if a report of the opened file contains `text`.
pub(super) fn says(app: &ViewportApp, text: &str) -> bool {
    app.reports()
        .iter()
        .any(|r| r.message.resolve().contains(text))
}

#[test]
fn the_steps_travel_with_the_file_and_come_back_as_they_were() {
    let ctx = egui::Context::default();
    let mut app = app_with_tree(&ctx, "steps_in_file");
    draw_box(&mut app);
    type_coordinate(&mut app, 9, 4, 2, "L * (1 + 1)");
    type_cells(&mut app, 9, 0, "n");
    app.suppress_step(4, true);
    let text = exported(&mut app);
    assert!(text.lines().all(|line| line.len() < 160));

    let mut back = reopened(&ctx, "steps_back", &text);
    assert!(says(&back, "10 steps read"));
    assert_eq!(active(&back), active(&app));
    let steps = back.history.steps().steps();
    assert!(steps[4].is_suppressed && steps[8].is_automatic);
    assert_eq!(
        back.history.steps().origins(),
        app.history.steps().origins()
    );
    assert_steps_give_the_model(&back);
    assert_eq!(
        exported(&mut back),
        text,
        "written again, it is the same file"
    );
    assert!(!back.is_modified());

    back.suppress_step(4, false);
    assert_eq!(
        active(&back).len(),
        10,
        "what was off comes back in the new run"
    );
    type_coordinate(&mut back, 0, 0, 0, "-1");
    assert_eq!(active(&back).len(), 10);
    assert_steps_give_the_model(&back);
}

#[test]
fn a_clean_export_has_no_comment_of_the_program_and_numbers_only_no_expression() {
    let ctx = egui::Context::default();
    let mut app = app_with_tree(&ctx, "clean_export");
    draw_box(&mut app);
    type_coordinate(&mut app, 9, 4, 2, "L");
    app.exports_without_comments = Some(true);
    let text = exported(&mut app);
    assert!(!text.contains("gui4blockMesh"), "{text}");
    let back = reopened(&ctx, "clean_back", &text);
    let steps = back.history.steps();
    assert_eq!(steps.n_opened(), steps.steps().len());

    app.exports_without_comments = None;
    app.evaluates_expressions = Some(true);
    let text = exported(&mut app);
    assert!(!text.contains('L') || !text.contains("=L"), "{text}");
    let back = reopened(&ctx, "numbers_back", &text);
    assert!(says(&back, "10 steps read"));
    assert_eq!(active(&back).len(), 10);
}

#[test]
fn every_fixture_keeps_its_own_mesh_under_the_steps() {
    let ctx = egui::Context::default();
    let mut n_checked = 0;
    let folder = Path::new(FIXTURES).join("tutorials");
    let mut paths: Vec<PathBuf> = (std::fs::read_dir(&folder).unwrap())
        .map(|entry| entry.unwrap().path())
        .collect();
    paths.sort();
    for path in paths {
        let Ok(text) = std::fs::read_to_string(&path) else {
            continue;
        };
        let name = path.file_name().unwrap().to_string_lossy().into_owned();
        let file = scratch_folder(&format!("under_{name}")).join("blockMeshDict");
        std::fs::write(&file, text).unwrap();
        let mut app = ViewportApp::default().with_step_tree();
        if !app.open_path(&file) || app.document().unwrap().model.iter_blocks().count() == 0 {
            continue;
        }
        let n_opened = app.history.steps().n_opened();
        assert!(n_opened > 0, "{name}");
        let first = app.scene.elements_of(ElementKind::Point)[0][0];
        let new = vertex(&mut app, DVec3::splat(3.0));
        edge(&mut app, first, new);
        let drawn_from = first;
        // One face of its mesh that can grow.
        let outer = (app.scene.elements_of(ElementKind::Face).into_iter()).find(|key| {
            app.select_explicitly(ElementKind::Face, std::slice::from_ref(key));
            let n = app.history.steps().steps().len();
            app.extrude_faces();
            app.history.steps().steps().len() > n
        });
        assert!(outer.is_some(), "{name}: {:?}", app.notice_text());
        // What grew is moved, turned and scaled; then a block of the file goes.
        super::step_moves::type_in_tool(&mut app, MouseTool::Move, 1, "0.25");
        super::step_moves::type_in_tool(&mut app, MouseTool::Rotate, 2, "5");
        super::step_moves::type_in_tool(&mut app, MouseTool::Scale, 0, "1.5");
        assert_eq!(app.history.steps().steps().len() - n_opened, 6, "{name}");
        // A block of it copied far away, one of its edges cut, and a face turned about an axis.
        let first = app.scene.elements_of(ElementKind::Block)[0].clone();
        app.select_explicitly(ElementKind::Block, std::slice::from_ref(&first));
        app.open_replicate_window(crate::app::replicate_window::ReplicateMode::Linear);
        let window = app.replicate_window.as_mut().unwrap();
        (window.is_one_instance, window.spacing) = (false, 1e3);
        app.apply_replicate_window();
        assert_eq!(
            app.history.steps().steps().len() - n_opened,
            7,
            "{name}: {:?}",
            app.notice_text()
        );
        let copy = app
            .selection
            .explicit(ElementKind::Block)
            .iter()
            .next()
            .unwrap()
            .clone();
        let model = &app.document().unwrap().model;
        let block = model
            .block(model.find_block_by_corners(&copy).unwrap())
            .unwrap();
        let (a, b) = (block.vertices[0], block.vertices[1]);
        app.cut_edge(a, b, 0.4);
        assert_eq!(
            app.history.steps().steps().len() - n_opened,
            8,
            "{name}: {:?}",
            app.notice_text()
        );
        // What is left of the copy gets a curve, other cells, a graded edge and a length.
        let (index, block) = {
            let model = &app.document().unwrap().model;
            let (index, block) = model.iter_blocks().last().unwrap();
            (index, block.clone())
        };
        let (a, b) = (block.vertices[4], block.vertices[5]);
        app.select_explicitly(ElementKind::Line, &[crate::selection::element_key(&[a, b])]);
        let curve = crate::input::shortcuts::EdgeShapeChoice::BSpline;
        app.handle_action(InputAction::SetEdgeShape(curve), &ctx);
        app.open_block_window_on(block.vertices);
        let window = app.block_window.as_mut().unwrap();
        window.counts[1] += 3;
        window.set_edge_grading(true);
        window.edge_gradings[5] = crate::app::block_window::DirectionGrading::Ratio(1.5);
        app.apply_block_window();
        let [length, ..] =
            crate::editing::element_info::block_lengths(&app.document().unwrap().model, index)
                .unwrap();
        let longer = crate::editing::steps::StepValue::number(length * 1.25);
        let edit = crate::app::element_section::Edit::BlockLength(index, 0, longer);
        app.apply_element_edit(edit);
        // Its last face gets a patch, the block a region and other corners, and a plane is
        // made on a face.
        let face = block.vertices[4..].to_vec();
        let target = crate::editing::patches::PatchTarget::New {
            name: "ofTheSteps".to_string(),
            patch_type: mesh_model::PatchType::Wall,
            groups: vec!["walls".to_string()],
        };
        app.assign_faces_to(std::slice::from_ref(&face), target);
        assert!(app.set_region_of(&[index], Some("copied")));
        app.select_explicitly(
            ElementKind::Block,
            &[crate::selection::element_key(&block.vertices)],
        );
        app.open_reorder_window();
        let window = app.reorder_window.as_mut().unwrap();
        (window.x1, window.x2) = ((window.x1 + 2) % 6, window.x1);
        app.apply_reorder(false);
        app.select_explicitly(ElementKind::Face, &[crate::selection::element_key(&face)]);
        app.open_reference_window();
        app.take_reference_window();
        // The edge drawn first gets a length, a corner a lock, another one an anchor.
        let [a, b] = [drawn_from, new];
        let length = |app: &ViewportApp| {
            let model = &app.document().unwrap().model;
            let at = |id| model.vertex(id).unwrap().world_position;
            at(a).distance(at(b))
        };
        let longer = length(&app) * 1.1;
        app.select_explicitly(ElementKind::Line, &[crate::selection::element_key(&[a, b])]);
        app.add_relation(mesh_model::RelationKind::FixedLength);
        app.set_relation_value(0, longer);
        assert!(
            (length(&app) / longer - 1.0).abs() < 1e-9,
            "{name}: {a} {b} {:?}",
            app.notice_text()
        );
        app.select_explicitly(ElementKind::Point, &[vec![block.vertices[0]]]);
        app.lock_picked_in_place();
        app.select_explicitly(ElementKind::Point, &[vec![block.vertices[6]]]);
        app.anchor_picked(true);
        app.select_explicitly(ElementKind::Block, &[first]);
        app.handle_action(InputAction::DeleteSelection, &ctx);
        assert_eq!(
            active(&app).len() - n_opened,
            19,
            "{name}: {:?}",
            app.notice_text()
        );
        assert_steps_give_the_model(&app);
        let text = exported(&mut app);
        let mut back = reopened(&ctx, &format!("back_{name}"), &text);
        assert!(
            says(&back, "19 steps read"),
            "{name}: {:?}",
            back.reports()
                .iter()
                .map(|r| r.message.resolve())
                .collect::<Vec<_>>()
        );
        assert_eq!(exported(&mut back), text, "{name}");
        back.suppress_step(n_opened, true);
        assert_eq!(
            element_counts(&back).0 + 1,
            element_counts(&app).0,
            "{name}"
        );
        n_checked += 1;
    }
    assert!(n_checked > 5, "{n_checked}");
}

#[test]
fn steps_follow_a_file_that_was_changed_outside() {
    let ctx = egui::Context::default();
    let mut app = app_with_tree(&ctx, "changed_outside");
    draw_box(&mut app);
    type_coordinate(&mut app, 9, 4, 2, "L");
    let text = exported(&mut app);
    let changed = |from: &str, to: &str| {
        assert!(text.contains(from), "{from}: {text}");
        text.replacen(from, to, 1)
    };

    // A point moved by hand: one step at the end, and the step that made it stays.
    let back = reopened(
        &ctx,
        "outside_moved",
        &changed("    (1 1 0)\n", "    (1.5 1 0)\n"),
    );
    assert!(says(&back, "1 point moved"), "{:?}", back.notice_text());
    assert_eq!(active(&back).len(), 11);
    assert!(matches!(
        back.history.steps().steps()[10].action,
        StepAction::Outside { .. }
    ));
    assert_steps_give_the_model(&back);
    let third = back
        .document()
        .unwrap()
        .model
        .iter_vertices()
        .nth(2)
        .unwrap();
    assert_eq!(third.1.world_position.x, 1.5);

    // A variable changed at the top: what uses it follows, no step is added.
    let back = reopened(&ctx, "outside_variable", &changed("\nL 2;\n", "\nL 3;\n"));
    assert!(says(&back, "other values"), "{:?}", back.notice_text());
    assert_eq!(active(&back).len(), 10);
    let fifth = back
        .document()
        .unwrap()
        .model
        .iter_vertices()
        .nth(4)
        .unwrap();
    assert_eq!(fifth.1.world_position.z, 3.0);

    // Other cells: they are the step's now.
    let back = reopened(&ctx, "outside_cells", &changed("(10 10 10)", "(10 5 10)"));
    assert_eq!(active(&back).len(), 10);
    let model = &back.document().unwrap().model;
    assert_eq!(model.iter_blocks().next().unwrap().1.cells, [10, 5, 10]);

    // A block added on the right, with four points of its own.
    let vertices = "    (0 1 1)\n";
    let with_points = changed(
        vertices,
        "    (0 1 1)\n    (2 0 0)\n    (2 1 0)\n    (2 0 1)\n    (2 1 1)\n",
    );
    let block = "    hex (0 1 2 3 4 5 6 7) (10 10 10) simpleGrading (1 1 1)\n";
    assert!(with_points.contains(block), "{with_points}");
    let with_block = with_points.replacen(
        block,
        &format!("{block}    hex (1 8 9 2 5 10 11 6) (3 10 10) simpleGrading (1 1 1)\n"),
        1,
    );
    let mut back = reopened(&ctx, "outside_block", &with_block);
    assert!(says(&back, "1 new step"), "{:?}", back.notice_text());
    assert_eq!(active(&back).len(), 11);
    assert_eq!(back.document().unwrap().model.iter_blocks().count(), 2);
    assert_steps_give_the_model(&back);

    // That block taken out again by hand: its step is suppressed, its points stay.
    let two = exported(&mut back);
    let without = two.replacen(
        "    hex (1 8 9 2 5 10 11 6) (3 10 10) simpleGrading (1 1 1)\n",
        "",
        1,
    );
    assert_ne!(two, without);
    let back = reopened(&ctx, "outside_gone", &without);
    assert!(says(&back, "1 step suppressed"), "{:?}", back.notice_text());
    let model = &back.document().unwrap().model;
    assert_eq!(model.iter_blocks().count(), 1);
    assert_eq!(model.iter_vertices().count(), 12);

    // What the steps cannot say yet: the file wins.
    let projected = changed(
        "\nvertices",
        "\ngeometry { ball { type sphere; centre (0 0 0); radius 5; } }\n\nvertices",
    )
    .replacen(
        "\nboundary",
        "\nfaces ( project (4 5 6 7) ball );\n\nboundary",
        1,
    );
    let back = reopened(&ctx, "outside_projected", &projected);
    assert!(says(&back, "cannot follow yet"), "{:?}", back.notice_text());
    let steps = back.history.steps();
    assert_eq!(
        steps.n_opened(),
        steps.steps().len(),
        "only what the file holds"
    );
    assert_eq!(back.document().unwrap().model.iter_blocks().count(), 1);

    // Lines nobody can read, and a newer version.
    let back = reopened(
        &ctx,
        "outside_broken",
        &changed("step edge 1.1", "step edge 1.9"),
    );
    assert!(says(&back, "cannot be read"));
    let back = reopened(&ctx, "outside_newer", &changed("steps 1 ", "steps 2 "));
    assert!(says(&back, "newer version"));
    assert_eq!(back.document().unwrap().model.iter_blocks().count(), 1);
}

#[test]
fn an_autosave_brings_the_steps_back() {
    let ctx = egui::Context::default();
    let mut app = app_with_tree(&ctx, "steps_autosaved");
    draw_square(&mut app);
    type_coordinate(&mut app, 1, 0, 0, "1/3");
    app.suppress_step(2, true);
    let model = app.document().unwrap().model.clone();
    let options = dialects::ExportOptions {
        keeps_loose_geometry: true,
        significant_digits: Some(17),
        ..Default::default()
    };
    let steps = crate::project::step_comments::write(app.history.steps(), &model, &options, "");
    let before = active(&app);
    app.restore(
        crate::project::session::Recovery {
            model,
            saved_unix_seconds: 0,
            is_dict_changed: false,
            steps,
        },
        "",
    );
    assert_eq!(active(&app), before);
    assert_eq!(app.history.steps().steps().len(), 9);
    app.suppress_step(2, false);
    assert_eq!(active(&app).len(), 9);
}

/// Extrudes the faces with these corners as a step.
pub(super) fn extrude(app: &mut ViewportApp, faces: &[Vec<VertexId>]) {
    let keys: Vec<Vec<VertexId>> = (faces.iter())
        .map(|face| crate::selection::element_key(face))
        .collect();
    app.select_explicitly(ElementKind::Face, &keys);
    app.extrude_faces();
}

/// Types `text` as the depth of the extrusion of step `index`.
pub(super) fn type_depth(app: &mut ViewportApp, index: usize, text: &str) {
    let unit = crate::ui::number_field::FieldUnit::Length;
    let input = crate::ui::number_field::read(&app.field_variables(), text, unit).unwrap();
    app.take_typed(index, Typed::Depth(input));
}

/// Types `text` as the cells along the extrusion of step `index`.
fn type_along(app: &mut ViewportApp, index: usize, text: &str) {
    let unit = crate::ui::number_field::FieldUnit::Plain;
    let input = crate::ui::number_field::read(&app.field_variables(), text, unit).unwrap();
    app.take_typed(index, Typed::Along(input));
}

/// The corners of the block step `index` makes, in order.
pub(super) fn corners_of(app: &ViewportApp, index: usize) -> Vec<VertexId> {
    let step = &app.history.steps().steps()[index];
    step.action.corners().iter().map(|c| c.point).collect()
}

/// The highest z of the mesh.
fn top(app: &ViewportApp) -> f64 {
    let model = &app.document().unwrap().model;
    (model.iter_vertices()).fold(0.0, |top, (_, v)| f64::max(top, v.world_position.z))
}

#[test]
fn an_extrusion_follows_its_face_its_depth_and_its_cells() {
    let ctx = egui::Context::default();
    let mut app = app_with_tree(&ctx, "extrude_step");
    draw_box(&mut app);
    let block = corners_of(&app, 9);
    extrude(&mut app, &[block[4..].to_vec()]);
    assert_eq!(active(&app).len(), 11);
    assert_eq!(app.history.steps().origins()[10].len(), 1);
    assert_eq!(app.step_tree.open, Some(10), "its dialog is open");
    assert_eq!(app.selection.explicit(ElementKind::Face).len(), 1);
    assert_steps_give_the_model(&app);

    type_depth(&mut app, 10, "L");
    assert_eq!(top(&app), 3.0);
    type_along(&mut app, 10, "n");
    let cells = |app: &ViewportApp| -> Vec<[u32; 3]> {
        (app.document().unwrap().model.iter_blocks())
            .map(|(_, b)| b.cells)
            .collect()
    };
    assert_eq!(cells(&app), [[10, 10, 10], [10, 10, 7]]);
    type_depth(&mut app, 10, "0");
    assert!(app.notice_text().unwrap().contains("above 0"));
    assert_eq!(top(&app), 3.0, "the old depth stays");

    // Built on the extrusion: a second one on its outer face, then the block below grows.
    let outer = app.history.steps().steps()[10].made.outer[0].clone();
    extrude(&mut app, std::slice::from_ref(&outer));
    type_depth(&mut app, 11, "1");
    assert_eq!(top(&app), 4.0);
    for corner in 4..8 {
        type_coordinate(&mut app, 9, corner, 2, "5");
    }
    assert_eq!(top(&app), 8.0, "both ride on the face they grow from");
    type_cells(&mut app, 9, 0, "4");
    assert_eq!(cells(&app), [[4, 10, 10], [4, 10, 7], [4, 10, 10]]);
    assert_steps_give_the_model(&app);

    let text = exported(&mut app);
    let mut back = reopened(&ctx, "extrude_back", &text);
    assert!(says(&back, "12 steps read"), "{:?}", back.notice_text());
    assert_eq!(exported(&mut back), text);
    back.suppress_step(10, true);
    assert_eq!(top(&back), 5.0, "the second extrusion goes with the first");
    back.suppress_step(10, false);
    assert_eq!(top(&back), 8.0);
    type_depth(&mut back, 10, "0.5");
    assert_eq!(top(&back), 6.5);
    assert_steps_give_the_model(&back);
}

#[test]
fn an_extrusion_goes_on_with_the_faces_that_are_left() {
    let ctx = egui::Context::default();
    let mut app = app_with_tree(&ctx, "extrude_targets");
    draw_box(&mut app);
    let b = corners_of(&app, 9);
    // A block on the right, switched off: the right face of the first is an outer one.
    let far = [
        (2.0, 0.0, 0.0),
        (2.0, 1.0, 0.0),
        (2.0, 0.0, 1.0),
        (2.0, 1.0, 1.0),
    ]
    .map(|(x, y, z)| crate::editing::create::Corner::New(DVec3::new(x, y, z)));
    let [p, q, r, s] = app.step_corners(far).unwrap();
    let near = |i: usize| StepCorner::picked(b[i]);
    app.take_step(StepAction::Block {
        corners: Box::new([near(1), p, q, near(2), near(5), r, s, near(6)]),
        faces: Vec::new(),
        cells: StepCells {
            fallback: 10,
            typed: None,
            links: Default::default(),
        },
    });
    app.suppress_step(10, true);
    let right = vec![b[1], b[2], b[6], b[5]];
    extrude(&mut app, &[b[4..].to_vec(), right]);
    type_depth(&mut app, 11, "1");
    let n_blocks = |app: &ViewportApp| app.document().unwrap().model.iter_blocks().count();
    assert_eq!(n_blocks(&app), 3, "the box and two extruded blocks");
    // A vertex joined to a copy of a corner that only the upper face has.
    let copy = app.history.steps().steps()[11].made.copies[&b[4]];
    let loose = vertex(&mut app, DVec3::new(0.0, 0.0, 9.0));
    edge(&mut app, copy, loose);

    app.suppress_step(10, false);
    let step = &app.history.steps().steps()[11];
    assert_eq!((step.n_left_out, step.made.outer.len()), (1, 1));
    assert_eq!(
        n_blocks(&app),
        3,
        "the box, the one beside it, one extruded"
    );
    assert_eq!(active(&app).len(), 14, "what stands on the copy stays");
    assert_steps_give_the_model(&app);
    run_frames_from(&ctx, &mut app, 30, 2);

    let text = exported(&mut app);
    let mut back = reopened(&ctx, "extrude_targets_back", &text);
    assert!(says(&back, "14 steps read"), "{:?}", back.notice_text());
    back.suppress_step(10, true);
    assert_eq!(n_blocks(&back), 3);
    assert_eq!(back.history.steps().steps()[11].n_left_out, 0);
    assert_eq!(active(&back).len(), 13);
}
