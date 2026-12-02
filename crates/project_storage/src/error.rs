//! Errors of the store.

use std::fmt;
use std::path::PathBuf;
use text_src::{Message, ReportId, report};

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
        message: Message<ReportId>,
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

impl StoreError {
    /// What went wrong, as a message.
    pub fn message(&self) -> Message<ReportId> {
        match self {
            Self::Io { path, message } => Message::new(report::program::STORE_IO)
                .with("path", path.display())
                .with("reason", message),
            Self::Corrupt {
                path,
                message,
                moved_to: None,
            } => Message::new(report::program::STORE_DAMAGED)
                .with("path", path.display())
                .with_text("reason", message.clone()),
            Self::Corrupt {
                path,
                message,
                moved_to: Some(to),
            } => Message::new(report::program::STORE_DAMAGED_MOVED)
                .with("path", path.display())
                .with_text("reason", message.clone())
                .with("moved_to", to.display()),
            Self::UnsupportedVersion {
                path,
                found,
                supported,
            } => Message::new(report::program::STORE_NEWER_VERSION)
                .with("path", path.display())
                .with("found", found)
                .with("supported", supported),
        }
    }
}

impl fmt::Display for StoreError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message().resolve())
    }
}

impl std::error::Error for StoreError {}
