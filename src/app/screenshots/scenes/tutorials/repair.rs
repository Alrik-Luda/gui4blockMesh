//! Tutorial 6, "Repairing a dictionary": a file with five mistakes, put right one by one with
//! the help of the reports.

use glam::DVec3;

use super::super::super::Step;
use super::super::kit::{self, cells};
use super::super::{act, snap_as, view_from, with};
use crate::app::patches::TargetChoice;
use crate::input::shortcuts::InputAction;
use crate::selection::ElementKind;
use diagnostics::ReportSource;

/// The file with the mistakes, from the fixtures' folder.
const BROKEN: &str = "../../../docs/user/examples/repair/system/blockMeshDict";

/// The tutorial.
pub(super) fn steps() -> Vec<Step> {
    let parts = [errors(), warnings(), finish()];
    parts.into_iter().flatten().collect()
}

/// Shows the reports below the view.
fn show_reports() -> Step {
    with(|stage| stage.app.messages.panel.is_open = true)
}

/// Asserts that `n` errors and warnings are left.
fn left(n: usize) -> Step {
    with(move |stage| {
        let left = kit::problems(stage, &[]);
        assert_eq!(left.len(), n, "{left:#?}");
    })
}

/// The view of the whole duct.
fn overview() -> Vec<Step> {
    view_from(DVec3::new(-0.5, 0.45, 1.0))
}

/// The three kinds of errors.
fn errors() -> Vec<Step> {
    let mut steps = vec![with(|stage| {
        let target = stage.scratch.join("cases/repair/system/blockMeshDict");
        let _ = std::fs::create_dir_all(target.parent().expect("a folder"));
        std::fs::copy(stage.fixtures.join(BROKEN), &target).expect("the example is there");
        assert!(stage.app.open_path(&target), "it opens");
        stage.quiet();
        let shown = project_storage::UnitSetting::Unit("cm".into());
        stage.app.settings.overrides.display_unit = Some(shown);
    })];
    steps.extend(overview());
    steps.extend([left(6), show_reports()]);
    steps.extend(snap_as("tutorial/repair-01-reports"));

    steps.push(with(|stage| {
        let middle = kit::block_where(stage, |p| (p.x - 25.0).abs() < 1.0 && p.y > 0.0);
        kit::pick_blocks(stage, &[middle]);
    }));
    steps.push(show_reports());
    steps.extend(snap_as("tutorial/repair-02-inside-out"));
    steps.extend([
        act(InputAction::ReorderVertices),
        with(kit::let_go),
        left(5),
        with(|stage| {
            let branch = kit::block_where(stage, |p| p.y < 0.0);
            kit::edit_cells(stage, branch, &[cells(DVec3::Z, 10)]);
        }),
    ]);
    steps.extend(snap_as("tutorial/repair-03-counts"));
    steps.extend([
        with(|stage| {
            kit::apply_cells(stage);
            kit::let_go(stage);
        }),
        left(3),
        with(|stage| {
            let outlet = kit::outer_faces(stage, |p| (p.x - 60.0).abs() < 1e-6);
            kit::pick(stage, ElementKind::Face, &outlet);
            stage.act(InputAction::ToggleAssignPatch);
            stage.app.patching.dialog.target = TargetChoice::Existing("outlet".to_string());
            stage.quiet();
        }),
    ]);
    steps.extend(view_from(DVec3::new(0.8, 0.45, 1.0)));
    steps.extend(snap_as("tutorial/repair-04-outlet"));
    steps.push(with(|stage| {
        stage.act(InputAction::AssignToTarget);
        stage.app.close_assign_window();
        kit::let_go(stage);
        assert_eq!(kit::patch_faces(stage, "outlet"), 1);
    }));
    steps
}

/// The parts that do not touch, and the cells of the branch.
fn warnings() -> Vec<Step> {
    let mut steps = vec![with(|stage| {
        let seam = kit::points_where(stage, |p| (p.x - 30.0).abs() < 1e-6 && p.y > -1.0);
        assert_eq!(seam.len(), 8, "every point of the seam twice");
        kit::pick_points(stage, &seam);
        stage.act(InputAction::MergePoints);
        let unit = kit::factor(stage);
        let window = stage.app.windows.merge.as_mut().expect("the window");
        window.how = 3;
        window.tolerance = 0.01 * unit;
    })];
    steps.extend(overview());
    steps.extend(snap_as("tutorial/repair-05-merge"));
    steps.push(with(|stage| {
        stage.app.apply_merge_window();
        stage.app.windows.merge = None;
        kit::let_go(stage);
        assert_eq!(
            kit::outer_faces(stage, |p| (p.x - 30.0).abs() < 1e-6).len(),
            1
        );
    }));
    steps.push(act(InputAction::ToggleDivisions));
    steps.push(show_reports());
    steps.extend(snap_as("tutorial/repair-06-jump"));
    steps.push(with(|stage| {
        stage.app.messages.panel.is_open = false;
        let branch = kit::block_where(stage, |p| p.y < 0.0);
        kit::edit_cells(stage, branch, &[cells(DVec3::Y, 20)]);
    }));
    steps.extend(snap_as("tutorial/repair-07-cells"));
    steps.push(with(kit::apply_cells));
    steps
}

/// The export over the broken file.
fn finish() -> Vec<Step> {
    let mut steps = vec![with(|stage| {
        kit::let_go(stage);
        // The × beside what the opening said.
        stage
            .app
            .messages
            .reports
            .replace_source(ReportSource::Import, []);
    })];
    steps.extend(overview());
    steps.push(show_reports());
    steps.extend(snap_as("tutorial/repair-08-clean"));
    steps.push(with(|stage| stage.app.messages.panel.is_open = false));
    steps.extend(kit::export("tutorial/repair-09-export"));
    steps
}
