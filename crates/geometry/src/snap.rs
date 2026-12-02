//! Snapping onto surfaces: what the cursor points at, as a corner, an edge or the face.
//!
//! The cursor is a sight ray with a small circle around it on screen; in space that is a
//! tube that widens with the distance (a cone in a perspective view). Inside it the search
//! takes, in this order, the nearest corner, the nearest feature edge, and else the point
//! where the ray meets the surface. Only what is seen counts: a candidate behind another
//! surface is passed over unless hidden things are asked for.
//!
//! "Corner" and "edge" follow [`SurfaceIndex`]: corners and feature edges always count; an
//! ordinary point of the triangulation counts only while the triangle edges at it are at
//! least two snap circles long on screen, so a coarse surface offers its points and a fine
//! one does not drown the face in them.

use glam::DVec3;

use crate::index::SurfaceIndex;
use crate::surface::Surface;
use text_src::labels;

/// What part of a surface a snap landed on.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum SnapKind {
    /// A corner, or a point of a coarse triangulation.
    Vertex,
    /// A feature edge: a rim, a crease or a junction of surfaces.
    Edge,
    /// The face under the cursor.
    Face,
}

impl SnapKind {
    /// Words for the user interface.
    pub fn label(self) -> &'static str {
        match self {
            SnapKind::Vertex => text_src::label(labels::geometry::SURFACE_VERTEX),
            SnapKind::Edge => text_src::label(labels::geometry::SURFACE_EDGE),
            SnapKind::Face => text_src::label(labels::geometry::SURFACE),
        }
    }
}

/// The cursor in space: its sight ray and the snap circle around it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SightRay {
    /// Where the ray starts (on the near plane of a perspective view).
    pub origin: DVec3,
    /// Its unit direction, away from the viewer.
    pub direction: DVec3,
    /// The eye of a perspective view, where all sight rays meet; `None` for a parallel view.
    pub eye: Option<DVec3>,
    /// The radius of the snap circle at the origin, in metres.
    pub radius_at_origin: f64,
    /// How much the radius grows per metre along the ray (zero for a parallel view).
    pub radius_growth: f64,
}

impl SightRay {
    /// The radius of the snap circle `distance` along the ray.
    pub fn radius_at(&self, distance: f64) -> f64 {
        self.radius_at_origin + self.radius_growth * distance
    }

    /// How far along the ray `point` lies, and how far off it as a share of the snap circle
    /// there (1 on the circle); `None` behind the origin.
    fn place_of(&self, point: DVec3) -> Option<(f64, f64)> {
        let along = (point - self.origin).dot(self.direction);
        if along < 0.0 {
            return None;
        }
        let off_axis = (self.origin + self.direction * along - point).length();
        Some((
            along,
            off_axis / self.radius_at(along).max(f64::MIN_POSITIVE),
        ))
    }
}

/// Where a snap landed.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SurfaceSnap {
    /// The point on the surface.
    pub point: DVec3,
    /// What it is.
    pub kind: SnapKind,
    /// Which of the surfaces searched it lies on, by position.
    pub surface: usize,
    /// How far along the sight ray it lies.
    pub distance: f64,
}

/// A corner or edge point in the snap circle.
#[derive(Clone, Copy, Debug)]
struct Candidate {
    point: DVec3,
    surface: usize,
    distance: f64,
    /// Its distance from the ray as a share of the snap circle.
    closeness: f64,
}

/// What the cursor `ray` snaps to on `surfaces`: the nearest corner in the snap circle, else
/// the nearest feature edge, else the face the ray meets. With `sees_hidden` (X-ray),
/// corners and edges behind other surfaces count too.
pub fn snap_to_surfaces(
    surfaces: &[&SurfaceIndex],
    ray: &SightRay,
    sees_hidden: bool,
) -> Option<SurfaceSnap> {
    let mut vertices: Vec<Candidate> = Vec::new();
    let mut edges: Vec<Candidate> = Vec::new();
    for (position, index) in surfaces.iter().enumerate() {
        let surface = index.surface();
        index.visit_near_ray(
            ray.origin,
            ray.direction,
            ray.radius_at_origin,
            ray.radius_growth,
            |triangle| {
                let labels = surface.triangles()[triangle];
                let corners = surface.corners(triangle);
                for k in 0..3 {
                    let label = labels[k] as usize;
                    if let Some((distance, closeness)) = ray.place_of(corners[k])
                        && closeness <= 1.0
                        && (index.is_corner(label)
                            || (index.offers_plain_points()
                                && index.reach(label) >= 2.0 * ray.radius_at(distance)))
                    {
                        vertices.push(Candidate {
                            point: corners[k],
                            surface: position,
                            distance,
                            closeness,
                        });
                    }
                    if index.is_feature_edge(triangle, k) {
                        let on_edge = nearest_on_segment(ray, corners[k], corners[(k + 1) % 3]);
                        if let Some((distance, closeness)) = ray.place_of(on_edge)
                            && closeness <= 1.0
                        {
                            edges.push(Candidate {
                                point: on_edge,
                                surface: position,
                                distance,
                                closeness,
                            });
                        }
                    }
                }
            },
        );
    }
    let is_seen = |candidate: &Candidate| {
        sees_hidden || !is_hidden(surfaces, ray, candidate.point, candidate.distance)
    };
    for (kind, mut candidates) in [(SnapKind::Vertex, vertices), (SnapKind::Edge, edges)] {
        candidates.sort_by(|a, b| {
            a.closeness
                .total_cmp(&b.closeness)
                .then(a.distance.total_cmp(&b.distance))
        });
        if let Some(found) = candidates.iter().find(|c| is_seen(c)) {
            return Some(SurfaceSnap {
                point: found.point,
                kind,
                surface: found.surface,
                distance: found.distance,
            });
        }
    }
    surfaces
        .iter()
        .enumerate()
        .filter_map(|(position, index)| {
            let hit = index.ray_cast(ray.origin, ray.direction, 0.0, f64::INFINITY)?;
            Some(SurfaceSnap {
                point: hit.point,
                kind: SnapKind::Face,
                surface: position,
                distance: hit.distance,
            })
        })
        .min_by(|a, b| a.distance.total_cmp(&b.distance))
}

/// True if some surface lies between `point` and the viewer.
fn is_hidden(surfaces: &[&SurfaceIndex], ray: &SightRay, point: DVec3, distance: f64) -> bool {
    let (toward_viewer, reach) = match ray.eye {
        Some(eye) => {
            let offset = eye - point;
            let length = offset.length();
            if length <= 0.0 {
                return false;
            }
            (offset / length, length)
        }
        None => (-ray.direction, f64::INFINITY),
    };
    // Start a hair off the point, so the surface it lies on does not hide it; the hair is
    // a few thousandths of the snap circle there.
    let hair = 5.0e-3 * ray.radius_at(distance);
    surfaces
        .iter()
        .any(|index| index.ray_cast(point, toward_viewer, hair, reach).is_some())
}

/// The point of the segment from `from` to `to` nearest to the sight ray.
fn nearest_on_segment(ray: &SightRay, from: DVec3, to: DVec3) -> DVec3 {
    let along_segment = to - from;
    let offset = ray.origin - from;
    let (b, c) = (
        ray.direction.dot(along_segment),
        along_segment.length_squared(),
    );
    let (d, e) = (ray.direction.dot(offset), along_segment.dot(offset));
    let denominator = c - b * b;
    let mut share = if denominator > 1e-12 * c.max(f64::MIN_POSITIVE) {
        ((e - b * d) / denominator).clamp(0.0, 1.0)
    } else {
        0.0
    };
    if share * b - d < 0.0 && c > 0.0 {
        // The nearest point of the ray would lie behind its origin: measure from the origin.
        share = (e / c).clamp(0.0, 1.0);
    }
    from + along_segment * share
}

impl Surface {
    /// A snap point found on this surface's triangles ([`Surface::triangulated`]), moved
    /// onto the surface itself: onto the sphere along its radius, onto the cylinder's wall
    /// or end, and for an edge of a cylinder onto the true circle of its rim. Boxes, planes
    /// and triangulated surfaces are their triangles, so the point stays.
    pub fn refined_snap(&self, point: DVec3, kind: SnapKind) -> DVec3 {
        match self {
            Surface::Sphere { centre, radius } => match (point - *centre).try_normalize() {
                Some(outward) => *centre + outward * *radius,
                None => point,
            },
            Surface::Cylinder {
                point1,
                point2,
                radius,
            } => {
                if kind == SnapKind::Edge {
                    let axis = (*point2 - *point1).normalize_or_zero();
                    let end = if point.distance_squared(*point1) <= point.distance_squared(*point2)
                    {
                        *point1
                    } else {
                        *point2
                    };
                    let across = (point - end) - (point - end).dot(axis) * axis;
                    match across.try_normalize() {
                        Some(outward) => end + outward * *radius,
                        None => point,
                    }
                } else {
                    self.nearest(point, f64::INFINITY)
                        .map_or(point, |hit| hit.point)
                }
            }
            Surface::Box { .. } | Surface::Plane { .. } | Surface::Triangles(_) => point,
        }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use super::*;
    use crate::tri_surface::TriSurface;

    /// A parallel sight ray down the z axis through `(x, y)`, with a snap circle of `radius`.
    fn ray_down(x: f64, y: f64, radius: f64) -> SightRay {
        SightRay {
            origin: DVec3::new(x, y, 10.0),
            direction: -DVec3::Z,
            eye: None,
            radius_at_origin: radius,
            radius_growth: 0.0,
        }
    }

    fn unit_box() -> Arc<SurfaceIndex> {
        let cube = Surface::Box {
            min: DVec3::ZERO,
            max: DVec3::ONE,
        };
        SurfaceIndex::of_shape(&cube, cube.triangulated(DVec3::ZERO, 1.0))
    }

    fn snap_one(index: &SurfaceIndex, ray: &SightRay) -> Option<SurfaceSnap> {
        snap_to_surfaces(&[index], ray, false)
    }

    #[test]
    fn a_corner_wins_over_an_edge_and_an_edge_over_the_face() {
        let cube = unit_box();
        let corner = snap_one(&cube, &ray_down(0.98, 0.97, 0.05)).unwrap();
        assert_eq!(corner.kind, SnapKind::Vertex);
        assert_eq!(corner.point, DVec3::ONE);
        let edge = snap_one(&cube, &ray_down(0.5, 0.98, 0.05)).unwrap();
        assert_eq!(edge.kind, SnapKind::Edge);
        assert!((edge.point - DVec3::new(0.5, 1.0, 1.0)).length() < 1e-12);
        let face = snap_one(&cube, &ray_down(0.4, 0.6, 0.05)).unwrap();
        assert_eq!(face.kind, SnapKind::Face);
        assert!((face.point - DVec3::new(0.4, 0.6, 1.0)).length() < 1e-12);
        assert!(snap_one(&cube, &ray_down(3.0, 3.0, 0.05)).is_none());
    }

    #[test]
    fn the_diagonal_of_a_box_side_is_no_edge() {
        let cube = unit_box();
        let on_diagonal = snap_one(&cube, &ray_down(0.5, 0.5, 0.05)).unwrap();
        assert_eq!(on_diagonal.kind, SnapKind::Face);
    }

    #[test]
    fn of_two_edges_under_the_cursor_the_one_in_front_is_taken() {
        let cube = unit_box();
        // Just beside the top's edge x = 1, outside the box: the ray passes the top edge and
        // the bottom edge below it.
        let seen = snap_one(&cube, &ray_down(1.02, 0.5, 0.05)).unwrap();
        assert_eq!(seen.kind, SnapKind::Edge);
        assert!(
            (seen.point - DVec3::new(1.0, 0.5, 1.0)).length() < 1e-12,
            "the top edge"
        );
    }

    #[test]
    fn a_surface_in_front_hides_what_lies_behind_it() {
        let cube = unit_box();
        let lid = SurfaceIndex::new(Arc::new(
            TriSurface::new(
                vec![
                    DVec3::new(-5.0, -5.0, 2.0),
                    DVec3::new(10.0, -5.0, 2.0),
                    DVec3::new(-5.0, 10.0, 2.0),
                ],
                vec![[0, 1, 2]],
            )
            .unwrap(),
        ));
        let snap = snap_to_surfaces(&[&cube, &lid], &ray_down(0.98, 0.97, 0.05), false).unwrap();
        assert_eq!(snap.kind, SnapKind::Face, "the corner is behind the lid");
        assert_eq!(snap.surface, 1);
        assert!((snap.point.z - 2.0).abs() < 1e-12);
        let through = snap_to_surfaces(&[&cube, &lid], &ray_down(0.98, 0.97, 0.05), true).unwrap();
        assert_eq!((through.kind, through.surface), (SnapKind::Vertex, 0));
    }

    #[test]
    fn points_of_a_coarse_surface_count_and_points_of_a_fine_one_do_not() {
        let sheet = |n: usize| {
            SurfaceIndex::new(Arc::new(TriSurface::from_grid(n, n, |u, v| {
                DVec3::new(u, v, 0.0)
            })))
        };
        // Cells of 0.25 against a snap circle of 0.05: the grid points are well apart.
        let coarse = sheet(4);
        let at_point = snap_one(&coarse, &ray_down(0.52, 0.49, 0.05)).unwrap();
        assert_eq!(at_point.kind, SnapKind::Vertex);
        assert!((at_point.point - DVec3::new(0.5, 0.5, 0.0)).length() < 1e-12);
        // Cells of 0.01: every snap circle holds dozens of points, so none counts.
        let fine = sheet(100);
        let on_face = snap_one(&fine, &ray_down(0.52, 0.49, 0.05)).unwrap();
        assert_eq!(on_face.kind, SnapKind::Face);
        assert!((on_face.point - DVec3::new(0.52, 0.49, 0.0)).length() < 1e-12);
        // Its rim and its four ends still count.
        let rim = snap_one(&fine, &ray_down(0.52, 0.02, 0.05)).unwrap();
        assert_eq!(rim.kind, SnapKind::Edge);
        assert!((rim.point - DVec3::new(0.52, 0.0, 0.0)).length() < 1e-12);
        let end = snap_one(&fine, &ray_down(0.98, 0.02, 0.05)).unwrap();
        assert_eq!(end.kind, SnapKind::Vertex);
        assert_eq!(end.point, DVec3::new(1.0, 0.0, 0.0));
    }

    #[test]
    fn a_perspective_ray_widens_with_the_distance() {
        let cube = unit_box();
        let eye = DVec3::new(0.92, 0.92, 11.0);
        let ray = SightRay {
            origin: eye - DVec3::Z,
            direction: -DVec3::Z,
            eye: Some(eye),
            radius_at_origin: 0.01,
            radius_growth: 0.01,
        };
        assert!((ray.radius_at(9.0) - 0.1).abs() < 1e-12);
        // 0.08 from the top's edges and 0.11 from its corner: far outside the circle at the
        // origin, the edges inside it at the box.
        let snap = snap_one(&cube, &ray).unwrap();
        assert_eq!(snap.kind, SnapKind::Edge);
        let nearer = SightRay {
            origin: DVec3::new(0.95, 0.95, 10.0),
            eye: Some(DVec3::new(0.95, 0.95, 11.0)),
            ..ray
        };
        assert_eq!(snap_one(&cube, &nearer).unwrap().kind, SnapKind::Vertex);
    }

    #[test]
    fn snaps_on_the_facets_of_a_sphere_and_a_cylinder_end_on_the_true_shape() {
        let sphere = Surface::Sphere {
            centre: DVec3::ZERO,
            radius: 2.0,
        };
        let index = SurfaceIndex::of_shape(&sphere, sphere.triangulated(DVec3::ZERO, 1.0));
        // Straight onto a point between facets: it is no point of the sphere.
        let facet_point = index.surface().points()[200];
        let onto_it = ray_down(facet_point.x, facet_point.y, 0.02);
        let snap = snap_one(&index, &onto_it).unwrap();
        assert_eq!(
            snap.kind,
            SnapKind::Face,
            "a sphere has no edges or corners"
        );
        let refined = sphere.refined_snap(snap.point, snap.kind);
        assert!((refined.length() - 2.0).abs() < 1e-12);
        assert!((refined - snap.point).length() < 0.01);

        let cylinder = Surface::Cylinder {
            point1: DVec3::ZERO,
            point2: DVec3::new(0.0, 0.0, 3.0),
            radius: 1.0,
        };
        let index = SurfaceIndex::of_shape(&cylinder, cylinder.triangulated(DVec3::ZERO, 1.0));
        let rim = snap_one(&index, &ray_down(0.69, 0.71, 0.03)).unwrap();
        assert_eq!(rim.kind, SnapKind::Edge);
        let on_rim = cylinder.refined_snap(rim.point, rim.kind);
        assert!((on_rim.z - 3.0).abs() < 1e-12);
        assert!(
            (on_rim.truncate().length() - 1.0).abs() < 1e-12,
            "on the true circle"
        );
        let wall_ray = SightRay {
            origin: DVec3::new(5.0, 0.3, 1.5),
            direction: -DVec3::X,
            ..ray_down(0.0, 0.0, 0.02)
        };
        let wall = snap_one(&index, &wall_ray).unwrap();
        let on_wall = cylinder.refined_snap(wall.point, wall.kind);
        assert!((on_wall.truncate().length() - 1.0).abs() < 1e-12);
    }
}

#[cfg(test)]
mod plane_tests {
    use super::*;

    #[test]
    fn a_plane_offers_its_face_only_never_the_rim_of_the_square_drawn_for_it() {
        let plane = Surface::Plane {
            point: DVec3::ZERO,
            normal: DVec3::Z,
        };
        let index = SurfaceIndex::of_shape(&plane, plane.triangulated(DVec3::ZERO, 1.0));
        let ray = SightRay {
            origin: DVec3::new(0.99, 0.99, 10.0),
            direction: -DVec3::Z,
            eye: None,
            radius_at_origin: 0.05,
            radius_growth: 0.0,
        };
        let snap = snap_to_surfaces(&[&index], &ray, false).unwrap();
        assert_eq!(snap.kind, SnapKind::Face);
    }
}
