//! Where blockMesh puts what a dictionary projects onto geometry.
//!
//! These are the projections of OpenFOAM 14's blockMesh, step for step, so a preview shows
//! the points blockMesh will make:
//!
//! - [`project_point`]: `blockVertices::projectVertex`, a point onto one surface or onto
//!   where several meet (`searchableSurfacesQueries::findNearest` with its twenty rounds).
//! - [`project_edge`]: `projectEdge::position`, the points of an edge moved onto the
//!   surfaces and then slid along until they are spaced as the edge's division asks.
//! - [`project_face`]: `blockFaces::projectFace::project`, the grid of points of a block
//!   face moved onto a surface and evened out along both directions.
//!
//! blockMesh works in the dictionary's own units and scales the mesh at the end; two of its
//! stopping rules are lengths in those units, which is why the edge and face projections
//! ask for the metres per dictionary unit.

use glam::DVec3;

use crate::surface::Surface;

/// OpenFOAM's `great`: the largest box a search is limited to (a plane has no end).
const GREAT: f64 = 1.0 / SMALL;
/// OpenFOAM's `small`.
const SMALL: f64 = f64::EPSILON;
/// OpenFOAM's `rootSmall`.
const ROOT_SMALL: f64 = 1.490_116_119_384_765_6e-8;
/// Rounds of `searchableSurfacesQueries::findNearest` over several surfaces.
const INTERSECTION_ROUNDS: usize = 20;
/// Rounds of the edge and face projections (`maxIter`).
const SPACING_ROUNDS: usize = 10;
/// The edge and face projections stop once the correction is this share of the first one.
const RELATIVE_TOLERANCE: f64 = 0.1;
/// The edge and face projections stop once the mean correction per point is below this, in
/// dictionary units (half of it for an edge).
const ABSOLUTE_TOLERANCE: f64 = 1.0e-4;

/// `searchableSurfacesQueries::findNearest` for one point: the nearest point of the first
/// surface within the squared distance `max_distance_squared`; with more surfaces, the
/// point is then moved, surface after surface for twenty rounds, toward the line where the
/// tangent planes of the last two meet, which ends on the intersection of the surfaces. A
/// surface with nothing in reach leaves the point where it is.
pub fn nearest_on_surfaces(
    surfaces: &[&Surface],
    start: DVec3,
    max_distance_squared: f64,
) -> DVec3 {
    let Some(first) = surfaces.first() else {
        return start;
    };
    let mut near = start;
    let mut normal = DVec3::ZERO;
    let mut is_unprojected = true;
    if let Some(hit) = first.nearest(start, max_distance_squared) {
        is_unprojected = false;
        near = hit.point;
        normal = hit.normal;
    }
    if surfaces.len() == 1 {
        return near;
    }
    let mut which = 1;
    for _ in 0..INTERSECTION_ROUNDS {
        if let Some(hit) = surfaces[which].nearest(near, max_distance_squared) {
            if is_unprojected {
                is_unprojected = false;
                near = hit.point;
                normal = hit.normal;
            } else if normal.dot(hit.normal).abs() < 1.0 - ROOT_SMALL {
                // The line where the two tangent planes meet, and the step from the point
                // straight onto it.
                let along = normal.cross(hit.normal);
                let (offset0, offset1) = (normal.dot(near), hit.normal.dot(hit.point));
                let on_line = (offset0 * hit.normal.cross(along) + offset1 * along.cross(normal))
                    / along.length_squared();
                let along = along.normalize();
                let to_line = on_line - near;
                near += to_line - along * along.dot(to_line);
                normal = hit.normal;
            }
        }
        which = (which + 1) % surfaces.len();
    }
    near
}

/// The squared distance `projectVertex` searches within: the squared diagonal of the box
/// around the surfaces, each side limited to OpenFOAM's `great` (a plane has no end).
pub fn point_search_distance_squared(surfaces: &[&Surface]) -> f64 {
    let (mut min, mut max) = (DVec3::splat(GREAT), DVec3::splat(-GREAT));
    for surface in surfaces {
        let (low, high) = surface
            .bounds()
            .unwrap_or((DVec3::splat(-GREAT), DVec3::splat(GREAT)));
        min = min.min(low);
        max = max.max(high);
    }
    let (min, max) = (min.max(DVec3::splat(-GREAT)), max.min(DVec3::splat(GREAT)));
    (max - min).length_squared()
}

/// Where blockMesh puts a point written as `project (x y z) (surfaces)`.
pub fn project_point(surfaces: &[&Surface], written: DVec3) -> DVec3 {
    nearest_on_surfaces(surfaces, written, point_search_distance_squared(surfaces))
}

/// Linear interpolation of `values` given at the ascending `samples`, as OpenFOAM's
/// `linearInterpolationWeights`: outside the samples the end value.
fn interpolated(samples: &[f64], values: impl Fn(usize) -> DVec3, at: f64) -> DVec3 {
    let n = samples.len();
    let lower = samples.partition_point(|s| *s < at);
    if lower == 0 {
        return values(0);
    }
    if lower >= n {
        return values(n - 1);
    }
    let (from, to) = (samples[lower - 1], samples[lower]);
    let share = if to > from {
        (at - from) / (to - from)
    } else {
        0.0
    };
    if share < SMALL {
        values(lower - 1)
    } else if share > 1.0 - SMALL {
        values(lower)
    } else {
        values(lower - 1) * (1.0 - share) + values(lower) * share
    }
}

/// The lengths along a row of points, from 0 at the first to 1 at the last.
fn shares_along(points: impl Iterator<Item = DVec3>) -> Vec<f64> {
    let mut shares = Vec::new();
    let mut previous: Option<DVec3> = None;
    let mut length = 0.0;
    for point in points {
        if let Some(before) = previous {
            length += point.distance(before);
        }
        shares.push(length);
        previous = Some(point);
    }
    if length > 0.0 {
        for share in &mut shares {
            *share /= length;
        }
    }
    shares
}

/// Where blockMesh puts the points of an edge written as `project a b (surfaces)`, for the
/// shares `lambdas` (ascending, from 0 at `start` to 1 at `end`) its division asks for.
///
/// Each round moves the points onto the surfaces, measures where they now lie along the
/// edge, and slides each toward where its share says it should be; the ends stay at `start`
/// and `end`. `metres_per_unit` is the dictionary's scale.
pub fn project_edge(
    surfaces: &[&Surface],
    start: DVec3,
    end: DVec3,
    lambdas: &[f64],
    metres_per_unit: f64,
) -> Vec<DVec3> {
    let along = end - start;
    let mut points: Vec<DVec3> = lambdas.iter().map(|l| start + along * *l).collect();
    let n = points.len();
    if surfaces.is_empty() || n == 0 {
        return points;
    }
    let reach_squared = along.length_squared();
    let mut first_residual = 0.0;
    for round in 0..SPACING_ROUNDS {
        for point in &mut points {
            *point = nearest_on_surfaces(surfaces, *point, reach_squared);
        }
        if lambdas[0] < SMALL {
            points[0] = start;
        }
        if lambdas[n - 1] > 1.0 - SMALL {
            points[n - 1] = end;
        }
        let shares = shares_along(points.iter().copied());
        let residual: Vec<DVec3> = (0..n)
            .map(|i| {
                if i == 0 || i == n - 1 {
                    DVec3::ZERO
                } else {
                    interpolated(&shares, |k| points[k], lambdas[i]) - points[i]
                }
            })
            .collect();
        let size = residual.iter().map(|r| r.length()).sum::<f64>() / metres_per_unit;
        if size < ABSOLUTE_TOLERANCE * 0.5 * n as f64 {
            break;
        } else if round == 0 {
            first_residual = size;
        } else if size / first_residual < RELATIVE_TOLERANCE {
            break;
        }
        for (point, correction) in points.iter_mut().zip(&residual) {
            *point += *correction;
        }
    }
    points
}

/// Where blockMesh puts the points of a block face written as `project (a b c d) surface`.
///
/// `points` is the face's grid of `n.0` by `n.1` points, point `(i, j)` at `i + j * n.0`, as
/// blockMesh fills it in from the block's edges. Each round moves every point onto the
/// surface (searching within the face's diagonal) and slides the inner points along both
/// directions toward the spacing they started with. `metres_per_unit` is the dictionary's
/// scale.
pub fn project_face(
    surface: &Surface,
    points: &mut [DVec3],
    n: (usize, usize),
    metres_per_unit: f64,
) {
    let (n_i, n_j) = n;
    if n_i < 2 || n_j < 2 || points.len() != n_i * n_j {
        return;
    }
    let at = |i: usize, j: usize| i + j * n_i;
    // The shares each inner point starts at along its two grid lines (`calcLambdas`).
    let mut lambda_i = vec![0.0; points.len()];
    let mut lambda_j = vec![0.0; points.len()];
    for i in 1..n_i {
        for j in 1..n_j {
            lambda_i[at(i, j)] =
                lambda_i[at(i - 1, j)] + points[at(i, j)].distance(points[at(i - 1, j)]);
            lambda_j[at(i, j)] =
                lambda_j[at(i, j - 1)] + points[at(i, j)].distance(points[at(i, j - 1)]);
        }
    }
    for i in 1..n_i {
        let last = lambda_j[at(i, n_j - 1)];
        for j in 1..n_j {
            lambda_j[at(i, j)] /= last;
        }
    }
    for j in 1..n_j {
        let last = lambda_i[at(n_i - 1, j)];
        for i in 1..n_i {
            lambda_i[at(i, j)] /= last;
        }
    }
    let mut first_residual = 0.0;
    let mut residual = vec![DVec3::ZERO; points.len()];
    for round in 0..SPACING_ROUNDS {
        let reach_squared = points[0].distance_squared(points[points.len() - 1]);
        for point in points.iter_mut() {
            if let Some(hit) = surface.nearest(*point, reach_squared) {
                *point = hit.point;
            }
        }
        // Along i, on every inner line of constant j.
        residual.fill(DVec3::ZERO);
        for j in 1..n_j - 1 {
            let shares = shares_along((0..n_i).map(|i| points[at(i, j)]));
            for i in 1..n_i - 1 {
                let predicted = interpolated(&shares, |k| points[at(k, j)], lambda_i[at(i, j)]);
                residual[at(i, j)] = predicted - points[at(i, j)];
            }
        }
        let mut size = residual.iter().map(|r| r.length()).sum::<f64>();
        for (point, correction) in points.iter_mut().zip(&residual) {
            *point += *correction;
        }
        // Along j, on every inner line of constant i.
        residual.fill(DVec3::ZERO);
        for i in 1..n_i - 1 {
            let shares = shares_along((0..n_j).map(|j| points[at(i, j)]));
            for j in 1..n_j - 1 {
                let predicted = interpolated(&shares, |k| points[at(i, k)], lambda_j[at(i, j)]);
                residual[at(i, j)] = predicted - points[at(i, j)];
            }
        }
        size += residual.iter().map(|r| r.length()).sum::<f64>();
        let size = size / metres_per_unit;
        if size < ABSOLUTE_TOLERANCE * points.len() as f64 {
            break;
        } else if round == 0 {
            first_residual = size;
        } else if size / first_residual < RELATIVE_TOLERANCE {
            break;
        }
        for (point, correction) in points.iter_mut().zip(&residual) {
            *point += *correction;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn unit_sphere(radius: f64) -> Surface {
        Surface::Sphere {
            centre: DVec3::ZERO,
            radius,
        }
    }

    #[test]
    fn a_point_goes_to_the_nearest_point_of_its_surface() {
        let sphere = unit_sphere(1.0);
        // The corner of the cube in the sphere tutorial, projected onto its sphere.
        let v = 0.577_350_269_2;
        let written = DVec3::splat(v * 0.9);
        let projected = project_point(&[&sphere], written);
        assert!((projected - DVec3::splat(1.0 / 3f64.sqrt())).length() < 1e-9);
        assert!((projected.length() - 1.0).abs() < 1e-12);
    }

    #[test]
    fn a_point_too_far_from_a_small_surface_stays_where_it_is_written() {
        // The search reaches as far as the diagonal of the box around the surface.
        let sphere = unit_sphere(1.0);
        assert!((point_search_distance_squared(&[&sphere]) - 12.0).abs() < 1e-12);
        let near = DVec3::new(4.0, 0.0, 0.0);
        assert_eq!(project_point(&[&sphere], near), DVec3::X);
        let far = DVec3::new(5.0, 0.0, 0.0);
        assert_eq!(
            project_point(&[&sphere], far),
            far,
            "4 away, the reach is 3.46"
        );
    }

    #[test]
    fn a_plane_is_in_reach_from_anywhere() {
        let plane = Surface::Plane {
            point: DVec3::ZERO,
            normal: DVec3::Z,
        };
        let projected = project_point(&[&plane], DVec3::new(1.0e6, -2.0e6, 3.0e6));
        assert_eq!(projected, DVec3::new(1.0e6, -2.0e6, 0.0));
    }

    #[test]
    fn two_surfaces_put_the_point_on_their_intersection() {
        let sphere = unit_sphere(2.0);
        let plane = Surface::Plane {
            point: DVec3::new(0.0, 0.0, 1.0),
            normal: DVec3::Z,
        };
        let projected = project_point(&[&sphere, &plane], DVec3::new(1.0, 0.2, 0.4));
        assert!(
            (projected.z - 1.0).abs() < 1e-6,
            "on the plane: {projected}"
        );
        assert!((projected.length() - 2.0).abs() < 1e-6, "on the sphere");
        assert!(
            projected.x > 1.5 && projected.y > 0.0,
            "on the near side of the circle"
        );

        let cylinder = Surface::Cylinder {
            point1: DVec3::new(0.0, 0.0, -5.0),
            point2: DVec3::new(0.0, 0.0, 5.0),
            radius: 1.0,
        };
        let slanted = Surface::Plane {
            point: DVec3::ZERO,
            normal: DVec3::new(0.0, 1.0, 1.0).normalize(),
        };
        let on_both = project_point(&[&cylinder, &slanted], DVec3::new(2.0, 0.3, 0.1));
        assert!(
            (on_both.truncate().length() - 1.0).abs() < 1e-6,
            "on the wall"
        );
        assert!((on_both.y + on_both.z).abs() < 1e-6, "on the slanted plane");
    }

    #[test]
    fn an_edge_on_a_sphere_is_an_arc_with_evenly_spaced_points() {
        let sphere = unit_sphere(1.0);
        let (start, end) = (DVec3::X, DVec3::Y);
        let lambdas: Vec<f64> = (0..=8).map(|k| f64::from(k) / 8.0).collect();
        let points = project_edge(&[&sphere], start, end, &lambdas, 1.0);
        assert_eq!((points[0], points[8]), (start, end), "the ends stay");
        assert!(
            points
                .iter()
                .all(|p| (p.length() - 1.0).abs() < 1e-3 && p.z == 0.0)
        );
        let steps: Vec<f64> = points.windows(2).map(|w| w[0].distance(w[1])).collect();
        let (shortest, longest) = steps
            .iter()
            .fold((f64::MAX, 0.0f64), |(lo, hi), s| (lo.min(*s), hi.max(*s)));
        assert!(
            longest / shortest < 1.02,
            "the chord's uneven spacing on the arc is evened out: {steps:?}"
        );
        // Straight projection of the chord's points alone would space them unevenly.
        let unspaced: Vec<DVec3> = lambdas
            .iter()
            .map(|l| (start + (end - start) * *l).normalize())
            .collect();
        let raw: Vec<f64> = unspaced.windows(2).map(|w| w[0].distance(w[1])).collect();
        assert!(raw[4] / raw[0] > 1.15);
    }

    #[test]
    fn a_graded_edge_keeps_its_grading_on_the_surface() {
        let sphere = unit_sphere(1.0);
        let lambdas = [0.0, 0.1, 0.25, 0.5, 1.0];
        let points = project_edge(&[&sphere], DVec3::X, DVec3::Y, &lambdas, 1.0);
        let shares = shares_along(points.iter().copied());
        for (share, lambda) in shares.iter().zip(lambdas) {
            assert!((share - lambda).abs() < 0.01, "{shares:?}");
        }
    }

    #[test]
    fn an_edge_without_surfaces_or_out_of_reach_stays_straight() {
        let lambdas = [0.0, 0.5, 1.0];
        assert_eq!(
            project_edge(&[], DVec3::ZERO, DVec3::X, &lambdas, 1.0)[1],
            DVec3::new(0.5, 0.0, 0.0)
        );
        // An edge of length 1, ten away from the sphere: nothing within its own length.
        let sphere = unit_sphere(1.0);
        let (start, end) = (DVec3::new(11.0, 0.0, 0.0), DVec3::new(11.0, 1.0, 0.0));
        let points = project_edge(&[&sphere], start, end, &lambdas, 1.0);
        assert_eq!(points[1], DVec3::new(11.0, 0.5, 0.0));
    }

    #[test]
    fn a_face_grid_lands_on_its_surface_with_its_corners_kept() {
        let sphere = unit_sphere(1.0);
        // The flat square between four points of the sphere, as a 5 by 5 grid.
        let v = 1.0 / 3f64.sqrt();
        let corner = |a: f64, b: f64| DVec3::new(v, a * v, b * v);
        let n = 5;
        let mut points = Vec::new();
        for j in 0..n {
            for i in 0..n {
                let (s, t) = (
                    2.0 * i as f64 / (n - 1) as f64 - 1.0,
                    2.0 * j as f64 / (n - 1) as f64 - 1.0,
                );
                points.push(corner(s, t));
            }
        }
        project_face(&sphere, &mut points, (n, n), 1.0);
        assert!(points.iter().all(|p| (p.length() - 1.0).abs() < 2e-3));
        assert!(
            (points[0] - corner(-1.0, -1.0)).length() < 1e-12,
            "a corner was on it already"
        );
        let middle = points[2 + 2 * n];
        assert!(
            (middle - DVec3::X).length() < 1e-9,
            "the middle bulges out to the sphere"
        );
        // Mirror images stay mirror images.
        let (left, right) = (points[1 + 2 * n], points[3 + 2 * n]);
        assert!((left.y + right.y).abs() < 1e-9 && (left.x - right.x).abs() < 1e-9);
    }

    #[test]
    fn interpolation_holds_the_end_values_outside_the_samples() {
        let samples = [0.0, 0.5, 1.0];
        let values = |k: usize| DVec3::splat(k as f64);
        assert_eq!(interpolated(&samples, values, -1.0), DVec3::ZERO);
        assert_eq!(interpolated(&samples, values, 0.25), DVec3::splat(0.5));
        assert_eq!(interpolated(&samples, values, 0.5), DVec3::ONE);
        assert_eq!(interpolated(&samples, values, 7.0), DVec3::splat(2.0));
    }
}
