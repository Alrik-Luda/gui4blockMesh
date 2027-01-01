//! Viewport component: the camera, the panes (one, or four in the quad view), the gizmos and
//! the open dictionary drawn as a skeleton, a surface or in X-ray, with hovering, picking and
//! the selection. A 2D edit-plane mode is planned.

pub mod camera;
pub mod geometry;
pub mod gizmos;
pub mod panes;
pub mod scene;

use glam::{DVec2, DVec3};

use self::camera::{CameraState, DEFAULT_FOCAL_LENGTH_PX};

/// The middle of a pane's `rect`, as the camera's screen centre.
pub fn rect_centre(rect: egui::Rect) -> DVec2 {
    DVec2::new(f64::from(rect.center().x), f64::from(rect.center().y))
}

/// The distance on screen from `p` to the segment from `a` to `b` (to `a` if the segment
/// has no length): how near the pointer is to a drawn line, for every hover and pick.
pub fn distance_to_segment(p: egui::Pos2, a: egui::Pos2, b: egui::Pos2) -> f32 {
    let along = b - a;
    let length_sq = along.length_sq();
    if length_sq <= f32::EPSILON {
        return p.distance(a);
    }
    let t = ((p - a).dot(along) / length_sq).clamp(0.0, 1.0);
    p.distance(a + along * t)
}

/// Where `world_point` shows in a pane drawn in `rect` with `camera`, in egui points; `None`
/// behind the near plane. The one projection the overlays (handles, guides, marks, glyphs)
/// draw with, instead of each spelling it out again.
pub fn screen_position(
    camera: &CameraState,
    rect: egui::Rect,
    world_point: DVec3,
) -> Option<egui::Pos2> {
    camera
        .project_world_to_screen(world_point, rect_centre(rect), DEFAULT_FOCAL_LENGTH_PX)
        .map(|s| egui::pos2(s.x as f32, s.y as f32))
}

/// The smallest box around some points, as (min, max); `None` without points.
pub fn bounds_of(points: impl IntoIterator<Item = DVec3>) -> Option<(DVec3, DVec3)> {
    points.into_iter().fold(None, |bounds, p| match bounds {
        None => Some((p, p)),
        Some((min, max)) => Some((min.min(p), max.max(p))),
    })
}

/// A point found by cutting at the near plane, with its depth set exactly to the plane. The
/// interpolated depth can round to just in front of the plane, and the projection would then
/// reject the point and with it the whole clipped line or face.
pub fn on_near_plane(cut: DVec3, near_plane: f64) -> DVec3 {
    DVec3::new(cut.x, cut.y, near_plane)
}

/// Clips a view-space segment to `z >= near_plane`; `None` if fully behind the plane.
pub fn clip_segment_at_near_plane(a: DVec3, b: DVec3, near_plane: f64) -> Option<(DVec3, DVec3)> {
    let (a_in, b_in) = (a.z >= near_plane, b.z >= near_plane);
    match (a_in, b_in) {
        (true, true) => Some((a, b)),
        (false, false) => None,
        _ => {
            let t = (near_plane - a.z) / (b.z - a.z);
            let hit = on_near_plane(a + (b - a) * t, near_plane);
            Some(if a_in { (a, hit) } else { (hit, b) })
        }
    }
}

/// Draws points and lines of the model's space into a pane.
pub struct WorldPainter<'a> {
    /// The painter of the pane, for marks around a point.
    pub painter: &'a egui::Painter,
    camera: &'a CameraState,
    basis: camera::CameraBasis,
    centre: DVec2,
}

impl<'a> WorldPainter<'a> {
    /// Draws with `painter` into the pane at `rect` that `camera` looks through.
    pub fn new(painter: &'a egui::Painter, camera: &'a CameraState, rect: egui::Rect) -> Self {
        Self {
            painter,
            camera,
            basis: camera.compute_basis(),
            centre: rect_centre(rect),
        }
    }

    /// Where a point shows; `None` behind the camera.
    pub fn at(&self, world: DVec3) -> Option<egui::Pos2> {
        self.on_screen(self.camera.world_to_view_in(&self.basis, world))
    }

    /// Draws the line from `a` to `b`, cut where it passes the camera.
    pub fn line(&self, a: DVec3, b: DVec3, stroke: egui::Stroke) {
        let [a, b] = [a, b].map(|p| self.camera.world_to_view_in(&self.basis, p));
        let cut = clip_segment_at_near_plane(a, b, self.camera.near_plane());
        if let Some((a, b)) = cut
            && let (Some(a), Some(b)) = (self.on_screen(a), self.on_screen(b))
        {
            self.painter.line_segment([a, b], stroke);
        }
    }

    /// Draws a ring of `radius` points around a point of the screen.
    pub fn ring(&self, centre: egui::Pos2, radius: f32, stroke: egui::Stroke) {
        self.painter.circle_stroke(centre, radius, stroke);
    }

    fn on_screen(&self, view: DVec3) -> Option<egui::Pos2> {
        self.camera
            .project_view_to_screen(view, self.centre, DEFAULT_FOCAL_LENGTH_PX)
            .map(|s| egui::pos2(s.x as f32, s.y as f32))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const NEAR: f64 = 0.1;

    #[test]
    fn a_clipped_end_is_never_rejected_by_the_projection() {
        let camera = camera::CameraState {
            distance: 0.37,
            ..camera::CameraState::home()
        };
        let near = camera.near_plane();
        let mut n_rejected = 0;
        for k in 1..2000 {
            let s = k as f64 * 0.0137;
            let a = DVec3::new(s.sin(), s.cos(), -0.3 - (s * 1.7).sin().abs());
            let b = DVec3::new(-s.cos(), 0.5, 2.0 + s);
            let (start, _) = clip_segment_at_near_plane(a, b, near).unwrap();
            if camera
                .project_view_to_screen(start, glam::DVec2::ZERO, 1000.0)
                .is_none()
            {
                n_rejected += 1;
            }
        }
        assert_eq!(n_rejected, 0, "clipped ends rejected as behind the camera");
    }

    #[test]
    fn segment_fully_behind_near_plane_is_dropped() {
        let a = DVec3::new(0.0, 0.0, -1.0);
        let b = DVec3::new(1.0, 0.0, 0.0);
        assert!(clip_segment_at_near_plane(a, b, NEAR).is_none());
    }

    #[test]
    fn straddling_segment_is_cut_exactly_at_the_near_plane() {
        let (a, b) =
            clip_segment_at_near_plane(DVec3::new(0.0, 0.0, -1.0), DVec3::new(2.0, 0.0, 1.0), NEAR)
                .unwrap();
        assert!((a.z - NEAR).abs() < 1e-12);
        assert_eq!(b.z, 1.0);
    }
}
