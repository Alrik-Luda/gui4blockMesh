//! The transform gizmo at the pivot of the move, rotate and scale tools.
//!
//! - Move: three axes with arrowheads, small squares for the planes between two axes and a
//!   disc at the centre for a free move.
//! - Scale: the same with square heads; the centre scales all three axes alike.
//! - Rotate: a quarter arc around each axis, in the quadrant facing the camera, with its
//!   arrowhead pointing the way a positive (right-handed) angle turns, and an outer ring for a
//!   turn about the view direction.
//!
//! The axes are world-aligned and drawn with an orthographic projection of the camera's
//! rotation at a fixed size on screen, like the view axes; an axis that points nearly at or
//! away from the viewer is faint and cannot be grabbed. Every handle stands for a lock
//! ([`GizmoHandle::constraint`]): grabbing it runs that drag under that lock.

use glam::DVec3;

use crate::editing::{Axis, TransformConstraint};
pub use crate::viewport::gizmos::axes::axis_colour;

/// The length of an axis of the gizmo on screen, in pixels.
pub const TRANSFORM_GIZMO_RADIUS_PX: f32 = 72.0;
/// How close the cursor must come to a handle to grab it, in pixels.
const GRAB_DISTANCE_PX: f32 = 7.0;
/// Share of the radius kept free around the centre before the axes start.
const AXIS_START_SHARE: f32 = 0.22;
/// Where the plane squares sit between their two axes, as shares of the radius.
const PLANE_SQUARE_SHARES: (f32, f32) = (0.32, 0.58);
/// Radius of the centre disc of move and scale, in pixels.
const CENTRE_RADIUS_PX: f32 = 9.0;
/// Radius of the rotation arcs, as a share of the radius.
const ARC_RADIUS_SHARE: f32 = 0.9;
/// Radius of the view ring of rotate, as a share of the radius.
const VIEW_RING_SHARE: f32 = 1.15;
/// Below this share of its full length on screen an axis is too foreshortened to grab.
const MIN_VISIBLE_SHARE: f32 = 0.2;
/// Line width of the handles, in pixels (hovered or grabbed handles are wider).
const HANDLE_WIDTH_PX: f32 = 2.2;
/// Samples along a rotation arc.
const ARC_SAMPLES: usize = 24;

/// Which tool the gizmo is drawn for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GizmoKind {
    /// Arrows: move.
    Move,
    /// Curved arrows: rotate.
    Rotate,
    /// Square heads: scale.
    Scale,
}

/// A part of the gizmo the cursor can grab.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GizmoHandle {
    /// The centre disc: a free move, or scaling all axes alike.
    Centre,
    /// An axis (move, scale) or the arc around it (rotate).
    Axis(Axis),
    /// The square for the plane perpendicular to this axis.
    Plane(Axis),
    /// The outer ring of rotate: a turn about the view direction.
    ViewRing,
}

impl GizmoHandle {
    /// The lock a drag on this handle runs under.
    pub fn constraint(self) -> TransformConstraint {
        match self {
            GizmoHandle::Centre | GizmoHandle::ViewRing => TransformConstraint::Free,
            GizmoHandle::Axis(axis) => TransformConstraint::Axis(axis),
            GizmoHandle::Plane(axis) => TransformConstraint::Plane(axis),
        }
    }
}

/// The shape of one handle on screen.
#[derive(Clone, Debug, PartialEq)]
enum HandleShape {
    /// An axis from `from` to `to` with an arrowhead (move) or a square head (scale).
    Axis { from: egui::Pos2, to: egui::Pos2 },
    /// A plane square.
    Quad([egui::Pos2; 4]),
    /// The centre disc.
    Disc(egui::Pos2),
    /// A rotation arc, its arrowhead at the last point.
    Arc(Vec<egui::Pos2>),
    /// The view ring.
    Ring { centre: egui::Pos2, radius: f32 },
}

/// The gizmo of one tool at one pivot in one pane, ready to draw and to grab.
#[derive(Clone, Debug)]
pub struct TransformGizmo {
    kind: GizmoKind,
    centre: egui::Pos2,
    /// The handles that can be grabbed, in the order they are tried (innermost first).
    handles: Vec<(GizmoHandle, HandleShape)>,
    /// Axes too foreshortened to grab, drawn faint: their tips.
    faint_axes: Vec<(Axis, egui::Pos2)>,
    /// The magnifier: 1 for the gizmo's own size.
    scale: f32,
}

/// The screen offset of world direction `direction` for a camera with these `right` and `up`
/// vectors, for a gizmo of `radius` pixels.
fn screen_offset(direction: DVec3, right: DVec3, up: DVec3, radius: f32) -> egui::Vec2 {
    egui::vec2(direction.dot(right) as f32, -direction.dot(up) as f32) * radius
}

/// The distance from `p` to the segment from `a` to `b`.
fn distance_to_segment(p: egui::Pos2, a: egui::Pos2, b: egui::Pos2) -> f32 {
    let along = b - a;
    let length_sq = along.length_sq();
    if length_sq <= f32::EPSILON {
        return p.distance(a);
    }
    let t = ((p - a).dot(along) / length_sq).clamp(0.0, 1.0);
    p.distance(a + along * t)
}

/// True if `p` lies inside the convex quad `corners` (either winding).
fn is_inside_quad(p: egui::Pos2, corners: &[egui::Pos2; 4]) -> bool {
    let sides: Vec<f32> = (0..4)
        .map(|i| {
            let (a, b) = (corners[i], corners[(i + 1) % 4]);
            (b - a).x * (p - a).y - (b - a).y * (p - a).x
        })
        .collect();
    sides.iter().all(|s| *s >= 0.0) || sides.iter().all(|s| *s <= 0.0)
}

/// The two axes after `axis` in right-handed order (x: y, z; y: z, x; z: x, y), so that
/// turning from the first toward the second is a positive turn about `axis`.
fn right_handed_pair(axis: Axis) -> (Axis, Axis) {
    match axis {
        Axis::X => (Axis::Y, Axis::Z),
        Axis::Y => (Axis::Z, Axis::X),
        Axis::Z => (Axis::X, Axis::Y),
    }
}

impl TransformGizmo {
    /// The gizmo of `kind` centred on `centre` (the pivot on screen) for a camera with the
    /// unit vectors `right`, `up` and `forward`, at its own size.
    pub fn new(
        kind: GizmoKind,
        centre: egui::Pos2,
        right: DVec3,
        up: DVec3,
        forward: DVec3,
    ) -> Self {
        Self::magnified(kind, centre, right, up, forward, 1.0)
    }

    /// [`Self::new`] magnified by `scale`: its size, its handles' thickness and how near the
    /// pointer must come to grab one.
    pub fn magnified(
        kind: GizmoKind,
        centre: egui::Pos2,
        right: DVec3,
        up: DVec3,
        forward: DVec3,
        scale: f32,
    ) -> Self {
        let gizmo_radius = TRANSFORM_GIZMO_RADIUS_PX * scale;
        let offset = |direction: DVec3| screen_offset(direction, right, up, gizmo_radius);
        let mut handles = Vec::new();
        let mut faint_axes = Vec::new();
        match kind {
            GizmoKind::Move | GizmoKind::Scale => {
                handles.push((GizmoHandle::Centre, HandleShape::Disc(centre)));
                let (near, far) = PLANE_SQUARE_SHARES;
                for normal in Axis::ALL {
                    let in_plane: Vec<Axis> =
                        Axis::ALL.into_iter().filter(|a| *a != normal).collect();
                    let (a, b) = (offset(in_plane[0].vector()), offset(in_plane[1].vector()));
                    let corners = [
                        centre + a * near + b * near,
                        centre + a * far + b * near,
                        centre + a * far + b * far,
                        centre + a * near + b * far,
                    ];
                    let area = {
                        let (u, v) = (corners[1] - corners[0], corners[3] - corners[0]);
                        (u.x * v.y - u.y * v.x).abs()
                    };
                    if area > 20.0 * scale * scale {
                        handles.push((GizmoHandle::Plane(normal), HandleShape::Quad(corners)));
                    }
                }
                for axis in Axis::ALL {
                    let tip = offset(axis.vector());
                    let shape = HandleShape::Axis {
                        from: centre + tip * AXIS_START_SHARE,
                        to: centre + tip,
                    };
                    if tip.length() >= gizmo_radius * MIN_VISIBLE_SHARE {
                        handles.push((GizmoHandle::Axis(axis), shape));
                    } else {
                        faint_axes.push((axis, centre + tip));
                    }
                }
            }
            GizmoKind::Rotate => {
                let toward_viewer = -forward;
                for axis in Axis::ALL {
                    let (u, v) = right_handed_pair(axis);
                    let (u, v) = (u.vector(), v.vector());
                    let (cu, cv) = (toward_viewer.dot(u), toward_viewer.dot(v));
                    let middle = if cu * cu + cv * cv < 1e-6 {
                        std::f64::consts::FRAC_PI_4
                    } else {
                        cv.atan2(cu)
                    };
                    let quarter = std::f64::consts::FRAC_PI_2;
                    let points: Vec<egui::Pos2> = (0..=ARC_SAMPLES)
                        .map(|i| {
                            let t =
                                middle - quarter / 2.0 + quarter * i as f64 / ARC_SAMPLES as f64;
                            centre + offset(u * t.cos() + v * t.sin()) * ARC_RADIUS_SHARE
                        })
                        .collect();
                    let span = points[0].distance(points[ARC_SAMPLES]);
                    if span >= gizmo_radius * MIN_VISIBLE_SHARE {
                        handles.push((GizmoHandle::Axis(axis), HandleShape::Arc(points)));
                    }
                }
                handles.push((
                    GizmoHandle::ViewRing,
                    HandleShape::Ring {
                        centre,
                        radius: gizmo_radius * VIEW_RING_SHARE,
                    },
                ));
            }
        }
        Self {
            kind,
            centre,
            handles,
            faint_axes,
            scale,
        }
    }

    /// The handle under `pointer`, if any: the centre first, then the planes, the axes or
    /// arcs, and the view ring last.
    pub fn handle_at(&self, pointer: egui::Pos2) -> Option<GizmoHandle> {
        let (grab, centre_radius) = (GRAB_DISTANCE_PX * self.scale, CENTRE_RADIUS_PX * self.scale);
        let is_on = |shape: &HandleShape| match shape {
            HandleShape::Disc(centre) => pointer.distance(*centre) <= centre_radius + 2.0,
            HandleShape::Quad(corners) => is_inside_quad(pointer, corners),
            HandleShape::Axis { from, to } => distance_to_segment(pointer, *from, *to) <= grab,
            HandleShape::Arc(points) => points
                .windows(2)
                .any(|pair| distance_to_segment(pointer, pair[0], pair[1]) <= grab),
            HandleShape::Ring { centre, radius } => {
                (pointer.distance(*centre) - radius).abs() <= grab
            }
        };
        let order = |handle: &GizmoHandle| match handle {
            GizmoHandle::Centre => 0,
            GizmoHandle::Plane(_) => 1,
            GizmoHandle::Axis(_) => 2,
            GizmoHandle::ViewRing => 3,
        };
        let mut found: Vec<&(GizmoHandle, HandleShape)> = self
            .handles
            .iter()
            .filter(|(_, shape)| is_on(shape))
            .collect();
        found.sort_by_key(|(handle, _)| order(handle));
        found.first().map(|(handle, _)| *handle)
    }

    /// The screen position of every handle's middle, for tests and hints: the disc's
    /// centre, a square's middle, an axis's midpoint, an arc's middle sample, a point on the
    /// ring.
    pub fn handle_spot(&self, handle: GizmoHandle) -> Option<egui::Pos2> {
        let (_, shape) = self.handles.iter().find(|(h, _)| *h == handle)?;
        Some(match shape {
            HandleShape::Disc(centre) => *centre,
            HandleShape::Quad(corners) => {
                let sum = corners
                    .iter()
                    .fold(egui::Vec2::ZERO, |s, c| s + c.to_vec2());
                (sum / 4.0).to_pos2()
            }
            HandleShape::Axis { from, to } => *from + (*to - *from) * 0.75,
            HandleShape::Arc(points) => points[points.len() / 2],
            HandleShape::Ring { centre, radius } => *centre + egui::vec2(0.0, -*radius),
        })
    }

    /// Draws the gizmo with `ink` for the parts that belong to no axis. `active` is the
    /// handle hovered or grabbed (drawn wider); with a lock other than free, the handles of
    /// other locks fade.
    pub fn draw(
        &self,
        painter: &egui::Painter,
        ink: egui::Color32,
        active: Option<GizmoHandle>,
        lock: TransformConstraint,
    ) {
        let halo = egui::Color32::from_black_alpha(150);
        let alpha_of = |handle: GizmoHandle| {
            if lock == TransformConstraint::Free || handle.constraint() == lock {
                1.0
            } else {
                0.3
            }
        };
        let colour_of = |handle: GizmoHandle| match handle {
            GizmoHandle::Axis(axis) | GizmoHandle::Plane(axis) => axis_colour(axis),
            GizmoHandle::Centre | GizmoHandle::ViewRing => ink,
        };
        let line = |points: Vec<egui::Pos2>, width: f32, colour: egui::Color32| {
            painter.add(egui::Shape::line(
                points.clone(),
                egui::Stroke::new(width + 2.0, halo),
            ));
            painter.add(egui::Shape::line(points, egui::Stroke::new(width, colour)));
        };
        for (axis, tip) in &self.faint_axes {
            painter.line_segment(
                [self.centre, *tip],
                egui::Stroke::new(1.0, axis_colour(*axis).gamma_multiply(0.35)),
            );
        }
        for (handle, shape) in &self.handles {
            let is_active = active == Some(*handle);
            let colour = colour_of(*handle).gamma_multiply(alpha_of(*handle));
            let width = self.scale
                * if is_active {
                    HANDLE_WIDTH_PX + 1.5
                } else {
                    HANDLE_WIDTH_PX
                };
            match shape {
                HandleShape::Disc(centre) => {
                    let radius = self.scale
                        * if is_active {
                            CENTRE_RADIUS_PX + 1.5
                        } else {
                            CENTRE_RADIUS_PX
                        };
                    painter.circle_stroke(*centre, radius, egui::Stroke::new(width + 2.0, halo));
                    painter.circle_stroke(*centre, radius, egui::Stroke::new(width, colour));
                }
                HandleShape::Quad(corners) => {
                    let fill = colour.gamma_multiply(if is_active { 0.8 } else { 0.5 });
                    painter.add(egui::Shape::convex_polygon(
                        corners.to_vec(),
                        fill,
                        egui::Stroke::new(1.0, halo),
                    ));
                }
                HandleShape::Axis { from, to } => {
                    line(vec![*from, *to], width, colour);
                    let along = (*to - *from).normalized();
                    let across = egui::vec2(-along.y, along.x);
                    let size = self.scale * if is_active { 8.0 } else { 6.5 };
                    let head = match self.kind {
                        GizmoKind::Scale => vec![
                            *to + (across - along) * size * 0.7,
                            *to + (across + along) * size * 0.7,
                            *to + (-across + along) * size * 0.7,
                            *to + (-across - along) * size * 0.7,
                        ],
                        _ => vec![
                            *to + along * size * 1.6,
                            *to + across * size * 0.8,
                            *to - across * size * 0.8,
                        ],
                    };
                    painter.add(egui::Shape::convex_polygon(
                        head,
                        colour,
                        egui::Stroke::new(1.0, halo),
                    ));
                }
                HandleShape::Arc(points) => {
                    line(points.clone(), width, colour);
                    let n = points.len();
                    let (end, before) = (points[n - 1], points[n - 3]);
                    let along = (end - before).normalized();
                    let across = egui::vec2(-along.y, along.x);
                    let size = self.scale * if is_active { 8.0 } else { 6.5 };
                    painter.add(egui::Shape::convex_polygon(
                        vec![
                            end + along * size * 1.6,
                            end + across * size * 0.8,
                            end - across * size * 0.8,
                        ],
                        colour,
                        egui::Stroke::new(1.0, halo),
                    ));
                }
                HandleShape::Ring { centre, radius } => {
                    let ring = colour.gamma_multiply(if is_active { 0.9 } else { 0.5 });
                    painter.circle_stroke(*centre, *radius, egui::Stroke::new(width + 2.0, halo));
                    painter.circle_stroke(*centre, *radius, egui::Stroke::new(width, ring));
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Looking at the origin from a point up and to the front-right: every axis shows.
    fn three_quarter_view() -> (DVec3, DVec3, DVec3) {
        let forward = DVec3::new(-1.0, -0.8, -1.2).normalize();
        let right = forward.cross(DVec3::Y).normalize();
        let up = right.cross(forward);
        (right, up, forward)
    }

    #[test]
    fn every_handle_is_found_at_its_own_spot() {
        let (right, up, forward) = three_quarter_view();
        let centre = egui::pos2(400.0, 300.0);
        for kind in [GizmoKind::Move, GizmoKind::Scale, GizmoKind::Rotate] {
            let gizmo = TransformGizmo::new(kind, centre, right, up, forward);
            let mut handles: Vec<GizmoHandle> =
                Axis::ALL.into_iter().map(GizmoHandle::Axis).collect();
            if kind == GizmoKind::Rotate {
                handles.push(GizmoHandle::ViewRing);
            } else {
                handles.push(GizmoHandle::Centre);
                handles.extend(Axis::ALL.into_iter().map(GizmoHandle::Plane));
            }
            for handle in handles {
                let spot = gizmo
                    .handle_spot(handle)
                    .unwrap_or_else(|| panic!("{kind:?} {handle:?}"));
                assert_eq!(gizmo.handle_at(spot), Some(handle), "{kind:?}");
            }
            assert_eq!(gizmo.handle_at(centre + egui::vec2(300.0, 0.0)), None);
        }
    }

    #[test]
    fn an_axis_pointing_at_the_viewer_cannot_be_grabbed() {
        let gizmo = TransformGizmo::new(
            GizmoKind::Move,
            egui::pos2(0.0, 0.0),
            DVec3::X,
            DVec3::Y,
            DVec3::NEG_Z,
        );
        assert!(gizmo.handle_spot(GizmoHandle::Axis(Axis::Z)).is_none());
        assert!(
            gizmo.handle_spot(GizmoHandle::Plane(Axis::X)).is_none(),
            "edge-on"
        );
        assert!(gizmo.handle_spot(GizmoHandle::Plane(Axis::Z)).is_some());
        let x_tip = gizmo.handle_spot(GizmoHandle::Axis(Axis::X)).unwrap();
        assert!(
            x_tip.x > 0.0 && x_tip.y.abs() < 1e-3,
            "x points right: {x_tip:?}"
        );
        let y_tip = gizmo.handle_spot(GizmoHandle::Axis(Axis::Y)).unwrap();
        assert!(y_tip.y < 0.0, "y points up the screen: {y_tip:?}");
    }

    #[test]
    fn the_arc_around_the_axis_facing_the_viewer_runs_counter_clockwise_on_screen() {
        // z toward the viewer: a positive turn about z is counter-clockwise as seen, so the
        // arc's samples turn with negative screen cross products (y runs down).
        let gizmo = TransformGizmo::new(
            GizmoKind::Rotate,
            egui::pos2(0.0, 0.0),
            DVec3::X,
            DVec3::Y,
            DVec3::NEG_Z,
        );
        let (_, shape) = gizmo
            .handles
            .iter()
            .find(|(h, _)| *h == GizmoHandle::Axis(Axis::Z))
            .unwrap();
        let HandleShape::Arc(points) = shape else {
            panic!("an arc");
        };
        let (a, b) = (points[0].to_vec2(), points[points.len() - 1].to_vec2());
        assert!(a.x * b.y - a.y * b.x < 0.0);
    }
}
