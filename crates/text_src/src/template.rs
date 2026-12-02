//! Placeholders in a text: `{name}` is filled in with a value, `{{` and `}}` write a brace.
//!
//! Shared by the build script (which checks every text) and the library (which fills them).

/// One piece of a template, in order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Piece<'a> {
    /// Text written as it is.
    Text(&'a str),
    /// A placeholder, by the name of its value.
    Value(&'a str),
}

/// True for a valid entry, family or placeholder name: a lower-case letter, then lower-case
/// letters, digits and `_`.
pub fn is_valid_name(name: &str) -> bool {
    let mut chars = name.chars();
    chars.next().is_some_and(|c| c.is_ascii_lowercase())
        && chars.all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_')
}

/// Splits `template` into its pieces, or says what is wrong with it (a single brace, an
/// unclosed placeholder, an invalid placeholder name).
pub fn pieces(template: &str) -> Result<Vec<Piece<'_>>, String> {
    let mut found = Vec::new();
    let mut rest = template;
    while let Some(at) = rest.find(['{', '}']) {
        if at > 0 {
            found.push(Piece::Text(&rest[..at]));
        }
        let tail = &rest[at..];
        if let Some(after) = tail.strip_prefix("{{") {
            found.push(Piece::Text("{"));
            rest = after;
        } else if let Some(after) = tail.strip_prefix("}}") {
            found.push(Piece::Text("}"));
            rest = after;
        } else if tail.starts_with('}') {
            return Err(format!(
                "a single `}}` in \"{template}\"; write `}}}}` for a brace"
            ));
        } else {
            let Some(end) = tail.find('}') else {
                return Err(format!("an unclosed `{{` in \"{template}\""));
            };
            let name = &tail[1..end];
            if !is_valid_name(name) {
                return Err(format!(
                    "the placeholder `{{{name}}}` in \"{template}\" is not a valid name \
                     (lower-case letters, digits and `_`); write `{{{{` for a brace"
                ));
            }
            found.push(Piece::Value(name));
            rest = &tail[end + 1..];
        }
    }
    if !rest.is_empty() {
        found.push(Piece::Text(rest));
    }
    Ok(found)
}

/// The placeholder names of `template`, sorted, each once; empty for an invalid template.
pub fn placeholder_names(template: &str) -> Vec<&str> {
    let mut names: Vec<&str> = pieces(template)
        .unwrap_or_default()
        .into_iter()
        .filter_map(|piece| match piece {
            Piece::Value(name) => Some(name),
            Piece::Text(_) => None,
        })
        .collect();
    names.sort_unstable();
    names.dedup();
    names
}

/// A template with its values filled in.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Filled {
    /// The text; a placeholder without a value is left as `{name}`.
    pub text: String,
    /// Placeholders that had no value, in order of appearance.
    pub missing: Vec<String>,
}

/// Fills `template` with the values `value_of` gives. An invalid template (which the build
/// never lets through) comes back unchanged.
pub fn fill<'v>(template: &str, value_of: impl Fn(&str) -> Option<&'v str>) -> Filled {
    let Ok(found) = pieces(template) else {
        return Filled {
            text: template.to_string(),
            missing: Vec::new(),
        };
    };
    let mut text = String::with_capacity(template.len());
    let mut missing = Vec::new();
    for piece in found {
        match piece {
            Piece::Text(part) => text.push_str(part),
            Piece::Value(name) => match value_of(name) {
                Some(value) => text.push_str(value),
                None => {
                    text.push('{');
                    text.push_str(name);
                    text.push('}');
                    missing.push(name.to_string());
                }
            },
        }
    }
    Filled { text, missing }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_are_lower_case_snake() {
        assert!(is_valid_name("n_cells"));
        assert!(is_valid_name("x2"));
        assert!(!is_valid_name(""));
        assert!(!is_valid_name("2x"));
        assert!(!is_valid_name("nCells"));
        assert!(!is_valid_name("n-cells"));
    }

    #[test]
    fn values_are_filled_in_and_double_braces_write_one() {
        let filled = fill(
            "Block {block_name} has {{ {n} }} cells",
            |name| match name {
                "block_name" => Some("b1"),
                "n" => Some("8"),
                _ => None,
            },
        );
        assert_eq!(filled.text, "Block b1 has { 8 } cells");
        assert!(filled.missing.is_empty());
    }

    #[test]
    fn a_missing_value_is_left_visible_and_named() {
        let filled = fill("Moved {name} by {distance}", |name| {
            (name == "name").then_some("v3")
        });
        assert_eq!(filled.text, "Moved v3 by {distance}");
        assert_eq!(filled.missing, ["distance"]);
    }

    #[test]
    fn broken_templates_are_refused() {
        assert!(pieces("a } b").is_err());
        assert!(pieces("a { b").is_err());
        assert!(pieces("a {Name} b").is_err());
        assert!(pieces("a {} b").is_err());
        assert_eq!(placeholder_names("{b} {a} {b}"), ["a", "b"]);
    }
}
