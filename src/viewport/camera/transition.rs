//! Animated camera moves: a jump to a new view (standard view, fit, home, view cube) glides
//! there over a fraction of a second instead of cutting.
//!
//! The rotation is interpolated along the shortest arc (slerp) and the distance on a log scale,
//! so a zoom by a factor of 100 looks as even as one by 2; the target moves in a straight line.
//! The pace eases in and out. A move ends exactly on its end camera, so nothing drifts.

use super::CameraState;

/// How long a camera move takes, in seconds.
pub const CAMERA_TRANSITION_SECONDS: f64 = 0.25;

/// One camera move from one view to another.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CameraTransition {
    /// Where the move starts.
    from: CameraState,
    /// Where it ends.
    to: CameraState,
    /// When it started, in egui's seconds; `None` until the first frame shows it.
    started_at: Option<f64>,
}

impl CameraTransition {
    /// A move from `from` to `to` that starts at the next frame.
    pub fn new(from: CameraState, to: CameraState) -> Self {
        Self {
            from,
            to,
            started_at: None,
        }
    }

    /// The camera the move ends on.
    pub fn end(&self) -> &CameraState {
        &self.to
    }

    /// The camera at time `now` (egui's seconds), and whether the move is over. The first
    /// call starts the clock.
    pub fn camera_at(&mut self, now: f64) -> (CameraState, bool) {
        let started_at = *self.started_at.get_or_insert(now);
        if now < started_at {
            // A clock that went back (a test, or a restarted context): start again from now.
            self.started_at = Some(now);
            return (self.from, false);
        }
        let share = (now - started_at) / CAMERA_TRANSITION_SECONDS;
        if share >= 1.0 {
            (self.to, true)
        } else {
            (interpolate(&self.from, &self.to, share), false)
        }
    }
}

/// Eases a share of the way in and out (smoothstep).
fn eased(share: f64) -> f64 {
    let share = share.clamp(0.0, 1.0);
    share * share * (3.0 - 2.0 * share)
}

/// The camera `share` of the way from `from` to `to` (0 gives `from`, 1 gives `to` exactly).
/// Projection and orbit settings are the end camera's throughout.
pub fn interpolate(from: &CameraState, to: &CameraState, share: f64) -> CameraState {
    if share >= 1.0 {
        return *to;
    }
    let s = eased(share);
    let distance = (from.distance.ln() + (to.distance.ln() - from.distance.ln()) * s).exp();
    CameraState {
        world_target: from.world_target.lerp(to.world_target, s),
        distance: if distance.is_finite() {
            distance
        } else {
            to.distance
        },
        orientation: from.orientation.slerp(to.orientation, s).normalize(),
        ..*to
    }
}

#[cfg(test)]
mod tests {
    use glam::DVec3;

    use super::*;
    use crate::viewport::camera::StandardView;

    fn cameras() -> (CameraState, CameraState) {
        let from = CameraState::home();
        let mut to = from;
        to.set_standard_view(StandardView::Top);
        to.world_target = DVec3::new(2.0, -1.0, 0.5);
        to.distance = from.distance * 100.0;
        (from, to)
    }

    #[test]
    fn a_move_starts_on_its_first_camera_and_ends_exactly_on_its_last() {
        let (from, to) = cameras();
        assert_eq!(interpolate(&from, &to, 0.0).world_target, from.world_target);
        assert!((interpolate(&from, &to, 0.0).distance - from.distance).abs() < 1e-12);
        assert_eq!(interpolate(&from, &to, 1.0), to);
        let mut transition = CameraTransition::new(from, to);
        let (first, is_over) = transition.camera_at(10.0);
        assert!(!is_over && (first.distance - from.distance).abs() < 1e-12);
        let (_, is_over) = transition.camera_at(10.0 + CAMERA_TRANSITION_SECONDS / 2.0);
        assert!(!is_over);
        assert_eq!(
            transition.camera_at(10.0 + CAMERA_TRANSITION_SECONDS),
            (to, true)
        );
    }

    #[test]
    fn halfway_the_zoom_is_halfway_on_a_log_scale_and_the_rotation_stays_unit() {
        let (from, to) = cameras();
        let middle = interpolate(&from, &to, 0.5);
        assert!((middle.distance - from.distance * 10.0).abs() < 1e-9);
        assert!((middle.orientation.length() - 1.0).abs() < 1e-12);
        let angle_to = |q: glam::DQuat| from.orientation.angle_between(q);
        assert!((angle_to(middle.orientation) - angle_to(to.orientation) / 2.0).abs() < 1e-9);
    }
}
