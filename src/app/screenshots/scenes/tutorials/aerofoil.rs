//! Tutorial 4, "An aerofoil in a C-grid": the NACA 0012 with a typed spline, its upper half
//! mirrored, and the wake.

use glam::DVec3;
use mesh_model::{LineShape, PatchType, VertexId};

use super::super::super::{Stage, Step};
use super::super::kit::{self, Graded, cells, graded};
use super::super::{act, snap_as, view_from, with};
use crate::app::replicate_window::DirectionChoice;
use crate::input::shortcuts::{InputAction, ReplicateKind};
use crate::viewport::camera::StandardView;

/// Where the points of the two splines are along the chord, before and behind the thickest
/// place.
const FRONT: [f64; 7] = [0.0015, 0.006, 0.015, 0.035, 0.07, 0.13, 0.21];
const REAR: [f64; 5] = [0.4, 0.52, 0.66, 0.8, 0.92];
/// The thickest place, where the two blocks of a side meet.
const THICKEST: f64 = 0.3;
/// Where their shared edge meets the far field: 40° round from above the trailing edge.
const SPLIT: [f64; 2] = [-6.7135, 9.1925];
/// The far field: how far it is from the trailing edge, and the length of the wake (chords).
const FAR: f64 = 12.0;

/// The upper side of the NACA 0012 with a closed trailing edge, as the tutorial's table has it.
fn upper(x: f64) -> f64 {
    let y = 0.6
        * (0.2969 * x.sqrt() - 0.1260 * x - 0.3516 * x * x + 0.2843 * x.powi(3)
            - 0.1036 * x.powi(4));
    (y * 1.0e5).round() / 1.0e5
}

/// The tutorial.
pub(super) fn steps() -> Vec<Step> {
    let parts = [profile(), blocks(), mesh(), finish()];
    parts.into_iter().flatten().collect()
}

/// The leading edge, the thickest place and the trailing edge, then the points of the far
/// field: above the trailing edge, where the blocks meet, and in front.
fn corners(stage: &Stage<'_>) -> [VertexId; 6] {
    let near = [[0.0, 0.0], [THICKEST, upper(THICKEST)], [1.0, 0.0]];
    let far = [[1.0, FAR], SPLIT, [1.0 - FAR, 0.0]];
    let all = [near[0], near[1], near[2], far[0], far[1], far[2]];
    all.map(|[x, y]| kit::point_at(stage, [x, y, 0.0]))
}

/// The points of a spline of the upper side.
fn spline(along: &[f64]) -> LineShape {
    let points = along.iter().map(|x| DVec3::new(*x, upper(*x), 0.0));
    LineShape::Spline(points.collect())
}

/// An arc of the far field, through its point `degrees` up from the front.
fn arc_at(degrees: f64) -> LineShape {
    let (sin, cos) = degrees.to_radians().sin_cos();
    LineShape::ArcThroughPoint(DVec3::new(1.0 - FAR * cos, FAR * sin, 0.0))
}

/// The aerofoil filling the view, from the front.
fn near_aerofoil(factor: f64) -> Vec<Step> {
    vec![
        act(InputAction::FitAll),
        Step::Wait(0.4),
        with(move |stage| {
            let middle = DVec3::new(0.5, 0.0, 0.0);
            let view = stage.app.view.panes.main_mut();
            view.zoom_about(middle, factor);
        }),
        Step::Wait(0.4),
    ]
}

/// The face above the aerofoil, with the spline and the arc.
fn profile() -> Vec<Step> {
    let mut steps = vec![
        kit::new_case("aerofoil", "m"),
        act(InputAction::SetStandardView(StandardView::Front)),
        with(|stage| {
            let thickest = upper(THICKEST).to_string();
            let near = [("0", "0"), ("0.3", thickest.as_str()), ("1", "0")];
            for (x, y) in near
                .into_iter()
                .chain([("1", "12"), ("-6.7135", "9.1925"), ("-11", "0")])
            {
                kit::vertex(stage, [x, y, "0"]);
            }
            let [nose, thickest, tail, behind, above, front] = corners(stage);
            kit::face(stage, &[nose, thickest, above, front]);
            kit::face(stage, &[thickest, tail, behind, above]);
        }),
        act(InputAction::FitAll),
        Step::Wait(0.4),
    ];
    steps.extend(snap_as("tutorial/aerofoil-01-face"));
    steps.push(with(|stage| {
        let [nose, thickest, tail, ..] = corners(stage);
        kit::edit_shape(stage, [thickest, tail], &spline(&REAR));
        kit::apply_shape(stage);
        kit::edit_shape(stage, [nose, thickest], &spline(&FRONT));
    }));
    steps.extend(near_aerofoil(0.045));
    steps.extend(snap_as("tutorial/aerofoil-02-spline"));
    steps.push(with(|stage| {
        kit::apply_shape(stage);
        let [_, _, _, behind, above, front] = corners(stage);
        kit::edit_shape(stage, [above, behind], &arc_at(70.0));
        kit::apply_shape(stage);
        kit::edit_shape(stage, [front, above], &arc_at(25.0));
    }));
    steps.extend([act(InputAction::FitAll), Step::Wait(0.4)]);
    steps.extend(snap_as("tutorial/aerofoil-03-arc"));
    steps
}

/// The block, its mirror image and the wake.
fn blocks() -> Vec<Step> {
    let mut steps = vec![with(|stage| {
        kit::apply_shape(stage);
        let faces = kit::outer_faces(stage, |_| true);
        kit::extrude(stage, &faces, "1", Some(1));
        // The cells before the copy, so that both halves have them.
        let front = kit::block_where(stage, |p| p.x < -2.0);
        let wanted = [
            // Along the nose, and out to the far field.
            graded(DVec3::new(1.0, 2.0, 0.0), 40, Graded::Ratio(6.0)),
            graded(DVec3::new(-2.0, 1.0, 0.0), 80, Graded::Ratio(1000.0)),
        ];
        kit::edit_cells(stage, front, &wanted);
    })];
    steps.extend(view_from(DVec3::new(0.0, 0.0, 1.0)));
    steps.extend(snap_as("tutorial/aerofoil-04-cells"));
    steps.push(with(|stage| {
        kit::apply_cells(stage);
        let rear = kit::block_where(stage, |p| p.x > -2.0);
        kit::set_cells(stage, rear, &[graded(DVec3::X, 50, Graded::Ratio(0.25))]);
        let upper = kit::blocks_where(stage, |_| true);
        kit::pick_blocks(stage, &upper);
        stage.act(InputAction::Replicate(ReplicateKind::Mirror));
        let window = stage.app.windows.replicate.as_mut().expect("the dialog");
        window.point = DVec3::ZERO;
        window.direction = DirectionChoice::Axis(1);
    }));
    steps.extend(view_from(DVec3::new(0.3, 0.3, 1.0)));
    steps.extend(snap_as("tutorial/aerofoil-05-mirror"));
    steps.push(with(|stage| {
        kit::apply_pattern(stage);
        let behind = kit::outer_faces(stage, |p| (p.x - 1.0).abs() < 1e-6);
        assert_eq!(behind.len(), 2, "above and below the trailing edge");
        kit::extrude(stage, &behind, "12", Some(60));
        assert_eq!(kit::n_blocks(stage), 6, "two halves and two wakes");
    }));
    steps.extend(view_from(DVec3::new(0.3, 0.3, 1.0)));
    steps.extend(snap_as("tutorial/aerofoil-06-wake"));
    steps
}

/// The wake's cells, and all of them.
fn mesh() -> Vec<Step> {
    let mut steps = vec![with(|stage| {
        let wake = kit::block_where(stage, |p| p.x > 5.0 && p.y > 0.0);
        kit::edit_cells(stage, wake, &[cells(DVec3::X, 60)]);
        kit::grade_edges(stage, DVec3::X, |p| p.y.abs() < 1.0, 150.0);
        kit::grade_edges(stage, DVec3::X, |p| p.y.abs() > 1.0, 6.0);
        kit::apply_cells(stage);
        let below = kit::block_where(stage, |p| p.x > 5.0 && p.y < 0.0);
        kit::edit_cells(stage, below, &[]);
        kit::grade_edges(stage, DVec3::X, |p| p.y.abs() > 1.0, 6.0);
        kit::apply_cells(stage);
        kit::let_go(stage);
    })];
    steps.extend([
        act(InputAction::ToggleDivisions),
        act(InputAction::SetStandardView(StandardView::Front)),
    ]);
    steps.extend(near_aerofoil(0.05));
    steps.extend(snap_as("tutorial/aerofoil-07-divisions"));
    steps.extend([act(InputAction::FitAll), Step::Wait(0.4)]);
    steps.extend(snap_as("tutorial/aerofoil-08-all"));
    steps
}

/// The patches, the check and the export.
fn finish() -> Vec<Step> {
    let mut steps = vec![with(|stage| {
        let is_near = |p: DVec3| p.x > -1e-6 && p.x < 1.0 + 1e-6 && p.y.abs() < 0.1;
        let aerofoil = kit::outer_faces(stage, is_near);
        assert_eq!(aerofoil.len(), 4, "the upper and the lower side");
        kit::assign(stage, &aerofoil, "aerofoil", PatchType::Wall);
        let outlet = kit::outer_faces(stage, |p| (p.x - 1.0 - FAR).abs() < 1e-6);
        kit::assign(stage, &outlet, "outlet", PatchType::Patch);
        let mut far = kit::outer_faces(stage, |p| {
            (p.truncate().distance(glam::DVec2::X) - FAR).abs() < 1e-3
                || (p.y.abs() - FAR).abs() < 1e-6
        });
        far.retain(|face| !outlet.contains(face));
        assert_eq!(far.len(), 6, "the far field");
        kit::assign(stage, &far, "farField", PatchType::Patch);
        kit::edit_default_patch(stage, "frontAndBack", &PatchType::Empty);
        kit::apply_patch_editor(stage);
        kit::let_go(stage);
        stage.app.messages.panel.is_open = true;
    })];
    steps.extend(view_from(DVec3::new(-0.6, 0.5, 1.0)));
    steps.push(with(|stage| stage.app.messages.panel.is_open = true));
    steps.extend(snap_as("tutorial/aerofoil-09-check"));
    steps.push(with(|stage| stage.app.messages.panel.is_open = false));
    steps.extend(kit::export("tutorial/aerofoil-10-export"));
    steps
}
