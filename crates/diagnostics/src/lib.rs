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
//! ```
//! use diagnostics::{Report, ReportList, ReportSource, Severity};
//!
//! let mut reports = ReportList::new();
//! reports.push(Report::new(Severity::Error, ReportSource::Import, "Point 4 is not `(x y z)`"));
//! reports.push(Report::new(Severity::Error, ReportSource::Import, "Point 5 is not `(x y z)`"));
//! assert_eq!(reports.counts().n_errors, 2);
//! // Messages that differ only in numbers or quoted names form one group.
//! assert_eq!(reports.groups().len(), 1);
//! ```
#![warn(missing_docs)]

use std::collections::HashMap;
use std::fmt::Write as _;

use mesh_model::ElementKey;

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
        match self {
            Severity::Note => "Note",
            Severity::Warning => "Warning",
            Severity::Error => "Error",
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
        match self {
            ReportSource::Import => "Import",
            ReportSource::Check => "Check",
            ReportSource::Export => "Export",
            ReportSource::Geometry => "Geometry",
            ReportSource::Program => "Program",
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
    /// The message, as a full sentence.
    pub message: String,
    /// The element it is about, if any; clicking the report focuses it.
    pub subject: Option<ElementKey>,
}

impl Report {
    /// A report about no particular element.
    pub fn new(severity: Severity, source: ReportSource, message: impl Into<String>) -> Self {
        Self {
            severity,
            source,
            message: message.into(),
            subject: None,
        }
    }

    /// The same report, about `subject`.
    pub fn about(mut self, subject: ElementKey) -> Self {
        self.subject = Some(subject);
        self
    }

    /// One line of plain text, for log files and crash reports.
    pub fn to_line(&self) -> String {
        format!(
            "{} [{}] {}",
            self.severity.label(),
            self.source.label(),
            self.message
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
        let (singular, plural) = match severity {
            Severity::Error => ("error", "errors"),
            Severity::Warning => ("warning", "warnings"),
            Severity::Note => ("note", "notes"),
        };
        count_text(self.of(severity), singular, plural)
    }

    /// For example "2 errors, 1 warning, 0 notes".
    pub fn summary_text(&self) -> String {
        let texts: Vec<String> = Severity::MOST_SERIOUS_FIRST
            .iter()
            .map(|severity| self.text_of(*severity))
            .collect();
        texts.join(", ")
    }
}

/// A count with its noun, for every message that counts something: "1 face", "3 faces",
/// "0 faces". The one place that decides between singular and plural.
pub fn count_text(n: usize, singular: &str, plural: &str) -> String {
    if n == 1 {
        format!("1 {singular}")
    } else {
        format!("{n} {plural}")
    }
}

/// Reports that differ only in numbers or quoted names, shown as one line.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReportGroup {
    /// The shared form of the messages (numbers as `#`, quoted names as `…`).
    pub pattern: String,
    /// Positions of the reports in the list, in list order; the first one stands for the
    /// group.
    pub report_indices: Vec<usize>,
}

/// The reports shown to the user, in the order they were made.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ReportList {
    reports: Vec<Report>,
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
    /// check results after an export, while the import reports stay).
    pub fn replace_source(
        &mut self,
        source: ReportSource,
        reports: impl IntoIterator<Item = Report>,
    ) {
        self.reports.retain(|r| r.source != source);
        self.reports.extend(reports);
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
        for report in &self.reports {
            match report.severity {
                Severity::Error => counts.n_errors += 1,
                Severity::Warning => counts.n_warnings += 1,
                Severity::Note => counts.n_notes += 1,
            }
        }
        counts
    }

    /// The reports grouped by severity, source and message pattern: errors first, then
    /// warnings, then notes, each in the order their first report was made.
    ///
    /// One cause often produces a run of similar messages (one per point built from a
    /// broken `#calc`); grouping keeps the list readable.
    pub fn groups(&self) -> Vec<ReportGroup> {
        let mut groups: Vec<(Severity, ReportSource, ReportGroup)> = Vec::new();
        let mut group_of: HashMap<(Severity, ReportSource, String), usize> = HashMap::new();
        for (index, report) in self.reports.iter().enumerate() {
            let key = (
                report.severity,
                report.source,
                message_pattern(&report.message),
            );
            match group_of.get(&key) {
                Some(position) => groups[*position].2.report_indices.push(index),
                None => {
                    group_of.insert(key.clone(), groups.len());
                    groups.push((
                        report.severity,
                        report.source,
                        ReportGroup {
                            pattern: key.2,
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

/// The form a message shares with similar ones: every number becomes `#` and every name in
/// backticks becomes `…`.
///
/// "Point 4 is not `(x y z)`" and "Point 12 is not `(x y z)`" both become
/// "Point # is not `…`".
pub fn message_pattern(message: &str) -> String {
    let mut pattern = String::with_capacity(message.len());
    let mut is_in_quote = false;
    let mut chars = message.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '`' {
            if is_in_quote {
                pattern.push_str("…`");
            } else {
                pattern.push('`');
            }
            is_in_quote = !is_in_quote;
            continue;
        }
        if is_in_quote {
            continue;
        }
        if c.is_ascii_digit() {
            while chars
                .peek()
                .is_some_and(|n| n.is_ascii_digit() || matches!(n, '.' | 'e' | 'E' | '-'))
            {
                chars.next();
            }
            pattern.push('#');
            continue;
        }
        pattern.push(c);
    }
    pattern
}

/// The text of a crash report: what went wrong, where, and the stack, so the user can attach
/// it to a bug report.
pub fn crash_report_text(
    program_version: &str,
    panic_message: &str,
    location: Option<&str>,
    backtrace: &str,
) -> String {
    let mut text = String::new();
    let _ = writeln!(
        text,
        "gui4blockMesh {program_version} stopped unexpectedly."
    );
    let _ = writeln!(text);
    let _ = writeln!(text, "Message: {panic_message}");
    if let Some(location) = location {
        let _ = writeln!(text, "Location: {location}");
    }
    let _ = writeln!(text);
    let _ = writeln!(text, "Stack:");
    let _ = writeln!(text, "{backtrace}");
    text
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_and_quoted_names_are_replaced_in_the_pattern() {
        assert_eq!(
            message_pattern("Point 12 is not `(x y z)`; it was placed at the origin."),
            "Point # is not `…`; it was placed at the origin."
        );
        assert_eq!(
            message_pattern("`$halfAngle` is not a single value"),
            "`…` is not a single value"
        );
        assert_eq!(message_pattern("value 1.5e-3 here"), "value # here");
    }

    #[test]
    fn counts_cover_every_severity() {
        let mut reports = ReportList::new();
        reports.push(Report::new(Severity::Note, ReportSource::Check, "a"));
        reports.push(Report::new(Severity::Warning, ReportSource::Check, "b"));
        reports.push(Report::new(Severity::Warning, ReportSource::Import, "c"));
        let counts = reports.counts();
        assert_eq!(
            (counts.n_errors, counts.n_warnings, counts.n_notes),
            (0, 2, 1)
        );
        assert_eq!(counts.summary_text(), "0 errors, 2 warnings, 1 note");
    }
}
