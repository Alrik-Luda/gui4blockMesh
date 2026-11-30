//! The crash-recovery copy of a project's model.

use mesh_model::BlockMeshModel;
use serde::{Deserialize, Serialize};

use crate::io::Versioned;

/// The content of `guiDict.save`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct AutosaveFile {
    /// File format version.
    pub format_version: u32,
    /// The dictionary path of the project, if it has one.
    pub dict_path: Option<String>,
    /// Fingerprint of the dictionary the work started from (the sidecar's baseline).
    pub base_fingerprint: Option<String>,
    /// When it was written, in seconds since 1970.
    pub saved_unix_seconds: u64,
    /// The whole model, including change flags, so unexported work comes back as unexported.
    pub model: BlockMeshModel,
}

impl Versioned for AutosaveFile {
    const FORMAT_VERSION: u32 = 1;
}

impl AutosaveFile {
    /// Bundles a model for saving.
    pub fn new(
        model: BlockMeshModel,
        dict_path: Option<String>,
        base_fingerprint: Option<String>,
        saved_unix_seconds: u64,
    ) -> Self {
        Self {
            format_version: Self::FORMAT_VERSION,
            dict_path,
            base_fingerprint,
            saved_unix_seconds,
            model,
        }
    }
}

/// What to tell the user at startup about a leftover autosave.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RecoveryOffer {
    /// There is no autosave.
    Nothing,
    /// An autosave exists: offer to restore it.
    Available {
        /// When it was written.
        saved_unix_seconds: u64,
        /// True if the dictionary on disk is no longer the one the autosave started from,
        /// so restoring would overwrite changes made outside the GUI.
        dict_changed_since: bool,
    },
}
