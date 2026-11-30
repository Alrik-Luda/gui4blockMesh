//! The point of a [`Surface`] nearest to a position, with the surface normal there, found
//! the way OpenFOAM 14's searchable surfaces find it (`findNearest` and `getNormal` of
//! `box`, `sphere`, `cylinder`, `plane` and `triSurface`), ties and edge cases included,
//! because this is what blockMesh's projections are built on.

use glam::DVec3;

use crate::surface::Surface;

/// OpenFOAM's `rootVSmall`: below it a length counts as zero.
const ROOT_V_SMALL: f64 = 1.0e-150;
/// OpenFOAM's `small`.
const SMALL: f64 = 1.0e-15;

/// A point on a surface and the surface normal there.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SurfaceHit {
    /// The point.
    pub point: DVec3,
    /// The unit normal of the surface at the point (zero for a triangle without area).
    pub normal: DVec3,
}

impl Surface {
    /// The point of the surface nearest to `sample`, if it lies within the squared distance
    /// `max_distance_squared`; OpenFOAM searches within such a distance and leaves a point
    /// where it is when nothing is found.
    pub fn nearest(&self, sample: DVec3, max_distance_squared: f64) -> Option<SurfaceHit> {
        match self {
            Surface::Box { min, max } => nearest_on_box(*min, *max, sample, max_distance_squared),
            Surface::Sphere { centre, radius } => {
                let offset = sample - *centre;
                let distance = offset.length();
                let gap = distance - *radius;
                if max_distance_squared < gap * gap {
                    return None;
                }
                let outward = if distance < ROOT_V_SMALL {
                    DVec3::X
                } else {
                    offset / distance
                };
                Some(SurfaceHit {
                    point: *centre + outward * *radius,
                    normal: outward,
                })
            }
            Surface::Cylinder {
                point1,
                point2,
                radius,
            } => nearest_on_cylinder(*point1, *point2, *radius, sample, max_distance_squared),
            Surface::Plane { point, normal } => {
                let nearest = sample - normal.dot(sample - *point) * *normal;
                (nearest.distance_squared(sample) <= max_distance_squared).then_some(SurfaceHit {
                    point: nearest,
                    normal: *normal,
                })
            }
            Surface::Triangles(index) => {
                let hit = index.nearest(sample, max_distance_squared)?;
                Some(SurfaceHit {
                    point: hit.point,
                    normal: index.surface().unit_normal(hit.triangle),
                })
            }
        }
    }
}

/// `searchableSurfaces::box::findNearest`: a point outside is moved onto the box direction
/// by direction (x, then y, then z); a point inside goes to the nearest side, judged against
/// the middle of the box. The normal is that of the side reached last.
fn nearest_on_box(
    min: DVec3,
    max: DVec3,
    sample: DVec3,
    max_distance_squared: f64,
) -> Option<SurfaceHit> {
    let middle = (min + max) / 2.0;
    let mut point = sample;
    let mut near_side = DVec3::ZERO;
    let mut last_side: Option<(usize, bool)> = None;
    let mut is_outside = false;
    for axis in 0..3 {
        if point[axis] < min[axis] {
            point[axis] = min[axis];
            last_side = Some((axis, false));
            is_outside = true;
        } else if point[axis] > max[axis] {
            point[axis] = max[axis];
            last_side = Some((axis, true));
            is_outside = true;
        } else if point[axis] > middle[axis] {
            near_side[axis] = max[axis];
        } else {
            near_side[axis] = min[axis];
        }
    }
    if !is_outside {
        let gap = (point - near_side).abs();
        let axis = if gap.x < gap.y {
            if gap.x < gap.z { 0 } else { 2 }
        } else if gap.y < gap.z {
            1
        } else {
            2
        };
        point[axis] = near_side[axis];
        last_side = Some((axis, near_side[axis] == max[axis] && max[axis] != min[axis]));
    }
    if point.distance_squared(sample) > max_distance_squared {
        return None;
    }
    let (axis, is_max_side) = last_side?;
    let mut normal = DVec3::ZERO;
    normal[axis] = if is_max_side { 1.0 } else { -1.0 };
    Some(SurfaceHit { point, normal })
}

/// `searchableSurfaces::cylinder::findNearest` and `getNormal`: the nearest of the wall and
/// the two end discs.
fn nearest_on_cylinder(
    point1: DVec3,
    point2: DVec3,
    radius: f64,
    sample: DVec3,
    max_distance_squared: f64,
) -> Option<SurfaceHit> {
    let length = (point2 - point1).length();
    let axis = (point2 - point1) / length;
    let mut across = sample - point1;
    let along = across.dot(axis);
    across -= along * axis;
    let off_axis = across.length();
    let outward = if off_axis < ROOT_V_SMALL {
        DVec3::ZERO
    } else {
        across / off_axis
    };
    let point = if along <= 0.0 {
        point1 + off_axis.min(radius) * outward
    } else if along >= length {
        point2 + off_axis.min(radius) * outward
    } else {
        let on_wall = if off_axis < ROOT_V_SMALL {
            // Exactly on the centre line: any point of the wall.
            let mut any = DVec3::X.cross(axis);
            if any.length() < SMALL {
                any = DVec3::Y.cross(axis);
            }
            sample + radius * any.normalize()
        } else {
            sample + (radius - off_axis) * outward
        };
        let end = if along < 0.5 * length { point1 } else { point2 };
        let on_end = end + off_axis.min(radius) * outward;
        if sample.distance_squared(on_wall) < sample.distance_squared(on_end) {
            on_wall
        } else {
            on_end
        }
    };
    if sample.distance_squared(point) >= max_distance_squared {
        return None;
    }
    Some(SurfaceHit {
        point,
        normal: cylinder_normal(point1, axis, length, radius, point),
    })
}

/// `searchableSurfaces::cylinder::getNormal` for a point on the cylinder.
fn cylinder_normal(point1: DVec3, axis: DVec3, length: f64, radius: f64, hit: DVec3) -> DVec3 {
    let mut across = hit - point1;
    let along = across.dot(axis);
    across -= along * axis;
    let off_axis = across.length();
    let outward = || across / off_axis;
    if along <= 0.0 {
        if off_axis - radius < along.abs() {
            -axis
        } else {
            outward()
        }
    } else if along <= 0.5 * length {
        if off_axis >= radius || radius - off_axis < along {
            outward()
        } else {
            -axis
        }
    } else if along <= length {
        if off_axis >= radius || radius - off_axis < length - along {
            outward()
        } else {
            axis
        }
    } else if off_axis - radius < along - length {
        axis
    } else {
        outward()
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use super::*;
    use crate::index::SurfaceIndex;
    use crate::tri_surface::TriSurface;

    const FAR: f64 = 1.0e30;

    fn close(a: DVec3, b: DVec3) -> bool {
        (a - b).length() < 1e-12
    }

    #[test]
    fn a_sphere_projects_along_its_radius_and_its_centre_goes_to_plus_x() {
        let sphere = Surface::Sphere {
            centre: DVec3::new(1.0, 0.0, 0.0),
            radius: 2.0,
        };
        let hit = sphere.nearest(DVec3::new(1.0, 5.0, 0.0), FAR).unwrap();
        assert!(close(hit.point, DVec3::new(1.0, 2.0, 0.0)) && close(hit.normal, DVec3::Y));
        let inside = sphere.nearest(DVec3::new(1.0, 0.0, -0.5), FAR).unwrap();
        assert!(close(inside.point, DVec3::new(1.0, 0.0, -2.0)));
        let centre = sphere.nearest(DVec3::new(1.0, 0.0, 0.0), FAR).unwrap();
        assert!(
            close(centre.point, DVec3::new(3.0, 0.0, 0.0)),
            "as OpenFOAM does"
        );
        assert!(
            sphere.nearest(DVec3::new(1.0, 5.0, 0.0), 8.9).is_none(),
            "3 away"
        );
        assert!(sphere.nearest(DVec3::new(1.0, 5.0, 0.0), 9.0).is_some());
    }

    #[test]
    fn a_plane_drops_the_point_along_its_normal() {
        let plane = Surface::Plane {
            point: DVec3::new(0.0, 0.0, 1.0),
            normal: DVec3::Z,
        };
        let hit = plane.nearest(DVec3::new(3.0, 4.0, 6.0), FAR).unwrap();
        assert!(close(hit.point, DVec3::new(3.0, 4.0, 1.0)) && hit.normal == DVec3::Z);
        assert!(plane.nearest(DVec3::new(3.0, 4.0, 6.0), 24.0).is_none());
    }

    #[test]
    fn a_box_takes_outside_points_to_its_sides_edges_and_corners() {
        let cube = Surface::Box {
            min: DVec3::ZERO,
            max: DVec3::ONE,
        };
        let side = cube.nearest(DVec3::new(0.3, 0.4, 3.0), FAR).unwrap();
        assert!(close(side.point, DVec3::new(0.3, 0.4, 1.0)) && side.normal == DVec3::Z);
        let edge = cube.nearest(DVec3::new(2.0, 0.4, 3.0), FAR).unwrap();
        assert!(close(edge.point, DVec3::new(1.0, 0.4, 1.0)));
        assert_eq!(
            edge.normal,
            DVec3::Z,
            "the side reached last, as OpenFOAM notes it"
        );
        let corner = cube.nearest(DVec3::new(-1.0, -1.0, -1.0), FAR).unwrap();
        assert!(close(corner.point, DVec3::ZERO) && corner.normal == -DVec3::Z);
        assert!(cube.nearest(DVec3::new(0.3, 0.4, 3.0), 3.9).is_none());
    }

    #[test]
    fn a_box_takes_inside_points_to_the_nearest_side() {
        let cube = Surface::Box {
            min: DVec3::ZERO,
            max: DVec3::new(4.0, 2.0, 2.0),
        };
        let hit = cube.nearest(DVec3::new(3.5, 1.2, 0.9), FAR).unwrap();
        assert!(close(hit.point, DVec3::new(4.0, 1.2, 0.9)) && hit.normal == DVec3::X);
        let low = cube.nearest(DVec3::new(2.0, 0.1, 0.9), FAR).unwrap();
        assert!(close(low.point, DVec3::new(2.0, 0.0, 0.9)) && low.normal == -DVec3::Y);
    }

    #[test]
    fn a_cylinder_chooses_between_its_wall_and_its_ends() {
        let cylinder = Surface::Cylinder {
            point1: DVec3::ZERO,
            point2: DVec3::new(0.0, 0.0, 10.0),
            radius: 1.0,
        };
        let wall = cylinder.nearest(DVec3::new(3.0, 0.0, 5.0), FAR).unwrap();
        assert!(close(wall.point, DVec3::new(1.0, 0.0, 5.0)) && close(wall.normal, DVec3::X));
        let inside = cylinder.nearest(DVec3::new(0.0, 0.6, 5.0), FAR).unwrap();
        assert!(close(inside.point, DVec3::new(0.0, 1.0, 5.0)));
        let near_end = cylinder.nearest(DVec3::new(0.0, 0.2, 0.3), FAR).unwrap();
        assert!(close(near_end.point, DVec3::new(0.0, 0.2, 0.0)));
        assert!(close(near_end.normal, -DVec3::Z));
        let beyond = cylinder.nearest(DVec3::new(0.5, 0.0, 12.0), FAR).unwrap();
        assert!(close(beyond.point, DVec3::new(0.5, 0.0, 10.0)) && close(beyond.normal, DVec3::Z));
        let past_rim = cylinder.nearest(DVec3::new(4.0, 0.0, -1.0), FAR).unwrap();
        assert!(
            close(past_rim.point, DVec3::new(1.0, 0.0, 0.0)),
            "clipped to the rim"
        );
        let on_axis = cylinder.nearest(DVec3::new(0.0, 0.0, 5.0), FAR).unwrap();
        assert!(((on_axis.point - DVec3::new(0.0, 0.0, 5.0)).length() - 1.0).abs() < 1e-12);
        assert!(
            cylinder.nearest(DVec3::new(3.0, 0.0, 5.0), 4.0).is_none(),
            "strictly within"
        );
    }

    #[test]
    fn triangles_give_the_nearest_point_and_the_normal_of_its_triangle() {
        let ramp = TriSurface::new(
            vec![DVec3::ZERO, DVec3::X, DVec3::new(0.0, 1.0, 1.0)],
            vec![[0, 1, 2]],
        )
        .unwrap();
        let surface = Surface::Triangles(Arc::new(SurfaceIndex::new(Arc::new(ramp))));
        let hit = surface.nearest(DVec3::new(0.25, 1.0, 0.0), FAR).unwrap();
        assert!(close(hit.point, DVec3::new(0.25, 0.5, 0.5)));
        let expected = DVec3::new(0.0, -1.0, 1.0).normalize();
        assert!(close(hit.normal, expected));
        assert!(surface.nearest(DVec3::new(0.25, 1.0, 0.0), 0.4).is_none());
    }
}
