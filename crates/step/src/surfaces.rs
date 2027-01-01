//! The surfaces faces lie on: the point at two parameters, and the parameters of a point.

use std::f64::consts::{FRAC_PI_2, TAU};

use glam::{DVec2, DVec3};

use crate::curves::{Curve, Frame, Samples};
use crate::splines::SplineSurface;

/// What a surface is.
#[derive(Clone, Debug)]
pub enum Kind {
    /// A plane.
    Plane(Frame),
    /// A cylinder about the frame's axis.
    Cylinder(Frame, f64),
    /// A cone: the radius at the frame's origin, and how much it grows along the axis.
    Cone(Frame, f64, f64),
    /// A sphere.
    Sphere(Frame, f64),
    /// A torus: the radius of its ring, and that of its tube.
    Torus(Frame, f64, f64),
    /// A curve drawn along a direction.
    Extruded(Curve, DVec3),
    /// A curve turned about the frame's axis.
    Revolved(Curve, Frame),
    /// A B-spline surface.
    Spline(Box<SplineSurface>),
    /// Another surface, this far out along its normal.
    Offset(Box<Surface>, f64),
}

/// A surface, with what is worked out once for all its points.
#[derive(Clone, Debug)]
pub struct Surface {
    kind: Kind,
    /// After how much of each parameter it is where it was, if it closes.
    pub periods: [Option<f64>; 2],
    /// Where each parameter starts and ends, if it does.
    pub ends: [Option<[f64; 2]>; 2],
    /// The values of the second parameter where all of the first are one point.
    pub poles: Vec<f64>,
    /// Points on it, to find the parameters of others from.
    samples: Found,
}

/// What [`Surface`] looks for parameters with.
#[derive(Clone, Debug)]
enum Found {
    /// Nothing: a formula gives them.
    ByFormula,
    /// Points along the curve that was extruded or revolved, in its flat form.
    Along(Samples),
    /// Points all over the surface.
    Over(Vec<(DVec2, DVec3)>),
}

/// Most samples along one direction of a B-spline surface.
const MOST_SAMPLES: usize = 60;

impl Surface {
    /// The surface of `kind`; `about` is a point of the face on it, and `reach` a length its
    /// face does not exceed.
    pub fn new(kind: Kind, about: DVec3, reach: f64) -> Self {
        let mut surface = Self {
            kind,
            periods: [None; 2],
            ends: [None; 2],
            poles: Vec::new(),
            samples: Found::ByFormula,
        };
        match &surface.kind {
            Kind::Plane(_) => {}
            Kind::Cylinder(..) => surface.periods = [Some(TAU), None],
            Kind::Cone(_, radius, growth) => {
                surface.periods = [Some(TAU), None];
                surface.poles = vec![-radius / growth];
            }
            Kind::Sphere(..) => {
                surface.periods = [Some(TAU), None];
                surface.ends = [None, Some([-FRAC_PI_2, FRAC_PI_2])];
                surface.poles = vec![-FRAC_PI_2, FRAC_PI_2];
            }
            Kind::Torus(..) => surface.periods = [Some(TAU), Some(TAU)],
            Kind::Extruded(curve, _) => {
                let joints = joints_near(curve, about, reach);
                surface.periods = [curve.period(), None];
                let flat = Samples::of(&joints, 8, |t| surface.flat(curve.at(t).0));
                surface.samples = Found::Along(flat);
            }
            Kind::Revolved(curve, frame) => {
                let joints = joints_near(curve, about, reach);
                surface.periods = [Some(TAU), curve.period()];
                let flat = Samples::of(&joints, 8, |t| surface.flat(curve.at(t).0));
                let is_on_axis = |t: &f64| {
                    let p = frame.local(curve.at(*t).0);
                    p.x.hypot(p.y) <= 1e-7 * reach
                };
                if surface.periods[1].is_none() {
                    let ends = curve.domain().unwrap_or([0.0; 2]);
                    surface.poles = ends.into_iter().filter(is_on_axis).collect();
                    if let Curve::Line(origin, direction) = curve {
                        surface.poles = where_on_axis(frame, *origin, *direction);
                    }
                    surface.ends = [None, curve.domain()];
                }
                surface.samples = Found::Along(flat);
            }
            Kind::Spline(spline) => {
                let (u, v) = (spline.u.domain(), spline.v.domain());
                let rows: [Vec<f64>; 2] = [&spline.u, &spline.v].map(|knots| {
                    let knots = (knots.distinct(), knots.degree as u32 + 1);
                    let n = MOST_SAMPLES as u32 / knots.0.len().max(1) as u32;
                    between(&knots.0, knots.1.min(n.max(1)))
                });
                let at = |u: f64, v: f64| spline.at(u, v).0;
                let is_same = |a: &dyn Fn(f64) -> DVec3, b: &dyn Fn(f64) -> DVec3, row: &[f64]| {
                    row.iter().all(|t| (a(*t) - b(*t)).length() <= 1e-6 * reach)
                };
                let closes_u = is_same(&|t| at(u[0], t), &|t| at(u[1], t), &rows[1]);
                let closes_v = is_same(&|t| at(t, v[0]), &|t| at(t, v[1]), &rows[0]);
                surface.periods = [
                    closes_u.then_some(u[1] - u[0]),
                    closes_v.then_some(v[1] - v[0]),
                ];
                surface.ends = [(!closes_u).then_some(u), (!closes_v).then_some(v)];
                surface.poles = (v.into_iter())
                    .filter(|v| is_same(&|t| at(t, *v), &|_| at(u[0], *v), &rows[0]))
                    .collect();
                let over = (rows[0].iter())
                    .flat_map(|u| rows[1].iter().map(move |v| DVec2::new(*u, *v)))
                    .map(|uv| (uv, at(uv.x, uv.y)))
                    .collect();
                surface.samples = Found::Over(over);
            }
            Kind::Offset(base, _) => {
                surface.periods = base.periods;
                surface.ends = base.ends;
                surface.poles.clone_from(&base.poles);
                surface.samples = base.samples.clone();
            }
        }
        surface
    }

    /// The point at `uv` and the two derivatives; the normal is along their cross product.
    pub fn at(&self, uv: DVec2) -> (DVec3, DVec3, DVec3) {
        let (u, v) = (uv.x, uv.y);
        let (sin, cos) = u.sin_cos();
        match &self.kind {
            Kind::Plane(f) => (f.place(DVec3::new(u, v, 0.0)), f.x, f.y),
            Kind::Cylinder(f, r) => (
                f.place(DVec3::new(r * cos, r * sin, v)),
                f.turned(DVec3::new(-r * sin, r * cos, 0.0)),
                f.z,
            ),
            Kind::Cone(f, radius, growth) => {
                let r = radius + growth * v;
                (
                    f.place(DVec3::new(r * cos, r * sin, v)),
                    f.turned(DVec3::new(-r * sin, r * cos, 0.0)),
                    f.turned(DVec3::new(growth * cos, growth * sin, 1.0)),
                )
            }
            Kind::Sphere(f, r) => {
                let (up, out) = v.sin_cos();
                (
                    f.place(DVec3::new(out * cos, out * sin, up) * *r),
                    f.turned(DVec3::new(-out * sin, out * cos, 0.0) * *r),
                    f.turned(DVec3::new(-up * cos, -up * sin, out) * *r),
                )
            }
            Kind::Torus(f, ring, tube) => {
                let (up, out) = v.sin_cos();
                let r = ring + tube * out;
                (
                    f.place(DVec3::new(r * cos, r * sin, tube * up)),
                    f.turned(DVec3::new(-r * sin, r * cos, 0.0)),
                    f.turned(DVec3::new(-up * cos, -up * sin, out) * *tube),
                )
            }
            Kind::Extruded(curve, direction) => {
                let (point, slope) = curve.at(wrapped(u, curve));
                (point + *direction * v, slope, *direction)
            }
            Kind::Revolved(curve, f) => {
                let (point, slope) = curve.at(wrapped(v, curve));
                let turn = |d: DVec3| {
                    f.turned(DVec3::new(
                        d.x * cos - d.y * sin,
                        d.x * sin + d.y * cos,
                        d.z,
                    ))
                };
                let local = f.local(point);
                let slope = DVec3::new(slope.dot(f.x), slope.dot(f.y), slope.dot(f.z));
                (
                    f.origin + turn(local),
                    turn(DVec3::new(-local.y, local.x, 0.0)),
                    turn(slope),
                )
            }
            Kind::Spline(spline) => {
                let into = |t: f64, i: usize, [low, high]: [f64; 2]| match self.periods[i] {
                    Some(period) if !(low..=high).contains(&t) => {
                        low + (t - low).rem_euclid(period)
                    }
                    _ => t.clamp(low, high),
                };
                spline.at(into(u, 0, spline.u.domain()), into(v, 1, spline.v.domain()))
            }
            Kind::Offset(base, distance) => {
                let point = |uv: DVec2| {
                    let (point, du, dv) = base.at(uv);
                    point + du.cross(dv).normalize_or_zero() * *distance
                };
                let slope = |step: DVec2| (point(uv + step) - point(uv - step)) / (2.0 * 1e-6);
                (point(uv), slope(DVec2::X * 1e-6), slope(DVec2::Y * 1e-6))
            }
        }
    }

    /// The point at `uv`.
    pub fn point(&self, uv: DVec2) -> DVec3 {
        self.at(uv).0
    }

    /// The unit normal at `uv`; zero at a pole.
    pub fn normal(&self, uv: DVec2) -> DVec3 {
        let (_, du, dv) = self.at(uv);
        du.cross(dv).normalize_or_zero()
    }

    /// Points all over a surface that has no edge of its own; none for others.
    pub fn all_over(&self) -> Vec<DVec3> {
        let ranges = [0, 1].map(|i| self.ends[i].or(self.periods[i].map(|p| [0.0, p])));
        let [Some(u), Some(v)] = ranges else {
            return Vec::new();
        };
        let part = |[low, high]: [f64; 2], i: u32| low + (high - low) * f64::from(i) / 8.0;
        (0..81)
            .map(|i| self.point(DVec2::new(part(u, i / 9), part(v, i % 9))))
            .collect()
    }

    /// True for a plane.
    pub fn is_plane(&self) -> bool {
        matches!(self.kind, Kind::Plane(_))
    }

    /// About how large a step along each parameter may be at `uv`: the chord stays within
    /// `deviation` of the surface and turns by no more than `angle`. Infinite where the
    /// surface is straight.
    pub fn step(&self, uv: DVec2, deviation: f64, angle: f64) -> DVec2 {
        let (_, du, dv) = self.at(uv);
        let normal = du.cross(dv).normalize_or_zero();
        let spans = [0, 1].map(|i| {
            let ends = self.ends[i].map(|[low, high]| high - low);
            ends.or(self.periods[i]).unwrap_or(TAU)
        });
        let along = |axis: usize, slope: DVec3| {
            let h = 1e-3 * spans[axis];
            let mut ahead = uv;
            ahead[axis] += h;
            let mut behind = uv;
            behind[axis] -= h;
            let [after, before] = [self.at(ahead), self.at(behind)];
            let slopes = if axis == 0 {
                after.1 - before.1
            } else {
                after.2 - before.2
            };
            let bend = (slopes / (2.0 * h)).dot(normal).abs();
            // Straight but for rounding.
            if bend * spans[axis] <= 1e-6 * slope.length() {
                return f64::INFINITY;
            }
            (8.0 * deviation / bend)
                .sqrt()
                .min(angle * slope.length() / bend)
        };
        DVec2::new(along(0, du), along(1, dv))
    }

    /// `point` without what does not tell places on the curve apart: the way along an
    /// extrusion, the angle of a revolution.
    fn flat(&self, point: DVec3) -> DVec3 {
        match &self.kind {
            Kind::Extruded(_, direction) => point.reject_from(*direction),
            Kind::Revolved(_, frame) => {
                let p = frame.local(point);
                DVec3::new(p.x.hypot(p.y), 0.0, p.z)
            }
            _ => point,
        }
    }

    /// The derivative of [`Self::flat`] at `point` along `slope`.
    fn flat_slope(&self, point: DVec3, slope: DVec3) -> DVec3 {
        match &self.kind {
            Kind::Extruded(_, direction) => slope.reject_from(*direction),
            Kind::Revolved(_, frame) => {
                let (p, out) = (frame.local(point), frame.local(point + slope));
                let d = out - p;
                let r = p.x.hypot(p.y);
                let outward = if r > 0.0 {
                    (p.x * d.x + p.y * d.y) / r
                } else {
                    d.x.hypot(d.y)
                };
                DVec3::new(outward, 0.0, d.z)
            }
            _ => slope,
        }
    }

    /// The parameters of `point`, which is on the surface but for `tolerance`. `near` are
    /// those of the point before it, if there was one: where a surface comes back to the same
    /// place, the parameters go on from there.
    pub fn parameters(&self, point: DVec3, near: Option<DVec2>, tolerance: f64) -> DVec2 {
        match &self.kind {
            Kind::Plane(f) => f.local(point).truncate(),
            Kind::Cylinder(f, _) | Kind::Cone(f, ..) => {
                let p = f.local(point);
                DVec2::new(p.y.atan2(p.x), p.z)
            }
            Kind::Sphere(f, _) => {
                let p = f.local(point);
                DVec2::new(p.y.atan2(p.x), p.z.atan2(p.x.hypot(p.y)))
            }
            Kind::Torus(f, ring, _) => {
                let p = f.local(point);
                DVec2::new(p.y.atan2(p.x), p.z.atan2(p.x.hypot(p.y) - ring))
            }
            Kind::Extruded(curve, direction) => {
                let u = self.along(curve, point);
                let start = curve.at(u).0;
                let v = (point - start).dot(*direction) / direction.length_squared();
                DVec2::new(u, v)
            }
            Kind::Revolved(curve, frame) => {
                let v = self.along(curve, point);
                let (from, to) = (frame.local(curve.at(v).0), frame.local(point));
                DVec2::new(to.y.atan2(to.x) - from.y.atan2(from.x), v)
            }
            Kind::Spline(_) | Kind::Offset(..) => {
                let distance = |uv: DVec2| self.point(uv).distance(point);
                if let Some(uv) = near.map(|near| self.refined(point, near))
                    && distance(uv) <= tolerance
                {
                    return uv;
                }
                let Found::Over(samples) = &self.samples else {
                    // An offset of a shape known by formula: straight over it.
                    return match &self.kind {
                        Kind::Offset(base, _) => base.parameters(point, near, tolerance),
                        _ => DVec2::ZERO,
                    };
                };
                let mut order: Vec<(f64, DVec2)> = (samples.iter())
                    .map(|(uv, sample)| (sample.distance_squared(point), *uv))
                    .collect();
                let n = order.len().min(6);
                order.select_nth_unstable_by(n - 1, |a, b| a.0.total_cmp(&b.0));
                (order[..n].iter())
                    .map(|(_, uv)| self.refined(point, *uv))
                    .map(|uv| (distance(uv), uv))
                    .min_by(|a, b| a.0.total_cmp(&b.0))
                    .map_or(DVec2::ZERO, |(_, uv)| uv)
            }
        }
    }

    /// The parameter of the curve this surface is made of where `point` belongs.
    fn along(&self, curve: &Curve, point: DVec3) -> f64 {
        let Found::Along(samples) = &self.samples else {
            return 0.0;
        };
        let at = |t: f64| {
            let (point, slope) = curve.at(t);
            (self.flat(point), self.flat_slope(point, slope))
        };
        samples.nearest(at, self.flat(point))
    }

    /// `uv` moved to where the surface is nearest to `point`.
    fn refined(&self, point: DVec3, uv: DVec2) -> DVec2 {
        let mut uv = uv;
        let mut best = (f64::INFINITY, uv);
        for _ in 0..20 {
            let (at, du, dv) = self.at(uv);
            let miss = point - at;
            let distance = miss.length();
            if distance < best.0 {
                best = (distance, uv);
            }
            let (a, b, c) = (du.dot(du), du.dot(dv), dv.dot(dv));
            let (p, q) = (miss.dot(du), miss.dot(dv));
            let area = a * c - b * b;
            let step = if area > 1e-14 * a * c {
                DVec2::new(c * p - b * q, a * q - b * p) / area
            } else {
                // One direction stands still, as at a pole: along the other only.
                DVec2::new(
                    if a > c { p / a } else { 0.0 },
                    if c >= a && c > 0.0 { q / c } else { 0.0 },
                )
            };
            let next = self.within(uv + step);
            if (next - uv).length() <= 1e-14 * (1.0 + uv.length()) {
                break;
            }
            uv = next;
        }
        best.1
    }

    /// `uv` with each parameter that ends kept between its ends.
    fn within(&self, uv: DVec2) -> DVec2 {
        let keep = |t: f64, i: usize| match self.ends[i] {
            Some([low, high]) => t.clamp(low, high),
            None => t,
        };
        DVec2::new(keep(uv.x, 0), keep(uv.y, 1))
    }
}

/// Where the line through `origin` along `direction` meets the axis of `frame`.
fn where_on_axis(frame: &Frame, origin: DVec3, direction: DVec3) -> Vec<f64> {
    let start = frame.local(origin).truncate();
    let along = DVec2::new(direction.dot(frame.x), direction.dot(frame.y));
    if along.length_squared() <= 1e-18 * direction.length_squared() {
        return Vec::new();
    }
    let t = -start.dot(along) / along.length_squared();
    let miss = (start + along * t).length();
    (miss <= 1e-9 * (1.0 + start.length()))
        .then_some(t)
        .into_iter()
        .collect()
}

/// `t` brought into the domain of a curve that closes.
fn wrapped(t: f64, curve: &Curve) -> f64 {
    match (curve.domain(), curve) {
        (Some([low, high]), Curve::Spline(_) | Curve::Pieces(_)) if t < low || t > high => {
            match curve.period() {
                Some(period) => low + (t - low).rem_euclid(period),
                None => t.clamp(low, high),
            }
        }
        _ => t,
    }
}

/// The joints of `curve`, or for one without an end those of the stretch about the point
/// nearest to `about`.
fn joints_near(curve: &Curve, about: DVec3, reach: f64) -> Vec<f64> {
    if curve.domain().is_some() {
        return curve.joints();
    }
    let middle = curve.nearest(about);
    let half = match curve {
        Curve::Line(_, direction) => 4.0 * reach / direction.length(),
        _ => 6.0,
    };
    let n = 16;
    (0..=n)
        .map(|i| middle + half * (2.0 * f64::from(i) / f64::from(n) - 1.0))
        .collect()
}

/// `knots` with `n - 1` places between any two.
fn between(knots: &[f64], n: u32) -> Vec<f64> {
    let mut out: Vec<f64> = (knots.windows(2))
        .flat_map(|w| (0..n).map(move |i| w[0] + (w[1] - w[0]) * f64::from(i) / f64::from(n)))
        .collect();
    out.extend(knots.last());
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parameters_and_points_belong_together() {
        let frame = Frame::new(DVec3::ONE, Some(DVec3::new(1.0, 2.0, 0.5)), None);
        let slanted = Curve::Line(
            frame.place(DVec3::X * 2.0),
            frame.turned(DVec3::new(0.3, 0.0, 1.0)),
        );
        let kinds = [
            Kind::Plane(frame),
            Kind::Cylinder(frame, 2.0),
            Kind::Cone(frame, 2.0, 0.3),
            Kind::Sphere(frame, 2.0),
            Kind::Torus(frame, 5.0, 2.0),
            Kind::Extruded(
                Curve::Ellipse(frame, 3.0, 2.0),
                frame.turned(DVec3::new(0.2, 0.0, 1.0)),
            ),
            Kind::Revolved(slanted, frame),
            Kind::Offset(
                Box::new(Surface::new(Kind::Cylinder(frame, 2.0), DVec3::ONE, 5.0)),
                0.5,
            ),
        ];
        for kind in kinds {
            let surface = Surface::new(kind, frame.origin, 5.0);
            for uv in [DVec2::new(0.4, 0.3), DVec2::new(1.9, -0.6)] {
                let point = surface.point(uv);
                let found = surface.parameters(point, None, 1e-9);
                assert!((found - uv).length() < 1e-6, "{surface:?}: {uv} {found}");
                let h = 1e-6;
                let (_, du, dv) = surface.at(uv);
                let by_points = (surface.point(uv + DVec2::X * h) - point) / h;
                assert!((du - by_points).length() < 1e-4, "{surface:?}");
                let by_points = (surface.point(uv + DVec2::Y * h) - point) / h;
                assert!((dv - by_points).length() < 1e-4, "{surface:?}");
            }
        }
    }
}
