//! Reading a surface file into a [`TriSurface`]: STL (ASCII and binary) and Wavefront OBJ,
//! chosen by the file's extension as OpenFOAM 14 chooses its reader.

use std::fmt;
use std::path::Path;

use crate::obj::read_obj;
use crate::stl::read_stl;
use crate::tri_surface::TriSurface;
use text_src::{Message, ReportId, report};

/// The format a surface file was read as.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SurfaceFormat {
    /// STL written as text (`solid ... facet ... endsolid`).
    StlAscii,
    /// STL written as binary records.
    StlBinary,
    /// Wavefront OBJ.
    Obj,
}

impl SurfaceFormat {
    /// Words for the user interface.
    pub fn label(self) -> &'static str {
        match self {
            SurfaceFormat::StlAscii => text_src::label(text_src::labels::geometry::ASCII_STL),
            SurfaceFormat::StlBinary => text_src::label(text_src::labels::geometry::BINARY_STL),
            SurfaceFormat::Obj => "OBJ",
        }
    }
}

/// A surface file that was read.
#[derive(Clone, Debug, PartialEq)]
pub struct SurfaceFile {
    /// The surface, in the file's own units.
    pub surface: TriSurface,
    /// How the file was written.
    pub format: SurfaceFormat,
    /// The names of the file's parts (STL solids, OBJ groups), in file order.
    pub region_names: Vec<String>,
    /// Things worth telling the user that did not stop the reading, for example something
    /// OpenFOAM 14 itself would not accept.
    pub notes: Vec<Message<ReportId>>,
}

/// Why a surface file could not be read.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SurfaceFileError {
    /// The file could not be opened or read; what the system said.
    Io(String),
    /// The file's extension names a format that is not read; the extension.
    UnsupportedFormat(String),
    /// The content is not what the format asks for.
    Malformed {
        /// The line of a text file, from 1; `None` for binary content.
        line: Option<usize>,
        /// What is wrong.
        message: Message<ReportId>,
    },
}

impl SurfaceFileError {
    /// What went wrong, as a message.
    pub fn message(&self) -> Message<ReportId> {
        match self {
            Self::Io(reason) => Message::new(report::common::AS_GIVEN).with("text", reason),
            Self::UnsupportedFormat(extension) if extension.is_empty() => {
                Message::new(report::geometry::NO_EXTENSION)
            }
            Self::UnsupportedFormat(extension) => {
                Message::new(report::geometry::FORMAT_NOT_READ).with("extension", extension)
            }
            Self::Malformed {
                line: Some(line),
                message,
            } => Message::new(report::geometry::AT_LINE)
                .with("line", line)
                .with_text("problem", message.clone()),
            Self::Malformed {
                line: None,
                message,
            } => message.clone(),
        }
    }
}

impl fmt::Display for SurfaceFileError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message().resolve())
    }
}

impl std::error::Error for SurfaceFileError {}

/// The extensions that are read, lower case: `stl` and `stlb` (STL in either encoding, told
/// apart by content), `obj`.
pub const READABLE_EXTENSIONS: [&str; 3] = ["stl", "stlb", "obj"];

/// Reads the surface file at `path`, by its extension (any letter case).
///
/// # Errors
/// [`SurfaceFileError`] if the file cannot be read, has another format or is malformed.
pub fn read_surface_file(path: &Path) -> Result<SurfaceFile, SurfaceFileError> {
    let extension = path
        .extension()
        .map(|e| e.to_string_lossy().to_ascii_lowercase())
        .unwrap_or_default();
    if !READABLE_EXTENSIONS.contains(&extension.as_str()) {
        return Err(SurfaceFileError::UnsupportedFormat(extension));
    }
    let bytes = std::fs::read(path).map_err(|e| SurfaceFileError::Io(e.to_string()))?;
    read_surface_bytes(&extension, &bytes)
}

/// Reads the content of a surface file whose extension is `extension` (lower case, without
/// the dot).
///
/// # Errors
/// [`SurfaceFileError`] if the extension names another format or the content is malformed.
pub fn read_surface_bytes(extension: &str, bytes: &[u8]) -> Result<SurfaceFile, SurfaceFileError> {
    match extension {
        "stl" | "stlb" => read_stl(bytes),
        "obj" => read_obj(bytes),
        other => Err(SurfaceFileError::UnsupportedFormat(other.to_string())),
    }
}

/// One number of a text surface file.
pub(crate) fn parse_coordinate(token: &str, line: usize) -> Result<f64, SurfaceFileError> {
    match token.parse::<f64>() {
        Ok(value) if value.is_finite() => Ok(value),
        _ => Err(SurfaceFileError::Malformed {
            line: Some(line),
            message: Message::new(report::geometry::NOT_A_COORDINATE).with("token", token),
        }),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_extension_picks_the_reader_whatever_its_case() {
        let folder = std::env::temp_dir()
            .join("geometry_surface_file_tests")
            .join(std::process::id().to_string());
        std::fs::create_dir_all(&folder).unwrap();
        let obj = folder.join("Tri.OBJ");
        std::fs::write(&obj, "v 0 0 0\nv 1 0 0\nv 0 1 0\nf 1 2 3\n").unwrap();
        let read = read_surface_file(&obj).unwrap();
        assert_eq!(read.format, SurfaceFormat::Obj);
        assert_eq!(read.surface.n_triangles(), 1);
        let _ = std::fs::remove_dir_all(&folder);
    }

    #[test]
    fn other_formats_and_missing_files_are_errors_that_say_why() {
        let vtk = read_surface_file(Path::new("/nowhere/curve.vtk")).unwrap_err();
        assert_eq!(vtk, SurfaceFileError::UnsupportedFormat("vtk".into()));
        assert!(vtk.to_string().contains("`.vtk` files are not read yet"));
        let missing = read_surface_file(Path::new("/nowhere/cone.obj")).unwrap_err();
        assert!(matches!(missing, SurfaceFileError::Io(_)));
        let bare = read_surface_file(Path::new("/nowhere/cone")).unwrap_err();
        assert!(bare.to_string().contains("without an extension"));
    }
}
