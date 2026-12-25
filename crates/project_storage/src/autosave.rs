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
    /// The steps the model was made with, as the comment lines a dictionary holds them in;
    /// empty without any (and in files from before there were steps).
    #[serde(default)]
    pub steps: String,
}

impl Versioned for AutosaveFile {
    const FORMAT_VERSION: u32 = 1;
}

impl AutosaveFile {
    /// True if the dictionary on disk (its fingerprint `current`, `None` if there is no
    /// file) is no longer the one this autosave started from, so restoring it would
    /// overwrite changes made outside the GUI.
    pub fn is_dict_changed_since(&self, current: Option<&str>) -> bool {
        self.base_fingerprint.as_deref() != current
    }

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
            steps: String::new(),
        }
    }
}
