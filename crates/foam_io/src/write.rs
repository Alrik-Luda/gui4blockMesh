//! Writing a dictionary file without ever leaving a half-written one behind.

use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};

/// Appended to a file's name for the copy of the previous version.
pub const BACKUP_SUFFIX: &str = ".gui4blockMesh.bak";

/// Appended to a file's name while the new version is being written.
const TEMPORARY_SUFFIX: &str = ".gui4blockMesh.tmp";

/// What [`write_dictionary_file`] did.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WrittenDictionary {
    /// The file written.
    pub path: PathBuf,
    /// Where the previous version was copied to, if the file existed before.
    pub backup: Option<PathBuf>,
}

/// `path` with `suffix` appended to its file name.
fn with_suffix(path: &Path, suffix: &str) -> PathBuf {
    let mut name = path
        .file_name()
        .map(|n| n.to_os_string())
        .unwrap_or_default();
    name.push(suffix);
    path.with_file_name(name)
}

/// Writes `text` to `path` safely.
///
/// 1. The text goes to a temporary file next to `path` and is flushed to disk.
/// 2. If `path` exists, it is copied to `<name>.gui4blockMesh.bak` (replacing an older
///    backup), so the previous version can always be restored by hand.
/// 3. The temporary file is renamed over `path`, which replaces it in one step: a crash at
///    any moment leaves either the old file or the new one, never a mix.
///
/// # Errors
/// Any I/O error; the temporary file is removed again and `path` is left as it was.
pub fn write_dictionary_file(path: &Path, text: &str) -> io::Result<WrittenDictionary> {
    let temporary = with_suffix(path, TEMPORARY_SUFFIX);
    let result = (|| {
        let mut file = fs::File::create(&temporary)?;
        file.write_all(text.as_bytes())?;
        file.sync_all()?;
        drop(file);
        let backup = if path.exists() {
            let backup = with_suffix(path, BACKUP_SUFFIX);
            fs::copy(path, &backup)?;
            Some(backup)
        } else {
            None
        };
        fs::rename(&temporary, path)?;
        Ok(WrittenDictionary {
            path: path.to_path_buf(),
            backup,
        })
    })();
    if result.is_err() {
        let _ = fs::remove_file(&temporary);
    }
    result
}
