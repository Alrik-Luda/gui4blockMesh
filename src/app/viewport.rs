//! The viewport side of the app: its panes with navigation (by the navigation preset; by
//! default right drag orbits, middle drag pans, the wheel zooms), the selection tools on the
//! left button, the gizmos' events, the
//! orbit pivot, and the camera and selection texts of the status bar.

mod panes;

use glam::DVec2;
use mesh_model::VertexId;

use super::ViewportApp;
use crate::input::navigation::{HeldModifiers, NavigationGesture, NavigationPreset};
use crate::selection::{BoxMode, ElementKind, MouseTool, SelectionFilter};
use crate::viewport::camera::{CameraState, DEFAULT_FOCAL_LENGTH_PX, OrbitMode, Projection};
use crate::viewport::gizmos::GizmoEvent;
use crate::viewport::panes::PaneId;
use crate::viewport::rect_centre;
use crate::viewport::scene::{DisplayMode, Highlight, Hovered};
use text_src::{Message, labels, report, status};

/// Radians of orbit per pixel of mouse movement.
const ORBIT_RADIANS_PER_PX: f64 = 0.005;

/// Scroll units a zoom drag counts per pixel it moves.
const ZOOM_SCROLL_PER_DRAG_PX: f64 = 2.0;

/// Relative distance change per scroll unit (points).
const DOLLY_FACTOR_PER_SCROLL_UNIT: f64 = 0.002;

/// Flight along the view per scroll unit of `Shift` + wheel, as a share of the zoom distance.
const FLY_DISTANCE_PER_SCROLL_UNIT: f64 = 0.004;

/// Speed factor for fine movement while `Shift` is held (fly, pan and wheel zoom).
const FINE_MOVEMENT_FACTOR: f64 = 0.1;

impl ViewportApp {
    /// The active pane and the camera it ends on: what a key's camera change starts from.
    pub(super) fn active_end_camera(&self) -> (PaneId, CameraState) {
        let pane = self.view.panes.active();
        (pane, self.view.panes.end_camera(pane))
    }

    /// Moves the camera of `pane` to `to`, animated unless the user switched animations off.
    pub(super) fn move_camera(&mut self, pane: PaneId, to: CameraState) {
        let is_animated = self.settings.session.settings().viewport.has_transitions;
        self.view.panes.move_camera(pane, to, is_animated);
    }

    /// True if the orbit gesture pans instead of rotating in `pane`: the rotation lock; a side
    /// pane in the quad view, which never rotates; or a side pane shown alone while side views
    /// are kept fixed. (Otherwise rotating a side pane shown alone hands over to the 3D pane.)
    fn is_orbit_locked_in(&self, pane: PaneId) -> bool {
        self.view.is_rotation_locked
            || (pane != PaneId::Main
                && (self.view.panes.is_quad()
                    || self
                        .settings
                        .session
                        .settings()
                        .viewport
                        .is_orthographic_orbit_locked))
    }

    /// Does what the user did with the view cube or the view ball of `pane`.
    fn apply_gizmo_event(&mut self, pane: PaneId, event: GizmoEvent) {
        match event {
            GizmoEvent::LookFrom(direction) => {
                let is_off_axis = direction.abs().element_sum() > 1.5;
                let pane = if is_off_axis && !self.is_orbit_locked_in(pane) {
                    self.view.panes.hand_over_to_main(pane)
                } else {
                    pane
                };
                let mut to = self.view.panes.end_camera(pane);
                to.set_view_from(direction);
                self.move_camera(pane, to);
            }
            GizmoEvent::Roll(direction) => {
                let mut to = self.view.panes.end_camera(pane);
                to.roll_quarter(direction);
                self.move_camera(pane, to);
            }
            GizmoEvent::Orbit(delta) if !self.is_orbit_locked_in(pane) => {
                let pane = self.view.panes.hand_over_to_main(pane);
                self.view
                    .panes
                    .camera_mut(pane)
                    .orbit(delta, ORBIT_RADIANS_PER_PX);
            }
            GizmoEvent::Orbit(_) => {}
        }
    }

    /// The navigation preset in force.
    pub(super) fn navigation_preset(&self) -> NavigationPreset {
        NavigationPreset::from_setting(self.settings.session.settings().viewport.navigation)
    }

    /// The navigating button dragged in `pane` this frame and its gesture, if any. The left
    /// button navigates only in a preset that uses it, and only with the select tool.
    fn navigation_drag(
        &self,
        response: &egui::Response,
        held: HeldModifiers,
    ) -> Option<(egui::PointerButton, NavigationGesture)> {
        let preset = self.navigation_preset();
        [
            egui::PointerButton::Secondary,
            egui::PointerButton::Middle,
            egui::PointerButton::Primary,
        ]
        .into_iter()
        .filter(|button| {
            *button != egui::PointerButton::Primary
                || (preset.uses_primary_button() && self.pick.mouse_tool == MouseTool::Select)
        })
        .find(|button| response.dragged_by(*button))
        .and_then(|button| Some((button, preset.gesture(button, held)?)))
    }

    /// Applies mouse navigation in `pane` according to the navigation preset
    /// (gui4blockMesh, Blender-like, ParaView-like; see [`NavigationPreset`]).
    ///
    /// Orbiting pans instead while rotation is locked, in a side pane of the quad view, and
    /// in a side pane shown alone while side views are kept fixed; otherwise a side pane
    /// shown alone hands over to the 3D pane as the orbit starts. An orbit that starts over
    /// the model turns around the model point under the cursor, otherwise around the target.
    /// A zoom drag zooms toward the target, up to zoom in; a roll drag turns the view about
    /// its viewing direction. The wheel zooms toward the model point under the cursor, or
    /// toward the cursor's spot at the target's depth over empty space. With the preset's
    /// fine modifier (`Shift` in gui4blockMesh) orbiting and panning are fine and the wheel
    /// flies along the view (a fine zoom in orthographic, where flying changes nothing); zoom
    /// needs no fine version, since it refines itself as one zooms in. Any of these ends a
    /// camera move under way in the pane.
    fn handle_navigation(&mut self, mut pane: PaneId, response: &egui::Response, scroll: f32) {
        let (modifiers, press_origin, hover) = response
            .ctx
            .input(|i| (i.modifiers, i.pointer.press_origin(), i.pointer.hover_pos()));
        let held = HeldModifiers::of(modifiers);
        let is_fine = self.navigation_preset().is_fine(held);
        let dragged = self.navigation_drag(response, held);
        let is_orbit_locked = self.is_orbit_locked_in(pane);
        let gesture = dragged.map(|(_, gesture)| match gesture {
            NavigationGesture::Orbit if is_orbit_locked => NavigationGesture::Pan,
            other => other,
        });
        if self.view.orbiting_pane == Some(pane) && gesture != Some(NavigationGesture::Orbit) {
            self.view.orbiting_pane = None;
            self.view.orbit_pivot = None;
        }
        let is_scrolled = response.hovered() && scroll != 0.0;
        if gesture.is_none() && !is_scrolled {
            return;
        }
        let speed = if is_fine { FINE_MOVEMENT_FACTOR } else { 1.0 };
        let drag = response.drag_delta();
        let delta = DVec2::new(drag.x as f64, drag.y as f64);
        match gesture {
            Some(NavigationGesture::Orbit) => {
                if self.view.orbiting_pane != Some(pane) {
                    self.view.orbit_pivot =
                        press_origin.and_then(|p| self.scene.model_point_at(pane.index(), p));
                    pane = self.view.panes.hand_over_to_main(pane);
                    self.view.orbiting_pane = Some(pane);
                }
                let pivot = self.view.orbit_pivot;
                let camera = self.view.panes.camera_mut(pane);
                let radians_per_px = ORBIT_RADIANS_PER_PX * speed;
                match pivot {
                    Some(pivot) => camera.orbit_about(pivot, delta, radians_per_px),
                    None => camera.orbit(delta, radians_per_px),
                }
            }
            Some(NavigationGesture::Pan) => {
                self.view
                    .panes
                    .camera_mut(pane)
                    .pan(delta * speed, DEFAULT_FOCAL_LENGTH_PX);
            }
            Some(NavigationGesture::Zoom) => {
                self.zoom_toward(
                    pane,
                    None,
                    response.rect,
                    -delta.y * ZOOM_SCROLL_PER_DRAG_PX,
                );
            }
            Some(NavigationGesture::Roll) => {
                self.view
                    .panes
                    .camera_mut(pane)
                    .roll(delta.x * ORBIT_RADIANS_PER_PX * speed);
            }
            None => {}
        }
        if is_scrolled {
            let scroll = scroll as f64;
            let camera = self.view.panes.camera_mut(pane);
            match (is_fine, camera.projection) {
                (true, Projection::Perspective) => {
                    camera.fly(scroll, FLY_DISTANCE_PER_SCROLL_UNIT);
                }
                (true, Projection::Orthographic) => {
                    self.zoom_toward(pane, hover, response.rect, scroll * FINE_MOVEMENT_FACTOR);
                }
                (false, _) => self.zoom_toward(pane, hover, response.rect, scroll),
            }
        }
    }

    /// The left button in `pane`, with the select tool: a click selects the element the
    /// cursor found (`hovered`), replacing the selection, or clears it over empty space;
    /// `Shift` + click toggles the element. With the box tool: a drag draws a box, and on
    /// release the elements of the current kind inside it are selected as the tool's mode
    /// says (`Shift` held turns replacing into toggling).
    fn handle_selection(
        &mut self,
        pane: PaneId,
        response: &egui::Response,
        hovered: Option<&Hovered>,
    ) {
        let is_shift_held = response.ctx.input(|i| i.modifiers.shift);
        // While a dialog waits for a picked axis, the click goes to it, whatever the tool.
        if self.is_picking_pattern_axis() {
            if response.clicked_by(egui::PointerButton::Primary) {
                self.pick_pattern_axis(hovered);
            }
            return;
        }
        match self.pick.mouse_tool {
            MouseTool::Move | MouseTool::Rotate | MouseTool::Scale => {
                let is_on_gizmo = response
                    .hover_pos()
                    .is_some_and(|at| self.gizmo_handle_at(pane, response.rect, at).is_some());
                if response.clicked_by(egui::PointerButton::Primary) && !is_on_gizmo {
                    self.click_select(hovered, is_shift_held);
                }
                self.handle_transform_drag(pane, response);
            }
            MouseTool::Select => {
                if response.clicked_by(egui::PointerButton::Primary) {
                    self.click_select(hovered, is_shift_held);
                }
            }
            MouseTool::Box(mode) => self.handle_box_drag(pane, response, mode, is_shift_held),
            MouseTool::Subdivide => self.handle_subdivide(pane, response, hovered),
        }
    }

    /// A click of the select tool (also in the move tool): picks the element under the
    /// cursor, `Shift` toggles it; a click on empty space selects nothing.
    fn click_select(&mut self, hovered: Option<&Hovered>, is_shift_held: bool) {
        if !is_shift_held {
            self.pick.highlight = Highlight::default();
        }
        match (hovered, is_shift_held) {
            (Some(element), false) => {
                self.pick
                    .selection
                    .replace(element.kind(), &element.points());
                if self.pick.filter == SelectionFilter::Auto {
                    self.pick.active_kind = element.kind();
                }
            }
            (Some(element), true) => {
                self.pick
                    .selection
                    .toggle(element.kind(), &element.points());
            }
            (None, is_shift_held) => {
                if !self.click_reference(is_shift_held) && !is_shift_held {
                    self.pick.selection.clear();
                }
            }
        }
    }

    /// The box tool's drag in `pane`: draws the box and applies it when let go.
    fn handle_box_drag(
        &mut self,
        pane: PaneId,
        response: &egui::Response,
        mode: BoxMode,
        is_shift_held: bool,
    ) {
        let pointer = response.interact_pointer_pos();
        if response.drag_started_by(egui::PointerButton::Primary)
            && let Some(start) = response.ctx.input(|i| i.pointer.press_origin())
        {
            self.pick.box_drag = Some((pane, start, pointer.unwrap_or(start)));
        }
        if let (Some((box_pane, _, end)), Some(pointer)) = (&mut self.pick.box_drag, pointer)
            && *box_pane == pane
            && response.dragged_by(egui::PointerButton::Primary)
        {
            *end = pointer;
        }
        if response.drag_stopped_by(egui::PointerButton::Primary)
            && let Some((box_pane, start, end)) = self.pick.box_drag.take()
            && box_pane == pane
        {
            let mode = if is_shift_held && mode == BoxMode::Replace {
                BoxMode::Toggle
            } else {
                mode
            };
            let kind = self.pick.filter.kind(self.pick.active_kind);
            let include_hidden = self.view.options.mode == DisplayMode::XRay;
            let area = egui::Rect::from_two_pos(start, end);
            let elements = self
                .scene
                .elements_in_rect(pane.index(), area, kind, include_hidden);
            // The handles shown before the box: their control points inside
            // it count with points and lines.
            // Points and lines in the box win: diamonds are taken only when the box holds
            // nothing else.
            let control_points =
                if elements.is_empty() && matches!(kind, ElementKind::Point | ElementKind::Line) {
                    let camera = *self.view.panes.camera(pane);
                    self.control_points_in(&camera, response.rect, area)
                } else {
                    Vec::new()
                };
            self.pick.selection.apply_box(mode, kind, &elements);
            for point in control_points {
                match mode {
                    BoxMode::Toggle => self.pick.selection.toggle_control_point(point),
                    BoxMode::Replace => self.pick.selection.add_control_point(point),
                }
            }
        }
    }

    /// Makes `elements` of `kind` the selection, picked (a report or legend click); in auto
    /// mode the active kind follows.
    pub(super) fn select_explicitly(&mut self, kind: ElementKind, elements: &[Vec<VertexId>]) {
        self.pick.selection.replace_all(kind, elements);
        if self.pick.filter == SelectionFilter::Auto {
            self.pick.active_kind = kind;
        }
    }

    /// The tool path, filter and selection for the status bar, for example
    /// `Tool: Select: Box (toggle): Faces; selected 2 faces, 6 points`. With the click tool,
    /// `Shift` held shows `Click (toggle)`.
    pub(super) fn selection_status_text(&self, is_shift_held: bool) -> String {
        let tool = match self.pick.mouse_tool {
            MouseTool::Select if is_shift_held => Message::new(status::bar::TOOL_TOGGLE)
                .with(
                    "tool",
                    family_tool(labels::tools::SELECT, labels::tools::CLICK),
                )
                .resolve(),
            MouseTool::Select => family_tool(labels::tools::SELECT, labels::tools::CLICK),
            MouseTool::Box(mode) => Message::new(labels::tools::FAMILY_TOOL)
                .with("family", text_src::label(labels::tools::SELECT))
                .with("tool", mode.label())
                .resolve(),
            MouseTool::Move | MouseTool::Rotate | MouseTool::Scale => self.transform_tool_text(),
            MouseTool::Subdivide => Message::new(status::bar::TOOL_SUBDIVIDE)
                .with(
                    "tool",
                    family_tool(labels::tools::SHAPE, labels::tools::SUBDIVIDE),
                )
                .resolve(),
        };
        let kind = self.pick.filter.kind(self.pick.active_kind);
        let filter = match self.pick.filter {
            SelectionFilter::Auto => Message::new(status::bar::FILTER_AUTO)
                .with("kinds", kind.plural())
                .resolve(),
            SelectionFilter::Only(kind) => capitalised(kind.plural()),
        };
        let count = |count_id, n: usize| Message::new(count_id).with("n", n);
        let n_points = self.pick.selection.points().len();
        let selected = if n_points == 0 {
            Message::new(status::bar::SELECTED_NONE).resolve()
        } else if kind == ElementKind::Point {
            count(report::count::POINTS, n_points).resolve()
        } else {
            let (n_picked, n_implied) = self.scene.count_selected(kind, &self.pick.selection);
            let picked_id = match kind {
                ElementKind::Point => report::count::POINTS,
                ElementKind::Line => report::count::LINES,
                ElementKind::Face => report::count::FACES,
                ElementKind::Block => report::count::BLOCKS,
            };
            let message = if n_implied > 0 {
                Message::new(status::bar::SELECTED_IMPLIED).with("n_implied", n_implied)
            } else {
                Message::new(status::bar::SELECTED)
            };
            message
                .with_text("picked", count(picked_id, n_picked))
                .with_text("points", count(report::count::POINTS, n_points))
                .resolve()
        };
        let n_control = self.pick.selection.control_points().len();
        let selected = match (n_control, n_points) {
            (0, _) => selected,
            (n, 0) => count(report::count::CONTROL_POINTS, n).resolve(),
            (n, _) => Message::new(status::bar::SELECTED_WITH_CONTROL_POINTS)
                .with("selected", selected)
                .with_text("control_points", count(report::count::CONTROL_POINTS, n))
                .resolve(),
        };
        Message::new(status::bar::SELECTION_LINE)
            .with("tool", tool)
            .with("filter", filter)
            .with("selected", selected)
            .resolve()
    }

    /// Zooms `pane` by a wheel movement toward `pointer`: about the model point under it, or
    /// about its spot at the target's depth over empty space (the target without a pointer).
    pub(super) fn zoom_toward(
        &mut self,
        pane: PaneId,
        pointer: Option<egui::Pos2>,
        rect: egui::Rect,
        scroll: f64,
    ) {
        let factor = (1.0 - scroll * DOLLY_FACTOR_PER_SCROLL_UNIT).clamp(0.2, 5.0);
        let centre = rect_centre(rect);
        let camera = *self.view.panes.camera_mut(pane);
        let point = pointer
            .and_then(|p| self.scene.model_point_at(pane.index(), p))
            .or_else(|| {
                pointer.map(|p| {
                    camera.unproject(
                        DVec2::new(p.x as f64, p.y as f64),
                        centre,
                        DEFAULT_FOCAL_LENGTH_PX,
                        camera.distance,
                    )
                })
            })
            .unwrap_or(camera.world_target);
        self.view.panes.camera_mut(pane).zoom_about(point, factor);
    }

    /// The camera settings worth showing in the status bar: those that differ from the
    /// defaults (orthographic, a turntable, a rotation lock).
    pub(super) fn view_status_text(&self) -> Option<String> {
        let mut parts = Vec::new();
        let camera = self.view.panes.camera(self.view.panes.active());
        if self.view.panes.is_quad() {
            parts.push(
                Message::new(status::bar::QUAD_VIEW)
                    .with("pane", self.view.panes.label(self.view.panes.active()))
                    .resolve(),
            );
        } else if camera.projection == Projection::Orthographic {
            parts.push(Message::new(status::bar::ORTHOGRAPHIC).resolve());
        }
        // The up axis has a segment of its own.
        if let OrbitMode::Turntable(_) = camera.orbit_mode {
            parts.push(Message::new(status::bar::TURNTABLE).resolve());
        }
        if self.view.is_rotation_locked {
            parts.push(Message::new(status::bar::ROTATION_LOCKED).resolve());
        }
        (!parts.is_empty()).then(|| parts.join(", "))
    }
}

/// `word` with its first letter in upper case.
fn capitalised(word: &str) -> String {
    let mut letters = word.chars();
    letters.next().map_or_else(String::new, |first| {
        first.to_uppercase().chain(letters).collect()
    })
}

/// "Family: Tool", such as "Select: Click", from the tool names' one source.
fn family_tool(family: text_src::LabelId, tool: text_src::LabelId) -> String {
    Message::new(labels::tools::FAMILY_TOOL)
        .with("family", text_src::label(family))
        .with("tool", text_src::label(tool))
        .resolve()
}
