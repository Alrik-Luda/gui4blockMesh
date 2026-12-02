//! Keeps the interface texts central: every hover text goes through the help helper
//! (`crate::ui::help::HelpHover`), and no text in `crates/text_src` is left without a use.
//!
//! Both checks read the Rust sources, so they need no running interface.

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
        // and checked against them in `src/user_docs.rs`.
        .filter(|key| {
            !key.starts_with("help.glossary.")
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
