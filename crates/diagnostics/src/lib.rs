//! Reports: everything gui4blockMesh tells the user about a dictionary, a model or itself.
//!
//! One report type for the whole program. The dialect turns its import findings and
//! check results into [`Report`]s, the app adds its own (a file that could not be opened, an
//! export that succeeded), and the reports panel shows them from one [`ReportList`].
//!
//! `foam_dict` keeps its own `Diagnostic` type because it sits below the model; the dialect
//! passes those messages on as import reports.
//!
//! # Examples
//!
//! Every message is a [`text_src::Message`] (an id with its values), turned into words in
//! the language set when it is shown; logs and crash reports use English.
//!
//! ```
//! use diagnostics::{Report, ReportList, ReportSource, Severity};
//! use text_src::{Message, report};
//!
//! let mut reports = ReportList::new();
//! let exists = Message::new(report::create::BLOCK_EXISTS);
//! reports.push(Report::new(Severity::Note, ReportSource::Program, exists.clone()));
//! reports.push(Report::new(Severity::Note, ReportSource::Program, exists));
//! assert_eq!(reports.counts().n_notes, 2);
//! // Reports of the same message (whatever their values) form one group.
//! assert_eq!(reports.groups().len(), 1);
//! ```
#![warn(missing_docs)]

use std::collections::{BTreeSet, HashMap};

use mesh_model::ElementKey;
use text_src::{LabelId, Message, ReportId, labels, report};

/// How serious a report is. None of them blocks an export: the user decides.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Severity {
    /// Information only.
    Note,
    /// Likely to produce a different mesh than intended, or an OpenFOAM warning.
    Warning,
    /// OpenFOAM will probably refuse the file, or the element cannot be written at all.
    Error,
}

impl Severity {
    /// All severities, most serious first (the order the reports panel shows them in).
    pub const MOST_SERIOUS_FIRST: [Severity; 3] =
        [Severity::Error, Severity::Warning, Severity::Note];

    /// Word for the user interface.
    pub fn label(self) -> &'static str {
        text_src::label(self.label_id())
    }

    /// The id of its word.
    pub fn label_id(self) -> LabelId {
        match self {
            Severity::Note => labels::reports::NOTE,
            Severity::Warning => labels::reports::WARNING,
            Severity::Error => labels::reports::ERROR,
        }
    }
}

/// Which part of the program a report comes from.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ReportSource {
    /// Reading a dictionary (including its macros and `#include` files).
    Import,
    /// The checks blockMesh would otherwise fail on, run on the model.
    Check,
    /// Writing a dictionary.
    Export,
    /// Reading the surfaces of the dictionary's `geometry` entries from the case.
    Geometry,
    /// The program itself: files that could not be read or written, internal problems.
    Program,
}

impl ReportSource {
    /// Word for the user interface.
    pub fn label(self) -> &'static str {
        text_src::label(self.label_id())
    }

    /// The id of its word.
    pub fn label_id(self) -> LabelId {
        match self {
            ReportSource::Import => labels::reports::IMPORT,
            ReportSource::Check => labels::reports::CHECK,
            ReportSource::Export => labels::reports::EXPORT,
            ReportSource::Geometry => labels::reports::GEOMETRY,
            ReportSource::Program => labels::reports::PROGRAM,
        }
    }
}

/// One thing the user is told.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Report {
    /// How serious it is.
    pub severity: Severity,
    /// Where it comes from.
    pub source: ReportSource,
    /// The message: its id and values, a full sentence when resolved.
    pub message: Message<ReportId>,
    /// The element it is about, if any; clicking the report focuses it.
    pub subject: Option<ElementKey>,
}

impl Report {
    /// A report about no particular element.
    pub fn new(severity: Severity, source: ReportSource, message: Message<ReportId>) -> Self {
        Self {
            severity,
            source,
            message,
            subject: None,
        }
    }

    /// The same report, about `subject`.
    pub fn about(mut self, subject: ElementKey) -> Self {
        self.subject = Some(subject);
        self
    }

    /// What identifies the report across checks and sessions, for dismissing it: its source,
    /// its message in English with its values, and the element it is about.
    pub fn dismissal_key(&self) -> String {
        format!(
            "{:?}|{}|{:?}",
            self.source,
            self.message.english(),
            self.subject
        )
    }

    /// One line of plain English text, for log files and crash reports.
    pub fn to_line(&self) -> String {
        format!(
            "{} [{}] {}",
            Message::new(self.severity.label_id()).english(),
            Message::new(self.source.label_id()).english(),
            self.message.english()
        )
    }
}

/// How many reports there are of each severity.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SeverityCounts {
    /// Errors.
    pub n_errors: usize,
    /// Warnings.
    pub n_warnings: usize,
    /// Notes.
    pub n_notes: usize,
}

impl SeverityCounts {
    /// The count for one severity.
    pub fn of(&self, severity: Severity) -> usize {
        match severity {
            Severity::Error => self.n_errors,
            Severity::Warning => self.n_warnings,
            Severity::Note => self.n_notes,
        }
    }

    /// The count for one severity in words, for example "1 warning" or "3 errors".
    pub fn text_of(&self, severity: Severity) -> String {
        let count_id = match severity {
            Severity::Error => report::count::ERRORS,
            Severity::Warning => report::count::WARNINGS,
            Severity::Note => report::count::NOTES,
        };
        Message::new(count_id)
            .with("n", self.of(severity))
            .resolve()
    }

    /// For example "2 errors, 1 warning, 0 notes", as a message for notices.
    pub fn summary_message(&self) -> Message<ReportId> {
        Message::new(report::count::SEVERITY_SUMMARY)
            .with_text(
                "errors",
                Message::new(report::count::ERRORS).with("n", self.n_errors),
            )
            .with_text(
                "warnings",
                Message::new(report::count::WARNINGS).with("n", self.n_warnings),
            )
            .with_text(
                "notes",
                Message::new(report::count::NOTES).with("n", self.n_notes),
            )
    }

    /// For example "2 errors, 1 warning, 0 notes".
    pub fn summary_text(&self) -> String {
        self.summary_message().resolve()
    }
}

/// Reports of the same message that differ only in their values, shown as one line.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReportGroup {
    /// The message they share.
    pub id: ReportId,
    /// Positions of the reports in the list, in list order; the first one stands for the
    /// group.
    pub report_indices: Vec<usize>,
}

/// The reports shown to the user, in the order they were made.
///
/// Reports can be dismissed: they stay in the list but leave the counts and the groups the
/// reports panel shows. A dismissal is kept by the report's key ([`Report::dismissal_key`]),
/// so the same report made again (by the next check, or the next opening) stays dismissed;
/// once a report is solved (its source runs again without making it) its dismissal is
/// forgotten, so the problem shows again if it comes back.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ReportList {
    reports: Vec<Report>,
    /// The keys of the dismissed reports.
    dismissed: BTreeSet<String>,
}

impl ReportList {
    /// An empty list.
    pub fn new() -> Self {
        Self::default()
    }

    /// Adds a report at the end.
    pub fn push(&mut self, report: Report) {
        self.reports.push(report);
    }

    /// Adds several reports at the end.
    pub fn extend(&mut self, reports: impl IntoIterator<Item = Report>) {
        self.reports.extend(reports);
    }

    /// Replaces all reports of `source` by `reports`, keeping the others (for example new
    /// check results after an export, while the import reports stay). Dismissals of reports
    /// of `source` that are no longer made are forgotten: those problems are solved.
    pub fn replace_source(
        &mut self,
        source: ReportSource,
        reports: impl IntoIterator<Item = Report>,
    ) {
        self.reports.retain(|r| r.source != source);
        self.reports.extend(reports);
        self.forget_solved(source);
    }

    /// Forgets the dismissals of reports of `source` that the list no longer holds.
    pub fn forget_solved(&mut self, source: ReportSource) {
        let prefix = format!("{source:?}|");
        let current: BTreeSet<String> = self
            .reports
            .iter()
            .filter(|r| r.source == source)
            .map(Report::dismissal_key)
            .collect();
        self.dismissed
            .retain(|key| !key.starts_with(&prefix) || current.contains(key));
    }

    /// Removes the reports `keep` turns down (reports that settled by themselves, such as
    /// a failed save after a save that worked).
    pub fn retain(&mut self, keep: impl FnMut(&Report) -> bool) {
        self.reports.retain(keep);
    }

    /// Dismisses the reports at `indices`.
    pub fn dismiss(&mut self, indices: &[usize]) {
        for index in indices {
            if let Some(report) = self.reports.get(*index) {
                self.dismissed.insert(report.dismissal_key());
            }
        }
    }

    /// True if `report` is dismissed.
    pub fn is_dismissed(&self, report: &Report) -> bool {
        !self.dismissed.is_empty() && self.dismissed.contains(&report.dismissal_key())
    }

    /// How many reports of the list are dismissed.
    pub fn n_dismissed(&self) -> usize {
        self.reports.iter().filter(|r| self.is_dismissed(r)).count()
    }

    /// Brings every dismissed report back.
    pub fn restore_dismissed(&mut self) {
        self.dismissed.clear();
    }

    /// The keys of the dismissed reports, to keep with the project.
    pub fn dismissed_keys(&self) -> Vec<String> {
        self.dismissed.iter().cloned().collect()
    }

    /// Takes over dismissals kept with the project.
    pub fn set_dismissed_keys(&mut self, keys: impl IntoIterator<Item = String>) {
        self.dismissed = keys.into_iter().collect();
    }

    /// Removes every report.
    pub fn clear(&mut self) {
        self.reports.clear();
    }

    /// The report at a position.
    pub fn get(&self, index: usize) -> Option<&Report> {
        self.reports.get(index)
    }

    /// All reports, in the order they were made.
    pub fn iter(&self) -> impl Iterator<Item = &Report> {
        self.reports.iter()
    }

    /// Number of reports.
    pub fn len(&self) -> usize {
        self.reports.len()
    }

    /// True if there is no report.
    pub fn is_empty(&self) -> bool {
        self.reports.is_empty()
    }

    /// How many reports there are of each severity.
    pub fn counts(&self) -> SeverityCounts {
        let mut counts = SeverityCounts::default();
        for report in self.reports.iter().filter(|r| !self.is_dismissed(r)) {
            match report.severity {
                Severity::Error => counts.n_errors += 1,
                Severity::Warning => counts.n_warnings += 1,
                Severity::Note => counts.n_notes += 1,
            }
        }
        counts
    }

    /// The reports grouped by severity, source and message id: errors first, then
    /// warnings, then notes, each in the order their first report was made.
    ///
    /// One cause often produces a run of similar messages (one per point built from a
    /// broken `#calc`); grouping keeps the list readable.
    pub fn groups(&self) -> Vec<ReportGroup> {
        let mut groups: Vec<(Severity, ReportSource, ReportGroup)> = Vec::new();
        let mut group_of: HashMap<(Severity, ReportSource, ReportId), usize> = HashMap::new();
        for (index, report) in self.reports.iter().enumerate() {
            if self.is_dismissed(report) {
                continue;
            }
            let key = (report.severity, report.source, report.message.id());
            match group_of.get(&key) {
                Some(position) => groups[*position].2.report_indices.push(index),
                None => {
                    group_of.insert(key, groups.len());
                    groups.push((
                        report.severity,
                        report.source,
                        ReportGroup {
                            id: key.2,
                            report_indices: vec![index],
                        },
                    ));
                }
            }
        }
        // Stable: within one severity the order of first appearance is kept.
        groups.sort_by_key(|(severity, _, _)| std::cmp::Reverse(*severity));
        groups.into_iter().map(|(_, _, group)| group).collect()
    }
}

/// One message of several sentences, each following the one before; `None` for none.
pub fn joined_sentences(
    sentences: impl IntoIterator<Item = Message<ReportId>>,
) -> Option<Message<ReportId>> {
    text_src::joined(sentences, report::common::FOLLOWED_BY)
}

/// The text of a crash report: what went wrong, where, and the stack, so the user can attach
/// it to a bug report. Always in English, as crash reports are never translated.
pub fn crash_report_text(
    program_version: &str,
    panic_message: &str,
    location: Option<&str>,
    backtrace: &str,
) -> String {
    let line = |message: Message<ReportId>| message.english() + "\n";
    let mut text = line(Message::new(report::crash::STOPPED).with("version", program_version));
    text.push('\n');
    text += &line(Message::new(report::crash::MESSAGE).with("message", panic_message));
    if let Some(location) = location {
        text += &line(Message::new(report::crash::LOCATION).with("location", location));
    }
    text.push('\n');
    text += &line(Message::new(report::crash::STACK));
    text += backtrace;
    text.push('\n');
    text
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counts_cover_every_severity() {
        let mut reports = ReportList::new();
        let message = || Message::new(text_src::report::create::BLOCK_EXISTS);
        reports.push(Report::new(Severity::Note, ReportSource::Check, message()));
        reports.push(Report::new(
            Severity::Warning,
            ReportSource::Check,
            message(),
        ));
        reports.push(Report::new(
            Severity::Warning,
            ReportSource::Import,
            message(),
        ));
        let counts = reports.counts();
        assert_eq!(
            (counts.n_errors, counts.n_warnings, counts.n_notes),
            (0, 2, 1)
        );
        assert_eq!(counts.summary_text(), "0 errors, 2 warnings, 1 note");
    }
}

#[cfg(test)]
mod dismissal_tests {
    use super::*;
    use text_src::report;

    fn warning(text: &str) -> Report {
        Report::new(
            Severity::Warning,
            ReportSource::Check,
            Message::new(report::expressions::UNKNOWN_NAME).with("name", text),
        )
    }

    #[test]
    fn a_dismissed_report_leaves_the_counts_stays_dismissed_and_is_forgotten_once_solved() {
        let mut reports = ReportList::new();
        reports.replace_source(ReportSource::Check, [warning("a"), warning("b")]);
        reports.dismiss(&[0]);
        assert_eq!(reports.counts().n_warnings, 1);
        assert_eq!(reports.n_dismissed(), 1);
        // The next check makes it again: still dismissed.
        reports.replace_source(ReportSource::Check, [warning("a"), warning("b")]);
        assert_eq!(reports.counts().n_warnings, 1);
        // Solved: the check no longer makes it, so its dismissal goes.
        reports.replace_source(ReportSource::Check, [warning("b")]);
        assert!(reports.dismissed_keys().is_empty());
        // It comes back: shown again.
        reports.replace_source(ReportSource::Check, [warning("a"), warning("b")]);
        assert_eq!(reports.counts().n_warnings, 2);
        assert_eq!(reports.groups()[0].report_indices.len(), 2);
    }
}
