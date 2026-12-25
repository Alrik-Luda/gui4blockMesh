//! Reads one text file: entries under `## name` headings, each with its fields and body.
//!
//! Shared by the build script, which turns the entries into constants and tables, and the
//! library's tests.
//!
//! ```markdown
//! # Create                      <- text before the first entry describes the file
//!
//! ## block_exists               <- an entry
//! This block exists already.    <- its body
//!
//! ## cells_along_edge
//! count: n_cells                <- fields, directly under the heading
//! one: {n_cells} cell
//! other: {n_cells} cells
//! ```
//!
//! Lines of a paragraph are joined by a space, paragraphs by a line break. A field line
//! that goes on is continued by an indented line.

use crate::template::is_valid_name;

/// The keys a field may have. Any other `word: text` line under a heading is body text.
pub const FIELD_KEYS: [&str; 7] = ["title", "tip", "hint", "needs", "count", "one", "other"];

/// One entry of a text file.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FileEntry {
    /// The name under `##`.
    pub name: String,
    /// The line of the heading, counted from 1.
    pub line: usize,
    /// The fields, in the file's order.
    pub fields: Vec<(String, String)>,
    /// The body; empty if there is none.
    pub body: String,
}

impl FileEntry {
    /// The value of the field `key`, if the entry has it.
    pub fn field(&self, key: &str) -> Option<&str> {
        self.fields
            .iter()
            .find(|(k, _)| k == key)
            .map(|(_, v)| v.as_str())
    }
}

/// The entry being read, with its body so far.
struct OpenEntry {
    entry: FileEntry,
    is_in_fields: bool,
    paragraphs: Vec<String>,
    paragraph: Vec<String>,
}

impl OpenEntry {
    /// Ends the paragraph being read, if any.
    fn end_paragraph(&mut self) {
        if !self.paragraph.is_empty() {
            self.paragraphs.push(self.paragraph.join(" "));
            self.paragraph.clear();
        }
    }

    /// The finished entry.
    fn finish(mut self) -> FileEntry {
        self.end_paragraph();
        self.entry.body = self.paragraphs.join("\n");
        self.entry
    }
}

/// The entries of `text`, or the problems found, each with its line.
pub fn read_entries(text: &str) -> Result<Vec<FileEntry>, Vec<String>> {
    let mut entries: Vec<FileEntry> = Vec::new();
    let mut problems = Vec::new();
    let mut open: Option<OpenEntry> = None;
    for (index, line) in text.lines().enumerate() {
        let line_number = index + 1;
        if let Some(heading) = line.strip_prefix("## ") {
            if let Some(done) = open.take() {
                entries.push(done.finish());
            }
            let name = heading.trim();
            if !is_valid_name(name) {
                problems.push(format!(
                    "line {line_number}: `{name}` is not a valid entry name \
                     (lower-case letters, digits and `_`)"
                ));
            }
            if entries.iter().any(|e| e.name == name) {
                problems.push(format!(
                    "line {line_number}: the entry `{name}` is defined twice"
                ));
            }
            open = Some(OpenEntry {
                entry: FileEntry {
                    name: name.to_string(),
                    line: line_number,
                    ..FileEntry::default()
                },
                is_in_fields: true,
                paragraphs: Vec::new(),
                paragraph: Vec::new(),
            });
            continue;
        }
        let Some(current) = open.as_mut() else {
            continue;
        };
        if is_heading(line) {
            problems.push(format!(
                "line {line_number}: a heading inside the entry `{}`; entries start with `## `",
                current.entry.name
            ));
            continue;
        }
        if current.is_in_fields {
            if line.trim().is_empty() {
                current.is_in_fields = false;
                continue;
            }
            if line.starts_with([' ', '\t'])
                && let Some((_, value)) = current.entry.fields.last_mut()
            {
                value.push(' ');
                value.push_str(line.trim());
                continue;
            }
            if let Some((key, value)) = line.split_once(": ")
                && FIELD_KEYS.contains(&key)
            {
                if current.entry.field(key).is_some() {
                    problems.push(format!(
                        "line {line_number}: the field `{key}` is given twice in `{}`",
                        current.entry.name
                    ));
                }
                current
                    .entry
                    .fields
                    .push((key.to_string(), value.trim().to_string()));
                continue;
            }
            current.is_in_fields = false;
        }
        if line.trim().is_empty() {
            current.end_paragraph();
        } else {
            current.paragraph.push(line.trim().to_string());
        }
    }
    if let Some(done) = open.take() {
        entries.push(done.finish());
    }
    if problems.is_empty() {
        Ok(entries)
    } else {
        Err(problems)
    }
}

/// True for a Markdown heading: `#` marks and a space. A line such as `#calc …` is text.
fn is_heading(line: &str) -> bool {
    line.starts_with('#') && line.trim_start_matches('#').starts_with(' ')
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn entries_have_fields_and_a_body_and_the_preamble_is_skipped() {
        let text = "# Welcome\n\nTexts of the welcome screen.\n\n\
                    ## remove_recent\n\
                    tip: Remove it\n  from the recent list\n\
                    hint: Only shown for files that are gone.\n\n\
                    The full text,\non two lines.\n\nA second paragraph.\n\n\
                    ## other\nJust a body.\n";
        let entries = read_entries(text).unwrap();
        assert_eq!(entries.len(), 2);
        let first = &entries[0];
        assert_eq!(first.name, "remove_recent");
        assert_eq!(first.line, 5);
        assert_eq!(first.field("tip"), Some("Remove it from the recent list"));
        assert_eq!(
            first.field("hint"),
            Some("Only shown for files that are gone.")
        );
        assert_eq!(
            first.body,
            "The full text, on two lines.\nA second paragraph."
        );
        assert_eq!(entries[1].body, "Just a body.");
        assert!(entries[1].fields.is_empty());
    }

    #[test]
    fn only_known_keys_are_fields() {
        let entries = read_entries("## note\nNote: this is body text.\n").unwrap();
        assert!(entries[0].fields.is_empty());
        assert_eq!(entries[0].body, "Note: this is body text.");
        let entries = read_entries("## inlet\ninlet: a body line too\n").unwrap();
        assert_eq!(entries[0].body, "inlet: a body line too");
    }

    #[test]
    fn fields_end_at_the_first_body_line() {
        let entries = read_entries("## a\nBody first.\ntip: not a field here\n").unwrap();
        assert!(entries[0].fields.is_empty());
        assert_eq!(entries[0].body, "Body first. tip: not a field here");
    }

    #[test]
    fn problems_name_their_line() {
        let problems = read_entries("## Bad\nx\n## a\nx\n## a\nx\n### deeper\n").unwrap_err();
        assert_eq!(problems.len(), 3, "{problems:?}");
        assert!(problems[0].starts_with("line 1:"));
        assert!(problems[1].contains("defined twice"));
        assert!(problems[2].contains("heading inside"));
        let problems = read_entries("## a\ntip: one\ntip: two\n").unwrap_err();
        assert!(problems[0].contains("given twice"));
    }
}
