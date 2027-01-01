//! Tutorial 3, "Flow past a cylinder": the channel of the DFG benchmark, its ring of blocks
//! from one revolved point.

use glam::DVec3;
use mesh_model::{PatchType, VertexId};

use super::super::super::{Stage, Step};
use super::super::kit::{self, AxisThrough, Graded, cells, graded};
use super::super::{act, snap_as, with};
use crate::app::step_tree::Typed;
use crate::editing::steps::StepAction;
use crate::input::shortcuts::InputAction;
use crate::selection::ElementKind;
use crate::ui::number_field::FieldUnit;
use crate::viewport::camera::StandardView;

/// The channel of Schäfer and Turek (m): the ring's side, the height and the whole length.
const RING: f64 = 0.4;
const HEIGHT: f64 = 0.41;
const LENGTH: f64 = 2.2;
/// The axis of the cylinder.
const AXIS: AxisThrough = AxisThrough {
    axis: 2,
    point: [0.2, 0.2, 0.0],
};

/// The tutorial.
pub(super) fn steps() -> Vec<Step> {
    let parts = [ring(), blocks(), mesh(), finish()];
    parts.into_iter().flatten().collect()
}

/// The four points on the cylinder's side of the ring, and the corners of the square round it,
/// each in the order below left, below right, above right, above left.
fn corners(stage: &Stage<'_>) -> ([VertexId; 4], [VertexId; 4]) {
    let r = 0.05 * std::f64::consts::FRAC_1_SQRT_2;
    let inner = [(-r, -r), (r, -r), (r, r), (-r, r)];
    let outer = [(0.0, 0.0), (RING, 0.0), (RING, HEIGHT), (0.0, HEIGHT)];
    (
        inner.map(|(x, y)| kit::point_at(stage, [0.2 + x, 0.2 + y, 0.0])),
        outer.map(|(x, y)| kit::point_at(stage, [x, y, 0.0])),
    )
}

/// The cylinder from one point, and the four faces between it and the square.
fn ring() -> Vec<Step> {
    let mut steps = vec![
        kit::new_case("cylinder", "m"),
        act(InputAction::SetStandardView(StandardView::Front)),
        with(|stage| {
            let point = kit::vertex(stage, ["0.25", "0.2", "0"]);
            kit::pick_points(stage, &[point]);
            kit::open_revolve(stage, AXIS, (None, 4), 24);
            stage
                .app
                .view
                .panes
                .main_mut()
                .zoom_about(DVec3::new(0.2, 0.2, 0.0), 0.25);
        }),
        act(InputAction::FitAll),
        Step::Wait(0.4),
    ];
    steps.extend(snap_as("tutorial/cylinder-01-revolve"));
    steps.push(with(|stage| {
        kit::apply_revolve(stage);
        assert_eq!(
            stage.app.pick.selection.points().len(),
            4,
            "they are picked"
        );
        let points = kit::points_where(stage, |_| true);
        assert_eq!(points.len(), 4, "the cylinder's points");
        kit::pick_points(stage, &points);
        kit::rotate(stage, AXIS, 45.0);
    }));
    steps.push(act(InputAction::FitAll));
    steps.extend(snap_as("tutorial/cylinder-02-turned"));
    steps.push(with(|stage| {
        kit::let_go(stage);
        for (x, y) in [("0", "0"), ("0.4", "0"), ("0.4", "0.41"), ("0", "0.41")] {
            kit::vertex(stage, [x, y, "0"]);
        }
        let (inner, outer) = corners(stage);
        // The face on the right, picked for the picture.
        kit::pick_points(stage, &[inner[1], outer[1], outer[2], inner[2]]);
    }));
    steps.push(act(InputAction::FitAll));
    steps.extend(snap_as("tutorial/cylinder-03-points"));
    steps.push(with(|stage| {
        let (inner, outer) = corners(stage);
        for i in [1, 2, 3, 0] {
            let next = (i + 1) % 4;
            kit::face(stage, &[inner[i], outer[i], outer[next], inner[next]]);
        }
        kit::let_go(stage);
        assert_eq!(kit::outer_faces(stage, |_| true).len(), 4, "the ring");
    }));
    steps.extend(snap_as("tutorial/cylinder-04-faces"));
    steps
}

/// The slab, and the channel behind the ring.
fn blocks() -> Vec<Step> {
    let mut steps = vec![with(|stage| {
        let ring = kit::outer_faces(stage, |_| true);
        kit::extrude(stage, &ring, "0.01", Some(1));
    })];
    steps.extend(super::super::view_from(DVec3::new(0.5, 0.5, 1.0)));
    steps.extend(snap_as("tutorial/cylinder-05-slab"));
    steps.push(with(|stage| {
        let right = kit::outer_faces(stage, |p| (p.x - RING).abs() < 1e-6);
        kit::extrude(stage, &right, "1.8", Some(80));
        assert_eq!(kit::n_blocks(stage), 5, "the ring and the channel");
    }));
    steps.extend(super::super::view_from(DVec3::new(0.3, 0.4, 1.0)));
    steps.extend(snap_as("tutorial/cylinder-06-channel"));
    steps
}

/// The cells: small at the cylinder, growing outward and along the channel.
fn mesh() -> Vec<Step> {
    let mut steps = vec![with(|stage| {
        let below = kit::block_where(stage, |p| p.x < RING && p.y < 0.1);
        let outward = [
            graded(-DVec3::Y, 32, Graded::Ratio(8.0)),
            cells(DVec3::X, 32),
        ];
        kit::edit_cells(stage, below, &outward);
    })];
    steps.extend([act(InputAction::SetStandardView(StandardView::Front))]);
    steps.extend(near_ring());
    steps.extend(snap_as("tutorial/cylinder-07-cells"));
    steps.push(with(|stage| {
        kit::apply_cells(stage);
        let left = kit::block_where(stage, |p| p.x < 0.1);
        let right = kit::block_where(stage, |p| p.x > 0.3 && p.x < RING);
        for block in [left, right] {
            kit::set_cells(stage, block, &[cells(DVec3::Y, 32)]);
        }
        let above = kit::block_where(stage, |p| p.x < RING && p.y > 0.3);
        kit::set_cells(stage, above, &[cells(DVec3::X, 32)]);
        let channel = kit::block_where(stage, |p| p.x > RING);
        kit::set_cells(stage, channel, &[graded(DVec3::X, 100, Graded::Ratio(2.5))]);
        kit::let_go(stage);
    }));
    steps.push(act(InputAction::ToggleDivisions));
    steps.extend(near_ring());
    steps.extend(snap_as("tutorial/cylinder-08-divisions"));
    steps
}

/// The ring filling the view.
fn near_ring() -> Vec<Step> {
    vec![
        act(InputAction::FitAll),
        Step::Wait(0.4),
        with(|stage| {
            let middle = DVec3::new(0.25, 0.2, 0.0);
            stage.app.view.panes.main_mut().zoom_about(middle, 0.3);
        }),
        Step::Wait(0.4),
    ]
}

/// The patches, the check and the export.
fn finish() -> Vec<Step> {
    let mut steps = vec![with(|stage| {
        let round = |p: DVec3| (p.truncate().distance(glam::DVec2::splat(0.2)) - 0.05).abs() < 1e-6;
        let cylinder = kit::outer_faces(stage, round);
        assert_eq!(cylinder.len(), 4, "the cylinder");
        kit::open_assign(stage, &cylinder, "cylinder");
        stage.app.patching.dialog.new_type =
            crate::app::patch_types::TypeFields::of(&PatchType::Wall, 1.0);
    })];
    steps.extend(super::super::view_from(DVec3::new(0.5, 0.5, 1.0)));
    steps.extend([
        with(|stage| {
            let middle = DVec3::new(0.25, 0.2, 0.0);
            stage.app.view.panes.main_mut().zoom_about(middle, 0.3);
        }),
        Step::Wait(0.4),
    ]);
    steps.extend(snap_as("tutorial/cylinder-09-assign"));
    steps.push(with(|stage| {
        let picked: Vec<Vec<VertexId>> = stage
            .app
            .pick
            .selection
            .explicit(ElementKind::Face)
            .iter()
            .cloned()
            .collect();
        kit::assign(stage, &picked, "cylinder", PatchType::Wall);
        let is_at = |axis: usize, at: f64| move |p: DVec3| (p[axis] - at).abs() < 1e-6;
        let inlet = kit::outer_faces(stage, is_at(0, 0.0));
        kit::assign(stage, &inlet, "inlet", PatchType::Patch);
        let outlet = kit::outer_faces(stage, is_at(0, LENGTH));
        kit::assign(stage, &outlet, "outlet", PatchType::Patch);
        let mut walls = kit::outer_faces(stage, is_at(1, 0.0));
        walls.extend(kit::outer_faces(stage, is_at(1, HEIGHT)));
        assert_eq!(walls.len(), 4, "the walls");
        kit::assign(stage, &walls, "walls", PatchType::Wall);
        stage.app.close_assign_window();
        kit::edit_default_patch(stage, "frontAndBack", &PatchType::Empty);
        kit::apply_patch_editor(stage);
        kit::let_go(stage);
        stage.app.messages.panel.is_open = true;
    }));
    steps.extend(super::super::view_from(DVec3::new(0.3, 0.4, 1.0)));
    steps.push(with(|stage| stage.app.messages.panel.is_open = true));
    steps.extend(snap_as("tutorial/cylinder-10-check"));
    steps.push(with(|stage| stage.app.messages.panel.is_open = false));
    steps.extend(kit::export("tutorial/cylinder-11-export"));
    // "Try this": another radius.
    steps.push(with(|stage| {
        let x = kit::input(stage, "0.27", FieldUnit::Length);
        let n_off = kit::change_step(stage, |_, action| {
            matches!(action, StepAction::Vertex { .. }).then(|| Typed::Coordinate(0, 0, x.clone()))
        });
        assert_eq!(n_off, 0, "every step is carried out");
        let is_round = |p: DVec3| (p.truncate().distance(glam::DVec2::splat(0.2)) - 0.07).abs();
        assert_eq!(kit::points_where(stage, |p| is_round(p) < 1e-6).len(), 8);
        kit::assert_clean(stage, "with a larger cylinder");
    }));
    steps
}
