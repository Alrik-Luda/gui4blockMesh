//! The store: every read and write the application needs.

use std::time::{SystemTime, UNIX_EPOCH};

use crate::StoreError;
use crate::autosave::{AutosaveFile, RecoveryOffer};
use crate::io::{read_ron, remove_file, write_ron_atomic};
use crate::paths::{ProjectId, StoreRoot};
use crate::records::{ProjectRecord, RecentProjects, UserSettings};

/// Seconds since 1970 now.
pub fn now_unix_seconds() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

/// Reads and writes the files under one [`StoreRoot`].
#[derive(Clone, Debug)]
pub struct ProjectStore {
    root: StoreRoot,
}

impl ProjectStore {
    /// A store at `root`. Nothing is created until something is written.
    pub fn new(root: StoreRoot) -> Self {
        Self { root }
    }

    /// The root folder.
    pub fn root(&self) -> &StoreRoot {
        &self.root
    }

    /// Per-user settings; defaults if none were saved yet.
    ///
    /// # Errors
    /// See [`StoreError`]; callers should fall back to `UserSettings::default()`.
    pub fn load_settings(&self) -> Result<UserSettings, StoreError> {
        Ok(read_ron(&self.root.settings_file())?.unwrap_or_default())
    }

    /// Saves per-user settings.
    ///
    /// # Errors
    /// [`StoreError::Io`] if the file cannot be written.
    pub fn save_settings(&self, settings: &UserSettings) -> Result<(), StoreError> {
        write_ron_atomic(&self.root.settings_file(), settings, true)
    }

    /// The recent-projects list; empty if none was saved yet.
    ///
    /// # Errors
    /// See [`StoreError`]; callers should fall back to an empty list.
    pub fn load_recent(&self) -> Result<RecentProjects, StoreError> {
        Ok(read_ron(&self.root.recent_file())?.unwrap_or_default())
    }

    /// Saves the recent-projects list.
    ///
    /// # Errors
    /// [`StoreError::Io`] if the file cannot be written.
    pub fn save_recent(&self, recent: &RecentProjects) -> Result<(), StoreError> {
        write_ron_atomic(&self.root.recent_file(), recent, true)
    }

    /// The sidecar of a project; `None` if the project has none yet.
    ///
    /// # Errors
    /// See [`StoreError`]; callers should start from `ProjectRecord::new`.
    pub fn load_record(&self, id: &ProjectId) -> Result<Option<ProjectRecord>, StoreError> {
        read_ron(&self.root.record_file(id))
    }

    /// Saves the sidecar of a project.
    ///
    /// # Errors
    /// [`StoreError::Io`] if the file cannot be written.
    pub fn save_record(&self, id: &ProjectId, record: &ProjectRecord) -> Result<(), StoreError> {
        write_ron_atomic(&self.root.record_file(id), record, true)
    }

    /// Writes the autosave of a project, replacing the previous one atomically.
    ///
    /// # Errors
    /// [`StoreError::Io`] if the file cannot be written.
    pub fn write_autosave(
        &self,
        id: &ProjectId,
        autosave: &AutosaveFile,
    ) -> Result<(), StoreError> {
        write_ron_atomic(&self.root.autosave_file(id), autosave, false)
    }

    /// Reads the autosave of a project; `None` if there is none.
    ///
    /// # Errors
    /// See [`StoreError`]; a damaged autosave is moved aside.
    pub fn read_autosave(&self, id: &ProjectId) -> Result<Option<AutosaveFile>, StoreError> {
        read_ron(&self.root.autosave_file(id))
    }

    /// Deletes the autosave (after a successful export or a clean exit).
    ///
    /// # Errors
    /// [`StoreError::Io`] if the file exists but cannot be deleted.
    pub fn discard_autosave(&self, id: &ProjectId) -> Result<(), StoreError> {
        remove_file(&self.root.autosave_file(id))
    }

    /// Looks for a leftover autosave when a project opens.
    ///
    /// `current_fingerprint` is the fingerprint of the dictionary on disk now (`None` if the
    /// project has no file). It is compared with the one the autosave started from.
    ///
    /// # Errors
    /// See [`StoreError`]; on `Corrupt` the broken autosave is already moved aside, so the
    /// caller can simply carry on without recovery.
    pub fn check_recovery(
        &self,
        id: &ProjectId,
        current_fingerprint: Option<&str>,
    ) -> Result<RecoveryOffer, StoreError> {
        Ok(match self.read_autosave(id)? {
            None => RecoveryOffer::Nothing,
            Some(autosave) => RecoveryOffer::Available {
                saved_unix_seconds: autosave.saved_unix_seconds,
                dict_changed_since: autosave.base_fingerprint.as_deref() != current_fingerprint,
            },
        })
    }
}
