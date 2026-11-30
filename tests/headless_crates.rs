//! Guards the rule that `crates/` stays free of GUI dependencies.

use std::fs;
use std::path::Path;

/// Collects every `.rs` and `Cargo.toml` file below `dir`.
fn collect_files(dir: &Path, found: &mut Vec<std::path::PathBuf>) {
    for entry in fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            collect_files(&path, found);
        } else if path.extension().is_some_and(|e| e == "rs")
            || path.file_name().is_some_and(|n| n == "Cargo.toml")
        {
            found.push(path);
        }
    }
}

#[test]
fn crates_do_not_mention_gui_toolkits() {
    let crates_dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("crates");
    let mut files = Vec::new();
    collect_files(&crates_dir, &mut files);
    assert!(!files.is_empty());
    for file in files {
        let text = fs::read_to_string(&file).unwrap();
        for banned in ["egui", "eframe", "wgpu", "winit"] {
            assert!(
                !text.contains(banned),
                "{} mentions {banned}",
                file.display()
            );
        }
    }
}
