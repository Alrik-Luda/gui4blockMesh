//! Keeps functions and files at a size one can read: no function over 100 lines, nested deeper
//! than 6 braces or with more than 6 parameters, no file over 800 lines without its tests.
//!
//! What was longer when the limits were agreed on is listed here
//! with its length. The lists may only get shorter: an entry must not grow, and one that keeps
//! the limit is taken off. `crates/step` is left out while it is being rewritten.

use std::fs;
use std::path::{Path, PathBuf};

const MOST_LINES: usize = 100;
const MOST_NESTING: usize = 6;
const MOST_PARAMETERS: usize = 6;
const MOST_LINES_OF_A_FILE: usize = 800;

/// Functions that are longer, by file, name and the most lines they may have. Most are plain
/// lists: one case after the other of a match, or one scene after the other.
const LONGER_FUNCTIONS: &[(&str, &str, usize)] = &[
    (
        "crates/dialects/src/openfoam14/read/coupled.rs",
        "read_coupled_type",
        117,
    ),
    (
        "crates/dialects/src/openfoam14/variables.rs",
        "compiled_dimensions",
        125,
    ),
    ("crates/foam_dict/src/resolve.rs", "expand_string", 124),
    ("crates/foam_dict/src/resolve.rs", "expand_values", 124),
    ("crates/geometry/src/obj.rs", "read_obj", 101),
    ("src/app/actions.rs", "handle_action", 164),
    ("src/app/couples_window.rs", "show_couples_window", 112),
    ("src/app/dimension_view.rs", "place_dimension", 105),
    (
        "src/app/edge_tools/project_window.rs",
        "show_project_window",
        106,
    ),
    ("src/app/geometry_import.rs", "show_geometry_import", 117),
    ("src/app/patches.rs", "show_patch_dialog", 127),
    ("src/app/regions.rs", "show_region_dialog", 102),
    ("src/app/relations/glyphs.rs", "paint_glyph", 107),
    ("src/app/screenshots/scenes.rs", "all", 844),
    ("src/app/screenshots/scenes.rs", "basic_mesh", 244),
    ("src/app/screenshots/scenes.rs", "curved_edges", 105),
    ("src/app/split_window.rs", "show_split_window", 126),
    ("src/app/step_adjustments.rs", "show", 113),
    ("src/app/step_tree/dialog.rs", "show_step_dialog", 107),
    ("src/editing/extrude.rs", "commands_to_extrude_onto", 118),
    ("src/editing/step_adjustments.rs", "carry_out", 130),
    ("src/editing/step_marks.rs", "carry_out", 101),
    ("src/editing/step_opened.rs", "steps_of", 114),
    ("src/editing/step_relations.rs", "carry_out", 102),
    (
        "src/editing/templates/basics.rs",
        "improved_o_grid_dictionary",
        121,
    ),
    ("src/editing/templates/benchmarks.rs", "naca0012", 105),
    ("src/project/geometry.rs", "load_entry", 125),
    (
        "src/project/step_comments/adjustments.rs",
        "adjustment",
        138,
    ),
    ("src/project/step_comments/builds.rs", "build", 123),
    ("src/project/step_comments/builds.rs", "build_action", 101),
    ("src/project/step_comments/marks.rs", "mark", 109),
    ("src/project/step_comments/reader.rs", "transform", 117),
    ("src/project/step_comments/relations.rs", "differences", 125),
    ("src/viewport/gizmos/ball.rs", "show_view_ball", 101),
    ("src/viewport/gizmos/cube.rs", "show_view_cube", 103),
    ("src/viewport/gizmos/transform.rs", "draw", 109),
];

/// Files that are longer: lists of menu entries, scenes and the texts of the user documents.
const LONGER_FILES: &[(&str, usize)] = &[
    ("src/app/screenshots/scenes.rs", 1898),
    ("src/input/shortcuts/entries.rs", 822),
    ("src/user_docs.rs", 842),
];

/// Folders that are not measured.
const LEFT_OUT: [&str; 1] = ["crates/step/"];

/// The source files of the program and its crates, by their path from the repository's root;
/// files of tests left out.
fn sources() -> Vec<(String, String)> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut pending: Vec<PathBuf> = vec![root.join("src")];
    for entry in fs::read_dir(root.join("crates")).expect("the crates") {
        pending.push(entry.expect("a crate").path().join("src"));
    }
    let mut found = Vec::new();
    while let Some(folder) = pending.pop() {
        for entry in fs::read_dir(&folder).expect("a readable source folder") {
            let path = entry.expect("a readable entry").path();
            let name = (path.strip_prefix(root).expect("below the root"))
                .to_string_lossy()
                .replace('\\', "/");
            if name.contains("/tests") || LEFT_OUT.iter().any(|folder| name.starts_with(folder)) {
                continue;
            }
            if path.is_dir() {
                pending.push(path);
            } else if name.ends_with(".rs") {
                found.push((name, fs::read_to_string(&path).expect("a readable file")));
            }
        }
    }
    found.sort();
    found
}

/// The code of `source` with comments, strings and characters blanked out, line for line, up to
/// its test module.
fn bare_code(source: &str) -> Vec<char> {
    let chars: Vec<char> = source.chars().collect();
    let is_at = |i: usize, text: &str| {
        (text.chars().enumerate()).all(|(k, c)| chars.get(i + k) == Some(&c))
    };
    let mut code = Vec::with_capacity(chars.len());
    let mut i = 0;
    while i < chars.len() {
        let end = if is_at(i, "//") {
            (i..chars.len()).find(|j| chars[*j] == '\n')
        } else if is_at(i, "/*") {
            (i..chars.len()).find(|j| is_at(*j, "*/")).map(|j| j + 2)
        } else if let Some((start, hashes)) = raw_string(&chars, i) {
            let close = format!("\"{}", "#".repeat(hashes));
            (start..chars.len())
                .find(|j| is_at(*j, &close))
                .map(|j| j + close.len())
        } else if chars[i] == '"' {
            let mut j = i + 1;
            while j < chars.len() && chars[j] != '"' {
                j += if chars[j] == '\\' { 2 } else { 1 };
            }
            Some(j + 1)
        } else if chars[i] == '\'' && is_at(i + 1, "\\") {
            (i + 3..chars.len())
                .find(|j| chars[*j] == '\'')
                .map(|j| j + 1)
        } else if chars[i] == '\'' && chars.get(i + 2) == Some(&'\'') {
            Some(i + 3)
        } else {
            code.push(chars[i]);
            i += 1;
            continue;
        };
        let end = end.unwrap_or(chars.len()).min(chars.len());
        code.extend(
            chars[i..end]
                .iter()
                .map(|c| if *c == '\n' { '\n' } else { ' ' }),
        );
        i = end;
    }
    let text: String = code.iter().collect();
    // A test module in a file of its own is not the end of this one.
    let has_body = |at: usize| (text[at..].lines().nth(1)).is_some_and(|line| line.ends_with('{'));
    let tests = (text.match_indices("#[cfg(test)]\nmod ")).find(|(at, _)| has_body(*at));
    tests.map_or(code, |(at, _)| text[..at].chars().collect())
}

/// If a raw string starts at `i`: where its text starts, and how many `#` close it.
fn raw_string(chars: &[char], i: usize) -> Option<(usize, usize)> {
    let is_in_word = i > 0 && (chars[i - 1].is_alphanumeric() || chars[i - 1] == '_');
    let after_b = i + usize::from(chars[i] == 'b');
    if is_in_word || chars.get(after_b) != Some(&'r') {
        return None;
    }
    let rest = &chars[after_b + 1..];
    let n = rest.iter().take_while(|c| **c == '#').count();
    (rest.get(n) == Some(&'"')).then_some((after_b + n + 2, n))
}

/// A function as it is measured.
#[derive(Debug)]
struct Function {
    name: String,
    n_lines: usize,
    nesting: usize,
    n_parameters: usize,
}

/// Every function with a body in `code`.
fn functions(code: &[char]) -> Vec<Function> {
    let is_word = |c: char| c.is_alphanumeric() || c == '_';
    let mut found = Vec::new();
    for at in 0..code.len().saturating_sub(3) {
        let starts =
            code[at..].starts_with(&['f', 'n', ' ']) && (at == 0 || !is_word(code[at - 1]));
        if !starts {
            continue;
        }
        let name: String = (code[at + 3..].iter().copied())
            .take_while(|c| is_word(*c))
            .collect();
        if name.is_empty() {
            continue;
        }
        let Some((n_parameters, end)) = parameters(code, at + 3 + name.chars().count()) else {
            continue;
        };
        let Some(open) = (end..code.len()).find(|i| matches!(code[*i], '{' | ';')) else {
            continue;
        };
        if code[open] == ';' {
            continue;
        }
        let (mut depth, mut deepest, mut close) = (0, 0, open);
        for (i, c) in code.iter().enumerate().skip(open) {
            match c {
                '{' => depth += 1,
                '}' => depth -= 1,
                _ => continue,
            }
            deepest = deepest.max(depth);
            if depth == 0 {
                close = i;
                break;
            }
        }
        found.push(Function {
            name,
            n_lines: code[at..close].iter().filter(|c| **c == '\n').count() + 1,
            nesting: deepest - 1,
            n_parameters,
        });
    }
    found
}

/// How many parameters the function has whose name ends at `i` (`self` not counted), and where
/// their list ends.
fn parameters(code: &[char], mut i: usize) -> Option<(usize, usize)> {
    let is_arrow = |i: usize| code[i] == '>' && code[i - 1] == '-';
    if code.get(i) == Some(&'<') {
        let mut depth = 0;
        loop {
            match code.get(i)? {
                '<' => depth += 1,
                '>' if !is_arrow(i) => depth -= 1,
                _ => {}
            }
            i += 1;
            if depth == 0 {
                break;
            }
        }
    }
    if code.get(i) != Some(&'(') {
        return None;
    }
    let (mut brackets, mut angles) = (0, 0);
    let mut lists = vec![String::new()];
    loop {
        let c = *code.get(i)?;
        match c {
            '(' | '[' | '{' => brackets += 1,
            ')' | ']' | '}' => brackets -= 1,
            '<' => angles += 1,
            '>' if !is_arrow(i) => angles -= 1,
            _ => {}
        }
        i += 1;
        if brackets == 0 {
            break;
        }
        if c == ',' && brackets == 1 && angles == 0 {
            lists.push(String::new());
        } else {
            lists.last_mut()?.push(c);
        }
    }
    let n = (lists.iter().map(|text| text.trim_start_matches('(').trim()))
        .filter(|text| !text.is_empty() && !is_self(text))
        .count();
    Some((n, i))
}

/// True for `self` in one of its forms.
fn is_self(parameter: &str) -> bool {
    parameter.split_whitespace().next_back() == Some("self") || parameter == "&self"
}

#[test]
fn functions_keep_the_limits() {
    let mut problems = Vec::new();
    let mut is_needed = vec![false; LONGER_FUNCTIONS.len()];
    for (file, source) in sources() {
        for function in functions(&bare_code(&source)) {
            let Function {
                name,
                n_lines,
                nesting,
                n_parameters,
            } = function;
            if nesting > MOST_NESTING {
                problems.push(format!("{file}: {name} is nested {nesting} deep"));
            }
            if n_parameters > MOST_PARAMETERS {
                problems.push(format!("{file}: {name} takes {n_parameters} parameters"));
            }
            if n_lines <= MOST_LINES {
                continue;
            }
            let listed = (LONGER_FUNCTIONS.iter()).position(|(f, n, _)| *f == file && *n == name);
            if let Some(i) = listed {
                is_needed[i] = true;
            }
            let most = listed.map_or(MOST_LINES, |i| LONGER_FUNCTIONS[i].2);
            if n_lines > most {
                problems.push(format!(
                    "{file}: {name} has {n_lines} lines, at most {most}"
                ));
            }
        }
    }
    for ((file, name, _), _) in (LONGER_FUNCTIONS.iter().zip(is_needed)).filter(|(_, n)| !n) {
        problems.push(format!(
            "{file}: {name} keeps the limit; take it off the list"
        ));
    }
    assert!(problems.is_empty(), "{problems:#?}");
}

#[test]
fn files_keep_the_limit() {
    let mut problems = Vec::new();
    for (file, source) in sources() {
        let n_lines = bare_code(&source).iter().filter(|c| **c == '\n').count();
        let listed = LONGER_FILES.iter().find(|(name, _)| *name == file);
        let most = listed.map_or(MOST_LINES_OF_A_FILE, |(_, most)| *most);
        if n_lines > most {
            problems.push(format!("{file} has {n_lines} lines, at most {most}"));
        }
        if listed.is_some() && n_lines <= MOST_LINES_OF_A_FILE {
            problems.push(format!("{file} keeps the limit; take it off the list"));
        }
    }
    assert!(problems.is_empty(), "{problems:#?}");
}

#[test]
fn functions_are_measured_as_written() {
    let source = "/// fn not_one() {\nimpl A {\n    fn a<T: Fn(u8) -> u8>(&mut self, x: Vec<(u8, u8)>, \
        y: T,) -> u8 {\n        if x { let s = \"}{ // \\\" {\"; }\n    '{'; r#\"}\"}\"#\n    }\n}\n\
        fn b();\n#[cfg(test)]\nmod tests {\n    fn c() {}\n}\n";
    let found = functions(&bare_code(source));
    assert_eq!(found.len(), 1, "{found:?}");
    assert_eq!(found[0].name, "a");
    assert_eq!(
        (found[0].n_lines, found[0].nesting, found[0].n_parameters),
        (4, 1, 2)
    );
}
