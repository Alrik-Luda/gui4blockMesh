//! The tutorial "A small turbine" (`docs/user/en/tutorial.md`), one picture per step.
//!
//! The model grows as the tutorial builds it, through the same commands a user gives: a
//! point anchored at the origin (the tip of the hub cap), a quarter of the inlet pipe as an
//! improved O-grid whose core ends on the cap's cone, the outer blocks carried over the cap,
//! mirrored and turned into the full stator; one blade passage of the rotor, shaped, cut and
//! copied around; the outlet ring; the interfaces, region, patches and couples; the cells;
//! the domain extended to five diameters; the export. Lengths are typed in millimetres.

use glam::DVec3;
use mesh_model::{BlockId, LineShape, VertexId};
use project_storage::UnitSetting;

use super::super::super::edge_shape_fields::{EdgePlace, ShapeFields};
use super::super::super::preferences::PreferencesTab;
use super::super::super::replicate_window::DirectionChoice;
use super::super::{Stage, Step};
use super::{act, model, position, same, snap_as, view_from, with};
use crate::editing::patches::PatchTarget;
use crate::input::shortcuts::{InputAction, ReplicateKind};
use crate::selection::{ElementKind, SelectionFilter};
use crate::viewport::camera::StandardView;
use crate::viewport::scene::legend::LegendEvent;
use crate::viewport::scene::{DisplayMode, FaceRole};

/// The values the tutorial types, in millimetres and degrees.
mod size {
    /// The inlet face of the first stretch of pipe.
    pub const Z_INLET: f64 = -100.0;
    /// The rotor's interfaces.
    pub const Z_ROTOR_IN: f64 = 60.0;
    pub const Z_ROTOR_OUT: f64 = 110.0;
    /// The blade's leading and trailing edges.
    pub const Z_LE: f64 = 65.0;
    pub const Z_TE: f64 = 105.0;
    /// The end of the outlet ring before the extension.
    pub const Z_OUTLET: f64 = 210.0;
    /// The extensions to five diameters.
    pub const INLET_EXTENSION: f64 = 400.0;
    pub const OUTLET_EXTENSION: f64 = 181.02;
    /// The O-grid core: the middle of a side and a corner.
    pub const CORE_SIDE: f64 = 17.0;
    pub const CORE_CORNER: f64 = 15.0;
    pub const CORNER_CONE: f64 = 21.21;
    /// The pipe wall.
    pub const PIPE: f64 = 50.0;
    pub const PIPE_45: f64 = PIPE * std::f64::consts::FRAC_1_SQRT_2;
    /// The cap end of the stator, at the rotor's inlet.
    pub const HUB_IN: f64 = 40.0;
    pub const HUB_IN_45: f64 = HUB_IN * std::f64::consts::FRAC_1_SQRT_2;
    pub const SHROUD_IN: f64 = 64.03;
    /// The tip gap.
    pub const CLEARANCE: f64 = 0.5;
    pub const SHROUD_IN_45: f64 = SHROUD_IN * std::f64::consts::FRAC_1_SQRT_2;
    /// The point of the shroud's arc over the cap, at 0 degrees (r, z); the hub's arcs there
    /// come from tangents.
    pub const SHROUD_CAP_ARC: [f64; 2] = [58.08, 30.0];
    /// The rotor at its inlet: hub, blade tip and shroud at -2.5 and 27.5 degrees, and
    /// the points of their arcs at 12.5 degrees.
    pub const ROTOR_IN: [[f64; 2]; 3] = [[39.96, -1.74], [63.47, -2.77], [63.97, -2.79]];
    /// The pitch of the blades.
    pub const PITCH: f64 = 30.0;
    /// The factors that widen the rotor's hub, blade tip and shroud at its trailing end.
    pub const HUB_FACTOR: f64 = 1.5;
    pub const TIP_FACTOR: f64 = 1.2215;
    pub const SHROUD_FACTOR: f64 = 1.2198;
    /// The blade's width as the fraction of the passage cut off, and its turn at the
    /// trailing edge.
    pub const BLADE_FRACTION: f64 = 0.167;
    pub const TWIST: f64 = 10.59;
    /// The further turn of the passage's outlet end, so that the blade leaves at 30°.
    pub const EXIT_TURN: f64 = 2.85;
    /// The distance below which points of neighbouring passages are merged.
    pub const JOIN_TOLERANCE: f64 = 0.001;
    /// The outlet ring.
    pub const HUB_OUT: f64 = 60.0;
    pub const SHROUD_OUT: f64 = 78.10;
}

use size::*;

/// A point given in millimetres, in metres.
fn mm(x: f64, y: f64, z: f64) -> DVec3 {
    DVec3::new(x, y, z) * 1.0e-3
}

/// The point at `at` (metres).
fn at(stage: &Stage<'_>, at: DVec3) -> VertexId {
    model(stage)
        .iter_vertices()
        .find(|(_, v)| v.world_position.distance(at) < 1.0e-7)
        .map(|(id, _)| id)
        .unwrap_or_else(|| panic!("a point at {at}"))
}

/// Every point at `at` (metres): more than one where parts touch without sharing points.
fn all_at(stage: &Stage<'_>, at: DVec3) -> Vec<VertexId> {
    model(stage)
        .iter_vertices()
        .filter(|(_, v)| v.world_position.distance(at) < 1.0e-7)
        .map(|(id, _)| id)
        .collect()
}

/// Makes a point and types its position (millimetres) into the move tool, absolute.
fn typed(stage: &mut Stage<'_>, p: DVec3) -> VertexId {
    stage.app.selection.clear();
    stage.act(InputAction::CreateVertex);
    stage.act(InputAction::ToggleMoveTool);
    stage.app.transform.dialog.is_absolute = true;
    for axis in 0..3 {
        stage
            .app
            .commit_dialog_value(axis, &format!("{}", p[axis] * 1.0e3));
    }
    stage.app.leave_transform_tools();
    stage.quiet();
    *all_at(stage, p).last().expect("the typed point")
}

/// Moves the point `id` to `p` (metres) by typing its position in millimetres.
fn move_to(stage: &mut Stage<'_>, id: VertexId, p: DVec3) {
    stage.app.selection.clear();
    stage.app.selection.add(ElementKind::Point, &[id]);
    stage.act(InputAction::ToggleMoveTool);
    stage.app.transform.dialog.is_absolute = true;
    for axis in 0..3 {
        stage
            .app
            .commit_dialog_value(axis, &format!("{}", p[axis] * 1.0e3));
    }
    stage.app.leave_transform_tools();
    stage.app.selection.clear();
    stage.quiet();
}

/// Joins `points` in order with edges, as picking two points and pressing `Alt+E`.
fn edges(stage: &mut Stage<'_>, points: &[VertexId]) {
    for pair in points.windows(2) {
        stage.app.selection.clear();
        stage.app.selection.add(ElementKind::Point, pair);
        stage.act(InputAction::CreateEdge);
    }
    stage.app.selection.clear();
    stage.quiet();
}

/// Opens Edit edge on the edge from `a` to `b` and fills in `shape` (seen from `a`), with
/// "Also the matching edges" set to `matching`; applies it unless `keeps_open`.
fn shape_edge(
    stage: &mut Stage<'_>,
    a: VertexId,
    b: VertexId,
    shape: LineShape,
    matching: bool,
    keeps_open: bool,
) {
    stage.app.selection.clear();
    stage.app.selection.add(ElementKind::Line, &[a, b]);
    stage.act(InputAction::EditEdge);
    let factor = stage.app.metres_per_unit();
    let window = stage.app.edge_window.as_mut().expect("the edge editor");
    let shape = match (window.start == a, shape) {
        (false, LineShape::Spline(points)) => LineShape::Spline(points.into_iter().rev().collect()),
        (false, LineShape::ArcAngleAxis { angle_deg, axis }) => LineShape::ArcAngleAxis {
            angle_deg,
            axis: -axis,
        },
        (_, shape) => shape,
    };
    let (start, end) = (window.start, window.end);
    let m = model(stage);
    let place = EdgePlace {
        start: position(m, start),
        end: position(m, end),
        side: DVec3::Z,
    };
    let window = stage.app.edge_window.as_mut().expect("the edge editor");
    window.shape = ShapeFields::of(&place, &shape, factor);
    window.copies_to_matching = matching;
    if !keeps_open {
        stage.app.apply_edge_window();
        stage.app.edge_window = None;
        stage.app.selection.clear();
    }
    stage.quiet();
}

/// An arc of `degrees` about the z axis on the edge from `a` to `b` (counter-clockwise from
/// `a`, seen from +z), as "angle and axis" in Edit edge.
fn arc_about_axis(stage: &mut Stage<'_>, a: VertexId, b: VertexId, degrees: f64) {
    shape_edge(
        stage,
        a,
        b,
        LineShape::ArcAngleAxis {
            angle_deg: degrees,
            axis: DVec3::Z,
        },
        false,
        false,
    );
}

/// Turns the edge from `a` to `b` into an arc, as Mesh > Edge shape > Arc.
fn make_arc(stage: &mut Stage<'_>, a: VertexId, b: VertexId) {
    stage.app.selection.clear();
    stage.app.selection.add(ElementKind::Line, &[a, b]);
    stage.act(InputAction::SetEdgeShape(
        crate::input::shortcuts::EdgeShapeChoice::Arc,
    ));
}

/// A Tangent relation: the edge `partner` (picked first, the reference) and the curved edge
/// `curve` (picked second, the follower) leave their shared point along one line.
fn tangent(stage: &mut Stage<'_>, partner: [VertexId; 2], curve: [VertexId; 2]) {
    stage.app.selection.clear();
    stage.app.selection.add(ElementKind::Line, &partner);
    stage.app.selection.add(ElementKind::Line, &curve);
    stage
        .app
        .add_relation(mesh_model::relations::RelationKind::Tangent);
    stage.app.selection.clear();
    stage.quiet();
}

/// An arc through `p` (metres) on the edge from `a` to `b`.
fn arc(stage: &mut Stage<'_>, a: VertexId, b: VertexId, p: DVec3) {
    shape_edge(stage, a, b, LineShape::ArcThroughPoint(p), false, false);
}

/// The four corners of the face of a block on `corners` (metres), as point ids.
fn face_at(stage: &Stage<'_>, corners: [DVec3; 4]) -> Vec<VertexId> {
    corners.iter().map(|&p| at(stage, p)).collect()
}

/// Picks `faces` and extrudes them toward the viewer of the front view (+z) or of the back
/// view (-z) by `depth` millimetres, as `E` and the depth typed in Edit block.
fn extrude(stage: &mut Stage<'_>, faces: &[Vec<VertexId>], depth: f64) {
    stage.app.block_window = None;
    stage.app.selection.clear();
    stage.act(InputAction::SetStandardView(if depth > 0.0 {
        StandardView::Front
    } else {
        StandardView::Back
    }));
    stage.act(InputAction::SetSelectionFilter(SelectionFilter::Only(
        ElementKind::Face,
    )));
    for face in faces {
        stage.app.selection.add(ElementKind::Face, face);
    }
    stage.act(InputAction::ExtrudeFaces);
    stage.app.set_extrusion_depth(depth.abs() * 1.0e-3);
    stage.act(InputAction::SetSelectionFilter(SelectionFilter::Auto));
    stage.quiet();
}

/// The blocks whose middle passes `keep`.
fn blocks_where(stage: &Stage<'_>, keep: impl Fn(DVec3) -> bool) -> Vec<BlockId> {
    let m = model(stage);
    m.iter_blocks()
        .filter(|(_, block)| {
            let middle = block
                .vertices
                .iter()
                .map(|&id| position(m, id))
                .sum::<DVec3>()
                / 8.0;
            keep(middle)
        })
        .map(|(id, _)| id)
        .collect()
}

/// Picks `blocks` (replacing the selection).
fn pick_blocks(stage: &mut Stage<'_>, blocks: &[BlockId]) {
    stage.app.selection.clear();
    for &id in blocks {
        let corners = model(stage).block(id).expect("a block").vertices.to_vec();
        stage.app.selection.add(ElementKind::Block, &corners);
    }
}

/// The boundary faces of `blocks` whose corners all pass `keep`.
fn faces_of(
    stage: &Stage<'_>,
    blocks: &[BlockId],
    keep: impl Fn(DVec3) -> bool,
) -> Vec<Vec<VertexId>> {
    let m = model(stage);
    let mut faces = Vec::new();
    for &id in blocks {
        let block = m.block(id).expect("a block");
        for corners in super::HEX_FACES {
            let face: Vec<VertexId> = corners.iter().map(|&c| block.vertices[c]).collect();
            if face.iter().all(|&v| keep(position(m, v))) {
                faces.push(face);
            }
        }
    }
    faces
}

/// The angle of `p` about z, in degrees.
fn angle_of(p: DVec3) -> f64 {
    p.y.atan2(p.x).to_degrees()
}

/// The radius of `p` about z, in millimetres.
fn radius_mm(p: DVec3) -> f64 {
    p.truncate().length() * 1.0e3
}

/// True if `p` lies at height `z` millimetres.
fn at_z(p: DVec3, z: f64) -> bool {
    same(p.z * 1.0e3, z)
}

/// Turns the picked points by `degrees` about the z axis through the anchored origin.
fn rotate_about_axis(stage: &mut Stage<'_>, degrees: f64) {
    stage.act(InputAction::ToggleRotateTool);
    let selection = stage.app.selection.clone();
    stage.app.transform.set_pivot(DVec3::ZERO, &selection);
    stage.app.commit_dialog_value(2, &format!("{degrees}"));
}

/// Scales the picked points by `factor` across the axis (x and y) about the origin.
fn widen(stage: &mut Stage<'_>, factor: f64) {
    stage.act(InputAction::ToggleScaleTool);
    let selection = stage.app.selection.clone();
    stage.app.transform.set_pivot(DVec3::ZERO, &selection);
    stage.app.commit_dialog_value(0, &format!("{factor}"));
    stage.app.commit_dialog_value(1, &format!("{factor}"));
}

/// Picks the points `ids`.
fn pick_points(stage: &mut Stage<'_>, ids: &[VertexId]) {
    stage.app.selection.clear();
    stage.app.selection.add(ElementKind::Point, ids);
}

/// The points of `blocks` that pass `keep`, each once.
fn points_of(stage: &Stage<'_>, blocks: &[BlockId], keep: impl Fn(DVec3) -> bool) -> Vec<VertexId> {
    let m = model(stage);
    let mut points: Vec<VertexId> = blocks
        .iter()
        .flat_map(|&id| m.block(id).expect("a block").vertices)
        .filter(|&v| keep(position(m, v)))
        .collect();
    points.sort();
    points.dedup();
    points
}

/// Polar copies of the picked blocks about the z axis through the origin, full circle.
fn polar_copies(stage: &mut Stage<'_>, copies: u32) {
    stage.act(InputAction::Replicate(ReplicateKind::Polar));
    if let Some(window) = stage.app.replicate_window.as_mut() {
        window.point = DVec3::ZERO;
        window.direction = DirectionChoice::Axis(2);
        window.is_full_rotation = true;
        window.copies = copies;
    }
}

/// Copies the picked points, and the edges between them, once by `degrees` about the z
/// axis through the origin; returns the copies of `points`, in order.
fn turned_copy(stage: &mut Stage<'_>, points: &[VertexId], degrees: f64) -> Vec<VertexId> {
    pick_points(stage, points);
    stage.act(InputAction::Replicate(ReplicateKind::Polar));
    if let Some(window) = stage.app.replicate_window.as_mut() {
        window.point = DVec3::ZERO;
        window.direction = DirectionChoice::Axis(2);
        window.is_full_rotation = false;
        window.angle_deg = degrees;
        window.copies = 1;
    }
    apply_replicate(stage);
    let turn = glam::DQuat::from_rotation_z(degrees.to_radians());
    points
        .iter()
        .map(|&v| {
            let p = turn * position(model(stage), v);
            *all_at(stage, p).last().expect("the copy")
        })
        .collect()
}

/// Looks at the blade passage from downstream, close up.
fn rotor_view() -> Vec<Step> {
    let mut steps = vec![act(InputAction::SetDisplayMode(DisplayMode::XRay))];
    steps.extend(view_from(DVec3::new(0.8, 0.5, 1.0)));
    steps.push(with(|stage| {
        let middle = mm(52.0 * 0.976, 52.0 * 0.216, 85.0);
        stage.app.panes.main_mut().zoom_about(middle, 0.3);
    }));
    steps.push(Step::Wait(0.4));
    steps
}

/// Applies the open Replicate window and closes it.
fn apply_replicate(stage: &mut Stage<'_>) {
    stage.app.apply_replicate_window();
    stage.app.replicate_window = None;
    stage.app.selection.clear();
    stage.quiet();
}

/// A new patch of `kind` named `name`.
fn new_patch(name: &str, kind: mesh_model::PatchType) -> PatchTarget {
    PatchTarget::New {
        name: name.to_string(),
        patch_type: kind,
        groups: Vec::new(),
    }
}

/// The blocks of the stator, upstream of the rotor.
fn stator(stage: &Stage<'_>) -> Vec<BlockId> {
    blocks_where(stage, |p| p.z * 1.0e3 < Z_ROTOR_IN)
}

/// The blocks of the rotor.
fn rotor(stage: &Stage<'_>) -> Vec<BlockId> {
    blocks_where(stage, |p| {
        let z = p.z * 1.0e3;
        z > Z_ROTOR_IN && z < Z_ROTOR_OUT
    })
}

/// The blocks of the outlet ring.
fn outlet(stage: &Stage<'_>) -> Vec<BlockId> {
    blocks_where(stage, |p| p.z * 1.0e3 > Z_ROTOR_OUT)
}

/// Names the faces of `blocks` at height `z` as a new patch `name` (type `patch`).
fn interface(stage: &mut Stage<'_>, blocks: &[BlockId], z: f64, name: &str) {
    let faces = faces_of(stage, blocks, |p| at_z(p, z));
    stage
        .app
        .assign_faces_to(&faces, new_patch(name, mesh_model::PatchType::Patch));
    stage.quiet();
}

/// What a direction of a block runs along.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Along {
    /// The axis (z).
    Axis,
    /// Outward from the axis.
    Out,
    /// Inward to the axis.
    In,
    /// Round the axis.
    Round,
}

/// Opens Edit block on the block `id` and sets the cells of its directions by what they
/// run along: `cells` gives the count and expansion ratio (seen outward for a radial
/// direction) or `None` to leave a direction as it is; applies unless `keeps_open`.
fn set_cells(
    stage: &mut Stage<'_>,
    id: BlockId,
    cells: impl Fn(Along) -> Option<(u32, f64)>,
    keeps_open: bool,
) {
    let m = model(stage);
    let block = m.block(id).expect("a block").clone();
    let corner = |i: usize| position(m, block.vertices[i]);
    let middle = (0..8).map(corner).sum::<DVec3>() / 8.0;
    let out = DVec3::new(middle.x, middle.y, 0.0).normalize_or_zero();
    // Each direction by the mean of its four edges.
    const EDGES: [[(usize, usize); 4]; 3] = [
        [(0, 1), (3, 2), (4, 5), (7, 6)],
        [(0, 3), (1, 2), (4, 7), (5, 6)],
        [(0, 4), (1, 5), (2, 6), (3, 7)],
    ];
    let mean: Vec<DVec3> = EDGES
        .iter()
        .map(|edges| {
            edges
                .iter()
                .map(|&(i, j)| corner(j) - corner(i))
                .sum::<DVec3>()
                / 4.0
        })
        .collect();
    let axis_down: Vec<bool> = mean.iter().map(|d| d.z < 0.0).collect();
    let along: Vec<Along> = mean
        .iter()
        .map(|&d| {
            let radial = d.dot(out);
            let round = (d - d.z * DVec3::Z - radial * out).length();
            if d.z.abs() >= radial.abs() && d.z.abs() >= round {
                Along::Axis
            } else if radial.abs() >= round {
                if radial > 0.0 { Along::Out } else { Along::In }
            } else {
                Along::Round
            }
        })
        .collect();
    stage.app.selection.clear();
    stage.app.selection.add(ElementKind::Block, &block.vertices);
    stage.app.open_block_window_on(block.vertices);
    if let Some(window) = stage.app.block_window.as_mut() {
        for (d, a) in along.iter().enumerate() {
            let asked = cells(if *a == Along::In { Along::Out } else { *a });
            if let Some((n, ratio)) = asked {
                window.counts[d] = n;
                let backward = *a == Along::In || (*a == Along::Axis && axis_down[d]);
                let ratio = if backward { 1.0 / ratio } else { ratio };
                window.gradings[d] =
                    super::super::super::block_window::DirectionGrading::Ratio(ratio);
            }
        }
    }
    if !keeps_open {
        stage.app.apply_block_window();
        stage.app.block_window = None;
        stage.app.selection.clear();
    }
    stage.quiet();
}

/// The first block whose middle passes `keep`.
fn block_where(stage: &Stage<'_>, keep: impl Fn(DVec3) -> bool) -> BlockId {
    *blocks_where(stage, keep).first().expect("a block there")
}

/// Asserts that the check reports no errors and no warnings: the tutorial's model is clean
/// at every point it says so.
fn assert_clean(stage: &Stage<'_>, when: &str) {
    let problems: Vec<String> = stage
        .app
        .reports()
        .iter()
        .filter(|report| report.severity != diagnostics::Severity::Note)
        .map(|report| report.to_line())
        .collect();
    assert!(problems.is_empty(), "the turbine {when}: {problems:#?}");
    let points: Vec<DVec3> = model(stage)
        .iter_vertices()
        .map(|(_, v)| v.world_position)
        .collect();
    for (i, a) in points.iter().enumerate() {
        for b in &points[i + 1..] {
            assert!(
                a.distance(*b) > 1.0e-6,
                "the turbine {when}: two points {} mm apart at {a}",
                a.distance(*b) * 1.0e3
            );
        }
    }
}

/// The other end of the edge from `from` whose far end lies at height `z` (mm).
fn along_to(stage: &Stage<'_>, from: VertexId, z: f64) -> VertexId {
    let m = model(stage);
    m.iter_lines()
        .filter_map(|(_, l)| {
            if l.start == from {
                Some(l.end)
            } else if l.end == from {
                Some(l.start)
            } else {
                None
            }
        })
        .find(|&v| (position(m, v).z * 1.0e3 - z).abs() < 0.5)
        .expect("an edge to that height")
}

/// Shapes the edge along the blade's side at radius `r_in` (leading edge) to `r_out`
/// (trailing edge) at the angle `side` (degrees, before the turn), cut in the middle: two
/// arcs, the first tangent to the straight piece before the leading edge, the second to the
/// first and to the straight piece after the trailing edge. The middle point is free, so the
/// solver moves it to where the three tangents meet.
fn biarc_along_blade(stage: &mut Stage<'_>, r_in: f64, r_out: f64, side: f64) {
    let up = rotor_point(stage, r_in, side, Z_ROTOR_IN);
    let le = rotor_point(stage, r_in, side, Z_LE);
    let te = rotor_point(stage, r_out, side + TWIST, Z_TE);
    let down = rotor_point(stage, r_out, side + TWIST + EXIT_TURN, Z_ROTOR_OUT);
    let mid = along_to(stage, le, (Z_LE + Z_TE) / 2.0);
    make_arc(stage, le, mid);
    make_arc(stage, mid, te);
    tangent(stage, [up, le], [le, mid]);
    tangent(stage, [le, mid], [mid, te]);
    tangent(stage, [te, down], [mid, te]);
    stage.app.selection.clear();
    stage.quiet();
}

/// The rotor's point nearest radius `r` (mm), angle `degrees` and height `z` (mm).
fn rotor_point(stage: &Stage<'_>, r: f64, degrees: f64, z: f64) -> VertexId {
    let blocks = rotor(stage);
    let found = points_of(stage, &blocks, |p| {
        at_z(p, z) && (radius_mm(p) - r).abs() < 0.2 && (angle_of(p) - degrees).abs() < 0.2
    });
    assert_eq!(
        found.len(),
        1,
        "one rotor point at r {r}, {degrees}°, z {z}"
    );
    found[0]
}

/// The tutorial, one picture per step.
pub(super) fn turbine() -> Vec<Step> {
    let mut steps = vec![
        with(|stage| {
            let cases = stage.scratch.join("cases");
            let _ = std::fs::create_dir_all(&cases);
            stage.app.browse_folder = cases;
        }),
        act(InputAction::NewDictionary),
    ];
    steps.extend(snap_as("workflow/turbine-01-new"));

    // Millimetres, and faces that close by themselves.
    steps.extend([
        with(|stage| {
            stage.app.file_dialog = None;
            super::new_dictionary(stage, "turbine");
            stage.app.project_overrides.display_unit = Some(UnitSetting::Unit("mm".into()));
            stage.app.project_overrides.write_back_unit = Some(UnitSetting::Unit("mm".into()));
            stage.app.project_overrides.closes_automatically = Some(true);
        }),
        act(InputAction::ShowPreferences),
        with(|stage| {
            if let Some(window) = stage.app.preferences_window.as_mut() {
                window.tab = PreferencesTab::General;
            }
        }),
    ]);
    steps.extend(snap_as("workflow/turbine-02-units"));

    // The tip of the hub cap, typed at the origin and anchored.
    steps.extend([
        with(|stage| {
            stage.app.preferences_window = None;
            stage.act(InputAction::SetStandardView(StandardView::Front));
            stage.act(InputAction::CreateVertex);
            stage.act(InputAction::ToggleMoveTool);
            stage.app.transform.dialog.is_absolute = true;
            for axis in 0..3 {
                stage.app.commit_dialog_value(axis, "0");
            }
            stage.quiet();
        }),
        act(InputAction::FocusToolDialog),
    ]);
    steps.extend(snap_as("workflow/turbine-03-origin"));
    steps.extend([
        with(|stage| {
            stage.app.leave_transform_tools();
            stage.quiet();
        }),
        act(InputAction::ShowRelations),
        with(|stage| {
            let origin = at(stage, DVec3::ZERO);
            stage.app.selection.clear();
            stage.app.selection.add(ElementKind::Point, &[origin]);
            stage.app.anchor_picked(true);
            stage.quiet();
        }),
    ]);
    steps.extend(snap_as("workflow/turbine-04-anchored"));
    steps.push(act(InputAction::ToggleRelationMarks));

    // The inlet face of a quarter of the pipe: the core's quarter and one outer block.
    steps.extend([
        with(|stage| {
            stage.app.relations.window = None;
            let z = Z_INLET;
            let c = typed(stage, mm(0.0, 0.0, z));
            let m0 = typed(stage, mm(CORE_SIDE, 0.0, z));
            let k = typed(stage, mm(CORE_CORNER, CORE_CORNER, z));
            let m90 = typed(stage, mm(0.0, CORE_SIDE, z));
            let w0 = typed(stage, mm(PIPE, 0.0, z));
            let w45 = turned_copy(stage, &[w0], 45.0)[0];
            edges(stage, &[c, m0, k, m90, c]);
            edges(stage, &[m0, w0, w45, k]);
            stage.act(InputAction::FitAll);
        }),
        Step::Wait(0.4),
    ]);
    steps.extend(snap_as("workflow/turbine-05-inlet-face"));

    // The wall's arc: an arc by Mesh > Edge shape > Arc, centred on the core's middle by a
    // Concentric relation (the point picked first, so it is the reference and stays).
    steps.push(with(|stage| {
        let z = Z_INLET;
        let c = at(stage, mm(0.0, 0.0, z));
        let (w0, w45) = (
            at(stage, mm(PIPE, 0.0, z)),
            at(stage, mm(PIPE_45, PIPE_45, z)),
        );
        stage.app.selection.clear();
        stage.app.selection.add(ElementKind::Line, &[w0, w45]);
        stage.act(InputAction::SetEdgeShape(
            crate::input::shortcuts::EdgeShapeChoice::Arc,
        ));
        stage.app.selection.clear();
        stage.app.selection.add(ElementKind::Point, &[c]);
        stage.app.selection.add(ElementKind::Line, &[w0, w45]);
        stage.act(InputAction::ShowRelations);
        stage
            .app
            .add_relation(mesh_model::relations::RelationKind::Concentric);
        stage.quiet();
        let model = &stage.app.document.as_ref().expect("a document").model;
        let wall = model
            .line(model.find_line_between(w0, w45).expect("the wall edge"))
            .expect("the wall edge");
        let point = |id| model.vertex(id).expect("a point").world_position;
        let geometry =
            mesh_model::curve::arc_geometry(point(wall.start), point(wall.end), &wall.shape)
                .expect("an arc");
        assert!(
            geometry.centre.distance(mm(0.0, 0.0, z)) < 1e-9
                && (geometry.radius - PIPE / 1000.0).abs() < 1e-9,
            "the wall arc centred on the axis: {geometry:?}"
        );
        let middle = geometry.point_at(point(wall.start), 0.5);
        let at_22_5 = PIPE / 1000.0 * 22.5_f64.to_radians().cos();
        assert!(
            (middle.x - at_22_5).abs() < 1e-9 && middle.y > 0.0,
            "the wall arc the short way round, through 22.5°: {middle}"
        );
    }));
    steps.extend(snap_as("workflow/turbine-06-arcs"));

    // Extruded to the cap: the arcs come along.
    steps.push(with(|stage| {
        stage.app.relations.window = None;
        stage.app.selection.clear();
        let z = Z_INLET;
        let core = face_at(
            stage,
            [
                mm(0.0, 0.0, z),
                mm(CORE_SIDE, 0.0, z),
                mm(CORE_CORNER, CORE_CORNER, z),
                mm(0.0, CORE_SIDE, z),
            ],
        );
        let outer = face_at(
            stage,
            [
                mm(CORE_SIDE, 0.0, z),
                mm(PIPE, 0.0, z),
                mm(PIPE_45, PIPE_45, z),
                mm(CORE_CORNER, CORE_CORNER, z),
            ],
        );
        extrude(stage, &[core, outer], -Z_INLET);
    }));
    steps.extend(view_from(DVec3::new(1.0, 0.8, 0.6)));
    steps.extend(snap_as("workflow/turbine-07-extrude"));

    // The core's end point at the origin merged into the anchored tip.
    steps.extend([
        with(|stage| {
            stage.app.block_window = None;
            let both = all_at(stage, DVec3::ZERO);
            assert_eq!(both.len(), 2, "the tip and the core's end point");
            pick_points(stage, &both);
            stage.quiet();
        }),
        act(InputAction::MergePoints),
        with(|stage| {
            if let Some(window) = stage.app.merge_window.as_mut() {
                window.how = 0;
                let anchored = window
                    .points
                    .iter()
                    .position(|&p| p == *window.points.iter().min().expect("two"))
                    .expect("the first point");
                window.kept = anchored;
            }
        }),
    ]);
    steps.extend(snap_as("workflow/turbine-08-merge"));

    // The core's end onto the cone of the cap: three points moved up.
    steps.push(with(|stage| {
        stage.app.apply_merge_window();
        stage.app.merge_window = None;
        stage.app.selection.clear();
        let m0 = at(stage, mm(CORE_SIDE, 0.0, 0.0));
        let k = at(stage, mm(CORE_CORNER, CORE_CORNER, 0.0));
        let m90 = at(stage, mm(0.0, CORE_SIDE, 0.0));
        move_to(stage, m0, mm(CORE_SIDE, 0.0, CORE_SIDE));
        move_to(stage, k, mm(CORE_CORNER, CORE_CORNER, CORNER_CONE));
        move_to(stage, m90, mm(0.0, CORE_SIDE, CORE_SIDE));
        stage.quiet();
    }));
    steps.extend(view_from(DVec3::new(1.0, 0.5, 1.0)));
    steps.extend(snap_as("workflow/turbine-09-cone"));

    // The cap end of the outer block: its face at the rotor's inlet, from two typed points
    // and their turned copy, then the block between it and the slanted face.
    steps.push(with(|stage| {
        let d = Z_ROTOR_IN;
        let hub0 = typed(stage, mm(HUB_IN, 0.0, d));
        let sh0 = typed(stage, mm(SHROUD_IN, 0.0, d));
        edges(stage, &[hub0, sh0]);
        let copies = turned_copy(stage, &[hub0, sh0], 45.0);
        let (hub45, sh45) = (copies[0], copies[1]);
        edges(stage, &[hub0, hub45]);
        edges(stage, &[sh0, sh45]);
        arc_about_axis(stage, hub0, hub45, 45.0);
        arc_about_axis(stage, sh0, sh45, 45.0);
        let slanted = face_at(
            stage,
            [
                mm(CORE_SIDE, 0.0, CORE_SIDE),
                mm(PIPE, 0.0, 0.0),
                mm(PIPE_45, PIPE_45, 0.0),
                mm(CORE_CORNER, CORE_CORNER, CORNER_CONE),
            ],
        );
        stage.act(InputAction::SetSelectionFilter(SelectionFilter::Only(
            ElementKind::Face,
        )));
        stage.app.selection.clear();
        stage.app.selection.add(ElementKind::Face, &slanted);
        stage
            .app
            .selection
            .add(ElementKind::Face, &[hub0, sh0, sh45, hub45]);
        stage.quiet();
    }));
    steps.extend(view_from(DVec3::new(1.0, 0.5, 1.0)));
    steps.extend(snap_as("workflow/turbine-10-cap-faces"));
    steps.push(with(|stage| {
        stage.act(InputAction::CreateBlock);
        stage.app.block_window = None;
        stage.act(InputAction::SetSelectionFilter(SelectionFilter::Auto));
        stage.app.selection.clear();
        stage.quiet();
        let d = Z_ROTOR_IN;
        let hub0 = at(stage, mm(HUB_IN, 0.0, d));
        let hub45 = at(stage, mm(HUB_IN_45, HUB_IN_45, d));
        let sh0 = at(stage, mm(SHROUD_IN, 0.0, d));
        let sh45 = at(stage, mm(SHROUD_IN_45, SHROUD_IN_45, d));
        let s = std::f64::consts::FRAC_1_SQRT_2;
        let m0 = at(stage, mm(CORE_SIDE, 0.0, CORE_SIDE));
        let k = at(stage, mm(CORE_CORNER, CORE_CORNER, CORNER_CONE));
        let w0 = at(stage, mm(PIPE, 0.0, 0.0));
        let w45 = at(stage, mm(PIPE_45, PIPE_45, 0.0));
        // The hub's arcs leave the cone along it: at 0° the core's own edge is the
        // reference, at 45° a temporary edge from the tip, deleted afterwards.
        let tip = at(stage, DVec3::ZERO);
        for (cone, hub) in [(m0, hub0), (k, hub45)] {
            make_arc(stage, cone, hub);
        }
        tangent(stage, [tip, m0], [m0, hub0]);
        edges(stage, &[tip, k]);
        tangent(stage, [tip, k], [k, hub45]);
        // The tangent goes first: deleting its edge would leave a warning about it.
        let last = model(stage).settings().relations.len() - 1;
        stage.app.remove_relation(last);
        stage.app.selection.clear();
        stage.app.selection.add(ElementKind::Line, &[tip, k]);
        stage.act(InputAction::DeleteSelection);
        stage.quiet();
        let [r, z] = SHROUD_CAP_ARC;
        arc(stage, w0, sh0, mm(r, 0.0, z));
        shape_edge(
            stage,
            w45,
            sh45,
            LineShape::ArcThroughPoint(mm(r * s, r * s, z)),
            false,
            true,
        );
    }));
    steps.extend(snap_as("workflow/turbine-11-cap"));

    // The quarter's cells, before it is copied.
    steps.push(with(|stage| {
        stage.app.apply_edge_window();
        stage.app.edge_window = None;
        let core = block_where(stage, |p| p.z * 1.0e3 < -10.0 && radius_mm(p) < 20.0);
        set_cells(
            stage,
            core,
            |a| (a != Along::Axis).then_some((6, 1.0)),
            false,
        );
        let pipe = block_where(stage, |p| p.z * 1.0e3 < -10.0 && radius_mm(p) > 25.0);
        set_cells(
            stage,
            pipe,
            |a| match a {
                Along::Axis => Some((25, 1.0)),
                Along::Out => Some((8, 1.0)),
                _ => None,
            },
            true,
        );
    }));
    steps.extend(snap_as("workflow/turbine-12-cells"));

    // The outer blocks mirrored onto the other half of the quarter.
    steps.extend([
        with(|stage| {
            stage.app.apply_block_window();
            stage.app.block_window = None;
            let outer = blocks_where(stage, |p| angle_of(p) < 40.0 && radius_mm(p) > 20.0);
            pick_blocks(stage, &outer);
            stage.quiet();
        }),
        act(InputAction::Replicate(ReplicateKind::Mirror)),
        with(|stage| {
            if let Some(window) = stage.app.replicate_window.as_mut() {
                window.point = DVec3::ZERO;
                window.direction = DirectionChoice::Typed(DVec3::new(1.0, -1.0, 0.0));
            }
        }),
    ]);
    steps.extend(snap_as("workflow/turbine-13-mirror"));

    // The stator: the quarter four times around the axis.
    steps.extend([
        with(apply_replicate),
        act(InputAction::SelectAll),
        with(|stage| polar_copies(stage, 3)),
        act(InputAction::FitAll),
    ]);
    steps.extend(snap_as("workflow/turbine-14-stator-polar"));
    steps.extend([
        with(|stage| {
            apply_replicate(stage);
            let blocks = stator(stage);
            interface(stage, &blocks, Z_ROTOR_IN, "rotorInlet_stator");
        }),
        act(InputAction::FitAll),
    ]);
    steps.extend(snap_as("workflow/turbine-15-stator"));

    // One blade passage of the rotor: its inlet face, with a thin layer at the tip.
    steps.extend([
        with(|stage| {
            let z = Z_ROTOR_IN;
            let mut p: Vec<VertexId> = ROTOR_IN
                .iter()
                .map(|[x, y]| typed(stage, mm(*x, *y, z)))
                .collect();
            edges(stage, &p);
            let copies = turned_copy(stage, &p, PITCH);
            p.extend(copies);
            for i in 0..3 {
                edges(stage, &[p[i], p[i + 3]]);
            }
            for i in 0..3 {
                arc_about_axis(stage, p[i], p[i + 3], PITCH);
            }
            stage.app.selection.clear();
            stage.quiet();
        }),
        act(InputAction::SetStandardView(StandardView::Front)),
        act(InputAction::FitAll),
        with(|stage| {
            let middle = mm(52.0 * 0.976, 52.0 * 0.216, 60.0);
            stage.app.panes.main_mut().zoom_about(middle, 0.45);
        }),
    ]);
    steps.extend(snap_as("workflow/turbine-16-rotor-face"));

    // Extruded in three steps: to the leading edge, the trailing edge and the outlet; the
    // trailing end widened to the hub and shroud of the outlet.
    steps.push(with(|stage| {
        let z = Z_ROTOR_IN;
        let turn = glam::DQuat::from_rotation_z(PITCH.to_radians());
        let mut p: Vec<DVec3> = ROTOR_IN.iter().map(|[x, y]| mm(*x, *y, z)).collect();
        p.extend(p.clone().into_iter().map(|q| turn * q));
        let last = |stage: &Stage<'_>, q: DVec3| *all_at(stage, q).last().expect("a point");
        let main: Vec<VertexId> = [p[0], p[1], p[4], p[3]]
            .iter()
            .map(|&q| last(stage, q))
            .collect();
        let tip: Vec<VertexId> = [p[1], p[2], p[5], p[4]]
            .iter()
            .map(|&q| last(stage, q))
            .collect();
        extrude(stage, &[main, tip], Z_LE - Z_ROTOR_IN);
        let le = faces_of(stage, &rotor(stage), |p| at_z(p, Z_LE));
        extrude(stage, &le, Z_TE - Z_LE);
        let rotor_blocks = rotor(stage);
        for (radius, factor) in [
            (ROTOR_IN[0], HUB_FACTOR),
            (ROTOR_IN[1], TIP_FACTOR),
            (ROTOR_IN[2], SHROUD_FACTOR),
        ] {
            let r = DVec3::new(radius[0], radius[1], 0.0).length();
            let ids = points_of(stage, &rotor_blocks, |p| {
                at_z(p, Z_TE) && (radius_mm(p) - r).abs() < 0.1
            });
            pick_points(stage, &ids);
            widen(stage, factor);
            stage.app.leave_transform_tools();
        }
        let te = faces_of(stage, &rotor(stage), |p| at_z(p, Z_TE));
        extrude(stage, &te, Z_ROTOR_OUT - Z_TE);
        stage.app.block_window = None;
        stage.app.selection.clear();
        stage.quiet();
    }));
    steps.extend(rotor_view());
    steps.extend(snap_as("workflow/turbine-17-rotor-extruded"));

    // The blade's gap: the passage cut at a sixth of its width, the blade block removed.
    steps.push(with(|stage| {
        let z = Z_ROTOR_IN;
        let hub = mm(ROTOR_IN[0][0], ROTOR_IN[0][1], z);
        let a = *all_at(stage, hub).last().expect("hub");
        let turned = glam::DQuat::from_rotation_z(PITCH.to_radians()) * hub;
        let b = *all_at(stage, turned).last().expect("hub");
        stage.app.cut_edge(a, b, BLADE_FRACTION);
        stage.app.selection.clear();
        let blade = blocks_where(stage, |p| {
            let z = p.z * 1.0e3;
            z > Z_LE && z < Z_TE && angle_of(p).abs() < 2.5 && radius_mm(p) < 66.0
        });
        assert_eq!(blade.len(), 1, "the blade block");
        pick_blocks(stage, &blade);
        stage.quiet();
    }));
    steps.extend(rotor_view());
    steps.extend(snap_as("workflow/turbine-18-blade-block"));
    steps.extend([
        act(InputAction::DeleteSelection),
        with(|stage| stage.quiet()),
    ]);
    steps.extend(rotor_view());
    steps.extend(snap_as("workflow/turbine-19-blade-gap"));

    // The blade turned at its trailing edge.
    steps.push(with(|stage| {
        let blocks = rotor(stage);
        let ids = points_of(stage, &blocks, |p| p.z * 1.0e3 > Z_TE - 0.01);
        pick_points(stage, &ids);
        rotate_about_axis(stage, TWIST);
        stage.app.leave_transform_tools();
        let ids = points_of(stage, &blocks, |p| p.z * 1.0e3 > Z_ROTOR_OUT - 0.01);
        pick_points(stage, &ids);
        rotate_about_axis(stage, EXIT_TURN);
        stage.quiet();
    }));
    steps.extend(rotor_view());
    steps.extend(snap_as("workflow/turbine-20-twist"));
    steps.push(with(|stage| {
        stage.app.leave_transform_tools();
        stage.quiet();
    }));

    // The passage's cells, before it is copied.
    steps.push(with(|stage| {
        let passage = block_where(stage, |p| {
            let z = p.z * 1.0e3;
            z > Z_LE && z < Z_TE && radius_mm(p) < 66.0 && angle_of(p) > 5.0
        });
        let tip = block_where(stage, |p| {
            let z = p.z * 1.0e3;
            z > Z_LE && z < Z_TE && radius_mm(p) > 66.0
        });
        set_cells(stage, tip, |a| (a == Along::Out).then_some((2, 1.0)), false);
        for (from, to) in [(Z_ROTOR_IN, Z_LE), (Z_TE, Z_ROTOR_OUT)] {
            let end = block_where(stage, move |p| {
                let z = p.z * 1.0e3;
                z > from && z < to
            });
            set_cells(
                stage,
                end,
                |a| (a == Along::Axis).then_some((2, 1.0)),
                false,
            );
        }
        set_cells(
            stage,
            passage,
            |a| match a {
                Along::Axis => Some((16, 1.0)),
                Along::Out => Some((12, 0.1)),
                Along::Round => Some((12, 1.0)),
                Along::In => None,
            },
            true,
        );
    }));
    steps.extend(rotor_view());
    steps.extend(snap_as("workflow/turbine-21-rotor-cells"));
    steps.push(with(|stage| {
        stage.app.apply_block_window();
        stage.app.block_window = None;
        stage.app.selection.clear();
        stage.quiet();
    }));

    // The curves along the blade: the passage cut in the middle of the blade, and each edge
    // along the blade two arcs, tangent to the straight pieces before and after and to each
    // other; the hub at 2.5° first, then the other seven.
    steps.push(with(|stage| {
        let le = rotor_point(stage, HUB_IN, 2.5, Z_LE);
        let te = rotor_point(stage, HUB_OUT, 2.5 + TWIST, Z_TE);
        stage.app.cut_edge(le, te, 0.5);
        stage.app.selection.clear();
        stage.quiet();
        biarc_along_blade(stage, HUB_IN, HUB_OUT, 2.5);
    }));
    steps.push(act(InputAction::ShowRelations));
    steps.extend(rotor_view());
    steps.extend(snap_as("workflow/turbine-22-tangents"));
    steps.push(with(|stage| {
        stage.app.relations.window = None;
        biarc_along_blade(stage, HUB_IN, HUB_OUT, 27.5);
        for side in [-2.5, 2.5, 27.5] {
            biarc_along_blade(stage, SHROUD_IN - CLEARANCE, SHROUD_OUT - CLEARANCE, side);
            biarc_along_blade(stage, SHROUD_IN, SHROUD_OUT, side);
        }
    }));

    // The rotor: twelve passages.
    steps.extend([
        with(|stage| {
            stage.act(InputAction::SetDisplayMode(DisplayMode::Surface));
            let blocks = rotor(stage);
            pick_blocks(stage, &blocks);
            polar_copies(stage, 11);
        }),
        act(InputAction::FitAll),
    ]);
    steps.extend(snap_as("workflow/turbine-23-rotor-polar"));
    // The joins between the passages: points the relations put a hair apart, merged.
    steps.extend([
        with(|stage| {
            apply_replicate(stage);
            let blocks = rotor(stage);
            let points = points_of(stage, &blocks, |_| true);
            pick_points(stage, &points);
            stage.quiet();
        }),
        act(InputAction::MergePoints),
        with(|stage| {
            if let Some(window) = stage.app.merge_window.as_mut() {
                window.how = 3;
                window.tolerance = JOIN_TOLERANCE * 1.0e-3;
            }
        }),
    ]);
    steps.extend(rotor_view());
    steps.extend(snap_as("workflow/turbine-24-joins"));
    steps.extend([
        with(|stage| {
            stage.app.apply_merge_window();
            stage.app.merge_window = None;
            stage.app.selection.clear();
            stage.act(InputAction::SetDisplayMode(DisplayMode::Surface));
            let blocks = rotor(stage);
            interface(stage, &blocks, Z_ROTOR_IN, "rotorInlet_rotor");
            interface(stage, &blocks, Z_ROTOR_OUT, "rotorOutlet_rotor");
        }),
        act(InputAction::FitAll),
    ]);
    steps.extend(snap_as("workflow/turbine-25-rotor"));

    // The outlet ring: one eighth, extruded and copied around.
    steps.extend([with(|stage| {
        let z = Z_ROTOR_OUT;
        let h0 = typed(stage, mm(HUB_OUT, 0.0, z));
        let s0 = typed(stage, mm(SHROUD_OUT, 0.0, z));
        edges(stage, &[h0, s0]);
        let copies = turned_copy(stage, &[h0, s0], 45.0);
        let (h45, s45) = (copies[0], copies[1]);
        edges(stage, &[s0, s45]);
        edges(stage, &[h0, h45]);
        arc_about_axis(stage, h0, h45, 45.0);
        arc_about_axis(stage, s0, s45, 45.0);
        let face = vec![h0, s0, s45, h45];
        extrude(stage, &[face], Z_OUTLET - Z_ROTOR_OUT);
        let ring = block_where(stage, |p| p.z * 1.0e3 > Z_ROTOR_OUT);
        set_cells(
            stage,
            ring,
            |a| (a == Along::Axis).then_some((20, 1.0)),
            false,
        );
        let blocks = outlet(stage);
        pick_blocks(stage, &blocks);
        polar_copies(stage, 7);
        apply_replicate(stage);
        let blocks = outlet(stage);
        interface(stage, &blocks, Z_ROTOR_OUT, "rotorOutlet_stator");
    })]);
    steps.extend(view_from(DVec3::new(1.0, 0.6, 0.5)));
    steps.extend(snap_as("workflow/turbine-26-outlet"));

    // The rotor region.
    steps.extend([
        act(InputAction::ToggleAssignRegion),
        with(|stage| {
            let blocks = rotor(stage);
            pick_blocks(stage, &blocks);
            stage.app.start_new_region();
            stage.app.region_state.dialog.new_name = "rotor".to_string();
        }),
    ]);
    steps.extend(snap_as("workflow/turbine-27-region"));
    steps.push(with(|stage| {
        let blocks = rotor(stage);
        stage.app.set_region_of(&blocks, Some("rotor"));
        stage.act(InputAction::ToggleAssignRegion);
        stage.app.selection.clear();
        stage.quiet();
    }));

    // Inlet, outlet, and the walls as the default patch.
    steps.push(with(|stage| {
        let blocks = stator(stage);
        let inlet = faces_of(stage, &blocks, |p| at_z(p, Z_INLET));
        stage
            .app
            .assign_faces_to(&inlet, new_patch("inlet", mesh_model::PatchType::Patch));
        let blocks = outlet(stage);
        let out = faces_of(stage, &blocks, |p| at_z(p, Z_OUTLET));
        stage
            .app
            .assign_faces_to(&out, new_patch("outlet", mesh_model::PatchType::Patch));
        stage
            .app
            .handle_legend_event(LegendEvent::Edit(FaceRole::DefaultPatch), false);
        if let Some(editor) = stage.app.patching.editor.as_mut() {
            editor.name = "walls".to_string();
            editor.patch_type =
                super::super::super::patch_types::TypeFields::of(&mesh_model::PatchType::Wall, 1.0);
        }
    }));
    steps.extend(snap_as("workflow/turbine-28-patches"));

    // The couples.
    steps.extend([
        with(|stage| {
            stage.app.apply_patch_editor();
            stage.app.patching.editor = None;
            stage.quiet();
        }),
        act(InputAction::EditNonConformalCouples),
        with(|stage| {
            for (name, owner, neighbour) in [
                ("rotorInlet", "rotorInlet_stator", "rotorInlet_rotor"),
                ("rotorOutlet", "rotorOutlet_rotor", "rotorOutlet_stator"),
            ] {
                if let Some(window) = stage.app.couples_window.as_mut() {
                    window.editing = None;
                    window.fields.name = name.to_string();
                    window.fields.owner = owner.to_string();
                    window.fields.neighbour = neighbour.to_string();
                }
                stage.app.apply_couples_window();
            }
            stage.quiet();
        }),
    ]);
    steps.extend(snap_as("workflow/turbine-29-couples"));

    // The check, with the cells.
    steps.extend([
        with(|stage| {
            stage.app.couples_window = None;
            stage.quiet();
        }),
        act(InputAction::ToggleDivisions),
    ]);
    steps.extend(view_from(DVec3::new(1.0, 0.6, 0.5)));
    steps.push(with(|stage| stage.app.reports_panel.is_open = true));
    steps.extend(snap_as("workflow/turbine-30-check"));

    // The extensions to five diameters.
    steps.push(with(|stage| {
        assert_clean(stage, "before the extension");
        stage.app.reports_panel.is_open = false;
        let blocks = stator(stage);
        let inlet = faces_of(stage, &blocks, |p| at_z(p, Z_INLET));
        extrude(stage, &inlet, -INLET_EXTENSION);
        let new = block_where(stage, |p| p.z * 1.0e3 < Z_INLET);
        set_cells(
            stage,
            new,
            |a| (a == Along::Axis).then_some((30, 1.0 / 6.0)),
            false,
        );
        let blocks = outlet(stage);
        let out = faces_of(stage, &blocks, |p| at_z(p, Z_OUTLET));
        extrude(stage, &out, OUTLET_EXTENSION);
        let new = block_where(stage, |p| p.z * 1.0e3 > Z_OUTLET);
        set_cells(
            stage,
            new,
            |a| (a == Along::Axis).then_some((20, 4.0)),
            false,
        );
        stage.app.selection.clear();
        stage.quiet();
        stage.app.reports_panel.is_open = true;
    }));
    steps.extend(view_from(DVec3::new(1.0, 0.6, 0.5)));
    steps.push(with(|stage| stage.app.reports_panel.is_open = true));
    steps.extend(snap_as("workflow/turbine-31-extended"));
    steps.push(with(|stage| {
        assert_clean(stage, "at the end");
        let m = model(stage);
        for (patch, z) in [
            ("inlet", Z_INLET - INLET_EXTENSION),
            ("outlet", Z_OUTLET + OUTLET_EXTENSION),
        ] {
            let faces = &m.patch(patch).expect("the patch").faces;
            assert!(
                faces
                    .iter()
                    .filter_map(|f| m.face(*f))
                    .all(|f| (position(m, f.vertices[0]).z * 1.0e3 - z).abs() < 0.01),
                "{patch} moved to the new end"
            );
        }
        stage.app.reports_panel.is_open = false;
        stage.app.begin_export(None);
    }));
    steps.extend(snap_as("workflow/turbine-32-export"));

    steps
}
