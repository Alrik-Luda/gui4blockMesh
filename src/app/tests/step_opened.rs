//! What an opened file holds as steps: the same file again, single elements switched off or
//! changed, and the file with them.

use super::step_tree::{assert_steps_give_the_model, exported, reopened, says, type_coordinate};
use super::*;
use crate::app::step_rows::TreeRow;
use crate::editing::step_opened::{OpenedKind, file_as_steps};
use crate::editing::steps::{StepOutcome, StepTree};

/// The dictionaries among the fixtures.
fn dictionaries() -> Vec<PathBuf> {
    let mut found = Vec::new();
    let mut folders = vec![PathBuf::from(FIXTURES)];
    while let Some(folder) = folders.pop() {
        for entry in std::fs::read_dir(folder).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                folders.push(path);
            } else {
                found.push(path);
            }
        }
    }
    found.sort();
    found
}

#[test]
fn every_fixture_becomes_steps_and_is_written_as_without_them() {
    let mut n_checked = 0;
    for path in dictionaries() {
        let Ok(opened) = crate::project::open_dictionary(&path) else {
            continue;
        };
        let model = &opened.document.model;
        if model.iter_vertices().next().is_none() {
            continue;
        }
        let name = path.display();
        let tree = file_as_steps(model);
        assert!(tree.is_some(), "{name}");
        let tree = tree.unwrap();
        assert_eq!(tree.n_opened(), tree.steps().len());
        let (again, made) = tree.redone(model);
        assert!(
            again.steps() == tree.steps(),
            "{name}: done again it is the same"
        );
        let options = dialects::ExportOptions::default();
        let target = Path::new("/tmp/blockMeshDict");
        let text = |model: &mesh_model::BlockMeshModel, steps: &StepTree| {
            let document = crate::project::OpenDictionary {
                model: model.clone(),
                ..opened.document.clone()
            };
            crate::project::prepare_export(&document, target, &options, steps)
                .map(|preview| preview.text)
                .ok()
        };
        let plain = text(model, &Default::default());
        assert_eq!(
            text(&made, &tree),
            plain,
            "{name}: no comments for what the file holds"
        );
        n_checked += 1;
    }
    assert!(n_checked > 10, "{n_checked}");
}

/// Two blocks beside each other, one side curved, with a patch, a relation and a lock.
const TWO_BLOCKS: &str = "FoamFile { format ascii; class dictionary; object blockMeshDict; }\n\
    vertices ((0 0 0) (1 0 0) (2 0 0) (0 1 0) (1 1 0) (2 1 0)\n\
              (0 0 1) (1 0 1) (2 0 1) (0 1 1) (1 1 1) (2 1 1));\n\
    blocks (hex (0 1 4 3 6 7 10 9) left (4 5 6) simpleGrading (2 1 1)\n\
            hex (1 2 5 4 7 8 11 10) (7 5 6) simpleGrading (1 3 1));\n\
    edges (arc 1 4 (1.2 0.5 0));\n\
    boundary (inlet { type patch; faces ((0 6 9 3)); }\n\
              outlet { type patch; faces ((2 5 11 8)); });\n\
    // gui4blockMesh relation along-x (0 1)\n\
    // gui4blockMesh relation along-y (0 1)\n\
    // gui4blockMesh lock point 3 x y z\n\
    // gui4blockMesh anchor 0\n";

fn blocks(app: &ViewportApp) -> usize {
    app.document().unwrap().model.iter_blocks().count()
}

/// The place of the first step of `kind`.
fn first(app: &ViewportApp, kind: OpenedKind) -> usize {
    (app.history.steps().steps().iter())
        .position(|step| step.opened_kind() == Some(kind))
        .unwrap()
}

#[test]
fn single_elements_of_an_opened_file_are_switched_off_and_changed() {
    let ctx = egui::Context::default();
    let mut app = reopened(&ctx, "opened_two", TWO_BLOCKS);
    let steps = app.history.steps();
    let n = steps.steps().len();
    assert_eq!((steps.n_opened(), n), (20, 20), "12, 2, 1, 2 and 3");
    assert!(app.document().unwrap().model.settings().relations.len() == 2);
    let untouched = exported(&mut app);
    assert!(!untouched.contains("steps"), "{untouched}");

    // One block off: its neighbour keeps the side they share and the curve on it.
    let block = first(&app, OpenedKind::Blocks);
    app.suppress_step(block, true);
    assert_eq!(blocks(&app), 1);
    let notice = app.notice_text().unwrap();
    assert!(notice.contains("step 0 of the opened file"), "{notice}");
    let shape = first(&app, OpenedKind::Shapes);
    let steps = app.history.steps().steps();
    assert_eq!(steps[shape].outcome, StepOutcome::Active);
    let patch = first(&app, OpenedKind::Patches);
    assert!(matches!(steps[patch].outcome, StepOutcome::Missing(_)));
    assert_eq!(steps[patch + 1].outcome, StepOutcome::Active);
    assert_steps_give_the_model(&app);

    // It is off in the file too, and a change of a vertex goes into its step.
    type_coordinate(&mut app, 2, 0, 0, "2.5");
    let text = exported(&mut app);
    assert!(text.contains("opened-off 12"), "{text}");
    let mut back = reopened(&ctx, "opened_two_back", &text);
    assert!(says(&back, "steps read"), "{:?}", back.notice_text());
    assert_eq!(exported(&mut back), text);
    assert_eq!(blocks(&back), 1);
    back.suppress_step(block, false);
    assert_eq!(blocks(&back), 2);
    let model = &back.document().unwrap().model;
    assert_eq!(
        model.iter_vertices().nth(2).unwrap().1.world_position.x,
        2.5
    );
    assert_eq!(
        model.iter_blocks().next().unwrap().1.zone.as_deref(),
        Some("left")
    );
    // Everything is on again: the file needs no steps.
    assert!(!exported(&mut back).contains("steps"));

    // A later edit is a step of the user, also of the kind the file has.
    back.assign_faces_to(
        &[back.scene.elements_of(ElementKind::Face)[0].clone()],
        crate::editing::patches::PatchTarget::Existing("outlet".to_string()),
    );
    assert_eq!(back.history.steps().steps().len(), n + 1);
    assert_eq!(back.step_title(n).split_whitespace().next(), Some("1"));
}

#[test]
fn the_rows_of_an_opened_file_are_folded_away_by_kind() {
    let ctx = egui::Context::default();
    let mut app = reopened(&ctx, "opened_rows", TWO_BLOCKS);
    let id = app
        .document()
        .unwrap()
        .model
        .iter_vertices()
        .next()
        .unwrap()
        .0;
    app.select_explicitly(ElementKind::Point, &[vec![id]]);
    app.anchor_picked(false);
    let rows = |app: &mut ViewportApp| {
        app.lay_out_steps();
        app.step_tree.laid_out.as_ref().unwrap().rows.clone()
    };
    let kinds = [
        OpenedKind::Vertices,
        OpenedKind::Blocks,
        OpenedKind::Shapes,
        OpenedKind::Patches,
        OpenedKind::Relations,
    ]
    .map(TreeRow::Kind);
    let mut expected = vec![TreeRow::File];
    expected.extend(kinds);
    expected.push(TreeRow::Step(20));
    assert_eq!(rows(&mut app), expected);
    app.step_tree.toggled.insert(kinds[1]);
    app.step_tree.laid_out = None;
    assert_eq!(rows(&mut app).len(), 9, "with its two blocks");
    run_frames_from(&ctx, &mut app, 10, 2);
    app.is_step_list = true;
    run_frames_from(&ctx, &mut app, 14, 2);
    app.step_tree.toggled.insert(TreeRow::File);
    app.step_tree.laid_out = None;
    assert_eq!(rows(&mut app), [TreeRow::File, TreeRow::Step(20)]);
    run_frames_from(&ctx, &mut app, 18, 2);
}

/// How long a large file takes to become steps, and to be done again. Run it with
/// `--release --ignored`.
#[test]
#[ignore = "a measurement"]
fn measure_opening_a_large_file() {
    let ctx = egui::Context::default();
    for n in [5_usize, 10, 15] {
        let mut text = String::from(
            "FoamFile { format ascii; class dictionary; object blockMeshDict; }\nvertices (\n",
        );
        let m = n + 1;
        for k in 0..m * m * m {
            text += &format!("({} {} {})\n", k % m, k / m % m, k / m / m);
        }
        text += ");\nblocks (\n";
        for k in 0..n * n * n {
            let at = |x: usize, y: usize, z: usize| {
                k % n + x + m * (k / n % n + y) + m * m * (k / n / n + z)
            };
            let corners = [
                at(0, 0, 0),
                at(1, 0, 0),
                at(1, 1, 0),
                at(0, 1, 0),
                at(0, 0, 1),
                at(1, 0, 1),
                at(1, 1, 1),
                at(0, 1, 1),
            ];
            let corners = corners.map(|c| c.to_string()).join(" ");
            text += &format!("hex ({corners}) (4 4 4) simpleGrading (1 1 1)\n");
        }
        text += ");\nedges ();\nboundary ();\n";
        let path = scratch_folder("opened_large").join("blockMeshDict");
        std::fs::write(&path, &text).unwrap();
        let time = |what: &str, run: &mut dyn FnMut()| {
            let start = std::time::Instant::now();
            run();
            eprintln!("{} blocks, {what}: {:?}", n * n * n, start.elapsed());
        };
        let mut plain = ViewportApp::default();
        time("opened without steps", &mut || {
            assert!(plain.open_path(&path))
        });
        time("written without steps", &mut || {
            exported(&mut plain);
        });
        let mut app = ViewportApp::default().with_step_tree();
        time("opened", &mut || assert!(app.open_path(&path)));
        run_frames(&ctx, &mut app, 2);
        let block = first(&app, OpenedKind::Blocks);
        time("a block off", &mut || app.suppress_step(block, true));
        let new = super::step_tree::vertex(&mut app, DVec3::splat(-1.0));
        time("a move", &mut || {
            app.select_explicitly(ElementKind::Point, &[vec![new]]);
            app.move_selection_by(
                DVec3::X * 0.1,
                crate::app::transform::Placement::Dragged,
                app.relation_policy(),
            );
        });
        time("laid out", &mut || {
            app.step_tree.laid_out = None;
            app.lay_out_steps();
        });
        app.step_tree
            .toggled
            .insert(TreeRow::Kind(OpenedKind::Blocks));
        app.step_tree
            .toggled
            .insert(TreeRow::Kind(OpenedKind::Vertices));
        time("laid out unfolded", &mut || {
            app.step_tree.laid_out = None;
            app.lay_out_steps();
        });
        time("a frame", &mut || run_frames_from(&ctx, &mut app, 10, 1));
        time("written", &mut || {
            exported(&mut app);
        });
    }
}
