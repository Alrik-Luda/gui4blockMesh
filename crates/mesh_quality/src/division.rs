//! Where the cells of a block divide its edges: blockMesh's `lineDivide` for the shares, and
//! its edge classes for the points at them.

use geometry::{Surface, project_edge};
use glam::DVec3;
use mesh_model::{GradingEntry, LineShape, arc_geometry};

use crate::foam::{ROOT_SMALL, SMALL, V_SMALL};

/// How often a spline tries to come nearer to the shares it is asked for.
const SPLINE_ROUNDS: usize = 16;

/// The shares of the length at which `n_cells` cells divide an edge, from 0 to 1, as
/// blockMesh's `lineDivide` has them, step for step.
pub(crate) fn shares(entry: &GradingEntry, n_cells: usize) -> Vec<f64> {
    let mut shares = vec![0.0; n_cells + 1];
    shares[n_cells] = 1.0;
    let sections = entry.normalised_segments();
    if n_cells < sections.len() {
        for (i, share) in shares.iter_mut().enumerate().take(n_cells).skip(1) {
            *share = i as f64 / n_cells as f64;
        }
        return shares;
    }
    let mut start = 0.0;
    let mut first = 1;
    for (section, n) in sections.iter().zip(entry.section_cells(n_cells as u32)) {
        let n = n as usize;
        let end = (first + n).min(shares.len());
        let growth = if n > 1 {
            section.expansion.powf(1.0 / (n - 1) as f64)
        } else {
            0.0
        };
        for (i, share) in shares.iter_mut().enumerate().take(end).skip(first) {
            let k = i - first + 1;
            let part = if section.expansion == 1.0 {
                section.fraction * k as f64 / n as f64
            } else {
                section.fraction * (1.0 - growth.powf(k as f64)) / (1.0 - growth.powf(n as f64))
            };
            *share = start + part;
        }
        start = shares[end - 1];
        first = end;
    }
    shares
}

/// The points at `shares` of the edge from `start` to `end` along `shape`. `surfaces` are
/// those a projected edge is projected onto; without them it stays straight.
pub(crate) fn points_at(
    [start, end]: [DVec3; 2],
    shape: &LineShape,
    shares: &[f64],
    surfaces: &[&Surface],
    metres_per_unit: f64,
) -> Vec<DVec3> {
    let straight = |share: &f64| start + (end - start) * *share;
    let knots = |interior: &[DVec3]| {
        let mut knots = Vec::with_capacity(interior.len() + 2);
        knots.push(start);
        knots.extend_from_slice(interior);
        knots.push(end);
        knots
    };
    match shape {
        LineShape::Straight => shares.iter().map(straight).collect(),
        LineShape::Project(_) | LineShape::ProjectCurve(_) => {
            project_edge(surfaces, start, end, shares, metres_per_unit)
        }
        LineShape::ArcThroughPoint(_) | LineShape::ArcAngleAxis { .. } => {
            match arc_geometry(start, end, shape) {
                Some(arc) => shares.iter().map(|s| arc.point_at(start, *s)).collect(),
                None => shares.iter().map(straight).collect(),
            }
        }
        LineShape::PolyLine(interior) => {
            let line = PolyLine::new(knots(interior));
            shares.iter().map(|s| line.at(*s)).collect()
        }
        LineShape::Spline(interior) => {
            let knots = knots(interior);
            (shares.iter())
                .map(|s| on_spline(&knots, *s, catmull_rom))
                .collect()
        }
        LineShape::BSpline(interior) => {
            let knots = knots(interior);
            (shares.iter())
                .map(|s| on_spline(&knots, *s, b_spline))
                .collect()
        }
    }
}

/// Straight pieces through points, asked by the share of their length (`polyLine`).
struct PolyLine {
    points: Vec<DVec3>,
    /// The share of the length at each point.
    shares: Vec<f64>,
}

impl PolyLine {
    fn new(points: Vec<DVec3>) -> Self {
        let mut shares = Vec::with_capacity(points.len());
        let mut length = 0.0;
        for (i, point) in points.iter().enumerate() {
            if i > 0 {
                length += point.distance(points[i - 1]);
            }
            shares.push(length);
        }
        for share in &mut shares {
            *share /= length;
        }
        if let Some(last) = shares.last_mut() {
            *last = 1.0;
        }
        Self { points, shares }
    }

    fn at(&self, share: f64) -> DVec3 {
        let last = self.points.len() - 1;
        if share < SMALL {
            return self.points[0];
        }
        if share > 1.0 - SMALL {
            return self.points[last];
        }
        let upper = (1..last).find(|i| self.shares[*i] >= share).unwrap_or(last);
        let (from, to) = (self.shares[upper - 1], self.shares[upper]);
        let part = (share - from) / (to - from);
        self.points[upper - 1] + (self.points[upper] - self.points[upper - 1]) * part
    }
}

/// One cubic piece between `p0` and `p1`, with the knots before and after them.
type Piece = fn([DVec3; 4], f64) -> DVec3;

/// `CatmullRomSpline::position`.
fn catmull_rom([before, p0, p1, after]: [DVec3; 4], t: f64) -> DVec3 {
    let a = -before + 3.0 * p0 - 3.0 * p1 + after;
    let b = 2.0 * before - 5.0 * p0 + 4.0 * p1 - after;
    let c = -before + p1;
    let d = 2.0 * p0;
    (t * (t * (t * a + b) + c) + d) / 2.0
}

/// `BSpline::position`.
fn b_spline([before, p0, p1, after]: [DVec3; 4], t: f64) -> DVec3 {
    let a = -before + 3.0 * p0 - 3.0 * p1 + after;
    let b = 3.0 * before - 6.0 * p0 + 3.0 * p1;
    let c = -3.0 * before + 3.0 * p1;
    let d = before + 4.0 * p0 + p1;
    (t * (t * (t * a + b) + c) + d) / 6.0
}

/// The point of the spline through `knots` for the share `share`, as `Spline::position` looks
/// for it: where the distances to the two ends have that ratio.
fn on_spline(knots: &[DVec3], share: f64, piece: Piece) -> DVec3 {
    let last = knots.len() - 1;
    let (start, end) = (knots[0], knots[last]);
    if share <= 0.0 {
        return start;
    }
    if share >= 1.0 {
        return end;
    }
    let point = |parameter: f64| {
        let along = parameter * last as f64;
        let i = along.floor();
        if i < 0.0 {
            return start;
        }
        if i >= last as f64 {
            return end;
        }
        let (part, i) = ((along - i).clamp(0.0, 1.0), i as usize);
        let (p0, p1) = (knots[i], knots[i + 1]);
        let before = if i == 0 { 2.0 * p0 - p1 } else { knots[i - 1] };
        let after = if i + 1 == last {
            2.0 * p1 - p0
        } else {
            knots[i + 2]
        };
        piece([before, p0, p1, after], part)
    };
    let mut parameter = share;
    let mut error = f64::MAX;
    let mut round = 0;
    while error > ROOT_SMALL && round < SPLINE_ROUNDS {
        let p = point(parameter);
        let (from_start, to_end) = (p.distance(start), p.distance(end));
        let reached = from_start / (from_start + to_end);
        error = (share - reached).abs();
        let is_beyond = share < reached;
        let (low, high) = if is_beyond {
            (0.0, parameter)
        } else {
            (parameter, 1.0)
        };
        let (reached_low, reached_high) = if is_beyond {
            (0.0, reached)
        } else {
            (reached, 1.0)
        };
        let part = (share - reached_low) / (reached_high - reached_low).max(V_SMALL);
        parameter = (1.0 - part) * low + part * high;
        round += 1;
    }
    point(parameter)
}

#[cfg(test)]
mod tests {
    use mesh_model::GradingSegment;

    use super::*;

    #[test]
    fn shares_follow_the_grading() {
        assert_eq!(
            shares(&GradingEntry::Single(1.0), 4),
            [0.0, 0.25, 0.5, 0.75, 1.0]
        );
        let graded = shares(&GradingEntry::Single(4.0), 3);
        assert!((graded[1] - 1.0 / 7.0).abs() < 1e-15 && (graded[2] - 3.0 / 7.0).abs() < 1e-15);
        let segment = |fraction, cells, expansion| GradingSegment {
            fraction,
            cells,
            expansion,
        };
        let multi = GradingEntry::Multi(vec![segment(1.0, 1.0, 1.0), segment(3.0, 1.0, 1.0)]);
        assert_eq!(shares(&multi, 4), [0.0, 0.125, 0.25, 0.625, 1.0]);
        // Fewer cells than segments: even.
        assert_eq!(shares(&multi, 1), [0.0, 1.0]);
    }

    #[test]
    fn a_poly_line_is_divided_by_its_length() {
        let corner = DVec3::new(1.0, 0.0, 0.0);
        let shape = LineShape::PolyLine(vec![corner]);
        let ends = [DVec3::ZERO, DVec3::new(1.0, 1.0, 0.0)];
        let points = points_at(ends, &shape, &[0.0, 0.25, 0.5, 1.0], &[], 1.0);
        assert_eq!(points, [DVec3::ZERO, corner * 0.5, corner, ends[1]]);
    }

    #[test]
    fn a_spline_is_divided_by_the_distances_to_its_ends() {
        let shape = LineShape::Spline(vec![DVec3::new(1.0, 1.0, 0.0)]);
        let ends = [DVec3::ZERO, DVec3::new(2.0, 0.0, 0.0)];
        let points = points_at(ends, &shape, &[0.0, 0.3, 0.5, 1.0], &[], 1.0);
        let ratio = points[1].distance(ends[0])
            / (points[1].distance(ends[0]) + points[1].distance(ends[1]));
        assert!((ratio - 0.3).abs() < 1e-4, "{ratio}");
        assert!(points[2].distance(DVec3::new(1.0, 1.0, 0.0)) < 1e-7);
    }
}
