//! Safe reading and writing of the store's RON files.

use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};

use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};

use crate::StoreError;
use text_src::{Message, ReportId, report};

/// Implemented by every stored file type.
pub(crate) trait Versioned {
    /// The newest format this build reads and the one it writes.
    const FORMAT_VERSION: u32;
}

/// Reads only the `format_version` field of a file, ignoring everything else.
#[derive(Deserialize)]
struct VersionProbe {
    format_version: u32,
}

fn io_error(path: &Path, error: &std::io::Error) -> StoreError {
    StoreError::Io {
        path: path.to_path_buf(),
        message: error.to_string(),
    }
}

/// Moves a damaged file next to itself as `<name>.corrupt` and builds the error.
pub(crate) fn set_aside(path: &Path, message: Message<ReportId>) -> StoreError {
    let mut target: PathBuf = path.to_path_buf();
    let mut name = target
        .file_name()
        .map(|n| n.to_os_string())
        .unwrap_or_default();
    name.push(".corrupt");
    target.set_file_name(name);
    let moved_to = fs::rename(path, &target).ok().map(|()| target);
    StoreError::Corrupt {
        path: path.to_path_buf(),
        message,
        moved_to,
    }
}

/// Reads and checks a file. `Ok(None)` if it does not exist.
///
/// A damaged file is moved aside ([`StoreError::Corrupt`]); a file from a newer version is
/// left alone ([`StoreError::UnsupportedVersion`]).
pub(crate) fn read_ron<T: DeserializeOwned + Versioned>(
    path: &Path,
) -> Result<Option<T>, StoreError> {
    let text = match fs::read_to_string(path) {
        Ok(text) => text,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(e) if e.kind() == std::io::ErrorKind::InvalidData => {
            return Err(set_aside(
                path,
                Message::new(report::program::NOT_VALID_TEXT),
            ));
        }
        Err(e) => return Err(io_error(path, &e)),
    };
    let probe: VersionProbe = ron::from_str(&text)
        .map_err(|e| set_aside(path, Message::new(report::common::AS_GIVEN).with("text", e)))?;
    if probe.format_version > T::FORMAT_VERSION {
        return Err(StoreError::UnsupportedVersion {
            path: path.to_path_buf(),
            found: probe.format_version,
            supported: T::FORMAT_VERSION,
        });
    }
    ron::from_str(&text)
        .map(Some)
        .map_err(|e| set_aside(path, Message::new(report::common::AS_GIVEN).with("text", e)))
}

/// Writes a file atomically: the new content goes to a temporary file in the same folder,
/// which then replaces the old one, so a crash never leaves half a file.
pub(crate) fn write_ron_atomic<T: Serialize>(
    path: &Path,
    value: &T,
    is_pretty: bool,
) -> Result<(), StoreError> {
    let text = if is_pretty {
        ron::ser::to_string_pretty(value, ron::ser::PrettyConfig::default())
    } else {
        ron::ser::to_string(value)
    }
    .map_err(|e| StoreError::Io {
        path: path.to_path_buf(),
        message: e.to_string(),
    })?;
    if let Some(folder) = path.parent() {
        fs::create_dir_all(folder).map_err(|e| io_error(folder, &e))?;
    }
    let mut temporary = path.to_path_buf();
    let mut name = temporary
        .file_name()
        .map(|n| n.to_os_string())
        .unwrap_or_default();
    name.push(".tmp");
    temporary.set_file_name(name);
    let mut file = fs::File::create(&temporary).map_err(|e| io_error(&temporary, &e))?;
    file.write_all(text.as_bytes())
        .and_then(|()| file.sync_all())
        .map_err(|e| io_error(&temporary, &e))?;
    drop(file);
    fs::rename(&temporary, path).map_err(|e| io_error(path, &e))
}

/// Deletes a file; a file that is already gone is fine.
pub(crate) fn remove_file(path: &Path) -> Result<(), StoreError> {
    match fs::remove_file(path) {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(io_error(path, &e)),
    }
}
