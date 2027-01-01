//! Part 1 of the turbine: a quarter of the inlet pipe as an O-grid, its core ending on the hub
//! cap's cone, the outer blocks carried over the cap, mirrored and copied round the axis.

use glam::DVec3;
use mesh_model::{LineShape, PatchType};

use super::super::super::super::{Stage, Step};
use super::super::super::kit::{self, cells};
use super::super::super::{act, model, snap_as, view_from, with};
use super::{
    AXIS, Z_INLET, Z_ROTOR_IN, angle, between, faces_at, is_at, make_arc, radius, tangent, tidy,
};
use crate::app::preferences::PreferencesTab;
use crate::app::replicate_window::DirectionChoice;
use crate::input::shortcuts::{InputAction, ReplicateKind};
use crate::selection::{ElementKind, SelectionFilter};
use crate::viewport::camera::StandardView;

/// The O-grid core: the middle of a side, and a corner; how far the corner's point lies up the
/// cone.
const SIDE: f64 = 17.0;
const CORNER: f64 = 15.0;
const CORNER_UP: f64 = 21.21;
/// The pipe's wall, and its point at 45°.
const PIPE: f64 = 50.0;
const PIPE_45: f64 = PIPE * std::f64::consts::FRAC_1_SQRT_2;
/// The hub and the shroud at the rotor's inlet.
const HUB: f64 = 40.0;
const SHROUD: f64 = 64.03;
/// The point of the shroud's arc over the cap, at 0° (r, z).
const SHROUD_ARC: [f64; 2] = [58.08, 30.0];

/// The part.
pub(super) fn steps() -> Vec<Step> {
    let parts = [start(), pipe(), cap(), shape_cap(), round()];
    parts.into_iter().flatten().collect()
}

/// The preferences and the anchored tip of the cap.
fn start() -> Vec<Step> {
    let mut steps = vec![
        kit::new_case("turbine", "mm"),
        with(|stage| stage.app.settings.overrides.closes_automatically = Some(true)),
        act(InputAction::ShowPreferences),
        with(|stage| {
            let window = stage.app.settings.window.as_mut().expect("the window");
            window.tab = PreferencesTab::Editing;
        }),
    ];
    steps.extend(snap_as("tutorial/turbine-01-editing"));
    steps.extend([
        with(|stage| {
            stage.app.settings.window = None;
            stage.act(InputAction::SetStandardView(StandardView::Front));
            kit::vertex(stage, ["0", "0", "0"]);
        }),
        act(InputAction::FitAll),
    ]);
    steps.extend(snap_as("tutorial/turbine-02-anchored"));
    steps.push(act(InputAction::ToggleRelationMarks));
    steps
}

/// The inlet face and the pipe.
fn pipe() -> Vec<Step> {
    let mut steps = vec![
        with(|stage| {
            let middle = kit::vertex(stage, ["0", "0", "-100"]);
            let side = kit::vertex(stage, ["17", "0", "-100"]);
            let corner = kit::vertex(stage, ["15", "15", "-100"]);
            let other = kit::vertex(stage, ["0", "17", "-100"]);
            kit::join(stage, &[middle, side, corner, other, middle]);
            let wall = kit::vertex(stage, ["50", "0", "-100"]);
            kit::pick_points(stage, &[wall]);
            stage.app.close_tool_windows();
            kit::open_revolve(stage, AXIS, (Some(45.0), 1), 10);
        }),
        act(InputAction::FitAll),
        Step::Wait(0.4),
    ];
    steps.extend(snap_as("tutorial/turbine-03-wall"));
    steps.push(with(|stage| {
        kit::apply_revolve(stage);
        let at = |x, y| kit::point_at(stage, [x, y, Z_INLET]);
        let (side, corner) = (at(SIDE, 0.0), at(CORNER, CORNER));
        let (wall, wall_45) = (at(PIPE, 0.0), at(PIPE_45, PIPE_45));
        kit::join(stage, &[side, wall]);
        kit::join(stage, &[wall_45, corner]);
        kit::let_go(stage);
        assert_eq!(kit::outer_faces(stage, |_| true).len(), 2, "the inlet");
    }));
    steps.extend(snap_as("tutorial/turbine-04-inlet"));
    steps.push(with(|stage| {
        let faces = kit::outer_faces(stage, |_| true);
        kit::extrude(stage, &faces, "100", Some(25));
    }));
    steps.extend(view_from(DVec3::new(1.0, 0.8, 0.6)));
    steps.extend(snap_as("tutorial/turbine-05-pipe"));
    steps
}

/// The core's end on the cone, and the face at the rotor's inlet.
fn cap() -> Vec<Step> {
    let mut steps = vec![with(|stage| {
        kit::let_go(stage);
        let both = kit::points_at(stage, [0.0; 3]);
        assert_eq!(both.len(), 2, "the tip and the core's end");
        kit::pick_points(stage, &both);
        stage.act(InputAction::MergePoints);
        let window = stage.app.windows.merge.as_mut().expect("the window");
        window.how = 0;
        let first = window.points.iter().min().copied();
        window.kept = (window.points.iter())
            .position(|p| Some(*p) == first)
            .expect("the anchored tip");
    })];
    steps.extend(snap_as("tutorial/turbine-06-merge"));
    steps.push(with(|stage| {
        stage.app.apply_merge_window();
        stage.app.windows.merge = None;
        let ends = [
            ([SIDE, 0.0], "17"),
            ([0.0, SIDE], "17"),
            ([CORNER, CORNER], "21.21"),
        ];
        for ([x, y], up) in ends {
            let id = kit::point_at(stage, [x, y, 0.0]);
            kit::pick_points(stage, &[id]);
            kit::retype(stage, id, 2, up);
        }
    }));
    steps.extend(view_from(DVec3::new(1.0, 0.5, 1.0)));
    steps.extend(snap_as("tutorial/turbine-07-cone"));
    steps.push(with(|stage| {
        kit::let_go(stage);
        let hub = kit::vertex(stage, ["40", "0", "60"]);
        let shroud = kit::vertex(stage, ["64.03", "0", "60"]);
        kit::join(stage, &[hub, shroud]);
        stage.app.close_tool_windows();
        kit::pick(stage, ElementKind::Line, &[vec![hub, shroud]]);
        kit::open_revolve(stage, AXIS, (Some(45.0), 1), 10);
        kit::apply_revolve(stage);
        stage.app.close_tool_windows();
        let slanted = slanted_face(stage);
        let new = kit::outer_faces(stage, |p| is_at(p, Z_ROTOR_IN));
        assert_eq!(new.len(), 1, "the face at the rotor's inlet");
        kit::pick(stage, ElementKind::Face, &[slanted, new[0].clone()]);
    }));
    steps.extend(view_from(DVec3::new(1.0, 0.5, 1.0)));
    steps.extend(snap_as("tutorial/turbine-08-cap-faces"));
    steps
}

/// The far face of the pipe's outer block: from the cone out to the wall.
fn slanted_face(stage: &Stage<'_>) -> Vec<mesh_model::VertexId> {
    let is_end = |p: DVec3| p.z > -1e-3 && p.z < 50.0 && radius(p) > 1.0;
    let mut faces = kit::outer_faces(stage, is_end);
    faces.retain(|face| face.iter().any(|id| radius(kit::place(stage, *id)) > 40.0));
    assert_eq!(faces.len(), 1, "the slanted face");
    faces.remove(0)
}

/// The block over the cap, its edges tangent to the cone and its shroud by points.
fn shape_cap() -> Vec<Step> {
    let mut steps = vec![with(|stage| {
        stage.act(InputAction::CreateBlock);
        stage.act(InputAction::SetSelectionFilter(SelectionFilter::Auto));
        let half = std::f64::consts::FRAC_1_SQRT_2;
        let at = |x, y, z| kit::point_at(stage, [x, y, z]);
        let tip = at(0.0, 0.0, 0.0);
        let (cone, cone_45) = (at(SIDE, 0.0, SIDE), at(CORNER, CORNER, CORNER_UP));
        let hub = at(HUB, 0.0, Z_ROTOR_IN);
        let hub_45 = at(HUB * half, HUB * half, Z_ROTOR_IN);
        let shroud = at(SHROUD, 0.0, Z_ROTOR_IN);
        let shroud_45 = at(SHROUD * half, SHROUD * half, Z_ROTOR_IN);
        let (wall, wall_45) = (at(PIPE, 0.0, 0.0), at(PIPE_45, PIPE_45, 0.0));
        make_arc(stage, cone, hub);
        make_arc(stage, cone_45, hub_45);
        tangent(stage, [tip, cone], [cone, hub]);
        // At 45° the core has no edge along the cone: a helper, taken out again.
        kit::join(stage, &[tip, cone_45]);
        tangent(stage, [tip, cone_45], [cone_45, hub_45]);
        let last = model(stage).settings().relations.len() - 1;
        stage.app.remove_relation(last);
        kit::pick(stage, ElementKind::Line, &[vec![tip, cone_45]]);
        stage.act(InputAction::DeleteSelection);
        let [r, z] = SHROUD_ARC;
        let through = LineShape::ArcThroughPoint(DVec3::new(r, 0.0, z));
        kit::edit_shape(stage, [wall, shroud], &through);
        kit::apply_shape(stage);
        let through = LineShape::ArcThroughPoint(DVec3::new(41.07, 41.07, z));
        kit::edit_shape(stage, [wall_45, shroud_45], &through);
    })];
    steps.extend(snap_as("tutorial/turbine-09-cap"));
    steps.push(with(|stage| {
        kit::apply_shape(stage);
        let core = kit::block_where(stage, |p| p.z < -10.0 && radius(p) < 20.0);
        kit::set_cells(stage, core, &[cells(DVec3::X, 6), cells(DVec3::Y, 6)]);
        let pipe = kit::block_where(stage, |p| p.z < -10.0 && radius(p) > 25.0);
        kit::edit_cells(stage, pipe, &[cells(DVec3::X, 8)]);
    }));
    steps.extend(snap_as("tutorial/turbine-10-cells"));
    steps
}

/// The other half of the quarter, the four quarters, and the patch at the rotor's inlet.
fn round() -> Vec<Step> {
    let mut steps = vec![with(|stage| {
        kit::apply_cells(stage);
        let outer = kit::blocks_where(stage, |p| angle(p) < 40.0 && radius(p) > 20.0);
        assert_eq!(outer.len(), 2, "the pipe's and the cap's");
        kit::pick_blocks(stage, &outer);
        stage.act(InputAction::Replicate(ReplicateKind::Mirror));
        let window = stage.app.windows.replicate.as_mut().expect("the dialog");
        window.point = DVec3::ZERO;
        window.direction = DirectionChoice::Typed(DVec3::new(1.0, -1.0, 0.0));
    })];
    steps.extend(snap_as("tutorial/turbine-11-mirror"));
    steps.extend([
        with(|stage| {
            kit::apply_pattern(stage);
            let all = kit::blocks_where(stage, |_| true);
            assert_eq!(all.len(), 5, "a quarter");
            kit::pick_blocks(stage, &all);
            kit::open_polar(stage, AXIS, None, 3);
        }),
        act(InputAction::FitAll),
    ]);
    steps.extend(snap_as("tutorial/turbine-12-stator-polar"));
    steps.extend([
        with(|stage| {
            kit::apply_pattern(stage);
            let stator = between(stage, Z_INLET, Z_ROTOR_IN);
            let end = faces_at(stage, &stator, Z_ROTOR_IN);
            assert_eq!(end.len(), 8, "the stator's side of the interface");
            kit::assign(stage, &end, "rotorInlet_stator", PatchType::Patch);
        }),
        tidy(),
        act(InputAction::FitAll),
    ]);
    steps.extend(snap_as("tutorial/turbine-13-stator"));
    steps
}
