//! `Surface`: a geometry entry in the form the viewport shows, snaps to and projects onto.
//!
//! A [`crate::GeometryEntry`] is what the dictionary says and is written back as it was
//! read. A [`Surface`] is what that means in space: one of OpenFOAM 14's searchable shapes
//! (box, sphere, cylinder, plane) or the triangles of a surface file, always in metres. The
//! dialect turns an entry into a [`SurfaceSpec`]; a spec that names a file becomes a surface
//! once the file is found in the case and read.

use std::sync::Arc;

use glam::DVec3;

use crate::index::SurfaceIndex;
use crate::tri_surface::TriSurface;

/// A surface in space, in metres.
#[derive(Clone, Debug, PartialEq)]
pub enum Surface {
    /// An axis-aligned box (OpenFOAM 14 `box`, formerly `searchableBox`).
    Box {
        /// The smallest corner.
        min: DVec3,
        /// The largest corner.
        max: DVec3,
    },
    /// A sphere (`sphere`, formerly `searchableSphere`).
    Sphere {
        /// The centre.
        centre: DVec3,
        /// The radius.
        radius: f64,
    },
    /// A cylinder closed by its two end discs (`cylinder`, formerly `searchableCylinder`).
    Cylinder {
        /// The centre of one end.
        point1: DVec3,
        /// The centre of the other end.
        point2: DVec3,
        /// The radius.
        radius: f64,
    },
    /// An unbounded plane (`plane`, formerly `searchablePlane`).
    Plane {
        /// A point on the plane.
        point: DVec3,
        /// The unit normal.
        normal: DVec3,
    },
    /// The triangles of a surface file (`triSurface`, formerly `triSurfaceMesh`), with
    /// their search tree and features.
    Triangles(Arc<SurfaceIndex>),
}

impl Surface {
    /// A box, if `min` is nowhere above `max` (OpenFOAM 14 stops on such a box with "Illegal
    /// bounding box specification").
    ///
    /// # Errors
    /// What is wrong, as a sentence.
    pub fn new_box(min: DVec3, max: DVec3) -> Result<Self, String> {
        if !(min.is_finite() && max.is_finite()) {
            return Err("its corners are not finite numbers".to_string());
        }
        if min.cmpgt(max).any() {
            return Err(format!(
                "its `min` {min} lies above its `max` {max} in some direction"
            ));
        }
        Ok(Self::Box { min, max })
    }

    /// A sphere with a positive radius.
    ///
    /// # Errors
    /// What is wrong, as a sentence.
    pub fn new_sphere(centre: DVec3, radius: f64) -> Result<Self, String> {
        if !(centre.is_finite() && radius.is_finite() && radius > 0.0) {
            return Err(format!("its radius {radius} is not a positive number"));
        }
        Ok(Self::Sphere { centre, radius })
    }

    /// A cylinder with a positive radius between two different points.
    ///
    /// # Errors
    /// What is wrong, as a sentence.
    pub fn new_cylinder(point1: DVec3, point2: DVec3, radius: f64) -> Result<Self, String> {
        if !(radius.is_finite() && radius > 0.0) {
            return Err(format!("its radius {radius} is not a positive number"));
        }
        if !(point1.is_finite() && point2.is_finite()) || point1 == point2 {
            return Err("its `point1` and `point2` are the same point".to_string());
        }
        Ok(Self::Cylinder {
            point1,
            point2,
            radius,
        })
    }

    /// A plane through `point` across `normal` (any length but zero; OpenFOAM 14 stops on
    /// "Plane normal has zero length").
    ///
    /// # Errors
    /// What is wrong, as a sentence.
    pub fn new_plane(point: DVec3, normal: DVec3) -> Result<Self, String> {
        match normal.try_normalize() {
            Some(unit) if point.is_finite() => Ok(Self::Plane {
                point,
                normal: unit,
            }),
            _ => Err("its normal has zero length".to_string()),
        }
    }

    /// The surface of `triangles`; builds their search tree and finds their features, which
    /// takes a moment for a large surface.
    pub fn from_triangles(triangles: TriSurface) -> Self {
        Self::Triangles(Arc::new(SurfaceIndex::new(Arc::new(triangles))))
    }

    /// What kind of surface this is, for the user interface.
    pub fn kind_label(&self) -> &'static str {
        match self {
            Surface::Box { .. } => "box",
            Surface::Sphere { .. } => "sphere",
            Surface::Cylinder { .. } => "cylinder",
            Surface::Plane { .. } => "plane",
            Surface::Triangles(_) => "triangulated surface",
        }
    }

    /// The smallest and largest corner of the box around the surface. `None` for a plane,
    /// which has no end, and for a surface without triangles.
    pub fn bounds(&self) -> Option<(DVec3, DVec3)> {
        match self {
            Surface::Box { min, max } => Some((*min, *max)),
            Surface::Sphere { centre, radius } => Some((
                *centre - DVec3::splat(*radius),
                *centre + DVec3::splat(*radius),
            )),
            Surface::Cylinder {
                point1,
                point2,
                radius,
            } => {
                let axis = (*point2 - *point1).normalize_or_zero();
                let reach = DVec3::new(
                    (1.0 - axis.x * axis.x).max(0.0).sqrt(),
                    (1.0 - axis.y * axis.y).max(0.0).sqrt(),
                    (1.0 - axis.z * axis.z).max(0.0).sqrt(),
                ) * *radius;
                Some((point1.min(*point2) - reach, point1.max(*point2) + reach))
            }
            Surface::Plane { .. } => None,
            Surface::Triangles(index) => index.surface().bounds(),
        }
    }
}

/// What a geometry entry asks for, before any file is read.
#[derive(Clone, Debug, PartialEq)]
pub enum SurfaceSpec {
    /// A shape the entry describes completely.
    Shape(Surface),
    /// The triangles of a file of the case's geometry folder.
    File {
        /// The file name as the entry gives it (or the entry's own name, which OpenFOAM 14
        /// uses when there is no `file`).
        file_name: String,
        /// Metres per unit of the file: the entry's own `scale` or `units` times the
        /// dictionary's, because blockMesh projects before it scales.
        metres_per_file_unit: f64,
    },
}

/// Why a geometry entry has no [`SurfaceSpec`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SpecProblem {
    /// The entry's type is one gui4blockMesh keeps as written and does not show; the type
    /// word.
    TypeNotShown(String),
    /// The entry's type is shown, but its values are missing or wrong; what is wrong, as a
    /// sentence about "its ...".
    Invalid(String),
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shapes_refuse_what_openfoam_refuses() {
        assert!(Surface::new_box(DVec3::ZERO, DVec3::ONE).is_ok());
        assert!(
            Surface::new_box(DVec3::ONE, DVec3::ZERO)
                .unwrap_err()
                .contains("lies above")
        );
        assert!(Surface::new_sphere(DVec3::ZERO, 0.0).is_err());
        assert!(Surface::new_cylinder(DVec3::X, DVec3::X, 1.0).is_err());
        assert!(Surface::new_cylinder(DVec3::ZERO, DVec3::X, -1.0).is_err());
        assert_eq!(
            Surface::new_plane(DVec3::ZERO, DVec3::ZERO).unwrap_err(),
            "its normal has zero length"
        );
    }

    #[test]
    fn a_plane_keeps_a_unit_normal() {
        let plane = Surface::new_plane(DVec3::ONE, DVec3::new(0.0, 0.0, 5.0)).unwrap();
        assert_eq!(
            plane,
            Surface::Plane {
                point: DVec3::ONE,
                normal: DVec3::Z
            }
        );
        assert_eq!(plane.bounds(), None);
    }

    #[test]
    fn bounds_enclose_each_shape() {
        let sphere = Surface::new_sphere(DVec3::new(1.0, 2.0, 3.0), 0.5).unwrap();
        assert_eq!(
            sphere.bounds(),
            Some((DVec3::new(0.5, 1.5, 2.5), DVec3::new(1.5, 2.5, 3.5)))
        );
        let cylinder = Surface::new_cylinder(DVec3::ZERO, DVec3::new(0.0, 4.0, 0.0), 0.7).unwrap();
        let (min, max) = cylinder.bounds().unwrap();
        assert!((min - DVec3::new(-0.7, 0.0, -0.7)).length() < 1e-12);
        assert!((max - DVec3::new(0.7, 4.0, 0.7)).length() < 1e-12);
    }
}
