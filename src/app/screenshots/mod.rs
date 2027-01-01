//! The screenshot driver of the user documentation.
//!
//! Runs the real app in a window and plays a script per picture: a fresh app, a fixture
//! opened, elements picked, a tool started, the pointer moved or dragged, then a pause
//! for tooltips, and the window captured with egui's screenshot command. Each picture is
//! written as a PNG into the output folder, named after its shot. The shots are listed in
//! [`scenes`].
//!
//! The driver is built only with the `screenshots` feature, and run by `src/bin/screenshots.rs`
//! on a screen of its own (an X virtual frame buffer on Linux), so that nothing else covers the
//! window. The tests play the shots without one.

#[cfg(feature = "screenshots")]
mod driver;
#[cfg(test)]
mod headless;
pub mod scenes;

use std::path::Path;

use glam::{DVec2, DVec3};

#[cfg(feature = "screenshots")]
pub use driver::ScreenshotDriver;

use super::ViewportApp;
use crate::viewport::camera::DEFAULT_FOCAL_LENGTH_PX;

/// The size of the window the pictures are taken of, in points.
pub const WINDOW_SIZE: [f32; 2] = [1280.0, 760.0];

/// Makes the input events a step sends, from the stage as it is then.
pub type EventSource = dyn Fn(&mut Stage<'_>) -> Vec<egui::Event>;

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
        self.app.messages.notices.clear();
        self.app.messages.panel.is_open = false;
    }

    /// Where `world` is on screen in the 3D pane.
    pub fn screen_of(&self, world: DVec3) -> egui::Pos2 {
        let centre = self.app.view.rect.center();
        let s = self
            .app
            .view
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
