//! The curves of lines: points along them for drawing, the circle of an arc, and the
//! handles a curve is shaped by.
//!
//! Arcs are exact: they follow blockMesh's definitions (a circle through three points, or a
//! sector angle about an axis, which becomes a helix when the end points differ along the
//! axis). Both forms come down to one [`ArcGeometry`], which the drawing samples too, so
//! there is exactly one place that knows where an arc goes. Splines use the same
//! piecewise-cubic forms as blockMesh with reflected end points, sampled evenly per
//! segment; blockMesh spaces its points by arc length instead, which moves points along the
//! curve but not the curve itself. Projected lines need the geometry surfaces and are drawn
//! straight until projection preview exists.
//!
//! The handles ([`handle_points`]) are what a user (and the relation solver)
//! grabs to shape a curve: the point of an arc and the interior points of the spline kinds.

use std::f64::consts::PI;

use glam::DVec3;

use crate::element::LineShape;

/// Relative size below which three arc points count as being on one straight line.
const COLLINEAR_TOLERANCE: f64 = 1e-12;

/// Points from `start` to `end` along `shape`, with about `samples_per_span` points per
/// spline segment or quarter circle. The first point is `start` and the last is `end`.
///
/// Straight and projected lines give just their two end points.
pub fn sample_line_shape(
    start: DVec3,
    end: DVec3,
    shape: &LineShape,
    samples_per_span: usize,
) -> Vec<DVec3> {
    let samples_per_span = samples_per_span.max(1);
    match shape {
        LineShape::Straight | LineShape::Project(_) | LineShape::ProjectCurve(_) => {
            vec![start, end]
        }
        LineShape::ArcThroughPoint(_) | LineShape::ArcAngleAxis { .. } => {
            // An arc blockMesh cannot build (three points on a line, a zero axis) is drawn
            // straight; the check says why.
            arc_geometry(start, end, shape).map_or_else(
                || vec![start, end],
                |arc| {
                    let n = arc_point_count(arc.angle_rad, samples_per_span);
                    let mut points: Vec<DVec3> = (0..n)
                        .map(|k| arc.point_at(start, k as f64 / n as f64))
                        .collect();
                    points.push(end);
                    points
                },
            )
        }
        LineShape::PolyLine(interior) => {
            let mut points = Vec::with_capacity(interior.len() + 2);
            points.push(start);
            points.extend_from_slice(interior);
            points.push(end);
            points
        }
        LineShape::Spline(interior) => {
            cubic_through(start, interior, end, samples_per_span, catmull_rom_segment)
        }
        LineShape::BSpline(interior) => {
            cubic_through(start, interior, end, samples_per_span, b_spline_segment)
        }
    }
}

/// The circle of an arc edge: what both arc forms come down to in blockMesh.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ArcGeometry {
    /// The centre, in the plane through the start perpendicular to the axis.
    pub centre: DVec3,
    /// The unit axis; the arc turns positively about it from start to end.
    pub axis: DVec3,
    /// The angle turned, in radians, in (0, 2π) for an arc through a point.
    pub angle_rad: f64,
    /// The distance of the start from the axis.
    pub radius: f64,
    /// How far the end lies along the axis from the start (a helix when not zero).
    pub rise: f64,
}

impl ArcGeometry {
    /// The point at `fraction` (0 at the start, 1 at the end) of the arc.
    pub fn point_at(&self, start: DVec3, fraction: f64) -> DVec3 {
        let from_centre = start - self.centre;
        self.centre
            + rotate_about_axis(from_centre, self.axis, self.angle_rad * fraction)
            + self.axis * (self.rise * fraction)
    }
}

/// The circle of an arc from `start` to `end`, or `None` for another shape or an arc
/// blockMesh cannot build (three points on one line, a zero axis, a zero angle).
pub fn arc_geometry(start: DVec3, end: DVec3, shape: &LineShape) -> Option<ArcGeometry> {
    match shape {
        LineShape::ArcThroughPoint(middle) => {
            let to_middle = *middle - start;
            let to_end = end - start;
            let normal = to_middle.cross(to_end);
            let scale = to_middle.length() * to_end.length();
            if normal.length() <= COLLINEAR_TOLERANCE * scale.max(f64::MIN_POSITIVE) {
                return None;
            }
            let centre = start
                + (to_end.cross(normal) * to_middle.length_squared()
                    + normal.cross(to_middle) * to_end.length_squared())
                    / (2.0 * normal.length_squared());
            let axis = normal.normalize();
            let from_centre = start - centre;
            let to_centre_end = end - centre;
            let mut angle = axis
                .dot(from_centre.cross(to_centre_end))
                .atan2(from_centre.dot(to_centre_end));
            if angle <= 0.0 {
                angle += 2.0 * PI;
            }
            Some(ArcGeometry {
                centre,
                axis,
                angle_rad: angle,
                radius: from_centre.length(),
                rise: 0.0,
            })
        }
        LineShape::ArcAngleAxis { angle_deg, axis } => {
            let axis = axis.normalize_or_zero();
            let angle_rad = angle_deg.to_radians();
            let half_tan = (angle_rad / 2.0).tan();
            if axis == DVec3::ZERO || half_tan.abs() < COLLINEAR_TOLERANCE || !half_tan.is_finite()
            {
                return None;
            }
            let chord_full = end - start;
            let rise = chord_full.dot(axis);
            let chord = chord_full - axis * rise;
            let toward_centre = chord_full.cross(axis).normalize_or_zero();
            let middle = (start + end) / 2.0;
            let centre =
                middle - axis * (rise / 2.0) - toward_centre * (chord.length() / 2.0 / half_tan);
            Some(ArcGeometry {
                centre,
                axis,
                angle_rad,
                radius: (start - centre).length(),
                rise,
            })
        }
        _ => None,
    }
}

/// `n` points spread evenly by length along the curve of `shape` from `start` to `end`,
/// the ends left out: what a spline needs to keep the curve when it takes over.
/// Exact for an arc, else measured on a fine sampling of the curve.
pub fn points_along(start: DVec3, end: DVec3, shape: &LineShape, n: usize) -> Vec<DVec3> {
    if let Some(arc) = arc_geometry(start, end, shape) {
        return (1..=n)
            .map(|k| arc.point_at(start, k as f64 / (n + 1) as f64))
            .collect();
    }
    let samples = sample_line_shape(start, end, shape, 64);
    let mut lengths = Vec::with_capacity(samples.len());
    let mut total = 0.0;
    lengths.push(0.0);
    for pair in samples.windows(2) {
        total += pair[0].distance(pair[1]);
        lengths.push(total);
    }
    (1..=n)
        .map(|k| {
            let wanted = total * k as f64 / (n + 1) as f64;
            let i = lengths
                .iter()
                .position(|l| *l >= wanted)
                .unwrap_or(lengths.len() - 1)
                .max(1);
            let span = lengths[i] - lengths[i - 1];
            let share = if span > 0.0 {
                (wanted - lengths[i - 1]) / span
            } else {
                0.0
            };
            samples[i - 1].lerp(samples[i], share)
        })
        .collect()
}

/// The interior points of a spline, poly-line or B-spline; `None` for the other shapes.
pub fn interior_points(shape: &LineShape) -> Option<&[DVec3]> {
    match shape {
        LineShape::Spline(points) | LineShape::PolyLine(points) | LineShape::BSpline(points) => {
            Some(points)
        }
        _ => None,
    }
}

/// The same kind of spline as `shape` through other interior `points`; straight when there
/// are none left (blockMesh wants at least one), and `shape` itself for the other kinds.
pub fn with_interior_points(shape: &LineShape, points: Vec<DVec3>) -> LineShape {
    match shape {
        _ if interior_points(shape).is_some() && points.is_empty() => LineShape::Straight,
        LineShape::Spline(_) => LineShape::Spline(points),
        LineShape::PolyLine(_) => LineShape::PolyLine(points),
        LineShape::BSpline(_) => LineShape::BSpline(points),
        other => other.clone(),
    }
}

/// The handles of a shape between `start` and `end`: the point of an arc (for an
/// angle-and-axis arc its middle) and the points of a spline, poly-line or B-spline.
pub fn handle_points(start: DVec3, end: DVec3, shape: &LineShape) -> Vec<DVec3> {
    match shape {
        LineShape::ArcThroughPoint(point) => vec![*point],
        LineShape::ArcAngleAxis { .. } => arc_geometry(start, end, shape)
            .map(|arc| vec![arc.point_at(start, 0.5)])
            .unwrap_or_default(),
        other => interior_points(other)
            .map(<[DVec3]>::to_vec)
            .unwrap_or_default(),
    }
}

/// `shape` with its handle `index` moved to `to`; an angle-and-axis arc becomes an arc
/// through that point (it has no point of its own to move).
pub fn with_handle_moved(shape: &LineShape, index: usize, to: DVec3) -> LineShape {
    match shape {
        LineShape::ArcThroughPoint(_) | LineShape::ArcAngleAxis { .. } => {
            LineShape::ArcThroughPoint(to)
        }
        other => match interior_points(other) {
            Some(points) if index < points.len() => {
                let mut points = points.to_vec();
                points[index] = to;
                with_interior_points(other, points)
            }
            _ => other.clone(),
        },
    }
}

/// The unit direction in which the curve of `shape` leaves its start (`is_start`) or its
/// end, pointing into the curve: along a straight edge, along an arc's circle (its helix,
/// if it rises), and towards the nearest interior point of a spline, poly-line or B-spline,
/// which is how blockMesh starts them (the end point reflected). `None` for a projection,
/// whose way depends on a surface, and for a curve that has no direction there.
pub fn end_direction(start: DVec3, end: DVec3, shape: &LineShape, is_start: bool) -> Option<DVec3> {
    let (from, other) = if is_start { (start, end) } else { (end, start) };
    match shape {
        LineShape::Straight => (other - from).try_normalize(),
        LineShape::ArcThroughPoint(_) | LineShape::ArcAngleAxis { .. } => {
            let arc = arc_geometry(start, end, shape)?;
            // The way the arc runs at `from`, start to end; at the end, turned round.
            let radial = from - arc.centre - arc.axis * if is_start { 0.0 } else { arc.rise };
            let travel = arc.axis.cross(radial) * arc.angle_rad + arc.axis * arc.rise;
            (travel * if is_start { 1.0 } else { -1.0 }).try_normalize()
        }
        LineShape::Project(_) | LineShape::ProjectCurve(_) => None,
        spline => {
            let points = interior_points(spline)?;
            let nearest = if is_start {
                points.first()
            } else {
                points.last()
            }?;
            (*nearest - from).try_normalize()
        }
    }
}

/// The handle of a spline, poly-line or B-spline that sets the way it leaves its start
/// (`is_start`) or end: the first or the last interior point. `None` for other shapes.
pub fn end_handle(shape: &LineShape, is_start: bool) -> Option<usize> {
    let n = interior_points(shape)?.len();
    (n > 0).then(|| if is_start { 0 } else { n - 1 })
}

/// `vector` turned by `angle_rad` about the unit vector `axis` (right-hand rule).
fn rotate_about_axis(vector: DVec3, axis: DVec3, angle_rad: f64) -> DVec3 {
    let (sin, cos) = angle_rad.sin_cos();
    vector * cos + axis.cross(vector) * sin + axis * axis.dot(vector) * (1.0 - cos)
}

/// Points from `start` to `end` along `shape` like [`sample_line_shape`], but with a number
/// of pieces that doubles exactly when `per_span` doubles: an arc gets `per_span` pieces
/// per started quarter circle (a whole number of quarters, whatever the rounding of its
/// angle), a spline `per_span` per segment. For measuring by extrapolation, which needs
/// the pieces to halve exactly from one level to the next.
pub fn sample_line_shape_evenly(
    start: DVec3,
    end: DVec3,
    shape: &LineShape,
    per_span: usize,
) -> Vec<DVec3> {
    let per_span = per_span.max(1);
    match shape {
        LineShape::ArcThroughPoint(_) | LineShape::ArcAngleAxis { .. } => {
            arc_geometry(start, end, shape).map_or_else(
                || vec![start, end],
                |arc| {
                    let quarters = (quarter_circles(arc.angle_rad) - 1e-9).ceil().max(1.0);
                    let n = per_span * quarters as usize;
                    let mut points: Vec<DVec3> = (0..n)
                        .map(|k| arc.point_at(start, k as f64 / n as f64))
                        .collect();
                    points.push(end);
                    points
                },
            )
        }
        _ => sample_line_shape(start, end, shape, per_span),
    }
}

/// How many quarter circles an arc of `angle_rad` has, for the number of its points: at most
/// a hundred turns, whatever a file says.
fn quarter_circles(angle_rad: f64) -> f64 {
    (angle_rad.abs() / (PI / 2.0)).min(400.0)
}

/// Number of points for an arc of `angle_rad`: `samples_per_span` per quarter circle.
fn arc_point_count(angle_rad: f64, samples_per_span: usize) -> usize {
    ((quarter_circles(angle_rad) * samples_per_span as f64).ceil() as usize).max(2)
}

/// One cubic segment from `p0` to `p1` with neighbours `e0` and `e1`, at `mu` in 0..1.
type SegmentFormula = fn(DVec3, DVec3, DVec3, DVec3, f64) -> DVec3;

/// blockMesh's Catmull-Rom segment (`spline` edges): passes through `p0` and `p1`.
fn catmull_rom_segment(e0: DVec3, p0: DVec3, p1: DVec3, e1: DVec3, mu: f64) -> DVec3 {
    0.5 * (2.0 * p0
        + mu * ((p1 - e0)
            + mu * ((2.0 * e0 - 5.0 * p0 + 4.0 * p1 - e1) + mu * (-e0 + 3.0 * p0 - 3.0 * p1 + e1))))
}

/// blockMesh's uniform cubic B-spline segment (`BSpline` edges): smooth, but near rather
/// than through the interior points.
fn b_spline_segment(e0: DVec3, p0: DVec3, p1: DVec3, e1: DVec3, mu: f64) -> DVec3 {
    (1.0 / 6.0)
        * ((e0 + 4.0 * p0 + p1)
            + mu * ((-3.0 * e0 + 3.0 * p1)
                + mu * ((3.0 * e0 - 6.0 * p0 + 3.0 * p1) + mu * (-e0 + 3.0 * p0 - 3.0 * p1 + e1))))
}

/// A piecewise cubic through `start`, the interior points and `end`, the outer neighbours
/// reflected at both ends (`2 p0 - p1`) as blockMesh does.
fn cubic_through(
    start: DVec3,
    interior: &[DVec3],
    end: DVec3,
    samples_per_span: usize,
    segment: SegmentFormula,
) -> Vec<DVec3> {
    let mut knots = Vec::with_capacity(interior.len() + 2);
    knots.push(start);
    knots.extend_from_slice(interior);
    knots.push(end);
    let n_segments = knots.len() - 1;
    let mut points = Vec::with_capacity(n_segments * samples_per_span + 1);
    points.push(start);
    for i in 0..n_segments {
        let (p0, p1) = (knots[i], knots[i + 1]);
        let e0 = if i == 0 { 2.0 * p0 - p1 } else { knots[i - 1] };
        let e1 = if i + 1 == n_segments {
            2.0 * p1 - p0
        } else {
            knots[i + 2]
        };
        for k in 1..=samples_per_span {
            let mu = k as f64 / samples_per_span as f64;
            points.push(segment(e0, p0, p1, e1, mu));
        }
    }
    // The ends are exact whatever the segment formula gives there.
    if let Some(last) = points.last_mut() {
        *last = end;
    }
    points
}

#[cfg(test)]
mod tests {
    use super::*;

    const TOLERANCE: f64 = 1e-12;

    fn all_at_distance(points: &[DVec3], centre: DVec3, radius: f64) -> bool {
        points
            .iter()
            .all(|p| ((*p - centre).length() - radius).abs() < 1e-9)
    }

    #[test]
    fn an_arc_through_a_point_stays_on_its_circle_and_passes_the_point() {
        let shape = LineShape::ArcThroughPoint(DVec3::new(0.0, 1.0, 0.0));
        let points = sample_line_shape(DVec3::X, -DVec3::X, &shape, 8);
        assert!(all_at_distance(&points, DVec3::ZERO, 1.0));
        assert!(points.iter().any(|p| (*p - DVec3::Y).length() < 1e-9));
        assert!(
            points.iter().all(|p| p.y >= -TOLERANCE),
            "the arc goes over the top"
        );
        assert_eq!(points.first(), Some(&DVec3::X));
        assert_eq!(points.last(), Some(&-DVec3::X));
    }

    #[test]
    fn an_arc_longer_than_half_a_circle_goes_the_long_way() {
        // From (1, 0) to (0, 1) through (0, -1): three quarters of a circle.
        let shape = LineShape::ArcThroughPoint(DVec3::new(0.0, -1.0, 0.0));
        let points = sample_line_shape(DVec3::X, DVec3::Y, &shape, 8);
        assert!(all_at_distance(&points, DVec3::ZERO, 1.0));
        assert!(points.iter().any(|p| p.x < -0.99), "passes (-1, 0)");
    }

    #[test]
    fn an_angle_and_axis_arc_turns_about_the_axis_by_the_angle() {
        let shape = LineShape::ArcAngleAxis {
            angle_deg: 90.0,
            axis: DVec3::Z,
        };
        let points = sample_line_shape(DVec3::X, DVec3::Y, &shape, 8);
        assert!(all_at_distance(&points, DVec3::ZERO, 1.0));
        let middle = points[points.len() / 2];
        assert!(
            middle.x > 0.0 && middle.y > 0.0,
            "turns from +x to +y the short way"
        );
    }

    #[test]
    fn an_arc_of_an_odd_angle_has_only_so_many_points() {
        let shape = LineShape::ArcAngleAxis {
            angle_deg: 1.0e300,
            axis: DVec3::Z,
        };
        assert!(sample_line_shape(DVec3::X, DVec3::Y, &shape, 8).len() < 10_000);
        assert!(sample_line_shape_evenly(DVec3::X, DVec3::Y, &shape, 8).len() < 10_000);
    }

    #[test]
    fn an_angle_and_axis_arc_between_heights_is_a_helix() {
        let shape = LineShape::ArcAngleAxis {
            angle_deg: 90.0,
            axis: DVec3::Z,
        };
        let end = DVec3::new(0.0, 1.0, 2.0);
        let points = sample_line_shape(DVec3::X, end, &shape, 8);
        let middle = points[points.len() / 2];
        assert!(
            (middle.z - 1.0).abs() < 1e-9,
            "half the angle, half the height"
        );
        assert!((DVec3::new(middle.x, middle.y, 0.0).length() - 1.0).abs() < 1e-9);
        assert_eq!(points.last(), Some(&end));
    }

    #[test]
    fn a_catmull_rom_spline_passes_through_its_interior_points() {
        let interior = vec![DVec3::new(1.0, 1.0, 0.0), DVec3::new(2.0, -1.0, 0.0)];
        let shape = LineShape::Spline(interior.clone());
        let points = sample_line_shape(DVec3::ZERO, DVec3::new(3.0, 0.0, 0.0), &shape, 10);
        for knot in interior {
            assert!(points.iter().any(|p| (*p - knot).length() < 1e-9), "{knot}");
        }
    }

    #[test]
    fn a_b_spline_keeps_its_end_points_and_stays_near_its_control_points() {
        let shape = LineShape::BSpline(vec![DVec3::new(1.0, 1.0, 0.0)]);
        let end = DVec3::new(2.0, 0.0, 0.0);
        let points = sample_line_shape(DVec3::ZERO, end, &shape, 10);
        assert_eq!(points.first(), Some(&DVec3::ZERO));
        assert_eq!(points.last(), Some(&end));
        assert!(points.iter().all(|p| p.y <= 1.0 + TOLERANCE && p.y >= -0.2));
    }

    #[test]
    fn straight_poly_and_projected_lines_keep_their_points() {
        let a = DVec3::ZERO;
        let b = DVec3::X;
        assert_eq!(sample_line_shape(a, b, &LineShape::Straight, 8), vec![a, b]);
        assert_eq!(
            sample_line_shape(a, b, &LineShape::Project(vec!["sphere".into()]), 8),
            vec![a, b]
        );
        let middle = DVec3::new(0.5, 1.0, 0.0);
        assert_eq!(
            sample_line_shape(a, b, &LineShape::PolyLine(vec![middle]), 8),
            vec![a, middle, b]
        );
    }

    #[test]
    fn both_arc_forms_give_the_same_circle_and_points_along_spread_evenly() {
        let through = LineShape::ArcThroughPoint(DVec3::Y);
        let a = arc_geometry(DVec3::X, -DVec3::X, &through).unwrap();
        assert!((a.angle_rad - PI).abs() < 1e-12 && (a.radius - 1.0).abs() < 1e-12);
        let by_angle = LineShape::ArcAngleAxis {
            angle_deg: 180.0,
            axis: a.axis,
        };
        let b = arc_geometry(DVec3::X, -DVec3::X, &by_angle).unwrap();
        assert!(a.centre.distance(b.centre) < 1e-12);
        assert!(b.point_at(DVec3::X, 0.5).distance(DVec3::Y) < 1e-12);
        let along = points_along(DVec3::X, -DVec3::X, &through, 1);
        assert!(along[0].distance(DVec3::Y) < 1e-3, "{along:?}");
        let straight = points_along(DVec3::ZERO, DVec3::X * 4.0, &LineShape::Straight, 3);
        assert!(straight[1].distance(DVec3::X * 2.0) < 1e-12);
        assert!(
            arc_geometry(
                DVec3::ZERO,
                DVec3::X,
                &LineShape::ArcThroughPoint(DVec3::X * 0.5)
            )
            .is_none()
        );
    }

    #[test]
    fn curves_leave_their_ends_along_their_tangents() {
        let half = LineShape::ArcThroughPoint(DVec3::Y);
        let at_start = end_direction(DVec3::X, -DVec3::X, &half, true).unwrap();
        assert!(at_start.distance(DVec3::Y) < 1e-12, "{at_start}");
        let at_end = end_direction(DVec3::X, -DVec3::X, &half, false).unwrap();
        assert!(
            at_end.distance(DVec3::Y) < 1e-12,
            "both ends rise into the half circle"
        );
        let spline = LineShape::Spline(vec![DVec3::new(0.0, 1.0, 0.0), DVec3::new(2.0, 1.0, 0.0)]);
        let out = end_direction(DVec3::ZERO, DVec3::X * 3.0, &spline, false).unwrap();
        assert!(out.distance(DVec3::new(-1.0, 1.0, 0.0).normalize()) < 1e-12);
        assert_eq!(end_handle(&spline, false), Some(1));
        assert_eq!(end_handle(&LineShape::Straight, true), None);
        let straight = end_direction(DVec3::ZERO, DVec3::X * 2.0, &LineShape::Straight, false);
        assert_eq!(straight, Some(-DVec3::X));
    }

    #[test]
    fn an_arc_through_points_on_one_line_is_drawn_straight() {
        let shape = LineShape::ArcThroughPoint(DVec3::new(0.5, 0.0, 0.0));
        assert_eq!(
            sample_line_shape(DVec3::ZERO, DVec3::X, &shape, 8),
            vec![DVec3::ZERO, DVec3::X]
        );
    }
}
