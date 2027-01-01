//! Tutorial 5, "A nozzle with variables": an axisymmetric wedge whose sizes are variables, and
//! another nozzle from the same steps.

use glam::DVec3;
use mesh_model::PatchType;

use super::super::super::Step;
use super::super::kit::{self, AxisThrough, Graded, cells, graded};
use super::super::{act, snap_as, view_from, with};
use crate::input::shortcuts::InputAction;
use crate::selection::ElementKind;
use crate::viewport::camera::StandardView;

/// The variables, as typed.
const VARIABLES: [(&str, &str); 6] = [
    ("Rin", "20.0"),
    ("Rt", "8.0"),
    ("Rout", "14.0"),
    ("Lin", "2*Rin"),
    ("Lout", "5*Rout"),
    ("n", "30"),
];
/// The nozzle's axis.
const AXIS: AxisThrough = AxisThrough {
    axis: 0,
    point: [0.0; 3],
};

/// The tutorial.
pub(super) fn steps() -> Vec<Step> {
    let parts = [outline(), wedge(), finish(), change()];
    parts.into_iter().flatten().collect()
}

/// The variables, the points and the two faces.
fn outline() -> Vec<Step> {
    let mut steps = vec![
        kit::new_case("nozzle", "mm"),
        act(InputAction::Variables),
        with(|stage| kit::variables(stage, &VARIABLES)),
    ];
    steps.extend(snap_as("tutorial/nozzle-01-variables"));
    steps.extend([
        act(InputAction::SetStandardView(StandardView::Front)),
        with(|stage| {
            for at in [
                ["0", "0", "0"],
                ["Lin", "0", "0"],
                ["Lin + Lout", "0", "0"],
                ["Lin + Lout", "Rout", "0"],
                ["Lin", "Rt", "0"],
                ["0", "Rin", "0"],
            ] {
                kit::vertex(stage, at);
            }
        }),
        act(InputAction::FitAll),
        Step::Wait(0.4),
    ]);
    steps.extend(snap_as("tutorial/nozzle-02-points"));
    steps.push(with(|stage| {
        let at = |x: f64, y: f64| kit::point_at(stage, [x, y, 0.0]);
        let (axis, wall) = (
            [at(0.0, 0.0), at(40.0, 0.0), at(110.0, 0.0)],
            [at(0.0, 20.0), at(40.0, 8.0), at(110.0, 14.0)],
        );
        kit::face(stage, &[axis[0], axis[1], wall[1], wall[0]]);
        kit::face(stage, &[axis[1], axis[2], wall[2], wall[1]]);
        stage.app.variables.is_window_open = false;
        stage.app.step_tree.open = None;
        let curve = [DVec3::new(13.0, 18.0, 0.0), DVec3::new(27.0, 9.0, 0.0)];
        let shape = mesh_model::LineShape::Spline(curve.to_vec());
        kit::edit_shape(stage, [wall[0], wall[1]], &shape);
    }));
    steps.extend(snap_as("tutorial/nozzle-03-faces"));
    steps
}

/// The wedge, and its cells.
fn wedge() -> Vec<Step> {
    let mut steps = vec![with(|stage| {
        kit::apply_shape(stage);
        let faces = kit::outer_faces(stage, |_| true);
        kit::pick(stage, ElementKind::Face, &faces);
        kit::rotate(stage, AXIS, -2.5);
    })];
    steps.extend(view_from(DVec3::new(0.35, 0.4, 1.0)));
    steps.extend(snap_as("tutorial/nozzle-04-turned"));
    steps.push(with(|stage| {
        stage.app.leave_transform_tools();
        kit::open_revolve(stage, AXIS, (Some(5.0), 1), 1);
    }));
    steps.extend(snap_as("tutorial/nozzle-05-revolve"));
    steps.push(with(|stage| {
        kit::apply_revolve(stage);
        assert_eq!(kit::n_blocks(stage), 2, "the two halves");
        let inlet = kit::block_where(stage, |p| p.x < 40.0);
        let wanted = [
            cells(DVec3::X, 40),
            graded(DVec3::Y, 30, Graded::Ratio(0.2)),
        ];
        kit::edit_cells(stage, inlet, &wanted);
        kit::link_cells(stage, DVec3::Y, "n");
    }));
    steps.extend(snap_as("tutorial/nozzle-06-cells"));
    steps.push(with(|stage| {
        kit::apply_cells(stage);
        let outlet = kit::block_where(stage, |p| p.x > 40.0);
        kit::set_cells(stage, outlet, &[cells(DVec3::X, 70)]);
        kit::let_go(stage);
    }));
    steps
}

/// The patches, the check and the export.
fn finish() -> Vec<Step> {
    let mut steps = vec![with(|stage| {
        let back = kit::outer_faces(stage, |p| p.z < 1e-6);
        let front = kit::outer_faces(stage, |p| p.z > -1e-6);
        assert_eq!((back.len(), front.len()), (2, 2), "the sides of the wedge");
        kit::assign(stage, &back, "wedgeBack", PatchType::Wedge);
        kit::let_go(stage);
        kit::open_assign(stage, &front, "wedgeFront");
        stage.app.patching.dialog.new_type =
            crate::app::patch_types::TypeFields::of(&PatchType::Wedge, 1.0);
    })];
    steps.extend(snap_as("tutorial/nozzle-07-wedge-patches"));
    steps.push(with(|stage| {
        let front = kit::outer_faces(stage, |p| p.z > -1e-6);
        kit::assign(stage, &front, "wedgeFront", PatchType::Wedge);
        let inlet = kit::outer_faces(stage, |p| p.x.abs() < 1e-6);
        kit::assign(stage, &inlet, "inlet", PatchType::Patch);
        let outlet = kit::outer_faces(stage, |p| (p.x - 110.0).abs() < 1e-6);
        kit::assign(stage, &outlet, "outlet", PatchType::Patch);
        stage.app.close_assign_window();
        kit::edit_default_patch(stage, "walls", &PatchType::Wall);
        kit::apply_patch_editor(stage);
        kit::let_go(stage);
        stage.act(InputAction::ToggleDivisions);
        stage.app.messages.panel.is_open = true;
    }));
    steps.extend(view_from(DVec3::new(0.3, 0.4, 1.0)));
    steps.push(with(|stage| stage.app.messages.panel.is_open = true));
    steps.extend(snap_as("tutorial/nozzle-08-check"));
    steps.push(with(|stage| stage.app.messages.panel.is_open = false));
    steps.extend(kit::export("tutorial/nozzle-09-export"));
    steps
}

/// Another nozzle: a wider throat, and more cells across.
fn change() -> Vec<Step> {
    let mut steps = vec![with(|stage| {
        kit::let_go(stage);
        stage.act(InputAction::Variables);
        kit::variables(stage, &[("Rt", "12.0"), ("Rout", "25.0"), ("n", "20")]);
        stage.quiet();
        let height = |x: f64, y: f64| {
            let r = |p: DVec3| p.truncate().with_x(0.0).length().hypot(p.z);
            kit::points_where(stage, |p| (p.x - x).abs() < 1e-6 && (r(p) - y).abs() < 1e-6)
        };
        assert_eq!(height(40.0, 12.0).len(), 2, "the throat");
        assert_eq!(height(165.0, 25.0).len(), 2, "the outlet");
        kit::assert_clean(stage, "with a wider throat");
    })];
    steps.extend(view_from(DVec3::new(0.3, 0.4, 1.0)));
    steps.extend(snap_as("tutorial/nozzle-10-changed"));
    steps
}
