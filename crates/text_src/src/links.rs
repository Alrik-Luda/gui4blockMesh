//! Links between help entries, written in hints and bodies as `[[help::glossary::GRADING|grading]]`:
//! the whole id of the target, then the words to show. A link to a command entry may leave
//! the words out (`[[help::command::view::FRONT]]`); it is then shown as the command's
//! menu label and its key in the keymap in use.
//!
//! Shared by the build script, which checks every link, and the library, which splits texts
//! for display.

/// A piece of a hint or body.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Piece<'a> {
    /// Words shown as they are.
    Words(&'a str),
    /// A link: the target as written (`help::glossary::GRADING`) and the words, if given.
    Link {
        /// The target id as written.
        path: &'a str,
        /// The words to show; `None` for a command link that shows the command itself.
        words: Option<&'a str>,
    },
}

/// Splits `text` into words and links. An unclosed `[[` is kept as words.
pub fn link_pieces(text: &str) -> Vec<Piece<'_>> {
    let mut pieces = Vec::new();
    let mut rest = text;
    while let Some(start) = rest.find("[[") {
        let Some(length) = rest[start + 2..].find("]]") else {
            break;
        };
        if start > 0 {
            pieces.push(Piece::Words(&rest[..start]));
        }
        let inner = &rest[start + 2..start + 2 + length];
        let (path, words) = match inner.split_once('|') {
            Some((path, words)) => (path.trim(), Some(words.trim())),
            None => (inner.trim(), None),
        };
        pieces.push(Piece::Link { path, words });
        rest = &rest[start + 2 + length + 2..];
    }
    if !rest.is_empty() {
        pieces.push(Piece::Words(rest));
    }
    pieces
}

/// The stored key of a link target: `help::glossary::GRADING` gives `help.glossary.grading`.
/// `None` when the target is not written as a help id.
pub fn key_of_path(path: &str) -> Option<String> {
    let parts: Vec<&str> = path.split("::").collect();
    let (name, families) = parts.split_last()?;
    let is_family = |part: &&str| {
        !part.is_empty()
            && part
                .chars()
                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_')
    };
    let is_name = !name.is_empty()
        && name
            .chars()
            .all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == '_');
    (families.len() >= 2 && families[0] == "help" && families.iter().all(is_family) && is_name)
        .then(|| format!("{}.{}", families.join("."), name.to_ascii_lowercase()))
}

/// True for a link target that names a command entry (`help::command::…`).
#[cfg_attr(not(test), allow(dead_code, reason = "used by the build script"))]
pub fn is_command_key(key: &str) -> bool {
    key.starts_with("help.command.")
}

/// The key names typed into `text` (`Ctrl+`, `F1`, …), which belong in links to commands
/// instead, so that they follow the keymap in use.
#[cfg_attr(not(test), allow(dead_code, reason = "used by the build script"))]
pub fn typed_keys(text: &str) -> Vec<String> {
    let mut found = Vec::new();
    for modifier in ["Ctrl+", "Alt+", "Shift+", "Cmd+", "Super+"] {
        if text.contains(modifier) {
            found.push(modifier.to_string());
        }
    }
    for word in text.split(|c: char| !c.is_ascii_alphanumeric()) {
        let is_function_key = word.len() >= 2
            && word.len() <= 3
            && word.starts_with('F')
            && word[1..].chars().all(|c| c.is_ascii_digit());
        if is_function_key || word == "Esc" {
            found.push(word.to_string());
        }
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn links_are_split_from_the_words() {
        assert_eq!(
            link_pieces("Set the [[help::glossary::GRADING|grading]] first."),
            vec![
                Piece::Words("Set the "),
                Piece::Link {
                    path: "help::glossary::GRADING",
                    words: Some("grading"),
                },
                Piece::Words(" first."),
            ]
        );
        assert_eq!(
            link_pieces("[[help::command::view::FRONT]]"),
            vec![Piece::Link {
                path: "help::command::view::FRONT",
                words: None,
            }]
        );
        assert_eq!(
            link_pieces("open [[ end"),
            vec![Piece::Words("open [[ end")]
        );
    }

    #[test]
    fn targets_are_help_ids_written_in_full() {
        assert_eq!(
            key_of_path("help::glossary::EXPANSION_RATIO").as_deref(),
            Some("help.glossary.expansion_ratio")
        );
        assert_eq!(
            key_of_path("help::command::view::FRONT").as_deref(),
            Some("help.command.view.front")
        );
        assert_eq!(key_of_path("glossary::GRADING"), None);
        assert_eq!(key_of_path("help::glossary::grading"), None);
        assert_eq!(key_of_path("report::check::X"), None);
        assert!(is_command_key("help.command.view.front"));
        assert!(!is_command_key("help.glossary.grading"));
    }

    #[test]
    fn typed_keys_are_found() {
        assert_eq!(typed_keys("Press Ctrl+Z or F1."), vec!["Ctrl+", "F1"]);
        assert!(typed_keys("A FOAM case, F-ratio, Face 3").is_empty());
    }
}
