//! Frame time while zooming in, with and without a selection: run on demand with
//! `cargo test --release -p gui4blockmesh --lib zoom_frame_times -- --ignored --nocapture`.

use std::time::Instant;

use super::*;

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
        app.reports_panel.is_open = false;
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
