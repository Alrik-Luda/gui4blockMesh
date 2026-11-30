//! What the app remembers between runs: user settings, recent projects and, per dictionary,
//! the view it was left in. Backed by the `project_storage` crate; without a home folder
//! nothing is remembered and everything else works as before.

use std::path::Path;

use diagnostics::{Report, ReportSource, Severity, count_text};

use super::resolved_path;
use project_storage::{
    DictStatus, EditingPreferences, KeymapSettings, ProjectId, ProjectOverrides, ProjectRecord,
    ProjectStore, RecentProject, RecentProjects, StoreError, StoreRoot, UserSettings, ViewState,
    ViewportPreferences, dict_status, fingerprint_file, now_unix_seconds,
};

/// The remembered state of one dictionary, found when it is opened.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct RestoredState {
    /// The view it was left in, if it may be restored.
    pub view: Option<ViewState>,
    /// Something worth telling the user (for example that the file changed in the meantime).
    pub report: Option<Report>,
}

/// User settings, recent projects and per-dictionary records.
#[derive(Debug)]
pub struct ProjectSession {
    store: Option<ProjectStore>,
    settings: UserSettings,
    recent: RecentProjects,
}

/// A store problem as a report: the program goes on without that file.
fn store_report(what: &str, error: &StoreError) -> Report {
    Report::new(
        Severity::Warning,
        ReportSource::Program,
        format!("{what}: {error}."),
    )
}

impl ProjectSession {
    /// A session that remembers nothing (no home folder, and in tests).
    pub fn without_storage() -> Self {
        Self {
            store: None,
            settings: UserSettings::default(),
            recent: RecentProjects::default(),
        }
    }

    /// Loads the settings and the recent list from `root`. A damaged or unreadable file is
    /// reported and replaced by defaults; it never stops the start.
    pub fn load(root: StoreRoot) -> (Self, Vec<Report>) {
        let store = ProjectStore::new(root);
        let mut reports = Vec::new();
        let settings = store.load_settings().unwrap_or_else(|error| {
            reports.push(store_report("The settings could not be loaded", &error));
            UserSettings::default()
        });
        let recent = store.load_recent().unwrap_or_else(|error| {
            reports.push(store_report(
                "The recent projects could not be loaded",
                &error,
            ));
            RecentProjects::default()
        });
        (
            Self {
                store: Some(store),
                settings,
                recent,
            },
            reports,
        )
    }

    /// The folder everything is remembered in, if any.
    pub fn store_folder(&self) -> Option<&Path> {
        self.store.as_ref().map(|s| s.root().folder())
    }

    /// The user settings.
    pub fn settings(&self) -> &UserSettings {
        &self.settings
    }

    /// Changes the viewport preferences and saves the settings.
    pub fn update_viewport_preferences(
        &mut self,
        change: impl FnOnce(&mut ViewportPreferences),
    ) -> Option<Report> {
        change(&mut self.settings.viewport);
        let store = self.store.as_ref()?;
        store
            .save_settings(&self.settings)
            .err()
            .map(|e| store_report("The settings could not be saved", &e))
    }

    /// Changes the editing preferences and saves the settings.
    pub fn update_editing_preferences(
        &mut self,
        change: impl FnOnce(&mut EditingPreferences),
    ) -> Option<Report> {
        change(&mut self.settings.editing);
        let store = self.store.as_ref()?;
        store
            .save_settings(&self.settings)
            .err()
            .map(|e| store_report("The settings could not be saved", &e))
    }

    /// Changes any of the user settings and saves them (the preferences window).
    pub fn update_settings(&mut self, change: impl FnOnce(&mut UserSettings)) -> Option<Report> {
        change(&mut self.settings);
        let store = self.store.as_ref()?;
        store
            .save_settings(&self.settings)
            .err()
            .map(|e| store_report("The settings could not be saved", &e))
    }

    /// The overrides the project of the dictionary at `dict_path` keeps in its sidecar;
    /// none without a sidecar. Kept even when the dictionary changed outside the GUI: they
    /// are choices about the project, not about the file's contents.
    pub fn overrides(&self, dict_path: &Path) -> ProjectOverrides {
        let Some(store) = &self.store else {
            return ProjectOverrides::default();
        };
        store
            .load_record(&ProjectId::for_path(&resolved_path(dict_path)))
            .ok()
            .flatten()
            .map(|record| record.overrides)
            .unwrap_or_default()
    }

    /// Saves `overrides` in the sidecar of the dictionary at `dict_path`, keeping the rest
    /// of the sidecar.
    pub fn save_overrides(&self, dict_path: &Path, overrides: &ProjectOverrides) -> Option<Report> {
        let store = self.store.as_ref()?;
        let path = resolved_path(dict_path);
        let id = ProjectId::for_path(&path);
        let mut record = store
            .load_record(&id)
            .ok()
            .flatten()
            .unwrap_or_else(|| ProjectRecord::new(path.display().to_string()));
        record.overrides = overrides.clone();
        store
            .save_record(&id, &record)
            .err()
            .map(|e| store_report("The project settings could not be saved", &e))
    }

    /// Changes the key bindings and saves the settings.
    pub fn update_keymap_settings(
        &mut self,
        change: impl FnOnce(&mut KeymapSettings),
    ) -> Option<Report> {
        change(&mut self.settings.keymap);
        let store = self.store.as_ref()?;
        store
            .save_settings(&self.settings)
            .err()
            .map(|e| store_report("The settings could not be saved", &e))
    }

    /// Recently opened dictionaries, newest first.
    pub fn recent(&self) -> &[RecentProject] {
        &self.recent.projects
    }

    /// Puts a dictionary at the top of the recent list and saves the list.
    pub fn note_opened(&mut self, dict_path: &Path) -> Option<Report> {
        let path = resolved_path(dict_path).display().to_string();
        self.recent.record_opened(&path, now_unix_seconds());
        self.save_recent()
    }

    /// Removes a dictionary from the recent list and saves the list.
    pub fn forget(&mut self, dict_path: &str) -> Option<Report> {
        self.recent.forget(dict_path);
        self.save_recent()
    }

    fn save_recent(&self) -> Option<Report> {
        let store = self.store.as_ref()?;
        store
            .save_recent(&self.recent)
            .err()
            .map(|e| store_report("The recent projects could not be saved", &e))
    }

    /// What was remembered about the dictionary at `dict_path`. The view is only restored if
    /// the file is still the one it was saved with.
    pub fn restore(&self, dict_path: &Path) -> RestoredState {
        let Some(store) = &self.store else {
            return RestoredState::default();
        };
        let id = ProjectId::for_path(dict_path);
        let record = match store.load_record(&id) {
            Ok(Some(record)) => record,
            Ok(None) => return RestoredState::default(),
            Err(error) => {
                return RestoredState {
                    view: None,
                    report: Some(store_report(
                        "The saved project state could not be read",
                        &error,
                    )),
                };
            }
        };
        let fingerprint = fingerprint_file(dict_path).ok().flatten();
        match dict_status(&record, fingerprint.as_deref()) {
            DictStatus::Unchanged | DictStatus::NoBaseline => RestoredState {
                view: Some(record.view),
                report: None,
            },
            DictStatus::ChangedOutside => RestoredState {
                view: None,
                report: Some(Report::new(
                    Severity::Note,
                    ReportSource::Program,
                    "The dictionary was changed outside gui4blockMesh since it was last opened \
                     here; its saved project state was not restored.",
                )),
            },
            DictStatus::Missing => RestoredState::default(),
        }
    }

    /// Remembers the view of the dictionary at `dict_path`, which had `fingerprint` when it
    /// was last read or written by gui4blockMesh.
    pub fn remember(
        &self,
        dict_path: &Path,
        fingerprint: Option<String>,
        view: ViewState,
    ) -> Option<Report> {
        let store = self.store.as_ref()?;
        let path = resolved_path(dict_path);
        let id = ProjectId::for_path(&path);
        let overrides = store
            .load_record(&id)
            .ok()
            .flatten()
            .map(|record| record.overrides)
            .unwrap_or_default();
        let mut record = ProjectRecord::new(path.display().to_string());
        record.baseline_fingerprint = fingerprint;
        record.view = view;
        record.overrides = overrides;
        store
            .save_record(&id, &record)
            .err()
            .map(|e| store_report("The project state could not be saved", &e))
    }
}

/// How long ago something happened, in words: "just now", "5 minutes ago", "yesterday".
pub fn describe_age(now_unix_seconds: u64, then_unix_seconds: u64) -> String {
    const MINUTE: u64 = 60;
    const HOUR: u64 = 60 * MINUTE;
    const DAY: u64 = 24 * HOUR;
    let age = now_unix_seconds.saturating_sub(then_unix_seconds);
    let ago = |n: u64, singular: &str, plural: &str| {
        format!("{} ago", count_text(n as usize, singular, plural))
    };
    match age {
        a if a < MINUTE => "just now".to_string(),
        a if a < HOUR => ago(a / MINUTE, "minute", "minutes"),
        a if a < DAY => ago(a / HOUR, "hour", "hours"),
        a if a < 2 * DAY => "yesterday".to_string(),
        a => ago(a / DAY, "day", "days"),
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use super::*;

    /// A fresh store and a dictionary file for one test.
    fn scratch(name: &str) -> (StoreRoot, PathBuf) {
        let folder = std::env::temp_dir()
            .join("gui4blockmesh_session_tests")
            .join(format!("{name}_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        std::fs::create_dir_all(folder.join("case/system")).unwrap();
        let dict = folder.join("case/system/blockMeshDict");
        std::fs::write(&dict, "vertices ();\n").unwrap();
        (StoreRoot::at(folder.join("store")), dict)
    }

    fn view(distance: f64) -> ViewState {
        ViewState {
            distance,
            ..ViewState::default()
        }
    }

    #[test]
    fn opened_dictionaries_are_remembered_newest_first_across_starts() {
        let (root, dict) = scratch("recent");
        let other = dict.with_file_name("other");
        std::fs::write(&other, "").unwrap();
        let (mut session, reports) = ProjectSession::load(root.clone());
        assert!(reports.is_empty(), "{reports:?}");
        assert!(session.note_opened(&dict).is_none());
        assert!(session.note_opened(&other).is_none());
        let (again, _) = ProjectSession::load(root);
        let paths: Vec<&str> = again
            .recent()
            .iter()
            .map(|p| p.dict_path.as_str())
            .collect();
        assert_eq!(paths.len(), 2);
        assert!(paths[0].ends_with("other"));
    }

    #[test]
    fn the_view_comes_back_only_while_the_file_is_unchanged() {
        let (root, dict) = scratch("view");
        let (session, _) = ProjectSession::load(root);
        let fingerprint = fingerprint_file(&dict).unwrap();
        assert!(session.remember(&dict, fingerprint, view(42.0)).is_none());
        assert_eq!(session.restore(&dict).view, Some(view(42.0)));

        std::fs::write(&dict, "vertices ((0 0 0));\n").unwrap();
        let restored = session.restore(&dict);
        assert_eq!(restored.view, None);
        assert!(restored.report.unwrap().message.contains("changed outside"));
    }

    #[test]
    fn a_changed_preference_is_kept_across_starts() {
        let (root, _) = scratch("preferences");
        let (mut session, _) = ProjectSession::load(root.clone());
        assert!(
            session
                .update_viewport_preferences(|p| p.has_controls_on_right = true)
                .is_none()
        );
        let (again, _) = ProjectSession::load(root);
        assert!(again.settings().viewport.has_controls_on_right);
    }

    #[test]
    fn project_overrides_survive_remembering_the_view() {
        let (root, dict) = scratch("overrides");
        let (session, _) = ProjectSession::load(root);
        let overrides = ProjectOverrides {
            default_block_cells: Some(4),
            ..ProjectOverrides::default()
        };
        assert!(session.save_overrides(&dict, &overrides).is_none());
        let fingerprint = fingerprint_file(&dict).unwrap();
        assert!(session.remember(&dict, fingerprint, view(7.0)).is_none());
        assert_eq!(session.overrides(&dict), overrides);
        assert_eq!(session.restore(&dict).view, Some(view(7.0)));
    }

    #[test]
    fn a_damaged_recent_list_is_reported_and_replaced() {
        let (root, _) = scratch("damaged");
        std::fs::create_dir_all(root.folder()).unwrap();
        std::fs::write(root.folder().join("recent.ron"), "not ron at all").unwrap();
        let (session, reports) = ProjectSession::load(root);
        assert!(session.recent().is_empty());
        assert_eq!(reports.len(), 1, "{reports:?}");
        assert!(reports[0].message.contains("recent projects"));
    }

    #[test]
    fn ages_read_naturally() {
        assert_eq!(describe_age(1000, 990), "just now");
        assert_eq!(describe_age(10_000, 10_000 - 60), "1 minute ago");
        assert_eq!(describe_age(100_000, 100_000 - 3 * 3600), "3 hours ago");
        assert_eq!(describe_age(1_000_000, 1_000_000 - 30 * 3600), "yesterday");
        assert_eq!(
            describe_age(10_000_000, 10_000_000 - 5 * 86_400),
            "5 days ago"
        );
    }
}
