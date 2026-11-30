//! OpenFOAM case files: where a dictionary's case is, the files behind `#include`, where the
//! surface files of the `geometry` entries are, and writing a dictionary safely. No process is ever spawned.
//!
//! The polyMesh reader for reference layers is planned.
#![warn(missing_docs)]

mod case;
mod geometry_files;
mod includes;
mod write;

pub use case::{BLOCK_MESH_DICT_NAME, case_folder_of, find_block_mesh_dicts};
pub use geometry_files::{
    GEOMETRY_FOLDER_NAME, GeometryFileLocation, TRI_SURFACE_FOLDER_NAME, find_geometry_file,
    geometry_folder_of,
};
pub use includes::CaseIncludes;
pub use write::{BACKUP_SUFFIX, WrittenDictionary, write_dictionary_file};
