//! Tutorial 1, "A backward-facing step": a 2D channel from three blocks, with cells refined
//! toward the walls, patches, the check and the export, then a changed step.

use glam::DVec3;
use mesh_model::PatchType;

use super::super::super::{Stage, Step};
use super::super::kit::{self, Graded, cells, graded};
use super::super::{act, pointer, snap_as, view_from, with};
use crate::app::element_section::Edit;
use crate::app::preferences::PreferencesTab;
use crate::editing::steps::StepAction;
use crate::input::shortcuts::InputAction;
use crate::selection::ElementKind;
use crate::ui::number_field::FieldUnit;
use crate::viewport::camera::StandardView;

/// The inlet channel: its length and height, and the thickness of the 2D mesh (mm).
const INLET: [f64; 3] = [20.0, 5.2, 1.0];
/// The length behind the step, and the step's height (mm).
const LENGTH: &str = "100";
const STEP: &str = "4.9";

/// The tutorial.
pub(super) fn steps() -> Vec<Step> {
    let parts = [blocks(), mesh(), patches(), change()];
    parts.into_iter().flatten().collect()
}

/// A new dictionary in millimetres and the three blocks.
fn blocks() -> Vec<Step> {
    let mut steps = Vec::from(kit::new_file_dialog("backward-step"));
    steps.extend(snap_as("tutorial/step-01-new"));
    steps.extend([
        with(|stage| stage.app.files.dialog = None),
        kit::new_case("backward-step", "mm"),
        act(InputAction::ShowPreferences),
        with(|stage| {
            let window = stage.app.settings.window.as_mut().expect("the window");
            window.tab = PreferencesTab::General;
        }),
    ]);
    steps.extend(snap_as("tutorial/step-02-units"));

    steps.extend([
        with(|stage| stage.app.settings.window = None),
        act(InputAction::SetStandardView(StandardView::Front)),
        pointer(|stage| stage.app.view.rect.center()),
        Step::Wait(0.3),
        act(InputAction::CreateBlock),
        with(|stage| {
            let block = kit::block_where(stage, |_| true);
            let at = DVec3::new(-INLET[0], 0.0, 0.0) * kit::factor(stage);
            stage.app.apply_element_edit(Edit::BlockTo(block, at));
            for (direction, length) in INLET.into_iter().enumerate() {
                let typed = kit::input(stage, &length.to_string(), FieldUnit::Length);
                let length = crate::app::step_moves::step_value(&typed, kit::factor(stage));
                let edit = Edit::BlockLength(block, direction, length);
                stage.app.apply_element_edit(edit);
            }
            stage.quiet();
        }),
        kit::no_pointer(),
        act(InputAction::FitAll),
    ]);
    steps.extend(snap_as("tutorial/step-03-inlet"));

    steps.push(with(|stage| {
        let outlet = kit::outer_faces(stage, |p| p.x.abs() < 1e-6);
        kit::extrude(stage, &outlet, LENGTH, None);
    }));
    steps.extend(near_step());
    steps.extend(snap_as("tutorial/step-04-extrude"));
    steps.push(with(|stage| {
        let bottom = kit::outer_faces(stage, |p| p.x > -1e-6 && p.y.abs() < 1e-6);
        kit::extrude(stage, &bottom, STEP, None);
    }));
    steps.extend(snap_as("tutorial/step-05-step"));
    steps
}

/// Looks at the step from the front, a little from above and the right.
fn near_step() -> Vec<Step> {
    let mut steps = view_from(DVec3::new(0.35, 0.3, 1.0));
    steps.extend([
        with(|stage| {
            let middle = DVec3::new(0.0, 0.0, 0.0);
            stage.app.view.panes.main_mut().zoom_about(middle, 0.35);
        }),
        Step::Wait(0.4),
    ]);
    steps
}

/// The middle block of the three: behind the inlet, above the step.
fn above(stage: &Stage<'_>) -> mesh_model::BlockId {
    kit::block_where(stage, |p| p.x > 0.0 && p.y > 0.0)
}

/// The cells: along the channel shrinking toward the step, across it toward the walls.
fn mesh() -> Vec<Step> {
    let mut steps = vec![with(|stage| {
        let inlet = kit::block_where(stage, |p| p.x < 0.0);
        let fine = [
            graded(DVec3::X, 40, Graded::End(0.1)),
            graded(DVec3::Y, 30, Graded::Both(0.05)),
            cells(DVec3::Z, 1),
        ];
        kit::edit_cells(stage, inlet, &fine);
    })];
    steps.extend(snap_as("tutorial/step-06-cells"));
    steps.extend([
        with(|stage| {
            kit::apply_cells(stage);
            let above = above(stage);
            kit::set_cells(stage, above, &[graded(DVec3::X, 120, Graded::Start(0.1))]);
            let below = kit::block_where(stage, |p| p.y < 0.0);
            kit::set_cells(stage, below, &[graded(DVec3::Y, 30, Graded::Both(0.05))]);
            kit::let_go(stage);
        }),
        act(InputAction::ToggleDivisions),
    ]);
    steps.extend(near_step());
    steps.extend(snap_as("tutorial/step-07-divisions"));
    steps
}

/// The patches, the check and the export.
fn patches() -> Vec<Step> {
    let mut steps = vec![
        act(InputAction::ToggleDivisions),
        with(|stage| {
            let inlet = kit::outer_faces(stage, |p| p.x < -INLET[0] + 1e-6);
            kit::open_assign(stage, &inlet, "inlet");
        }),
    ];
    steps.extend(view_from(DVec3::new(-0.8, 0.5, 1.0)));
    steps.extend(snap_as("tutorial/step-08-assign"));
    steps.push(with(|stage| {
        let inlet = kit::outer_faces(stage, |p| p.x < -INLET[0] + 1e-6);
        kit::assign(stage, &inlet, "inlet", PatchType::Patch);
        let outlet = kit::outer_faces(stage, |p| p.x > 99.0);
        kit::assign(stage, &outlet, "outlet", PatchType::Patch);
        let is_level = |y: f64| move |p: DVec3| (p.y - y).abs() < 1e-6;
        let mut walls = kit::outer_faces(stage, is_level(INLET[1]));
        walls.extend(kit::outer_faces(stage, is_level(0.0)));
        walls.extend(kit::outer_faces(stage, is_level(-4.9)));
        walls.extend(kit::outer_faces(stage, |p| p.x.abs() < 1e-6 && p.y < 1e-6));
        assert_eq!(walls.len(), 5, "the walls");
        kit::assign(stage, &walls, "walls", PatchType::Wall);
        stage.app.close_assign_window();
        kit::edit_default_patch(stage, "frontAndBack", &PatchType::Empty);
    }));
    steps.extend(near_step());
    steps.extend(snap_as("tutorial/step-09-default-patch"));
    steps.push(with(|stage| {
        kit::apply_patch_editor(stage);
        kit::let_go(stage);
        stage.app.messages.panel.is_open = true;
    }));
    steps.extend(snap_as("tutorial/step-10-check"));
    steps.push(with(|stage| stage.app.messages.panel.is_open = false));
    steps.extend(kit::export("tutorial/step-11-export"));
    steps
}

/// Another height of the step, typed in the step that made it.
fn change() -> Vec<Step> {
    let mut steps = vec![
        with(|stage| {
            let steps = stage.app.history.edits.steps().steps();
            let index = steps
                .iter()
                .rposition(|step| matches!(step.action, StepAction::Extrude { .. }))
                .expect("the step's extrusion");
            stage.app.step_tree.open = Some(index);
            stage.app.type_depth(index, "9.8");
            stage.quiet();
            assert_eq!(
                kit::points_where(stage, |p| (p.y + 9.8).abs() < 1e-6).len(),
                4
            );
            kit::assert_clean(stage, "with a higher step");
        }),
        act(InputAction::SetSelectionFilter(
            crate::selection::SelectionFilter::Only(ElementKind::Block),
        )),
    ];
    steps.extend(near_step());
    steps.extend(snap_as("tutorial/step-12-change"));
    steps
}
