//! Where things live: the store root and per-project identifiers.

use std::ffi::OsString;
use std::path::{Path, PathBuf};

use crate::fingerprint::short_hash;

/// Name of the store folder inside the home directory.
const STORE_FOLDER_NAME: &str = ".gui4blockMesh";

/// The current user's home folder: `$HOME`, on Windows `%USERPROFILE%`; each platform
/// falls back to the other variable. `None` if neither is set.
pub fn user_home_folder() -> Option<PathBuf> {
    home_from(cfg!(windows), |name| std::env::var_os(name))
}

/// [`user_home_folder`] with the platform and the environment passed in. Windows asks for
/// `USERPROFILE` first, because shells such as Git Bash set `HOME` to other folders, and
/// the settings must not move with the way the program was started.
fn home_from(is_windows: bool, variable: impl Fn(&str) -> Option<OsString>) -> Option<PathBuf> {
    let order = if is_windows {
        ["USERPROFILE", "HOME"]
    } else {
        ["HOME", "USERPROFILE"]
    };
    order
        .into_iter()
        .find_map(|name| variable(name).filter(|value| !value.is_empty()))
        .map(PathBuf::from)
}

/// The folder that holds everything the store writes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StoreRoot(PathBuf);

impl StoreRoot {
    /// A root at exactly this folder (used by tests and for portable setups).
    pub fn at(folder: impl Into<PathBuf>) -> Self {
        Self(folder.into())
    }

    /// `<home>/.gui4blockMesh`.
    pub fn in_home(home: &Path) -> Self {
        Self(home.join(STORE_FOLDER_NAME))
    }

    /// The default root for the current user: `.gui4blockMesh` in [`user_home_folder`].
    /// `None` if the home folder cannot be found.
    pub fn for_current_user() -> Option<Self> {
        user_home_folder().map(|home| Self::in_home(&home))
    }

    /// The folder itself.
    pub fn folder(&self) -> &Path {
        &self.0
    }

    pub(crate) fn settings_file(&self) -> PathBuf {
        self.0.join("settings.ron")
    }

    pub(crate) fn recent_file(&self) -> PathBuf {
        self.0.join("recent.ron")
    }

    pub(crate) fn record_file(&self, id: &ProjectId) -> PathBuf {
        self.0.join("projects").join(&id.0).join("sidecar.ron")
    }

    pub(crate) fn autosave_file(&self, id: &ProjectId) -> PathBuf {
        self.0.join("autosaves").join(&id.0).join("guiDict.save")
    }
}

/// Identifies one project: a hash of the dictionary's absolute path, or of a name for a
/// project that has no file yet.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct ProjectId(String);

impl ProjectId {
    /// The id of the project whose dictionary is at `dict_path`. Symbolic links and relative
    /// segments are resolved when the file exists, so every way of naming it gives one id.
    pub fn for_path(dict_path: &Path) -> Self {
        let resolved = std::fs::canonicalize(dict_path).unwrap_or_else(|_| dict_path.to_path_buf());
        Self(format!("p-{}", short_hash(&resolved.to_string_lossy())))
    }

    /// The id of a project that has not been saved anywhere yet; `token` must stay the same
    /// for the life of that session (for example a random number chosen at start).
    pub fn untitled(token: &str) -> Self {
        Self(format!("u-{}", short_hash(token)))
    }

    /// The id as text (the folder name).
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn variables(name: &str) -> Option<OsString> {
        match name {
            "HOME" => Some("/home/u".into()),
            "USERPROFILE" => Some("profile".into()),
            _ => None,
        }
    }

    #[test]
    fn each_platform_prefers_its_own_home_variable() {
        assert_eq!(home_from(false, variables), Some("/home/u".into()));
        assert_eq!(home_from(true, variables), Some("profile".into()));
    }

    #[test]
    fn an_empty_variable_falls_back_to_the_other_one() {
        let only_home = |name: &str| match name {
            "HOME" => Some(OsString::from("/home/u")),
            _ => Some(OsString::new()),
        };
        assert_eq!(home_from(true, only_home), Some("/home/u".into()));
        assert_eq!(home_from(true, |_| None), None);
    }
}
