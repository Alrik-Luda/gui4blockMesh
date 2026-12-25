//! The screenshot driver of the user documentation.
//!
//! Runs the real app in a window and plays a script per picture: a fresh app, a fixture
//! opened, elements picked, a tool started, the pointer moved or dragged, then a pause
//! for tooltips, and the window captured with egui's screenshot command. Each picture is
//! written as a PNG into the output folder, named after its shot. The shots are listed in
//! [`scenes`].
//!
//! Built only with the `screenshots` feature, and run by `src/bin/screenshots.rs` on a screen
//! of its own (an X virtual frame buffer on Linux), so that nothing else covers the window.

pub mod scenes;

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

use glam::{DVec2, DVec3};
use project_storage::StoreRoot;

use super::ViewportApp;
use crate::viewport::camera::DEFAULT_FOCAL_LENGTH_PX;

/// The size of the window the pictures are taken of, in points.
pub const WINDOW_SIZE: [f32; 2] = [1280.0, 760.0];

/// Frames every step waits at least, so that layouts settle.
const SETTLE_FRAMES: usize = 3;

/// Makes the input events a step sends, from the stage as it is then.
pub type EventSource = dyn Fn(&mut Stage<'_>) -> Vec<egui::Event>;

/// The folder of the pictures of the tools, in the output folder.
pub const TOOLS: &str = "tools";

/// The folder of the pictures of the workflows' steps, in the output folder.
pub const WORKFLOW: &str = "workflow";

/// One step of a shot's script.
pub enum Step {
    /// Does something to the app before the next frame.
    Do(Box<dyn Fn(&mut Stage<'_>)>),
    /// Sends input events, computed from the app as it is, in the next frame.
    Events(Box<EventSource>),
    /// Lets this much time pass, with the window repainting, so that tooltips and hints
    /// appear.
    Wait(f32),
    /// Holds these modifier keys (Ctrl, Shift, Alt) from the next frame on, until the next
    /// such step or the end of the shot.
    Hold(egui::Modifiers),
    /// Captures the window, as the shot's picture, in the folder of the tools' pictures.
    Snap,
    /// Captures the window as a picture of its own, named so with its folder
    /// (`workflow/basic-01-new`), and goes on: for a series of pictures of one model as it
    /// grows, or a second picture of the same moment.
    SnapAs(&'static str),
}

/// A picture of the documentation: its file name (without `.png`) and its script.
pub struct Shot {
    /// The file name, without `.png`.
    pub name: &'static str,
    /// The steps, in order; a shot ends with [`Step::Snap`] or [`Step::SnapAs`].
    pub steps: Vec<Step>,
}

/// What a step can reach: the app, its context, and the folders of the run.
pub struct Stage<'a> {
    /// The app being photographed.
    pub app: &'a mut ViewportApp,
    /// Its egui context.
    pub ctx: &'a egui::Context,
    /// The folder of the dictionary fixtures.
    pub fixtures: &'a Path,
    /// The home folder of the run; cases are placed in `cases/` under it.
    pub scratch: &'a Path,
}

impl Stage<'_> {
    /// Copies the fixture `relative` into a case named after it and opens it, without the
    /// notice of opening.
    pub fn open(&mut self, relative: &str) {
        let name = Path::new(relative)
            .file_name()
            .and_then(|n| n.to_str())
            .and_then(|n| n.split('.').next())
            .unwrap_or("case");
        let case = self.scratch.join("cases").join(name);
        let _ = std::fs::remove_dir_all(&case);
        let target = case.join("system/blockMeshDict");
        std::fs::create_dir_all(target.parent().unwrap()).unwrap();
        std::fs::copy(self.fixtures.join(relative), &target).unwrap();
        assert!(self.app.open_path(&target), "{relative} opens");
        self.quiet();
    }

    /// Clears the notices and closes the reports panel, so that the tool in use is what the
    /// picture shows.
    pub fn quiet(&mut self) {
        self.app.notices.clear();
        self.app.reports_panel.is_open = false;
    }

    /// Where `world` is on screen in the 3D pane.
    pub fn screen_of(&self, world: DVec3) -> egui::Pos2 {
        let centre = self.app.viewport_rect.center();
        let s = self
            .app
            .panes
            .main()
            .project_world_to_screen(
                world,
                DVec2::new(f64::from(centre.x), f64::from(centre.y)),
                DEFAULT_FOCAL_LENGTH_PX,
            )
            .unwrap_or_default();
        egui::pos2(s.x as f32, s.y as f32)
    }

    /// Does `action` as if its key were pressed.
    pub fn act(&mut self, action: crate::input::shortcuts::InputAction) {
        self.app.handle_action(action, self.ctx);
    }
}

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
        self.app = ViewportApp::new(Some(StoreRoot::at(store))).with_step_tree();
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
                    || stage.app.geometry_layer.has_stand_in_drawn()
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
        // A shot's own picture is a picture of a tool; a named picture says its folder.
        let file = if name.contains('/') {
            format!("{name}.png")
        } else {
            format!("{TOOLS}/{name}.png")
        };
        let path = self.out_dir.join(file);
        std::fs::create_dir_all(path.parent().expect("a folder")).unwrap();
        write_png(&path, image);
        eprintln!("screenshots: {}", path.display());
        self.next_step(ctx);
    }
}

/// Writes `image` as an 8-bit RGBA PNG to `path`.
fn write_png(path: &Path, image: &egui::ColorImage) {
    let file = std::io::BufWriter::new(std::fs::File::create(path).unwrap());
    let [width, height] = image.size;
    let mut encoder = png::Encoder::new(file, width as u32, height as u32);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    let mut writer = encoder.write_header().unwrap();
    let bytes: Vec<u8> = image
        .pixels
        .iter()
        .flat_map(|pixel| pixel.to_srgba_unmultiplied())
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
