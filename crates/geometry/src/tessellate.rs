//! Triangles for drawing: the analytic shapes cut into facets, and a large triangulated
//! surface thinned out for the moments when drawing has to be quick.

use std::collections::HashMap;
use std::f64::consts::TAU;
use std::sync::Arc;

use glam::DVec3;

use crate::surface::Surface;
use crate::tri_surface::TriSurface;

/// Facets around a sphere's equator and around a cylinder.
pub const FACETS_AROUND: usize = 64;
/// Facets from pole to pole of a sphere.
const FACETS_POLE_TO_POLE: usize = 32;
/// Coarsest and finest grid of [`TriSurface::thinned`], in cells along the longest side of
/// the surface's box.
const THINNING_GRID_RANGE: (u32, u32) = (4, 1024);

/// Two unit vectors that make a right-handed frame with the unit vector `axis`.
pub fn axes_across(axis: DVec3) -> (DVec3, DVec3) {
    let helper = if axis.x.abs() < 0.9 {
        DVec3::X
    } else {
        DVec3::Y
    };
    let first = axis.cross(helper).normalize_or_zero();
    (first, axis.cross(first))
}

impl Surface {
    /// The surface as triangles, for drawing and for finding what the cursor points at. A
    /// triangulated surface is itself; a box is exact; a sphere and a cylinder are cut into
    /// [`FACETS_AROUND`] facets around (their corners lie on the true shape); a plane, which
    /// has no end, is a square of half side `plane_reach` around the point of the plane
    /// nearest to `plane_centre`.
    pub fn triangulated(&self, plane_centre: DVec3, plane_reach: f64) -> Arc<TriSurface> {
        let made = match self {
            Surface::Triangles(index) => return Arc::clone(index.surface()),
            Surface::Box { min, max } => box_triangles(*min, *max),
            Surface::Sphere { centre, radius } => sphere_triangles(*centre, *radius),
            Surface::Cylinder {
                point1,
                point2,
                radius,
            } => cylinder_triangles(*point1, *point2, *radius),
            Surface::Plane { point, normal } => {
                let centre = plane_centre - normal.dot(plane_centre - *point) * *normal;
                let (u, v) = axes_across(*normal);
                let (u, v) = (u * plane_reach, v * plane_reach);
                TriSurface::new(
                    vec![
                        centre - u - v,
                        centre + u - v,
                        centre + u + v,
                        centre - u + v,
                    ],
                    vec![[0, 1, 2], [0, 2, 3]],
                )
                .unwrap_or_default()
            }
        };
        Arc::new(made)
    }
}

/// The twelve triangles of a box, facing outward.
fn box_triangles(min: DVec3, max: DVec3) -> TriSurface {
    let corner = |i: usize| {
        DVec3::new(
            if i & 1 == 0 { min.x } else { max.x },
            if i & 2 == 0 { min.y } else { max.y },
            if i & 4 == 0 { min.z } else { max.z },
        )
    };
    let quads: [[u32; 4]; 6] = [
        [0, 4, 6, 2],
        [1, 3, 7, 5],
        [0, 1, 5, 4],
        [2, 6, 7, 3],
        [0, 2, 3, 1],
        [4, 5, 7, 6],
    ];
    let triangles = quads
        .iter()
        .flat_map(|[a, b, c, d]| [[*a, *b, *c], [*a, *c, *d]])
        .collect();
    TriSurface::new((0..8).map(corner).collect(), triangles).unwrap_or_default()
}

/// A sphere as rings of latitude between two poles.
fn sphere_triangles(centre: DVec3, radius: f64) -> TriSurface {
    let (n_around, n_rings) = (FACETS_AROUND as u32, FACETS_POLE_TO_POLE as u32 - 1);
    let mut points = vec![centre + DVec3::Z * radius];
    for ring in 1..=n_rings {
        let polar = std::f64::consts::PI * f64::from(ring) / f64::from(n_rings + 1);
        for k in 0..n_around {
            let around = TAU * f64::from(k) / f64::from(n_around);
            let direction = DVec3::new(
                polar.sin() * around.cos(),
                polar.sin() * around.sin(),
                polar.cos(),
            );
            points.push(centre + direction * radius);
        }
    }
    points.push(centre - DVec3::Z * radius);
    let south = points.len() as u32 - 1;
    let at = |ring: u32, k: u32| 1 + (ring - 1) * n_around + k % n_around;
    let mut triangles = Vec::new();
    for k in 0..n_around {
        triangles.push([0, at(1, k), at(1, k + 1)]);
        for ring in 1..n_rings {
            triangles.push([at(ring, k), at(ring + 1, k), at(ring + 1, k + 1)]);
            triangles.push([at(ring, k), at(ring + 1, k + 1), at(ring, k + 1)]);
        }
        triangles.push([south, at(n_rings, k + 1), at(n_rings, k)]);
    }
    TriSurface::new(points, triangles).unwrap_or_default()
}

/// A cylinder as a wall between two rims, closed by a fan on each end.
fn cylinder_triangles(point1: DVec3, point2: DVec3, radius: f64) -> TriSurface {
    let n = FACETS_AROUND as u32;
    let axis = (point2 - point1).normalize_or_zero();
    let (u, v) = axes_across(axis);
    let mut points = Vec::with_capacity(2 * n as usize + 2);
    for end in [point1, point2] {
        for k in 0..n {
            let angle = TAU * f64::from(k) / f64::from(n);
            points.push(end + (u * angle.cos() + v * angle.sin()) * radius);
        }
    }
    points.push(point1);
    points.push(point2);
    let (centre1, centre2) = (2 * n, 2 * n + 1);
    let mut triangles = Vec::with_capacity(4 * n as usize);
    for k in 0..n {
        let next = (k + 1) % n;
        triangles.push([k, next, n + next]);
        triangles.push([k, n + next, n + k]);
        triangles.push([centre1, next, k]);
        triangles.push([centre2, n + k, n + next]);
    }
    TriSurface::new(points, triangles).unwrap_or_default()
}

impl TriSurface {
    /// A coarser stand-in with at most about `max_triangles` triangles, for drawing while
    /// the view moves: points that fall into the same cell of a grid become one point at
    /// their mean, and triangles that lose a corner that way are dropped. The grid is the
    /// finest (of sizes growing by about 1.4) that stays within the limit. Returns the
    /// surface itself when it is small enough already.
    #[must_use]
    pub fn thinned(&self, max_triangles: usize) -> TriSurface {
        if self.n_triangles() <= max_triangles {
            return self.clone();
        }
        let (coarsest, finest) = THINNING_GRID_RANGE;
        let mut best = self.clustered(coarsest);
        let mut cells = coarsest;
        loop {
            cells = (f64::from(cells) * std::f64::consts::SQRT_2).ceil() as u32;
            if cells > finest {
                break;
            }
            let finer = self.clustered(cells);
            if finer.n_triangles() > max_triangles {
                break;
            }
            best = finer;
        }
        best
    }

    /// The surface with its points merged per cell of a grid with `cells` cells along the
    /// longest side of its box.
    fn clustered(&self, cells: u32) -> TriSurface {
        let Some((min, max)) = self.bounds() else {
            return TriSurface::default();
        };
        let longest = (max - min).max_element().max(f64::MIN_POSITIVE);
        let per_metre = f64::from(cells) / longest;
        let mut cell_index: HashMap<u64, u32> = HashMap::new();
        let mut sums: Vec<(DVec3, f64)> = Vec::new();
        let point_cells: Vec<u32> = self
            .points()
            .iter()
            .map(|point| {
                let at = ((*point - min) * per_metre)
                    .floor()
                    .min(DVec3::splat(f64::from(cells)));
                let key = (at.x as u64) | (at.y as u64) << 21 | (at.z as u64) << 42;
                let next = sums.len() as u32;
                let index = *cell_index.entry(key).or_insert(next);
                if index == next {
                    sums.push((DVec3::ZERO, 0.0));
                }
                sums[index as usize].0 += *point;
                sums[index as usize].1 += 1.0;
                index
            })
            .collect();
        let triangles = self
            .triangles()
            .iter()
            .map(|t| t.map(|i| point_cells[i as usize]))
            .filter(|[a, b, c]| a != b && b != c && a != c)
            .collect();
        let points = sums.iter().map(|(sum, n)| *sum / *n).collect();
        TriSurface::new(points, triangles).unwrap_or_default()
    }

    /// A surface over a grid of `n_u` by `n_v` cells whose corner `(i, j)` is at
    /// `position(i / n_u, j / n_v)`: two triangles per cell. For generated shapes and for
    /// large surfaces in tests and timings.
    pub fn from_grid(n_u: usize, n_v: usize, position: impl Fn(f64, f64) -> DVec3) -> TriSurface {
        let mut points = Vec::with_capacity((n_u + 1) * (n_v + 1));
        for j in 0..=n_v {
            for i in 0..=n_u {
                points.push(position(i as f64 / n_u as f64, j as f64 / n_v as f64));
            }
        }
        let at = |i: usize, j: usize| (j * (n_u + 1) + i) as u32;
        let mut triangles = Vec::with_capacity(2 * n_u * n_v);
        for j in 0..n_v {
            for i in 0..n_u {
                triangles.push([at(i, j), at(i + 1, j), at(i + 1, j + 1)]);
                triangles.push([at(i, j), at(i + 1, j + 1), at(i, j + 1)]);
            }
        }
        TriSurface::new(points, triangles).unwrap_or_default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The summed area of a surface's triangles.
    fn area(surface: &TriSurface) -> f64 {
        (0..surface.n_triangles())
            .map(|i| {
                let [a, b, c] = surface.corners(i);
                (b - a).cross(c - a).length() / 2.0
            })
            .sum()
    }

    /// True if every triangle's normal points away from `inside`.
    fn faces_outward(surface: &TriSurface, inside: DVec3) -> bool {
        (0..surface.n_triangles()).all(|i| {
            let [a, b, c] = surface.corners(i);
            surface.unit_normal(i).dot((a + b + c) / 3.0 - inside) > 0.0
        })
    }

    #[test]
    fn a_box_is_twelve_outward_triangles_with_its_exact_area() {
        let surface = Surface::Box {
            min: DVec3::ZERO,
            max: DVec3::new(1.0, 2.0, 3.0),
        }
        .triangulated(DVec3::ZERO, 1.0);
        assert_eq!(surface.n_triangles(), 12);
        assert!((area(&surface) - 22.0).abs() < 1e-12);
        assert!(faces_outward(&surface, DVec3::new(0.5, 1.0, 1.5)));
    }

    #[test]
    fn a_sphere_has_its_corners_on_the_sphere_and_nearly_its_area() {
        let centre = DVec3::new(1.0, -2.0, 0.5);
        let surface = Surface::Sphere {
            centre,
            radius: 2.0,
        }
        .triangulated(DVec3::ZERO, 1.0);
        assert!(
            surface
                .points()
                .iter()
                .all(|p| ((*p - centre).length() - 2.0).abs() < 1e-12)
        );
        let exact = 4.0 * std::f64::consts::PI * 4.0;
        assert!((area(&surface) / exact - 1.0).abs() < 0.01);
        assert!(faces_outward(&surface, centre));
    }

    #[test]
    fn a_cylinder_is_closed_at_both_ends() {
        let surface = Surface::Cylinder {
            point1: DVec3::ZERO,
            point2: DVec3::new(0.0, 4.0, 0.0),
            radius: 0.5,
        }
        .triangulated(DVec3::ZERO, 1.0);
        assert_eq!(surface.n_triangles(), 4 * FACETS_AROUND);
        let exact = TAU * 0.5 * 4.0 + 2.0 * std::f64::consts::PI * 0.25;
        assert!((area(&surface) / exact - 1.0).abs() < 0.01);
        assert!(faces_outward(&surface, DVec3::new(0.0, 2.0, 0.0)));
    }

    #[test]
    fn a_plane_is_a_square_around_the_point_nearest_the_centre_asked_for() {
        let plane = Surface::Plane {
            point: DVec3::new(0.0, 0.0, 1.0),
            normal: DVec3::Z,
        };
        let surface = plane.triangulated(DVec3::new(5.0, 6.0, 7.0), 2.0);
        assert_eq!(surface.n_triangles(), 2);
        assert!(surface.points().iter().all(|p| (p.z - 1.0).abs() < 1e-12));
        let (min, max) = surface.bounds().unwrap();
        assert!(((min + max) / 2.0 - DVec3::new(5.0, 6.0, 1.0)).length() < 1e-12);
        assert!((area(&surface) - 16.0).abs() < 1e-9);
    }

    #[test]
    fn thinning_keeps_the_shape_within_the_limit() {
        let sheet = TriSurface::from_grid(100, 100, |u, v| {
            DVec3::new(u, v, 0.05 * (TAU * u).sin() * (TAU * v).cos())
        });
        assert_eq!(sheet.n_triangles(), 20_000);
        let thin = sheet.thinned(2_000);
        assert!(thin.n_triangles() <= 2_000);
        assert!(thin.n_triangles() > 300, "{} left", thin.n_triangles());
        let (min, max) = thin.bounds().unwrap();
        assert!(min.x < 0.05 && max.x > 0.95 && min.y < 0.05 && max.y > 0.95);
        assert!((area(&thin) / area(&sheet) - 1.0).abs() < 0.1);
        assert_eq!(sheet.thinned(50_000), sheet, "small enough stays as it is");
    }
}
