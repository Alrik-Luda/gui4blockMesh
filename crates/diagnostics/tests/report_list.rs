//! The report list: grouping, ordering and replacing reports by source.

use diagnostics::{Report, ReportList, ReportSource, Severity};
use mesh_model::{ElementKey, VertexId};
use text_src::{Message, report};

#[test]
fn a_cascade_of_the_same_message_becomes_one_group_and_errors_come_first() {
    let mut reports = ReportList::new();
    reports.push(Report::new(
        Severity::Warning,
        ReportSource::Import,
        Message::new(report::import::macros::VARIABLE_NOT_SINGLE).with("name", "halfAngle"),
    ));
    for point in 4..8 {
        reports.push(Report::new(
            Severity::Error,
            ReportSource::Import,
            Message::new(report::import::POINT_UNREADABLE).with("point", point),
        ));
    }
    reports.push(Report::new(
        Severity::Note,
        ReportSource::Check,
        Message::new(report::check::NO_BLOCKS),
    ));

    let groups = reports.groups();
    assert_eq!(groups.len(), 3, "{groups:?}");
    assert_eq!(groups[0].report_indices, vec![1, 2, 3, 4]);
    assert_eq!(groups[0].id, report::import::POINT_UNREADABLE);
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
    let listed_twice = |face: &str| {
        Message::new(report::check::FACE_IN_TWO_PATCHES)
            .with("face_id", face)
            .with("other", "inlet")
            .with("patch_name", "outlet")
    };
    reports.push(Report::new(
        Severity::Warning,
        ReportSource::Check,
        listed_twice("f3"),
    ));
    reports.push(Report::new(
        Severity::Warning,
        ReportSource::Export,
        listed_twice("f4"),
    ));
    assert_eq!(reports.groups().len(), 2);
}

#[test]
fn replacing_one_source_keeps_the_others_and_their_subjects() {
    let mut reports = ReportList::new();
    let kept = Message::new(report::import::NO_VERTICES);
    let old = Message::new(report::check::NO_BLOCKS);
    let new = Message::new(report::check::UNUSED_POINT).with("point", 9);
    reports.push(Report::new(
        Severity::Note,
        ReportSource::Import,
        kept.clone(),
    ));
    reports.push(
        Report::new(Severity::Warning, ReportSource::Check, old)
            .about(ElementKey::Vertex(VertexId(7))),
    );
    reports.replace_source(
        ReportSource::Check,
        [
            Report::new(Severity::Error, ReportSource::Check, new.clone())
                .about(ElementKey::Vertex(VertexId(9))),
        ],
    );
    let messages: Vec<&Message<_>> = reports.iter().map(|r| &r.message).collect();
    assert_eq!(messages, [&kept, &new]);
    assert_eq!(
        reports.get(1).unwrap().subject,
        Some(ElementKey::Vertex(VertexId(9)))
    );
}

#[test]
fn a_report_reads_as_one_english_line_for_logs() {
    let line = Report::new(
        Severity::Error,
        ReportSource::Export,
        Message::new(report::check::NO_BLOCKS),
    )
    .to_line();
    assert_eq!(
        line,
        "Error [Export] There is no block that can be written; blockMesh needs at least one."
    );
}

#[test]
fn counts_read_naturally_in_singular_and_plural() {
    use diagnostics::SeverityCounts;
    let counts = SeverityCounts {
        n_errors: 2,
        n_warnings: 1,
        n_notes: 0,
    };
    assert_eq!(counts.text_of(Severity::Warning), "1 warning");
    assert_eq!(counts.summary_text(), "2 errors, 1 warning, 0 notes");
}
