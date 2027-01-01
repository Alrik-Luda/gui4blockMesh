//! The actions of the View menu that take more than a line: moving the camera and switching
//! what the panes show, each saying what it did.

use diagnostics::Severity;
use project_storage::ViewportPreferences;
use text_src::{Message, ReportId, report};

use super::ViewportApp;
use super::records::{orbit_setting_of, up_axis_setting_of};
use crate::input::shortcuts::InputAction;
use crate::viewport::camera::{CameraState, Projection};
use crate::viewport::panes::SideView;
use crate::viewport::scene::DisplayMode;

impl ViewportApp {
    /// Changes the user's viewport preferences by `change` and saves them.
    pub(super) fn change_viewport_preferences(
        &mut self,
        change: impl FnOnce(&mut ViewportPreferences),
    ) {
        let problem = self.settings.session.update_viewport_preferences(change);
        self.settle_save(report::program::SETTINGS_NOT_SAVED, problem);
    }

    /// Says `message` with the key of `action` after it.
    fn tell_with_key(
        &mut self,
        ctx: &egui::Context,
        message: Message<ReportId>,
        action: InputAction,
    ) {
        let hint = self.key_hint(ctx, action);
        (self.messages.notices).post(Severity::Note, message.with("hint", hint));
    }

    /// Moves the camera of the active pane to where `change` takes it.
    pub(super) fn move_active_camera(&mut self, change: impl FnOnce(&mut CameraState)) {
        let (pane, mut to) = self.active_end_camera();
        change(&mut to);
        self.move_camera(pane, to);
    }

    /// Fits the view to the picks, else to what a report highlights, else to everything.
    pub(super) fn fit_view(&mut self) {
        let (pane, mut to) = self.active_end_camera();
        let size = self.view.panes.size(pane);
        if !self.pick.selection.is_empty() {
            (self.scene).focus_on_points(&mut to, self.pick.selection.points(), size);
        } else if !self.pick.highlight.is_empty() {
            self.scene.focus_camera(&mut to, &self.pick.highlight, size);
        } else {
            return self.fit_all();
        }
        self.move_camera(pane, to);
    }

    /// Fits the view to everything shown.
    pub(super) fn fit_all(&mut self) {
        let (pane, mut to) = self.active_end_camera();
        if let Some((low, high)) = self.bounds_to_fit() {
            crate::viewport::scene::fit_box(&mut to, low, high, self.view.panes.size(pane));
        }
        self.move_camera(pane, to);
    }

    /// Takes the active pane back to the view it starts with.
    pub(super) fn reset_view(&mut self) {
        let (pane, current) = self.active_end_camera();
        self.refresh_plane_views();
        let mut to = match self.view.panes.side_view_of(pane) {
            None => CameraState {
                projection: current.projection,
                ..CameraState::home_for(current.orbit_mode, current.up_axis)
            },
            Some(view) => {
                let mut side = current;
                side.projection = Projection::Orthographic;
                match view {
                    SideView::Standard(view) => side.set_standard_view(*view),
                    SideView::Plane {
                        right, up, back, ..
                    } => {
                        side.set_view_axes(*right, *up, *back);
                    }
                }
                side
            }
        };
        self.scene.fit_camera(&mut to, self.view.panes.size(pane));
        self.move_camera(pane, to);
    }

    /// Four panes instead of one, or back to the one under the pointer.
    pub(super) fn toggle_quad_view(&mut self) {
        self.refresh_plane_views();
        self.view.panes.toggle_quad(self.view.hovered_pane);
        self.view.orbiting_pane = None;
        self.view.orbit_pivot = None;
    }

    /// Perspective or orthographic in the active pane.
    pub(super) fn toggle_projection(&mut self, ctx: &egui::Context) {
        let camera = self.view.panes.camera_mut(self.view.panes.active());
        let (projection, message_id) = match camera.projection {
            Projection::Perspective => (Projection::Orthographic, report::view::ORTHOGRAPHIC),
            Projection::Orthographic => (Projection::Perspective, report::view::PERSPECTIVE),
        };
        camera.projection = projection;
        self.tell_with_key(ctx, Message::new(message_id), InputAction::ToggleProjection);
    }

    /// Locks the views against turning, or lets them turn again.
    pub(super) fn toggle_rotation_lock(&mut self, ctx: &egui::Context) {
        self.view.is_rotation_locked = !self.view.is_rotation_locked;
        let message = Message::new(if self.view.is_rotation_locked {
            report::view::ROTATION_LOCKED
        } else {
            report::view::ROTATION_UNLOCKED
        });
        self.tell_with_key(ctx, message, InputAction::ToggleRotationLock);
    }

    /// The next way of orbiting, for every pane and as the user's preference.
    pub(super) fn cycle_orbit_mode(&mut self, ctx: &egui::Context) {
        let orbit_mode = self.view.panes.main().orbit_mode.next();
        self.view.panes.set_orbit_mode(orbit_mode);
        let up_axis = self.view.panes.main().up_axis;
        self.change_viewport_preferences(|p| {
            p.orbit_mode = orbit_setting_of(orbit_mode);
            p.up_axis = up_axis_setting_of(up_axis);
        });
        let message = Message::new(report::view::ORBIT).with("mode", orbit_mode.label());
        self.tell_with_key(ctx, message, InputAction::CycleOrbitMode);
    }

    /// Colours the faces by region or by patch.
    pub(super) fn toggle_region_colours(&mut self, ctx: &egui::Context) {
        self.view.options.colours_by_region = !self.view.options.colours_by_region;
        let message = Message::new(if self.view.options.colours_by_region {
            report::view::COLOURED_BY_REGION
        } else {
            report::view::COLOURED_BY_PATCH
        });
        self.tell_with_key(ctx, message, InputAction::ToggleRegionColours);
    }

    /// Shows the internal faces or hides them; outside X-ray, where they show, it says so.
    pub(super) fn toggle_internal_faces(&mut self, ctx: &egui::Context) {
        self.view.options.show_internal_faces = !self.view.options.show_internal_faces;
        if self.view.options.mode != DisplayMode::XRay {
            let message = Message::new(if self.view.options.show_internal_faces {
                report::view::INTERNAL_FACES_SHOWN
            } else {
                report::view::INTERNAL_FACES_HIDDEN
            });
            let xray = InputAction::SetDisplayMode(DisplayMode::XRay);
            self.tell_with_key(ctx, message, xray);
        }
    }
}
