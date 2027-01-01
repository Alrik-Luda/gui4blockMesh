//! Sides written as `sweep (a b c d) fraction`: blockMesh's `blockFaces::sweepFace::project`.
//! Each row of points is a copy of the first and of the last row, turned and stretched to end
//! on the edges beside it.

use glam::{DMat3, DVec3};

use crate::face::FaceShape;
use crate::foam::SMALL;

/// The grid of points on a side, row by row in the direction it is swept.
struct Rows<'a> {
    points: &'a mut [DVec3],
    n_rows: usize,
    n_columns: usize,
    /// True if a row runs along the second direction of the side.
    is_transposed: bool,
}

impl Rows<'_> {
    fn at(&self, row: usize, column: usize) -> usize {
        if self.is_transposed {
            column * self.n_rows + row
        } else {
            row * self.n_columns + column
        }
    }

    fn point(&self, row: usize, column: usize) -> DVec3 {
        self.points[self.at(row, column)]
    }

    /// The two ends of a row.
    fn ends(&self, row: usize) -> [DVec3; 2] {
        [self.point(row, 0), self.point(row, self.n_columns - 1)]
    }

    /// The angle in which the side bends at each row, about the row.
    fn bends(&self) -> Vec<f64> {
        let mut bends = vec![0.0; self.n_rows];
        for (row, bend) in (bends.iter_mut().enumerate()).take(self.n_rows - 1).skip(1) {
            let [here, before, after] = [row, row - 1, row + 1].map(|row| self.ends(row));
            let axis = (here[1] - here[0]).normalize_or_zero();
            let area = |low: [DVec3; 2], high: [DVec3; 2]| {
                let area = FaceShape::of(&[high[0], high[1], low[1], low[0]], None).area;
                (area - axis * axis.dot(area)).normalize_or_zero()
            };
            let turn = area(before, here).cross(area(here, after)).dot(axis);
            *bend = turn.clamp(-1.0, 1.0).asin();
        }
        bends
    }
}

/// The rotation that carries the unit vector `from` onto `to` (`rotationTensor`).
fn rotation_between(from: DVec3, to: DVec3) -> DMat3 {
    let cosine = from.dot(to);
    let axis = from.cross(to);
    let squared = axis.length_squared();
    if squared > SMALL {
        let outer = |a: DVec3, b: DVec3| DMat3::from_cols(a * b.x, a * b.y, a * b.z);
        DMat3::IDENTITY * cosine
            + (outer(to, from) - outer(from, to))
            + outer(axis, axis) * ((1.0 - cosine) / squared)
    } else if cosine < 0.0 {
        let across = from.any_orthogonal_vector();
        let outer = DMat3::from_cols(across * across.x, across * across.y, across * across.z);
        outer * (2.0 / across.length_squared()) - DMat3::IDENTITY
    } else {
        DMat3::IDENTITY
    }
}

/// Puts the inner `points` of a side where a sweep by `fraction` of its bend has them. The
/// side has `n` points along its two directions, the first of which runs first.
pub(crate) fn sweep(points: &mut [DVec3], n: [usize; 2], is_transposed: bool, fraction: f64) {
    let [n_columns, n_rows] = if is_transposed { [n[1], n[0]] } else { n };
    let rows = Rows {
        points,
        n_rows,
        n_columns,
        is_transposed,
    };
    let bends = rows.bends();
    let last = n_rows - 1;
    let (mut from_first, mut from_last) = (vec![0.0; n_rows], vec![0.0; n_rows]);
    for row in 1..last {
        from_first[row] = from_first[row - 1] + bends[row];
    }
    for row in (1..last).rev() {
        from_last[row] = from_last[row + 1] - bends[row];
    }
    let vector = |[from, to]: [DVec3; 2]| to - from;
    let guides = [0, last].map(|row| vector(rows.ends(row)));
    for row in 1..last {
        let [start, end] = rows.ends(row);
        let along = end - start;
        let turn = |guide: DVec3, angle: f64| {
            let (axis, to) = (guide.normalize_or_zero(), along.normalize_or_zero());
            let about = DMat3::from_axis_angle(axis, fraction * angle);
            rotation_between(axis, to) * about * (along.length() / guide.length())
        };
        let turns = [
            turn(guides[0], from_first[row]),
            turn(guides[1], from_last[row]),
        ];
        let share = row as f64 / last as f64;
        for column in 1..n_columns - 1 {
            let part = column as f64 / (n_columns - 1) as f64;
            let mut point = DVec3::ZERO;
            for (guide, turn, weight) in [(0, turns[0], 1.0 - share), (last, turns[1], share)] {
                let ends = rows.ends(guide);
                let there = rows.point(guide, column);
                point += weight * (1.0 - part) * (start + turn * (there - ends[0]));
                point += weight * part * (end + turn * (there - ends[1]));
            }
            let at = rows.at(row, column);
            rows.points[at] = point;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_flat_side_stays_flat_and_a_bowed_row_is_carried_along() {
        // Four rows of three points; the first and last rows bow out by 0.1.
        let mut points = Vec::new();
        for row in 0..4 {
            let bow = if row == 0 || row == 3 { 0.1 } else { 0.0 };
            for (x, z) in [(0.0, 0.0), (1.0, bow), (2.0, 0.0)] {
                points.push(DVec3::new(x, row as f64, z));
            }
        }
        sweep(&mut points, [3, 4], false, 1.0);
        for row in 0..4 {
            let middle = points[row * 3 + 1];
            assert!(
                middle.distance(DVec3::new(1.0, row as f64, 0.1)) < 1e-14,
                "{middle}"
            );
        }
    }

    #[test]
    fn a_rotation_carries_one_direction_onto_the_other() {
        let to = DVec3::new(1.0, 2.0, 2.0) / 3.0;
        assert!((rotation_between(DVec3::X, to) * DVec3::X).distance(to) < 1e-15);
        assert!((rotation_between(DVec3::X, -DVec3::X) * DVec3::X).distance(-DVec3::X) < 1e-15);
    }
}
