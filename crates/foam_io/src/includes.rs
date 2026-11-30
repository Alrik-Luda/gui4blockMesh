//! `#include` resolution from the files of an OpenFOAM case.

use std::path::{Path, PathBuf};

use foam_dict::{IncludeError, IncludeResolver};

/// Reads included files from disk, the way OpenFOAM looks them up for a dictionary.
///
/// A relative name is taken relative to the folder of the dictionary being read. A name may
/// start with `<case>`, `<system>` or `<constant>`, or contain environment variables such as
/// `$FOAM_CASE` or `${FOAM_TUTORIALS}`; `$FOAM_CASE` is the case folder.
///
/// Nested includes are looked up relative to the top dictionary's folder too; OpenFOAM uses
/// the including file's folder, which only differs when included files include further files
/// from another folder.
#[derive(Clone, Debug)]
pub struct CaseIncludes {
    dict_folder: PathBuf,
    case_folder: PathBuf,
}

impl CaseIncludes {
    /// A resolver for the dictionary at `dict_path` inside the case at `case_folder`.
    pub fn new(dict_path: &Path, case_folder: &Path) -> Self {
        Self {
            dict_folder: dict_path.parent().unwrap_or(Path::new(".")).to_path_buf(),
            case_folder: case_folder.to_path_buf(),
        }
    }

    /// The value of an environment variable as seen by the include, `$FOAM_CASE` included.
    fn variable(&self, name: &str) -> Option<String> {
        if name == "FOAM_CASE" {
            return Some(self.case_folder.to_string_lossy().into_owned());
        }
        std::env::var(name).ok()
    }

    /// Expands `$NAME` and `${NAME}` from the environment; unknown variables stay as written.
    fn expand_variables(&self, name: &str) -> String {
        let mut out = String::new();
        let mut rest = name;
        while let Some(start) = rest.find('$') {
            out.push_str(&rest[..start]);
            let after = &rest[start + 1..];
            let (variable, length) = if let Some(braced) = after.strip_prefix('{') {
                match braced.find('}') {
                    Some(end) => (&braced[..end], end + 2),
                    None => (braced, braced.len() + 1),
                }
            } else {
                let end = after
                    .find(|c: char| !(c.is_ascii_alphanumeric() || c == '_'))
                    .unwrap_or(after.len());
                (&after[..end], end)
            };
            match self.variable(variable) {
                Some(value) if !variable.is_empty() => out.push_str(&value),
                _ => out.push_str(&rest[start..start + 1 + length]),
            }
            rest = &rest[start + 1 + length..];
        }
        out.push_str(rest);
        out
    }

    /// The file a name in an `#include` refers to.
    pub fn path_of(&self, name: &str) -> PathBuf {
        let expanded = self.expand_variables(name);
        for (tag, folder) in [
            ("<case>", self.case_folder.clone()),
            ("<system>", self.case_folder.join("system")),
            ("<constant>", self.case_folder.join("constant")),
        ] {
            if let Some(rest) = expanded.strip_prefix(tag) {
                return folder.join(rest.trim_start_matches('/'));
            }
        }
        let path = PathBuf::from(&expanded);
        if path.is_absolute() {
            path
        } else {
            self.dict_folder.join(path)
        }
    }
}

impl IncludeResolver for CaseIncludes {
    fn read_include(&self, name: &str) -> Result<String, IncludeError> {
        let path = self.path_of(name);
        let text = std::fs::read_to_string(&path).map_err(|e| {
            if e.kind() == std::io::ErrorKind::NotFound {
                IncludeError::NotFound
            } else {
                IncludeError::Other(format!("{}: {e}", path.display()))
            }
        })?;
        // As for the dictionary itself: Windows line endings become LF.
        Ok(text.replace("\r\n", "\n"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn resolver() -> CaseIncludes {
        CaseIncludes::new(
            Path::new("/cases/pipe/system/blockMeshDict"),
            Path::new("/cases/pipe"),
        )
    }

    #[test]
    fn relative_names_are_found_next_to_the_dictionary() {
        assert_eq!(
            resolver().path_of("params"),
            PathBuf::from("/cases/pipe/system/params")
        );
    }

    #[test]
    fn case_tags_and_foam_case_point_into_the_case() {
        let r = resolver();
        assert_eq!(
            r.path_of("<constant>/geometry/a.obj"),
            PathBuf::from("/cases/pipe/constant/geometry/a.obj")
        );
        assert_eq!(
            r.path_of("$FOAM_CASE/system/params"),
            PathBuf::from("/cases/pipe/system/params")
        );
        assert_eq!(r.path_of("${FOAM_CASE}/x"), PathBuf::from("/cases/pipe/x"));
    }

    #[test]
    fn unknown_variables_are_left_as_written() {
        let path = resolver().path_of("$GUI4BLOCKMESH_SURELY_UNSET/x");
        assert!(path.ends_with("$GUI4BLOCKMESH_SURELY_UNSET/x"));
    }

    #[test]
    fn files_are_read_from_disk() {
        let folder = std::env::temp_dir().join(format!("foam_io_includes_{}", std::process::id()));
        std::fs::create_dir_all(folder.join("system")).unwrap();
        std::fs::write(folder.join("system").join("params"), "n 4;").unwrap();
        let r = CaseIncludes::new(&folder.join("system").join("blockMeshDict"), &folder);
        assert_eq!(r.read_include("params").unwrap(), "n 4;");
        assert_eq!(r.read_include("missing"), Err(IncludeError::NotFound));
        std::fs::write(folder.join("system").join("crlf"), "a 1;\r\nb 2;\r\n").unwrap();
        assert_eq!(r.read_include("crlf").unwrap(), "a 1;\nb 2;\n");
        let _ = std::fs::remove_dir_all(&folder);
    }
}
