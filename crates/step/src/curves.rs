//! The curves edges run along, and the points an edge is drawn through.

use std::f64::consts::TAU;

use glam::DVec3;

use crate::Fineness;
use crate::splines::SplineCurve;

/// A place with three directions, right-handed.
#[derive(Clone, Copy, Debug)]
pub struct Frame {
    /// The place.
    pub origin: DVec3,
    /// The first direction.
    pub x: DVec3,
    /// The second.
    pub y: DVec3,
    /// The third: an axis, or the normal.
    pub z: DVec3,
}

impl Frame {
    /// The frame at `origin` about `axis`, its first direction as near to `reference` as can
    /// be.
    pub fn new(origin: DVec3, axis: Option<DVec3>, reference: Option<DVec3>) -> Self {
        let z = axis.and_then(DVec3::try_normalize).unwrap_or(DVec3::Z);
        let across = |v: DVec3| (v - z * v.dot(z)).try_normalize();
        let x = (reference.and_then(DVec3::try_normalize))
            .filter(|x| x.cross(z).length() > 1e-9)
            .and_then(across)
            .or_else(|| across(DVec3::X).filter(|_| z.x.abs() < 0.999))
            .unwrap_or_else(|| across(DVec3::Y).unwrap_or(DVec3::Y));
        Self {
            origin,
            x,
            y: z.cross(x),
            z,
        }
    }

    /// The coordinates of `point` in this frame.
    pub fn local(&self, point: DVec3) -> DVec3 {
        let d = point - self.origin;
        DVec3::new(d.dot(self.x), d.dot(self.y), d.dot(self.z))
    }

    /// The direction with these coordinates.
    pub fn turned(&self, d: DVec3) -> DVec3 {
        self.x * d.x + self.y * d.y + self.z * d.z
    }

    /// The point with these coordinates.
    pub fn place(&self, local: DVec3) -> DVec3 {
        self.origin + self.turned(local)
    }
}

/// A curve.
#[derive(Clone, Debug)]
pub enum Curve {
    /// A line through a point; the parameter counts lengths of the direction.
    Line(DVec3, DVec3),
    /// An ellipse, or a circle if both radii are the same.
    Ellipse(Frame, f64, f64),
    /// One branch of a hyperbola with its two half axes.
    Hyperbola(Frame, f64, f64),
    /// A parabola with its focal distance.
    Parabola(Frame, f64),
    /// A B-spline.
    Spline(SplineCurve),
    /// Straight pieces; the parameter counts them.
    Pieces(Vec<DVec3>),
}

impl Curve {
    /// The point at `t` and the derivative.
    pub fn at(&self, t: f64) -> (DVec3, DVec3) {
        let in_frame = |frame: &Frame, x: f64, y: f64, dx: f64, dy: f64| {
            (
                frame.place(DVec3::new(x, y, 0.0)),
                frame.turned(DVec3::new(dx, dy, 0.0)),
            )
        };
        match self {
            Curve::Line(point, direction) => (*point + *direction * t, *direction),
            Curve::Ellipse(frame, a, b) => {
                let (sin, cos) = t.sin_cos();
                in_frame(frame, a * cos, b * sin, -a * sin, b * cos)
            }
            Curve::Hyperbola(frame, a, b) => {
                let (sin, cos) = (t.sinh(), t.cosh());
                in_frame(frame, a * cos, b * sin, a * sin, b * cos)
            }
            Curve::Parabola(frame, f) => {
                in_frame(frame, f * t * t, 2.0 * f * t, 2.0 * f * t, 2.0 * f)
            }
            Curve::Spline(spline) => spline.at(t),
            Curve::Pieces(points) => {
                let last = points.len().saturating_sub(2);
                let index = (t.max(0.0) as usize).min(last);
                let (from, to) = (points[index], points[(index + 1).min(points.len() - 1)]);
                (from + (to - from) * (t - index as f64), to - from)
            }
        }
    }

    /// Where the curve starts and ends; `None` if it does not.
    pub fn domain(&self) -> Option<[f64; 2]> {
        match self {
            Curve::Line(..) | Curve::Hyperbola(..) | Curve::Parabola(..) => None,
            Curve::Ellipse(..) => Some([0.0, TAU]),
            Curve::Spline(spline) => Some(spline.knots.domain()),
            Curve::Pieces(points) => Some([0.0, points.len().saturating_sub(1) as f64]),
        }
    }

    /// After how much the curve is where it was, if it closes.
    pub fn period(&self) -> Option<f64> {
        let [start, end] = self.domain()?;
        let (from, to) = (self.at(start).0, self.at(end).0);
        let size = (from - self.at((start + end) / 2.0).0).length();
        let closes = matches!(self, Curve::Ellipse(..)) || (from - to).length() <= 1e-6 * size;
        closes.then_some(end - start)
    }

    /// Parameters between which the curve is smooth, over its whole domain.
    pub fn joints(&self) -> Vec<f64> {
        match self {
            Curve::Spline(spline) => spline.knots.distinct(),
            Curve::Pieces(points) => (0..points.len()).map(|i| i as f64).collect(),
            _ => self.domain().map(Vec::from).unwrap_or_default(),
        }
    }

    /// The parameter where the curve is nearest to `point`.
    pub fn nearest(&self, point: DVec3) -> f64 {
        match self {
            Curve::Line(origin, direction) => {
                (point - *origin).dot(*direction) / direction.length_squared()
            }
            Curve::Ellipse(frame, a, b) => {
                let p = frame.local(point);
                let t = (p.y / b).atan2(p.x / a).rem_euclid(TAU);
                if (a - b).abs() <= 1e-12 * a {
                    return t;
                }
                refined(|t| self.at(t), point, t, 0.2).rem_euclid(TAU)
            }
            Curve::Hyperbola(frame, _, b) => (frame.local(point).y / b).asinh(),
            Curve::Parabola(frame, f) => frame.local(point).y / (2.0 * f),
            Curve::Spline(_) | Curve::Pieces(_) => {
                let samples = Samples::of(&self.joints(), 8, |t| self.at(t).0);
                samples.nearest(|t| self.at(t), point)
            }
        }
    }
}

/// Points along a curve, to find the nearest place on it from.
#[derive(Clone, Debug)]
pub struct Samples {
    /// The parameters.
    parameters: Vec<f64>,
    /// The points there.
    points: Vec<DVec3>,
}

impl Samples {
    /// The points of `at` at `joints` and `n` steps between any two.
    pub fn of(joints: &[f64], n: u32, at: impl Fn(f64) -> DVec3) -> Self {
        let mut parameters: Vec<f64> = (joints.windows(2))
            .flat_map(|w| (0..n).map(move |i| w[0] + (w[1] - w[0]) * f64::from(i) / f64::from(n)))
            .collect();
        parameters.extend(joints.last());
        let points = parameters.iter().map(|t| at(*t)).collect();
        Self { parameters, points }
    }

    /// The parameter nearest to `point` on the curve the samples were taken of.
    pub fn nearest(&self, at: impl Fn(f64) -> (DVec3, DVec3), point: DVec3) -> f64 {
        let mut order: Vec<usize> = (0..self.points.len()).collect();
        let distance = |i: usize| self.points[i].distance_squared(point);
        order.sort_by(|a, b| distance(*a).total_cmp(&distance(*b)));
        let last = self.parameters.len() - 1;
        // The nearest sample need not be on the nearest stretch: the first few are tried.
        (order.iter().take(4))
            .map(|i| {
                let (low, high) = (i.saturating_sub(1), (i + 1).min(last));
                let reach = self.parameters[high] - self.parameters[low];
                let t = refined(&at, point, self.parameters[*i], reach);
                t.clamp(self.parameters[0], self.parameters[last])
            })
            .chain([self.parameters[0], self.parameters[last]])
            .map(|t| (t, at(t).0.distance_squared(point)))
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map_or(self.parameters[0], |(t, _)| t)
    }
}

/// `t` moved to where `at` is nearest to `point`, no farther than `reach`.
fn refined(at: impl Fn(f64) -> (DVec3, DVec3), point: DVec3, t: f64, reach: f64) -> f64 {
    let (low, high) = (t - reach, t + reach);
    let mut t = t;
    for _ in 0..30 {
        let (position, slope) = at(t);
        let length = slope.length_squared();
        if length == 0.0 {
            break;
        }
        let next = (t + (point - position).dot(slope) / length).clamp(low, high);
        let is_done = (next - t).abs() <= 1e-14 * (1.0 + t.abs());
        t = next;
        if is_done {
            break;
        }
    }
    t
}

/// The parameters to draw a curve through from `from` to `to`, both included, so that no
/// straight piece is farther from it than `fineness` allows, nor turns by more. `joints` are
/// parameters that are passed in any case.
pub fn steps(
    at: impl Fn(f64) -> (DVec3, DVec3),
    joints: &[f64],
    [from, to]: [f64; 2],
    fineness: &Fineness,
) -> Vec<f64> {
    let mut stops = vec![from];
    let gap = 1e-9 * (to - from).abs();
    stops.extend((joints.iter().copied()).filter(|t| *t > from + gap && *t < to - gap));
    stops.push(to);
    let mut out = vec![from];
    for stretch in stops.windows(2) {
        divide(&at, [stretch[0], stretch[1]], fineness, 0, &mut out);
        out.push(stretch[1]);
    }
    out
}

/// Halves `[from, to]` until each half is fine enough; the places in between go to `out`.
fn divide(
    at: &impl Fn(f64) -> (DVec3, DVec3),
    [from, to]: [f64; 2],
    fineness: &Fineness,
    depth: usize,
    out: &mut Vec<f64>,
) {
    const DEEPEST: usize = 14;
    let ((start, start_slope), (end, end_slope)) = (at(from), at(to));
    let chord = end - start;
    let is_flat = [0.25, 0.5, 0.75].iter().all(|part| {
        let point = at(from + (to - from) * part).0;
        fineness.is_near(point, start, end)
    });
    let turns = start_slope.angle_between(end_slope) > fineness.angle
        && chord.length() > fineness.smallest();
    if depth >= DEEPEST || (is_flat && !turns) {
        return;
    }
    let middle = (from + to) / 2.0;
    divide(at, [from, middle], fineness, depth + 1, out);
    out.push(middle);
    divide(at, [middle, to], fineness, depth + 1, out);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_frame_is_right_handed_whatever_it_is_given() {
        for (axis, reference) in [
            (None, None),
            (Some(DVec3::X), None),
            (Some(DVec3::X), Some(DVec3::X)),
            (Some(DVec3::new(1.0, 2.0, 3.0)), Some(DVec3::Y)),
        ] {
            let frame = Frame::new(DVec3::ONE, axis, reference);
            assert!((frame.x.cross(frame.y) - frame.z).length() < 1e-12);
            let p = DVec3::new(3.0, -2.0, 5.0);
            assert!((frame.place(frame.local(p)) - p).length() < 1e-12);
        }
    }

    #[test]
    fn the_nearest_place_is_found_on_every_curve() {
        let frame = Frame::new(DVec3::ONE, Some(DVec3::new(1.0, 1.0, 0.0)), None);
        let pieces = vec![DVec3::ZERO, DVec3::X, DVec3::ONE, DVec3::Z * 3.0];
        for (curve, t) in [
            (Curve::Line(DVec3::X, DVec3::Y * 3.0), 0.7),
            (Curve::Ellipse(frame, 5.0, 2.0), 4.0),
            (Curve::Ellipse(frame, 5.0, 5.0), 6.1),
            (Curve::Hyperbola(frame, 2.0, 1.0), -0.8),
            (Curve::Parabola(frame, 0.5), 1.5),
            (Curve::Pieces(pieces), 1.6),
        ] {
            assert!((curve.nearest(curve.at(t).0) - t).abs() < 1e-7, "{curve:?}");
        }
    }

    #[test]
    fn a_circle_is_drawn_as_finely_as_asked() {
        let circle = Curve::Ellipse(Frame::new(DVec3::ZERO, None, None), 10.0, 10.0);
        let fineness = Fineness {
            deviation: 0.01,
            angle: 1.0,
        };
        let steps = steps(|t| circle.at(t), &circle.joints(), [0.0, TAU], &fineness);
        assert_eq!(steps.first(), Some(&0.0));
        assert_eq!(steps.last(), Some(&TAU));
        for pair in steps.windows(2) {
            let sagitta = 10.0 * (1.0 - ((pair[1] - pair[0]) / 2.0).cos());
            assert!(sagitta <= 0.0101, "{sagitta}");
        }
        assert!(steps.len() < 150, "{}", steps.len());
    }
}
