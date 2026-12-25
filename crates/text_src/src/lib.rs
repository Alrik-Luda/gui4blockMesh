//! Every text the gui4blockMesh interface shows, by id, in each language.
//!
//! The texts live in the language folders of this crate (`en/help`, `en/labels`,
//! `en/report`, `en/status`, later `de/…` alike), written once each. The build turns the
//! English entries into id constants, so code names a text by its id and a misspelt id does
//! not compile:
//!
//! ```
//! use text_src::{Message, help, labels, report};
//!
//! let tip_text = text_src::tip(help::welcome::REMOVE_RECENT);
//! let label_text = text_src::label(labels::welcome::REMOVE_RECENT);
//! let message_text = Message::new(report::create::BLOCK_EXISTS).resolve();
//! assert_eq!(message_text, "This block exists already.");
//! ```
//!
//! Texts are looked up in the language set with [`set_language`]; a text missing there is
//! shown in English. Values are filled in when a [`Message`] is resolved, so a message can be
//! kept (in a report list, an undo history) as its id and values and shown in whatever
//! language is set when it is drawn. Severity, colours and number formats are not decided
//! here.

mod links;
pub mod numbers;
mod template;

#[cfg(test)]
mod entry_file;

use std::fmt;
use std::sync::atomic::{AtomicUsize, Ordering};

/// One entry of a language table, as the build wrote it.
#[derive(Clone, Copy, Debug)]
pub(crate) struct RawEntry {
    /// The body: the text, or a help entry's full documentation; empty if there is none.
    pub(crate) body: &'static str,
    /// The fields (`tip`, `hint`, `needs`, `count`, `one`, `other`).
    pub(crate) fields: &'static [(&'static str, &'static str)],
}

impl RawEntry {
    /// The field `key`, if the entry has it.
    fn field(&self, key: &str) -> Option<&'static str> {
        self.fields.iter().find(|(k, _)| *k == key).map(|(_, v)| *v)
    }

    /// The template for `values`: the body, or for a plural entry `one` when the counting
    /// value is 1 and `other` otherwise.
    fn template(&self, values: &[(&'static str, String)]) -> &'static str {
        let Some(count_name) = self.field("count") else {
            return self.body;
        };
        let count = values
            .iter()
            .find(|(name, _)| *name == count_name)
            .and_then(|(_, value)| value.trim().parse::<f64>().ok());
        let form = if count == Some(1.0) { "one" } else { "other" };
        self.field(form).unwrap_or(self.body)
    }

    /// The names of the values the entry takes, sorted, each once.
    fn value_names(&self) -> Vec<&'static str> {
        let mut names: Vec<&'static str> = ["one", "other"]
            .into_iter()
            .filter_map(|key| self.field(key))
            .chain([self.body])
            .flat_map(template::placeholder_names)
            .chain(self.field("count"))
            .collect();
        names.sort_unstable();
        names.dedup();
        names
    }
}

include!(concat!(env!("OUT_DIR"), "/texts.rs"));

/// A language of the interface. A language exists once its folder does; text it lacks is
/// shown in English.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Language {
    /// English, the language the ids are defined in.
    #[default]
    English,
    /// German.
    German,
}

impl Language {
    /// Every language, in the order the preferences list them.
    pub const ALL: [Language; 2] = [Language::English, Language::German];

    /// The code of its folder and of the settings file, such as `en`.
    pub fn code(self) -> &'static str {
        match self {
            Language::English => "en",
            Language::German => "de",
        }
    }

    /// Its name in itself, as the language list shows it (never translated).
    pub fn native_name(self) -> &'static str {
        match self {
            Language::English => "English",
            Language::German => "Deutsch",
        }
    }

    /// The language with `code`, if there is one.
    pub fn from_code(code: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|l| l.code() == code)
    }
}

/// The language set now, as its index in [`Language::ALL`].
static CURRENT_LANGUAGE: AtomicUsize = AtomicUsize::new(0);

/// Sets the language every text is looked up in from now on.
pub fn set_language(language: Language) {
    let index = Language::ALL
        .iter()
        .position(|l| *l == language)
        .unwrap_or_default();
    CURRENT_LANGUAGE.store(index, Ordering::Relaxed);
}

/// The language texts are looked up in.
pub fn language() -> Language {
    Language::ALL
        .get(CURRENT_LANGUAGE.load(Ordering::Relaxed))
        .copied()
        .unwrap_or_default()
}

/// The entry `key` of `language`, if that language has it.
fn entry_in(language: Language, key: &str) -> Option<&'static RawEntry> {
    let table = table(language.code())?;
    table
        .binary_search_by_key(&key, |(k, _)| *k)
        .ok()
        .map(|index| &table[index].1)
}

/// The entry `key` in `language`, else in English.
fn entry(language: Language, key: &str) -> &'static RawEntry {
    entry_in(language, key)
        .or_else(|| entry_in(Language::English, key))
        .expect("every id is generated from an English entry")
}

/// The key of a generated id in the English table, if `key` names one there.
fn english_key(category: &str, key: &str) -> Option<&'static str> {
    key.strip_prefix(category)?.strip_prefix('.')?;
    let table = table(Language::English.code())?;
    let index = table.binary_search_by_key(&key, |(k, _)| *k).ok()?;
    Some(table[index].0)
}

/// Defines one id type.
macro_rules! id_type {
    ($(#[$doc:meta])* $name:ident, $category:literal) => {
        $(#[$doc])*
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
        pub struct $name(pub(crate) &'static str);

        impl $name {
            /// The stable key, such as `report.create.block_exists`, for storing the id.
            pub const fn key(self) -> &'static str {
                self.0
            }

            /// The id with the stored `key`, if it still exists.
            pub fn from_key(key: &str) -> Option<Self> {
                english_key($category, key).map(Self)
            }

            /// Every id of the family `family` (`help.glossary`), including deeper
            /// levels, in the order of their keys.
            pub fn all_in(family: &str) -> Vec<Self> {
                let prefix = format!("{family}.");
                all_keys()
                    .into_iter()
                    .filter(|key| key.starts_with(&prefix))
                    .map(Self)
                    .collect()
            }
        }
    };
}

id_type!(
    /// The id of a help text: the tip, hint and full documentation of one interaction.
    HelpId,
    "help"
);
id_type!(
    /// The id of a label: a menu item, button, heading or other fixed text.
    LabelId,
    "labels"
);
id_type!(
    /// The id of a report: a message of the reports panel or a pop-up notice.
    ReportId,
    "report"
);
id_type!(
    /// The id of a status text: status bar, progress, undo step names, window summaries.
    StatusId,
    "status"
);

impl HelpId {
    /// The command entry of the action with the stable id `action_id` (`view.front`), if
    /// there is one: `help::command::view::FRONT`.
    pub fn command(action_id: &str) -> Option<Self> {
        Self::from_key(&format!("help.command.{action_id}"))
    }

    /// The action id (`view.front`) if this is a command entry.
    pub fn action_id(self) -> Option<&'static str> {
        self.0.strip_prefix("help.command.")
    }

    /// The entry explaining the report with the stored key `report_key`
    /// (`report.check.inside_out_block` is explained by
    /// `help::report::check::INSIDE_OUT_BLOCK`), if it has one.
    pub fn explaining(report_key: &str) -> Option<Self> {
        report_key
            .starts_with("report.")
            .then(|| Self::from_key(&format!("help.{report_key}")))
            .flatten()
    }

    /// The stored key of the report this entry explains, if it is an explanation.
    pub fn explained_key(self) -> Option<&'static str> {
        self.0
            .strip_prefix("help.")
            .filter(|rest| rest.starts_with("report."))
    }

    /// Whether its texts take values, so that it must be shown as a [`HelpMessage`] with
    /// them.
    pub fn takes_values(self) -> bool {
        let found = entry(Language::English, self.0);
        found
            .fields
            .iter()
            .map(|(_, text)| *text)
            .chain(std::iter::once(found.body))
            .any(|text| !template::placeholder_names(text).is_empty())
    }
}

/// A piece of a hint or body, split for display: words, or a link to another help entry.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HelpPiece<'a> {
    /// Words shown as they are; `**bold**` and `` `code` `` are left for the display.
    Words(&'a str),
    /// A link to `target`, shown as `words`; `None` for a command link, which the display
    /// shows as the command's menu label and key.
    Link {
        /// The entry linked to.
        target: HelpId,
        /// The words to show, if given.
        words: Option<&'a str>,
    },
}

/// Splits a hint or body (as returned by [`hint`] and [`full`]) into words and links. The
/// build has checked every link, so a target that is not found (only possible in a value
/// filled in) is kept as words.
pub fn help_pieces(text: &str) -> Vec<HelpPiece<'_>> {
    links::link_pieces(text)
        .into_iter()
        .map(|piece| match piece {
            links::Piece::Words(words) => HelpPiece::Words(words),
            links::Piece::Link { path, words } => links::key_of_path(path)
                .and_then(|key| HelpId::from_key(&key))
                .map_or(HelpPiece::Words(words.unwrap_or(path)), |target| {
                    HelpPiece::Link { target, words }
                }),
        })
        .collect()
}

/// A hint or body with its links turned into their words, for places that show plain text
/// (a tooltip). `command_words` gives the words of a command link without words.
pub fn help_plain(text: &str, command_words: impl Fn(HelpId) -> String) -> String {
    help_pieces(text)
        .into_iter()
        .map(|piece| match piece {
            HelpPiece::Words(words) => words.to_string(),
            HelpPiece::Link {
                words: Some(words), ..
            } => words.to_string(),
            HelpPiece::Link {
                target,
                words: None,
            } => command_words(target),
        })
        .collect()
}

/// An id whose text is resolved as a [`Message`]: labels, reports and status texts.
pub trait TextId: Copy + fmt::Debug {
    /// The stable key of the id.
    fn key(self) -> &'static str;
}

impl TextId for LabelId {
    fn key(self) -> &'static str {
        self.0
    }
}

impl TextId for ReportId {
    fn key(self) -> &'static str {
        self.0
    }
}

impl TextId for StatusId {
    fn key(self) -> &'static str {
        self.0
    }
}

/// A value of a [`Message`]: words or a number given by the code, or another text that is
/// resolved together with the message, in the same language.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
enum Value {
    /// Given as it is shown: a name, a number, a path.
    Plain(String),
    /// Another text by its key, with its own values.
    Text {
        key: &'static str,
        values: Vec<(&'static str, Value)>,
    },
}

/// Sets the value `name` in `values` (replacing an earlier one).
fn set_value(values: &mut Vec<(&'static str, Value)>, name: &'static str, value: Value) {
    match values.iter_mut().find(|(n, _)| *n == name) {
        Some(slot) => slot.1 = value,
        None => values.push((name, value)),
    }
}

/// The text `key` in `language` (else English) with `values` filled in; nested texts are
/// resolved first, in the same language.
fn resolve_key(language: Language, key: &str, values: &[(&'static str, Value)]) -> String {
    let words: Vec<(&'static str, String)> = values
        .iter()
        .map(|(name, value)| {
            let text = match value {
                Value::Plain(text) => text.clone(),
                Value::Text { key, values } => resolve_key(language, key, values),
            };
            (*name, text)
        })
        .collect();
    let entry = entry(language, key);
    let filled = template::fill(entry.template(&words), |name| {
        words
            .iter()
            .find(|(n, _)| *n == name)
            .map(|(_, v)| v.as_str())
    });
    debug_assert!(
        filled.missing.is_empty(),
        "{key} was resolved without the values {:?}",
        filled.missing
    );
    filled.text
}

/// What is wrong with `values` against the English text `key` (and, nested, its values'
/// texts), in words; empty when they fit.
fn value_problems(key: &str, values: &[(&'static str, Value)]) -> Vec<String> {
    let expected = entry(Language::English, key).value_names();
    let mut found = Vec::new();
    for name in &expected {
        if !values.iter().any(|(n, _)| n == name) {
            found.push(format!("{key} lacks the value `{name}`"));
        }
    }
    for (name, value) in values {
        if !expected.contains(name) {
            found.push(format!("{key} takes no value `{name}`"));
        }
        if let Value::Text { key, values } = value {
            found.extend(value_problems(key, values));
        }
    }
    found
}

/// A text by its id with the values for its placeholders, turned into words only when
/// resolved.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Message<I> {
    id: I,
    values: Vec<(&'static str, Value)>,
}

impl<I: TextId> Message<I> {
    /// The text `id` with no values yet.
    pub fn new(id: I) -> Self {
        Self {
            id,
            values: Vec::new(),
        }
    }

    /// Adds the value for the placeholder `{name}` (replacing an earlier one).
    pub fn with(mut self, name: &'static str, value: impl fmt::Display) -> Self {
        set_value(&mut self.values, name, Value::Plain(value.to_string()));
        self
    }

    /// Adds another text as the value for `{name}`, resolved with this one in the same
    /// language: a counted phrase ("3 faces") or a reason inside a sentence.
    pub fn with_text<J: TextId>(mut self, name: &'static str, text: Message<J>) -> Self {
        let value = Value::Text {
            key: text.id.key(),
            values: text.values,
        };
        set_value(&mut self.values, name, value);
        self
    }

    /// Its id.
    pub fn id(&self) -> I {
        self.id
    }

    /// The text in the language set now.
    pub fn resolve(&self) -> String {
        self.resolve_in(language())
    }

    /// The text in `language` (else English). A placeholder without a value is left as
    /// `{name}`; debug builds stop on it, since every value must be given.
    pub fn resolve_in(&self, language: Language) -> String {
        resolve_key(language, self.id.key(), &self.values)
    }

    /// The text in English, for logs, crash reports and terminal output, which are never
    /// translated.
    pub fn english(&self) -> String {
        self.resolve_in(Language::English)
    }

    /// What is wrong with its values against the English text: values it lacks and values
    /// it does not take, also in the texts given as values, in words; empty when they fit.
    pub fn problems(&self) -> Vec<String> {
        value_problems(self.id.key(), &self.values)
    }
}

impl<I: TextId> fmt::Display for Message<I> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.resolve())
    }
}

/// A help text by its id with the values for its placeholders, for tips and hints that
/// name something ("Look from +X"). Texts without values use [`tip`], [`hint`] and [`full`].
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct HelpMessage {
    id: HelpId,
    values: Vec<(&'static str, String)>,
}

impl HelpMessage {
    /// The help text `id` with no values yet.
    pub fn new(id: HelpId) -> Self {
        Self {
            id,
            values: Vec::new(),
        }
    }

    /// Adds the value for the placeholder `{name}` (replacing an earlier one).
    pub fn with(mut self, name: &'static str, value: impl fmt::Display) -> Self {
        let value = value.to_string();
        match self.values.iter_mut().find(|(n, _)| *n == name) {
            Some(slot) => slot.1 = value,
            None => self.values.push((name, value)),
        }
        self
    }

    /// Its id.
    pub fn id(&self) -> HelpId {
        self.id
    }

    /// Fills in `template` (a field or the body of the entry).
    fn fill(&self, template: &str) -> String {
        let filled = template::fill(template, |name| {
            self.values
                .iter()
                .find(|(n, _)| *n == name)
                .map(|(_, v)| v.as_str())
        });
        debug_assert!(
            filled.missing.is_empty(),
            "{} was resolved without the values {:?}",
            self.id.0,
            filled.missing
        );
        filled.text
    }

    /// The tip: a few words shown on mouse-over.
    pub fn tip(&self) -> String {
        self.tip_in(language())
    }

    /// [`Self::tip`] in `language`, whatever language is set.
    pub fn tip_in(&self, language: Language) -> String {
        self.fill(entry(language, self.id.0).field("tip").unwrap_or_default())
    }

    /// The hint: longer usage advice shown when the pointer rests, if it has one.
    pub fn hint(&self) -> Option<String> {
        entry(language(), self.id.0)
            .field("hint")
            .map(|template| self.fill(template))
    }

    /// The full documentation, if it has one.
    pub fn full(&self) -> Option<String> {
        self.full_in(language())
    }

    /// [`Self::full`] in `language`, whatever language is set.
    pub fn full_in(&self, language: Language) -> Option<String> {
        let body = entry(language, self.id.0).body;
        (!body.is_empty()).then(|| self.fill(body))
    }

    /// What is wrong with its values against the English text, in words; empty when they
    /// fit.
    pub fn problems(&self) -> Vec<String> {
        let expected = entry(Language::English, self.id.0).value_names();
        let mut found = Vec::new();
        for name in &expected {
            if !self.values.iter().any(|(n, _)| n == name) {
                found.push(format!("{} lacks the value `{name}`", self.id.0));
            }
        }
        for (name, _) in &self.values {
            if !expected.contains(name) {
                found.push(format!("{} takes no value `{name}`", self.id.0));
            }
        }
        found
    }
}

/// Joins `items` into one text with the joining text `joiner`, an entry with `{first}` and
/// `{then}` such as `report::common::LIST_COMMA` ("a, b, c"); `None` for no items. The items
/// are resolved with the result, in the language set when it is shown.
pub fn joined<J: TextId>(
    items: impl IntoIterator<Item = Message<J>>,
    joiner: ReportId,
) -> Option<Message<ReportId>> {
    let mut items = items.into_iter();
    let first = Message::new(report::common::AS_GIVEN).with_text("text", items.next()?);
    Some(items.fold(first, |done, then| {
        Message::new(joiner)
            .with_text("first", done)
            .with_text("then", then)
    }))
}

/// Joins names (data, shown as they are) with the joining text `joiner`, as [`joined`].
pub fn joined_names(
    names: impl IntoIterator<Item = impl fmt::Display>,
    joiner: ReportId,
) -> Option<Message<ReportId>> {
    joined(
        names
            .into_iter()
            .map(|name| Message::new(report::common::AS_GIVEN).with("text", name)),
        joiner,
    )
}

/// Every id of the English texts as its stable key, such as `help.welcome.remove_recent`,
/// sorted: for the checks that every text is used and none is typed in the code.
pub fn all_keys() -> Vec<&'static str> {
    table(Language::English.code())
        .map(|rows| rows.iter().map(|(key, _)| *key).collect())
        .unwrap_or_default()
}

/// The text `id`, which takes no values, in the language set now.
pub fn text(id: impl TextId) -> String {
    Message::new(id).resolve()
}

/// The label `id` in the language set now. Labels that take values are resolved as a
/// [`Message`].
pub fn label(id: LabelId) -> &'static str {
    label_in(id, language())
}

/// [`label`] in `language`, whatever language is set: for files written in a language of
/// their own, such as the German user documentation.
pub fn label_in(id: LabelId, language: Language) -> &'static str {
    let found = entry(language, id.0);
    debug_assert!(
        found.field("count").is_none() && template::placeholder_names(found.body).is_empty(),
        "{} takes values; resolve it as a Message",
        id.0
    );
    found.body
}

/// The tip of `id`: a few words shown on mouse-over.
pub fn tip(id: HelpId) -> &'static str {
    tip_in(id, language())
}

/// [`tip`] in `language`, whatever language is set.
pub fn tip_in(id: HelpId, language: Language) -> &'static str {
    let found = entry(language, id.0).field("tip").unwrap_or_default();
    debug_assert!(
        template::placeholder_names(found).is_empty(),
        "{} takes values; resolve it as a HelpMessage",
        id.0
    );
    found
}

/// The title of `id`, the term a glossary entry explains, if it has one.
pub fn title(id: HelpId) -> Option<&'static str> {
    title_in(id, language())
}

/// [`title`] in `language`, whatever language is set.
pub fn title_in(id: HelpId, language: Language) -> Option<&'static str> {
    entry(language, id.0).field("title")
}

/// The hint of `id`: longer usage advice shown when the pointer rests, if it has one.
pub fn hint(id: HelpId) -> Option<&'static str> {
    hint_in(id, language())
}

/// [`hint`] in `language`, whatever language is set.
pub fn hint_in(id: HelpId, language: Language) -> Option<&'static str> {
    entry(language, id.0).field("hint")
}

/// What the tool of `id` needs to do anything, now and as a step of the step tree, if it is
/// a tool that says so.
pub fn needs(id: HelpId) -> Option<&'static str> {
    needs_in(id, language())
}

/// [`needs`] in `language`, whatever language is set.
pub fn needs_in(id: HelpId, language: Language) -> Option<&'static str> {
    entry(language, id.0).field("needs")
}

/// The full documentation of `id`, if it has one.
pub fn full(id: HelpId) -> Option<&'static str> {
    let body = entry(language(), id.0).body;
    (!body.is_empty()).then_some(body)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_family_of_report_explanations_has_its_heading() {
        for (family, heading) in [
            ("check", labels::help_window::REPORTS_CHECK),
            ("import", labels::help_window::REPORTS_IMPORT),
            ("replicate", labels::help_window::REPORTS_REPLICATE),
            ("edit", labels::help_window::REPORTS_EDIT),
        ] {
            assert_eq!(report_family_heading(family), Some(heading));
        }
        assert_eq!(report_family_heading("no_such_family"), None);
    }

    #[test]
    fn the_example_of_each_category_reads_as_before() {
        assert_eq!(
            tip(help::welcome::REMOVE_RECENT),
            "Remove it from the recent list"
        );
        assert_eq!(hint(help::welcome::REMOVE_RECENT), None);
        assert_eq!(full(help::welcome::REMOVE_RECENT), None);
        assert_eq!(label(labels::welcome::REMOVE_RECENT), "Remove");
        assert_eq!(
            text(report::create::BLOCK_EXISTS),
            "This block exists already."
        );
        assert_eq!(text(status::bar::NO_DICTIONARY), "No dictionary open");
    }

    #[test]
    fn english_is_the_default_and_every_language_has_a_folder() {
        assert_eq!(Language::ALL, [Language::English, Language::German]);
        assert_eq!(Language::from_code("en"), Some(Language::English));
        assert_eq!(Language::from_code("de"), Some(Language::German));
        assert_eq!(Language::from_code("fr"), None);
        assert_eq!(Language::default(), Language::English);
        set_language(Language::English);
        assert_eq!(language(), Language::English);
        for language in Language::ALL {
            assert!(
                LANGUAGE_FOLDERS.contains(&language.code()),
                "{language:?} has no folder"
            );
            assert!(table(language.code()).is_some());
        }
    }

    #[test]
    fn german_has_every_text_but_the_crash_report() {
        // Looked up directly: the language set is shared by the tests running alongside.
        let german = |key: &str| entry(Language::German, key).body;
        assert_eq!(german(labels::common::APPLY.0), "Anwenden");
        assert_eq!(german(labels::menu::FILE.0), "Datei");
        assert_eq!(
            german(report::create::BLOCK_EXISTS.0),
            "Dieser Block existiert bereits."
        );
        assert!(entry_in(Language::German, status::bar::NO_DICTIONARY.0).is_some());
        assert!(entry_in(Language::German, help::glossary::BLOCK.0).is_some());
        // The crash report goes to files and the terminal, always in English.
        assert!(entry_in(Language::German, report::crash::STOPPED.0).is_none());
        let message = Message::new(labels::element::POINTS).with("n", 3);
        assert_eq!(message.resolve_in(Language::German), "Punkte (3)");
        assert_eq!(message.resolve_in(Language::English), "Points (3)");
        let counted = Message::new(report::count::BLOCKS).with("n", 2);
        assert_eq!(counted.resolve_in(Language::German), "2 Blöcke");
    }

    #[test]
    fn every_table_is_sorted_and_every_template_reads() {
        for code in LANGUAGE_FOLDERS {
            let rows = table(code).unwrap();
            assert!(rows.windows(2).all(|pair| pair[0].0 < pair[1].0), "{code}");
            for (key, entry) in rows {
                for text in entry.fields.iter().map(|(_, v)| *v).chain([entry.body]) {
                    assert!(template::pieces(text).is_ok(), "{key}: {text}");
                }
            }
        }
    }

    #[test]
    fn stored_keys_read_back_into_ids_of_their_category_only() {
        let id = report::create::BLOCK_EXISTS;
        assert_eq!(id.key(), "report.create.block_exists");
        assert_eq!(ReportId::from_key(id.key()), Some(id));
        assert_eq!(StatusId::from_key(id.key()), None);
        assert_eq!(ReportId::from_key("report.create.gone"), None);
        assert_eq!(HelpId::from_key("help"), None);
    }

    #[test]
    fn plurals_choose_their_form_by_the_counting_value() {
        let entry = RawEntry {
            body: "",
            fields: &[
                ("count", "n_faces"),
                ("one", "{n_faces} face in {patch}"),
                ("other", "{n_faces} faces in {patch}"),
            ],
        };
        let resolve = |n: &str| {
            let values = [("n_faces", n.to_string()), ("patch", "inlet".to_string())];
            template::fill(entry.template(&values), |name| {
                values
                    .iter()
                    .find(|(k, _)| *k == name)
                    .map(|(_, v)| v.as_str())
            })
            .text
        };
        assert_eq!(resolve("1"), "1 face in inlet");
        assert_eq!(resolve("0"), "0 faces in inlet");
        assert_eq!(resolve("3"), "3 faces in inlet");
        assert_eq!(resolve("1.5"), "1.5 faces in inlet");
        assert_eq!(entry.value_names(), ["n_faces", "patch"]);
    }

    #[test]
    fn values_that_do_not_fit_are_named() {
        let message = Message::new(report::create::BLOCK_EXISTS).with("block_name", "b1");
        assert_eq!(
            message.problems(),
            ["report.create.block_exists takes no value `block_name`"]
        );
        assert!(
            Message::new(report::create::BLOCK_EXISTS)
                .problems()
                .is_empty()
        );
        let again = message.clone().with("block_name", "b2");
        assert_eq!(again.values.len(), 1);
    }

    #[test]
    fn help_texts_take_values_and_name_the_ones_that_do_not_fit() {
        let message = HelpMessage::new(help::welcome::REMOVE_RECENT);
        assert_eq!(message.tip(), "Remove it from the recent list");
        assert_eq!(message.hint(), None);
        assert_eq!(message.full(), None);
        assert!(message.problems().is_empty());
        let wrong = message.with("axis", "+X");
        assert_eq!(
            wrong.problems(),
            ["help.welcome.remove_recent takes no value `axis`"]
        );
    }

    #[test]
    fn a_text_given_as_a_value_is_resolved_with_the_message() {
        let faces = Message::new(report::count::FACES).with("n", 3);
        let message = Message::new(report::regions::PUT_INTO)
            .with_text("blocks", Message::new(report::count::BLOCKS).with("n", 1))
            .with_text("region", Message::new(report::common::NO_REGION));
        assert_eq!(faces.resolve(), "3 faces");
        assert_eq!(message.english(), "1 block put into no region.");
        assert!(message.problems().is_empty());
        let wrong = Message::new(report::regions::PUT_INTO)
            .with_text("blocks", Message::new(report::count::BLOCKS))
            .with_text("region", Message::new(report::common::NO_REGION));
        assert_eq!(
            wrong.problems(),
            ["report.count.blocks lacks the value `n`"]
        );
    }

    #[test]
    fn the_key_list_holds_every_english_id_sorted() {
        let keys = all_keys();
        assert!(keys.contains(&"help.welcome.remove_recent"));
        assert!(keys.contains(&"status.bar.no_dictionary"));
        assert!(keys.windows(2).all(|pair| pair[0] < pair[1]));
    }

    #[test]
    fn a_message_keeps_its_id_and_shows_as_its_text() {
        let message = Message::new(status::bar::NO_DICTIONARY);
        assert_eq!(message.id(), status::bar::NO_DICTIONARY);
        assert_eq!(message.to_string(), "No dictionary open");
        assert_eq!(message.resolve_in(Language::English), message.resolve());
    }

    #[test]
    fn a_report_finds_its_explanation_and_back() {
        let explanation = HelpId::explaining("report.check.inside_out_block").expect("explained");
        assert_eq!(explanation, help::report::check::INSIDE_OUT_BLOCK);
        assert_eq!(
            explanation.explained_key(),
            Some("report.check.inside_out_block")
        );
        assert_eq!(HelpId::explaining("report.check.no_such_report"), None);
        assert_eq!(HelpId::explaining("help.glossary.grading"), None);
        assert_eq!(help::glossary::GRADING.explained_key(), None);
    }
}
