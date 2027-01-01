//! Keeps every part of the program in its place: a part may use only the parts in lower
//! layers (or its own layer, where the layer says so), and the parts that must work without
//! a screen use no egui. The layers are the table in `docs/development.md`.
//!
//! The crates are checked by their `Cargo.toml`, the components under `src/` by the
//! `crate::…` paths their code names. Test code (files under `tests/`, `test_support.rs`,
//! and everything after a file's first `#[cfg(test)]`) may use anything.

use std::fs;
use std::path::{Path, PathBuf};

/// The crates from the bottom up: each may depend on those in lower layers only.
const CRATE_LAYERS: &[&[&str]] = &[
    &["text_src"],
    &["foam_dict", "geometry", "step"],
    &["foam_io", "mesh_model"],
    &["diagnostics", "project_storage"],
    &["dialects"],
    &["mesh_quality"],
];

/// The crates that read and write files.
const FILE_CRATES: &[&str] = &["foam_io", "project_storage"];

/// The components under `src/` from the bottom up, and whether the parts of a layer may use
/// one another. Every component may use every crate.
const COMPONENT_LAYERS: &[(&[&str], bool)] = &[
    (&["selection", "compatibility"], false),
    (&["editing"], false),
    (&["project"], false),
    // Drawing: the widgets of `ui` (help hovers, the overlay layout) serve the view and the
    // reports, and the status bar reads the scene, so they share a layer.
    (&["viewport", "ui", "reports", "input"], true),
    (&["app"], false),
];

/// Components that must work without a screen: no egui.
const HEADLESS: &[&str] = &["selection", "compatibility", "editing", "project"];

/// The layer of `name` among `layers`.
fn layer_of(layers: &[&[&str]], name: &str) -> Option<usize> {
    layers.iter().position(|layer| layer.contains(&name))
}

/// Every `.rs` file under `folder`, test files left out.
fn source_files(folder: &Path) -> Vec<PathBuf> {
    let mut files = Vec::new();
    let mut pending = vec![folder.to_path_buf()];
    while let Some(dir) = pending.pop() {
        for entry in fs::read_dir(&dir).unwrap().flatten() {
            let path = entry.path();
            let name = path.file_name().unwrap().to_string_lossy().to_string();
            if path.is_dir() {
                if name != "tests" && name != "screenshots" {
                    pending.push(path);
                }
            } else if name.ends_with(".rs") && name != "tests.rs" && name != "test_support.rs" {
                files.push(path);
            }
        }
    }
    files.sort();
    files
}

/// The code of `path` before its first `#[cfg(test)]`.
fn code_without_tests(path: &Path) -> String {
    let text = fs::read_to_string(path).unwrap();
    match text.find("#[cfg(test)]") {
        Some(at) => text[..at].to_string(),
        None => text,
    }
}

#[test]
fn every_crate_depends_only_on_crates_below_it_and_none_on_egui() {
    let mut problems = Vec::new();
    let all: Vec<&str> = CRATE_LAYERS
        .iter()
        .flat_map(|l| l.iter().copied())
        .collect();
    for name in &all {
        let manifest = fs::read_to_string(format!("crates/{name}/Cargo.toml")).unwrap();
        let own = layer_of(CRATE_LAYERS, name).unwrap();
        let dependencies = manifest
            .split("[dependencies]")
            .nth(1)
            .unwrap_or_default()
            .split("\n[")
            .next()
            .unwrap_or_default();
        for line in dependencies.lines() {
            let dependency = line.split('=').next().unwrap_or_default().trim();
            if dependency.contains("egui") || dependency.contains("eframe") {
                problems.push(format!("{name} depends on {dependency}"));
            }
            if let Some(layer) = layer_of(CRATE_LAYERS, dependency)
                && layer >= own
            {
                problems.push(format!("{name} depends on {dependency}, not below it"));
            }
        }
    }
    // Only these crates touch files; the others work on text and values.
    for name in all.iter().filter(|n| !FILE_CRATES.contains(n)) {
        for file in source_files(&Path::new("crates").join(name).join("src")) {
            if code_without_tests(&file).contains("std::fs") {
                problems.push(format!("{} touches files", file.display()));
            }
        }
    }
    // Every crate folder is in the table, so a new crate gets a place.
    for entry in fs::read_dir("crates").unwrap().flatten() {
        let name = entry.file_name().to_string_lossy().to_string();
        if !all.contains(&name.as_str()) {
            problems.push(format!("crates/{name} has no layer in CRATE_LAYERS"));
        }
    }
    assert!(problems.is_empty(), "{problems:#?}");
}

#[test]
fn every_component_uses_only_components_below_it() {
    let layers: Vec<&[&str]> = COMPONENT_LAYERS.iter().map(|(names, _)| *names).collect();
    let mut problems = Vec::new();
    for (index, (names, is_shared)) in COMPONENT_LAYERS.iter().enumerate() {
        for name in *names {
            for file in source_files(&Path::new("src").join(name)) {
                let code = code_without_tests(&file);
                for (offset, _) in code.match_indices("crate::") {
                    let used: String = code[offset + 7..]
                        .chars()
                        .take_while(|c| c.is_ascii_alphanumeric() || *c == '_')
                        .collect();
                    let Some(layer) = layer_of(&layers, &used) else {
                        continue;
                    };
                    let is_allowed =
                        layer < index || used == *name || (layer == index && *is_shared);
                    if !is_allowed {
                        problems.push(format!("{} uses crate::{used}", file.display()));
                    }
                }
                if HEADLESS.contains(name) && code.contains("egui") {
                    problems.push(format!("{} uses egui", file.display()));
                }
            }
        }
    }
    // Every component folder is in the table.
    for entry in fs::read_dir("src").unwrap().flatten() {
        let path = entry.path();
        let name = entry.file_name().to_string_lossy().to_string();
        // The binaries, and the tests that write the user documentation, are above them all.
        let is_component = path.is_dir() && !["bin", "user_docs"].contains(&name.as_str());
        if is_component && layer_of(&layers, &name).is_none() {
            problems.push(format!("src/{name} has no layer in COMPONENT_LAYERS"));
        }
    }
    problems.sort();
    problems.dedup();
    assert!(problems.is_empty(), "{problems:#?}");
}
