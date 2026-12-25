//! Keeps the interface texts central: every hover text goes through the help helper
//! (`crate::ui::help::HelpHover`), no widget shows a word written in the code, and no text
//! in `crates/text_src` is left without a use.
//!
//! The checks read the Rust sources, so they need no running interface.

use std::fs;
use std::path::{Path, PathBuf};

/// The egui calls that show a hover text.
const HOVER_CALLS: [&str; 3] = [
    ".on_hover_text(",
    ".on_disabled_hover_text(",
    ".on_hover_text_at_pointer(",
];

/// Hover texts that are data, not words, and so stay in the code: file paths shown as they
/// are. Anything else is help, shown with `.help(id)` and its relatives, which add the hint
/// and note the entry for the help key.
const HOVER_DATA: [&str; 2] = ["path.display().to_string()", "&project.dict_path"];

/// Every `.rs` file under `folder`, sorted.
fn rust_files(folder: &Path) -> Vec<PathBuf> {
    let mut found = Vec::new();
    let mut pending = vec![folder.to_path_buf()];
    while let Some(next) = pending.pop() {
        for entry in fs::read_dir(&next).expect("a readable source folder") {
            let path = entry.expect("a readable entry").path();
            if path.is_dir() {
                pending.push(path);
            } else if path.extension().is_some_and(|ext| ext == "rs") {
                found.push(path);
            }
        }
    }
    found.sort();
    found
}

/// The text between the bracket that opens at `start - 1` and its partner; string
/// literals are skipped so their brackets do not count.
fn bracketed_argument(source: &str, start: usize) -> &str {
    let bytes = source.as_bytes();
    let mut depth = 1;
    let mut at = start;
    while depth > 0 {
        match bytes[at] {
            b'"' => {
                at += 1;
                while bytes[at] != b'"' {
                    at += if bytes[at] == b'\\' { 2 } else { 1 };
                }
            }
            b'(' => depth += 1,
            b')' => depth -= 1,
            _ => {}
        }
        at += 1;
    }
    source[start..at - 1].trim().trim_end_matches(',').trim()
}

#[test]
fn hover_texts_come_from_the_help_texts() {
    let mut leftovers = Vec::new();
    for file in rust_files(Path::new("src")) {
        let source = fs::read_to_string(&file).expect("a readable source file");
        for call in HOVER_CALLS {
            for (at, _) in source.match_indices(call) {
                let argument = bracketed_argument(&source, at + call.len());
                if !HOVER_DATA.contains(&argument) {
                    let line = source[..at].matches('\n').count() + 1;
                    let shown: String = argument.chars().take(60).collect();
                    leftovers.push(format!("{}:{line}: {shown}", file.display()));
                }
            }
        }
    }
    assert!(
        leftovers.is_empty(),
        "hover texts shown without the help helper; put them in crates/text_src/en/help and \
         show them with `.help(id)`:\n{}",
        leftovers.join("\n")
    );
}

/// True if `code` names `reference` whole, not as the start of a longer name.
fn is_written_in(code: &str, reference: &str) -> bool {
    code.match_indices(reference).any(|(at, _)| {
        let next = code[at + reference.len()..].chars().next();
        !next.is_some_and(|c| c.is_alphanumeric() || c == '_')
    })
}

#[test]
fn every_text_is_used_in_the_code() {
    let mut code = String::new();
    for folder in ["src", "crates"] {
        for file in rust_files(Path::new(folder)) {
            if file.starts_with("crates/text_src") {
                continue;
            }
            let source = fs::read_to_string(&file).expect("a readable source file");
            for line in source.lines().filter(|l| !l.trim_start().starts_with("//")) {
                code.push_str(line);
                code.push('\n');
            }
        }
    }
    let orphans: Vec<String> = text_src::all_keys()
        .into_iter()
        // The Help window lists the whole glossary (`HelpId::all_in`), and links reach it from
        // other texts. Command entries are named after the action ids and checked against
        // them in `src/input/shortcuts`.
        // Report explanations are named after their reports and checked against them in
        // `every_explanation_names_a_report`. Picture captions are named after their pictures
        // and checked against them in `src/user_docs.rs`. The headings of the families of
        // report explanations (`labels.help_window.reports_<family>`) are used by the code the
        // build writes (`text_src::report_family_heading`), which also requires them.
        .filter(|key| {
            let family_heading = key
                .strip_prefix("labels.help_window.reports_")
                .is_some_and(|family| text_src::report_family_heading(family).is_some());
            !family_heading
                && !key.starts_with("help.glossary.")
                && !key.starts_with("help.command.")
                && !key.starts_with("help.report.")
                && !key.starts_with("labels.user_docs.picture.")
        })
        .map(|key| {
            // `help.edit_block.ratio` is written `help::edit_block::RATIO` in the code.
            let mut parts: Vec<String> = key.split('.').map(str::to_string).collect();
            let last = parts.len() - 1;
            parts[last] = parts[last].to_uppercase();
            parts.join("::")
        })
        .filter(|reference| !is_written_in(&code, reference))
        .collect();
    assert!(
        orphans.is_empty(),
        "texts no code refers to (write them as category::family::NAME); use them or delete \
         them:\n{}",
        orphans.join("\n")
    );
}

#[test]
fn every_explanation_names_a_report() {
    let keys = text_src::all_keys();
    for help in text_src::HelpId::all_in("help.report") {
        let report = help.explained_key().expect("an explanation");
        assert!(
            keys.contains(&report),
            "`{}` explains `{report}`, which is no report",
            help.key()
        );
        assert_eq!(text_src::HelpId::explaining(report), Some(help));
    }
}

/// The egui calls that show a text in a widget.
const WIDGET_CALLS: [&str; 10] = [
    ".label(",
    ".button(",
    ".small_button(",
    ".selectable_label(",
    ".checkbox(",
    ".heading(",
    ".colored_label(",
    ".radio_value(",
    "RichText::new(",
    "Button::new(",
];

/// Calls whose first argument is not shown in the interface: the placeholder names of a
/// message, ids, and the message of a panic that cannot happen.
const NAME_CALLS: [&str; 6] = [
    ".with(",
    ".with_text(",
    "Id::new(",
    ".id_salt(",
    ".with_count(",
    ".expect(",
];

/// The string literals in `code` that a person may read, without their quotes: every
/// literal but the names given to [`NAME_CALLS`].
fn string_literals(code: &str) -> Vec<&str> {
    let bytes = code.as_bytes();
    let mut found = Vec::new();
    let mut at = 0;
    while at < bytes.len() {
        if bytes[at] == b'"' {
            let start = at + 1;
            let before = code[..at].trim_end();
            at = start;
            while at < bytes.len() && bytes[at] != b'"' {
                at += if bytes[at] == b'\\' { 2 } else { 1 };
            }
            if !NAME_CALLS.iter().any(|call| before.ends_with(call)) {
                found.push(&code[start..at.min(code.len())]);
            }
        }
        at += 1;
    }
    found
}

/// True if `literal` holds a word (two letters in a row) outside `{…}` placeholders: text
/// a person reads, which belongs in `crates/text_src`. Symbols, single letters (axis names
/// `X`, `x1`) and format strings of placeholders are not words.
fn has_word(literal: &str) -> bool {
    let mut depth = 0;
    let mut letters = 0;
    for c in literal.chars() {
        match c {
            '{' => depth += 1,
            '}' => depth -= 1,
            c if depth == 0 && c.is_alphabetic() => {
                letters += 1;
                if letters >= 2 {
                    return true;
                }
                continue;
            }
            _ => {}
        }
        letters = 0;
    }
    false
}

#[test]
fn widgets_show_no_text_written_in_the_code() {
    let mut found = Vec::new();
    for file in rust_files(Path::new("src")) {
        let name = file.to_string_lossy();
        if name.contains("/tests/") || name.contains("screenshots") {
            continue;
        }
        let source = fs::read_to_string(&file).unwrap();
        let code = match source.find("#[cfg(test)]") {
            Some(at) => &source[..at],
            None => &source[..],
        };
        for call in WIDGET_CALLS {
            for (offset, _) in code.match_indices(call) {
                let argument = bracketed_argument(code, offset + call.len());
                for literal in string_literals(argument) {
                    if has_word(literal) {
                        found.push(format!("{}: {call}… \"{literal}\"", file.display()));
                    }
                }
            }
        }
    }
    assert!(
        found.is_empty(),
        "text written in the code instead of crates/text_src:\n{}",
        found.join("\n")
    );
}
