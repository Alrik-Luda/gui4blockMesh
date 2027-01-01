//! Tutorial 2, "A pipe bend with wall layers": the O-grid from the templates, its layers at
//! the wall, the bend by Revolve, and the outlet leg.

use glam::DVec3;

use super::super::super::Step;
use super::super::kit::{self, AxisThrough, Graded, cells, graded};
use super::super::{snap_as, view_from, with};
use crate::app::patches::TargetChoice;
use crate::app::step_tree::Typed;
use crate::editing::step_builds::{Build, TEMPLATE_SIZES, TemplateValue};
use crate::editing::steps::{StepAction, StepValue};
use crate::editing::templates::TemplateKind;
use crate::input::shortcuts::InputAction;
use crate::selection::ElementKind;

/// The pipe's radius, the length of its legs and the radius of the bend (mm).
const RADIUS: f64 = 25.0;
const LEG: f64 = 150.0;
const BEND: f64 = 75.0;
/// The first cell at the wall (mm).
const FIRST: f64 = 0.2;

/// The tutorial.
pub(super) fn steps() -> Vec<Step> {
    let parts = [section(), sweep(), finish()];
    parts.into_iter().flatten().collect()
}

/// The template and its cells.
fn section() -> Vec<Step> {
    let mut steps = vec![
        kit::new_case("pipe-bend", "mm"),
        with(|stage| {
            stage.app.open_template_window();
            let unit = kit::factor(stage);
            let window = stage.app.windows.template.as_mut().expect("the window");
            window.kind = TemplateKind::OGrid;
            window.group = TemplateKind::OGrid.group();
            window.size.radius = RADIUS * unit;
            window.size.depth = LEG * unit;
            window.size.cells = 20;
        }),
    ];
    steps.extend(snap_as("tutorial/pipe-01-template"));
    steps.push(with(|stage| {
        stage.app.insert_template();
        stage.app.windows.template = None;
        kit::let_go(stage);
        assert_eq!(kit::n_blocks(stage), 5, "a core and four blocks round it");
    }));
    steps.extend(view_from(DVec3::new(0.7, 0.5, 1.0)));
    steps.extend(snap_as("tutorial/pipe-02-inserted"));
    steps.push(with(|stage| {
        let right = kit::block_where(stage, |p| p.x > 5.0 && p.y.abs() < 1.0);
        let wanted = [
            graded(DVec3::X, 20, Graded::End(FIRST)),
            cells(DVec3::Z, 50),
        ];
        kit::edit_cells(stage, right, &wanted);
    }));
    steps.extend(snap_as("tutorial/pipe-03-layers"));
    steps
}

/// The bend and the second leg.
fn sweep() -> Vec<Step> {
    let mut steps = vec![with(|stage| {
        kit::apply_cells(stage);
        let end = kit::outer_faces(stage, |p| (p.z - LEG).abs() < 1e-6);
        assert_eq!(end.len(), 5, "the end of the pipe");
        kit::pick(stage, ElementKind::Face, &end);
        let about = AxisThrough {
            axis: 1,
            point: [BEND, 0.0, LEG],
        };
        kit::open_revolve(stage, about, (Some(30.0), 3), 14);
    })];
    steps.extend(view_from(DVec3::new(-0.4, 0.7, 1.0)));
    steps.extend([
        with(|stage| {
            // Far enough away for the outline of the bend.
            let start = DVec3::new(-RADIUS, 0.0, 0.0) * kit::factor(stage);
            stage.app.view.panes.main_mut().zoom_about(start, 1.8);
        }),
        Step::Wait(0.4),
    ]);
    steps.extend(snap_as("tutorial/pipe-04-revolve"));
    steps.push(with(|stage| {
        kit::apply_revolve(stage);
        let picked = stage.app.pick.selection.explicit(ElementKind::Face).len();
        assert_eq!(picked, 5, "the end of the bend is picked");
        assert_eq!(kit::n_blocks(stage), 20, "the pipe and three segments");
        let end = kit::outer_faces(stage, |p| (p.x - BEND).abs() < 1e-3);
        assert_eq!(end.len(), 5, "the end of the bend");
        kit::extrude(stage, &end, "150", Some(50));
    }));
    steps.extend(view_from(DVec3::new(-0.4, 0.7, 1.0)));
    steps.extend(snap_as("tutorial/pipe-05-leg"));
    steps
}

/// The patches, the check and the export.
fn finish() -> Vec<Step> {
    let mut steps = vec![with(|stage| {
        kit::let_go(stage);
        stage.app.messages.panel.is_open = true;
    })];
    steps.extend(snap_as("tutorial/pipe-06-check"));
    steps.push(with(|stage| {
        stage.app.messages.panel.is_open = false;
        let bare = kit::outer_faces(stage, |p| p.z > LEG - 1e-3);
        let ends = kit::outer_faces(stage, |p| (p.x - BEND - LEG).abs() < 1e-3);
        let bare: Vec<_> = bare.into_iter().filter(|f| !ends.contains(f)).collect();
        assert_eq!(bare.len(), 16, "the wall of the bend and the second leg");
        kit::pick(stage, ElementKind::Face, &bare);
        stage.act(InputAction::ToggleAssignPatch);
        stage.app.patching.dialog.target = TargetChoice::Existing("wall".to_string());
        stage.quiet();
    }));
    steps.extend(snap_as("tutorial/pipe-07-wall"));
    steps.push(with(|stage| {
        stage.act(InputAction::AssignToTarget);
        stage.app.close_assign_window();
        kit::let_go(stage);
        for (name, n) in [("inlet", 5), ("outlet", 5), ("wall", 20)] {
            assert_eq!(kit::patch_faces(stage, name), n, "{name}");
        }
        stage.act(InputAction::ToggleDivisions);
    }));
    steps.extend(view_from(DVec3::new(0.2, 0.3, -1.0)));
    steps.extend(snap_as("tutorial/pipe-08-inlet"));
    steps.extend(kit::export("tutorial/pipe-09-export"));
    // "Try this": a bend by 60°, then a wider pipe.
    steps.push(with(|stage| {
        let n_off = kit::change_step(stage, |_, action| {
            let StepAction::Build(build) = action else {
                return None;
            };
            let mut build = build.clone();
            let Build::Revolve { angle, .. } = &mut *build else {
                return None;
            };
            *angle = Some(StepValue::number(20.0));
            Some(Typed::Build(build))
        });
        assert_eq!(n_off, 0, "every step is carried out");
        let unit = kit::factor(stage);
        let n_off = kit::change_step(stage, |_, action| {
            let StepAction::Build(build) = action else {
                return None;
            };
            let mut build = build.clone();
            let Build::Template { sizes, .. } = &mut *build else {
                return None;
            };
            let radius = TEMPLATE_SIZES
                .iter()
                .position(|size| *size == TemplateValue::Radius);
            sizes[radius.expect("a radius")] = StepValue::number(30.0 * unit);
            Some(Typed::Build(build))
        });
        assert_eq!(n_off, 0, "every step is carried out");
        // The cells inside the shorter bend are small now; nothing else is wrong.
        let problems = kit::problems(stage, &["jump in size"]);
        assert!(problems.is_empty(), "{problems:#?}");
    }));
    steps
}
