//! What checkMesh works out for one face: its area and centre, and how the line between the
//! two cells it parts goes through it.

use glam::DVec3;

use crate::foam::{ROOT_V_SMALL, V_SMALL};

/// A face of a cell.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct FaceShape {
    /// Its area, along its normal.
    pub(crate) area: DVec3,
    /// Its centre.
    pub(crate) centre: DVec3,
    /// False if it has collapsed to a line or a point, so that the mesh does not have it.
    pub(crate) exists: bool,
}

impl FaceShape {
    /// The face through `points`; those nearer than the root of `same_point` count as one.
    pub(crate) fn of(points: &[DVec3; 4], same_point: Option<f64>) -> Self {
        let Some(limit) = same_point else {
            return Self::quad(points);
        };
        let mut apart = [DVec3::ZERO; 4];
        let mut n = 0;
        for point in points {
            if n == 0 || point.distance_squared(apart[n - 1]) >= limit {
                apart[n] = *point;
                n += 1;
            }
        }
        while n > 1 && apart[n - 1].distance_squared(apart[0]) < limit {
            n -= 1;
        }
        match n {
            4 => Self::quad(&apart),
            3 => {
                let [a, b, c, _] = apart;
                Self {
                    area: 0.5 * (b - a).cross(c - a),
                    centre: (1.0 / 3.0) * (a + b + c),
                    exists: true,
                }
            }
            _ => Self::default(),
        }
    }

    /// `face::areaAndCentre` for four points.
    fn quad(points: &[DVec3; 4]) -> Self {
        let [a, b, c, d] = *points;
        let middle = (a + b + c + d) / 4.0;
        let sides = [(a, b), (b, c), (c, d), (d, a)];
        let doubled = sides.map(|(p, next)| (next - p).cross(middle - p));
        let area = doubled[0] + doubled[1] + doubled[2] + doubled[3];
        let normal = area / area.length().max(V_SMALL);
        let (mut weight, mut weighted) = (0.0, DVec3::ZERO);
        for ((p, next), doubled) in sides.into_iter().zip(doubled) {
            let own = doubled.dot(normal);
            weight += own;
            weighted += own * (p + next + middle);
        }
        Self {
            area: 0.5 * area,
            centre: if weight > V_SMALL {
                (1.0 / 3.0) * weighted / weight
            } else {
                middle
            },
            exists: true,
        }
    }

    /// The face seen from its other side.
    pub(crate) fn turned(self) -> Self {
        Self {
            area: -self.area,
            ..self
        }
    }

    /// The cosine of the angle between its normal and the line from the cell centre `own` to
    /// `other` (`meshCheck::faceOrthogonality`).
    pub(crate) fn orthogonality(&self, own: DVec3, other: DVec3) -> f64 {
        let line = other - own;
        line.dot(self.area) / (line.length() * self.area.length() + ROOT_V_SMALL)
    }

    /// How far beside its centre the line from `own` to `other` goes through it, as a share of
    /// its reach to that side (`meshCheck::faceSkewness`). `points` are its corners.
    pub(crate) fn skewness(&self, points: &[DVec3; 4], own: DVec3, other: DVec3) -> f64 {
        self.skewness_along(points, own, other - own, 0.2)
    }

    /// The same for a face at the boundary, where the line goes straight to it
    /// (`meshCheck::boundaryFaceSkewness`).
    pub(crate) fn boundary_skewness(&self, points: &[DVec3; 4], own: DVec3) -> f64 {
        let normal = self.area / (self.area.length() + ROOT_V_SMALL);
        let line = normal * normal.dot(self.centre - own);
        self.skewness_along(points, own, line, 0.4)
    }

    fn skewness_along(&self, points: &[DVec3; 4], own: DVec3, line: DVec3, share: f64) -> f64 {
        let to_centre = self.centre - own;
        let part = self.area.dot(to_centre) / (self.area.dot(line) + ROOT_V_SMALL);
        let beside = to_centre - part * line;
        let distance = beside.length();
        let direction = beside / (distance + ROOT_V_SMALL);
        let reach = (points.iter()).fold(share * line.length() + ROOT_V_SMALL, |reach, point| {
            reach.max(direction.dot(*point - self.centre).abs())
        });
        distance / reach
    }

    /// The volume between it and the point `apex` behind it.
    pub(crate) fn pyramid(&self, apex: DVec3) -> f64 {
        self.area.dot(self.centre - apex) / 3.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn square() -> [DVec3; 4] {
        [DVec3::ZERO, DVec3::X, DVec3::new(1.0, 1.0, 0.0), DVec3::Y]
    }

    #[test]
    fn a_square_and_the_triangle_of_a_collapsed_one_have_their_area_and_centre() {
        let face = FaceShape::of(&square(), None);
        assert_eq!(face.area, DVec3::Z);
        assert!(face.centre.distance(DVec3::new(0.5, 0.5, 0.0)) < 1e-15);
        let mut collapsed = square();
        collapsed[3] = collapsed[0];
        let triangle = FaceShape::of(&collapsed, Some(1e-20));
        assert!(triangle.exists && triangle.area == DVec3::Z * 0.5);
        collapsed[2] = collapsed[1];
        assert!(!FaceShape::of(&collapsed, Some(1e-20)).exists);
    }

    #[test]
    fn a_line_through_the_centre_is_not_skew_and_one_beside_it_is() {
        let face = FaceShape::of(&square(), None);
        let below = DVec3::new(0.5, 0.5, -1.0);
        let above = DVec3::new(0.5, 0.5, 1.0);
        assert!((face.orthogonality(below, above) - 1.0).abs() < 1e-15);
        assert!(face.skewness(&square(), below, above) < 1e-15);
        assert!(face.boundary_skewness(&square(), below) < 1e-15);
        // A quarter beside the centre, with half the face to that side.
        let shifted = DVec3::X * 0.25;
        let skewness = face.skewness(&square(), below + shifted, above + shifted);
        assert!((skewness - 0.5).abs() < 1e-14, "{skewness}");
        assert!((face.pyramid(below) - 1.0 / 3.0).abs() < 1e-15);
    }
}
