//! Makes the screenshots of the user documentation.
//!
//! `screenshots [shot …]` writes every shot of `gui4blockmesh::app::screenshots::scenes`, or
//! only those named, as PNG files into `docs/user/images/`. Run it on a screen of its own,
//! for example `xvfb-run -a -s "-screen 0 1400x900x24" cargo run --features screenshots --bin
//! screenshots`, so that nothing else covers the window. `SCREENSHOT_LANGUAGE=de` shows the
//! interface in that language and writes into `docs/user/images/de/`.

use std::path::PathBuf;

use gui4blockmesh::app::screenshots::{ScreenshotDriver, WINDOW_SIZE};

/// The folder of the dictionary fixtures, from the crate folder.
const FIXTURES: &str = "tests/fixtures/blockMeshDict";

/// Where the pictures go, from the crate folder.
const OUT_DIR: &str = "docs/user/images";

fn main() -> eframe::Result {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let only: Vec<String> = std::env::args().skip(1).collect();
    let out_dir = match std::env::var("SCREENSHOT_LANGUAGE") {
        Ok(code) if code != "en" => root.join(OUT_DIR).join(code),
        _ => root.join(OUT_DIR),
    };
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size(WINDOW_SIZE)
            .with_position([0.0, 0.0])
            .with_decorations(false),
        renderer: eframe::Renderer::Glow,
        ..Default::default()
    };
    eframe::run_native(
        "gui4blockMesh",
        options,
        Box::new(move |_| {
            Ok(Box::new(ScreenshotDriver::new(
                root.join(FIXTURES),
                out_dir.clone(),
                &only,
            )))
        }),
    )
}
