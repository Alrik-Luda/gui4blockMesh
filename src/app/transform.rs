//! The transform tools in the app (move, rotate and scale): move
//! `M`, rotate `R` and scale `S`, their drags, the axis and plane locks, the pivot and its
//! edit mode, and the marks and the gizmo drawn over the viewport. The tool dialog is in
//! `tool_dialog`.
//!
//! A move drag moves the selected points in the plane through the pivot that faces the
//! view, or along the locked axis or plane; it never moves in depth unseen. Rotate and
//! scale read the drag on screen around the pivot, as Blender does: the angle the cursor
//! turns around it, or the change of its distance from it. A drag that starts on a handle of
//! the gizmo runs under that handle's lock, any other drag under the lock of the keys. While
//! the drag runs, the model shows it (its inverse kept to take it back) and the check runs on
//! every change; letting go makes it one undoable step, `Esc` takes it back. Points projected
//! onto geometry stay where they are. The pivot is the shared midpoint of the selection, or
//! where the user put it with `P`, until the selection changes or the transform tools are
//! left; while it is being edited, every tool moves it.

use std::collections::BTreeSet;

use glam::{DVec2, DVec3};
use mesh_model::{ModelCommand, VertexId};

use super::ViewportApp;
use super::live_preview::LivePreview;
use super::tool_dialog::{DialogFocus, ToolDialog};
use crate::editing::apply_to_scratch;
use crate::editing::edge_shapes::commands_to_transform_selection;
use crate::editing::merge::{Merge, commands_to_merge_coincident};
use crate::editing::references::command_to_transform_references;
use crate::editing::relations::{ConflictPolicy, commands_to_set_anchored, mark_anchored};
use crate::editing::snap::{
    coarser_step, commands_to_move_onto_points, grid_step, is_multiple_of, round_to_step,
};
use crate::editing::{
    Axis, PointMap, TransformConstraint, angle_step, drag_point_in, rotation_axis_in,
    scale_factors, selection_pivot, turn_to_angle,
};
use crate::input::shortcuts::InputAction;
use crate::selection::{MouseTool, Selection};
use crate::viewport::camera::{CameraState, DEFAULT_FOCAL_LENGTH_PX};
use crate::viewport::geometry::sight_ray;
use crate::viewport::gizmos::transform::{
    GizmoHandle, GizmoKind, TRANSFORM_GIZMO_RADIUS_PX, TransformGizmo, axis_colour,
};
use crate::viewport::panes::PaneId;
use crate::viewport::scene::{DisplayMode, SELECTION_COLOUR};
use crate::viewport::{clip_segment_at_near_plane, rect_centre, screen_position};
use ::geometry::SnapKind;
use diagnostics::Severity;
use text_src::{Message, StatusId, labels, report, status};

/// Radius of the pivot mark, in pixels.
const PIVOT_MARK_RADIUS_PX: f32 = 6.0;
/// Width of a locked axis line, in pixels.
const LOCK_LINE_WIDTH_PX: f32 = 1.5;
/// How close to the cursor a point must be to snap onto it, in pixels.
const SNAP_RADIUS_PX: f32 = 12.0;
/// The least distance between grid marks on screen, in pixels; the grid step follows.
const GRID_MIN_SPACING_PX: f64 = 14.0;
/// Grid lines (or axis ticks) drawn on each side of the pivot.
const GRID_HALF_COUNT: i32 = 16;
/// The step a rotate drag snaps to with `Ctrl`, in degrees.
const ROTATE_SNAP_DEG: f64 = 15.0;
/// The step a scale drag snaps to with `Ctrl`.
const SCALE_SNAP_STEP: f64 = 0.1;
/// The cursor distance from the pivot on screen below which a rotate drag does not read an
/// angle (it would jump), in pixels.
const ROTATE_DEAD_ZONE_PX: f32 = 4.0;
/// The least distance on screen a scale drag measures its change against, in pixels: a drag
/// that starts close to the pivot (on the centre disc) still scales gently.
const SCALE_REFERENCE_MIN_PX: f32 = 40.0;

/// How a transform was placed. Snapped and typed placements are deliberate: with the
/// preference on, the points they set are anchored, and relations never move them again.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Placement {
    /// By the mouse, by eye: nothing deliberate about where it lands.
    Dragged,
    /// Snapped to a grid step or a point.
    Snapped,
    /// Typed in the tool dialog.
    Typed,
}

/// What a drag snapped to, for its mark.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum SnapMark {
    /// A point of the model, at this position.
    Point(DVec3),
    /// A grid mark, at this position.
    Grid(DVec3),
    /// A geometry surface, at this position on its vertex, edge or face.
    Surface(DVec3, SnapKind),
}

/// A transform drag in progress.
#[derive(Clone, Debug)]
pub(super) struct TransformDrag {
    /// The pane it runs in.
    pub(super) pane: PaneId,
    /// Where the button went down, in screen pixels.
    start_screen: egui::Pos2,
    /// The pivot when it started.
    pivot_at_start: DVec3,
    /// The lock it runs under: the grabbed handle's, else the keys'.
    constraint: TransformConstraint,
    /// The gizmo handle it started on, if any (drawn as grabbed).
    handle: Option<GizmoHandle>,
    /// What the drag does so far (a move of the pivot while it is being edited): the last
    /// transform the relations allowed.
    pub(super) map: PointMap,
    /// The transform shown in the model.
    preview: LivePreview,
    /// What a move snaps to now (`Ctrl` held), if anything.
    snap: Option<SnapMark>,
    /// Rotate: how far the cursor has turned around the pivot on screen (radians,
    /// clockwise positive), and its last screen angle.
    turn: f64,
    last_screen_angle: Option<f64>,
}

impl TransformDrag {
    /// The move so far: the translation of a move drag, nothing for rotate and scale.
    fn delta(&self) -> DVec3 {
        match self.map {
            PointMap::Translate(delta) => delta,
            _ => DVec3::ZERO,
        }
    }
}

/// Everything the transform tools keep while one of them is active.
#[derive(Clone, Debug, Default)]
pub(super) struct TransformSession {
    /// The lock of the keys: free, an axis or a plane.
    pub(super) constraint: TransformConstraint,
    /// True while a drag or the dialog moves the pivot instead of the selection.
    pub(super) is_pivot_editing: bool,
    /// A pivot the user placed, with the selection it belongs to.
    pivot_override: Option<(DVec3, Selection)>,
    /// The drag in progress.
    pub(super) drag: Option<TransformDrag>,
    /// The tool dialog.
    pub(super) dialog: ToolDialog,
    /// True to work in the picks' local frame instead of world coordinates
    /// ([`ViewportApp::transform_axes`]); kept when the tools are left, like the snapping.
    pub(super) is_local: bool,
}

impl TransformSession {
    /// The session after leaving the transform tools: no lock, no pivot of the user's, no
    /// drag; the dialog keeps its Δ / absolute and snapping choices.
    pub(super) fn reset(&mut self) {
        let ToolDialog {
            is_absolute,
            snaps_to_points,
            snaps_to_grid,
            snaps_to_geometry,
            goes_to_place,
            ..
        } = self.dialog;
        let is_local = self.is_local;
        *self = Self::default();
        self.is_local = is_local;
        self.dialog.is_absolute = is_absolute;
        self.dialog.goes_to_place = goes_to_place;
        self.dialog.snaps_to_points = snaps_to_points;
        self.dialog.snaps_to_grid = snaps_to_grid;
        self.dialog.snaps_to_geometry = snaps_to_geometry;
    }

    /// Puts the pivot at `at` for `selection`.
    pub(super) fn set_pivot(&mut self, at: DVec3, selection: &Selection) {
        self.pivot_override = Some((at, selection.clone()));
    }
}

/// `value` rounded to the nearest multiple of `step`.
fn snapped(value: f64, step: f64) -> f64 {
    (value / step).round() * step
}

impl ViewportApp {
    /// True if a transform tool is active.
    pub(super) fn is_transform_tool_active(&self) -> bool {
        matches!(
            self.mouse_tool,
            MouseTool::Move | MouseTool::Rotate | MouseTool::Scale
        )
    }

    /// What a drag or the dialog does now: move while the pivot is being edited, else the
    /// active tool's transform.
    pub(super) fn transform_operation(&self) -> GizmoKind {
        match self.mouse_tool {
            _ if self.transform.is_pivot_editing => GizmoKind::Move,
            MouseTool::Rotate => GizmoKind::Rotate,
            MouseTool::Scale => GizmoKind::Scale,
            _ => GizmoKind::Move,
        }
    }

    /// The lock in force: the running drag's, else the keys'.
    pub(super) fn effective_constraint(&self) -> TransformConstraint {
        self.transform
            .drag
            .as_ref()
            .map_or(self.transform.constraint, |drag| drag.constraint)
    }

    /// The name of the active transform tool, `Move pivot` while the pivot is being edited.
    pub(super) fn transform_title(&self) -> &'static str {
        match self.mouse_tool {
            _ if self.transform.is_pivot_editing => text_src::label(labels::transform::MOVE_PIVOT),
            MouseTool::Rotate => text_src::label(labels::tools::ROTATE),
            MouseTool::Scale => text_src::label(labels::tools::SCALE),
            _ => text_src::label(labels::tools::MOVE),
        }
    }

    /// `M`, `R` or `S`: switches to `tool` (from another transform tool the lock and the
    /// pivot stay), or leaves the transform tools if it is already active.
    fn toggle_transform_tool(&mut self, tool: MouseTool) {
        if self.mouse_tool == tool {
            self.leave_transform_tools();
            return;
        }
        self.cancel_transform_drag();
        if !self.is_transform_tool_active() {
            self.box_drag = None;
        }
        self.mouse_tool = tool;
    }

    /// Leaves the transform tools: back to the select tool, a running drag taken back, the
    /// lock and the user's pivot forgotten.
    pub(super) fn leave_transform_tools(&mut self) {
        self.cancel_transform_drag();
        if self.has_step_tree {
            self.close_transform_step();
        }
        self.transform.reset();
        self.mouse_tool = MouseTool::Select;
    }

    /// Drops a pivot the user placed once the selection it belongs to has changed: the pivot
    /// is then the new selection's midpoint again. Called once per frame.
    pub(super) fn maintain_pivot(&mut self) {
        if self
            .transform
            .pivot_override
            .as_ref()
            .is_some_and(|(_, selection)| *selection != self.selection)
        {
            self.transform.pivot_override = None;
        }
    }

    /// The pivot: where the user put it for this selection, else the selection's midpoint;
    /// during a move drag, where the drag has taken it. `None` without a selection.
    pub(super) fn transform_pivot(&self) -> Option<DVec3> {
        if let Some(drag) = &self.transform.drag {
            return Some(drag.pivot_at_start + drag.delta());
        }
        self.resting_pivot()
    }

    /// The pivot outside a drag: also where create commands put new geometry while something
    /// is selected.
    pub(super) fn resting_pivot(&self) -> Option<DVec3> {
        if let Some((pivot, selection)) = &self.transform.pivot_override
            && *selection == self.selection
        {
            return Some(*pivot);
        }
        let model = &self.document.as_ref()?.model;
        // The selected points and control points, each counting once.
        let control: Vec<DVec3> = self
            .selection
            .control_points()
            .iter()
            .filter_map(|p| crate::editing::edge_shapes::control_point_position(model, p))
            .chain(
                model
                    .settings()
                    .references
                    .iter()
                    .filter(|r| self.selection.references().contains(&r.name))
                    .map(|r| r.origin()),
            )
            .collect();
        if control.is_empty() {
            return selection_pivot(model, self.selection.points());
        }
        let points: Vec<DVec3> = self
            .selection
            .points()
            .iter()
            .filter_map(|id| model.vertex(*id).map(|v| v.world_position))
            .chain(control)
            .collect();
        Some(points.iter().sum::<DVec3>() / points.len() as f64)
    }

    /// The selected points a transform takes along, and how many it leaves because they are
    /// projected onto geometry (they stay on it).
    pub(super) fn transformable_points(&self) -> (BTreeSet<VertexId>, usize) {
        let Some(document) = &self.document else {
            return (BTreeSet::new(), 0);
        };
        let (free, held): (BTreeSet<VertexId>, BTreeSet<VertexId>) =
            self.selection.points().iter().partition(|id| {
                document
                    .model
                    .vertex(**id)
                    .is_some_and(|v| v.projection_geometry.is_empty())
            });
        (free, held.len())
    }

    /// The gizmo of the active transform tool in `pane` (drawn in `rect`), at the pivot;
    /// `None` without a selection or with the pivot behind the camera.
    pub(super) fn transform_gizmo(&self, pane: PaneId, rect: egui::Rect) -> Option<TransformGizmo> {
        if !self.is_transform_tool_active() {
            return None;
        }
        let pivot = self.transform_pivot()?;
        let camera = self.panes.camera(pane);
        let at = screen_position(camera, rect, pivot)?;
        let basis = camera.compute_basis();
        // The camera seen from the local frame: the gizmo then draws the frame's axes.
        let to_local = self.transform_axes().transpose();
        Some(TransformGizmo::magnified(
            self.transform_operation(),
            at,
            to_local * basis.right,
            to_local * basis.up,
            to_local * basis.forward,
            self.gizmo_scale(),
        ))
    }

    /// The gizmo handle under the cursor at `pointer` in `pane`, if any.
    pub(super) fn gizmo_handle_at(
        &self,
        pane: PaneId,
        rect: egui::Rect,
        pointer: egui::Pos2,
    ) -> Option<GizmoHandle> {
        self.transform_gizmo(pane, rect)?.handle_at(pointer)
    }

    /// The pivot on screen in `pane` (drawn in `rect`).
    fn pivot_on_screen(&self, pane: PaneId, rect: egui::Rect, pivot: DVec3) -> Option<egui::Pos2> {
        screen_position(self.panes.camera(pane), rect, pivot)
    }

    /// Where the cursor at `screen` in `pane` (drawn in `rect`) lands under `constraint`,
    /// for a move about `pivot`.
    fn drag_target(
        &self,
        pane: PaneId,
        rect: egui::Rect,
        screen: egui::Pos2,
        pivot: DVec3,
        constraint: TransformConstraint,
    ) -> Option<DVec3> {
        let camera = self.panes.camera(pane);
        let (origin, direction) = camera.ray_through(
            DVec2::new(screen.x as f64, screen.y as f64),
            rect_centre(rect),
            DEFAULT_FOCAL_LENGTH_PX,
        );
        drag_point_in(
            origin,
            direction,
            pivot,
            camera.compute_basis().forward,
            constraint,
            self.transform_axes(),
        )
    }

    /// The transform tools' part of the mouse in `pane`: a drag moves, rotates or scales the
    /// selection (or moves the pivot); a drag that starts on a gizmo handle runs under its
    /// lock. Clicks are handled like the select tool's by the caller.
    pub(super) fn handle_transform_drag(&mut self, pane: PaneId, response: &egui::Response) {
        if response.drag_started_by(egui::PointerButton::Primary) {
            let start = response
                .ctx
                .input(|i| i.pointer.press_origin())
                .or(response.interact_pointer_pos());
            match (self.resting_pivot(), start) {
                (Some(pivot), Some(start_screen)) => {
                    let handle = self.gizmo_handle_at(pane, response.rect, start_screen);
                    let last_screen_angle = self
                        .pivot_on_screen(pane, response.rect, pivot)
                        .map(|c| start_screen - c)
                        .filter(|v| v.length() > ROTATE_DEAD_ZONE_PX)
                        .map(|v| f64::from(v.y).atan2(f64::from(v.x)));
                    self.transform.drag = Some(TransformDrag {
                        pane,
                        start_screen,
                        pivot_at_start: pivot,
                        constraint: handle
                            .map_or(self.transform.constraint, GizmoHandle::constraint),
                        handle,
                        map: PointMap::Translate(DVec3::ZERO),
                        preview: LivePreview::default(),
                        snap: None,
                        turn: 0.0,
                        last_screen_angle,
                    });
                }
                (None, _) => self.notices.post(
                    Severity::Note,
                    Message::new(report::transform::SELECT_TO_TRANSFORM)
                        .with("action", self.transform_title().to_lowercase()),
                ),
                _ => {}
            }
        }
        let Some(drag) = &self.transform.drag else {
            return;
        };
        if drag.pane != pane {
            return;
        }
        if response.dragged_by(egui::PointerButton::Primary)
            && let Some(pointer) = response.interact_pointer_pos()
        {
            let is_snapping = response
                .ctx
                .input(|i| i.modifiers.command || i.modifiers.ctrl);
            let map = match self.transform_operation() {
                GizmoKind::Move => self.dragged_move(pane, response.rect, pointer, is_snapping),
                GizmoKind::Rotate => {
                    self.dragged_rotation(pane, response.rect, pointer, is_snapping)
                }
                GizmoKind::Scale => self.dragged_scale(pane, response.rect, pointer, is_snapping),
            };
            if let Some(map) = map {
                self.show_transform_preview(map);
            }
        }
        if response.drag_stopped_by(egui::PointerButton::Primary) {
            self.finish_transform_drag();
        }
    }

    /// The move of the running drag with the cursor at `pointer`, snapped with `Ctrl`.
    fn dragged_move(
        &mut self,
        pane: PaneId,
        rect: egui::Rect,
        pointer: egui::Pos2,
        is_snapping: bool,
    ) -> Option<PointMap> {
        let drag = self.transform.drag.as_ref()?;
        let (start_screen, pivot, constraint) =
            (drag.start_screen, drag.pivot_at_start, drag.constraint);
        let grab = self.drag_target(pane, rect, start_screen, pivot, constraint)?;
        let now = self.drag_target(pane, rect, pointer, pivot, constraint)?;
        let (delta, snap) = if is_snapping {
            self.snapped_delta(pane, rect, pointer, pivot, now - grab, constraint)
        } else {
            (now - grab, None)
        };
        if let Some(drag) = &mut self.transform.drag {
            drag.snap = snap;
        }
        Some(PointMap::Translate(delta))
    }

    /// The rotation of the running drag with the cursor at `pointer`: the turn of the cursor
    /// around the pivot on screen, added up across frames, about the lock's axis (the view
    /// direction when free); in steps of 15° with `Ctrl`.
    fn dragged_rotation(
        &mut self,
        pane: PaneId,
        rect: egui::Rect,
        pointer: egui::Pos2,
        is_snapping: bool,
    ) -> Option<PointMap> {
        let pivot = self.transform.drag.as_ref()?.pivot_at_start;
        let centre = self.pivot_on_screen(pane, rect, pivot)?;
        let forward = self.panes.camera(pane).compute_basis().forward;
        let axes = self.transform_axes();
        let drag = self.transform.drag.as_mut()?;
        let offset = pointer - centre;
        if offset.length() > ROTATE_DEAD_ZONE_PX {
            let now = f64::from(offset.y).atan2(f64::from(offset.x));
            if let Some(last) = drag.last_screen_angle {
                drag.turn += angle_step(last, now);
            }
            drag.last_screen_angle = Some(now);
        }
        let axis = rotation_axis_in(drag.constraint, forward, axes);
        let mut angle = turn_to_angle(drag.turn, axis, forward);
        if is_snapping {
            angle = snapped(angle.to_degrees(), ROTATE_SNAP_DEG).to_radians();
        }
        Some(PointMap::Rotate { pivot, axis, angle })
    }

    /// The scale of the running drag with the cursor at `pointer`: the change of its
    /// distance from the pivot on screen against where it started (at least
    /// `SCALE_REFERENCE_MIN_PX` away), on the axes the lock allows; in steps of 0.1 with
    /// `Ctrl`.
    fn dragged_scale(
        &mut self,
        pane: PaneId,
        rect: egui::Rect,
        pointer: egui::Pos2,
        is_snapping: bool,
    ) -> Option<PointMap> {
        let drag = self.transform.drag.as_ref()?;
        let (pivot, start_screen, constraint) =
            (drag.pivot_at_start, drag.start_screen, drag.constraint);
        let centre = self.pivot_on_screen(pane, rect, pivot)?;
        let start = start_screen.distance(centre);
        let reference = start.max(SCALE_REFERENCE_MIN_PX);
        let mut factor = 1.0 + f64::from((pointer.distance(centre) - start) / reference);
        if is_snapping {
            factor = snapped(factor, SCALE_SNAP_STEP).max(SCALE_SNAP_STEP);
        }
        let factors = scale_factors(factor, constraint);
        Some(if self.is_transform_local() {
            PointMap::ScaleAlong {
                pivot,
                factors,
                axes: self.transform_axes(),
            }
        } else {
            PointMap::Scale { pivot, factors }
        })
    }

    /// Shows the drag's transform `map`: takes the shown one back, then applies the new one,
    /// as the relations settle it, straight to the model (not to the history) and refreshes
    /// the view and the check. A transform the relations refuse leaves the last allowed one
    /// shown (the selection stops where they stop it) and says why once. While editing the
    /// pivot only the pivot follows.
    fn show_transform_preview(&mut self, map: PointMap) {
        let is_pivot_editing = self.transform.is_pivot_editing;
        let (points, _) = self.transformable_points();
        let policy = self.relation_policy();
        let limits = self.area_limits();
        let Some(drag) = &mut self.transform.drag else {
            return;
        };
        if drag.map == map && drag.preview.policy == policy {
            return;
        }
        if is_pivot_editing {
            drag.map = map;
            return;
        }
        let Some(document) = &mut self.document else {
            return;
        };
        let was_refused = drag.preview.refusal.is_some();
        drag.preview.take_back(&mut document.model);
        let mut commands = commands_to_transform_selection(
            &document.model,
            &points,
            self.selection.control_points(),
            &map,
        );
        commands.extend(command_to_transform_references(
            &document.model,
            self.selection.references(),
            &map,
        ));
        if drag
            .preview
            .show(&mut document.model, commands, policy, limits)
        {
            drag.map = map;
        }
        let refusal = (!was_refused)
            .then(|| drag.preview.refusal.clone())
            .flatten();
        if let Some(refusal) = refusal {
            let text = self.refusal_text(&self.transform_label(), &refusal);
            self.notices.post(Severity::Warning, text);
        }
        if self.has_live_check() {
            self.refresh_scene_and_check();
        } else {
            self.refresh_scene();
        }
    }

    /// The undo label of the active transform tool: "Move points", "Rotate points", …
    fn transform_label(&self) -> Message<StatusId> {
        Message::new(match self.mouse_tool {
            _ if self.transform.is_pivot_editing => status::step::MOVE_PIVOT_POINTS,
            MouseTool::Rotate => status::step::ROTATE_POINTS,
            MouseTool::Scale => status::step::SCALE_POINTS,
            _ => status::step::MOVE_POINTS,
        })
    }

    /// Takes a drag's shown transform back from the model; returns the drag.
    fn take_back_transform_preview(&mut self) -> Option<TransformDrag> {
        let mut drag = self.transform.drag.take()?;
        if drag.preview.is_shown()
            && let Some(document) = &mut self.document
        {
            drag.preview.take_back(&mut document.model);
            self.refresh_scene_and_check();
        }
        Some(drag)
    }

    /// Ends a drag: its transform (the last the relations allowed, with the policy it was
    /// shown under) becomes one undoable step, or the pivot goes where it was dragged.
    fn finish_transform_drag(&mut self) {
        let Some(drag) = self.take_back_transform_preview() else {
            return;
        };
        let policy = drag.preview.policy;
        let placement = if drag.snap.is_some() {
            Placement::Snapped
        } else {
            Placement::Dragged
        };
        match drag.map {
            PointMap::Translate(delta) if delta == DVec3::ZERO => {}
            PointMap::Translate(delta) if self.transform.is_pivot_editing => {
                self.transform
                    .set_pivot(drag.pivot_at_start + delta, &self.selection);
            }
            map if self.has_step_tree => self.under_policy(policy, |app| {
                app.take_map(map, drag.snap, drag.constraint, placement);
            }),
            PointMap::Translate(delta) => {
                self.move_selection_by(delta, placement, policy);
            }
            PointMap::Rotate { angle: 0.0, .. } => {}
            PointMap::Scale { factors, .. } | PointMap::ScaleAlong { factors, .. }
                if factors == DVec3::ONE => {}
            map => self.transform_selection(map, placement, policy),
        }
        if let Some(refusal) = &drag.preview.refusal {
            let message = Message::new(report::relations::STOPPED_WHERE_ALLOWED).with_text(
                "refusal",
                self.refusal_text(&self.transform_label(), refusal),
            );
            self.notices.post(Severity::Warning, message);
        }
    }

    /// The grid step for a transform about `at` in `pane`, in metres: the finest step of the
    /// 1, ½, ⅒ sequence (in dictionary units) whose marks are far enough apart on screen.
    pub(super) fn grid_step_at(&self, camera: &CameraState, at: DVec3) -> f64 {
        let factor = self.metres_per_unit();
        let right = camera.compute_basis().right;
        let project =
            |p: DVec3| camera.project_world_to_screen(p, DVec2::ZERO, DEFAULT_FOCAL_LENGTH_PX);
        let px_per_unit = match (project(at), project(at + right * factor)) {
            (Some(a), Some(b)) => a.distance(b),
            _ => 0.0,
        };
        grid_step(px_per_unit, GRID_MIN_SPACING_PX) * factor
    }

    /// A drag's move from `pivot` with `Ctrl` held: onto the visible point nearest the
    /// cursor (its coordinate along a locked axis, its place in a locked plane), else onto
    /// the geometry surface under the cursor (a vertex, else an edge, else its face; taken
    /// the same way under a lock), else to the grid of a locked axis or plane, else as
    /// dragged. The move and what it snapped to.
    pub(super) fn snapped_delta(
        &self,
        pane: PaneId,
        rect: egui::Rect,
        pointer: egui::Pos2,
        pivot: DVec3,
        dragged: DVec3,
        constraint: TransformConstraint,
    ) -> (DVec3, Option<SnapMark>) {
        let dialog = &self.transform.dialog;
        let axes = self.transform_axes();
        // Locks are taken in the frame's coordinates, counted from the pivot.
        let under_lock = |target: DVec3| {
            let local = axes.transpose() * (target - pivot);
            let kept = match constraint {
                TransformConstraint::Free => local,
                TransformConstraint::Axis(axis) => {
                    let mut on_axis = DVec3::ZERO;
                    on_axis[axis.index()] = local[axis.index()];
                    on_axis
                }
                TransformConstraint::Plane(normal) => {
                    let mut in_plane = local;
                    in_plane[normal.index()] = 0.0;
                    in_plane
                }
            };
            pivot + axes * kept
        };
        let include_hidden = self.view_options.mode == DisplayMode::XRay;
        if dialog.snaps_to_points {
            let moves_points = !self.transform.is_pivot_editing;
            let target = self.scene.nearest_point(
                pane.index(),
                pointer,
                SNAP_RADIUS_PX,
                include_hidden,
                |id| moves_points && self.selection.contains(id),
            );
            if let Some((_, target)) = target {
                return (under_lock(target) - pivot, Some(SnapMark::Point(target)));
            }
        }
        if dialog.snaps_to_geometry && self.view_options.show_geometry {
            let ray = sight_ray(self.panes.camera(pane), rect, pointer, SNAP_RADIUS_PX);
            if let Some(snap) = self.geometry_layer.snap(&ray, include_hidden) {
                return (
                    under_lock(snap.point) - pivot,
                    Some(SnapMark::Surface(snap.point, snap.kind)),
                );
            }
        }
        if dialog.snaps_to_grid && constraint != TransformConstraint::Free {
            let step = self.grid_step_at(self.panes.camera(pane), pivot);
            if axes != glam::DMat3::IDENTITY {
                // In a local frame the grid is counted from the pivot along its axes.
                let mut local = axes.transpose() * dragged;
                for axis in Axis::ALL {
                    let is_free_axis = match constraint {
                        TransformConstraint::Axis(locked) => axis == locked,
                        TransformConstraint::Plane(normal) => axis != normal,
                        TransformConstraint::Free => false,
                    };
                    local[axis.index()] = if is_free_axis {
                        round_to_step(local[axis.index()], step)
                    } else {
                        0.0
                    };
                }
                let snapped = pivot + axes * local;
                return (snapped - pivot, Some(SnapMark::Grid(snapped)));
            }
            let mut snapped = pivot + dragged;
            for axis in Axis::ALL {
                let is_free_axis = match constraint {
                    TransformConstraint::Axis(locked) => axis == locked,
                    TransformConstraint::Plane(normal) => axis != normal,
                    TransformConstraint::Free => false,
                };
                if is_free_axis {
                    snapped[axis.index()] = round_to_step(snapped[axis.index()], step);
                }
            }
            return (snapped - pivot, Some(SnapMark::Grid(snapped)));
        }
        (dragged, None)
    }

    /// Takes a running drag back without changing anything (`Esc` during a drag).
    pub(super) fn cancel_transform_drag(&mut self) {
        self.take_back_transform_preview();
    }

    /// A note that `n_held` selected points stayed on the geometry they are projected onto.
    pub(super) fn note_held_points(&mut self, n_held: usize) {
        if n_held > 0 {
            self.notices.post(
                Severity::Note,
                Message::new(report::transform::POINTS_STAYED_ON_GEOMETRY).with_text(
                    "points",
                    Message::new(report::count::POINTS).with("n", n_held),
                ),
            );
        }
    }

    /// Anchors the points about to move when the absolute position typed for them is the
    /// one they already have, as a typed move there would have, if the preference says
    /// placed points are anchored; one undoable step, nothing if they are anchored already.
    pub(super) fn anchor_typed_in_place(&mut self) {
        if !self.anchors_placed_points() {
            return;
        }
        let (points, _) = self.transformable_points();
        let Some(document) = &self.document else {
            return;
        };
        let commands = commands_to_set_anchored(&document.model, &points, true);
        if self.has_step_tree {
            if !commands.is_empty() {
                self.take_anchors(points, true);
            }
        } else if !commands.is_empty() {
            self.apply_edit(Message::new(status::step::ANCHOR), commands);
        }
    }

    /// Anchors the `points` that `commands` set, if `placement` was on purpose and the
    /// preference says placed points are anchored.
    fn anchor_if_placed(
        &self,
        commands: &mut [ModelCommand],
        points: &BTreeSet<VertexId>,
        placement: Placement,
    ) {
        if placement != Placement::Dragged && self.anchors_placed_points() {
            mark_anchored(commands, points);
        }
    }

    /// [`Self::apply_edit`] of a move of `points`, relations treated by `policy`; while
    /// merging coincident points is on, with the merge of each moved point that
    /// lands on a point that stays, in the same undo step, and the selection on the points
    /// they went to.
    fn apply_edit_merging(
        &mut self,
        label: Message<StatusId>,
        mut commands: Vec<ModelCommand>,
        points: &BTreeSet<VertexId>,
        policy: ConflictPolicy,
    ) -> bool {
        let merge = match &self.document {
            Some(document) if self.merges_coincident_points() => {
                let mut scratch = document.model.clone();
                let tolerance = mesh_model::same_position_tolerance(&document.model);
                apply_to_scratch(&mut scratch, &commands)
                    .and_then(|()| commands_to_merge_coincident(&scratch, points, tolerance))
            }
            _ => Ok(Merge::default()),
        };
        let merge = match merge {
            Ok(merge) => merge,
            Err(problem) => {
                self.notices.post(
                    Severity::Warning,
                    Message::new(report::transform::POINTS_NOT_MERGED)
                        .with_text("problem", problem),
                );
                Merge::default()
            }
        };
        if merge.pairs.is_empty() {
            return self.apply_edit_with_policy(label, commands, policy);
        }
        commands.extend(merge.commands);
        let mut selection = self.selection.clone();
        selection.map_points(|p| {
            merge
                .pairs
                .iter()
                .find(|(merged, _)| *merged == p)
                .map_or(p, |(_, target)| *target)
        });
        let is_done = self.apply_edit_selecting_with_policy(label, commands, selection, policy);
        if is_done {
            self.notices.post(
                Severity::Note,
                Message::new(report::transform::POINTS_MERGED_ON_LANDING).with_text(
                    "points",
                    Message::new(report::count::POINTS).with("n", merge.pairs.len()),
                ),
            );
        }
        is_done
    }

    /// Moves the selected points by `delta` (metres) as one undoable step, relations treated
    /// by `policy`; a pivot the user placed moves along. Points projected onto geometry stay.
    /// Points placed by `placement` on purpose are anchored (see [`Placement`]).
    pub(super) fn move_selection_by(
        &mut self,
        delta: DVec3,
        placement: Placement,
        policy: ConflictPolicy,
    ) {
        if self.has_step_tree {
            let map = PointMap::Translate(delta);
            return self.take_map(map, None, TransformConstraint::Free, placement);
        }
        let (points, n_held) = self.transformable_points();
        let Some(document) = &self.document else {
            return;
        };
        let mut commands =
            if placement == Placement::Snapped && self.selection.control_points().is_empty() {
                let tolerance = mesh_model::same_position_tolerance(&document.model);
                commands_to_move_onto_points(&document.model, &points, delta, tolerance)
            } else {
                commands_to_transform_selection(
                    &document.model,
                    &points,
                    self.selection.control_points(),
                    &PointMap::Translate(delta),
                )
            };
        commands.extend(command_to_transform_references(
            &document.model,
            self.selection.references(),
            &PointMap::Translate(delta),
        ));
        if commands.is_empty() {
            self.note_held_points(n_held);
            return;
        }
        self.anchor_if_placed(&mut commands, &points, placement);
        if self.apply_edit_merging(
            Message::new(status::step::MOVE_POINTS),
            commands,
            &points,
            policy,
        ) {
            self.carry_pivot(delta);
        }
        self.note_held_points(n_held);
    }

    /// Moves a pivot the user placed along with the picks, which moved by `delta`.
    pub(super) fn carry_pivot(&mut self, delta: DVec3) {
        if let Some((pivot, selection)) = &mut self.transform.pivot_override {
            *pivot += delta;
            *selection = self.selection.clone();
        }
    }

    /// Rotates or scales the selected points by `map` as one undoable step ("Rotate
    /// points", "Scale points"), relations treated by `policy`; points projected onto
    /// geometry stay. Points placed by `placement` on purpose are anchored.
    pub(super) fn transform_selection(
        &mut self,
        map: PointMap,
        placement: Placement,
        policy: ConflictPolicy,
    ) {
        if self.has_step_tree {
            return self.take_map(map, None, TransformConstraint::Free, placement);
        }
        let (points, n_held) = self.transformable_points();
        let Some(document) = &self.document else {
            return;
        };
        let mut commands = commands_to_transform_selection(
            &document.model,
            &points,
            self.selection.control_points(),
            &map,
        );
        commands.extend(command_to_transform_references(
            &document.model,
            self.selection.references(),
            &map,
        ));
        let label = Message::new(match map {
            PointMap::Translate(_) => status::step::MOVE_POINTS,
            PointMap::Rotate { .. } => status::step::ROTATE_POINTS,
            PointMap::Scale { .. } | PointMap::ScaleAlong { .. } => status::step::SCALE_POINTS,
        });
        if !commands.is_empty() {
            self.anchor_if_placed(&mut commands, &points, placement);
            self.apply_edit_merging(label, commands, &points, policy);
        }
        self.note_held_points(n_held);
    }

    /// Applies a transform tool's action; true if it was one. Outside a transform tool the
    /// in-tool keys (locks, pivot, dialog) do nothing.
    pub(super) fn handle_transform_action(
        &mut self,
        action: InputAction,
        ctx: &egui::Context,
    ) -> bool {
        match action {
            InputAction::ToggleMoveTool => self.toggle_transform_tool(MouseTool::Move),
            InputAction::ToggleRotateTool => self.toggle_transform_tool(MouseTool::Rotate),
            InputAction::ToggleScaleTool => self.toggle_transform_tool(MouseTool::Scale),
            InputAction::ToggleLassoTool => {
                self.notices.post(
                    Severity::Note,
                    Message::new(report::transform::LASSO_NOT_BUILT),
                );
            }
            InputAction::LockAxis(axis) | InputAction::LockPlane(axis) => {
                if self.is_transform_tool_active() {
                    let pressed = if matches!(action, InputAction::LockAxis(_)) {
                        TransformConstraint::Axis(axis)
                    } else {
                        TransformConstraint::Plane(axis)
                    };
                    self.transform.constraint = self.transform.constraint.toggled(pressed);
                }
            }
            InputAction::TogglePivotEditing => {
                if self.is_transform_tool_active() {
                    self.transform.is_pivot_editing = !self.transform.is_pivot_editing;
                }
            }
            InputAction::ToggleLocalFrame => {
                if self.is_transform_tool_active() {
                    self.toggle_local_frame();
                }
            }
            InputAction::FocusToolDialog => {
                if self.is_transform_tool_active() {
                    let is_on_mode = ctx
                        .memory(|m| m.focused())
                        .is_some_and(|id| self.transform.dialog.is_mode(id));
                    self.transform.dialog.focus_request = Some(if is_on_mode {
                        DialogFocus::Nothing
                    } else {
                        DialogFocus::Field(0)
                    });
                }
            }
            InputAction::LeaveTool if self.transform.drag.is_some() => self.cancel_transform_drag(),
            InputAction::LeaveTool
                if self.transform.dialog.had_focus || self.is_dialog_focused(ctx) =>
            {
                self.transform.dialog.had_focus = false;
                self.transform.dialog.focus_request = Some(DialogFocus::Nothing);
            }
            InputAction::LeaveTool if self.is_transform_tool_active() => {
                self.leave_transform_tools();
            }
            _ => return false,
        }
        true
    }

    /// The tool path for the status bar: `Move`, `Rotate`, `Scale` or `Move pivot`, with
    /// the lock in brackets.
    pub(super) fn transform_tool_text(&self) -> String {
        let name = self.transform_title();
        match self.effective_constraint().label() {
            Some(lock) => Message::new(status::bar::TOOL_WITH_LOCK)
                .with("tool", name)
                .with("lock", lock)
                .resolve(),
            None => name.to_string(),
        }
    }

    /// Draws the pivot, the lock and the gizmo over `pane` (drawn in `rect` by `camera`)
    /// while a transform tool is active: a ring at the pivot in `ink` (filled while editing
    /// it), a line along a locked axis, the two in-plane axes of a locked plane, the grid of
    /// a move, the turn of a rotate drag, and the gizmo with the handle under the cursor (or
    /// grabbed) drawn wider.
    pub(super) fn draw_transform_marks(
        &self,
        pane: PaneId,
        painter: &egui::Painter,
        camera: &CameraState,
        rect: egui::Rect,
        ink: egui::Color32,
    ) {
        if !self.is_transform_tool_active() {
            return;
        }
        let Some(pivot) = self.transform_pivot() else {
            return;
        };
        let constraint = self.effective_constraint();
        let centre = rect_centre(rect);
        let reach = self
            .scene
            .bounds()
            .map_or(1.0, |(min, max)| (max - min).length().max(1e-6))
            * 20.0;
        let basis = camera.compute_basis();
        let near = camera.near_plane();
        let axes = self.transform_axes();
        let draw_axis = |axis: Axis, alpha: f32| {
            let along = axes.col(axis.index());
            let a = camera.world_to_view_in(&basis, pivot - along * reach);
            let b = camera.world_to_view_in(&basis, pivot + along * reach);
            let Some((a, b)) = clip_segment_at_near_plane(a, b, near) else {
                return;
            };
            let to_screen = |view: DVec3| {
                camera
                    .project_view_to_screen(view, centre, DEFAULT_FOCAL_LENGTH_PX)
                    .map(|s| egui::pos2(s.x as f32, s.y as f32))
            };
            if let (Some(a), Some(b)) = (to_screen(a), to_screen(b)) {
                painter.line_segment(
                    [a, b],
                    egui::Stroke::new(LOCK_LINE_WIDTH_PX, axis_colour(axis).gamma_multiply(alpha)),
                );
            }
        };
        let to_screen = |world: DVec3| {
            let view = camera.world_to_view_in(&basis, world);
            if view.z < near {
                return None;
            }
            camera
                .project_view_to_screen(view, centre, DEFAULT_FOCAL_LENGTH_PX)
                .map(|s| egui::pos2(s.x as f32, s.y as f32))
        };
        let segment = |a: DVec3, b: DVec3, stroke: egui::Stroke| {
            let (a, b) = (
                camera.world_to_view_in(&basis, a),
                camera.world_to_view_in(&basis, b),
            );
            let Some((a, b)) = clip_segment_at_near_plane(a, b, near) else {
                return;
            };
            let project = |view: DVec3| {
                camera
                    .project_view_to_screen(view, centre, DEFAULT_FOCAL_LENGTH_PX)
                    .map(|s| egui::pos2(s.x as f32, s.y as f32))
            };
            if let (Some(a), Some(b)) = (project(a), project(b)) {
                painter.line_segment([a, b], stroke);
            }
        };
        let factor = self.metres_per_unit();
        let step = self.grid_step_at(camera, pivot);
        let coarse_step = coarser_step(step / factor) * factor;
        let shows_grid = self.transform.dialog.snaps_to_grid;
        let fade = |i: i32| 1.0 - i.abs() as f32 / (GRID_HALF_COUNT + 1) as f32;
        match constraint {
            TransformConstraint::Free => {}
            TransformConstraint::Axis(axis) => {
                draw_axis(axis, 1.0);
                let a = axis.index();
                let along = |value: f64| {
                    let mut p = pivot;
                    p[a] = value;
                    p
                };
                let base = round_to_step(pivot[a], step);
                let direction = match (to_screen(along(base)), to_screen(along(base + step))) {
                    (Some(p), Some(q)) => (q - p).normalized(),
                    _ => egui::Vec2::ZERO,
                };
                let across = egui::vec2(-direction.y, direction.x);
                for i in (-GRID_HALF_COUNT..=GRID_HALF_COUNT).filter(|_| shows_grid) {
                    let value = base + i as f64 * step;
                    let Some(at) = to_screen(along(value)) else {
                        continue;
                    };
                    let is_strong = is_multiple_of(value, coarse_step);
                    let length = if is_strong { 8.0 } else { 4.5 };
                    painter.line_segment(
                        [at - across * length, at + across * length],
                        egui::Stroke::new(1.6, axis_colour(axis).gamma_multiply(fade(i))),
                    );
                }
            }
            TransformConstraint::Plane(normal) => {
                let in_plane: Vec<Axis> = Axis::ALL.into_iter().filter(|a| *a != normal).collect();
                for axis in &in_plane {
                    draw_axis(*axis, 0.5);
                }
                for (along, across) in [(in_plane[0], in_plane[1]), (in_plane[1], in_plane[0])] {
                    if !shows_grid {
                        break;
                    }
                    let (u, v) = (along.index(), across.index());
                    let base_u = round_to_step(pivot[u], step);
                    let base_v = round_to_step(pivot[v], step);
                    let reach = GRID_HALF_COUNT as f64 * step;
                    for i in -GRID_HALF_COUNT..=GRID_HALF_COUNT {
                        let value = base_u + i as f64 * step;
                        let alpha = if is_multiple_of(value, coarse_step) {
                            0.45
                        } else {
                            0.2
                        };
                        let (mut a, mut b) = (pivot, pivot);
                        a[u] = value;
                        b[u] = value;
                        a[v] = base_v - reach;
                        b[v] = base_v + reach;
                        segment(
                            a,
                            b,
                            egui::Stroke::new(1.0, ink.gamma_multiply(alpha * fade(i))),
                        );
                    }
                }
            }
        }
        if let Some(snap) = self.transform.drag.as_ref().and_then(|d| d.snap) {
            let stroke = egui::Stroke::new(1.5, SELECTION_COLOUR);
            match snap {
                SnapMark::Point(target) => {
                    if let Some(at) = to_screen(target) {
                        painter.rect_stroke(
                            egui::Rect::from_center_size(at, egui::vec2(11.0, 11.0)),
                            0.0,
                            stroke,
                            egui::StrokeKind::Middle,
                        );
                    }
                }
                SnapMark::Grid(mark) => {
                    if let Some(at) = to_screen(mark) {
                        let r = 5.0;
                        painter
                            .line_segment([at - egui::vec2(r, r), at + egui::vec2(r, r)], stroke);
                        painter
                            .line_segment([at - egui::vec2(r, -r), at + egui::vec2(r, -r)], stroke);
                    }
                }
                SnapMark::Surface(target, kind) => {
                    if let Some(at) = to_screen(target) {
                        // A diamond on a vertex, a triangle on an edge, a circle on a face.
                        let r = 6.5;
                        let outline = match kind {
                            SnapKind::Vertex => vec![
                                at - egui::vec2(r, 0.0),
                                at - egui::vec2(0.0, r),
                                at + egui::vec2(r, 0.0),
                                at + egui::vec2(0.0, r),
                            ],
                            SnapKind::Edge => vec![
                                at - egui::vec2(0.0, r),
                                at + egui::vec2(r, r * 0.8),
                                at + egui::vec2(-r, r * 0.8),
                            ],
                            SnapKind::Face => Vec::new(),
                        };
                        if outline.is_empty() {
                            painter.circle_stroke(at, r, stroke);
                        } else {
                            painter.add(egui::Shape::closed_line(outline, stroke));
                        }
                        painter.text(
                            at + egui::vec2(r + 4.0, 0.0),
                            egui::Align2::LEFT_CENTER,
                            kind.label(),
                            egui::FontId::proportional(11.0),
                            SELECTION_COLOUR,
                        );
                    }
                }
            }
        }
        let Some(at) = camera.project_world_to_screen(pivot, centre, DEFAULT_FOCAL_LENGTH_PX)
        else {
            return;
        };
        let at = egui::pos2(at.x as f32, at.y as f32);
        if let Some(drag) = self.transform.drag.as_ref().filter(|d| d.pane == pane)
            && let (PointMap::Rotate { .. }, Some(last)) = (drag.map, drag.last_screen_angle)
        {
            let start = last - drag.turn;
            let radius = TRANSFORM_GIZMO_RADIUS_PX * self.gizmo_scale() * 0.55;
            let n = ((drag.turn.abs() / 0.05).ceil() as usize).clamp(2, 400);
            let mut wedge = vec![at];
            wedge.extend((0..=n).map(|i| {
                let t = start + drag.turn * i as f64 / n as f64;
                at + egui::vec2(t.cos() as f32, t.sin() as f32) * radius
            }));
            wedge.push(at);
            painter.add(egui::Shape::line(
                wedge,
                egui::Stroke::new(1.2, ink.gamma_multiply(0.6)),
            ));
        }
        if self.transform.is_pivot_editing {
            painter.circle_filled(at, PIVOT_MARK_RADIUS_PX, SELECTION_COLOUR);
        }
        painter.circle_stroke(at, PIVOT_MARK_RADIUS_PX, egui::Stroke::new(1.5, ink));
        let arm = PIVOT_MARK_RADIUS_PX * 1.8;
        for (from, to) in [
            (at - egui::vec2(arm, 0.0), at + egui::vec2(arm, 0.0)),
            (at - egui::vec2(0.0, arm), at + egui::vec2(0.0, arm)),
        ] {
            painter.line_segment([from, to], egui::Stroke::new(1.0, ink));
        }
        if let Some(gizmo) = self.transform_gizmo(pane, rect) {
            let active = match &self.transform.drag {
                Some(drag) => drag.handle,
                None => self
                    .pointer_in_pane
                    .filter(|(over, _)| *over == pane)
                    .and_then(|(_, pointer)| gizmo.handle_at(pointer)),
            };
            gizmo.draw(painter, ink, active, constraint);
        }
    }
}
