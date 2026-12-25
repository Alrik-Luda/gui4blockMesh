//! Generates the id constants and the text tables from the language folders.
//!
//! Every language folder (`en`, `de`, …) holds the categories `help`, `labels`,
//! `report` and `status`; each `.md` file in a category is a family, each subfolder a further
//! level. The English texts define the ids: one constant per entry, such as
//! `report::create::BLOCK_EXISTS`. Other languages may only translate English entries.
//!
//! The build stops with a list of every problem found: a malformed entry, a name defined
//! twice, a help entry without a tip, a broken placeholder, a translation that names other
//! values than the English text, a link to an entry that does not exist, a key typed into a
//! help text.

#[allow(dead_code)]
#[path = "src/template.rs"]
mod template;

#[path = "src/entry_file.rs"]
mod entry_file;

#[allow(dead_code)]
#[path = "src/links.rs"]
mod links;

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::fs;
use std::path::{Path, PathBuf};

use entry_file::{FileEntry, read_entries};
use template::{is_valid_name, pieces, placeholder_names};

/// The categories, each with the id type of its constants.
const CATEGORIES: [(&str, &str); 4] = [
    ("help", "HelpId"),
    ("labels", "LabelId"),
    ("report", "ReportId"),
    ("status", "StatusId"),
];

/// The language that defines the ids.
const ENGLISH: &str = "en";

/// Words Rust reserves, which cannot name a family module.
const RUST_KEYWORDS: &[&str] = &[
    "abstract", "as", "async", "await", "become", "box", "break", "const", "continue", "crate",
    "do", "dyn", "else", "enum", "extern", "false", "final", "fn", "for", "gen", "if", "impl",
    "in", "let", "loop", "macro", "match", "mod", "move", "mut", "override", "priv", "pub", "ref",
    "return", "self", "static", "struct", "super", "trait", "true", "try", "type", "typeof",
    "unsafe", "unsized", "use", "virtual", "where", "while", "yield",
];

/// One text of one language.
struct Text {
    /// `category.family….name`, such as `report.create.block_exists`.
    key: String,
    /// Index into [`CATEGORIES`].
    category: usize,
    /// The family modules below the category.
    families: Vec<String>,
    /// The entry as read.
    entry: FileEntry,
    /// Where it was read, `en/report/create.md:12`.
    source: String,
}

impl Text {
    /// Every template of the entry: title, tip, hint, needs, body, one, other.
    fn templates(&self) -> impl Iterator<Item = &str> {
        ["title", "tip", "hint", "needs", "one", "other"]
            .into_iter()
            .filter_map(|key| self.entry.field(key))
            .chain((!self.entry.body.is_empty()).then_some(self.entry.body.as_str()))
    }

    /// The placeholder names of all its templates, sorted, each once.
    fn placeholders(&self) -> Vec<String> {
        let mut names: Vec<String> = self
            .templates()
            .flat_map(placeholder_names)
            .map(str::to_string)
            .collect();
        names.sort_unstable();
        names.dedup();
        names
    }

    /// The English text shown in the constant's documentation.
    fn documented_text(&self) -> &str {
        self.entry
            .field("tip")
            .or(self.entry.field("other"))
            .unwrap_or(&self.entry.body)
    }
}

fn main() {
    let root = PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").expect("set by cargo"));
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=src/template.rs");
    println!("cargo:rerun-if-changed=src/entry_file.rs");
    let mut problems = Vec::new();
    let languages = language_folders(&root, &mut problems);
    let mut tables: Vec<(String, Vec<Text>)> = Vec::new();
    for language in &languages {
        println!("cargo:rerun-if-changed={language}");
        let texts = read_language(&root, language, &mut problems);
        tables.push((language.clone(), texts));
    }
    let mut families = Vec::new();
    if let Some((_, english)) = tables.iter().find(|(code, _)| code == ENGLISH) {
        families = report_families(english, &mut problems);
        for (_, texts) in &tables {
            check_links(english, texts, &mut problems);
        }
        for (code, texts) in &tables {
            if code != ENGLISH {
                check_translation(code, english, texts, &mut problems);
            }
        }
    }
    if !problems.is_empty() {
        panic!(
            "\n\ntext_src: {} problem(s) in the text files:\n  - {}\n\n",
            problems.len(),
            problems.join("\n  - ")
        );
    }
    let out = PathBuf::from(std::env::var("OUT_DIR").expect("set by cargo")).join("texts.rs");
    let code = generated_code(&tables) + &report_family_code(&families);
    fs::write(&out, code).expect("OUT_DIR is writable");
}

/// The families of report explanations (the files and folders under `help/report`), sorted;
/// each must have its heading in the help window's contents, `labels.help_window.reports_<family>`.
fn report_families(english: &[Text], problems: &mut Vec<String>) -> Vec<String> {
    let help = CATEGORIES.iter().position(|(name, _)| *name == "help");
    let mut families: Vec<String> = english
        .iter()
        .filter(|text| {
            Some(text.category) == help
                && text.families.first().map(String::as_str) == Some("report")
        })
        .filter_map(|text| text.families.get(1).cloned())
        .collect();
    families.sort();
    families.dedup();
    for family in &families {
        let heading = format!("labels.help_window.reports_{family}");
        if !english.iter().any(|text| text.key == heading) {
            problems.push(format!(
                "the report explanations `help/report/{family}` have no heading `{heading}`"
            ));
        }
    }
    families
}

/// The function that gives each family of report explanations its heading.
fn report_family_code(families: &[String]) -> String {
    let mut code = String::from(
        "\n/// The heading of a family of report explanations in the help window's contents\n\
         /// (`check` for `help.report.check.…`); `None` for a family that has none.\n\
         pub fn report_family_heading(family: &str) -> Option<LabelId> {\n    match family {\n",
    );
    for family in families {
        code += &format!(
            "        \"{family}\" => Some(labels::help_window::REPORTS_{}),\n",
            family.to_uppercase()
        );
    }
    code += "        _ => None,\n    }\n}\n";
    code
}

/// The language folders of the crate (two lower-case letters), sorted; English must be one.
fn language_folders(root: &Path, problems: &mut Vec<String>) -> Vec<String> {
    let mut found: Vec<String> = fs::read_dir(root)
        .expect("the crate folder is readable")
        .filter_map(Result::ok)
        .filter(|item| item.path().is_dir())
        .filter_map(|item| item.file_name().to_str().map(str::to_string))
        .filter(|name| name.len() == 2 && name.chars().all(|c| c.is_ascii_lowercase()))
        .collect();
    found.sort();
    if !found.iter().any(|name| name == ENGLISH) {
        problems.push(format!(
            "the folder `{ENGLISH}`, which defines the ids, is missing"
        ));
    }
    found
}

/// Every text of one language, with problems of single entries reported.
fn read_language(root: &Path, language: &str, problems: &mut Vec<String>) -> Vec<Text> {
    let mut texts = Vec::new();
    for (category, (category_name, _)) in CATEGORIES.iter().enumerate() {
        let folder = root.join(language).join(category_name);
        if !folder.is_dir() {
            if language == ENGLISH {
                problems.push(format!(
                    "the folder `{language}/{category_name}` is missing"
                ));
            }
            continue;
        }
        let mut files = Vec::new();
        collect_files(&folder, &mut files, problems);
        files.sort();
        for file in files {
            let relative = file.strip_prefix(root).unwrap_or(&file);
            let shown = relative.to_string_lossy().replace('\\', "/");
            let families: Vec<String> = file
                .strip_prefix(&folder)
                .unwrap_or(&file)
                .with_extension("")
                .components()
                .map(|c| c.as_os_str().to_string_lossy().into_owned())
                .collect();
            for family in &families {
                if !is_valid_name(family) {
                    problems.push(format!(
                        "{shown}: `{family}` is not a valid family name \
                         (lower-case letters, digits and `_`)"
                    ));
                } else if RUST_KEYWORDS.contains(&family.as_str()) {
                    problems.push(format!(
                        "{shown}: `{family}` is a Rust keyword and cannot name a family"
                    ));
                }
            }
            let content = fs::read_to_string(&file).unwrap_or_default();
            let entries = match read_entries(&content) {
                Ok(entries) => entries,
                Err(found) => {
                    problems.extend(found.into_iter().map(|p| format!("{shown}: {p}")));
                    continue;
                }
            };
            for entry in entries {
                let key = format!("{category_name}.{}.{}", families.join("."), entry.name);
                let text = Text {
                    source: format!("{shown}:{}", entry.line),
                    key,
                    category,
                    families: families.clone(),
                    entry,
                };
                check_entry(&text, problems);
                texts.push(text);
            }
        }
    }
    texts.sort_by(|a, b| a.key.cmp(&b.key));
    for pair in texts.windows(2) {
        if pair[0].key == pair[1].key {
            problems.push(format!(
                "{}: `{}` is defined twice (also at {})",
                pair[1].source, pair[1].key, pair[0].source
            ));
        }
    }
    texts
}

/// The `.md` files below `folder`; anything else is a problem.
fn collect_files(folder: &Path, files: &mut Vec<PathBuf>, problems: &mut Vec<String>) {
    let Ok(items) = fs::read_dir(folder) else {
        problems.push(format!("{} cannot be read", folder.display()));
        return;
    };
    for item in items.filter_map(Result::ok) {
        let path = item.path();
        if path.is_dir() {
            collect_files(&path, files, problems);
        } else if path.extension().is_some_and(|e| e == "md") {
            files.push(path);
        } else {
            problems.push(format!(
                "{}: only `.md` files belong in the text folders",
                path.display()
            ));
        }
    }
}

/// Checks one entry against the rules of its category.
fn check_entry(text: &Text, problems: &mut Vec<String>) {
    let entry = &text.entry;
    let mut complain = |problem: String| problems.push(format!("{}: {problem}", text.source));
    for template in text.templates() {
        if let Err(problem) = pieces(template) {
            complain(problem);
        }
    }
    let has = |key: &str| entry.field(key).is_some();
    if CATEGORIES[text.category].0 == "help" {
        if !has("tip") {
            complain(format!("the help entry `{}` needs a `tip:`", entry.name));
        }
        for key in ["count", "one", "other"] {
            if has(key) {
                complain(format!("help entries take no `{key}:` field"));
            }
        }
        if text.key.starts_with("help.glossary.") {
            if entry.body.is_empty() {
                complain(format!(
                    "the glossary entry `{}` needs a body: it exists for its explanation",
                    entry.name
                ));
            }
            if !has("title") {
                complain(format!(
                    "the glossary entry `{}` needs a `title:`, the term it explains",
                    entry.name
                ));
            }
        }
        return;
    }
    for key in ["title", "tip", "hint", "needs"] {
        if has(key) {
            complain(format!("only help entries take a `{key}:` field"));
        }
    }
    let plural_fields = ["count", "one", "other"].map(has);
    match plural_fields {
        [false, false, false] if entry.body.is_empty() => {
            complain(format!("the entry `{}` has no text", entry.name));
        }
        [false, false, false] => {}
        [true, true, true] => {
            if !entry.body.is_empty() {
                complain(format!(
                    "the plural entry `{}` takes its text from `one:` and `other:`, not a body",
                    entry.name
                ));
            }
            if let Some(count) = entry.field("count")
                && !is_valid_name(count)
            {
                complain(format!("`count: {count}` must name a value"));
            }
        }
        _ => complain(format!(
            "the plural entry `{}` needs all of `count:`, `one:` and `other:`",
            entry.name
        )),
    }
}

/// Checks the links and keys in the hints and bodies of help texts: every link names an
/// English help entry, words are left out only for commands, and no key is typed in.
fn check_links(english: &[Text], texts: &[Text], problems: &mut Vec<String>) {
    let target = |key: &str| {
        english
            .binary_search_by(|text| text.key.as_str().cmp(key))
            .ok()
            .map(|index| &english[index])
    };
    for text in texts.iter().filter(|t| CATEGORIES[t.category].0 == "help") {
        let mut complain = |problem: String| problems.push(format!("{}: {problem}", text.source));
        let checked = text
            .entry
            .field("hint")
            .into_iter()
            .chain(text.entry.field("needs"))
            .chain((!text.entry.body.is_empty()).then_some(text.entry.body.as_str()));
        for part in checked {
            let pieces = links::link_pieces(part);
            let opened = part.matches("[[").count();
            let found = pieces
                .iter()
                .filter(|p| matches!(p, links::Piece::Link { .. }))
                .count();
            if opened != found {
                complain("a `[[` link is not closed with `]]`".to_string());
            }
            for piece in pieces {
                let links::Piece::Link { path, words } = piece else {
                    continue;
                };
                match links::key_of_path(path) {
                    None => complain(format!(
                        "the link `{path}` must name a help entry in full, \
                         such as `help::glossary::GRADING`"
                    )),
                    Some(key) if target(&key).is_none() => {
                        complain(format!("the link `{path}` names no help entry"));
                    }
                    Some(key)
                        if target(&key).is_some_and(|text| {
                            text.templates().any(|t| !placeholder_names(t).is_empty())
                        }) =>
                    {
                        complain(format!(
                            "the link `{path}` names an entry that takes values, \
                             which a link cannot give"
                        ));
                    }
                    Some(key) if words.is_none() && !links::is_command_key(&key) => {
                        complain(format!(
                            "the link `{path}` needs words to show: `[[{path}|words]]`"
                        ));
                    }
                    Some(_) => {}
                }
            }
            for key in links::typed_keys(part) {
                complain(format!(
                    "`{key}` is typed in; name the command with a link such as \
                     `[[help::command::view::FRONT]]`, which shows its key in the keymap in use"
                ));
            }
        }
    }
}

/// Checks a translation against English: every English entry and no other, with the same
/// values.
fn check_translation(
    language: &str,
    english: &[Text],
    translated: &[Text],
    problems: &mut Vec<String>,
) {
    // A language translates a family (one file) whole or not at all, so no window or
    // menu shows half in English; a family it has not started shows in English.
    let family_of = |text: &Text| (text.category, text.families.clone());
    let started: BTreeSet<(usize, Vec<String>)> = translated.iter().map(family_of).collect();
    for original in english {
        if started.contains(&family_of(original))
            && !translated.iter().any(|t| t.key == original.key)
        {
            problems.push(format!(
                "`{language}` lacks `{}` ({}); a translated file translates every entry",
                original.key, original.source
            ));
        }
    }
    for text in translated {
        let Some(original) = english.iter().find(|e| e.key == text.key) else {
            problems.push(format!(
                "{}: `{}` has no English entry; ids are defined in English",
                text.source, text.key
            ));
            continue;
        };
        if text.placeholders() != original.placeholders() {
            problems.push(format!(
                "{}: names the values {:?}, the English text at {} names {:?}",
                text.source,
                text.placeholders(),
                original.source,
                original.placeholders()
            ));
        }
        if text.entry.field("count") != original.entry.field("count") {
            problems.push(format!(
                "{}: counts by another value than the English text at {}",
                text.source, original.source
            ));
        }
    }
}

/// A module of the generated id tree.
#[derive(Default)]
struct Module {
    children: BTreeMap<String, Module>,
    constants: Vec<String>,
}

/// The generated code: the id modules from the English texts, a table per language and
/// the lookup of tables by language code.
fn generated_code(tables: &[(String, Vec<Text>)]) -> String {
    let mut code =
        String::from("// Generated by build.rs from the language folders. Do not edit.\n\n");
    if let Some((_, english)) = tables.iter().find(|(language, _)| language == ENGLISH) {
        let mut roots: Vec<Module> = CATEGORIES.iter().map(|_| Module::default()).collect();
        for text in english {
            let mut module = &mut roots[text.category];
            for family in &text.families {
                module = module.children.entry(family.clone()).or_default();
            }
            let id_type = CATEGORIES[text.category].1;
            let mut constant = String::new();
            let shown = format!("```text\n{}\n```", text.documented_text());
            let _ = writeln!(constant, "#[doc = {shown:?}]");
            let _ = writeln!(
                constant,
                "pub const {}: crate::{id_type} = crate::{id_type}({:?});",
                text.entry.name.to_uppercase(),
                text.key
            );
            module.constants.push(constant);
        }
        for ((name, id_type), module) in CATEGORIES.iter().zip(&roots) {
            let _ = writeln!(
                code,
                "/// The ids of the `{name}` texts, as [`crate::{id_type}`]s."
            );
            write_module(&mut code, name, module, 0);
        }
    }
    for (language, texts) in tables {
        let _ = writeln!(
            code,
            "\n/// The `{language}` texts, sorted by key.\n\
             pub(crate) static TEXTS_{}: &[(&str, crate::RawEntry)] = &[",
            language.to_uppercase()
        );
        for text in texts {
            let fields: Vec<String> = text
                .entry
                .fields
                .iter()
                .map(|(k, v)| format!("({k:?}, {v:?})"))
                .collect();
            let _ = writeln!(
                code,
                "    ({:?}, crate::RawEntry {{ body: {:?}, fields: &[{}] }}),",
                text.key,
                text.entry.body,
                fields.join(", ")
            );
        }
        code.push_str("];\n");
    }
    let codes: Vec<String> = tables.iter().map(|(l, _)| format!("{l:?}")).collect();
    let _ = writeln!(
        code,
        "\n/// The language folders found when building.\n\
         #[cfg(test)]\n\
         pub(crate) const LANGUAGE_FOLDERS: &[&str] = &[{}];\n\n\
         /// The table of the language with `code`, if its folder exists.\n\
         pub(crate) fn table(code: &str) -> Option<&'static [(&'static str, crate::RawEntry)]> {{\n    match code {{",
        codes.join(", ")
    );
    for (language, _) in tables {
        let _ = writeln!(
            code,
            "        {language:?} => Some(TEXTS_{}),",
            language.to_uppercase()
        );
    }
    code.push_str("        _ => None,\n    }\n}\n");
    code
}

/// Writes `module` and its children as nested `pub mod` blocks.
fn write_module(code: &mut String, name: &str, module: &Module, depth: usize) {
    let indent = "    ".repeat(depth);
    let _ = writeln!(code, "{indent}pub mod {name} {{");
    for constant in &module.constants {
        for line in constant.lines() {
            let _ = writeln!(code, "{indent}    {line}");
        }
    }
    for (child_name, child) in &module.children {
        let _ = writeln!(code, "{indent}    /// The `{child_name}` family.");
        write_module(code, child_name, child, depth + 1);
    }
    let _ = writeln!(code, "{indent}}}");
}
