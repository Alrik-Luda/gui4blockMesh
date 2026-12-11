//! The grading preview: while the Edit block or Edit face window is open and its "Preview in
//! the view" box is ticked, the view shows the cell counts and grading as edited, before
//! Apply, with the cell divisions drawn.
//!
//! The model itself is not touched. The scene is built from a copy of it with the window's
//! changes in it, and built again from the model when the preview ends (the window closes,
//! the box is cleared, or the edit changes nothing). Anything else that rebuilds the scene
//! from the model clears [`ViewportApp::grading_preview`], so the preview is laid over the new
//! model on the next frame.

use mesh_model::ModelCommand;

use super::ViewportApp;
use super::block_window::window_changes;

impl ViewportApp {
    /// The commands the open Edit block or Edit face window would apply, if the preview is
    /// on and they change something.
    fn wanted_grading_preview(&self) -> Option<Vec<ModelCommand>> {
        if !self.shows_grading_preview {
            return None;
        }
        let model = &self.document.as_ref()?.model;
        let commands: Vec<ModelCommand> = if let Some(window) = &self.block_window {
            window_changes(model, window)
                .ok()?
                .into_iter()
                .filter(|(id, block)| model.block(*id) != Some(block))
                .map(|(id, block)| ModelCommand::set_block(id, block))
                .collect()
        } else if let Some(window) = &self.face_window {
            self.face_window_commands(window).ok()?
        } else {
            return None;
        };
        (!commands.is_empty()).then_some(commands)
    }

    /// Shows the edit of the open window in the view, or the model again once there is none
    /// to show; once a frame, after the windows.
    pub(super) fn sync_grading_preview(&mut self, ctx: &egui::Context) {
        let wanted = self.wanted_grading_preview();
        if wanted == self.grading_preview {
            return;
        }
        let Some(document) = &self.document else {
            self.grading_preview = None;
            return;
        };
        let scene = match &wanted {
            Some(commands) => {
                let mut scratch = document.model.clone();
                if commands
                    .iter()
                    .any(|command| command.apply(&mut scratch).is_err())
                {
                    return;
                }
                self.scene_of(&scratch)
            }
            None => self.scene_of(&document.model),
        };
        self.scene = scene;
        self.grading_preview = wanted;
        // The view was drawn before the windows this frame: draw it again with the preview.
        ctx.request_repaint();
    }
}
