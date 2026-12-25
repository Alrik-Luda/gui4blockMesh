//! The geometry of the transform tools: the shared pivot, where a drag lands
//! under the axis and plane locks, and the commands that move, rotate or scale points with
//! their curves (one [`PointMap`] for all three tools).
//!
//! Everything here is in metres (the model's coordinates) and free of the GUI. Rotate and
//! scale read a drag on screen around the pivot, as Blender does: the angle the
//! cursor turns around the pivot's screen position becomes a turn about [`rotation_axis`]
//! ([`turn_to_angle`]), the ratio of its distances from it a scale of the axes the lock
//! allows ([`scale_factors`], never below [`MIN_SCALE_FACTOR`]).

use std::collections::BTreeSet;

use glam::{DQuat, DVec3};
pub use mesh_model::Axis;
use mesh_model::{BlockMeshModel, Line, LineId, LineShape, ModelCommand, VertexId};
use text_src::{Message, labels};

/// Where a transform may go: freely in the view plane, along an axis, or in a plane
/// perpendicular to an axis.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum TransformConstraint {
    /// In the plane through the pivot perpendicular to the viewing direction; never in depth.
    #[default]
    Free,
    /// Along this axis through the pivot (`X`, `Y`, `Z`).
    Axis(Axis),
    /// In the plane through the pivot perpendicular to this axis (`Shift` + axis key).
    Plane(Axis),
}

impl TransformConstraint {
    /// The lock as the status bar names it; `None` when free.
    pub fn label(self) -> Option<String> {
        match self {
            TransformConstraint::Free => None,
            TransformConstraint::Axis(axis) => Some(
                Message::new(labels::transform::AXIS_LOCK)
                    .with("axis", axis.label())
                    .resolve(),
            ),
            TransformConstraint::Plane(axis) => Some(axis.plane_label().to_string()),
        }
    }

    /// `self` after pressing the key of `pressed`: the same lock again frees it.
    pub fn toggled(self, pressed: TransformConstraint) -> TransformConstraint {
        if self == pressed {
            TransformConstraint::Free
        } else {
            pressed
        }
    }
}

/// The pivot of a set of points: the mean of their positions (their shared midpoint). The
/// centre every transform tool uses unless the user placed the pivot elsewhere. `None`
/// without points.
pub fn selection_pivot<'a>(
    model: &BlockMeshModel,
    points: impl IntoIterator<Item = &'a VertexId>,
) -> Option<DVec3> {
    let (sum, count) = points
        .into_iter()
        .filter_map(|id| model.vertex(*id))
        .fold((DVec3::ZERO, 0usize), |(sum, count), vertex| {
            (sum + vertex.world_position, count + 1)
        });
    (count > 0).then(|| sum / count as f64)
}

/// Where the ray from `ray_origin` along `ray_direction` (unit length) meets what
/// `constraint` allows through `pivot`: the plane perpendicular to `view_forward` (free), the
/// axis line (the point on it closest to the ray), or the plane perpendicular to the axis.
/// `None` when the ray runs parallel to the plane or the axis.
pub fn drag_point(
    ray_origin: DVec3,
    ray_direction: DVec3,
    pivot: DVec3,
    view_forward: DVec3,
    constraint: TransformConstraint,
) -> Option<DVec3> {
    drag_point_in(
        ray_origin,
        ray_direction,
        pivot,
        view_forward,
        constraint,
        glam::DMat3::IDENTITY,
    )
}

/// [`drag_point`] with the lock's axis or plane taken in the frame `axes` (its columns
/// are the local x, y and z): along local x for an X lock.
pub fn drag_point_in(
    ray_origin: DVec3,
    ray_direction: DVec3,
    pivot: DVec3,
    view_forward: DVec3,
    constraint: TransformConstraint,
    axes: glam::DMat3,
) -> Option<DVec3> {
    let on_plane = |normal: DVec3| {
        let along = ray_direction.dot(normal);
        (along.abs() > 1e-9)
            .then(|| ray_origin + ray_direction * ((pivot - ray_origin).dot(normal) / along))
    };
    match constraint {
        TransformConstraint::Free => on_plane(view_forward),
        TransformConstraint::Plane(axis) => on_plane(axes.col(axis.index())),
        TransformConstraint::Axis(axis) => {
            let direction = axes.col(axis.index());
            let cos = direction.dot(ray_direction);
            let denominator = 1.0 - cos * cos;
            if denominator < 1e-9 {
                return None;
            }
            let offset = pivot - ray_origin;
            let share = (cos * ray_direction.dot(offset) - direction.dot(offset)) / denominator;
            Some(pivot + direction * share)
        }
    }
}

/// One transform of points, about a pivot where it has one.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum PointMap {
    /// Move by a distance (metres).
    Translate(DVec3),
    /// Turn by `angle` (radians, right-handed) around the line through `pivot` along `axis`
    /// (unit length).
    Rotate {
        /// A point on the rotation axis.
        pivot: DVec3,
        /// Direction of the rotation axis, unit length.
        axis: DVec3,
        /// Angle in radians.
        angle: f64,
    },
    /// Stretch away from `pivot` by `factors` along x, y and z (1 keeps that direction).
    Scale {
        /// The point that stays put.
        pivot: DVec3,
        /// Factors along x, y and z.
        factors: DVec3,
    },
    /// Stretch away from `pivot` by `factors` along the three directions of a local frame
    /// (the columns of `axes`, unit length and at right angles): a scale in local
    /// coordinates.
    ScaleAlong {
        /// The point that stays put.
        pivot: DVec3,
        /// Factors along the frame's first, second and third direction.
        factors: DVec3,
        /// The frame's directions, as columns.
        axes: glam::DMat3,
    },
}

impl PointMap {
    /// Where the map takes the point `position`. Coordinates the map leaves alone (along
    /// a coordinate axis it turns about, or scaled by exactly 1) are kept bit for bit, so
    /// they never drift by rounding.
    pub fn apply(&self, position: DVec3) -> DVec3 {
        match *self {
            PointMap::Translate(delta) => position + delta,
            PointMap::Rotate { pivot, axis, angle } => {
                let turn = super::replicate::exact_linear(glam::DMat3::from_quat(
                    DQuat::from_axis_angle(axis, angle),
                ));
                let mut turned = pivot + turn * (position - pivot);
                for index in 0..3 {
                    if axis[index].abs() == 1.0 {
                        turned[index] = position[index];
                    }
                }
                turned
            }
            PointMap::Scale { pivot, factors } => DVec3::select(
                factors.cmpeq(DVec3::ONE),
                position,
                pivot + factors * (position - pivot),
            ),
            PointMap::ScaleAlong {
                pivot,
                factors,
                axes,
            } => pivot + axes * (factors * (axes.transpose() * (position - pivot))),
        }
    }

    /// Where the map takes a normal `direction` (the axis of an arc), unit length again;
    /// `None` if a scale by 0 flattens it.
    pub fn apply_to_normal(&self, direction: DVec3) -> Option<DVec3> {
        match *self {
            PointMap::Translate(_) => Some(direction),
            PointMap::Rotate { axis, angle, .. } => {
                let turn = super::replicate::exact_linear(glam::DMat3::from_quat(
                    DQuat::from_axis_angle(axis, angle),
                ));
                Some(turn * direction)
            }
            PointMap::Scale { factors, .. } => {
                if factors.cmpeq(DVec3::ZERO).any() {
                    return None;
                }
                (direction / factors).try_normalize()
            }
            PointMap::ScaleAlong { factors, axes, .. } => {
                if factors.cmpeq(DVec3::ZERO).any() {
                    return None;
                }
                (axes * ((axes.transpose() * direction) / factors)).try_normalize()
            }
        }
    }

    /// True if the map turns space inside out (a negative product of scale factors), which
    /// turns every block it takes whole inside out too.
    pub fn mirrors(&self) -> bool {
        matches!(
            *self,
            PointMap::Scale { factors, .. } | PointMap::ScaleAlong { factors, .. }
                if factors.x * factors.y * factors.z < 0.0
        )
    }
}

/// The smallest scale factor: nothing collapses to a plane, and nothing mirrors.
pub const MIN_SCALE_FACTOR: f64 = 1e-6;

/// The axis a rotation turns about under `constraint`: the locked axis (or the normal of a
/// locked plane), or, free, the direction toward the viewer (`view_forward` reversed), so a
/// free turn follows the cursor on screen.
pub fn rotation_axis(constraint: TransformConstraint, view_forward: DVec3) -> DVec3 {
    rotation_axis_in(constraint, view_forward, glam::DMat3::IDENTITY)
}

/// [`rotation_axis`] with the locked axis taken in the frame `axes` (columns: local x, y,
/// z).
pub fn rotation_axis_in(
    constraint: TransformConstraint,
    view_forward: DVec3,
    axes: glam::DMat3,
) -> DVec3 {
    match constraint {
        TransformConstraint::Axis(axis) | TransformConstraint::Plane(axis) => {
            axes.col(axis.index())
        }
        TransformConstraint::Free => -view_forward,
    }
}

/// A local frame whose `up` axis (1 for y, 2 for z: the system's up axis) runs along
/// `normal`, and whose x runs along `toward` as far as it can (else the plane's own
/// direction from the world axes): columns local x, y, z, right-handed, unit length.
/// `None` for a zero normal.
pub fn local_frame(normal: DVec3, toward: Option<DVec3>, up: usize) -> Option<glam::DMat3> {
    let n = normal.try_normalize()?;
    let x = toward
        .and_then(|t| (t - n * t.dot(n)).try_normalize())
        .unwrap_or_else(|| mesh_model::plane_basis(n).0);
    Some(match up {
        // x, normal as y, then z = x × y.
        1 => glam::DMat3::from_cols(x, n, x.cross(n)),
        // x, y = z × x, normal as z.
        2 => glam::DMat3::from_cols(x, n.cross(x), n),
        // Normal as x: y from the hint, z = x × y.
        _ => glam::DMat3::from_cols(n, x, n.cross(x)),
    })
}

/// The change of a screen angle from `previous` to `now` (radians), taken the short way
/// round, so a cursor circling the pivot adds up its turns.
pub fn angle_step(previous: f64, now: f64) -> f64 {
    let step = (now - previous).rem_euclid(std::f64::consts::TAU);
    if step > std::f64::consts::PI {
        step - std::f64::consts::TAU
    } else {
        step
    }
}

/// The right-handed angle about `axis` for a cursor that turned by `turn` radians around
/// the pivot on screen (clockwise positive, as screen y runs down): the model turns the way
/// the cursor went as seen from the camera, whichever way the axis points.
pub fn turn_to_angle(turn: f64, axis: DVec3, view_forward: DVec3) -> f64 {
    if axis.dot(view_forward) <= 0.0 {
        -turn
    } else {
        turn
    }
}

/// The scale factors along x, y and z for a drag that scaled by `factor`: all three when
/// free, the locked axis alone, or the two axes of a locked plane; each at least
/// [`MIN_SCALE_FACTOR`].
pub fn scale_factors(factor: f64, constraint: TransformConstraint) -> DVec3 {
    let factor = factor.max(MIN_SCALE_FACTOR);
    match constraint {
        TransformConstraint::Free => DVec3::splat(factor),
        TransformConstraint::Axis(axis) => {
            let mut factors = DVec3::ONE;
            factors[axis.index()] = factor;
            factors
        }
        TransformConstraint::Plane(axis) => {
            let mut factors = DVec3::splat(factor);
            factors[axis.index()] = 1.0;
            factors
        }
    }
}

/// The shares along a polyline from its first to its last point at each of its points,
/// by length (0 at the start, 1 at the end); evenly spread if it has no length.
fn length_shares(points: &[DVec3]) -> Vec<f64> {
    let mut lengths = vec![0.0];
    for pair in points.windows(2) {
        let previous = *lengths.last().expect("starts with one entry");
        lengths.push(previous + pair[0].distance(pair[1]));
    }
    let total = *lengths.last().expect("starts with one entry");
    if total <= 0.0 {
        let n = (points.len().max(2) - 1) as f64;
        return (0..points.len()).map(|i| i as f64 / n).collect();
    }
    lengths.into_iter().map(|l| l / total).collect()
}

/// Moves the interior points of a curve whose ends move by `start_shift` and `end_shift`:
/// each by the blend of the two at its share of the curve's length (counted along the
/// polygon through its points). Both ends moving alike moves the whole curve with them.
fn shifted_shape(
    shape: &LineShape,
    start: DVec3,
    end: DVec3,
    start_shift: DVec3,
    end_shift: DVec3,
) -> Option<LineShape> {
    let shift_points = |interior: &[DVec3]| -> Vec<DVec3> {
        let mut all = Vec::with_capacity(interior.len() + 2);
        all.push(start);
        all.extend_from_slice(interior);
        all.push(end);
        let shares = length_shares(&all);
        interior
            .iter()
            .zip(&shares[1..])
            .map(|(point, share)| *point + start_shift.lerp(end_shift, *share))
            .collect()
    };
    match shape {
        LineShape::ArcThroughPoint(middle) => {
            Some(LineShape::ArcThroughPoint(shift_points(&[*middle])[0]))
        }
        LineShape::Spline(points) => Some(LineShape::Spline(shift_points(points))),
        LineShape::PolyLine(points) => Some(LineShape::PolyLine(shift_points(points))),
        LineShape::BSpline(points) => Some(LineShape::BSpline(shift_points(points))),
        LineShape::Straight
        | LineShape::ArcAngleAxis { .. }
        | LineShape::Project(_)
        | LineShape::ProjectCurve(_) => None,
    }
}

/// The commands that move `points` by `delta` (metres): [`commands_to_transform`] with a
/// translation.
pub fn commands_to_move(
    model: &BlockMeshModel,
    points: &BTreeSet<VertexId>,
    delta: DVec3,
) -> Vec<ModelCommand> {
    commands_to_transform(model, points, &PointMap::Translate(delta))
}

/// The commands that take `points` through `map`, with the curves they bound. A curve with
/// both ends among the points goes through the map whole: its interior points (arc
/// midpoints, spline and poly-line points) are mapped, and the axis of an arc given by
/// angle and axis turns with it. A curve with one end among them keeps its other end, and
/// its interior points follow by their share of its length (as the move tool always did).
/// Projected edges have no points of their own and follow their ends by themselves.
pub fn commands_to_transform(
    model: &BlockMeshModel,
    points: &BTreeSet<VertexId>,
    map: &PointMap,
) -> Vec<ModelCommand> {
    let mut commands: Vec<ModelCommand> = points
        .iter()
        .filter_map(|id| {
            let mut vertex = model.vertex(*id)?.clone();
            vertex.world_position = map.apply(vertex.world_position);
            Some(ModelCommand::set_vertex(*id, vertex))
        })
        .collect();
    let at_points: BTreeSet<LineId> = points.iter().flat_map(|id| model.lines_at(*id)).collect();
    for (id, line) in at_points
        .into_iter()
        .filter_map(|id| Some((id, model.line(id)?)))
    {
        let (starts_inside, ends_inside) =
            (points.contains(&line.start), points.contains(&line.end));
        if !starts_inside && !ends_inside {
            continue;
        }
        let (Some(start), Some(end)) = (model.vertex(line.start), model.vertex(line.end)) else {
            continue;
        };
        let (start, end) = (start.world_position, end.world_position);
        let shape = if starts_inside && ends_inside {
            mapped_shape(&line.shape, map)
        } else {
            let shift_of = |is_inside: bool, at: DVec3| {
                if is_inside {
                    map.apply(at) - at
                } else {
                    DVec3::ZERO
                }
            };
            shifted_shape(
                &line.shape,
                start,
                end,
                shift_of(starts_inside, start),
                shift_of(ends_inside, end),
            )
        };
        if let Some(shape) = shape {
            commands.push(ModelCommand::set_line(
                id,
                Line {
                    shape,
                    ..line.clone()
                },
            ));
        }
    }
    commands
}

/// The shape of a curve whose ends both go through `map`: its own points mapped, an arc
/// axis turned; `None` when nothing of its own changes (straight, projected, or an arc axis
/// a translation leaves alone).
pub(crate) fn mapped_shape(shape: &LineShape, map: &PointMap) -> Option<LineShape> {
    let mapped = |points: &[DVec3]| points.iter().map(|p| map.apply(*p)).collect::<Vec<_>>();
    match shape {
        LineShape::ArcThroughPoint(middle) => Some(LineShape::ArcThroughPoint(map.apply(*middle))),
        LineShape::Spline(points) => Some(LineShape::Spline(mapped(points))),
        LineShape::PolyLine(points) => Some(LineShape::PolyLine(mapped(points))),
        LineShape::BSpline(points) => Some(LineShape::BSpline(mapped(points))),
        LineShape::ArcAngleAxis { angle_deg, axis } => {
            let turned = map.apply_to_normal(*axis)?;
            // A mirror turns the arc the other way round: about the opposite axis, as
            // OpenFOAM 14 takes only positive angles.
            let new_axis = if map.mirrors() { -turned } else { turned };
            (new_axis != *axis).then_some(LineShape::ArcAngleAxis {
                angle_deg: *angle_deg,
                axis: new_axis,
            })
        }
        LineShape::Straight | LineShape::Project(_) | LineShape::ProjectCurve(_) => None,
    }
}

#[cfg(test)]
mod tests {
    use mesh_model::{History, Vertex};

    use super::*;

    fn close(a: DVec3, b: DVec3) -> bool {
        a.distance(b) < 1e-9
    }

    /// Points 0 at the origin and 1 at x = 2, joined by `shape`.
    fn two_points_joined(shape: LineShape) -> BlockMeshModel {
        let mut model = BlockMeshModel::new();
        let mut history = History::new();
        let (a, b) = (model.allocate_vertex_id(), model.allocate_vertex_id());
        let line = model.allocate_line_id();
        history
            .execute(
                &mut model,
                "setup",
                vec![
                    ModelCommand::add_vertex(a, Vertex::at(DVec3::ZERO)),
                    ModelCommand::add_vertex(b, Vertex::at(DVec3::X * 2.0)),
                    ModelCommand::add_line(
                        line,
                        Line {
                            start: a,
                            end: b,
                            shape,
                        },
                    ),
                ],
            )
            .unwrap();
        model
    }

    fn apply(model: &mut BlockMeshModel, commands: Vec<ModelCommand>) {
        History::new().execute(model, "move", commands).unwrap();
    }

    #[test]
    fn the_pivot_is_the_mean_of_the_points() {
        let model = two_points_joined(LineShape::Straight);
        let points: BTreeSet<VertexId> = [VertexId(0), VertexId(1)].into();
        assert_eq!(selection_pivot(&model, &points), Some(DVec3::X));
        assert_eq!(selection_pivot(&model, &BTreeSet::new()), None);
    }

    #[test]
    fn a_free_drag_stays_in_the_plane_facing_the_view() {
        let pivot = DVec3::new(1.0, 2.0, 3.0);
        let hit = drag_point(
            DVec3::new(5.0, 7.0, 10.0),
            -DVec3::Z,
            pivot,
            -DVec3::Z,
            TransformConstraint::Free,
        )
        .unwrap();
        assert!(close(hit, DVec3::new(5.0, 7.0, 3.0)), "no change in depth");
    }

    #[test]
    fn an_axis_lock_takes_the_point_of_the_axis_nearest_the_ray() {
        let hit = drag_point(
            DVec3::new(4.0, 9.0, 10.0),
            -DVec3::Z,
            DVec3::ZERO,
            -DVec3::Z,
            TransformConstraint::Axis(Axis::X),
        )
        .unwrap();
        assert!(close(hit, DVec3::X * 4.0));
        assert!(
            drag_point(
                DVec3::Z,
                -DVec3::Z,
                DVec3::ZERO,
                -DVec3::Z,
                TransformConstraint::Axis(Axis::Z)
            )
            .is_none(),
            "an axis pointing at the eye gives nothing"
        );
    }

    #[test]
    fn a_plane_lock_meets_the_ray_in_that_plane() {
        let direction = DVec3::new(0.0, -1.0, -1.0).normalize();
        let hit = drag_point(
            DVec3::new(1.0, 5.0, 5.0),
            direction,
            DVec3::Y,
            -DVec3::Z,
            TransformConstraint::Plane(Axis::Y),
        )
        .unwrap();
        assert!(close(hit, DVec3::new(1.0, 1.0, 1.0)));
    }

    #[test]
    fn the_same_lock_again_frees_the_transform() {
        let x = TransformConstraint::Axis(Axis::X);
        assert_eq!(TransformConstraint::Free.toggled(x), x);
        assert_eq!(x.toggled(x), TransformConstraint::Free);
        assert_eq!(
            x.toggled(TransformConstraint::Plane(Axis::X)),
            TransformConstraint::Plane(Axis::X)
        );
    }

    #[test]
    fn moving_both_ends_carries_the_arc_point_along() {
        let mut model = two_points_joined(LineShape::ArcThroughPoint(DVec3::new(1.0, 1.0, 0.0)));
        let both: BTreeSet<VertexId> = [VertexId(0), VertexId(1)].into();
        let commands = commands_to_move(&model, &both, DVec3::Z);
        assert_eq!(commands.len(), 3, "two points and the arc");
        apply(&mut model, commands);
        let (_, line) = model.iter_lines().next().unwrap();
        assert_eq!(
            line.shape,
            LineShape::ArcThroughPoint(DVec3::new(1.0, 1.0, 1.0))
        );
    }

    #[test]
    fn moving_one_end_shifts_curve_points_by_their_share_of_the_length() {
        let interior = vec![DVec3::new(0.5, 0.0, 0.0), DVec3::new(1.5, 0.0, 0.0)];
        let mut model = two_points_joined(LineShape::Spline(interior));
        let end_only: BTreeSet<VertexId> = [VertexId(1)].into();
        let commands = commands_to_move(&model, &end_only, DVec3::Y * 4.0);
        apply(&mut model, commands);
        let (_, line) = model.iter_lines().next().unwrap();
        let LineShape::Spline(points) = &line.shape else {
            panic!("still a spline");
        };
        assert!(
            close(points[0], DVec3::new(0.5, 1.0, 0.0)),
            "a quarter along"
        );
        assert!(
            close(points[1], DVec3::new(1.5, 3.0, 0.0)),
            "three quarters along"
        );
        assert!(close(
            model.vertex(VertexId(0)).unwrap().world_position,
            DVec3::ZERO
        ));
    }

    #[test]
    fn straight_lines_need_no_command_of_their_own() {
        let model = two_points_joined(LineShape::Straight);
        let one: BTreeSet<VertexId> = [VertexId(0)].into();
        assert_eq!(commands_to_move(&model, &one, DVec3::ONE).len(), 1);
    }

    #[test]
    fn a_quarter_turn_about_z_takes_x_to_y() {
        let map = PointMap::Rotate {
            pivot: DVec3::new(1.0, 0.0, 0.0),
            axis: DVec3::Z,
            angle: std::f64::consts::FRAC_PI_2,
        };
        assert!(close(
            map.apply(DVec3::new(2.0, 0.0, 5.0)),
            DVec3::new(1.0, 1.0, 5.0)
        ));
        assert!(close(map.apply_to_normal(DVec3::X).unwrap(), DVec3::Y));
    }

    #[test]
    fn scaling_keeps_the_pivot_and_mirroring_is_noticed() {
        let map = PointMap::Scale {
            pivot: DVec3::ONE,
            factors: DVec3::new(2.0, 1.0, 1.0),
        };
        assert!(close(map.apply(DVec3::ONE), DVec3::ONE));
        assert!(close(
            map.apply(DVec3::new(2.0, 3.0, 1.0)),
            DVec3::new(3.0, 3.0, 1.0)
        ));
        assert!(!map.mirrors());
        let mirror = PointMap::Scale {
            pivot: DVec3::ZERO,
            factors: DVec3::new(-1.0, 1.0, 1.0),
        };
        assert!(mirror.mirrors());
        let flat = PointMap::Scale {
            pivot: DVec3::ZERO,
            factors: DVec3::new(0.0, 1.0, 1.0),
        };
        assert_eq!(flat.apply_to_normal(DVec3::X), None);
    }

    #[test]
    fn a_turn_on_screen_adds_up_the_short_way_round() {
        use std::f64::consts::PI;
        assert!((angle_step(3.0, -3.0) - (2.0 * PI - 6.0)).abs() < 1e-12);
        assert!((angle_step(-3.0, 3.0) + (2.0 * PI - 6.0)).abs() < 1e-12);
        assert!((angle_step(0.5, 0.75) - 0.25).abs() < 1e-12);
    }

    #[test]
    fn a_clockwise_turn_on_screen_turns_the_model_clockwise_as_seen() {
        // Looking down -z (forward -z): z points at the viewer, so clockwise on screen is a
        // negative turn about z; about -z it is positive.
        let forward = DVec3::NEG_Z;
        assert_eq!(turn_to_angle(0.5, DVec3::Z, forward), -0.5);
        assert_eq!(turn_to_angle(0.5, DVec3::NEG_Z, forward), 0.5);
        assert_eq!(rotation_axis(TransformConstraint::Free, forward), DVec3::Z);
        assert_eq!(
            rotation_axis(TransformConstraint::Plane(Axis::Y), forward),
            DVec3::Y
        );
    }

    #[test]
    fn scaling_reaches_what_the_lock_allows_and_never_below_the_floor() {
        assert!(close(
            scale_factors(2.0, TransformConstraint::Free),
            DVec3::splat(2.0)
        ));
        assert!(close(
            scale_factors(2.0, TransformConstraint::Axis(Axis::X)),
            DVec3::new(2.0, 1.0, 1.0)
        ));
        assert!(close(
            scale_factors(2.0, TransformConstraint::Plane(Axis::Z)),
            DVec3::new(2.0, 2.0, 1.0)
        ));
        assert_eq!(
            scale_factors(-3.0, TransformConstraint::Free),
            DVec3::splat(MIN_SCALE_FACTOR)
        );
    }

    #[test]
    fn rotating_both_ends_turns_the_arc_point_and_the_arc_axis_with_them() {
        let mut model = two_points_joined(LineShape::ArcThroughPoint(DVec3::new(0.5, 0.5, 0.0)));
        let points: BTreeSet<VertexId> = model.iter_vertices().map(|(id, _)| id).collect();
        let map = PointMap::Rotate {
            pivot: DVec3::ZERO,
            axis: DVec3::X,
            angle: std::f64::consts::FRAC_PI_2,
        };
        let commands = commands_to_transform(&model, &points, &map);
        apply(&mut model, commands);
        let (_, line) = model.iter_lines().next().unwrap();
        assert_eq!(
            line.shape,
            LineShape::ArcThroughPoint(map.apply(DVec3::new(0.5, 0.5, 0.0)))
        );

        let mut model = two_points_joined(LineShape::ArcAngleAxis {
            angle_deg: 90.0,
            axis: DVec3::Z,
        });
        let commands = commands_to_transform(&model, &points, &map);
        apply(&mut model, commands);
        let (_, line) = model.iter_lines().next().unwrap();
        let LineShape::ArcAngleAxis { angle_deg, axis } = line.shape else {
            panic!("still an arc by angle and axis");
        };
        assert_eq!(angle_deg, 90.0);
        assert!(close(axis, DVec3::new(0.0, -1.0, 0.0)));
    }

    #[test]
    fn a_local_frame_puts_the_up_axis_on_the_normal_and_scales_along_it() {
        let normal = DVec3::new(1.0, 1.0, 0.0).normalize();
        let frame = local_frame(normal, Some(DVec3::Z), 1).unwrap();
        assert!(
            (frame.col(1) - normal).length() < 1e-12,
            "y along the normal"
        );
        assert!(
            (frame.col(0) - DVec3::Z).length() < 1e-12,
            "x along the hint"
        );
        assert!((frame.col(0).cross(frame.col(1)) - frame.col(2)).length() < 1e-12);
        let z_up = local_frame(normal, None, 2).unwrap();
        assert!(
            (z_up.col(2) - normal).length() < 1e-12,
            "z along the normal with Z up"
        );
        let stretch = PointMap::ScaleAlong {
            pivot: DVec3::ZERO,
            factors: DVec3::new(1.0, 2.0, 1.0),
            axes: frame,
        };
        assert!((stretch.apply(normal) - normal * 2.0).length() < 1e-12);
        assert!(
            (stretch.apply(DVec3::Z) - DVec3::Z).length() < 1e-12,
            "across stays"
        );
    }
}
