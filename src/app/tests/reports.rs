//! Reports that settle by themselves, and reports the user dismisses (kept with the project).

use super::*;
use crate::input::shortcuts::InputAction;
use crate::selection::ElementKind;
use diagnostics::{Report, ReportSource, Severity};
use text_src::{Message, report};

/// The position of the first check report about an element.
fn first_check_with_subject(app: &ViewportApp) -> usize {
    (0..app.messages.reports.len())
        .find(|i| {
            app.messages
                .reports
                .get(*i)
                .is_some_and(|r| r.source == ReportSource::Check && r.subject.is_some())
        })
        .expect("the fixture has a check report about an element")
}

/// All reports not dismissed.
fn n_shown(app: &ViewportApp) -> usize {
    let counts = app.messages.reports.counts();
    Severity::MOST_SERIOUS_FIRST
        .iter()
        .map(|s| counts.of(*s))
        .sum()
}

#[test]
fn a_dismissed_report_stays_dismissed_after_an_edit_and_after_reopening() {
    let folder = scratch_folder("reports_dismissed");
    let dict = place_dictionary(&folder, "case/system/blockMeshDict");
    let ctx = egui::Context::default();
    let mut app = ViewportApp::new(Some(StoreRoot::at(folder.join("store"))));
    assert!(app.open_path(&dict));
    run_frames(&ctx, &mut app, 2);
    let before = n_shown(&app);

    app.messages
        .reports
        .dismiss(&[first_check_with_subject(&app)]);
    assert_eq!(
        n_shown(&app),
        before - 1,
        "the dismissed report leaves the counts"
    );
    run_frames_from(&ctx, &mut app, 2, 2);

    app.handle_action(InputAction::CreateVertex, &ctx);
    run_frames_from(&ctx, &mut app, 4, 2);
    assert_eq!(
        app.messages.reports.n_dismissed(),
        1,
        "the checks found it again: still dismissed"
    );

    let mut next_run = ViewportApp::new(Some(StoreRoot::at(folder.join("store"))));
    assert!(next_run.open_path(&dict));
    next_run.settings.session.discard_autosave(&dict);
    assert_eq!(
        next_run.messages.reports.n_dismissed(),
        1,
        "reopened: still dismissed"
    );
    assert_eq!(n_shown(&next_run), before - 1);

    next_run.messages.reports.restore_dismissed();
    assert_eq!(n_shown(&next_run), before, "Show dismissed brings it back");
}

#[test]
fn a_failed_save_is_forgotten_once_the_next_one_works() {
    let mut app = ViewportApp::default();
    let failure = Report::new(
        Severity::Error,
        ReportSource::Program,
        Message::new(report::program::SETTINGS_NOT_SAVED),
    );
    app.settle_save(report::program::SETTINGS_NOT_SAVED, Some(failure));
    assert_eq!(app.messages.reports.len(), 1);
    app.settle_save(report::program::AUTOSAVE_NOT_SAVED, None);
    assert_eq!(
        app.messages.reports.len(),
        1,
        "another kind of save leaves it"
    );
    app.settle_save(report::program::SETTINGS_NOT_SAVED, None);
    assert!(app.messages.reports.is_empty());
}

#[test]
fn a_report_about_a_deleted_element_goes() {
    let ctx = egui::Context::default();
    let mut app = app_with_open_fixture(&ctx);
    let id = app
        .document()
        .unwrap()
        .model
        .iter_vertices()
        .next()
        .unwrap()
        .0;
    let mut about_point = Report::new(
        Severity::Warning,
        ReportSource::Geometry,
        Message::new(report::program::SETTINGS_NOT_SAVED),
    );
    about_point.subject = Some(mesh_model::ElementKey::Vertex(id));
    app.messages.reports.push(about_point);
    app.pick.selection.replace(ElementKind::Point, &[id]);
    app.handle_action(InputAction::DeleteSelection, &ctx);
    assert!(app.document().unwrap().model.vertex(id).is_none());
    assert!(
        (0..app.messages.reports.len())
            .all(|i| app.messages.reports.get(i).unwrap().source != ReportSource::Geometry),
        "the report about the deleted point went"
    );
}
