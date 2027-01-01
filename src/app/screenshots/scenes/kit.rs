//! What the tutorials' scenes build with: the edits a reader of the tutorial makes, through the
//! same functions the keys, dialogs and fields call. Lengths are given as typed, in the unit
//! the dictionary shows.

use glam::DVec3;
use mesh_model::{BlockId, LineShape, PatchType, VertexId};

use super::super::super::block_window::DirectionGrading;
use super::super::super::edge_shape_fields::{EdgePlace, ShapeFields};
use super::super::super::element_section::Edit;
use super::super::super::patches::TargetChoice;
use super::super::super::replicate_window::DirectionChoice;
use super::super::super::step_tree::Typed;
use super::super::super::variables_window::VariableEdit;
use super::super::{Stage, Step};
use super::{model, position, snap_as, with};
use crate::editing::grading::{Walls, wall_layout};
use crate::editing::patches::PatchTarget;
use crate::editing::steps::{Step as TreeStep, StepAction, StepOutcome};
use crate::input::shortcuts::{InputAction, ReplicateKind};
use crate::selection::{ElementKind, SelectionFilter};
use crate::ui::number_field::{FieldInput, FieldUnit, read};
use crate::viewport::scene::FaceRole;
use crate::viewport::scene::legend::LegendEvent;

/// How near a point has to be to a place to be the one there, in the shown unit.
const NEAR: f64 = 1.0e-3;

/// `text` as a number field reads it.
pub(super) fn input(stage: &Stage<'_>, text: &str, unit: FieldUnit) -> FieldInput {
    read(&stage.app.field_variables(), text, unit)
        .unwrap_or_else(|problem| panic!("{text}: {problem}"))
}

/// Metres per shown unit.
pub(super) fn factor(stage: &Stage<'_>) -> f64 {
    stage.app.metres_per_unit()
}

/// Where the point `id` is, in the shown unit.
pub(super) fn place(stage: &Stage<'_>, id: VertexId) -> DVec3 {
    position(model(stage), id) / factor(stage)
}

/// The points at `at` (shown unit), the one made first in front.
pub(super) fn points_at(stage: &Stage<'_>, at: [f64; 3]) -> Vec<VertexId> {
    points_where(stage, |p| p.distance(DVec3::from(at)) < NEAR)
}

/// The one point at `at` (shown unit).
pub(super) fn point_at(stage: &Stage<'_>, at: [f64; 3]) -> VertexId {
    let found = points_at(stage, at);
    let all: Vec<DVec3> = (model(stage).iter_vertices())
        .map(|(id, _)| place(stage, id))
        .collect();
    assert_eq!(found.len(), 1, "one point at {at:?} of {all:?}");
    found[0]
}

/// The points whose place (shown unit) passes `keep`.
pub(super) fn points_where(stage: &Stage<'_>, keep: impl Fn(DVec3) -> bool) -> Vec<VertexId> {
    let ids = model(stage).iter_vertices().map(|(id, _)| id);
    ids.filter(|id| keep(place(stage, *id))).collect()
}

/// The faces that belong to one block at most and whose corners (shown unit) all pass `keep`.
pub(super) fn outer_faces(stage: &Stage<'_>, keep: impl Fn(DVec3) -> bool) -> Vec<Vec<VertexId>> {
    faces_of_blocks(stage, |n| n < 2, keep)
}

/// The faces of no block whose corners (shown unit) all pass `keep`.
pub(super) fn loose_faces(stage: &Stage<'_>, keep: impl Fn(DVec3) -> bool) -> Vec<Vec<VertexId>> {
    faces_of_blocks(stage, |n| n == 0, keep)
}

/// The faces with a number of blocks that `counts` takes and corners that all pass `keep`.
fn faces_of_blocks(
    stage: &Stage<'_>,
    counts: impl Fn(usize) -> bool,
    keep: impl Fn(DVec3) -> bool,
) -> Vec<Vec<VertexId>> {
    let m = model(stage);
    m.iter_faces()
        .filter(|(id, _)| counts(m.find_blocks_using_face(*id).len()))
        .map(|(_, face)| face.vertices.clone())
        .filter(|face| face.iter().all(|v| keep(place(stage, *v))))
        .collect()
}

/// The blocks whose middle (of the corners, shown unit) passes `keep`.
pub(super) fn blocks_where(stage: &Stage<'_>, keep: impl Fn(DVec3) -> bool) -> Vec<BlockId> {
    let middle = |corners: &[VertexId; 8]| {
        let sum: DVec3 = corners.iter().map(|id| place(stage, *id)).sum();
        sum / 8.0
    };
    let blocks = model(stage).iter_blocks();
    blocks
        .filter(|(_, block)| keep(middle(&block.vertices)))
        .map(|(id, _)| id)
        .collect()
}

/// The one block whose middle (shown unit) passes `keep`.
pub(super) fn block_where(stage: &Stage<'_>, keep: impl Fn(DVec3) -> bool) -> BlockId {
    let found = blocks_where(stage, keep);
    assert_eq!(found.len(), 1, "one block");
    found[0]
}

/// Picks `elements` of `kind`, as clicks with `Shift`, with the selection mode of that kind.
pub(super) fn pick(stage: &mut Stage<'_>, kind: ElementKind, elements: &[Vec<VertexId>]) {
    assert!(!elements.is_empty(), "something to pick");
    stage.act(InputAction::SetSelectionFilter(SelectionFilter::Only(kind)));
    stage.app.pick.selection.clear();
    for element in elements {
        stage.app.pick.selection.add(kind, element);
    }
}

/// Picks `points`.
pub(super) fn pick_points(stage: &mut Stage<'_>, points: &[VertexId]) {
    let each: Vec<Vec<VertexId>> = points.iter().map(|id| vec![*id]).collect();
    pick(stage, ElementKind::Point, &each);
}

/// Picks `blocks`.
pub(super) fn pick_blocks(stage: &mut Stage<'_>, blocks: &[BlockId]) {
    let corners = |id: &BlockId| model(stage).block(*id).expect("a block").vertices.to_vec();
    let blocks: Vec<Vec<VertexId>> = blocks.iter().map(corners).collect();
    pick(stage, ElementKind::Block, &blocks);
}

/// Lets go of the picks and closes the dialogs, so that the picture shows the mesh.
pub(super) fn let_go(stage: &mut Stage<'_>) {
    stage.app.leave_transform_tools();
    stage.app.close_tool_windows();
    stage.app.pick.selection.clear();
    stage.act(InputAction::SetSelectionFilter(SelectionFilter::Auto));
    stage.quiet();
}

/// Opens the dialog of the step taken last and returns its index.
pub(super) fn last_step(stage: &mut Stage<'_>) -> usize {
    let index = stage.app.history.edits.steps().steps().len() - 1;
    stage.app.step_tree.open = Some(index);
    index
}

/// `Alt+V`, then the coordinates typed in the step's dialog; the new point.
pub(super) fn vertex(stage: &mut Stage<'_>, at: [&str; 3]) -> VertexId {
    stage.app.pick.selection.clear();
    stage.act(InputAction::CreateVertex);
    let index = stage.app.step_tree.open.expect("the step's dialog");
    for (axis, text) in at.into_iter().enumerate() {
        let typed = input(stage, text, FieldUnit::Length);
        stage
            .app
            .take_typed(index, Typed::Coordinate(0, axis, typed));
    }
    stage.quiet();
    stage.app.history.edits.steps().steps()[index]
        .action
        .corners()[0]
        .point
}

/// Joins `points` in order with edges: two picked, then `Alt+E`.
pub(super) fn join(stage: &mut Stage<'_>, points: &[VertexId]) {
    for pair in points.windows(2) {
        pick_points(stage, pair);
        stage.act(InputAction::CreateEdge);
    }
    stage.quiet();
}

/// Picks `faces` and extrudes them (`E`), with the depth and the cells typed in the step's
/// dialog, which stays open.
pub(super) fn extrude(
    stage: &mut Stage<'_>,
    faces: &[Vec<VertexId>],
    depth: &str,
    cells: Option<u32>,
) {
    pick(stage, ElementKind::Face, faces);
    let n_before = n_blocks(stage);
    stage.act(InputAction::ExtrudeFaces);
    let said = stage.app.notice_text();
    assert!(n_blocks(stage) > n_before, "new blocks: {said:?}");
    let index = last_step(stage);
    let typed = input(stage, depth, FieldUnit::Length);
    stage.app.take_typed(index, Typed::Depth(typed));
    if let Some(cells) = cells {
        let typed = input(stage, &cells.to_string(), FieldUnit::Plain);
        stage.app.take_typed(index, Typed::Along(typed));
    }
    stage.quiet();
}

/// Changes the first step whose action `change` takes, as typed in its dialog; how many
/// steps are not carried out any more.
pub(super) fn change_step(
    stage: &mut Stage<'_>,
    change: impl Fn(usize, &StepAction) -> Option<Typed>,
) -> usize {
    let steps = stage.app.history.edits.steps().steps();
    let found = (steps.iter().enumerate())
        .find_map(|(index, step)| Some((index, change(index, &step.action)?)));
    let (index, typed) = found.expect("the step to change");
    stage.app.step_tree.open = Some(index);
    stage.app.take_typed(index, typed);
    let steps = stage.app.history.edits.steps().steps();
    let is_off = |step: &std::sync::Arc<TreeStep>| step.outcome != StepOutcome::Active;
    let n_off = steps.iter().filter(|step| is_off(step)).count();
    stage.quiet();
    n_off
}

/// An axis as the Pattern and Revolve dialogs take it.
#[derive(Clone, Copy, Debug)]
pub(super) struct AxisThrough {
    /// The world axis it runs along: 0 for X, 1 for Y, 2 for Z.
    pub axis: usize,
    /// A point it goes through, in the shown unit.
    pub point: [f64; 3],
}

/// Opens the Revolve dialog for the picks and fills it in: `segments` pieces of `angle`
/// degrees each, all the way round without one, with `cells` cells each.
pub(super) fn open_revolve(
    stage: &mut Stage<'_>,
    about: AxisThrough,
    (angle, segments): (Option<f64>, u32),
    cells: u32,
) {
    stage.act(InputAction::RevolveFaces);
    let point = DVec3::from(about.point) * factor(stage);
    let window = stage.app.windows.revolve.as_mut().expect("the dialog");
    window.point = point;
    window.direction = DirectionChoice::Axis(about.axis);
    window.axis_edge = None;
    window.is_full_rotation = angle.is_none();
    window.angle_deg = angle.unwrap_or(window.angle_deg);
    window.segments = segments;
    window.cells_per_segment = cells;
}

/// Applies the open Revolve dialog.
pub(super) fn apply_revolve(stage: &mut Stage<'_>) {
    stage.app.apply_revolve_window();
    stage.app.windows.revolve = None;
    stage.quiet();
}

/// Opens the Pattern dialog for polar copies of the picks: `copies` of `angle` degrees each,
/// spread all the way round without one.
pub(super) fn open_polar(
    stage: &mut Stage<'_>,
    about: AxisThrough,
    angle: Option<f64>,
    copies: u32,
) {
    stage.act(InputAction::Replicate(ReplicateKind::Polar));
    let point = DVec3::from(about.point) * factor(stage);
    let window = stage.app.windows.replicate.as_mut().expect("the dialog");
    window.point = point;
    window.direction = DirectionChoice::Axis(about.axis);
    window.is_full_rotation = angle.is_none();
    window.angle_deg = angle.unwrap_or(window.angle_deg);
    window.copies = copies;
}

/// Applies the open Pattern dialog.
pub(super) fn apply_pattern(stage: &mut Stage<'_>) {
    stage.app.apply_replicate_window();
    stage.app.windows.replicate = None;
    stage.quiet();
}

/// Turns the picks by `degrees` about `about` with the rotate tool, its pivot typed first.
pub(super) fn rotate(stage: &mut Stage<'_>, about: AxisThrough, degrees: f64) {
    let selection = stage.app.pick.selection.clone();
    stage.act(InputAction::ToggleRotateTool);
    let pivot = DVec3::from(about.point) * factor(stage);
    stage.app.transform.set_pivot(pivot, &selection);
    stage
        .app
        .commit_dialog_value(about.axis, &degrees.to_string());
    stage.quiet();
}

/// A coordinate typed in the Element section for the point `id`.
pub(super) fn retype(stage: &mut Stage<'_>, id: VertexId, axis: usize, text: &str) {
    let edit = match input(stage, text, FieldUnit::Length) {
        FieldInput::Number(value) => {
            let mut to = position(model(stage), id);
            to[axis] = value * factor(stage);
            Edit::PointTo(id, to)
        }
        other => {
            let expression = other.expression().expect("an expression").to_string();
            Edit::BindCoordinate(id, axis, expression)
        }
    };
    stage.app.apply_element_edit(edit);
    stage.quiet();
}

/// How the cells along a direction are graded, seen along the axis given with it.
#[derive(Clone, Copy, Debug)]
pub(super) enum Graded {
    /// The last cell over the first.
    Ratio(f64),
    /// A first cell of this size (shown unit) at the start: the button "start".
    Start(f64),
    /// At the end: the button "end".
    End(f64),
    /// At both ends: the button "both".
    Both(f64),
}

/// The cells of a block along a direction in space.
#[derive(Clone, Copy, Debug)]
pub(super) struct Cells {
    /// Which way, roughly.
    pub along: DVec3,
    /// How many.
    pub count: u32,
    /// Their grading, or as it is.
    pub graded: Option<Graded>,
}

/// `count` cells along `along`, graded as they are.
pub(super) fn cells(along: DVec3, count: u32) -> Cells {
    Cells {
        along,
        count,
        graded: None,
    }
}

/// `count` cells along `along`, graded so.
pub(super) fn graded(along: DVec3, count: u32, graded: Graded) -> Cells {
    Cells {
        along,
        count,
        graded: Some(graded),
    }
}

/// The direction of `block` that runs most along `along`, and whether it runs the other way.
fn direction_along(stage: &Stage<'_>, block: BlockId, along: DVec3) -> (usize, bool) {
    let m = model(stage);
    let axes = crate::editing::reorder::block_axes(m, m.block(block).expect("a block"));
    let share = |d: &usize| axes[*d].normalize_or_zero().dot(along.normalize());
    let best = (0..3).max_by(|a, b| share(a).abs().total_cmp(&share(b).abs()));
    let best = best.expect("three directions");
    (best, share(&best) < 0.0)
}

/// The grading of a direction of `length` with `count` cells, run the other way if asked.
fn grading_of(graded: Graded, length: f64, count: u32, is_reversed: bool) -> DirectionGrading {
    let layout = |first: f64, walls| {
        let entry = wall_layout(length, count, first, walls);
        DirectionGrading::of(&[entry.unwrap_or_else(|problem| panic!("{problem}"))])
    };
    match (graded, is_reversed) {
        (Graded::Ratio(ratio), false) => DirectionGrading::Ratio(ratio),
        (Graded::Ratio(ratio), true) => DirectionGrading::Ratio(1.0 / ratio),
        (Graded::Start(first), false) | (Graded::End(first), true) => layout(first, Walls::Start),
        (Graded::End(first), false) | (Graded::Start(first), true) => layout(first, Walls::End),
        (Graded::Both(first), _) => layout(first, Walls::Both),
    }
}

/// Picks `block`, `F2`, and types its cells in the block editor, which stays open.
pub(super) fn edit_cells(stage: &mut Stage<'_>, block: BlockId, wanted: &[Cells]) {
    pick_blocks(stage, &[block]);
    let m = model(stage);
    let corners = m.block(block).expect("a block").vertices;
    let lengths = crate::editing::element_info::block_lengths(m, block).expect("a block");
    let unit = factor(stage);
    let found: Vec<(usize, bool)> = (wanted.iter())
        .map(|w| direction_along(stage, block, w.along))
        .collect();
    stage.app.open_block_window_on(corners);
    let window = stage.app.windows.block.as_mut().expect("the editor");
    for (cells, (d, is_reversed)) in wanted.iter().zip(found) {
        window.counts[d] = cells.count;
        if let Some(graded) = cells.graded {
            let length = lengths[d] / unit;
            window.gradings[d] = grading_of(graded, length, cells.count, is_reversed);
            if let Graded::Start(first) | Graded::End(first) | Graded::Both(first) = graded {
                window.wall_cells[d] = first;
            }
        }
    }
    stage.quiet();
}

/// "edge grading" in the open block editor: the edges along `along` whose middle (shown unit)
/// passes `keep` get `ratio`, seen along `along`.
pub(super) fn grade_edges(
    stage: &mut Stage<'_>,
    along: DVec3,
    keep: impl Fn(DVec3) -> bool,
    ratio: f64,
) {
    let block = stage.app.windows.block.as_ref().expect("the editor").block;
    let (d, is_reversed) = direction_along(stage, block, along);
    let corners = model(stage).block(block).expect("a block").vertices;
    let edges = mesh_model::HEX_EDGE_CORNERS[d * 4..d * 4 + 4].iter();
    let kept: Vec<bool> = edges
        .map(|[a, b]| keep((place(stage, corners[*a]) + place(stage, corners[*b])) / 2.0))
        .collect();
    let window = stage.app.windows.block.as_mut().expect("the editor");
    window.is_edge_grading = true;
    for edge in (0..4).filter(|edge| kept[*edge]) {
        let ratio = if is_reversed { 1.0 / ratio } else { ratio };
        window.edge_gradings[d * 4 + edge] = DirectionGrading::Ratio(ratio);
    }
}

/// Types the variable or expression `text` as the cells along `along` in the open block editor.
pub(super) fn link_cells(stage: &mut Stage<'_>, along: DVec3, text: &str) {
    let block = stage.app.windows.block.as_ref().expect("the editor").block;
    let (d, _) = direction_along(stage, block, along);
    let window = stage.app.windows.block.as_mut().expect("the editor");
    window.links[d] = Some(text.to_string());
}

/// Applies the open block editor.
pub(super) fn apply_cells(stage: &mut Stage<'_>) {
    stage.app.apply_block_window();
    stage.app.windows.block = None;
    stage.app.pick.selection.clear();
    stage.quiet();
}

/// The cells of `block`, typed and applied.
pub(super) fn set_cells(stage: &mut Stage<'_>, block: BlockId, wanted: &[Cells]) {
    edit_cells(stage, block, wanted);
    apply_cells(stage);
}

/// `P`, `faces` picked, and "New patch…" with `name` and `kind`, assigned.
pub(super) fn assign(stage: &mut Stage<'_>, faces: &[Vec<VertexId>], name: &str, kind: PatchType) {
    assert!(!faces.is_empty(), "faces for {name}");
    let target = PatchTarget::New {
        name: name.to_string(),
        patch_type: kind,
        groups: Vec::new(),
    };
    stage.app.assign_faces_to(faces, target);
    stage.quiet();
}

/// Opens the Assign patch dialog on `faces` with `name` typed for a new patch.
pub(super) fn open_assign(stage: &mut Stage<'_>, faces: &[Vec<VertexId>], name: &str) {
    pick(stage, ElementKind::Face, faces);
    stage.act(InputAction::ToggleAssignPatch);
    stage.app.patching.dialog.target = TargetChoice::New;
    stage.app.patching.dialog.new_name = name.to_string();
    stage.quiet();
}

/// Opens the patch editor on the default patch with `name` and `kind` filled in.
pub(super) fn edit_default_patch(stage: &mut Stage<'_>, name: &str, kind: &PatchType) {
    let edit = LegendEvent::Edit(FaceRole::DefaultPatch);
    stage.app.handle_legend_event(edit, false);
    let editor = stage.app.patching.editor.as_mut().expect("the editor");
    editor.name = name.to_string();
    editor.patch_type = super::super::super::patch_types::TypeFields::of(kind, 1.0);
}

/// Applies the open patch editor.
pub(super) fn apply_patch_editor(stage: &mut Stage<'_>) {
    stage.app.apply_patch_editor();
    stage.app.patching.editor = None;
    stage.quiet();
}

/// Types `rows` into the Variables dialog: new variables, or other values of those there.
pub(super) fn variables(stage: &mut Stage<'_>, rows: &[(&str, &str)]) {
    for (name, expression) in rows {
        let there = &model(stage).settings().variables;
        let n = there.len();
        let index = there.iter().position(|v| v.name == *name);
        if index.is_none() {
            let app = &mut stage.app;
            app.apply_variable_edit(VariableEdit::Add);
            app.apply_variable_edit(VariableEdit::Name(n, (*name).to_string()));
        }
        let edit = VariableEdit::Expression(index.unwrap_or(n), (*expression).to_string());
        stage.app.apply_variable_edit(edit);
    }
}

/// Picks the edge from `a` to `b` and fills `shape`, seen from `a` and in the shown unit, into
/// the edge editor, which stays open.
pub(super) fn edit_shape(stage: &mut Stage<'_>, [a, b]: [VertexId; 2], shape: &LineShape) {
    pick(stage, ElementKind::Line, &[vec![a, b]]);
    stage.act(InputAction::EditEdge);
    let unit = factor(stage);
    let scaled = |points: &[DVec3]| points.iter().map(|p| *p * unit).collect::<Vec<_>>();
    let window = stage.app.windows.edge.as_ref().expect("the edge editor");
    let (start, end) = (window.start, window.end);
    let shape = match shape {
        LineShape::ArcThroughPoint(p) => LineShape::ArcThroughPoint(*p * unit),
        LineShape::Spline(points) if start == a => LineShape::Spline(scaled(points)),
        LineShape::Spline(points) => LineShape::Spline(scaled(points).into_iter().rev().collect()),
        other => other.clone(),
    };
    let place = EdgePlace {
        start: position(model(stage), start),
        end: position(model(stage), end),
        side: DVec3::Z,
    };
    let window = stage.app.windows.edge.as_mut().expect("the edge editor");
    window.shape = ShapeFields::of(&place, &shape, unit);
    stage.quiet();
}

/// Applies the open edge editor.
pub(super) fn apply_shape(stage: &mut Stage<'_>) {
    stage.app.apply_edge_window();
    stage.app.windows.edge = None;
    stage.app.pick.selection.clear();
    stage.quiet();
}

/// Makes a face of `points`: picked, then `Alt+F`.
pub(super) fn face(stage: &mut Stage<'_>, points: &[VertexId]) {
    pick_points(stage, points);
    stage.act(InputAction::CreateFace);
    stage.quiet();
}

/// The errors and warnings of the check, without those about `allowed`.
pub(super) fn problems(stage: &Stage<'_>, allowed: &[&str]) -> Vec<String> {
    let reports = stage.app.reports().iter();
    reports
        .filter(|report| report.severity != diagnostics::Severity::Note)
        .map(|report| report.to_line())
        .filter(|line| !allowed.iter().any(|text| line.contains(text)))
        .collect()
}

/// Asserts that the check has no errors and no warnings: the tutorials say so at their end.
pub(super) fn assert_clean(stage: &Stage<'_>, when: &str) {
    let problems = problems(stage, &[]);
    let named: Vec<(String, DVec3)> = model(stage)
        .iter_vertices()
        .map(|(id, _)| (id.to_string(), place(stage, id)))
        .collect();
    assert!(problems.is_empty(), "{when}: {problems:#?} {named:?}");
}

/// The number of faces of the patch `name`.
pub(super) fn patch_faces(stage: &Stage<'_>, name: &str) -> usize {
    model(stage)
        .patch(name)
        .map_or(0, |patch| patch.faces.len())
}

/// The number of blocks, to see that a step made what the tutorial says.
pub(super) fn n_blocks(stage: &Stage<'_>) -> usize {
    model(stage).iter_blocks().count()
}

/// A new, empty dictionary `cases/<name>/system/blockMeshDict` shown and written in `unit`.
pub(super) fn new_case(name: &'static str, unit: &'static str) -> Step {
    with(move |stage| {
        super::new_dictionary(stage, name);
        let unit = || Some(project_storage::UnitSetting::Unit(unit.into()));
        stage.app.settings.overrides.display_unit = unit();
        stage.app.settings.overrides.write_back_unit = unit();
    })
}

/// The file dialog of a new dictionary in the empty case `name`, as its first picture.
pub(super) fn new_file_dialog(name: &'static str) -> [Step; 2] {
    let browse = with(move |stage| {
        let system = stage.scratch.join("cases").join(name).join("system");
        let _ = std::fs::remove_dir_all(&system);
        let _ = std::fs::create_dir_all(&system);
        stage.app.files.browse_folder = system;
    });
    [browse, super::act(InputAction::NewDictionary)]
}

/// Takes the pointer out of the window, so that nothing is lit up under it.
pub(super) fn no_pointer() -> Step {
    Step::Events(Box::new(|_| vec![egui::Event::PointerGone]))
}

/// The picture of the export dialog, then the export itself: the end of each tutorial, whose
/// mesh has to pass the check.
pub(super) fn export(picture: &'static str) -> Vec<Step> {
    let mut steps = vec![with(|stage| {
        let_go(stage);
        stage.app.begin_export(None);
    })];
    steps.extend(snap_as(picture));
    steps.push(with(|stage| {
        stage.app.finish_export();
        stage.quiet();
        assert_clean(stage, "at the end");
    }));
    steps
}
