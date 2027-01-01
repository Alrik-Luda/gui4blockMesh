//! Part 2 of the turbine: one blade passage, cut, turned and shaped by relations, then copied
//! twelve times.

use glam::DVec3;
use mesh_model::{BlockId, PatchType, VertexId};

use super::super::super::super::{Stage, Step};
use super::super::super::kit::{self, Cells, Graded, cells, graded};
use super::super::super::{act, model, snap_as, view_from, with};
use super::{
    AXIS, Z_ROTOR_IN, Z_ROTOR_OUT, angle, between, faces_at, is_at, make_arc, points_of, radius,
    tangent, tidy,
};
use crate::input::shortcuts::InputAction;
use crate::selection::ElementKind;
use crate::viewport::camera::StandardView;
use crate::viewport::scene::DisplayMode;

/// The blade's leading and trailing edge.
const Z_LE: f64 = 65.0;
const Z_TE: f64 = 105.0;
/// The radii of hub, blade tip and shroud before and after the blade, and the factors between.
const RADII_IN: [f64; 3] = [40.0, 63.53, 64.03];
const RADII_OUT: [f64; 3] = [60.0, 77.6, 78.1];
const WIDER: [f64; 3] = [1.5, 1.2215, 1.2198];
/// The blade's width as the share of the passage cut off, its turn, and the further turn of the
/// passage's end.
const BLADE: f64 = 0.167;
const TWIST: f64 = 10.59;
const EXIT_TURN: f64 = 2.85;

/// The part.
pub(super) fn steps() -> Vec<Step> {
    let parts = [passage(), blade(), mesh(), curves(), round()];
    parts.into_iter().flatten().collect()
}

/// The rotor's blocks.
fn rotor(stage: &Stage<'_>) -> Vec<BlockId> {
    between(stage, Z_ROTOR_IN, Z_ROTOR_OUT)
}

/// Looks at the blade passage from downstream, close up and in X-ray.
fn close_up() -> Vec<Step> {
    let mut steps = vec![act(InputAction::SetDisplayMode(DisplayMode::XRay))];
    steps.extend(view_from(DVec3::new(0.8, 0.5, 1.0)));
    steps.push(with(|stage| {
        let middle = DVec3::new(51.0, 11.0, 85.0) * kit::factor(stage);
        stage.app.view.panes.main_mut().zoom_about(middle, 0.3);
    }));
    steps.push(Step::Wait(0.4));
    steps
}

/// The passage's inlet face, carried through the rotor and widened behind the blade.
fn passage() -> Vec<Step> {
    let mut steps = vec![
        with(|stage| {
            let points = [
                kit::vertex(stage, ["39.96", "-1.74", "60"]),
                kit::vertex(stage, ["63.47", "-2.77", "60"]),
                kit::vertex(stage, ["63.97", "-2.79", "60"]),
            ];
            kit::join(stage, &points);
            stage.app.close_tool_windows();
            let edges = points.windows(2).map(Vec::from).collect::<Vec<_>>();
            kit::pick(stage, ElementKind::Line, &edges);
            kit::open_revolve(stage, AXIS, (Some(30.0), 1), 10);
        }),
        act(InputAction::SetStandardView(StandardView::Front)),
        act(InputAction::FitAll),
        with(|stage| {
            let middle = DVec3::new(51.0, 11.0, 60.0) * kit::factor(stage);
            stage.app.view.panes.main_mut().zoom_about(middle, 0.45);
        }),
    ];
    steps.extend(snap_as("tutorial/turbine-14-rotor-face"));
    steps.push(with(|stage| {
        kit::apply_revolve(stage);
        let faces = kit::loose_faces(stage, |p| is_at(p, Z_ROTOR_IN));
        assert_eq!(faces.len(), 2, "the passage and the tip gap");
        kit::extrude(stage, &faces, "5", Some(2));
        let faces = faces_at(stage, &rotor(stage), Z_LE);
        kit::extrude(stage, &faces, "40", Some(16));
        let ends = points_of(stage, &rotor(stage), |p| is_at(p, Z_TE));
        for (r, factor) in RADII_IN.into_iter().zip(WIDER) {
            let near = |id: &VertexId| (radius(kit::place(stage, *id)) - r).abs() < 0.1;
            let ring: Vec<VertexId> = ends.iter().copied().filter(near).collect();
            assert_eq!(ring.len(), 2, "the points at {r}");
            kit::pick_points(stage, &ring);
            stage.act(InputAction::ToggleScaleTool);
            let picks = stage.app.pick.selection.clone();
            stage.app.transform.set_pivot(DVec3::ZERO, &picks);
            for axis in [0, 1] {
                stage.app.commit_dialog_value(axis, &factor.to_string());
            }
            stage.app.leave_transform_tools();
        }
        let faces = faces_at(stage, &rotor(stage), Z_TE);
        kit::extrude(stage, &faces, "5", Some(2));
        stage.app.pick.selection.clear();
    }));
    steps.extend(close_up());
    steps.extend(snap_as("tutorial/turbine-15-passage"));
    steps
}

/// The gap of the blade, and its turn.
fn blade() -> Vec<Step> {
    let mut steps = vec![with(|stage| {
        let hub = points_of(stage, &rotor(stage), |p| {
            is_at(p, Z_ROTOR_IN) && radius(p) < 41.0
        });
        assert_eq!(hub.len(), 2, "the hub's edge");
        let (first, second) = if angle(kit::place(stage, hub[0])) < 0.0 {
            (hub[0], hub[1])
        } else {
            (hub[1], hub[0])
        };
        stage.app.cut_edge(first, second, BLADE);
        let blade = kit::block_where(stage, |p| {
            p.z > Z_LE && p.z < Z_TE && angle(p).abs() < 2.5 && radius(p) < 66.0
        });
        kit::pick_blocks(stage, &[blade]);
        stage.app.close_tool_windows();
        stage.quiet();
    })];
    steps.extend(close_up());
    steps.extend(snap_as("tutorial/turbine-16-blade-block"));
    steps.push(act(InputAction::DeleteSelection));
    steps.extend(close_up());
    steps.extend(snap_as("tutorial/turbine-17-blade-gap"));
    steps.push(with(|stage| {
        let blocks = rotor(stage);
        let turned = points_of(stage, &blocks, |p| p.z > Z_TE - 0.01);
        kit::pick_points(stage, &turned);
        kit::rotate(stage, AXIS, TWIST);
        stage.app.leave_transform_tools();
        let end = points_of(stage, &blocks, |p| p.z > Z_ROTOR_OUT - 0.01);
        kit::pick_points(stage, &end);
        kit::rotate(stage, AXIS, EXIT_TURN);
    }));
    steps.extend(close_up());
    steps.extend(snap_as("tutorial/turbine-18-turned"));
    steps
}

/// The passage's cells, before it is copied.
fn mesh() -> Vec<Step> {
    let mut steps = vec![with(|stage| {
        kit::let_go(stage);
        let along_blade = |p: DVec3| p.z > Z_LE && p.z < Z_TE;
        let tip = kit::blocks_where(stage, |p| along_blade(p) && radius(p) > 66.0);
        let outward = |stage: &Stage<'_>, block: BlockId| -> DVec3 {
            let corners = model(stage).block(block).expect("a block").vertices;
            let middle: DVec3 = corners.iter().map(|id| kit::place(stage, *id)).sum();
            middle.with_z(0.0)
        };
        let out = outward(stage, tip[0]);
        kit::set_cells(stage, tip[0], &[cells(out, 2)]);
        let main = kit::block_where(stage, |p| {
            along_blade(p) && radius(p) < 66.0 && angle(p) > 5.0
        });
        let out = outward(stage, main);
        let round = DVec3::Z.cross(out);
        let wanted: [Cells; 3] = [
            cells(DVec3::Z, 16),
            graded(out, 12, Graded::Ratio(0.1)),
            cells(round, 12),
        ];
        kit::edit_cells(stage, main, &wanted);
    })];
    steps.extend(close_up());
    steps.extend(snap_as("tutorial/turbine-19-rotor-cells"));
    steps.push(with(kit::apply_cells));
    steps
}

/// The rotor's point nearest radius `r`, angle `degrees` and height `z`.
fn rotor_point(stage: &Stage<'_>, r: f64, degrees: f64, z: f64) -> VertexId {
    let found = points_of(stage, &rotor(stage), |p| {
        is_at(p, z) && (radius(p) - r).abs() < 0.2 && (angle(p) - degrees).abs() < 0.2
    });
    assert_eq!(found.len(), 1, "one point at r {r}, {degrees}°, z {z}");
    found[0]
}

/// The other end of the edge from `from` whose far end lies about at height `z`.
fn along_to(stage: &Stage<'_>, from: VertexId, z: f64) -> VertexId {
    let ends = model(stage).iter_lines().filter_map(|(_, line)| {
        (line.start == from)
            .then_some(line.end)
            .or((line.end == from).then_some(line.start))
    });
    ends.into_iter()
        .find(|id| (kit::place(stage, *id).z - z).abs() < 0.5)
        .expect("an edge to that height")
}

/// Shapes the edge along the blade on radius `k` at the angle `side` (before the turn), cut in
/// its middle: two arcs, tangent to the straight pieces before and after and to each other.
fn two_arcs(stage: &mut Stage<'_>, k: usize, side: f64) {
    let before = rotor_point(stage, RADII_IN[k], side, Z_ROTOR_IN);
    let leading = rotor_point(stage, RADII_IN[k], side, Z_LE);
    let trailing = rotor_point(stage, RADII_OUT[k], side + TWIST, Z_TE);
    let after = rotor_point(stage, RADII_OUT[k], side + TWIST + EXIT_TURN, Z_ROTOR_OUT);
    let middle = along_to(stage, leading, f64::midpoint(Z_LE, Z_TE));
    make_arc(stage, leading, middle);
    make_arc(stage, middle, trailing);
    tangent(stage, [before, leading], [leading, middle]);
    tangent(stage, [leading, middle], [middle, trailing]);
    tangent(stage, [trailing, after], [middle, trailing]);
}

/// The curves along the blade, held by relations.
fn curves() -> Vec<Step> {
    let mut steps = vec![
        with(|stage| {
            let leading = rotor_point(stage, RADII_IN[0], 2.5, Z_LE);
            let trailing = rotor_point(stage, RADII_OUT[0], 2.5 + TWIST, Z_TE);
            stage.app.cut_edge(leading, trailing, 0.5);
            stage.app.close_tool_windows();
            two_arcs(stage, 0, 2.5);
            stage.app.close_tool_windows();
        }),
        act(InputAction::ShowRelations),
    ];
    steps.extend(close_up());
    steps.extend(snap_as("tutorial/turbine-20-tangents"));
    steps.push(with(|stage| {
        stage.app.relations.window = None;
        two_arcs(stage, 0, 27.5);
        for k in [1, 2] {
            for side in [-2.5, 2.5, 27.5] {
                two_arcs(stage, k, side);
            }
        }
    }));
    steps
}

/// Twelve passages, joined, with the patches of the interfaces.
fn round() -> Vec<Step> {
    let mut steps = vec![
        with(|stage| {
            stage.act(InputAction::SetDisplayMode(DisplayMode::Surface));
            stage.app.close_tool_windows();
            let blocks = rotor(stage);
            kit::pick_blocks(stage, &blocks);
            kit::open_polar(stage, AXIS, None, 11);
        }),
        act(InputAction::FitAll),
    ];
    steps.extend(snap_as("tutorial/turbine-21-rotor-polar"));
    steps.push(with(|stage| {
        kit::apply_pattern(stage);
        stage.app.close_tool_windows();
        let points = points_of(stage, &rotor(stage), |_| true);
        kit::pick_points(stage, &points);
        stage.act(InputAction::MergePoints);
        // The curves of two sides meet as closely as their relations are solved.
        let tolerance = 0.01 * kit::factor(stage);
        let window = stage.app.windows.merge.as_mut().expect("the window");
        window.how = 3;
        window.tolerance = tolerance;
    }));
    steps.extend(close_up());
    steps.extend(snap_as("tutorial/turbine-22-joins"));
    steps.extend([
        with(|stage| {
            stage.app.apply_merge_window();
            stage.app.windows.merge = None;
            stage.act(InputAction::SetDisplayMode(DisplayMode::Surface));
            let blocks = rotor(stage);
            for (z, name) in [
                (Z_ROTOR_IN, "rotorInlet_rotor"),
                (Z_ROTOR_OUT, "rotorOutlet_rotor"),
            ] {
                let faces = faces_at(stage, &blocks, z);
                assert_eq!(faces.len(), 48, "{name}");
                kit::assign(stage, &faces, name, PatchType::Patch);
            }
        }),
        tidy(),
    ]);
    steps.extend(view_from(DVec3::new(0.8, 0.5, 1.0)));
    steps.extend(snap_as("tutorial/turbine-23-rotor"));
    steps
}
