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

mod drag;
mod marks;

use std::collections::BTreeSet;

use glam::{DVec2, DVec3};
use mesh_model::VertexId;

use super::ViewportApp;
use super::live_preview::LivePreview;
use super::tool_dialog::{DialogFocus, ToolDialog};
use crate::editing::snap::grid_step;
use crate::editing::{PointMap, TransformConstraint, selection_pivot};
use crate::input::shortcuts::InputAction;
use crate::selection::{MouseTool, Selection};
use crate::viewport::camera::{CameraState, DEFAULT_FOCAL_LENGTH_PX};
use crate::viewport::gizmos::transform::{GizmoHandle, GizmoKind, TransformGizmo};
use crate::viewport::panes::PaneId;
use crate::viewport::screen_position;
use ::geometry::SnapKind;
use diagnostics::Severity;
use text_src::{Message, labels, report, status};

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
            self.pick.mouse_tool,
            MouseTool::Move | MouseTool::Rotate | MouseTool::Scale
        )
    }

    /// What a drag or the dialog does now: move while the pivot is being edited, else the
    /// active tool's transform.
    pub(super) fn transform_operation(&self) -> GizmoKind {
        match self.pick.mouse_tool {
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
        match self.pick.mouse_tool {
            _ if self.transform.is_pivot_editing => text_src::label(labels::transform::MOVE_PIVOT),
            MouseTool::Rotate => text_src::label(labels::tools::ROTATE),
            MouseTool::Scale => text_src::label(labels::tools::SCALE),
            _ => text_src::label(labels::tools::MOVE),
        }
    }

    /// `M`, `R` or `S`: switches to `tool` (from another transform tool the lock and the
    /// pivot stay), or leaves the transform tools if it is already active.
    fn toggle_transform_tool(&mut self, tool: MouseTool) {
        if self.pick.mouse_tool == tool {
            self.leave_transform_tools();
            return;
        }
        self.cancel_transform_drag();
        if !self.is_transform_tool_active() {
            self.pick.box_drag = None;
        }
        self.pick.mouse_tool = tool;
    }

    /// Leaves the transform tools: back to the select tool, a running drag taken back, the
    /// lock and the user's pivot forgotten.
    pub(super) fn leave_transform_tools(&mut self) {
        self.cancel_transform_drag();
        self.close_transform_step();
        self.transform.reset();
        self.pick.mouse_tool = MouseTool::Select;
    }

    /// Drops a pivot the user placed once the selection it belongs to has changed: the pivot
    /// is then the new selection's midpoint again. Called once per frame.
    pub(super) fn maintain_pivot(&mut self) {
        if self
            .transform
            .pivot_override
            .as_ref()
            .is_some_and(|(_, selection)| *selection != self.pick.selection)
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
            && *selection == self.pick.selection
        {
            return Some(*pivot);
        }
        let model = &self.document.as_ref()?.model;
        // The selected points and control points, each counting once.
        let control: Vec<DVec3> = self
            .pick
            .selection
            .control_points()
            .iter()
            .filter_map(|p| crate::editing::edge_shapes::control_point_position(model, p))
            .chain(
                model
                    .settings()
                    .references
                    .iter()
                    .filter(|r| self.pick.selection.references().contains(&r.name))
                    .map(|r| r.origin()),
            )
            .collect();
        if control.is_empty() {
            return selection_pivot(model, self.pick.selection.points());
        }
        let points: Vec<DVec3> = self
            .pick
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
            self.pick.selection.points().iter().partition(|id| {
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
        let camera = self.view.panes.camera(pane);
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

    /// A note that `n_held` selected points stayed on the geometry they are projected onto.
    pub(super) fn note_held_points(&mut self, n_held: usize) {
        if n_held > 0 {
            self.messages.notices.post(
                Severity::Note,
                Message::new(report::transform::POINTS_STAYED_ON_GEOMETRY).with_text(
                    "points",
                    Message::new(report::count::POINTS).with("n", n_held),
                ),
            );
        }
    }

    /// Moves a pivot the user placed along with the picks, which moved by `delta`.
    pub(super) fn carry_pivot(&mut self, delta: DVec3) {
        if let Some((pivot, selection)) = &mut self.transform.pivot_override {
            *pivot += delta;
            *selection = self.pick.selection.clone();
        }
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
                self.messages.notices.post(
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
}
