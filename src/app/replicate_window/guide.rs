//! The mirror plane or axis a window is setting: its handles in the view, their drag, and drawing it.

use super::{AXIS_HALF_SHARE, PLANE_HALF_SHARE};
use crate::app::ViewportApp;
use crate::app::replicate_window::fields::DirectionChoice;
use crate::input::shortcuts::ReplicateKind;
use crate::viewport::camera::{CameraState, DEFAULT_FOCAL_LENGTH_PX};
use crate::viewport::panes::PaneId;
use crate::viewport::scene::SELECTION_COLOUR;
use crate::viewport::screen_position;
use glam::DVec3;
use mesh_model::VertexId;

/// A copy of the plane or axis a window is setting ([`ViewportApp::open_guide`]).
#[derive(Clone, Copy, Debug)]
pub(super) struct GuideView {
    pub(super) point: DVec3,
    pub(super) direction: DVec3,
    /// Mirror for a plane, Polar for an axis: sets the tip handle's length.
    pub(super) mode: ReplicateKind,
    pub(super) grabbed: Option<ReplicateHandle>,
}

/// The plane or axis a window is setting, to change ([`ViewportApp::open_guide_mut`]).
pub(super) struct GuideMut<'a> {
    pub(super) point: &'a mut DVec3,
    pub(super) direction: &'a mut DirectionChoice,
    pub(super) grabbed: &'a mut Option<ReplicateHandle>,
    /// The edge an axis came from, for windows that take one.
    pub(super) axis_edge: Option<&'a mut Option<(VertexId, VertexId)>>,
    /// True if moving the point keeps that edge (Pattern), false if any change drops it
    /// (Revolve).
    pub(super) is_edge_kept_on_move: bool,
}

/// The two handles of the mirror plane and the polar axis in the view.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::app) enum ReplicateHandle {
    /// The point the plane or axis goes through: dragging moves it in the view plane.
    Point,
    /// The tip of the normal or axis arrow: dragging turns the direction.
    Tip,
}

/// Radius of the handles of the plane's or axis's point and tip, in pixels.
pub(super) const HANDLE_RADIUS_PX: f32 = 7.0;

impl ViewportApp {
    /// The plane or axis being set, in whichever window sets one: Split (a plane), Revolve
    /// (an axis) or Pattern (Mirror's plane, Polar's axis; Linear has none). The one place
    /// that knows which window holds the guide.
    pub(super) fn open_guide(&self) -> Option<GuideView> {
        if let Some(window) = &self.windows.split {
            return Some(GuideView {
                point: window.point,
                direction: window.direction.vector(),
                mode: ReplicateKind::Mirror,
                grabbed: window.grabbed,
            });
        }
        if let Some(window) = &self.windows.revolve {
            return Some(GuideView {
                point: window.point,
                direction: window.direction.vector(),
                mode: ReplicateKind::Polar,
                grabbed: window.grabbed,
            });
        }
        let window = self.windows.replicate.as_ref()?;
        (window.mode != ReplicateKind::Linear).then(|| GuideView {
            point: window.point,
            direction: window.direction.vector(),
            mode: window.mode,
            grabbed: window.grabbed,
        })
    }

    /// The guide of [`Self::open_guide`], to change.
    pub(super) fn open_guide_mut(&mut self) -> Option<GuideMut<'_>> {
        if let Some(window) = &mut self.windows.split {
            return Some(GuideMut {
                point: &mut window.point,
                direction: &mut window.direction,
                grabbed: &mut window.grabbed,
                axis_edge: None,
                is_edge_kept_on_move: false,
            });
        }
        if let Some(window) = &mut self.windows.revolve {
            return Some(GuideMut {
                point: &mut window.point,
                direction: &mut window.direction,
                grabbed: &mut window.grabbed,
                axis_edge: Some(&mut window.axis_edge),
                is_edge_kept_on_move: false,
            });
        }
        let window = self.windows.replicate.as_mut()?;
        if window.mode == ReplicateKind::Linear {
            return None;
        }
        Some(GuideMut {
            point: &mut window.point,
            direction: &mut window.direction,
            grabbed: &mut window.grabbed,
            axis_edge: Some(&mut window.axis_edge),
            is_edge_kept_on_move: true,
        })
    }

    /// The open guide: its point, its unit direction and the length of its tip handle.
    pub(super) fn active_guide(&self) -> Option<(DVec3, DVec3, f64)> {
        let guide = self.open_guide()?;
        let length = self.replicate_tip_length(guide.mode);
        Some((guide.point, guide.direction, length))
    }

    /// The handle of the guide being dragged.
    pub(super) fn guide_grabbed(&self) -> Option<ReplicateHandle> {
        self.open_guide()?.grabbed
    }

    /// Sets the handle of the guide being dragged.
    pub(super) fn set_guide_grabbed(&mut self, grabbed: Option<ReplicateHandle>) {
        if let Some(guide) = self.open_guide_mut() {
            *guide.grabbed = grabbed;
        }
    }

    /// Moves the guide's point by `delta` or points it along `direction`; the edge an axis
    /// came from is forgotten once the axis no longer lies along it.
    pub(super) fn change_guide(&mut self, delta: DVec3, direction: Option<DVec3>) {
        let Some(guide) = self.open_guide_mut() else {
            return;
        };
        *guide.point += delta;
        if let Some(direction) = direction {
            *guide.direction = DirectionChoice::Typed(direction);
        }
        if let Some(edge) = guide.axis_edge
            && (direction.is_some() || !guide.is_edge_kept_on_move)
        {
            *edge = None;
        }
    }

    /// The world positions of the point handle and the tip handle of the plane or axis being
    /// set; `None` without one (no window, or a linear pattern).
    pub(in crate::app) fn replicate_handles(&self) -> Option<(DVec3, DVec3)> {
        let (point, direction, length) = self.active_guide()?;
        Some((point, point + direction * length))
    }

    /// How far the tip handle sits from the point: a share of the model's size.
    pub(in crate::app) fn replicate_tip_length(&self, mode: ReplicateKind) -> f64 {
        let size = self.scene.size();
        size * match mode {
            ReplicateKind::Polar => AXIS_HALF_SHARE,
            _ => PLANE_HALF_SHARE,
        }
    }

    /// A drag of a handle of the plane or axis in `pane`: the point handle moves the point
    /// in the view plane, the tip handle turns the direction toward where it is dragged.
    /// True while a handle takes the left button.
    pub(in crate::app) fn handle_replicate_drag(
        &mut self,
        pane: PaneId,
        response: &egui::Response,
    ) -> bool {
        let camera = *self.view.panes.camera(pane);
        let Some((point, tip)) = self.replicate_handles() else {
            return false;
        };
        let rect = response.rect;
        let screen = |at: DVec3| screen_position(&camera, rect, at);
        let grab_radius = HANDLE_RADIUS_PX * self.gizmo_scale() + 3.0;
        if response.drag_started_by(egui::PointerButton::Primary) {
            let origin = response.ctx.input(|i| i.pointer.press_origin());
            let near = |at: DVec3| {
                origin
                    .zip(screen(at))
                    .is_some_and(|(o, s)| o.distance(s) <= grab_radius)
            };
            let grabbed = if near(tip) {
                Some(ReplicateHandle::Tip)
            } else if near(point) {
                Some(ReplicateHandle::Point)
            } else {
                None
            };
            self.set_guide_grabbed(grabbed);
        }
        let Some(grabbed) = self.guide_grabbed() else {
            return false;
        };
        if !response.dragged_by(egui::PointerButton::Primary) {
            self.set_guide_grabbed(None);
            return true;
        }
        let delta = response.drag_delta();
        let basis = camera.compute_basis();
        let metres_per_px_at = |at: DVec3| {
            let depth = match camera.projection {
                crate::viewport::camera::Projection::Orthographic => camera.distance,
                crate::viewport::camera::Projection::Perspective => (at
                    - camera.compute_eye_position())
                .dot(basis.forward)
                .max(1e-9),
            };
            depth / DEFAULT_FOCAL_LENGTH_PX
        };
        let shift = |at: DVec3| {
            (basis.right * f64::from(delta.x) - basis.up * f64::from(delta.y))
                * metres_per_px_at(at)
        };
        match grabbed {
            ReplicateHandle::Point => self.change_guide(shift(point), None),
            ReplicateHandle::Tip => {
                if let Some(direction) = (tip + shift(tip) - point).try_normalize() {
                    self.change_guide(DVec3::ZERO, Some(direction));
                }
            }
        }
        true
    }

    /// Draws the guide's arrow with its round point handle and square tip handle.
    pub(in crate::app) fn draw_guide_handles(
        &self,
        painter: &egui::Painter,
        camera: &CameraState,
        rect: egui::Rect,
    ) {
        let screen = |at: DVec3| screen_position(camera, rect, at);
        let guide = egui::Stroke::new(1.5 * self.gizmo_scale(), SELECTION_COLOUR);
        if let Some((point, tip)) = self.replicate_handles()
            && let (Some(at), Some(tip_at)) = (screen(point), screen(tip))
        {
            let radius = HANDLE_RADIUS_PX * self.gizmo_scale();
            painter.line_segment([at, tip_at], guide);
            painter.circle_filled(at, radius, SELECTION_COLOUR.gamma_multiply(0.5));
            painter.circle_stroke(at, radius, egui::Stroke::new(1.5, SELECTION_COLOUR));
            let tip_size = egui::Vec2::splat(radius * 1.6);
            painter.rect_filled(
                egui::Rect::from_center_size(tip_at, tip_size),
                2.0,
                SELECTION_COLOUR,
            );
        }
    }

    /// Draws a square of half side `half` on the plane through `point` with normal `normal`.
    pub(in crate::app) fn draw_plane(
        &self,
        painter: &egui::Painter,
        camera: &CameraState,
        rect: egui::Rect,
        (point, normal, half): (DVec3, DVec3, f64),
    ) {
        let screen = |at: DVec3| screen_position(camera, rect, at);
        let u = normal.any_orthonormal_vector();
        let v = normal.cross(u);
        let corners: Option<Vec<egui::Pos2>> = [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)]
            .iter()
            .map(|(a, b)| screen(point + (u * *a + v * *b) * half))
            .collect();
        if let Some(corners) = corners {
            painter.add(egui::Shape::convex_polygon(
                corners,
                SELECTION_COLOUR.gamma_multiply(0.12),
                egui::Stroke::new(1.5 * self.gizmo_scale(), SELECTION_COLOUR),
            ));
        }
    }
}
