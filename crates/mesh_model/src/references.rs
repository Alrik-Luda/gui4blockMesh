//! Reference geometry: planes and axes that are not meshed.
//!
//! A reference plane (a point and a normal) or axis (a point and a direction) helps place
//! and hold mesh elements: new geometry is drawn on it, points snap to it, relations keep
//! points on it. blockMesh never sees them; the model keeps them in its settings, so every
//! change is one undoable settings step, and the export writes them as marked comments.
//! Both extend without end; the view draws a plane as a square and an axis as a line,
//! sized to the model. Names are unique among all references.

use glam::DVec3;
use serde::{Deserialize, Serialize};

/// What a reference is and where it lies.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum ReferenceShape {
    /// A plane through `origin` with unit normal `normal`.
    Plane {
        /// A point of the plane (metres).
        origin: DVec3,
        /// Its unit normal.
        normal: DVec3,
    },
    /// An axis through `origin` along unit `direction`.
    Axis {
        /// A point of the axis (metres).
        origin: DVec3,
        /// Its unit direction.
        direction: DVec3,
    },
}

/// A named reference plane or axis.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Reference {
    /// Its name, unique among the references.
    pub name: String,
    /// What it is and where it lies.
    pub shape: ReferenceShape,
}

impl Reference {
    /// A plane through `origin` with normal `normal` (normalised); `None` for a zero normal.
    pub fn plane(name: impl Into<String>, origin: DVec3, normal: DVec3) -> Option<Self> {
        Some(Self {
            name: name.into(),
            shape: ReferenceShape::Plane {
                origin,
                normal: normal.try_normalize()?,
            },
        })
    }

    /// An axis through `origin` along `direction` (normalised); `None` for a zero direction.
    pub fn axis(name: impl Into<String>, origin: DVec3, direction: DVec3) -> Option<Self> {
        Some(Self {
            name: name.into(),
            shape: ReferenceShape::Axis {
                origin,
                direction: direction.try_normalize()?,
            },
        })
    }

    /// True for a plane, false for an axis.
    pub fn is_plane(&self) -> bool {
        matches!(self.shape, ReferenceShape::Plane { .. })
    }

    /// Its point.
    pub fn origin(&self) -> DVec3 {
        match self.shape {
            ReferenceShape::Plane { origin, .. } | ReferenceShape::Axis { origin, .. } => origin,
        }
    }

    /// A plane's normal or an axis's direction (unit length).
    pub fn direction(&self) -> DVec3 {
        match self.shape {
            ReferenceShape::Plane { normal, .. } => normal,
            ReferenceShape::Axis { direction, .. } => direction,
        }
    }

    /// The same reference moved to `origin` and turned to `direction` (normalised; the old
    /// one if it is zero).
    pub fn placed(&self, origin: DVec3, direction: DVec3) -> Self {
        let direction = direction.try_normalize().unwrap_or(self.direction());
        let shape = match self.shape {
            ReferenceShape::Plane { .. } => ReferenceShape::Plane {
                origin,
                normal: direction,
            },
            ReferenceShape::Axis { .. } => ReferenceShape::Axis { origin, direction },
        };
        Self {
            name: self.name.clone(),
            shape,
        }
    }

    /// The point of `self` nearest to `at`: its foot on the plane or the axis.
    pub fn nearest_to(&self, at: DVec3) -> DVec3 {
        let (origin, direction) = (self.origin(), self.direction());
        let along = (at - origin).dot(direction);
        if self.is_plane() {
            at - direction * along
        } else {
            origin + direction * along
        }
    }
}

/// Two unit directions in the plane with unit normal `normal`, at right angles, with
/// `u × v = normal`: `u` from the world axis least along the normal, so a plane in a world
/// plane gets world axes (the XY plane: X and Y).
pub fn plane_basis(normal: DVec3) -> (DVec3, DVec3) {
    let world = DVec3::AXES
        .into_iter()
        .min_by(|a, b| a.dot(normal).abs().total_cmp(&b.dot(normal).abs()))
        .expect("three axes");
    let u = (world - normal * world.dot(normal)).normalize();
    (u, normal.cross(u))
}

/// A name for a new reference: `Plane1`, `Plane2`, … or `Axis1`, … , the first one that
/// `existing` does not use.
pub fn new_reference_name(existing: &[Reference], is_plane: bool) -> String {
    let stem = if is_plane { "Plane" } else { "Axis" };
    (1..)
        .map(|n| format!("{stem}{n}"))
        .find(|name| existing.iter().all(|r| &r.name != name))
        .expect("an unused name")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_point_lands_on_the_plane_or_the_axis_and_names_count_up() {
        let plane = Reference::plane("Plane1", DVec3::Z, DVec3::Z * 3.0).unwrap();
        assert_eq!(plane.direction(), DVec3::Z);
        assert_eq!(
            plane.nearest_to(DVec3::new(1.0, 2.0, 5.0)),
            DVec3::new(1.0, 2.0, 1.0)
        );
        let axis = Reference::axis("Axis1", DVec3::ZERO, DVec3::X).unwrap();
        assert_eq!(
            axis.nearest_to(DVec3::new(2.0, 3.0, 4.0)),
            DVec3::new(2.0, 0.0, 0.0)
        );
        assert!(Reference::plane("p", DVec3::ZERO, DVec3::ZERO).is_none());
        assert_eq!(new_reference_name(&[plane], true), "Plane2");
        assert_eq!(new_reference_name(&[], false), "Axis1");
    }
}
