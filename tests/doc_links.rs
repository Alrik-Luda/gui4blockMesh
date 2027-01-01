//! The links of the hand-written and the generated pages: files and pictures that are there, and
//! tutorials that show the same pictures in every language, each in its own.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

/// Every markdown file below `folder`.
fn pages_below(folder: &Path) -> Vec<PathBuf> {
    let entries = std::fs::read_dir(folder)
        .unwrap()
        .map(|e| e.unwrap().path());
    entries
        .flat_map(|path| match path.is_dir() {
            true => pages_below(&path),
            false => vec![path],
        })
        .filter(|path| path.extension().is_some_and(|ending| ending == "md"))
        .collect()
}

/// The targets of the links and pictures of `text`, without their anchors; none of other sites.
fn targets(text: &str) -> Vec<String> {
    let parts = text.split("](").skip(1);
    parts
        .filter_map(|rest| rest.split(')').next())
        .map(|target| target.split('#').next().unwrap_or_default().to_string())
        .filter(|target| !target.is_empty() && !target.contains(':') && !target.contains(' '))
        .collect()
}

#[test]
fn links_lead_to_files_that_are_there() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut dead = Vec::new();
    for page in pages_below(&root.join("docs/user")) {
        let text = std::fs::read_to_string(&page).unwrap();
        for target in targets(&text) {
            if !page.parent().unwrap().join(&target).exists() {
                dead.push(format!(
                    "{}: {target}",
                    page.strip_prefix(root).unwrap().display()
                ));
            }
        }
    }
    assert!(dead.is_empty(), "{dead:#?}");
}

#[test]
fn german_pages_show_german_pictures_and_english_ones_english() {
    let user = Path::new(env!("CARGO_MANIFEST_DIR")).join("docs/user");
    for language in ["en", "de"] {
        for page in pages_below(&user.join(language)) {
            let text = std::fs::read_to_string(&page).unwrap();
            for target in targets(&text).iter().filter(|t| t.contains("images/")) {
                let is_german = target.contains("images/de/");
                assert_eq!(is_german, language == "de", "{}: {target}", page.display());
            }
        }
    }
}

#[test]
fn the_tutorials_show_every_picture_in_every_language() {
    let user = Path::new(env!("CARGO_MANIFEST_DIR")).join("docs/user");
    let names_in = |folder: &str| -> BTreeSet<String> {
        let files = std::fs::read_dir(user.join(folder)).unwrap();
        files
            .map(|entry| entry.unwrap().file_name().into_string().unwrap())
            .collect()
    };
    let taken = names_in("images/tutorial");
    assert_eq!(names_in("images/de/tutorial"), taken, "the German pictures");
    for (language, folder) in [("en", "images/tutorial/"), ("de", "images/de/tutorial/")] {
        let mut shown = BTreeSet::new();
        for page in pages_below(&user.join(language).join("tutorials")) {
            let text = std::fs::read_to_string(&page).unwrap();
            let pictures = targets(&text).into_iter();
            shown.extend(
                pictures.filter_map(|t| t.split_once(folder).map(|(_, name)| name.to_string())),
            );
        }
        assert_eq!(shown, taken, "the pictures of the tutorials in {language}");
    }
}
