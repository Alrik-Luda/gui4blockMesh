//! B-splines: the curves and surfaces of free form, plain and rational.

use glam::{DVec3, DVec4};

/// The knots and the degree of one direction.
#[derive(Clone, Debug)]
pub struct Knots {
    /// The degree.
    pub degree: usize,
    /// The knots, each as often as it counts.
    pub all: Vec<f64>,
}

/// More than the highest degree CAD programs write.
const HIGHEST_DEGREE: usize = 25;

impl Knots {
    /// Checks that `all` fits `n` control points of `degree`.
    pub fn new(degree: usize, all: Vec<f64>, n: usize) -> Option<Self> {
        let is_right = (1..=HIGHEST_DEGREE).contains(&degree)
            && n > degree
            && all.len() == n + degree + 1
            && all.windows(2).all(|w| w[0] <= w[1])
            && all[degree] < all[n];
        is_right.then_some(Self { degree, all })
    }

    /// Where the curve starts and ends.
    pub fn domain(&self) -> [f64; 2] {
        let n = self.all.len() - self.degree - 1;
        [self.all[self.degree], self.all[n]]
    }

    /// The different knots of the domain.
    pub fn distinct(&self) -> Vec<f64> {
        let n = self.all.len() - self.degree - 1;
        let mut knots = self.all[self.degree..=n].to_vec();
        knots.dedup();
        knots
    }

    /// The first control point that counts at `t`, and how much each from it on counts there,
    /// with the derivative of that.
    fn weights(&self, t: f64) -> (usize, [f64; HIGHEST_DEGREE + 1], [f64; HIGHEST_DEGREE + 1]) {
        let (p, u) = (self.degree, &self.all);
        let n = u.len() - p - 1;
        let [low, high] = self.domain();
        let t = t.clamp(low, high);
        let span = (u[p..n].partition_point(|knot| *knot <= t) + p - 1).clamp(p, n - 1);
        // An empty span at the end of a clamped curve: the last one that is not.
        let span = (p..=span).rev().find(|s| u[*s] < u[s + 1]).unwrap_or(span);
        let mut values = [0.0; HIGHEST_DEGREE + 1];
        let mut below = [0.0; HIGHEST_DEGREE + 1];
        values[0] = 1.0;
        for k in 1..=p {
            if k == p {
                below = values;
            }
            let mut saved = 0.0;
            for r in 0..k {
                let (right, left) = (u[span + r + 1], u[span + 1 + r - k]);
                let part = values[r] / (right - left);
                values[r] = saved + (right - t) * part;
                saved = (t - left) * part;
            }
            values[k] = saved;
        }
        let mut slopes = [0.0; HIGHEST_DEGREE + 1];
        for (r, slope) in slopes.iter_mut().enumerate().take(p + 1) {
            // The two functions of one degree less this one is made of.
            let step = |i: usize| {
                let width = u[i + p] - u[i];
                if width > 0.0 { p as f64 / width } else { 0.0 }
            };
            let i = span - p + r;
            if r > 0 {
                *slope += below[r - 1] * step(i);
            }
            if r < p {
                *slope -= below[r] * step(i + 1);
            }
        }
        (span - p, values, slopes)
    }
}

/// The point and the derivative from their homogeneous forms.
fn projected(point: DVec4, slope: DVec4) -> (DVec3, DVec3) {
    let at = point.truncate() / point.w;
    (at, (slope.truncate() - at * slope.w) / point.w)
}

/// A control point with its weight, multiplied in.
pub fn weighted(point: DVec3, weight: f64) -> DVec4 {
    (point * weight).extend(weight)
}

/// A curve.
#[derive(Clone, Debug)]
pub struct SplineCurve {
    /// Its knots.
    pub knots: Knots,
    /// Its control points, weights multiplied in.
    pub points: Vec<DVec4>,
}

impl SplineCurve {
    /// The point at `t` and the derivative.
    pub fn at(&self, t: f64) -> (DVec3, DVec3) {
        let (first, values, slopes) = self.knots.weights(t);
        let (mut point, mut slope) = (DVec4::ZERO, DVec4::ZERO);
        for (r, control) in (self.points[first..].iter().enumerate()).take(self.knots.degree + 1) {
            point += *control * values[r];
            slope += *control * slopes[r];
        }
        projected(point, slope)
    }
}

/// A surface.
#[derive(Clone, Debug)]
pub struct SplineSurface {
    /// The knots of the first direction.
    pub u: Knots,
    /// The knots of the second.
    pub v: Knots,
    /// The control points, weights multiplied in, those of one `u` together.
    pub points: Vec<DVec4>,
}

impl SplineSurface {
    /// The point at `u`, `v` and the two derivatives.
    pub fn at(&self, u: f64, v: f64) -> (DVec3, DVec3, DVec3) {
        let n_v = self.v.all.len() - self.v.degree - 1;
        let (first_u, values_u, slopes_u) = self.u.weights(u);
        let (first_v, values_v, slopes_v) = self.v.weights(v);
        let (mut point, mut along_u, mut along_v) = (DVec4::ZERO, DVec4::ZERO, DVec4::ZERO);
        for r in 0..=self.u.degree {
            let row = (first_u + r) * n_v + first_v;
            let (mut value, mut slope) = (DVec4::ZERO, DVec4::ZERO);
            for (s, control) in self.points[row..=row + self.v.degree].iter().enumerate() {
                value += *control * values_v[s];
                slope += *control * slopes_v[s];
            }
            point += value * values_u[r];
            along_u += value * slopes_u[r];
            along_v += slope * values_u[r];
        }
        let (at, du) = projected(point, along_u);
        (at, du, projected(point, along_v).1)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_rational_quarter_is_a_circle() {
        let knots = Knots::new(2, vec![0.0, 0.0, 0.0, 1.0, 1.0, 1.0], 3).unwrap();
        let points = vec![
            weighted(DVec3::X, 1.0),
            weighted(DVec3::X + DVec3::Y, 0.5f64.sqrt()),
            weighted(DVec3::Y, 1.0),
        ];
        let curve = SplineCurve { knots, points };
        for i in 0..=10 {
            let (point, slope) = curve.at(f64::from(i) / 10.0);
            assert!((point.length() - 1.0).abs() < 1e-14);
            assert!(point.dot(slope).abs() < 1e-13, "across the radius");
        }
        assert!((curve.at(1.0).0 - DVec3::Y).length() < 1e-14);
    }

    #[test]
    fn derivatives_are_those_of_the_points() {
        let all = vec![0.0, 0.0, 0.0, 0.0, 1.0, 1.0, 2.5, 4.0, 4.0, 4.0, 4.0];
        let knots = Knots::new(3, all, 7).unwrap();
        let points = (0..7)
            .map(f64::from)
            .map(|i| weighted(DVec3::new(i, (i * 1.7).sin(), i * i * 0.1), 1.0 + 0.1 * i))
            .collect();
        let curve = SplineCurve { knots, points };
        for t in [0.1, 0.7, 1.4, 2.2, 3.9] {
            let h = 1e-6;
            let by_points = (curve.at(t + h).0 - curve.at(t - h).0) / (2.0 * h);
            assert!((curve.at(t).1 - by_points).length() < 1e-6, "at {t}");
        }
    }

    #[test]
    fn knots_that_do_not_fit_are_refused() {
        assert!(Knots::new(2, vec![0.0, 0.0, 1.0, 1.0], 3).is_none());
        assert!(Knots::new(1, vec![0.0, 0.0, 0.0, 0.0], 2).is_none());
    }
}
