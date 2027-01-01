//! Frame time while zooming in, with and without a selection: run on demand with
//! `cargo test --release -p gui4blockmesh --lib zoom_frame_times -- --ignored --nocapture`.

use crate::input::shortcuts::InputAction;
use crate::selection::ElementKind;
use std::time::Instant;

use super::*;
use crate::app::transform::Placement;

/// One frame, timed: the app's own work (`show`) and egui's tessellation, in milliseconds,
/// and the number of triangle vertices made.
fn timed_frame(ctx: &egui::Context, app: &mut ViewportApp, frame: usize) -> (f64, f64, usize) {
    let input = egui::RawInput {
        screen_rect: Some(egui::Rect::from_min_size(
            egui::Pos2::ZERO,
            egui::vec2(1280.0, 720.0),
        )),
        time: Some(frame as f64 * 0.05),
        events: vec![egui::Event::PointerMoved(egui::pos2(400.0, 400.0))],
        ..Default::default()
    };
    let passes_before = ctx.cumulative_pass_nr();
    let start = Instant::now();
    let mut output = ctx.run_ui(input, |ui| app.show(ui));
    let passes = ctx.cumulative_pass_nr() - passes_before;
    if passes > 1 {
        println!(
            "PASSES {passes}: {:?}",
            ctx.output(|o| o.request_discard_reasons.clone())
        );
    }
    let shown = start.elapsed().as_secs_f64() * 1e3;
    output.textures_delta.clear();
    let start = Instant::now();
    let meshes = ctx.tessellate(output.shapes, output.pixels_per_point);
    let tessellated = start.elapsed().as_secs_f64() * 1e3;
    let vertices = meshes
        .iter()
        .map(|m| match &m.primitive {
            egui::epaint::Primitive::Mesh(mesh) => mesh.vertices.len(),
            egui::epaint::Primitive::Callback(_) => 0,
        })
        .sum();
    (shown, tessellated, vertices)
}

#[test]
#[ignore = "a measurement, not a check"]
fn zoom_frame_times() {
    for (fixture, picks_all) in [
        ("tutorials/impeller.blockMeshDict", false),
        ("tutorials/impeller.blockMeshDict", true),
        ("tutorials/rotatingCube.blockMeshDict", false),
        ("tutorials/rotatingCube.blockMeshDict", true),
    ] {
        let ctx = egui::Context::default();
        let mut app = ViewportApp::default();
        assert!(app.open_path(&Path::new(FIXTURES).join(fixture)));
        app.messages.panel.is_open = false;
        run_frames(&ctx, &mut app, 6);
        if picks_all {
            let blocks = app.scene.elements_of(ElementKind::Block);
            app.select_explicitly(ElementKind::Block, &blocks);
        }
        let mut frame = 10;
        println!("{fixture}, selection: {picks_all}");
        for zoom in 0..=24 {
            let mut totals = (0.0, 0.0, 0);
            for _ in 0..5 {
                let (s, t, v) = timed_frame(&ctx, &mut app, frame);
                frame += 1;
                totals = (totals.0 + s, totals.1 + t, v);
            }
            if zoom % 4 == 0 {
                println!(
                    "  zoom {zoom:2}: show {:7.2} ms, tessellate {:7.2} ms, {:8} vertices",
                    totals.0 / 5.0,
                    totals.1 / 5.0,
                    totals.2
                );
            }
            app.handle_action(InputAction::ZoomIn, &ctx);
        }
    }
}

/// A dictionary of `n` × `n` × `n` blocks.
fn grid_of_blocks(n: usize) -> String {
    use std::fmt::Write;
    let at = |i: usize, j: usize, k: usize| i + (n + 1) * (j + (n + 1) * k);
    let mut text = String::from("vertices (");
    for k in 0..=n {
        for j in 0..=n {
            for i in 0..=n {
                write!(text, "({i} {j} {k}) ").unwrap();
            }
        }
    }
    text.push_str("); blocks (");
    for k in 0..n {
        for j in 0..n {
            for i in 0..n {
                let square = |k| {
                    [
                        at(i, j, k),
                        at(i + 1, j, k),
                        at(i + 1, j + 1, k),
                        at(i, j + 1, k),
                    ]
                };
                let corners: Vec<String> = (square(k).iter().chain(&square(k + 1)))
                    .map(ToString::to_string)
                    .collect();
                writeln!(
                    text,
                    "hex ({}) (10 10 10) simpleGrading (1 1 1)",
                    corners.join(" ")
                )
                .unwrap();
            }
        }
    }
    text.push_str("); boundary (inlet { type patch; faces (");
    for k in 0..n {
        for j in 0..n {
            let corners = [
                at(0, j, k),
                at(0, j, k + 1),
                at(0, j + 1, k + 1),
                at(0, j + 1, k),
            ];
            let corners: Vec<String> = corners.iter().map(ToString::to_string).collect();
            write!(text, "({}) ", corners.join(" ")).unwrap();
        }
    }
    text.push_str("); });");
    text
}

#[test]
#[ignore = "a measurement, not a check"]
fn edit_times() {
    let sizes = std::env::var("PERF_SIZES").unwrap_or("4 8 12".to_string());
    let filter = std::env::var("PERF_ONLY").unwrap_or_default();
    for n in sizes
        .split_whitespace()
        .map(|n| n.parse::<usize>().unwrap())
    {
        let ctx = egui::Context::default();
        let path = scratch_folder("edit_times").join("blockMeshDict");
        std::fs::write(&path, grid_of_blocks(n)).unwrap();
        println!("{} blocks", n * n * n);
        let took = |what: &str, start: Instant| {
            println!("  {:8.1} ms {what}", start.elapsed().as_secs_f64() * 1e3);
        };
        let mut app = ViewportApp::default();
        let start = Instant::now();
        assert!(app.open_path(&path));
        took("open", start);
        app.messages.panel.is_open = false;
        run_frames(&ctx, &mut app, 6);
        let blocks = app.scene.elements_of(ElementKind::Block);
        let faces = app.scene.elements_of(ElementKind::Face);
        let points = app.scene.elements_of(ElementKind::Point);
        let lines = app.scene.elements_of(ElementKind::Line);
        type Deed<'a> = Box<dyn Fn(&mut ViewportApp) + 'a>;
        let deeds: Vec<(&str, Deed)> = vec![
            (
                "move a point",
                Box::new(|app| {
                    app.select_explicitly(ElementKind::Point, &points[..1]);
                    app.move_selection_by(DVec3::splat(-0.1), Placement::Dragged);
                }),
            ),
            (
                "move all blocks",
                Box::new(|app| {
                    app.select_explicitly(ElementKind::Block, &blocks);
                    app.move_selection_by(DVec3::X, Placement::Dragged);
                }),
            ),
            (
                "arc",
                Box::new(|app| {
                    app.select_explicitly(ElementKind::Line, &lines[..1]);
                    app.handle_action(
                        InputAction::SetEdgeShape(crate::input::shortcuts::EdgeShapeChoice::Arc),
                        &ctx,
                    );
                }),
            ),
            (
                "cut",
                Box::new(|app| {
                    app.take_subdivision((lines[0][0], lines[0][1]), 1, 0.5);
                }),
            ),
            (
                "extrude the inlet",
                Box::new(|app| {
                    let model = &app.document().unwrap().model;
                    let patch = model.patch("inlet").unwrap();
                    let keys: Vec<_> = (patch.faces.iter())
                        .map(|id| crate::selection::element_key(&model.face(*id).unwrap().vertices))
                        .collect();
                    app.select_explicitly(ElementKind::Face, &keys);
                    app.handle_action(InputAction::ExtrudeFaces, &ctx);
                }),
            ),
            (
                "delete a block",
                Box::new(|app| {
                    app.select_explicitly(ElementKind::Block, &blocks[..1]);
                    app.handle_action(InputAction::DeleteSelection, &ctx);
                }),
            ),
            (
                "assign faces",
                Box::new(|app| {
                    app.assign_faces_to(
                        &faces[..1],
                        crate::editing::patches::PatchTarget::Existing("inlet".into()),
                    );
                }),
            ),
            (
                "lock a block",
                Box::new(|app| {
                    app.select_explicitly(ElementKind::Block, &blocks[blocks.len() - 1..]);
                    app.lock_picked_in_place();
                }),
            ),
            (
                "change cells",
                Box::new(|app| {
                    app.select_explicitly(ElementKind::Block, &blocks[blocks.len() - 1..]);
                    app.open_block_window();
                    if let Some(window) = &mut app.windows.block {
                        window.counts[0] = 7;
                    }
                    app.apply_block_window();
                    app.windows.block = None;
                }),
            ),
            (
                "suppress the first step",
                Box::new(|app| {
                    let steps = app.history.edits.steps().steps();
                    let first = steps.iter().position(|step| step.opened_kind().is_none());
                    app.suppress_step(first.unwrap(), true);
                }),
            ),
            (
                "undo 3",
                Box::new(|app| {
                    app.request_history_steps(true, 3, 0.0);
                    while app.is_busy() {
                        app.poll_history_job(&ctx);
                    }
                }),
            ),
            (
                "select all",
                Box::new(|app| app.handle_action(InputAction::SelectAll, &ctx)),
            ),
            (
                "export",
                Box::new(|app| {
                    app.begin_export(None);
                    assert!(app.export.preview.take().is_some());
                }),
            ),
        ];
        let mut frame = 10;
        for (what, deed) in &deeds {
            if !what.contains(&filter) {
                continue;
            }
            let start = Instant::now();
            deed(&mut app);
            took(what, start);
            if let Some(told) = app
                .notice_text()
                .filter(|_| std::env::var_os("PERF_TELL").is_some())
            {
                println!("           {told}");
            }
            for name in ["  first frame", "  next frame"] {
                let (shown, tessellated, _) = timed_frame(&ctx, &mut app, frame);
                println!("  {:8.1} ms {name}", shown + tessellated);
                frame += 1;
            }
            run_frames_from(&ctx, &mut app, frame, 2);
            frame += 2;
        }
    }
}
