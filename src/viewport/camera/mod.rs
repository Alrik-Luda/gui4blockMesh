//! Orbit camera with a right-handed world, a rotation stored as a unit quaternion, and a
//! perspective or orthographic projection.
//!
//! World convention: +X right, +Y up, +Z toward the viewer in the front view with Y up. Any
//! world axis can be the up axis ([`UpAxis`]): with Z up the front view looks along +Y with X
//! to the right, with X up it looks along +Z with Y to the right. The camera's own axes are X
//! to the right of the screen, Y up the screen and Z toward the viewer (from the target to the
//! eye). Its rotation is a unit quaternion, re-normalised after every change, so no angle
//! grows however long the user orbits. All maths is `f64`; conversion to `f32` happens only at
//! the screen boundary.

pub mod transition;

use glam::{DMat3, DQuat, DVec2, DVec3};
use text_src::labels;

/// Default distance from the camera to its orbit target, in model units.
pub const DEFAULT_CAMERA_DISTANCE: f64 = 5.0;
/// Default pixel scale of the perspective projection (focal length in pixels): about a 33°
/// view across a 600-pixel viewport, close to ParaView's 30°, so boxes keep their shape.
pub const DEFAULT_FOCAL_LENGTH_PX: f64 = 1000.0;
/// Elevation limit of the turntable orbit in radians; keeps the view upright (no pole flip).
pub const MAX_PITCH_RAD: f64 = 89.0 * std::f64::consts::PI / 180.0;
/// Smallest allowed orbit distance; models are in metres and may be millimetres across.
pub const MIN_CAMERA_DISTANCE: f64 = 1.0e-9;
/// Near-plane distance as a share of the orbit distance, so clipping works the same for a
/// model a millimetre across and for one a kilometre across (perspective only).
pub const NEAR_PLANE_FRACTION: f64 = 1.0e-3;
/// Free space kept around a fitted model, as a share of the half viewport size.
pub const FIT_MARGIN_FRACTION: f64 = 0.1;
/// Depth tolerance for "lies on the surface" tests, as a share of the depth (perspective)
/// or of the orbit distance (orthographic).
pub const DEPTH_TOLERANCE_FRACTION: f64 = 3.0e-3;

/// Named axis-aligned views, upright around the camera's up axis.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StandardView {
    /// Looking at the front (along -Z with Y up, along +Y with Z up, along +Z with X up).
    Front,
    /// The opposite of [`StandardView::Front`].
    Back,
    /// Looking at the right side.
    Right,
    /// The opposite of [`StandardView::Right`].
    Left,
    /// Looking down the up axis.
    Top,
    /// Looking up the up axis.
    Bottom,
}

impl StandardView {
    /// Every standard view.
    pub const ALL: [StandardView; 6] = [
        StandardView::Front,
        StandardView::Back,
        StandardView::Right,
        StandardView::Left,
        StandardView::Top,
        StandardView::Bottom,
    ];

    /// The name shown on the view cube and over a quad-view pane.
    pub fn label(self) -> &'static str {
        match self {
            StandardView::Front => text_src::label(labels::view::FRONT),
            StandardView::Back => text_src::label(labels::view::BACK),
            StandardView::Right => text_src::label(labels::view::RIGHT),
            StandardView::Left => text_src::label(labels::view::LEFT),
            StandardView::Top => text_src::label(labels::view::TOP),
            StandardView::Bottom => text_src::label(labels::view::BOTTOM),
        }
    }

    /// The rotation of this view in the Y-up frame.
    fn orientation_in_y_up_frame(self) -> DQuat {
        use std::f64::consts::{FRAC_PI_2, PI};
        match self {
            StandardView::Front => DQuat::IDENTITY,
            StandardView::Back => DQuat::from_rotation_y(PI),
            StandardView::Right => DQuat::from_rotation_y(FRAC_PI_2),
            StandardView::Left => DQuat::from_rotation_y(-FRAC_PI_2),
            StandardView::Top => DQuat::from_rotation_x(-FRAC_PI_2),
            StandardView::Bottom => DQuat::from_rotation_x(FRAC_PI_2),
        }
    }

    /// The camera rotation of this view, upright around `up_axis`.
    pub fn orientation(self, up_axis: UpAxis) -> DQuat {
        (up_axis.frame() * self.orientation_in_y_up_frame()).normalize()
    }

    /// The direction from the target to the eye in this view, around `up_axis`: the outward
    /// normal of the view cube face that shows this view's name.
    pub fn eye_direction(self, up_axis: UpAxis) -> DVec3 {
        self.orientation(up_axis) * DVec3::Z
    }
}

/// Which way a 90° turn of the view goes on screen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RollDirection {
    /// The scene turns clockwise on screen.
    Clockwise,
    /// The scene turns counter-clockwise on screen.
    CounterClockwise,
}

/// How the camera is projected onto the screen.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Projection {
    /// Nearer things look larger.
    #[default]
    Perspective,
    /// Sizes do not depend on depth; the scale is the perspective scale at the target.
    Orthographic,
}

/// The world axis that points up the screen in the standard views and the home view.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum UpAxis {
    /// +X up.
    X,
    /// +Y up (the default).
    #[default]
    Y,
    /// +Z up, common in CFD.
    Z,
}

impl UpAxis {
    /// The axis as a world vector.
    pub fn vector(self) -> DVec3 {
        match self {
            UpAxis::X => DVec3::X,
            UpAxis::Y => DVec3::Y,
            UpAxis::Z => DVec3::Z,
        }
    }

    /// The axis name: `X`, `Y` or `Z`.
    pub fn label(self) -> &'static str {
        match self {
            UpAxis::X => text_src::label(labels::view::X),
            UpAxis::Y => text_src::label(labels::view::Y),
            UpAxis::Z => text_src::label(labels::view::Z),
        }
    }

    /// The rotation from the Y-up frame to this axis's frame: the camera axes of the Y-up
    /// front view (X right, Y up, Z toward the viewer) become the world axes of this frame's
    /// front view. Y up: X, Y, Z; Z up: X, Z, -Y; X up: Y, X, -Z.
    fn frame(self) -> DQuat {
        let (right, up, toward_viewer) = match self {
            UpAxis::X => (DVec3::Y, DVec3::X, -DVec3::Z),
            UpAxis::Y => (DVec3::X, DVec3::Y, DVec3::Z),
            UpAxis::Z => (DVec3::X, DVec3::Z, -DVec3::Y),
        };
        DQuat::from_mat3(&DMat3::from_cols(right, up, toward_viewer)).normalize()
    }
}

/// How dragging orbits the camera.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum OrbitMode {
    /// Free rotation in every direction (the default: nobody knows which axis a user's model
    /// has up).
    #[default]
    Trackball,
    /// Turntable around a world axis: the view stays upright with that axis up.
    Turntable(UpAxis),
}

impl OrbitMode {
    /// Every mode, in the order the cycle visits them.
    pub const ALL: [OrbitMode; 4] = [
        OrbitMode::Trackball,
        OrbitMode::Turntable(UpAxis::X),
        OrbitMode::Turntable(UpAxis::Y),
        OrbitMode::Turntable(UpAxis::Z),
    ];

    /// The next mode in the cycle: trackball, then turntable with X, Y and Z up.
    pub fn next(self) -> Self {
        let index = Self::ALL.iter().position(|m| *m == self).unwrap_or(0);
        Self::ALL[(index + 1) % Self::ALL.len()]
    }

    /// The name shown in the menu, notices and the status bar.
    pub fn label(self) -> &'static str {
        match self {
            OrbitMode::Trackball => text_src::label(labels::view::TRACKBALL),
            OrbitMode::Turntable(UpAxis::X) => text_src::label(labels::view::TURNTABLE_X_UP),
            OrbitMode::Turntable(UpAxis::Y) => text_src::label(labels::view::TURNTABLE_Y_UP),
            OrbitMode::Turntable(UpAxis::Z) => text_src::label(labels::view::TURNTABLE_Z_UP),
        }
    }

    /// The axis a turntable keeps upright; `None` for the trackball.
    pub fn turntable_axis(self) -> Option<UpAxis> {
        match self {
            OrbitMode::Trackball => None,
            OrbitMode::Turntable(axis) => Some(axis),
        }
    }
}

/// Orthonormal camera basis expressed in world coordinates.
#[derive(Clone, Copy, Debug)]
pub struct CameraBasis {
    /// Screen-right direction.
    pub right: DVec3,
    /// Screen-up direction.
    pub up: DVec3,
    /// Viewing direction (from the eye toward the target).
    pub forward: DVec3,
}

/// Orbit camera state: a target point, a distance, a rotation, a projection and the way it
/// orbits.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CameraState {
    /// World-space point the camera orbits around and looks at.
    pub world_target: DVec3,
    /// Eye distance from the target; in orthographic it sets the scale (the perspective scale
    /// at the target), so switching projection keeps the framing.
    pub distance: f64,
    /// Rotation from the camera's own axes to the world, a unit quaternion.
    pub orientation: DQuat,
    /// Perspective or orthographic.
    pub projection: Projection,
    /// How dragging orbits.
    pub orbit_mode: OrbitMode,
    /// The world axis up the screen in the standard views and the home view. A turntable
    /// mode sets it to its own axis; the trackball keeps the last one (Y until the user picks
    /// a turntable).
    pub up_axis: UpAxis,
}

impl Default for CameraState {
    fn default() -> Self {
        Self::home()
    }
}

/// The rotation for a turntable view at `yaw` around the vertical and `pitch` above the
/// horizon, in the Y-up frame (yaw 0, pitch 0 is the front view).
pub fn orientation_from_angles(yaw_rad: f64, pitch_rad: f64) -> DQuat {
    DQuat::from_rotation_y(yaw_rad) * DQuat::from_rotation_x(-pitch_rad)
}

impl CameraState {
    /// Isometric-style home view of the unit-scale scene (`H`): trackball, Y up.
    pub fn home() -> Self {
        Self::home_for(OrbitMode::default(), UpAxis::default())
    }

    /// The home view for an orbit mode, upright around `up_axis` (a turntable mode uses its
    /// own axis instead).
    pub fn home_for(orbit_mode: OrbitMode, up_axis: UpAxis) -> Self {
        let up_axis = orbit_mode.turntable_axis().unwrap_or(up_axis);
        Self {
            world_target: DVec3::ZERO,
            distance: DEFAULT_CAMERA_DISTANCE,
            orientation: (up_axis.frame()
                * orientation_from_angles(35.0_f64.to_radians(), 25.0_f64.to_radians()))
            .normalize(),
            projection: Projection::Perspective,
            orbit_mode,
            up_axis,
        }
    }

    /// Turns the camera to look at `view`, upright around its up axis, keeping the target and
    /// distance.
    pub fn set_standard_view(&mut self, view: StandardView) {
        self.orientation = view.orientation(self.up_axis);
    }

    /// Turns the camera to look at the target from `eye_direction` (from the target toward
    /// the eye), upright around its up axis, keeping the target and distance. Looking along
    /// the up axis gives the top or bottom view. Used by the view cube's faces, edges and
    /// corners.
    pub fn set_view_from(&mut self, eye_direction: DVec3) {
        let Some(back) = eye_direction.try_normalize() else {
            return;
        };
        let up_axis = self.up_axis.vector();
        let up = up_axis - back * up_axis.dot(back);
        if up.length() < 1.0e-9 {
            let view = if back.dot(up_axis) > 0.0 {
                StandardView::Top
            } else {
                StandardView::Bottom
            };
            self.set_standard_view(view);
            return;
        }
        let up = up.normalize();
        let right = up.cross(back);
        self.orientation = DQuat::from_mat3(&DMat3::from_cols(right, up, back)).normalize();
    }

    /// Turns the camera so screen right, screen up and the way toward the eye are `right`,
    /// `up` and `back` (unit, at right angles): a view onto a plane, such as the work plane.
    pub fn set_view_axes(&mut self, right: DVec3, up: DVec3, back: DVec3) {
        self.orientation = DQuat::from_mat3(&DMat3::from_cols(right, up, back)).normalize();
    }

    /// The standard view whose viewing direction the camera has (whatever its turn about
    /// that direction), if any.
    pub fn standard_view_facing(&self) -> Option<StandardView> {
        let eye = self.compute_eye_direction();
        StandardView::ALL
            .into_iter()
            .find(|view| view.eye_direction(self.up_axis).dot(eye) > 1.0 - 1.0e-9)
    }

    /// Turns the view a quarter turn about its viewing direction.
    pub fn roll_quarter(&mut self, direction: RollDirection) {
        let angle = match direction {
            RollDirection::Clockwise => std::f64::consts::FRAC_PI_2,
            RollDirection::CounterClockwise => -std::f64::consts::FRAC_PI_2,
        };
        self.roll(angle);
    }

    /// Switches how dragging orbits; a turntable mode makes its axis the up axis and stands
    /// the view upright around it. The trackball keeps the up axis it had.
    pub fn set_orbit_mode(&mut self, orbit_mode: OrbitMode) {
        self.orbit_mode = orbit_mode;
        if let Some(axis) = orbit_mode.turntable_axis() {
            self.up_axis = axis;
        }
        self.level();
    }

    /// Makes `axis` the up axis and stands the view upright around it, looking from where it
    /// looked. A turntable turns about the new axis from now on.
    pub fn set_up_axis(&mut self, axis: UpAxis) {
        if let OrbitMode::Turntable(_) = self.orbit_mode {
            self.orbit_mode = OrbitMode::Turntable(axis);
        }
        self.up_axis = axis;
        self.set_view_from(self.compute_eye_direction());
    }

    /// Unit vector from the target to the eye.
    pub fn compute_eye_direction(&self) -> DVec3 {
        self.orientation * DVec3::Z
    }

    /// World-space eye position.
    pub fn compute_eye_position(&self) -> DVec3 {
        self.world_target + self.compute_eye_direction() * self.distance
    }

    /// Orthonormal right-handed basis: the camera's own axes in world coordinates.
    pub fn compute_basis(&self) -> CameraBasis {
        CameraBasis {
            right: self.orientation * DVec3::X,
            up: self.orientation * DVec3::Y,
            forward: -(self.orientation * DVec3::Z),
        }
    }

    /// The elevation of the eye above the horizon of `up_axis`, in radians.
    fn elevation(&self, up_axis: DVec3) -> f64 {
        self.compute_eye_direction()
            .dot(up_axis)
            .clamp(-1.0, 1.0)
            .asin()
    }

    /// For a turntable mode: turns the camera about its viewing direction so screen-right is
    /// horizontal and the up axis points up the screen. Removes rounding drift, and stands a
    /// view upright after the trackball. Looking straight along the up axis, nothing changes.
    fn level(&mut self) {
        let Some(up_axis) = self.orbit_mode.turntable_axis().map(UpAxis::vector) else {
            self.orientation = self.orientation.normalize();
            return;
        };
        let back = -self.compute_basis().forward;
        let right = up_axis.cross(back);
        if right.length() < 1.0e-9 {
            self.orientation = self.orientation.normalize();
            return;
        }
        let right = right.normalize();
        let up = back.cross(right);
        self.orientation = DQuat::from_mat3(&DMat3::from_cols(right, up, back)).normalize();
    }

    /// Orbits around the target; `delta_px` is the mouse movement in pixels.
    ///
    /// Turntable: dragging right turns the scene with the cursor around the up axis, dragging
    /// down raises the eye, which stays within [`MAX_PITCH_RAD`] of the horizon. Trackball:
    /// the scene turns about the screen axis across the drag, in every direction.
    pub fn orbit(&mut self, delta_px: DVec2, radians_per_px: f64) {
        match self.orbit_mode {
            OrbitMode::Trackball => {
                let axis = DVec3::new(-delta_px.y, -delta_px.x, 0.0);
                let length = axis.length();
                if length > 0.0 {
                    self.orientation = (self.orientation
                        * DQuat::from_axis_angle(axis / length, length * radians_per_px))
                    .normalize();
                }
            }
            OrbitMode::Turntable(axis) => {
                let up_axis = axis.vector();
                self.orientation = DQuat::from_axis_angle(up_axis, -delta_px.x * radians_per_px)
                    * self.orientation;
                let elevation = self.elevation(up_axis);
                let (lowest, highest) =
                    (elevation.min(-MAX_PITCH_RAD), elevation.max(MAX_PITCH_RAD));
                let raised = (elevation + delta_px.y * radians_per_px).clamp(lowest, highest);
                self.orientation *= DQuat::from_rotation_x(-(raised - elevation));
                self.level();
            }
        }
    }

    /// Turns the view about its viewing direction by `angle_rad`. Positive turns the camera
    /// counter-clockwise, so the scene turns clockwise on screen.
    pub fn roll(&mut self, angle_rad: f64) {
        self.orientation = (self.orientation * DQuat::from_rotation_z(angle_rad)).normalize();
    }

    /// Pans the target in the view plane; speed scales with the distance and focal length.
    pub fn pan(&mut self, delta_px: DVec2, focal_length_px: f64) {
        let basis = self.compute_basis();
        let world_per_px = self.distance / focal_length_px;
        self.world_target += (-basis.right * delta_px.x + basis.up * delta_px.y) * world_per_px;
    }

    /// Zooms by `factor` (< 1 closer) about `point`: the view scales around it, so `point`
    /// keeps its place on screen in either projection (in perspective the eye moves straight
    /// toward it). The target moves with the zoom.
    pub fn zoom_about(&mut self, point: DVec3, factor: f64) {
        let factor = factor.max(MIN_CAMERA_DISTANCE / self.distance);
        self.world_target = point + (self.world_target - point) * factor;
        self.distance *= factor;
    }

    /// Flies along the viewing direction: the eye and the target move together, so the
    /// distance between them (and with it the near plane and the zoom) stays the same.
    /// `forward_px` > 0 moves forward; each pixel moves `distance_per_px` times the current
    /// distance.
    pub fn fly(&mut self, forward_px: f64, distance_per_px: f64) {
        let forward = self.compute_basis().forward;
        self.world_target += forward * (forward_px * distance_per_px * self.distance);
    }

    /// Orbits like [`Self::orbit`], but around `pivot` instead of the target: the camera
    /// turns rigidly about the pivot, so the pivot keeps its place on screen and the view
    /// does not jump when the pivot is not in the middle.
    pub fn orbit_about(&mut self, pivot: DVec3, delta_px: DVec2, radians_per_px: f64) {
        let before = self.compute_basis();
        self.orbit(delta_px, radians_per_px);
        let after = self.compute_basis();
        let offset = self.world_target - pivot;
        let in_old_frame = DVec3::new(
            offset.dot(before.right),
            offset.dot(before.up),
            offset.dot(before.forward),
        );
        self.world_target = pivot
            + after.right * in_old_frame.x
            + after.up * in_old_frame.y
            + after.forward * in_old_frame.z;
    }

    /// View depth from the eye below which geometry is clipped: a small share of the
    /// distance in perspective; nothing is clipped in orthographic (minus infinity).
    pub fn near_plane(&self) -> f64 {
        match self.projection {
            Projection::Perspective => self.distance * NEAR_PLANE_FRACTION,
            Projection::Orthographic => f64::NEG_INFINITY,
        }
    }

    /// A value that grows toward the viewer and is linear across a projected triangle, for
    /// depth tests: `1/z` in perspective, `-z` in orthographic.
    pub fn depth_key(&self, view_point: DVec3) -> f64 {
        match self.projection {
            Projection::Perspective => 1.0 / view_point.z,
            Projection::Orthographic => -view_point.z,
        }
    }

    /// How far apart two depth keys near `key` may be and still count as the same surface.
    pub fn depth_key_tolerance(&self, key: f64) -> f64 {
        match self.projection {
            Projection::Perspective => key.abs() * DEPTH_TOLERANCE_FRACTION,
            Projection::Orthographic => self.distance * DEPTH_TOLERANCE_FRACTION,
        }
    }

    /// The view depth that has `key` as its [`Self::depth_key`].
    pub fn depth_of_key(&self, key: f64) -> f64 {
        match self.projection {
            Projection::Perspective => 1.0 / key,
            Projection::Orthographic => -key,
        }
    }

    /// Pixels per metre at view depth `z`.
    fn scale_at(&self, z: f64, focal_length_px: f64) -> f64 {
        match self.projection {
            Projection::Perspective => focal_length_px / z,
            Projection::Orthographic => focal_length_px / self.distance,
        }
    }

    /// Moves the camera so a sphere at `world_centre` with `radius` fills the viewport,
    /// keeping the view direction. `viewport_size_px` is the viewport's width and height.
    pub fn fit_sphere(
        &mut self,
        world_centre: DVec3,
        radius: f64,
        viewport_size_px: DVec2,
        focal_length_px: f64,
    ) {
        let half_size_px = viewport_size_px.min_element().max(1.0) / 2.0;
        let usable_px = half_size_px * (1.0 - FIT_MARGIN_FRACTION);
        let half_angle = (usable_px / focal_length_px).atan();
        self.world_target = world_centre;
        self.distance = match self.projection {
            Projection::Perspective => radius.max(f64::MIN_POSITIVE) / half_angle.sin(),
            Projection::Orthographic => radius.max(f64::MIN_POSITIVE) * focal_length_px / usable_px,
        }
        .max(MIN_CAMERA_DISTANCE);
    }

    /// Moves the camera so every point fits into the viewport as seen from the current view
    /// direction, looking at the middle of their box. Tighter than [`Self::fit_sphere`] for long
    /// or flat models, because depth does not need to fit on screen.
    pub fn fit_points(
        &mut self,
        world_points: &[DVec3],
        viewport_size_px: DVec2,
        focal_length_px: f64,
    ) {
        let Some((min, max)) = super::bounds_of(world_points.iter().copied()) else {
            return;
        };
        let centre = (min + max) / 2.0;
        let basis = self.compute_basis();
        let usable = viewport_size_px.max(DVec2::ONE) / 2.0 * (1.0 - FIT_MARGIN_FRACTION);
        let (tan_x, tan_y) = (usable.x / focal_length_px, usable.y / focal_length_px);
        // Perspective: a point at offset (x, y, z) from the target (z away from the eye) is on
        // screen when |x| / (distance + z) <= tan_x, and the same for y. Orthographic: when
        // |x| / distance <= tan_x, whatever its depth.
        let mut distance = MIN_CAMERA_DISTANCE;
        for point in world_points {
            let offset = *point - centre;
            let depth = match self.projection {
                Projection::Perspective => offset.dot(basis.forward),
                Projection::Orthographic => 0.0,
            };
            distance = distance
                .max(offset.dot(basis.right).abs() / tan_x - depth)
                .max(offset.dot(basis.up).abs() / tan_y - depth);
        }
        // A model that is a single point (or seen exactly edge-on) still gets a distance.
        if distance <= MIN_CAMERA_DISTANCE {
            distance = (max - min).length().max(1.0);
        }
        self.world_target = centre;
        self.distance = distance;
    }

    /// Transforms a world point to view space: x right, y up, z along the viewing direction,
    /// with z measured from the eye (so points in front of it have `z > 0`).
    pub fn world_to_view(&self, world_point: DVec3) -> DVec3 {
        self.world_to_view_in(&self.compute_basis(), world_point)
    }

    /// [`Self::world_to_view`] with the basis computed once by the caller, for drawing many
    /// points per frame.
    pub fn world_to_view_in(&self, basis: &CameraBasis, world_point: DVec3) -> DVec3 {
        let offset = world_point - self.world_target;
        DVec3::new(
            offset.dot(basis.right),
            offset.dot(basis.up),
            offset.dot(basis.forward) + self.distance,
        )
    }

    /// Projects a view-space point to screen pixels relative to `screen_center`.
    ///
    /// Screen Y grows downward, so view +Y maps to a smaller screen Y.
    /// Returns `None` when the point is behind the near plane (perspective only).
    pub fn project_view_to_screen(
        &self,
        view_point: DVec3,
        screen_center: DVec2,
        focal_length_px: f64,
    ) -> Option<DVec2> {
        if view_point.z < self.near_plane() {
            return None;
        }
        let scale = self.scale_at(view_point.z, focal_length_px);
        Some(DVec2::new(
            screen_center.x + view_point.x * scale,
            screen_center.y - view_point.y * scale,
        ))
    }

    /// Convenience: world point straight to screen pixels.
    pub fn project_world_to_screen(
        &self,
        world_point: DVec3,
        screen_center: DVec2,
        focal_length_px: f64,
    ) -> Option<DVec2> {
        self.project_view_to_screen(
            self.world_to_view(world_point),
            screen_center,
            focal_length_px,
        )
    }

    /// The ray of the points that show at `screen`: its origin on the near plane (at the eye
    /// in orthographic) and its unit direction (from the eye in perspective, along the view in orthographic). Where
    /// it meets the model is what the cursor points at.
    pub fn ray_through(
        &self,
        screen: DVec2,
        screen_center: DVec2,
        focal_length_px: f64,
    ) -> (DVec3, DVec3) {
        let start = match self.projection {
            Projection::Perspective => self.near_plane(),
            Projection::Orthographic => 0.0,
        };
        let origin = self.unproject(screen, screen_center, focal_length_px, start);
        let farther = self.unproject(
            screen,
            screen_center,
            focal_length_px,
            start + self.distance.max(1e-9),
        );
        (origin, (farther - origin).normalize())
    }

    /// The world point at view depth `view_z` that projects to `screen` (the inverse of
    /// [`Self::project_view_to_screen`]).
    pub fn unproject(
        &self,
        screen: DVec2,
        screen_center: DVec2,
        focal_length_px: f64,
        view_z: f64,
    ) -> DVec3 {
        let basis = self.compute_basis();
        let scale = self.scale_at(view_z, focal_length_px);
        let x = (screen.x - screen_center.x) / scale;
        let y = -(screen.y - screen_center.y) / scale;
        self.compute_eye_position() + basis.right * x + basis.up * y + basis.forward * view_z
    }
}

#[cfg(test)]
mod tests {

    #[test]
    fn a_new_up_axis_stands_the_view_upright_and_keeps_where_it_looks_from() {
        let mut camera = CameraState::home();
        let eye = camera.compute_eye_direction();
        camera.set_up_axis(UpAxis::Z);
        assert_eq!(camera.up_axis, UpAxis::Z);
        assert_eq!(camera.orbit_mode, OrbitMode::Trackball);
        assert!(camera.compute_eye_direction().distance(eye) < 1e-9);
        // Upright: the screen's right runs level (no Z in it), and Z points up the screen.
        let basis = camera.compute_basis();
        assert!(basis.right.z.abs() < 1e-9 && basis.up.z > 0.0, "{basis:?}");
        // A turntable turns about the new axis.
        camera.set_orbit_mode(OrbitMode::Turntable(UpAxis::Y));
        camera.set_up_axis(UpAxis::X);
        assert_eq!(camera.orbit_mode, OrbitMode::Turntable(UpAxis::X));
    }

    use super::*;

    const CENTER: DVec2 = DVec2::new(100.0, 100.0);

    #[test]
    fn the_ray_through_a_point_on_screen_passes_the_world_point_shown_there() {
        for projection in [Projection::Perspective, Projection::Orthographic] {
            let mut camera = CameraState::home();
            camera.projection = projection;
            let world = DVec3::new(0.3, -0.2, 0.4);
            let screen = camera
                .project_world_to_screen(world, CENTER, DEFAULT_FOCAL_LENGTH_PX)
                .unwrap();
            let (origin, direction) = camera.ray_through(screen, CENTER, DEFAULT_FOCAL_LENGTH_PX);
            assert!((direction.length() - 1.0).abs() < 1e-9);
            let along = (world - origin).dot(direction);
            let nearest = origin + direction * along;
            assert!(nearest.distance(world) < 1e-6, "{projection:?}");
        }
    }

    use crate::test_support::front_camera;

    fn close(a: DVec3, b: DVec3) -> bool {
        (a - b).length() < 1e-9
    }

    #[test]
    fn front_view_basis_is_x_right_y_up_z_toward_viewer() {
        let basis = front_camera().compute_basis();
        assert!(close(basis.right, DVec3::X));
        assert!(close(basis.up, DVec3::Y));
        assert!(close(basis.forward, -DVec3::Z));
    }

    #[test]
    fn standard_views_follow_the_up_axis_of_the_orbit_mode() {
        let mut camera = CameraState::home_for(OrbitMode::Turntable(UpAxis::Z), UpAxis::Y);
        camera.set_standard_view(StandardView::Front);
        let basis = camera.compute_basis();
        assert!(close(basis.forward, DVec3::Y) && close(basis.up, DVec3::Z));
        assert!(close(basis.right, DVec3::X));
        camera.set_standard_view(StandardView::Top);
        let basis = camera.compute_basis();
        assert!(close(basis.forward, -DVec3::Z) && close(basis.up, DVec3::Y));
        camera.set_orbit_mode(OrbitMode::Turntable(UpAxis::Y));
        camera.set_standard_view(StandardView::Top);
        let basis = camera.compute_basis();
        assert!(close(basis.forward, -DVec3::Y) && close(basis.up, -DVec3::Z));
        for (view, opposite) in [
            (StandardView::Front, StandardView::Back),
            (StandardView::Right, StandardView::Left),
            (StandardView::Top, StandardView::Bottom),
        ] {
            camera.set_standard_view(view);
            let forward = camera.compute_basis().forward;
            camera.set_standard_view(opposite);
            assert!(close(camera.compute_basis().forward, -forward));
        }
    }

    #[test]
    fn every_up_axis_gives_a_right_handed_upright_front_view() {
        for (axis, right, forward) in [
            (UpAxis::X, DVec3::Y, DVec3::Z),
            (UpAxis::Y, DVec3::X, -DVec3::Z),
            (UpAxis::Z, DVec3::X, DVec3::Y),
        ] {
            let mut camera = CameraState::home_for(OrbitMode::Trackball, axis);
            camera.set_standard_view(StandardView::Front);
            let basis = camera.compute_basis();
            assert!(close(basis.up, axis.vector()), "{axis:?}");
            assert!(
                close(basis.right, right) && close(basis.forward, forward),
                "{axis:?}"
            );
            camera.set_standard_view(StandardView::Top);
            assert!(
                close(camera.compute_basis().forward, -axis.vector()),
                "{axis:?}"
            );
        }
    }

    #[test]
    fn a_view_from_a_face_direction_is_that_standard_view() {
        for axis in [UpAxis::X, UpAxis::Y, UpAxis::Z] {
            for view in StandardView::ALL {
                let mut camera = CameraState::home_for(OrbitMode::Trackball, axis);
                camera.set_view_from(view.eye_direction(axis));
                let mut standard = camera;
                standard.set_standard_view(view);
                assert!(
                    camera.orientation.dot(standard.orientation).abs() > 1.0 - 1e-12,
                    "{axis:?} {view:?}"
                );
                assert_eq!(camera.standard_view_facing(), Some(view));
            }
        }
    }

    #[test]
    fn a_view_from_a_corner_is_upright_and_looks_at_the_target() {
        let mut camera = CameraState::home_for(OrbitMode::Trackball, UpAxis::Z);
        camera.set_view_from(DVec3::new(1.0, -1.0, 1.0));
        let basis = camera.compute_basis();
        assert!(close(
            basis.forward,
            -DVec3::new(1.0, -1.0, 1.0).normalize()
        ));
        assert!(
            basis.right.dot(DVec3::Z).abs() < 1e-12,
            "right stays horizontal"
        );
        assert!(basis.up.dot(DVec3::Z) > 0.0);
        assert_eq!(camera.standard_view_facing(), None);
    }

    #[test]
    fn a_quarter_turn_keeps_the_viewing_direction() {
        let mut camera = front_camera();
        camera.roll_quarter(RollDirection::Clockwise);
        let basis = camera.compute_basis();
        assert!(close(basis.forward, -DVec3::Z));
        assert!(
            close(basis.right, DVec3::Y),
            "world +Y turned clockwise, from up to right"
        );
        assert_eq!(camera.standard_view_facing(), Some(StandardView::Front));
        camera.roll_quarter(RollDirection::CounterClockwise);
        assert!(close(camera.compute_basis().up, DVec3::Y));
    }

    #[test]
    fn the_trackball_keeps_the_up_axis_of_the_last_turntable() {
        let mut camera = CameraState::home();
        assert_eq!(
            camera.orbit_mode,
            OrbitMode::Trackball,
            "trackball by default"
        );
        assert_eq!(
            camera.up_axis,
            UpAxis::Y,
            "Y up until the user picks a turntable"
        );
        camera.set_orbit_mode(OrbitMode::Turntable(UpAxis::Z));
        camera.set_orbit_mode(OrbitMode::Trackball);
        assert_eq!(camera.up_axis, UpAxis::Z);
        camera.set_standard_view(StandardView::Front);
        assert!(close(camera.compute_basis().up, DVec3::Z));
        let cycle: Vec<OrbitMode> =
            std::iter::successors(Some(OrbitMode::Trackball), |m| Some(m.next()))
                .take(5)
                .collect();
        assert_eq!(&cycle[..4], &OrbitMode::ALL);
        assert_eq!(cycle[4], OrbitMode::Trackball);
    }

    #[test]
    fn angles_of_older_saved_views_give_the_same_camera_as_before() {
        let (yaw, pitch) = (0.7_f64, 0.3_f64);
        let camera = CameraState {
            orientation: orientation_from_angles(yaw, pitch),
            ..CameraState::home()
        };
        let expected_eye = DVec3::new(
            pitch.cos() * yaw.sin(),
            pitch.sin(),
            pitch.cos() * yaw.cos(),
        );
        assert!(close(camera.compute_eye_direction(), expected_eye));
        let basis = camera.compute_basis();
        let expected_right = (-expected_eye).cross(DVec3::Y).normalize();
        assert!(close(basis.right, expected_right));
    }

    #[test]
    fn front_view_draws_world_plus_y_upward_on_screen() {
        let camera = front_camera();
        let origin = camera
            .project_world_to_screen(DVec3::ZERO, CENTER, 400.0)
            .unwrap();
        let above = camera
            .project_world_to_screen(DVec3::Y, CENTER, 400.0)
            .unwrap();
        let right = camera
            .project_world_to_screen(DVec3::X, CENTER, 400.0)
            .unwrap();
        assert!(above.y < origin.y, "world +Y must have a smaller screen Y");
        assert!(right.x > origin.x, "world +X must be to the right");
    }

    #[test]
    fn points_nearer_to_the_viewer_look_larger_only_in_perspective() {
        let mut camera = front_camera();
        let near_and_far = |camera: &CameraState| {
            let near = camera.project_world_to_screen(DVec3::new(1.0, 0.0, 1.0), CENTER, 400.0);
            let far = camera.project_world_to_screen(DVec3::new(1.0, 0.0, -1.0), CENTER, 400.0);
            (near.unwrap().x - CENTER.x, far.unwrap().x - CENTER.x)
        };
        let (near, far) = near_and_far(&camera);
        assert!(near > far);
        camera.projection = Projection::Orthographic;
        let (near, far) = near_and_far(&camera);
        assert!((near - far).abs() < 1e-9);
    }

    #[test]
    fn switching_projection_keeps_the_framing_at_the_target() {
        let mut camera = CameraState::home();
        camera.world_target = DVec3::new(1.0, 2.0, 3.0);
        let basis = camera.compute_basis();
        let on_target_plane = camera.world_target + basis.right * 0.7 - basis.up * 0.4;
        let in_perspective = camera.project_world_to_screen(on_target_plane, CENTER, 1000.0);
        camera.projection = Projection::Orthographic;
        let in_orthographic = camera.project_world_to_screen(on_target_plane, CENTER, 1000.0);
        assert!(in_perspective.unwrap().distance(in_orthographic.unwrap()) < 1e-9);
    }

    #[test]
    fn orthographic_shows_what_is_behind_the_eye_and_perspective_clips_it() {
        let mut camera = front_camera();
        let behind = DVec3::new(0.0, 0.0, 6.0);
        assert!(
            camera
                .project_world_to_screen(behind, CENTER, 400.0)
                .is_none()
        );
        camera.projection = Projection::Orthographic;
        assert!(
            camera
                .project_world_to_screen(behind, CENTER, 400.0)
                .is_some()
        );
    }

    #[test]
    fn the_basis_stays_orthonormal_however_long_the_trackball_turns() {
        let mut camera = CameraState {
            orbit_mode: OrbitMode::Trackball,
            ..CameraState::home()
        };
        for k in 0..20_000 {
            let s = k as f64 * 0.37;
            camera.orbit(DVec2::new(s.sin() * 9.0, (s * 1.3).cos() * 7.0), 0.005);
        }
        assert!(
            (camera.orientation.length() - 1.0).abs() < 1e-12,
            "no build-up"
        );
        let b = camera.compute_basis();
        assert!((b.right.length() - 1.0).abs() < 1e-12);
        assert!(b.right.dot(b.up).abs() < 1e-12);
        assert!((b.right.cross(b.up) + b.forward).length() < 1e-12);
    }

    #[test]
    fn the_turntable_keeps_the_view_upright_and_below_the_pole() {
        for axis in [UpAxis::X, UpAxis::Y, UpAxis::Z] {
            let mut camera = CameraState::home_for(OrbitMode::Turntable(axis), UpAxis::Y);
            let up_axis = axis.vector();
            for k in 0..5_000 {
                let s = k as f64 * 0.41;
                camera.orbit(DVec2::new(s.sin() * 30.0, s.cos() * 25.0), 0.005);
                let b = camera.compute_basis();
                assert!(b.right.dot(up_axis).abs() < 1e-9, "right stays horizontal");
                assert!(b.up.dot(up_axis) >= -1e-9, "never upside down");
            }
            camera.orbit(DVec2::new(0.0, 1.0e6), 0.005);
            assert!((camera.elevation(up_axis) - MAX_PITCH_RAD).abs() < 1e-9);
        }
    }

    #[test]
    fn a_turntable_mode_stands_a_rolled_view_upright() {
        let mut camera = CameraState {
            orbit_mode: OrbitMode::Trackball,
            ..CameraState::home()
        };
        camera.orbit(DVec2::new(40.0, 90.0), 0.01);
        camera.roll(0.8);
        camera.set_orbit_mode(OrbitMode::Turntable(UpAxis::Y));
        let b = camera.compute_basis();
        assert!(b.right.dot(DVec3::Y).abs() < 1e-9 && b.up.dot(DVec3::Y) > 0.0);
    }

    #[test]
    fn switching_to_a_turntable_keeps_the_viewing_direction() {
        for axis in [UpAxis::X, UpAxis::Y, UpAxis::Z] {
            let mut camera = CameraState::home();
            camera.roll(0.4);
            let forward = camera.compute_basis().forward;
            camera.set_orbit_mode(OrbitMode::Turntable(axis));
            let basis = camera.compute_basis();
            assert!(close(basis.forward, forward), "{axis:?}");
            assert!(basis.right.dot(axis.vector()).abs() < 1e-12, "{axis:?}");
            assert!(basis.up.dot(axis.vector()) > 0.0, "{axis:?}");
        }
    }

    #[test]
    fn flying_moves_eye_and_target_together_along_the_view() {
        let mut camera = CameraState::home();
        camera.distance = 2.0;
        let (eye, target) = (camera.compute_eye_position(), camera.world_target);
        let forward = camera.compute_basis().forward;
        camera.fly(100.0, 0.005);
        assert!((camera.distance - 2.0).abs() < 1e-12, "zoom unchanged");
        let moved = camera.compute_eye_position() - eye;
        assert!(
            close(moved, forward * 1.0),
            "100 px at 0.5 % = one distance"
        );
        assert!(close(camera.world_target - target, moved));
    }

    #[test]
    fn orbiting_about_a_pivot_keeps_it_in_place_on_screen() {
        for orbit_mode in [OrbitMode::Turntable(UpAxis::Y), OrbitMode::Trackball] {
            let mut camera = CameraState::home_for(orbit_mode, UpAxis::Y);
            let pivot = camera.world_target + DVec3::new(0.7, -0.2, 0.4);
            let before = camera
                .project_world_to_screen(pivot, CENTER, 1000.0)
                .unwrap();
            let eye_to_pivot = camera.compute_eye_position().distance(pivot);
            camera.orbit_about(pivot, DVec2::new(37.0, -21.0), 0.005);
            let after = camera
                .project_world_to_screen(pivot, CENTER, 1000.0)
                .unwrap();
            assert!(before.distance(after) < 1e-9, "{before} -> {after}");
            assert!((camera.compute_eye_position().distance(pivot) - eye_to_pivot).abs() < 1e-12);
        }
    }

    #[test]
    fn zooming_about_a_point_keeps_it_in_place_in_both_projections() {
        for projection in [Projection::Perspective, Projection::Orthographic] {
            let mut camera = CameraState {
                projection,
                ..CameraState::home()
            };
            let point = DVec3::new(0.6, 0.3, -0.2);
            let before = camera
                .project_world_to_screen(point, CENTER, 1000.0)
                .unwrap();
            camera.zoom_about(point, 0.5);
            let after = camera
                .project_world_to_screen(point, CENTER, 1000.0)
                .unwrap();
            assert!(
                before.distance(after) < 1e-9,
                "{projection:?}: {before} -> {after}"
            );
            assert!((camera.distance - DEFAULT_CAMERA_DISTANCE * 0.5).abs() < 1e-12);
        }
    }

    #[test]
    fn unprojecting_a_screen_point_gives_back_the_world_point() {
        for projection in [Projection::Perspective, Projection::Orthographic] {
            let camera = CameraState {
                projection,
                ..CameraState::home()
            };
            let world = DVec3::new(0.4, -0.3, 0.9);
            let view = camera.world_to_view(world);
            let screen = camera.project_view_to_screen(view, CENTER, 1000.0).unwrap();
            let back = camera.unproject(screen, CENTER, 1000.0, view.z);
            assert!(close(back, world), "{projection:?}: {back}");
            let key = camera.depth_key(view);
            assert!((camera.depth_of_key(key) - view.z).abs() < 1e-12);
        }
    }

    #[test]
    fn pan_speed_scales_with_distance() {
        let mut near = front_camera();
        near.distance = 1.0;
        let mut far = front_camera();
        far.distance = 10.0;
        near.pan(DVec2::new(10.0, 0.0), 400.0);
        far.pan(DVec2::new(10.0, 0.0), 400.0);
        assert!(far.world_target.length() > near.world_target.length() * 9.9);
    }

    #[test]
    fn a_fitted_sphere_lies_inside_the_viewport_at_any_scale() {
        let size = DVec2::new(800.0, 600.0);
        for projection in [Projection::Perspective, Projection::Orthographic] {
            for radius in [1.0e-4, 1.0, 5.0e3] {
                let mut camera = CameraState {
                    projection,
                    ..CameraState::home()
                };
                let centre = DVec3::new(3.0, -2.0, 1.0) * radius;
                camera.fit_sphere(centre, radius, size, DEFAULT_FOCAL_LENGTH_PX);
                let basis = camera.compute_basis();
                for direction in [basis.right, -basis.right, basis.up, -basis.up] {
                    let edge = camera
                        .project_world_to_screen(
                            centre + direction * radius,
                            size / 2.0,
                            DEFAULT_FOCAL_LENGTH_PX,
                        )
                        .unwrap();
                    assert!(edge.x > 0.0 && edge.x < size.x, "{radius}: {edge}");
                    assert!(edge.y > 0.0 && edge.y < size.y, "{radius}: {edge}");
                }
            }
        }
    }

    #[test]
    fn fitted_points_lie_inside_the_viewport_in_both_projections() {
        let size = DVec2::new(800.0, 600.0);
        let points: Vec<DVec3> = (0..8)
            .map(|i| {
                DVec3::new(
                    (i & 1) as f64 * 4.0,
                    (i >> 1 & 1) as f64,
                    (i >> 2) as f64 * 2.0,
                )
            })
            .collect();
        for projection in [Projection::Perspective, Projection::Orthographic] {
            let mut camera = CameraState {
                projection,
                ..CameraState::home()
            };
            camera.fit_points(&points, size, DEFAULT_FOCAL_LENGTH_PX);
            for point in &points {
                let s = camera
                    .project_world_to_screen(*point, size / 2.0, DEFAULT_FOCAL_LENGTH_PX)
                    .unwrap();
                assert!(
                    s.x >= 0.0 && s.x <= size.x && s.y >= 0.0 && s.y <= size.y,
                    "{s}"
                );
            }
        }
    }
}
