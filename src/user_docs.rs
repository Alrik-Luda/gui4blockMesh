//! The user documentation generated from the help texts.
//!
//! Four pages per language are written from `crates/text_src` by the tests here, into the
//! language's folder of `docs/user` (`docs/user/en`, `docs/user/de`), the way `keys.md` is
//! written from the keymap:
//!
//! - `tools.md`: per section of [`SECTIONS`], the first paragraph of each window's body,
//!   a table of the section's commands (label, keys, tip), what its tools need and its
//!   pictures;
//! - `reference.md`: the full body of every window and command, in the same order;
//! - `glossary.md`: every glossary entry, by title;
//! - `reports.md`: every report explanation, by family.
//!
//! Help links become markdown links to the page and anchor that hold their target, and a
//! command link without words becomes the command's label and default key, as the Help
//! window shows it. Run with `GUI4BLOCKMESH_UPDATE_DOCS=1` to rewrite the pages; otherwise
//! the tests fail when a page is out of date. Further tests check that the outline covers
//! every window and command once, that every picture is used, and that the hand-written
//! pages link only to anchors that exist.

mod outline;

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use text_src::{HelpId, HelpMessage, HelpPiece, LabelId, Language, labels};

use self::outline::{NOT_OPTIONS, OPTIONS, SECTIONS, Section, Shown};
use crate::input::keymap::Keymap;
use crate::input::shortcuts::{MENU_ENTRIES, MenuEntry};
use crate::ui::help::{report_family, report_family_label};

/// Set to `1` to rewrite the generated pages instead of checking them.
const UPDATE_VARIABLE: &str = "GUI4BLOCKMESH_UPDATE_DOCS";

/// The folder of the user documentation, relative to the package root.
const USER_DOCS: &str = "docs/user";

/// The family of the pictures' captions; they are looked up by the picture's name.
const CAPTIONS: &str = "labels.user_docs.picture";

/// The folder of the pictures, relative to [`USER_DOCS`].
const IMAGES: &str = "images";

/// The folders of the pictures in [`IMAGES`]: the tools' pictures, used by `tools.md` and
/// the getting-started page, and the workflows' step pictures, named
/// `<workflow>-<index>-<operation>.png`.
const IMAGE_FOLDERS: [&str; 4] = ["tools", "workflow", "de/tools", "de/workflow"];

/// A generated page, which decides how links are written.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Page {
    /// `tools.md`.
    Tools,
    /// `reference.md`.
    Reference,
    /// `glossary.md`.
    Glossary,
    /// `reports.md`.
    Reports,
}

impl Page {
    /// Every generated page.
    const ALL: [Page; 4] = [Page::Tools, Page::Reference, Page::Glossary, Page::Reports];

    /// Its file name in a language folder of `docs/user`.
    fn file_name(self) -> &'static str {
        match self {
            Page::Tools => "tools.md",
            Page::Reference => "reference.md",
            Page::Glossary => "glossary.md",
            Page::Reports => "reports.md",
        }
    }

    /// Its text in `lang`, as generated now.
    fn text(self, lang: Language) -> String {
        match self {
            Page::Tools => tools_page(lang),
            Page::Reference => reference_page(lang),
            Page::Glossary => glossary_page(lang),
            Page::Reports => reports_page(lang),
        }
    }
}

/// Where a piece of text goes: the page, which decides how links are written, and the
/// language it is written in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Here {
    /// The page.
    page: Page,
    /// The language of the page.
    lang: Language,
}

/// The path of `file` in the user docs.
fn user_docs_path(file: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join(USER_DOCS)
        .join(file)
}

/// The path of `file` among the pages in `lang`, which live in a folder named by its code
/// (`docs/user/en`, `docs/user/de`).
fn language_path(file: &str, lang: Language) -> PathBuf {
    user_docs_path(lang.code()).join(file)
}

/// The pictures as a page in `lang` links them, from its language folder.
fn images_link(lang: Language) -> String {
    let own = if lang == Language::German { "/de" } else { "" };
    format!("../{IMAGES}{own}")
}

/// The menu entry of the command with id `id` (`view.fit`).
fn command_entry(id: &str) -> &'static MenuEntry {
    MENU_ENTRIES
        .iter()
        .find(|entry| entry.id == id)
        .unwrap_or_else(|| panic!("no command `{id}`"))
}

/// The anchor of a help entry: its key without `help.`, dots as dashes
/// (`command-view-fit`, `glossary-block`, `edit_block-window`).
fn anchor_of(id: HelpId) -> String {
    id.key()
        .strip_prefix("help.")
        .unwrap_or(id.key())
        .replace('.', "-")
}

/// The body of `id` with no values filled in, if it has one. The texts hold one paragraph
/// (or list item) per line.
fn body_of(id: HelpId, lang: Language) -> Option<String> {
    HelpMessage::new(id).full_in(lang)
}

/// A body as markdown on `here`: its paragraphs separated by blank lines.
fn body_markdown(body: &str, here: Here) -> String {
    body.lines()
        .filter(|line| !line.trim().is_empty())
        .map(|line| markdown(line, here))
        .collect::<Vec<_>>()
        .join("\n\n")
}

/// The page that shows `id` in full, if any: widgets without a body have none.
fn page_of(id: HelpId) -> Option<Page> {
    let key = id.key();
    if key.starts_with("help.glossary.") {
        Some(Page::Glossary)
    } else if key.starts_with("help.report.") {
        Some(Page::Reports)
    } else if key.starts_with("help.command.") || body_of(id, Language::English).is_some() {
        Some(Page::Reference)
    } else {
        None
    }
}

/// A markdown link from `here` to the entry `id`, shown as `words`; the words alone where
/// no page shows the entry.
fn link_to(id: HelpId, words: &str, here: Here) -> String {
    match page_of(id) {
        Some(page) if page == here.page => format!("[{words}](#{})", anchor_of(id)),
        Some(page) => format!("[{words}]({}#{})", page.file_name(), anchor_of(id)),
        None => words.to_string(),
    }
}

/// The default keys of `entry`, as code, joined; empty if it has none.
fn keys_text(entry: &MenuEntry) -> String {
    Keymap::default()
        .keys_of(entry.action)
        .map(|chord| format!("`{}`", chord.to_text()))
        .collect::<Vec<_>>()
        .join(", ")
}

/// The words of a command link without words: its label, linked, and its first key.
fn command_link(id: HelpId, here: Here) -> String {
    let Some(entry) = MenuEntry::of_help(id) else {
        return text_src::tip_in(id, here.lang).to_string();
    };
    let label = text_src::label_in(entry.menu_path.1, here.lang);
    let first_key = Keymap::default()
        .keys_of(entry.action)
        .next()
        .map(|chord| chord.to_text());
    let link = link_to(id, label, here);
    match first_key {
        Some(key) => format!("{link} (`{key}`)"),
        None => link,
    }
}

/// A hint or body as markdown on `here`: links as markdown links.
fn markdown(text: &str, here: Here) -> String {
    text_src::help_pieces(text)
        .into_iter()
        .map(|piece| match piece {
            HelpPiece::Words(words) => words.to_string(),
            HelpPiece::Link {
                target,
                words: Some(words),
            } => link_to(target, words, here),
            HelpPiece::Link {
                target,
                words: None,
            } => command_link(target, here),
        })
        .collect()
}

/// An anchor line for `id`, to stand before its heading.
fn anchor_line(id: HelpId) -> String {
    format!("<a id=\"{}\"></a>\n", anchor_of(id))
}

/// The heading of a window entry: its title.
fn window_title(id: HelpId, lang: Language) -> &'static str {
    text_src::title_in(id, lang).unwrap_or_else(|| panic!("the window `{}` has no title", id.key()))
}

/// The start of every generated page: title, version, the note that it is generated, and
/// its introduction.
fn page_start(title: LabelId, intro: LabelId, lang: Language) -> String {
    format!(
        "# {title}\n\n_{generated_for} {version}_\n\n\
         <!-- Generated from the help texts by a test (src/user_docs.rs); do not edit by hand.\n\
         Rewrite with `GUI4BLOCKMESH_UPDATE_DOCS=1 cargo test -p gui4blockmesh user_docs`. -->\n\n\
         {intro}\n",
        title = text_src::label_in(title, lang),
        generated_for = text_src::label_in(labels::user_docs::GENERATED_FOR, lang),
        version = env!("CARGO_PKG_VERSION"),
        intro = text_src::label_in(intro, lang),
    )
}

/// `tools.md`: per section, the opening of each window's body, the commands as a table, and
/// the pictures.
fn tools_page(lang: Language) -> String {
    let here = Here {
        page: Page::Tools,
        lang,
    };
    let mut text = page_start(
        labels::user_docs::TOOLS_TITLE,
        labels::user_docs::TOOLS_INTRO,
        lang,
    );
    for section in SECTIONS {
        text.push_str(&format!(
            "\n## {}\n",
            text_src::label_in(section.heading, lang)
        ));
        if let Some(intro) = section.intro {
            text.push_str(&format!("\n{}\n", text_src::label_in(intro, lang)));
        }
        for &window in section.windows {
            let body = body_of(window, lang).expect("a window in the outline has a body");
            let opening = body.lines().next().unwrap_or_default();
            text.push_str(&format!(
                "\n### {}\n\n{} {}\n",
                window_title(window, lang),
                markdown(opening, here),
                link_to(
                    window,
                    text_src::label_in(labels::user_docs::MORE, lang),
                    here
                ),
            ));
            text.push_str(&options_list(window, here));
        }
        if !section.commands.is_empty() {
            text.push_str(&format!(
                "\n### {}\n",
                text_src::label_in(labels::user_docs::COMMANDS, lang)
            ));
            text.push_str(&format!(
                "\n| {} | {} | {} |\n|---|---|---|\n",
                text_src::label_in(labels::user_docs::COMMAND, lang),
                text_src::label_in(labels::user_docs::KEYS, lang),
                text_src::label_in(labels::user_docs::DOES, lang),
            ));
            for &command in section.commands {
                let entry = command_entry(command);
                let id = entry.help_id();
                let keys = keys_text(entry);
                text.push_str(&format!(
                    "| {} | {} | {} |\n",
                    link_to(id, &menu_name(entry, lang), here).replace('|', "\\|"),
                    if keys.is_empty() {
                        "–".to_string()
                    } else {
                        keys
                    },
                    text_src::tip_in(id, lang).replace('|', "\\|"),
                ));
            }
        }
        text.push_str(&needs_table(section, here));
        for &picture in section.pictures {
            text.push_str(&format!(
                "\n![{}]({}/tools/{picture}.png)\n",
                caption_of(picture, lang),
                images_link(lang),
            ));
        }
    }
    text
}

/// What each tool of `section` needs, as a table under a subheading; nothing if none says so.
fn needs_table(section: &Section, here: Here) -> String {
    let lang = here.lang;
    let windows = (section.windows.iter()).map(|id| (*id, window_title(*id, lang).to_string()));
    let commands = section.commands.iter().map(|command| {
        let entry = command_entry(command);
        (entry.help_id(), menu_name(entry, lang))
    });
    let rows: Vec<String> = (windows.chain(commands))
        .filter_map(|(id, name)| {
            let needs = markdown(text_src::needs_in(id, lang)?, here).replace('|', "\\|");
            Some(format!("| {} | {needs} |\n", link_to(id, &name, here)))
        })
        .collect();
    if rows.is_empty() {
        return String::new();
    }
    let label = |id: LabelId| text_src::label_in(id, lang);
    format!(
        "\n### {}\n\n| {} | {} |\n|---|---|\n{}",
        label(labels::user_docs::NEEDS_HEADING),
        label(labels::user_docs::TOOL),
        label(labels::user_docs::NEEDS),
        rows.concat()
    )
}

/// The needs of `id` as a paragraph of the reference, or nothing.
fn needs_paragraph(id: HelpId, here: Here) -> String {
    text_src::needs_in(id, here.lang).map_or_else(String::new, |needs| {
        let name = text_src::label_in(labels::user_docs::NEEDS, here.lang);
        format!("\n**{name}:** {}\n", markdown(needs, here))
    })
}

/// The options of `window` as an indented list under a subheading, or nothing if it has none:
/// each control by its name, its tip, and its hint below it.
fn options_list(window: HelpId, here: Here) -> String {
    let lang = here.lang;
    let Some((_, options)) = OPTIONS.iter().find(|(id, _)| *id == window) else {
        return String::new();
    };
    let mut text = format!(
        "\n#### {}\n\n",
        text_src::label_in(labels::user_docs::OPTIONS, lang)
    );
    for &(option, shown) in *options {
        let name = match shown {
            Shown::Label(label) => text_src::label_in(label, lang),
            Shown::Title => text_src::title_in(option, lang)
                .unwrap_or_else(|| panic!("the option `{}` has no title", option.key())),
        };
        let name = name.trim_end_matches(':').trim();
        text.push_str(&format!(
            "- **{name}**: {}\n",
            markdown(text_src::tip_in(option, lang), here)
        ));
        if let Some(hint) = text_src::hint_in(option, lang) {
            text.push_str(&format!("\n  {}\n\n", markdown(hint, here)));
        }
    }
    format!("{}\n", text.trim_end())
}

/// The name of a command as its menu shows it: the submenu first, and "keys only" for a
/// command with no menu item.
fn menu_name(entry: &MenuEntry, lang: Language) -> String {
    let mut name = match entry.submenu {
        Some(submenu) => format!(
            "{} > {}",
            text_src::label_in(submenu, lang),
            text_src::label_in(entry.menu_path.1, lang)
        ),
        None => text_src::label_in(entry.menu_path.1, lang).to_string(),
    };
    if !entry.is_listed {
        name.push_str(&format!(
            " ({})",
            text_src::label_in(labels::user_docs::KEYS_ONLY, lang)
        ));
    }
    name
}

/// The caption of `picture`, from `labels::user_docs`.
fn caption_of(picture: &str, lang: Language) -> &'static str {
    let key = format!("{CAPTIONS}.{}", picture.replace('-', "_"));
    let id = LabelId::from_key(&key).unwrap_or_else(|| panic!("no caption `{key}`"));
    text_src::label_in(id, lang)
}

/// `reference.md`: every window and command in full, in the order of the sections.
fn reference_page(lang: Language) -> String {
    let here = Here {
        page: Page::Reference,
        lang,
    };
    let mut text = page_start(
        labels::user_docs::REFERENCE_TITLE,
        labels::user_docs::REFERENCE_INTRO,
        lang,
    );
    for section in SECTIONS {
        text.push_str(&format!(
            "\n## {}\n",
            text_src::label_in(section.heading, lang)
        ));
        for &window in section.windows {
            text.push_str(&format!(
                "\n{}### {}\n\n_{}_\n\n{}\n",
                anchor_line(window),
                window_title(window, lang),
                text_src::tip_in(window, lang),
                body_markdown(&body_of(window, lang).expect("a body"), here),
            ));
            text.push_str(&needs_paragraph(window, here));
        }
        for &command in section.commands {
            let entry = command_entry(command);
            let id = entry.help_id();
            let keys = keys_text(entry);
            let menu = format!(
                "{}: {} > {}",
                text_src::label_in(labels::user_docs::MENU_LINE, lang),
                text_src::label_in(entry.menu_path.0, lang),
                menu_name(entry, lang),
            );
            let place = if keys.is_empty() {
                menu
            } else {
                format!(
                    "{menu} · {}: {keys}",
                    text_src::label_in(labels::user_docs::KEYS, lang)
                )
            };
            text.push_str(&format!(
                "\n{}### {}\n\n_{}_ \\\n{place}\n\n{}\n",
                anchor_line(id),
                text_src::label_in(entry.menu_path.1, lang),
                text_src::tip_in(id, lang),
                body_markdown(&body_of(id, lang).expect("every command has a body"), here),
            ));
            text.push_str(&needs_paragraph(id, here));
        }
    }
    text
}

/// `glossary.md`: every glossary entry, alphabetically by title.
fn glossary_page(lang: Language) -> String {
    let here = Here {
        page: Page::Glossary,
        lang,
    };
    let mut text = page_start(
        labels::user_docs::GLOSSARY_TITLE,
        labels::user_docs::GLOSSARY_INTRO,
        lang,
    );
    let mut terms: Vec<(&str, HelpId)> = HelpId::all_in("help.glossary")
        .into_iter()
        .map(|id| (text_src::title_in(id, lang).expect("a glossary title"), id))
        .collect();
    terms.sort_by_key(|(title, _)| title.to_lowercase());
    for (title, id) in terms {
        text.push_str(&format!(
            "\n{}## {title}\n\n_{}_\n\n{}\n",
            anchor_line(id),
            text_src::tip_in(id, lang),
            body_markdown(&body_of(id, lang).expect("a glossary body"), here),
        ));
    }
    text
}

/// `reports.md`: every report explanation, by family in the order of the Help window.
fn reports_page(lang: Language) -> String {
    let here = Here {
        page: Page::Reports,
        lang,
    };
    let mut text = page_start(
        labels::user_docs::REPORTS_TITLE,
        labels::user_docs::REPORTS_INTRO,
        lang,
    );
    let explanations = HelpId::all_in("help.report");
    let mut families: Vec<&str> = explanations.iter().map(|id| report_family(*id)).collect();
    families.dedup();
    for family in families {
        text.push_str(&format!(
            "\n## {}\n",
            text_src::label_in(report_family_label(family), lang)
        ));
        for &id in explanations
            .iter()
            .filter(|id| report_family(**id) == family)
        {
            let Some(body) = body_of(id, lang) else {
                continue;
            };
            text.push_str(&format!(
                "\n{}### {}\n\n{}\n",
                anchor_line(id),
                HelpMessage::new(id).tip_in(lang),
                body_markdown(&body, here),
            ));
        }
    }
    text
}

/// Every page of the user docs with its text: the generated ones as generated now (so the
/// checks don't depend on the order the tests run in), the others as on disk.
fn every_page(lang: Language) -> Vec<(String, String)> {
    let mut pages = Vec::new();
    let folder = language_path("", lang);
    for entry in std::fs::read_dir(&folder).into_iter().flatten().flatten() {
        let path = entry.path();
        if !path.extension().is_some_and(|e| e == "md") {
            continue;
        }
        let file = entry.file_name().to_string_lossy().to_string();
        let text = match Page::ALL.iter().find(|page| page.file_name() == file) {
            Some(page) => page.text(lang),
            None => std::fs::read_to_string(&path).unwrap(),
        };
        pages.push((file, text));
    }
    for page in Page::ALL {
        if !pages.iter().any(|(file, _)| file == page.file_name()) {
            pages.push((page.file_name().to_string(), page.text(lang)));
        }
    }
    pages
}

/// The anchors a markdown page offers: explicit `<a id>` ones, and GitHub's slugs of its
/// headings.
fn anchors_in(text: &str) -> BTreeSet<String> {
    let mut anchors = BTreeSet::new();
    for line in text.lines() {
        if let Some(rest) = line.strip_prefix("<a id=\"")
            && let Some(end) = rest.find('"')
        {
            anchors.insert(rest[..end].to_string());
        }
        let heading = line.trim_start_matches('#');
        if heading.len() < line.len() && heading.starts_with(' ') {
            anchors.insert(slug_of(heading.trim()));
        }
    }
    anchors
}

/// GitHub's anchor for a heading: lower case, spaces as dashes, other punctuation dropped.
fn slug_of(heading: &str) -> String {
    heading
        .to_lowercase()
        .chars()
        .filter_map(|c| match c {
            ' ' => Some('-'),
            c if c.is_alphanumeric() || c == '-' || c == '_' => Some(c),
            _ => None,
        })
        .collect()
}

/// Every markdown page `text` links to without an anchor and not on the web
/// (`[…](keys.md)`, `[…](../workflows.md)`), as written.
fn linked_files(text: &str) -> Vec<String> {
    text.split("](")
        .skip(1)
        .filter_map(|rest| rest.split(')').next())
        .filter(|target| {
            target.ends_with(".md") && !target.contains('#') && !target.starts_with("http")
        })
        .map(str::to_string)
        .collect()
}

/// The `(file, anchor)` of every link in `text` to another page of the user docs with an
/// anchor (`[…](tools.md#the-view)`); `file` is empty for a link within the page.
fn anchored_links(text: &str) -> Vec<(String, String)> {
    let mut links = Vec::new();
    let mut rest = text;
    while let Some(start) = rest.find("](") {
        rest = &rest[start + 2..];
        let Some(end) = rest.find(')') else {
            break;
        };
        let target = &rest[..end];
        if let Some((file, anchor)) = target.split_once('#')
            && !file.contains('/')
            && !file.starts_with("http")
        {
            links.push((file.to_string(), anchor.to_string()));
        }
    }
    links
}

/// Every tool says what it needs, in every language.
#[test]
fn every_tool_says_what_it_needs() {
    // Switches and ways to a window that say nothing of their own.
    const NO_TOOLS: [&str; 3] = [
        "help.command.create.join_automatically",
        "help.command.mesh.edit_element",
        "help.command.mesh.relations",
    ];
    for key in text_src::all_keys() {
        let Some(id) = HelpId::from_key(key) else {
            continue;
        };
        let is_tool = (key.starts_with("help.command.create.")
            || key.starts_with("help.command.mesh."))
            && !NO_TOOLS.contains(&key);
        let needs = text_src::needs_in(id, Language::English);
        assert!(
            needs.is_some() || !is_tool,
            "`{key}` does not say what it needs"
        );
        let in_german = text_src::needs_in(id, Language::German);
        assert_eq!(needs.is_some(), in_german.is_some(), "`{key}` in German");
    }
}

#[test]
fn the_outline_covers_every_window_and_command_once() {
    let mut commands = BTreeSet::new();
    let mut windows = BTreeSet::new();
    for section in SECTIONS {
        for &command in section.commands {
            command_entry(command);
            assert!(commands.insert(command), "`{command}` is listed twice");
        }
        for &window in section.windows {
            assert!(
                body_of(window, Language::English).is_some(),
                "`{}` has no body",
                window.key()
            );
            window_title(window, Language::English);
            assert!(
                windows.insert(window.key()),
                "`{}` is listed twice",
                window.key()
            );
        }
    }
    for entry in MENU_ENTRIES {
        assert!(
            commands.contains(entry.id),
            "the command `{}` is in no section of src/user_docs.rs",
            entry.id
        );
    }
    let windows_with_bodies: Vec<&str> = text_src::all_keys()
        .into_iter()
        .filter(|key| key.starts_with("help."))
        .filter(|key| {
            !key.starts_with("help.command.")
                && !key.starts_with("help.glossary.")
                && !key.starts_with("help.report.")
        })
        .filter(|key| {
            HelpId::from_key(key).is_some_and(|id| body_of(id, Language::English).is_some())
        })
        .collect();
    for key in windows_with_bodies {
        assert!(
            windows.contains(key),
            "`{key}` has a body but is in no section of src/user_docs.rs"
        );
    }
}

#[test]
fn every_option_is_listed_under_one_window() {
    let mut listed = BTreeSet::new();
    let windows: BTreeSet<&str> = SECTIONS
        .iter()
        .flat_map(|section| section.windows.iter().map(|id| id.key()))
        .collect();
    for (window, options) in OPTIONS {
        assert!(
            windows.contains(window.key()),
            "`{}` has options but is in no section",
            window.key()
        );
        for &(option, shown) in *options {
            assert!(
                listed.insert(option.key()),
                "the option `{}` is listed twice",
                option.key()
            );
            assert!(!option.takes_values(), "`{}` needs values", option.key());
            if let Shown::Title = shown {
                assert!(
                    text_src::title_in(option, Language::English).is_some(),
                    "the option `{}` needs a title",
                    option.key()
                );
            }
        }
    }
    for id in NOT_OPTIONS {
        assert!(listed.insert(id.key()), "`{}` is listed twice", id.key());
    }
    for key in text_src::all_keys() {
        let is_control = key.starts_with("help.")
            && !key.starts_with("help.command.")
            && !key.starts_with("help.glossary.")
            && !key.starts_with("help.report.")
            && HelpId::from_key(key).is_some_and(|id| body_of(id, Language::English).is_none());
        assert!(
            !is_control || listed.contains(key),
            "`{key}` is neither an option of a window in OPTIONS nor in NOT_OPTIONS \
             (src/user_docs.rs)"
        );
    }
}

#[test]
fn every_picture_is_used_and_every_picture_used_exists() {
    let mut used = BTreeSet::new();
    for lang in Language::ALL {
        for (file, text) in every_page(lang) {
            for piece in text.split(&format!("](../{IMAGES}/")).skip(1) {
                let name = piece.split(')').next().unwrap_or_default();
                assert!(
                    user_docs_path(IMAGES).join(name).exists(),
                    "{file} ({}) shows {name}, which does not exist",
                    lang.code()
                );
                used.insert(name.to_string());
            }
        }
    }
    let mut captioned = BTreeSet::new();
    for section in SECTIONS {
        for picture in section.pictures {
            for lang in Language::ALL {
                caption_of(picture, lang);
            }
            captioned.insert(format!("{CAPTIONS}.{}", picture.replace('-', "_")));
        }
    }
    for caption in LabelId::all_in(CAPTIONS) {
        assert!(
            captioned.contains(caption.key()),
            "the caption `{}` belongs to no picture of src/user_docs.rs",
            caption.key()
        );
    }
    for entry in std::fs::read_dir(user_docs_path(IMAGES)).unwrap().flatten() {
        let name = entry.file_name().to_string_lossy().to_string();
        // tests/doc_links.rs looks after the tutorials' own.
        let is_known = matches!(&*name, "tutorial" | "de") || IMAGE_FOLDERS.contains(&&*name);
        assert!(is_known, "{IMAGES}/{name} is not one of the folders");
    }
    for folder in IMAGE_FOLDERS {
        let path = user_docs_path(IMAGES).join(folder);
        for image in std::fs::read_dir(path).unwrap().flatten() {
            let name = format!("{folder}/{}", image.file_name().to_string_lossy());
            assert!(used.contains(&name), "{IMAGES}/{name} is used by no page");
        }
    }
}

#[test]
fn the_generated_user_docs_are_current() {
    let is_updating = std::env::var(UPDATE_VARIABLE).as_deref() == Ok("1");
    for lang in Language::ALL {
        for page in Page::ALL {
            let path = language_path(page.file_name(), lang);
            let expected = page.text(lang);
            if is_updating {
                std::fs::create_dir_all(path.parent().unwrap()).unwrap();
                std::fs::write(&path, &expected).unwrap();
            }
            let written = std::fs::read_to_string(&path).unwrap_or_default();
            assert!(
                written == expected,
                "{} is out of date; rewrite it with \
                 {UPDATE_VARIABLE}=1 cargo test -p gui4blockmesh user_docs",
                path.display()
            );
        }
    }
}

#[test]
fn links_between_the_user_docs_reach_an_anchor() {
    for lang in Language::ALL {
        links_reach_an_anchor_in(lang);
    }
}

/// Checks the links between the pages in `lang`, as
/// [`links_between_the_user_docs_reach_an_anchor`]; also that every link to a page without
/// an anchor (`[…](../workflows.md)`) reaches a file.
fn links_reach_an_anchor_in(lang: Language) {
    let pages = every_page(lang);
    let folder = language_path("", lang);
    for (source, text) in &pages {
        for file in linked_files(text) {
            assert!(
                folder.join(&file).exists(),
                "{}/{source} links to {file}, which does not exist",
                lang.code()
            );
        }
        for (file, anchor) in anchored_links(text) {
            let target = if file.is_empty() {
                Some(text)
            } else {
                pages.iter().find(|(name, _)| *name == file).map(|(_, t)| t)
            };
            assert!(
                target.is_some_and(|target| anchors_in(target).contains(&anchor)),
                "{source} links to {file}#{anchor}, which does not exist"
            );
        }
    }
}
