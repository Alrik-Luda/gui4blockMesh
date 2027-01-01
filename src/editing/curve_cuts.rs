//! Cutting the curve of an edge in two: where the cut lies, and the shapes of both parts,
//! which follow the curve as it was.
//!
//! Arcs and polylines are cut exactly. A spline cannot be (its shape between two points
//! depends on the points beyond), so each part of a spline or B-spline is a spline through as
//! many points of the old curve as it takes to stay within [`KEPT_SHARE`] of it.

use glam::DVec3;
use mesh_model::{BlockMeshModel, LineShape, VertexId, arc_geometry, sample_line_shape};

use super::subdivide::{length_shares, point_at_fraction};

/// Samples per span when measuring a curve by its length.
const N_SAMPLES: usize = 64;
/// Samples per span when comparing a part with the curve.
const N_CHECKED: usize = 16;
/// How far a part may be off the curve that was cut, as a share of the curve's length.
const KEPT_SHARE: f64 = 1e-3;
/// The most points a part of a spline gets.
const MAX_POINTS: usize = 24;
/// Points closer than this share of the curve's length to an end of a part are that end.
const SAME_SHARE: f64 = 1e-6;

/// The point at `fraction` of the length of the curve of `shape` from `start` to `end`.
fn point_on_curve(start: DVec3, end: DVec3, shape: &LineShape, fraction: f64) -> DVec3 {
    match arc_geometry(start, end, shape) {
        Some(arc) => arc.point_at(start, fraction),
        None => point_at_fraction(&sample_line_shape(start, end, shape, N_SAMPLES), fraction),
    }
}

/// The point at `fraction` of the length of the edge from `a` to `b` (its curve if a line
/// joins them, else straight).
pub(crate) fn point_on_edge(
    model: &BlockMeshModel,
    a: VertexId,
    b: VertexId,
    fraction: f64,
) -> Option<DVec3> {
    let at = |id: VertexId| model.vertex(id).map(|v| v.world_position);
    let (start, end) = (at(a)?, at(b)?);
    let Some(line) = model.find_line_between(a, b).and_then(|id| model.line(id)) else {
        return Some(start.lerp(end, fraction));
    };
    Some(if line.start == a {
        point_on_curve(start, end, &line.shape, fraction)
    } else {
        point_on_curve(end, start, &line.shape, 1.0 - fraction)
    })
}

/// The two parts of a curve from `start` to `end` cut at `fraction` of its length, as
/// shapes of the lines start→cut and cut→end.
pub(super) fn split_shape(
    shape: &LineShape,
    start: DVec3,
    end: DVec3,
    fraction: f64,
) -> (LineShape, LineShape) {
    let arc_through =
        |share: f64| LineShape::ArcThroughPoint(point_on_curve(start, end, shape, share));
    match shape {
        LineShape::ArcThroughPoint(_) => (
            arc_through(fraction / 2.0),
            arc_through((1.0 + fraction) / 2.0),
        ),
        LineShape::ArcAngleAxis { angle_deg, axis } => {
            let part = |share: f64| LineShape::ArcAngleAxis {
                angle_deg: angle_deg * share,
                axis: *axis,
            };
            (part(fraction), part(1.0 - fraction))
        }
        LineShape::PolyLine(points) => {
            let curve = CutCurve::of(shape, start, end);
            let part = |from: f64, to: f64| {
                let inside = curve.own_points_between(points, from, to);
                if inside.is_empty() {
                    LineShape::Straight
                } else {
                    LineShape::PolyLine(inside)
                }
            };
            (part(0.0, fraction), part(fraction, 1.0))
        }
        LineShape::Spline(points) => {
            let curve = CutCurve::of(shape, start, end);
            (
                curve.spline_between(points, 0.0, fraction),
                curve.spline_between(points, fraction, 1.0),
            )
        }
        LineShape::BSpline(_) => {
            // Its points are beside the curve, so they shape neither part.
            let curve = CutCurve::of(shape, start, end);
            (
                curve.spline_between(&[], 0.0, fraction),
                curve.spline_between(&[], fraction, 1.0),
            )
        }
        other => (other.clone(), other.clone()),
    }
}

/// A curve that is cut, as points along it with their shares of its length.
struct CutCurve {
    samples: Vec<DVec3>,
    shares: Vec<f64>,
}

impl CutCurve {
    fn of(shape: &LineShape, start: DVec3, end: DVec3) -> Self {
        let samples = sample_line_shape(start, end, shape, N_SAMPLES);
        let shares = length_shares(&samples);
        Self { samples, shares }
    }

    fn at(&self, share: f64) -> DVec3 {
        point_at_fraction(&self.samples, share)
    }

    /// Where along the curve each of `points`, which are on it in this order, lies.
    fn shares_of(&self, points: &[DVec3]) -> Vec<f64> {
        let mut from = 0;
        points
            .iter()
            .map(|point| {
                let nearest = (from..self.samples.len())
                    .min_by(|a, b| {
                        let distance = |i: usize| self.samples[i].distance(*point);
                        distance(*a).total_cmp(&distance(*b))
                    })
                    .unwrap_or(from);
                from = nearest;
                self.shares[nearest]
            })
            .collect()
    }

    /// Those of `points` that lie between the shares `from` and `to`, not at them.
    fn own_points_between(&self, points: &[DVec3], from: f64, to: f64) -> Vec<DVec3> {
        (points.iter().zip(self.shares_of(points)))
            .filter(|(_, share)| *share > from + SAME_SHARE && *share < to - SAME_SHARE)
            .map(|(point, _)| *point)
            .collect()
    }

    /// The spline that follows the curve from the share `from` to `to`: through those of
    /// `points` that are there, or through as many of the curve, evenly spread, as it takes.
    /// (Points at uneven distances would make such a spline swing out.)
    fn spline_between(&self, points: &[DVec3], from: f64, to: f64) -> LineShape {
        let (start, end) = (self.at(from), self.at(to));
        let old: Vec<DVec3> = std::iter::once(start)
            .chain(
                (self.samples.iter().zip(&self.shares))
                    .filter(|(_, share)| **share > from && **share < to)
                    .map(|(sample, _)| *sample),
            )
            .chain([end])
            .collect();
        let length: f64 = self.samples.windows(2).map(|w| w[0].distance(w[1])).sum();
        let is_close = |shape: &LineShape| {
            let new = sample_line_shape(start, end, shape, N_CHECKED);
            let is_near = |points: &[DVec3], line: &[DVec3]| {
                (points.iter()).all(|p| distance_to_line(*p, line) <= KEPT_SHARE * length)
            };
            is_near(&old, &new) && is_near(&new, &old)
        };
        let own = LineShape::Spline(self.own_points_between(points, from, to));
        if is_close(&LineShape::Straight) {
            return LineShape::Straight;
        }
        if is_close(&own) {
            return own;
        }
        // Somewhat closer towards the ends, where such a spline runs straight.
        let evenly = |n: usize| {
            let place = |k: usize| k as f64 / (n + 1) as f64;
            let eased = |x: f64| (x + (1.0 - (std::f64::consts::PI * x).cos()) / 2.0) / 2.0;
            let share = |k: usize| from + (to - from) * eased(place(k));
            LineShape::Spline((1..=n).map(|k| self.at(share(k))).collect())
        };
        (1..MAX_POINTS)
            .map(evenly)
            .find(is_close)
            .unwrap_or_else(|| evenly(MAX_POINTS))
    }
}

/// The distance of `point` from the polyline through `line`.
fn distance_to_line(point: DVec3, line: &[DVec3]) -> f64 {
    line.windows(2)
        .map(|w| {
            let along = w[1] - w[0];
            let share = (point - w[0]).dot(along) / along.length_squared().max(f64::MIN_POSITIVE);
            point.distance(w[0] + along * share.clamp(0.0, 1.0))
        })
        .fold(f64::INFINITY, f64::min)
}

#[cfg(test)]
mod tests {
    use super::*;

    const START: DVec3 = DVec3::ZERO;
    const END: DVec3 = DVec3::new(2.0, 0.0, 0.0);

    /// The furthest any point of the parts of `shape`, cut at `fraction`, is off the curve.
    fn off_after_cut(shape: &LineShape, fraction: f64) -> f64 {
        let whole = sample_line_shape(START, END, shape, 512);
        let cut = point_on_curve(START, END, shape, fraction);
        let (first, second) = split_shape(shape, START, END, fraction);
        [(START, cut, first), (cut, END, second)]
            .into_iter()
            .flat_map(|(a, b, part)| sample_line_shape(a, b, &part, 32))
            .map(|p| distance_to_line(p, &whole))
            .fold(0.0, f64::max)
    }

    #[test]
    fn a_curve_cut_in_two_keeps_its_shape() {
        let points = vec![
            DVec3::new(0.4, 0.6, 0.1),
            DVec3::new(1.0, 0.9, 0.3),
            DVec3::new(1.7, 0.4, 0.0),
        ];
        let one = vec![DVec3::new(1.0, 1.0, 0.0)];
        let exact = [
            LineShape::ArcThroughPoint(DVec3::new(1.0, 1.0, 0.0)),
            LineShape::ArcAngleAxis {
                angle_deg: 100.0,
                axis: DVec3::new(0.2, 0.0, 1.0),
            },
            LineShape::PolyLine(points.clone()),
            LineShape::PolyLine(one.clone()),
        ];
        let close = [
            LineShape::Spline(points.clone()),
            LineShape::Spline(one.clone()),
            LineShape::BSpline(points),
            LineShape::BSpline(one),
        ];
        for fraction in [0.05, 0.25, 0.5, 0.8] {
            for shape in &exact {
                let off = off_after_cut(shape, fraction);
                assert!(off < 1e-5, "{shape:?} at {fraction}: {off}");
            }
            for shape in &close {
                let off = off_after_cut(shape, fraction);
                assert!(off < 3.5e-3, "{shape:?} at {fraction}: {off}");
            }
        }
    }

    #[test]
    fn a_cut_through_a_point_of_the_curve_does_not_leave_it_in_a_part() {
        let middle = DVec3::new(1.0, 1.0, 0.0);
        let shape = LineShape::PolyLine(vec![middle]);
        assert_eq!(
            split_shape(&shape, START, END, 0.5),
            (LineShape::Straight, LineShape::Straight)
        );
        let (first, second) = split_shape(&LineShape::Spline(vec![middle]), START, END, 0.5);
        for part in [first, second] {
            let LineShape::Spline(points) = part else {
                panic!("the parts are curved");
            };
            assert!(points.iter().all(|p| p.distance(middle) > 0.05));
        }
    }

    #[test]
    fn an_arc_is_cut_on_the_circle() {
        let shape = LineShape::ArcThroughPoint(DVec3::new(1.0, 1.0, 0.0));
        let at = point_on_curve(START, END, &shape, 0.3);
        assert!((at.distance(DVec3::X) - 1.0).abs() < 1e-14, "{at}");
    }
}
