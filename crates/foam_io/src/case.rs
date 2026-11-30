//! Where a dictionary sits in an OpenFOAM case.

use std::path::{Path, PathBuf};

/// Name of the folder that holds a case's dictionaries.
const SYSTEM_FOLDER_NAME: &str = "system";

/// The case folder a dictionary belongs to.
///
/// `<case>/system/blockMeshDict` and the region form `<case>/system/<region>/blockMeshDict`
/// both give `<case>`. A dictionary outside a `system` folder (for example one saved on its
/// own) counts as its own case: its folder is returned.
pub fn case_folder_of(dict_path: &Path) -> PathBuf {
    let dict_folder = dict_path.parent().unwrap_or(Path::new("."));
    let is_system = |folder: &Path| folder.file_name().is_some_and(|n| n == SYSTEM_FOLDER_NAME);
    if is_system(dict_folder) {
        return dict_folder.parent().unwrap_or(dict_folder).to_path_buf();
    }
    if let Some(parent) = dict_folder.parent().filter(|p| is_system(p)) {
        return parent.parent().unwrap_or(parent).to_path_buf();
    }
    dict_folder.to_path_buf()
}

/// Name of a blockMesh dictionary file.
pub const BLOCK_MESH_DICT_NAME: &str = "blockMeshDict";

/// The blockMesh dictionaries of a case, in the order a user would expect them:
/// `system/blockMeshDict`, then `system/<region>/blockMeshDict` by region name, then the
/// older location `constant/polyMesh/blockMeshDict`. Only files that exist are listed.
pub fn find_block_mesh_dicts(case_folder: &Path) -> Vec<PathBuf> {
    let system = case_folder.join(SYSTEM_FOLDER_NAME);
    let mut found = Vec::new();
    let main = system.join(BLOCK_MESH_DICT_NAME);
    if main.is_file() {
        found.push(main);
    }
    let mut regions: Vec<PathBuf> = std::fs::read_dir(&system)
        .into_iter()
        .flatten()
        .flatten()
        .map(|entry| entry.path().join(BLOCK_MESH_DICT_NAME))
        .filter(|path| path.is_file())
        .collect();
    regions.sort();
    found.extend(regions);
    let legacy = case_folder
        .join("constant")
        .join("polyMesh")
        .join(BLOCK_MESH_DICT_NAME);
    if legacy.is_file() {
        found.push(legacy);
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_case_lists_its_main_region_and_legacy_dictionaries() {
        let case = std::env::temp_dir()
            .join("foam_io_case_tests")
            .join(std::process::id().to_string());
        let _ = std::fs::remove_dir_all(&case);
        for folder in ["system/solid", "system/fluid", "constant/polyMesh"] {
            std::fs::create_dir_all(case.join(folder)).unwrap();
        }
        for file in [
            "system/blockMeshDict",
            "system/solid/blockMeshDict",
            "system/fluid/blockMeshDict",
            "constant/polyMesh/blockMeshDict",
            "system/controlDict",
        ] {
            std::fs::write(case.join(file), "").unwrap();
        }
        // Compared as paths, so that either separator counts.
        let found: Vec<PathBuf> = find_block_mesh_dicts(&case)
            .iter()
            .map(|p| p.strip_prefix(&case).unwrap().to_path_buf())
            .collect();
        assert_eq!(
            found,
            [
                "system/blockMeshDict",
                "system/fluid/blockMeshDict",
                "system/solid/blockMeshDict",
                "constant/polyMesh/blockMeshDict"
            ]
            .map(PathBuf::from)
        );
        assert!(find_block_mesh_dicts(&case.join("nowhere")).is_empty());
    }

    #[test]
    fn system_and_region_dictionaries_belong_to_the_case_above_system() {
        assert_eq!(
            case_folder_of(Path::new("/cases/pitzDaily/system/blockMeshDict")),
            Path::new("/cases/pitzDaily")
        );
        assert_eq!(
            case_folder_of(Path::new("/cases/hotBoxes/system/fluid/blockMeshDict")),
            Path::new("/cases/hotBoxes")
        );
    }

    #[test]
    fn a_dictionary_outside_a_case_is_its_own_case() {
        assert_eq!(
            case_folder_of(Path::new("/downloads/blockMeshDict")),
            Path::new("/downloads")
        );
    }
}
