//! Errors of the store.

use std::fmt;
use std::path::PathBuf;

/// What can go wrong when reading or writing the store.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum StoreError {
    /// A file or folder could not be read or written.
    Io {
        /// The file or folder.
        path: PathBuf,
        /// The operating system's message.
        message: String,
    },
    /// A file could not be understood. It was moved aside so the next start is clean.
    Corrupt {
        /// The damaged file's original location.
        path: PathBuf,
        /// What is wrong with it.
        message: String,
        /// Where it was moved to, if that worked.
        moved_to: Option<PathBuf>,
    },
    /// The file was written by a newer version of gui4blockMesh. It is left untouched.
    UnsupportedVersion {
        /// The file.
        path: PathBuf,
        /// The version found in the file.
        found: u32,
        /// The newest version this build understands.
        supported: u32,
    },
}

impl fmt::Display for StoreError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io { path, message } => write!(f, "{}: {message}", path.display()),
            Self::Corrupt {
                path,
                message,
                moved_to,
            } => {
                write!(f, "{} is damaged ({message})", path.display())?;
                if let Some(to) = moved_to {
                    write!(f, " and was moved to {}", to.display())?;
                }
                Ok(())
            }
            Self::UnsupportedVersion {
                path,
                found,
                supported,
            } => write!(
                f,
                "{} was written by a newer version (format {found}, this build reads up to {supported})",
                path.display()
            ),
        }
    }
}

impl std::error::Error for StoreError {}
