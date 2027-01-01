//! Parts 3 to 5 of the turbine: the outlet ring, the rotor's region, the patches and couples,
//! the check, the longer inlet and outlet, and the export.

use glam::DVec3;
use mesh_model::PatchType;

use super::super::super::super::{Stage, Step};
use super::super::super::kit::{self, Graded, graded};
use super::super::super::{act, snap_as, view_from, with};
use super::{AXIS, Z_INLET, Z_OUTLET, Z_ROTOR_IN, Z_ROTOR_OUT, between, faces_at, is_at, tidy};
use crate::input::shortcuts::InputAction;
use crate::selection::ElementKind;

/// How far the inlet and the outlet are lengthened, to five diameters.
const INLET_EXTENSION: f64 = 400.0;
const OUTLET_EXTENSION: f64 = 181.02;

/// The parts.
pub(super) fn steps() -> Vec<Step> {
    let parts = [ring(), region(), couples(), extend()];
    parts.into_iter().flatten().collect()
}

/// The whole turbine from downstream.
fn overview() -> Vec<Step> {
    view_from(DVec3::new(1.0, 0.6, 0.5))
}

/// The outlet ring: one edge revolved all the way round, the ring extruded.
fn ring() -> Vec<Step> {
    let mut steps = vec![with(|stage| {
        let hub = kit::vertex(stage, ["60", "0", "110"]);
        let shroud = kit::vertex(stage, ["78.1", "0", "110"]);
        kit::join(stage, &[hub, shroud]);
        stage.app.close_tool_windows();
        kit::pick(stage, ElementKind::Line, &[vec![hub, shroud]]);
        kit::open_revolve(stage, AXIS, (None, 8), 10);
    })];
    steps.extend(overview());
    steps.extend(snap_as("tutorial/turbine-24-ring"));
    steps.push(with(|stage| {
        kit::apply_revolve(stage);
        let picked = stage.app.pick.selection.explicit(ElementKind::Face).len();
        assert_eq!(picked, 8, "the ring is picked");
        let faces = kit::loose_faces(stage, |p| is_at(p, Z_ROTOR_OUT));
        assert_eq!(faces.len(), 8, "the ring");
        kit::extrude(stage, &faces, "100", Some(20));
        let outlet = between(stage, Z_ROTOR_OUT, Z_OUTLET);
        let faces = faces_at(stage, &outlet, Z_ROTOR_OUT);
        assert_eq!(faces.len(), 8, "the ring's side of the interface");
        kit::assign(stage, &faces, "rotorOutlet_stator", PatchType::Patch);
    }));
    steps.push(tidy());
    steps.extend(overview());
    steps.extend(snap_as("tutorial/turbine-25-outlet"));
    steps
}

/// The rotor's region, and the walls as the default patch.
fn region() -> Vec<Step> {
    let mut steps = vec![
        act(InputAction::ToggleAssignRegion),
        with(|stage| {
            let blocks = between(stage, Z_ROTOR_IN, Z_ROTOR_OUT);
            kit::pick_blocks(stage, &blocks);
            stage.app.start_new_region();
            stage.app.region_state.dialog.new_name = "rotor".to_string();
        }),
    ];
    steps.extend(snap_as("tutorial/turbine-26-region"));
    steps.push(with(|stage| {
        let blocks = between(stage, Z_ROTOR_IN, Z_ROTOR_OUT);
        stage.app.set_region_of(&blocks, Some("rotor"));
        stage.act(InputAction::ToggleAssignRegion);
        let stator = between(stage, Z_INLET, Z_ROTOR_IN);
        let inlet = faces_at(stage, &stator, Z_INLET);
        kit::assign(stage, &inlet, "inlet", PatchType::Patch);
        let ring = between(stage, Z_ROTOR_OUT, Z_OUTLET);
        let outlet = faces_at(stage, &ring, Z_OUTLET);
        kit::assign(stage, &outlet, "outlet", PatchType::Patch);
        kit::let_go(stage);
        kit::edit_default_patch(stage, "walls", &PatchType::Wall);
    }));
    steps.extend(snap_as("tutorial/turbine-27-patches"));
    steps
}

/// The couples and the check.
fn couples() -> Vec<Step> {
    let mut steps = vec![
        with(|stage| {
            kit::apply_patch_editor(stage);
            kit::let_go(stage);
        }),
        act(InputAction::EditNonConformalCouples),
        with(|stage| {
            for (name, owner, neighbour) in [
                ("rotorInlet", "rotorInlet_stator", "rotorInlet_rotor"),
                ("rotorOutlet", "rotorOutlet_rotor", "rotorOutlet_stator"),
            ] {
                let window = stage.app.windows.couples.as_mut().expect("the window");
                window.editing = None;
                window.fields.name = name.to_string();
                window.fields.owner = owner.to_string();
                window.fields.neighbour = neighbour.to_string();
                stage.app.apply_couples_window();
            }
            stage.app.step_tree.open = None;
            stage.quiet();
        }),
    ];
    steps.extend(snap_as("tutorial/turbine-28-couples"));
    steps.extend([
        with(|stage| {
            stage.app.windows.couples = None;
            kit::let_go(stage);
            assert_clean_and_apart(stage, "before the extension");
        }),
        act(InputAction::ToggleDivisions),
    ]);
    steps.extend(overview());
    steps.push(with(|stage| stage.app.messages.panel.is_open = true));
    steps.extend(snap_as("tutorial/turbine-29-check"));
    steps
}

/// Asserts that the check finds nothing and that no two points lie a hair apart.
fn assert_clean_and_apart(stage: &Stage<'_>, when: &str) {
    kit::assert_clean(stage, when);
    let points = kit::points_where(stage, |_| true);
    let places: Vec<DVec3> = points.iter().map(|id| kit::place(stage, *id)).collect();
    for (i, a) in places.iter().enumerate() {
        for b in &places[i + 1..] {
            let distance = a.distance(*b);
            assert!(distance > 1e-3, "{when}: points {distance} mm apart at {a}");
        }
    }
}

/// Five diameters before and after, and the export.
fn extend() -> Vec<Step> {
    let mut steps = vec![with(|stage| {
        stage.app.messages.panel.is_open = false;
        let stator = between(stage, Z_INLET, Z_ROTOR_IN);
        let inlet = faces_at(stage, &stator, Z_INLET);
        kit::extrude(stage, &inlet, &INLET_EXTENSION.to_string(), Some(30));
        let new = between(stage, Z_INLET - INLET_EXTENSION, Z_INLET);
        let upstream = [graded(-DVec3::Z, 30, Graded::Ratio(6.0))];
        kit::set_cells(stage, new[0], &upstream);
        let ring = between(stage, Z_ROTOR_OUT, Z_OUTLET);
        let outlet = faces_at(stage, &ring, Z_OUTLET);
        kit::extrude(stage, &outlet, &OUTLET_EXTENSION.to_string(), Some(20));
        let new = between(stage, Z_OUTLET, Z_OUTLET + OUTLET_EXTENSION);
        let downstream = [graded(DVec3::Z, 20, Graded::Ratio(4.0))];
        kit::set_cells(stage, new[0], &downstream);
        kit::let_go(stage);
        assert_clean_and_apart(stage, "with its longer inlet and outlet");
        let ends = [
            ("inlet", Z_INLET - INLET_EXTENSION),
            ("outlet", Z_OUTLET + OUTLET_EXTENSION),
        ];
        for (name, z) in ends {
            let m = super::super::super::model(stage);
            let faces = &m.patch(name).expect("the patch").faces;
            let corner = |id: &mesh_model::FaceId| m.face(*id).expect("a face").vertices[0];
            let moved = |id| is_at(kit::place(stage, corner(id)), z);
            assert!(faces.iter().all(moved), "{name} moved to the new end");
        }
    })];
    steps.extend(overview());
    steps.push(with(|stage| stage.app.messages.panel.is_open = true));
    steps.extend(snap_as("tutorial/turbine-30-extended"));
    steps.push(with(|stage| stage.app.messages.panel.is_open = false));
    steps.extend(kit::export("tutorial/turbine-31-export"));
    steps
}
