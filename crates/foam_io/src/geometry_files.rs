//! Where a case keeps the surface files its `geometry` entries name.
//!
//! OpenFOAM 14 (`searchableSurface::geometryDir`) reads them from `constant/geometry` if
//! that folder exists, else from `constant/triSurface` (the location before OpenFOAM 9) if
//! that one exists. It never looks in both: with a `constant/geometry` folder present, a
//! file that sits only in `constant/triSurface` is not found.

use std::path::{Path, PathBuf};

/// Name of the folder that holds a case's constant files.
const CONSTANT_FOLDER_NAME: &str = "constant";
/// Name of the geometry folder of OpenFOAM 14, inside `constant`.
pub const GEOMETRY_FOLDER_NAME: &str = "geometry";
/// Name of the older geometry folder OpenFOAM 14 still falls back to, inside `constant`.
pub const TRI_SURFACE_FOLDER_NAME: &str = "triSurface";

/// The folder OpenFOAM 14 reads a case's surface files from: `constant/geometry` if it is a
/// folder, else `constant/triSurface` if that is one, else `constant/geometry` (which then
/// does not exist).
pub fn geometry_folder_of(case_folder: &Path) -> PathBuf {
    let constant = case_folder.join(CONSTANT_FOLDER_NAME);
    let current = constant.join(GEOMETRY_FOLDER_NAME);
    let older = constant.join(TRI_SURFACE_FOLDER_NAME);
    if !current.is_dir() && older.is_dir() {
        older
    } else {
        current
    }
}

/// Where the file a `geometry` entry names was looked for and found.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum GeometryFileLocation {
    /// Where OpenFOAM 14 finds it too.
    Found(PathBuf),
    /// Only in the folder OpenFOAM 14 does not look in for this case: `found` exists, but
    /// blockMesh will look for `expected` and fail.
    FoundElsewhere {
        /// The file that exists.
        found: PathBuf,
        /// The file OpenFOAM 14 looks for.
        expected: PathBuf,
    },
    /// Nowhere; the file OpenFOAM 14 looks for.
    Missing(PathBuf),
}

/// Looks for the surface file `file_name` of the case at `case_folder`.
///
/// A relative name is taken inside the case's geometry folder ([`geometry_folder_of`]); an
/// absolute name, or one starting with `$FOAM_CASE`, is taken as it is. A relative name that
/// is not there but in the other of the two folders is reported as found elsewhere.
pub fn find_geometry_file(case_folder: &Path, file_name: &str) -> GeometryFileLocation {
    let in_case = ["$FOAM_CASE", "${FOAM_CASE}"]
        .iter()
        .find_map(|variable| file_name.strip_prefix(variable))
        .map(|rest| case_folder.join(rest.trim_start_matches(['/', '\\'])));
    let named = in_case.unwrap_or_else(|| PathBuf::from(file_name));
    if named.is_absolute() {
        return if named.is_file() {
            GeometryFileLocation::Found(named)
        } else {
            GeometryFileLocation::Missing(named)
        };
    }
    let expected = geometry_folder_of(case_folder).join(&named);
    if expected.is_file() {
        return GeometryFileLocation::Found(expected);
    }
    let constant = case_folder.join(CONSTANT_FOLDER_NAME);
    let elsewhere = [GEOMETRY_FOLDER_NAME, TRI_SURFACE_FOLDER_NAME]
        .iter()
        .map(|folder| constant.join(folder).join(&named))
        .find(|path| *path != expected && path.is_file());
    match elsewhere {
        Some(found) => GeometryFileLocation::FoundElsewhere { found, expected },
        None => GeometryFileLocation::Missing(expected),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// An empty case folder for one test.
    fn scratch_case(name: &str) -> PathBuf {
        let case = std::env::temp_dir()
            .join("foam_io_geometry_tests")
            .join(format!("{}_{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&case);
        std::fs::create_dir_all(case.join("constant")).unwrap();
        case
    }

    fn put(case: &Path, file: &str) -> PathBuf {
        let path = case.join(file);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, "").unwrap();
        path
    }

    #[test]
    fn the_geometry_folder_wins_and_tri_surface_is_the_fallback() {
        let case = scratch_case("folders");
        assert_eq!(geometry_folder_of(&case), case.join("constant/geometry"));
        let older = put(&case, "constant/triSurface/wing.stl");
        assert_eq!(geometry_folder_of(&case), case.join("constant/triSurface"));
        assert_eq!(
            find_geometry_file(&case, "wing.stl"),
            GeometryFileLocation::Found(older.clone())
        );
        let current = put(&case, "constant/geometry/cone.obj");
        assert_eq!(geometry_folder_of(&case), case.join("constant/geometry"));
        assert_eq!(
            find_geometry_file(&case, "cone.obj"),
            GeometryFileLocation::Found(current)
        );
        assert_eq!(
            find_geometry_file(&case, "wing.stl"),
            GeometryFileLocation::FoundElsewhere {
                found: older,
                expected: case.join("constant/geometry/wing.stl")
            },
            "with constant/geometry present OpenFOAM 14 no longer looks in triSurface"
        );
        let _ = std::fs::remove_dir_all(&case);
    }

    #[test]
    fn a_missing_file_names_where_openfoam_looks_for_it() {
        let case = scratch_case("missing");
        assert_eq!(
            find_geometry_file(&case, "gone.stl"),
            GeometryFileLocation::Missing(case.join("constant/geometry/gone.stl"))
        );
        let _ = std::fs::remove_dir_all(&case);
    }

    #[test]
    fn absolute_names_and_the_case_variable_are_taken_as_they_are() {
        let case = scratch_case("absolute");
        let file = put(&case, "surfaces/part.stl");
        assert_eq!(
            find_geometry_file(&case, &file.to_string_lossy()),
            GeometryFileLocation::Found(file.clone())
        );
        assert_eq!(
            find_geometry_file(&case, "$FOAM_CASE/surfaces/part.stl"),
            GeometryFileLocation::Found(file.clone())
        );
        assert_eq!(
            find_geometry_file(&case, "${FOAM_CASE}/surfaces/none.stl"),
            GeometryFileLocation::Missing(case.join("surfaces/none.stl"))
        );
        let _ = std::fs::remove_dir_all(&case);
    }
}
