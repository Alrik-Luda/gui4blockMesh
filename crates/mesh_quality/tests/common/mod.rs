//! What the comparison with OpenFOAM and the tests both need.

use std::path::Path;
use std::sync::Arc;

use dialects::openfoam14::surface_spec;
use foam_io::{GeometryFileLocation, find_geometry_file};
use geometry::{Surface, SurfaceSpec, read_surface_bytes, readable_extension};
use mesh_model::BlockMeshModel;
use mesh_quality::Surfaces;

/// The surfaces of the entries of `model`, their files found in `case`.
pub fn surfaces_of(model: &BlockMeshModel, case: &Path) -> Surfaces {
    let mut surfaces = Surfaces::new();
    for entry in &model.settings().geometry {
        let surface = match surface_spec(entry) {
            Ok(SurfaceSpec::Shape(surface)) => surface,
            Ok(SurfaceSpec::File {
                file_name,
                metres_per_file_unit,
            }) => {
                let (GeometryFileLocation::Found(path)
                | GeometryFileLocation::FoundElsewhere { found: path, .. }) =
                    find_geometry_file(case, &file_name)
                else {
                    continue;
                };
                let read = readable_extension(&path)
                    .ok()
                    .zip(std::fs::read(&path).ok())
                    .and_then(|(kind, bytes)| read_surface_bytes(&kind, &bytes).ok());
                let Some(file) = read else {
                    continue;
                };
                Surface::from_triangles(file.surface.scaled(metres_per_file_unit))
            }
            Err(_) => continue,
        };
        surfaces.insert(entry.name.clone(), Arc::new(surface));
    }
    surfaces
}
