//! Geometry: what the `geometry` dictionary of a blockMeshDict says, and what it means in
//! space.
//!
//! - [`GeometryEntry`] and [`GeometryShape`] are the dictionary's entries as the model keeps
//!   them and the writer writes them back. Box, sphere and cylinder are held as numbers;
//!   anything else (a `triSurface` file, `plane`, `extrudedCircle`, `plate`, ...) is kept as
//!   an opaque [`GeometryShape::External`] entry, so it is written back unchanged.
//! - [`Surface`] is an entry as the viewport shows it: one of OpenFOAM 14's searchable shapes
//!   or the triangles of a surface file ([`TriSurface`]), in metres. The dialect says what an
//!   entry asks for ([`SurfaceSpec`]); [`read_surface_bytes`] reads STL (ASCII and binary) and
//!   OBJ files.
//! - [`SurfaceIndex`] makes a triangulated surface quick to ask about (the triangle a ray
//!   meets, the nearest point) and knows its feature edges and corners; [`Surface::nearest`]
//!   finds the nearest point of any surface as OpenFOAM 14 finds it.
//! - [`project_point`], [`project_edge`] and [`project_face`] are blockMesh's projections,
//!   so a preview shows where blockMesh will put projected points.
//!
//! STEP files are read by the crate `step`, which turns them into triangles.
#![warn(missing_docs)]

mod index;
mod nearest;
mod obj;
mod projection;
mod snap;
mod stl;
mod surface;
mod surface_file;
mod tessellate;
mod tri_surface;

use glam::DVec3;
use serde::{Deserialize, Serialize};

pub use index::{FEATURE_ANGLE_DEG, NearestHit, RayHit, SurfaceIndex, nearest_on_triangle};
pub use nearest::SurfaceHit;
pub use obj::{ObjPart, obj_text, read_obj};
pub use projection::{
    nearest_on_surfaces, point_search_distance_squared, project_edge, project_face, project_point,
};
pub use snap::{SightRay, SnapKind, SurfaceSnap, snap_to_surfaces};
pub use stl::{binary_stl_bytes, read_stl};
pub use surface::{SpecProblem, Surface, SurfaceSpec};
pub use surface_file::{
    READABLE_EXTENSIONS, SurfaceFile, SurfaceFileError, SurfaceFormat, read_surface_bytes,
    readable_extension,
};
pub use tessellate::{FACETS_AROUND, axes_across};
pub use tri_surface::{PointMerger, TriSurface};

/// One named entry of the `geometry` dictionary.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct GeometryEntry {
    /// Name that `project` entries refer to.
    pub name: String,
    /// The shape.
    pub shape: GeometryShape,
}

/// A geometry shape. Coordinates are in metres, like the rest of the model.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum GeometryShape {
    /// Axis-aligned box (`type box`).
    Box {
        /// Minimum corner.
        min: DVec3,
        /// Maximum corner.
        max: DVec3,
    },
    /// Sphere (`type sphere`).
    Sphere {
        /// Centre.
        centre: DVec3,
        /// Radius.
        radius: f64,
    },
    /// Cylinder (`type cylinder`).
    Cylinder {
        /// Centre of one end.
        point1: DVec3,
        /// Centre of the other end.
        point2: DVec3,
        /// Radius.
        radius: f64,
    },
    /// Any other geometry, kept verbatim.
    External {
        /// The `type` word.
        type_name: String,
        /// The remaining `key value;` pairs, values as written (for example `"cone.obj"`).
        entries: Vec<(String, String)>,
        /// The sub-dictionaries, each with its own `key value;` pairs as written (a plane's
        /// `pointAndNormalDict { point (0 0 0); normal (0 0 1); }`). Written back after the
        /// pairs; OpenFOAM reads a dictionary by keyword, so the order does not matter.
        #[serde(default)]
        sub_dicts: Vec<(String, Vec<(String, String)>)>,
        /// Metres per dictionary unit the entry was authored in. The numbers in `entries` are
        /// not converted, so exporting with a different scale makes them wrong.
        authored_scale: f64,
    },
}

impl GeometryShape {
    /// True for shapes OpenFOAM evaluates without external files and gui4blockMesh understands.
    pub fn is_native(&self) -> bool {
        !matches!(self, GeometryShape::External { .. })
    }
}
