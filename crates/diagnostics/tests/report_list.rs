//! The report list: grouping, ordering and replacing reports by source.

use diagnostics::{Report, ReportList, ReportSource, Severity};
use mesh_model::{ElementKey, VertexId};

fn report(severity: Severity, source: ReportSource, message: &str) -> Report {
    Report::new(severity, source, message)
}

#[test]
fn a_cascade_of_similar_messages_becomes_one_group_and_errors_come_first() {
    let mut reports = ReportList::new();
    reports.push(report(
        Severity::Warning,
        ReportSource::Import,
        "`$halfAngle` is not a single value",
    ));
    for point in 4..8 {
        reports.push(report(
            Severity::Error,
            ReportSource::Import,
            &format!("Point {point} is not `(x y z)`; it was placed at the origin."),
        ));
    }
    reports.push(report(
        Severity::Note,
        ReportSource::Check,
        "1 face has no patch.",
    ));

    let groups = reports.groups();
    assert_eq!(groups.len(), 3, "{groups:?}");
    assert_eq!(groups[0].report_indices, vec![1, 2, 3, 4]);
    assert_eq!(
        reports.get(groups[0].report_indices[0]).unwrap().severity,
        Severity::Error
    );
    assert_eq!(groups[1].report_indices, vec![0]);
    assert_eq!(groups[2].report_indices, vec![5]);
}

#[test]
fn the_same_message_from_two_sources_stays_in_two_groups() {
    let mut reports = ReportList::new();
    reports.push(report(
        Severity::Warning,
        ReportSource::Check,
        "Face f3 is listed twice.",
    ));
    reports.push(report(
        Severity::Warning,
        ReportSource::Export,
        "Face f4 is listed twice.",
    ));
    assert_eq!(reports.groups().len(), 2);
}

#[test]
fn replacing_one_source_keeps_the_others_and_their_subjects() {
    let mut reports = ReportList::new();
    reports.push(report(Severity::Note, ReportSource::Import, "kept"));
    reports.push(
        report(Severity::Warning, ReportSource::Check, "old")
            .about(ElementKey::Vertex(VertexId(7))),
    );
    reports.replace_source(
        ReportSource::Check,
        [report(Severity::Error, ReportSource::Check, "new")
            .about(ElementKey::Vertex(VertexId(9)))],
    );
    let messages: Vec<&str> = reports.iter().map(|r| r.message.as_str()).collect();
    assert_eq!(messages, ["kept", "new"]);
    assert_eq!(
        reports.get(1).unwrap().subject,
        Some(ElementKey::Vertex(VertexId(9)))
    );
}

#[test]
fn a_report_reads_as_one_line_for_logs() {
    let line = report(
        Severity::Error,
        ReportSource::Export,
        "No block can be written.",
    )
    .to_line();
    assert_eq!(line, "Error [Export] No block can be written.");
}

#[test]
fn counts_read_naturally_in_singular_and_plural() {
    use diagnostics::{SeverityCounts, count_text};
    assert_eq!(count_text(1, "block", "blocks"), "1 block");
    assert_eq!(count_text(0, "block", "blocks"), "0 blocks");
    assert_eq!(count_text(12, "patch", "patches"), "12 patches");
    let counts = SeverityCounts {
        n_errors: 2,
        n_warnings: 1,
        n_notes: 0,
    };
    assert_eq!(counts.text_of(Severity::Warning), "1 warning");
    assert_eq!(counts.summary_text(), "2 errors, 1 warning, 0 notes");
}
