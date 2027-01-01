//! Dragging with the transform tools: what is grabbed, where it goes, and the preview.

use super::{
    Placement, ROTATE_DEAD_ZONE_PX, ROTATE_SNAP_DEG, SCALE_REFERENCE_MIN_PX, SCALE_SNAP_STEP,
    SNAP_RADIUS_PX, SnapMark, TransformDrag, snapped,
};
use crate::app::ViewportApp;
use crate::app::live_preview::LivePreview;
use crate::editing::edge_shapes::commands_to_transform_selection;
use crate::editing::references::command_to_transform_references;
use crate::editing::snap::round_to_step;
use crate::editing::{
    Axis, PointMap, TransformConstraint, angle_step, drag_point_in, rotation_axis_in,
    scale_factors, turn_to_angle,
};
use crate::selection::MouseTool;
use crate::viewport::camera::DEFAULT_FOCAL_LENGTH_PX;
use crate::viewport::geometry::sight_ray;
use crate::viewport::gizmos::transform::{GizmoHandle, GizmoKind};
use crate::viewport::panes::PaneId;
use crate::viewport::scene::DisplayMode;
use crate::viewport::{rect_centre, screen_position};
use diagnostics::Severity;
use glam::{DVec2, DVec3};
use text_src::{Message, StatusId, report, status};

impl ViewportApp {
    /// The pivot on screen in `pane` (drawn in `rect`).
    pub(super) fn pivot_on_screen(
        &self,
        pane: PaneId,
        rect: egui::Rect,
        pivot: DVec3,
    ) -> Option<egui::Pos2> {
        screen_position(self.view.panes.camera(pane), rect, pivot)
    }

    /// Where the cursor at `screen` in `pane` (drawn in `rect`) lands under `constraint`,
    /// for a move about `pivot`.
    pub(super) fn drag_target(
        &self,
        pane: PaneId,
        rect: egui::Rect,
        screen: egui::Pos2,
        pivot: DVec3,
        constraint: TransformConstraint,
    ) -> Option<DVec3> {
        let camera = self.view.panes.camera(pane);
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
    pub(in crate::app) fn handle_transform_drag(
        &mut self,
        pane: PaneId,
        response: &egui::Response,
    ) {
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
                (None, _) => self.messages.notices.post(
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
    pub(super) fn dragged_move(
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
    pub(super) fn dragged_rotation(
        &mut self,
        pane: PaneId,
        rect: egui::Rect,
        pointer: egui::Pos2,
        is_snapping: bool,
    ) -> Option<PointMap> {
        let pivot = self.transform.drag.as_ref()?.pivot_at_start;
        let centre = self.pivot_on_screen(pane, rect, pivot)?;
        let forward = self.view.panes.camera(pane).compute_basis().forward;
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
    pub(super) fn dragged_scale(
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
    pub(super) fn show_transform_preview(&mut self, map: PointMap) {
        let is_pivot_editing = self.transform.is_pivot_editing;
        let (points, _) = self.transformable_points();
        let policy = self.relation_policy();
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
            self.pick.selection.control_points(),
            &map,
        );
        commands.extend(command_to_transform_references(
            &document.model,
            self.pick.selection.references(),
            &map,
        ));
        if drag.preview.show(&mut document.model, commands, policy) {
            drag.map = map;
        }
        let refusal = (!was_refused)
            .then(|| drag.preview.refusal.clone())
            .flatten();
        if let Some(refusal) = refusal {
            let text = self.refusal_text(&self.transform_label(), &refusal);
            self.messages.notices.post(Severity::Warning, text);
        }
        if self.has_live_check() {
            self.refresh_scene_and_check();
        } else {
            self.refresh_scene();
        }
    }

    /// The undo label of the active transform tool: "Move points", "Rotate points", …
    pub(super) fn transform_label(&self) -> Message<StatusId> {
        Message::new(match self.pick.mouse_tool {
            _ if self.transform.is_pivot_editing => status::step::MOVE_PIVOT_POINTS,
            MouseTool::Rotate => status::step::ROTATE_POINTS,
            MouseTool::Scale => status::step::SCALE_POINTS,
            _ => status::step::MOVE_POINTS,
        })
    }

    /// Takes a drag's shown transform back from the model; returns the drag.
    pub(super) fn take_back_transform_preview(&mut self) -> Option<TransformDrag> {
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
    pub(super) fn finish_transform_drag(&mut self) {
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
                    .set_pivot(drag.pivot_at_start + delta, &self.pick.selection);
            }
            map => self.under_policy(policy, |app| {
                app.take_map(map, drag.snap, drag.constraint, placement);
            }),
        }
        if let Some(refusal) = &drag.preview.refusal {
            let message = Message::new(report::relations::STOPPED_WHERE_ALLOWED).with_text(
                "refusal",
                self.refusal_text(&self.transform_label(), refusal),
            );
            self.messages.notices.post(Severity::Warning, message);
        }
    }

    /// A drag's move from `pivot` with `Ctrl` held: onto the visible point nearest the
    /// cursor (its coordinate along a locked axis, its place in a locked plane), else onto
    /// the geometry surface under the cursor (a vertex, else an edge, else its face; taken
    /// the same way under a lock), else to the grid of a locked axis or plane, else as
    /// dragged. The move and what it snapped to.
    pub(in crate::app) fn snapped_delta(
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
        let include_hidden = self.view.options.mode == DisplayMode::XRay;
        if dialog.snaps_to_points {
            let moves_points = !self.transform.is_pivot_editing;
            let target = self.scene.nearest_point(
                pane.index(),
                pointer,
                SNAP_RADIUS_PX,
                include_hidden,
                |id| moves_points && self.pick.selection.contains(id),
            );
            if let Some((_, target)) = target {
                return (under_lock(target) - pivot, Some(SnapMark::Point(target)));
            }
        }
        if dialog.snaps_to_geometry && self.view.options.show_geometry {
            let ray = sight_ray(self.view.panes.camera(pane), rect, pointer, SNAP_RADIUS_PX);
            if let Some(snap) = self.geometry.layer.snap(&ray, include_hidden) {
                return (
                    under_lock(snap.point) - pivot,
                    Some(SnapMark::Surface(snap.point, snap.kind)),
                );
            }
        }
        if dialog.snaps_to_grid && constraint != TransformConstraint::Free {
            let step = self.grid_step_at(self.view.panes.camera(pane), pivot);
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
    pub(in crate::app) fn cancel_transform_drag(&mut self) {
        self.take_back_transform_preview();
    }
}
