//! Windows translation layer: what differs from Linux in paths and drives. Everything here
//! leaves paths untouched on other platforms. (Line endings are handled where text is read,
//! in `dialects` and `foam_io`.)

use std::path::PathBuf;

/// Prefix of Windows' "verbatim" paths, which `canonicalize` returns there.
const VERBATIM_PREFIX: &str = r"\\?\";
/// What follows [`VERBATIM_PREFIX`] in a verbatim network path.
const VERBATIM_NETWORK_PREFIX: &str = r"UNC\";

/// The everyday spelling of a verbatim path: `\\?\C:\case` becomes `C:\case` and
/// `\\?\UNC\server\share` becomes `\\server\share` (which covers WSL's `\\wsl$\...`).
/// `None` if the text is not one of these two forms.
fn everyday_spelling(path: &str) -> Option<String> {
    let rest = path.strip_prefix(VERBATIM_PREFIX)?;
    if let Some(network) = rest.strip_prefix(VERBATIM_NETWORK_PREFIX) {
        return Some(format!(r"\\{network}"));
    }
    let mut characters = rest.chars();
    let is_drive = characters.next().is_some_and(|c| c.is_ascii_alphabetic())
        && characters.next() == Some(':');
    is_drive.then(|| rest.to_string())
}

/// `path` as people and other programs write it. Only Windows paths change.
pub fn plain_path(path: PathBuf) -> PathBuf {
    if !cfg!(windows) {
        return path;
    }
    match path.to_str().and_then(everyday_spelling) {
        Some(plain) => PathBuf::from(plain),
        None => path,
    }
}

/// The roots of the drives present (`C:\`, `D:\`, ...); empty on platforms without drive
/// letters. Asks the file system about every letter, so call it once, not every frame.
pub fn drive_roots() -> Vec<PathBuf> {
    if !cfg!(windows) {
        return Vec::new();
    }
    ('A'..='Z')
        .map(|letter| PathBuf::from(format!(r"{letter}:\")))
        .filter(|root| root.is_dir())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn verbatim_drive_and_network_paths_get_their_everyday_spelling() {
        assert_eq!(
            everyday_spelling(r"\\?\C:\cases\pipe").as_deref(),
            Some(r"C:\cases\pipe")
        );
        assert_eq!(
            everyday_spelling(r"\\?\UNC\wsl$\Ubuntu\home").as_deref(),
            Some(r"\\wsl$\Ubuntu\home")
        );
    }

    #[test]
    fn other_paths_are_left_alone() {
        assert_eq!(everyday_spelling(r"C:\cases"), None);
        assert_eq!(everyday_spelling(r"\\server\share"), None);
        assert_eq!(everyday_spelling(r"\\?\Volume{1234}\x"), None);
        assert_eq!(everyday_spelling("/home/u/run"), None);
    }
}
