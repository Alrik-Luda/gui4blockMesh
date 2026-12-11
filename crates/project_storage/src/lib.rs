//! Everything gui4blockMesh keeps on disk besides the dictionary itself.
//!
//! All files live under one folder (by default `~/.gui4blockMesh`, see [`StoreRoot`]):
//!
//! ```text
//! settings.ron                      per-user settings
//! recent.ron                        recently opened projects
//! projects/<project-id>/sidecar.ron the sidecar of one project (saved GUI project)
//! autosaves/<project-id>/guiDict.save  the crash-recovery copy of one project's model
//! ```
//!
//! The dictionary on disk is only written when the user exports. The sidecar holds what the
//! dictionary cannot (working model with unexported edits, undo history, view, export choices)
//! and the fingerprint of the dictionary it belongs to; a dictionary changed outside the GUI
//! invalidates it. The autosave holds the whole model including its change flags, so
//! unexported work survives a crash; it is deleted after the user's export. Every file is versioned, written atomically, and a damaged file is moved aside
//! instead of blocking startup.
#![warn(missing_docs)]

mod autosave;
mod error;
mod fingerprint;
mod io;
mod paths;
mod preferences;
mod records;
mod store;

pub use autosave::{AutosaveFile, RecoveryOffer};
pub use error::StoreError;
pub use fingerprint::{fingerprint_bytes, fingerprint_file};
pub use paths::{ProjectId, StoreRoot, user_home_folder};
pub use preferences::{
    AppearancePreferences, DEFAULT_BLOCK_CELLS, DEFAULT_SIGNIFICANT_DIGITS, DialectSetting,
    GIZMO_SCALE_RANGE, INTERFACE_SCALE_RANGE, ProjectOverrides, ThemeSetting, UnitPreferences,
    UnitSetting,
};
pub use records::{
    CustomKeySetting, DEFAULT_HISTORY_LIMIT, DictStatus, DisplayState, EditingPreferences,
    KeymapPresetSetting, KeymapSettings, NavigationPresetSetting, OrbitModeSetting,
    OrientationGizmoSetting, ProjectRecord, RecentProject, RecentProjects, RelationConflictSetting,
    UpAxisSetting, UserSettings, ViewState, ViewportPreferences, dict_status,
};
pub use store::{ProjectStore, now_unix_seconds};
