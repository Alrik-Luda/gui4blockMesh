//! The window that plays the shots and saves their pictures.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

use project_storage::StoreRoot;

use super::{Shot, Stage, Step, scenes};
use crate::app::ViewportApp;

/// Frames every step waits at least, so that layouts settle.
const SETTLE_FRAMES: usize = 3;

/// The folder of the pictures of the tools, in the output folder.
const TOOLS: &str = "tools";

/// Where the driver is in the current shot.
struct Progress {
    /// The index of the shot.
    shot: usize,
    /// The index of the step in it.
    step: usize,
    /// Frames since the step began.
    frames: usize,
    /// When the step began.
    started: Instant,
    /// The name of the picture asked for in this step, if one was.
    requested: Option<&'static str>,
}

/// Runs the shots one after the other and writes their pictures.
pub struct ScreenshotDriver {
    /// The app of the current shot.
    app: ViewportApp,
    /// Every shot.
    shots: Vec<Shot>,
    /// Where the driver is.
    progress: Progress,
    /// Events to send with the next frame.
    pending: Vec<egui::Event>,
    /// The folder of the dictionary fixtures.
    fixtures: PathBuf,
    /// Where the pictures go.
    out_dir: PathBuf,
    /// The scratch folder of the run.
    scratch_root: PathBuf,
}

impl ScreenshotDriver {
    /// A driver writing the pictures of `shots` (all of [`scenes::all`] if empty) to
    /// `out_dir`.
    pub fn new(fixtures: PathBuf, out_dir: PathBuf, only: &[String]) -> Self {
        let shots: Vec<Shot> = scenes::all()
            .into_iter()
            .filter(|shot| only.is_empty() || only.iter().any(|name| name == shot.name))
            .collect();
        std::fs::create_dir_all(&out_dir).unwrap();
        // The home folder of the run: cases and settings appear under it in the pictures,
        // so run with a plain one, such as HOME=/home/user.
        let scratch_root = std::env::var_os("HOME").map_or_else(std::env::temp_dir, PathBuf::from);
        let mut driver = Self {
            app: ViewportApp::default(),
            shots,
            progress: Progress {
                shot: 0,
                step: 0,
                frames: 0,
                started: Instant::now(),
                requested: None,
            },
            pending: Vec::new(),
            fixtures,
            out_dir,
            scratch_root,
        };
        driver.start_shot();
        driver
    }

    /// The scratch folder: the home folder of the run.
    fn scratch(&self) -> PathBuf {
        self.scratch_root.clone()
    }

    /// A fresh app for the current shot, with its own store.
    fn start_shot(&mut self) {
        let store = self.scratch().join(".gui4blockMesh");
        let _ = std::fs::remove_dir_all(&store);
        self.app = ViewportApp::new(Some(StoreRoot::at(store)));
        // The language of the pictures, over the fresh store's English default.
        if let Some(language) = std::env::var("SCREENSHOT_LANGUAGE")
            .ok()
            .and_then(|code| text_src::Language::from_code(&code))
        {
            text_src::set_language(language);
        }
        self.progress.step = 0;
        self.progress.frames = 0;
        self.progress.started = Instant::now();
        self.progress.requested = None;
        self.pending
            .push(egui::Event::ModifiersChanged(egui::Modifiers::NONE));
        // A drag left open by the shot before is let go.
        self.pending.push(egui::Event::PointerGone);
    }

    /// Moves on to the next step, or the next shot.
    fn next_step(&mut self, ctx: &egui::Context) {
        self.progress.step += 1;
        self.progress.frames = 0;
        self.progress.requested = None;
        self.progress.started = Instant::now();
        let shot = &self.shots[self.progress.shot];
        if self.progress.step >= shot.steps.len() {
            self.progress.shot += 1;
            if self.progress.shot >= self.shots.len() {
                eprintln!("screenshots: done");
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                return;
            }
            self.start_shot();
        }
    }

    /// Runs the current step before the app draws its frame.
    fn before_frame(&mut self, ctx: &egui::Context) {
        if self.progress.shot >= self.shots.len() {
            return;
        }
        self.progress.frames += 1;
        if self.progress.frames < SETTLE_FRAMES {
            return;
        }
        let scratch = self.scratch();
        let shot = &self.shots[self.progress.shot];
        let mut stage = Stage {
            app: &mut self.app,
            ctx,
            fixtures: &self.fixtures,
            scratch: &scratch,
        };
        match &shot.steps[self.progress.step] {
            Step::Do(action) => {
                action(&mut stage);
                self.next_step(ctx);
            }
            Step::Events(events) => {
                let events = events(&mut stage);
                self.pending.extend(events);
                self.next_step(ctx);
            }
            Step::Hold(modifiers) => {
                self.pending.push(egui::Event::ModifiersChanged(*modifiers));
                self.next_step(ctx);
            }
            Step::Wait(seconds) => {
                if self.progress.started.elapsed() >= Duration::from_secs_f32(*seconds) {
                    self.next_step(ctx);
                }
            }
            Step::Snap | Step::SnapAs(_) => {
                // A view drawn coarsely while it moved is drawn in full once it rests.
                if stage.app.scene.has_coarse_view()
                    || stage.app.geometry.layer.has_stand_in_drawn()
                {
                    ctx.request_repaint();
                    return;
                }
                if self.progress.requested.is_none() {
                    let name = match &shot.steps[self.progress.step] {
                        Step::SnapAs(name) => name,
                        _ => shot.name,
                    };
                    self.progress.requested = Some(name);
                    ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot(
                        egui::UserData::default(),
                    ));
                }
            }
        }
    }

    /// Writes a screenshot that arrived, and moves on.
    fn take_screenshot(&mut self, ctx: &egui::Context, image: &Arc<egui::ColorImage>) {
        let Some(name) = self.progress.requested else {
            return;
        };
        // A shot's own picture is a picture of a tool; a named picture says its folder. Those
        // below `target` are for looking at and belong to no documentation.
        let file = if name.contains('/') {
            format!("{name}.png")
        } else {
            format!("{TOOLS}/{name}.png")
        };
        let path = match name.starts_with("target/") {
            true => Path::new(env!("CARGO_MANIFEST_DIR")).join(file),
            false => self.out_dir.join(file),
        };
        std::fs::create_dir_all(path.parent().expect("a folder")).unwrap();
        write_png(&path, image);
        eprintln!("screenshots: {}", path.display());
        self.next_step(ctx);
    }
}

/// Writes `image`, a window without transparency, as an 8-bit RGB PNG to `path`.
fn write_png(path: &Path, image: &egui::ColorImage) {
    let file = std::io::BufWriter::new(std::fs::File::create(path).unwrap());
    let [width, height] = image.size;
    let mut encoder = png::Encoder::new(file, width as u32, height as u32);
    encoder.set_color(png::ColorType::Rgb);
    encoder.set_depth(png::BitDepth::Eight);
    encoder.set_compression(png::Compression::High);
    let mut writer = encoder.write_header().unwrap();
    let bytes: Vec<u8> = image
        .pixels
        .iter()
        .flat_map(|pixel| [pixel.r(), pixel.g(), pixel.b()])
        .collect();
    writer.write_image_data(&bytes).unwrap();
}

impl eframe::App for ScreenshotDriver {
    fn raw_input_hook(&mut self, ctx: &egui::Context, raw_input: &mut egui::RawInput) {
        let screenshots: Vec<Arc<egui::ColorImage>> = raw_input
            .events
            .iter()
            .filter_map(|event| match event {
                egui::Event::Screenshot { image, .. } => Some(image.clone()),
                _ => None,
            })
            .collect();
        for image in &screenshots {
            self.take_screenshot(ctx, image);
        }
        // The real pointer is not the driver's: only scripted events reach the app.
        raw_input.events.retain(|event| {
            !matches!(
                event,
                egui::Event::PointerMoved(_)
                    | egui::Event::PointerButton { .. }
                    | egui::Event::MouseWheel { .. }
                    | egui::Event::PointerGone
                    | egui::Event::ModifiersChanged(_)
                    | egui::Event::Screenshot { .. }
            )
        });
        raw_input.events.append(&mut self.pending);
    }

    fn ui(&mut self, ui: &mut egui::Ui, frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        self.before_frame(&ctx);
        self.app.ui(ui, frame);
        ctx.request_repaint();
    }
}
