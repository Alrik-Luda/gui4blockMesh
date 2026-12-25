//! The viewport side of the app: its panes with navigation (by the navigation preset; by
//! default right drag orbits, middle drag pans, the wheel zooms), the selection tools on the
//! left button, the gizmos' events, the
//! orbit pivot, and the camera and selection texts of the status bar.

use crate::ui::help::HelpHover;
use crate::ui::status_bar::up_axis_menu;
use glam::{DVec2, DVec3};
use mesh_model::VertexId;

use super::ViewportApp;
use super::records::orientation_gizmo_of;
use crate::input::navigation::{HeldModifiers, NavigationGesture, NavigationPreset};
use crate::selection::{BoxMode, ElementKind, MouseTool, PickKinds, SelectionFilter};
use crate::ui::overlay::{OverlayEdge, OverlayLayout, OverlaySide};
use crate::viewport::camera::{CameraState, DEFAULT_FOCAL_LENGTH_PX, OrbitMode, Projection};
use crate::viewport::gizmos::axes::draw_axes_gizmo;
use crate::viewport::gizmos::ball::show_view_ball;
use crate::viewport::gizmos::cube::show_view_cube;
use crate::viewport::gizmos::{GizmoEvent, OrientationGizmo};
use crate::viewport::panes::{PaneId, PaneLayout};
use crate::viewport::scene::legend::show_legend;
use crate::viewport::scene::{DisplayMode, Highlight, Hovered, SELECTION_COLOUR, SceneView};
use crate::viewport::{rect_centre, screen_position};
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

/// Radius of the orbit pivot marker, in points.
const PIVOT_MARKER_RADIUS: f32 = 6.0;

impl ViewportApp {
    /// The active pane and the camera it ends on: what a key's camera change starts from.
    pub(super) fn active_end_camera(&self) -> (PaneId, CameraState) {
        let pane = self.panes.active();
        (pane, self.panes.end_camera(pane))
    }

    /// Moves the camera of `pane` to `to`, animated unless the user switched animations off.
    pub(super) fn move_camera(&mut self, pane: PaneId, to: CameraState) {
        let is_animated = self.session.settings().viewport.has_transitions;
        self.panes.move_camera(pane, to, is_animated);
    }

    /// True if the orbit gesture pans instead of rotating in `pane`: the rotation lock; a side
    /// pane in the quad view, which never rotates; or a side pane shown alone while side views
    /// are kept fixed. (Otherwise rotating a side pane shown alone hands over to the 3D pane.)
    fn is_orbit_locked_in(&self, pane: PaneId) -> bool {
        self.is_rotation_locked
            || (pane != PaneId::Main
                && (self.panes.is_quad()
                    || self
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
                    self.panes.hand_over_to_main(pane)
                } else {
                    pane
                };
                let mut to = self.panes.end_camera(pane);
                to.set_view_from(direction);
                self.move_camera(pane, to);
            }
            GizmoEvent::Roll(direction) => {
                let mut to = self.panes.end_camera(pane);
                to.roll_quarter(direction);
                self.move_camera(pane, to);
            }
            GizmoEvent::Orbit(delta) if !self.is_orbit_locked_in(pane) => {
                let pane = self.panes.hand_over_to_main(pane);
                self.panes
                    .camera_mut(pane)
                    .orbit(delta, ORBIT_RADIANS_PER_PX);
            }
            GizmoEvent::Orbit(_) => {}
        }
    }

    /// The navigation preset in force.
    pub(super) fn navigation_preset(&self) -> NavigationPreset {
        NavigationPreset::from_setting(self.session.settings().viewport.navigation)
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
                || (preset.uses_primary_button() && self.mouse_tool == MouseTool::Select)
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
        if self.orbiting_pane == Some(pane) && gesture != Some(NavigationGesture::Orbit) {
            self.orbiting_pane = None;
            self.orbit_pivot = None;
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
                if self.orbiting_pane != Some(pane) {
                    self.orbit_pivot =
                        press_origin.and_then(|p| self.scene.model_point_at(pane.index(), p));
                    pane = self.panes.hand_over_to_main(pane);
                    self.orbiting_pane = Some(pane);
                }
                let pivot = self.orbit_pivot;
                let camera = self.panes.camera_mut(pane);
                let radians_per_px = ORBIT_RADIANS_PER_PX * speed;
                match pivot {
                    Some(pivot) => camera.orbit_about(pivot, delta, radians_per_px),
                    None => camera.orbit(delta, radians_per_px),
                }
            }
            Some(NavigationGesture::Pan) => {
                self.panes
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
                self.panes
                    .camera_mut(pane)
                    .roll(delta.x * ORBIT_RADIANS_PER_PX * speed);
            }
            None => {}
        }
        if is_scrolled {
            let scroll = scroll as f64;
            let camera = self.panes.camera_mut(pane);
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
        match self.mouse_tool {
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
            self.highlight = Highlight::default();
        }
        match (hovered, is_shift_held) {
            (Some(element), false) => {
                self.selection.replace(element.kind(), &element.points());
                if self.selection_filter == SelectionFilter::Auto {
                    self.active_kind = element.kind();
                }
            }
            (Some(element), true) => {
                self.selection.toggle(element.kind(), &element.points());
            }
            (None, is_shift_held) => {
                if !self.click_reference(is_shift_held) && !is_shift_held {
                    self.selection.clear();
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
            self.box_drag = Some((pane, start, pointer.unwrap_or(start)));
        }
        if let (Some((box_pane, _, end)), Some(pointer)) = (&mut self.box_drag, pointer)
            && *box_pane == pane
            && response.dragged_by(egui::PointerButton::Primary)
        {
            *end = pointer;
        }
        if response.drag_stopped_by(egui::PointerButton::Primary)
            && let Some((box_pane, start, end)) = self.box_drag.take()
            && box_pane == pane
        {
            let mode = if is_shift_held && mode == BoxMode::Replace {
                BoxMode::Toggle
            } else {
                mode
            };
            let kind = self.selection_filter.kind(self.active_kind);
            let include_hidden = self.view_options.mode == DisplayMode::XRay;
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
                    let camera = *self.panes.camera(pane);
                    self.control_points_in(&camera, response.rect, area)
                } else {
                    Vec::new()
                };
            self.selection.apply_box(mode, kind, &elements);
            for point in control_points {
                match mode {
                    BoxMode::Toggle => self.selection.toggle_control_point(point),
                    BoxMode::Replace => self.selection.add_control_point(point),
                }
            }
        }
    }

    /// Makes `elements` of `kind` the selection, picked (a report or legend click); in auto
    /// mode the active kind follows.
    pub(super) fn select_explicitly(&mut self, kind: ElementKind, elements: &[Vec<VertexId>]) {
        self.selection.replace_all(kind, elements);
        if self.selection_filter == SelectionFilter::Auto {
            self.active_kind = kind;
        }
    }

    /// The tool path, filter and selection for the status bar, for example
    /// `Tool: Select: Box (toggle): Faces; selected 2 faces, 6 points`. With the click tool,
    /// `Shift` held shows `Click (toggle)`.
    pub(super) fn selection_status_text(&self, is_shift_held: bool) -> String {
        let tool = match self.mouse_tool {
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
        let kind = self.selection_filter.kind(self.active_kind);
        let filter = match self.selection_filter {
            SelectionFilter::Auto => Message::new(status::bar::FILTER_AUTO)
                .with("kinds", kind.plural())
                .resolve(),
            SelectionFilter::Only(kind) => capitalised(kind.plural()),
        };
        let count = |count_id, n: usize| Message::new(count_id).with("n", n);
        let n_points = self.selection.points().len();
        let selected = if n_points == 0 {
            Message::new(status::bar::SELECTED_NONE).resolve()
        } else if kind == ElementKind::Point {
            count(report::count::POINTS, n_points).resolve()
        } else {
            let (n_picked, n_implied) = self.scene.count_selected(kind, &self.selection);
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
        let n_control = self.selection.control_points().len();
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
        let camera = *self.panes.camera_mut(pane);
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
        self.panes.camera_mut(pane).zoom_about(point, factor);
    }

    /// The camera settings worth showing in the status bar: those that differ from the
    /// defaults (orthographic, a turntable, a rotation lock).
    pub(super) fn view_status_text(&self) -> Option<String> {
        let mut parts = Vec::new();
        let camera = self.panes.camera(self.panes.active());
        if self.panes.is_quad() {
            parts.push(
                Message::new(status::bar::QUAD_VIEW)
                    .with("pane", self.panes.label(self.panes.active()))
                    .resolve(),
            );
        } else if camera.projection == Projection::Orthographic {
            parts.push(Message::new(status::bar::ORTHOGRAPHIC).resolve());
        }
        // The up axis has a segment of its own.
        if let OrbitMode::Turntable(_) = camera.orbit_mode {
            parts.push(Message::new(status::bar::TURNTABLE).resolve());
        }
        if self.is_rotation_locked {
            parts.push(Message::new(status::bar::ROTATION_LOCKED).resolve());
        }
        (!parts.is_empty()).then(|| parts.join(", "))
    }

    /// Marks the point an orbit turns around while the left button orbits in `pane`.
    fn draw_orbit_pivot(&self, pane: PaneId, painter: &egui::Painter, rect: egui::Rect) {
        if self.orbiting_pane != Some(pane) {
            return;
        }
        let camera = self.panes.camera(pane);
        let pivot = self.orbit_pivot.unwrap_or(camera.world_target);
        let Some(at) = screen_position(camera, rect, pivot) else {
            return;
        };
        let accent = painter.ctx().global_style().visuals.selection.stroke.color;
        let stroke = egui::Stroke::new(1.5, accent);
        painter.circle_stroke(at, PIVOT_MARKER_RADIUS, stroke);
        painter.circle_filled(at, 2.0, accent);
        let arm = PIVOT_MARKER_RADIUS * 1.8;
        painter.line_segment(
            [
                at - egui::vec2(arm, 0.0),
                at - egui::vec2(PIVOT_MARKER_RADIUS, 0.0),
            ],
            stroke,
        );
        painter.line_segment(
            [
                at + egui::vec2(PIVOT_MARKER_RADIUS, 0.0),
                at + egui::vec2(arm, 0.0),
            ],
            stroke,
        );
        painter.line_segment(
            [
                at - egui::vec2(0.0, arm),
                at - egui::vec2(0.0, PIVOT_MARKER_RADIUS),
            ],
            stroke,
        );
        painter.line_segment(
            [
                at + egui::vec2(0.0, PIVOT_MARKER_RADIUS),
                at + egui::vec2(0.0, arm),
            ],
            stroke,
        );
    }

    /// The viewport: its panes (one, or four in the quad view), each with navigation, the
    /// model in the chosen display mode, and its controls (name, view cube, axes); the patch
    /// legend over the whole. Runs the camera moves under way. Returns its rectangle.
    pub(super) fn show_viewport(&mut self, ui: &mut egui::Ui) -> egui::Rect {
        let (rect, _) = ui.allocate_exact_size(ui.available_size(), egui::Sense::hover());
        self.viewport_rect = rect;
        let now = ui.input(|i| i.time);
        if self.panes.advance_moves(now) {
            ui.ctx().request_repaint();
        }
        let shown = self.panes.shown_panes(rect);
        for (pane, pane_rect) in &shown {
            let size = pane_rect.size();
            self.panes
                .set_size(*pane, DVec2::new(size.x as f64, size.y as f64));
        }
        if self.panes.is_quad() && self.panes.take_unfitted_sides() {
            for pane in [PaneId::Top, PaneId::Front, PaneId::Right] {
                let size = self.panes.size(pane);
                self.scene.fit_camera(self.panes.camera_mut(pane), size);
            }
        }
        if self.is_fit_pending {
            for (pane, _) in &shown {
                let size = self.panes.size(*pane);
                self.scene.fit_camera(self.panes.camera_mut(*pane), size);
            }
            let viewport_size = DVec2::new(rect.width() as f64, rect.height() as f64);
            if self.last_fit_size == Some(viewport_size) {
                self.is_fit_pending = false;
                self.last_fit_size = None;
            } else {
                self.last_fit_size = Some(viewport_size);
                ui.ctx().request_repaint();
            }
        }
        // egui turns the wheel sideways while `Shift` is held; both axes count.
        let (scroll, is_shift_held) = ui.input(|i| {
            let delta = i.smooth_scroll_delta;
            if i.modifiers.shift {
                (delta.x + delta.y, true)
            } else {
                (delta.y, false)
            }
        });
        let pointer = ui.input(|i| i.pointer.hover_pos());
        self.hovered_pane = pointer.and_then(|p| self.panes.pane_at(rect, p));
        if let Some(pane) = self.hovered_pane {
            self.panes.set_active(pane);
        }
        let preferences = self.session.settings().viewport.clone();
        let is_quad = self.panes.is_quad();
        // The region row the pointer rested on last frame lights up its blocks.
        let hovered_region = self.legend_hover.take();
        let region_highlight = hovered_region.as_ref().and_then(|region| {
            let model = &self.document.as_ref()?.model;
            Some(self.scene.highlight_of_region(model, region.as_deref()))
        });
        // While an undo or redo runs, the viewport is drawn but takes no input.
        let is_input_blocked = self.is_busy();
        let visuals = ui.visuals().clone();
        self.refresh_plane_views();
        let mut hovered = None;
        let mut hovered_reference = None;
        let mut chosen_up_axis = None;
        // A grading preview draws the cell divisions, whatever Display says.
        let mut view_options = self.view_options;
        if self.grading_preview.is_some() {
            view_options.show_divisions = true;
        }
        self.pointer_in_pane = None;
        let pane_rects: Vec<egui::Rect> = shown.iter().map(|(_, rect)| *rect).collect();
        for (pane, pane_rect) in shown {
            // One id for the single layout, whichever pane it shows, so a drag goes on when
            // a side pane hands over to the 3D pane mid-drag.
            let slot = if is_quad { pane.index() } else { usize::MAX };
            let response = ui.interact(
                pane_rect,
                ui.id().with(("viewport_pane", slot)),
                egui::Sense::click_and_drag(),
            );
            let is_over_disc = self.is_over_stack_disc(pane, response.hover_pos());
            if !is_input_blocked {
                self.handle_navigation(pane, &response, scroll);
            }
            // A side pane shown alone may have handed over to the 3D pane just now.
            let pane = match self.panes.layout() {
                PaneLayout::Single(shown) => shown,
                PaneLayout::Quad => pane,
            };
            if let Some(at) = response.hover_pos().filter(|_| !is_over_disc) {
                self.pointer_in_pane = Some((pane, at));
            }
            let painter = ui.painter_at(pane_rect);
            let camera = *self.panes.camera(pane);
            let pick = match self.mouse_tool {
                MouseTool::Select | MouseTool::Move | MouseTool::Rotate | MouseTool::Scale => {
                    PickKinds::for_filter(self.selection_filter, self.active_kind, is_shift_held)
                }
                MouseTool::Box(_) => PickKinds::default(),
                MouseTool::Subdivide => PickKinds::only(ElementKind::Line),
            };
            let geometry_shape = if self.view_options.show_geometry {
                let now = ui.input(|i| i.time);
                self.geometry_layer
                    .shape(pane.index(), ui.ctx(), &camera, pane_rect, now)
            } else {
                None
            };
            draw_world_guides(&painter, &camera, pane_rect, &view_options, &visuals);
            self.draw_work_grid(&painter, &camera, pane_rect, &visuals);
            let pane_hovered = self.scene.draw(
                pane.index(),
                &painter,
                &SceneView {
                    camera: &camera,
                    rect: pane_rect,
                    options: &view_options,
                    highlight: region_highlight.as_ref().unwrap_or(&self.highlight),
                    selection: &self.selection,
                    filter: self.selection_filter,
                    pick,
                    // The open stack disc takes the cursor; the scene shows no hover under it.
                    pointer: response.hover_pos().filter(|_| !is_over_disc),
                    geometry: geometry_shape.as_ref(),
                },
            );
            // A reference answers the pointer only where no mesh element does.
            let pane_reference = match (&pane_hovered, response.hover_pos()) {
                (None, Some(at)) if !is_over_disc => self.reference_at(&camera, pane_rect, at),
                _ => None,
            };
            let lit = pane_reference.as_deref().or(self.lit_reference.as_deref());
            self.draw_references(&painter, &camera, pane_rect, lit);
            self.hovered_reference = pane_reference.clone();
            hovered_reference = hovered_reference.or(pane_reference);
            if !is_input_blocked
                && !is_over_disc
                && !self.handle_replicate_drag(pane, &response)
                && !self.handle_edge_handle_drag(pane, &response)
            {
                self.handle_selection(pane, &response, pane_hovered.as_ref());
            }
            if !is_input_blocked && !is_over_disc {
                self.handle_face_menu(&response, pane_hovered.as_ref());
                self.handle_block_menu(&response, pane_hovered.as_ref());
                self.handle_element_menu(&response, pane_hovered.as_ref());
                self.handle_edge_menus(&response, pane_hovered.as_ref());
            }
            self.update_stack_disc(ui, pane, &response, is_input_blocked);
            if let Some((box_pane, start, end)) = self.box_drag
                && box_pane == pane
            {
                let area = egui::Rect::from_two_pos(start, end);
                painter.rect_filled(area, 0.0, SELECTION_COLOUR.gamma_multiply(0.12));
                painter.rect_stroke(
                    area,
                    0.0,
                    egui::Stroke::new(1.0, SELECTION_COLOUR),
                    egui::StrokeKind::Inside,
                );
            }
            hovered = hovered.or(pane_hovered);
            self.draw_transform_marks(
                pane,
                &painter,
                &camera,
                pane_rect,
                visuals.strong_text_color(),
            );
            self.draw_block_directions(&painter, &camera, pane_rect, visuals.strong_text_color());
            self.draw_edge_direction(&painter, &camera, pane_rect, visuals.strong_text_color());
            let mark_text = self.draw_relation_marks(pane, &painter, &camera, pane_rect);
            if !is_input_blocked {
                self.show_dimensions(ui, pane.index(), &camera, pane_rect);
            }
            if let Some(text) = mark_text
                && !is_input_blocked
            {
                response.clone().help_message_at_pointer(&text);
            }
            self.draw_edge_handles(pane, &painter, &camera, pane_rect);
            self.draw_replicate_preview(&painter, &camera, pane_rect);
            self.draw_revolve_preview(&painter, &camera, pane_rect);
            self.draw_reference_preview(&painter, &camera, pane_rect);
            self.draw_project_preview(&painter, &camera, pane_rect);
            self.draw_subdivide_preview(&painter, &camera, pane_rect);
            self.draw_split_preview(&painter, &camera, pane_rect, &visuals);
            self.draw_reorder_marks(&painter, &camera, pane_rect, visuals.strong_text_color());
            self.draw_orbit_pivot(pane, &painter, pane_rect);
            let mut controls = OverlayLayout::new(pane_rect, preferences.has_controls_on_right)
                .with_gizmo_scale(self.gizmo_scale());
            if is_quad || pane != PaneId::Main {
                let place =
                    draw_pane_label(&painter, &mut controls, &self.panes.label(pane), &visuals);
                if pane != PaneId::Main && !is_input_blocked {
                    // A side pane's name chooses what it shows.
                    let response = ui
                        .interact(
                            place,
                            ui.id().with(("pane_label", pane.index())),
                            egui::Sense::click(),
                        )
                        .on_hover_cursor(egui::CursorIcon::ContextMenu)
                        .help(text_src::help::view_gizmos::PANE_VIEW);
                    response.context_menu(|ui| self.pane_view_menu(ui, pane));
                }
            }
            let shows_cube = preferences.shows_view_cube && (!is_quad || pane == PaneId::Main);
            if shows_cube
                && let Some(event) = show_view_cube(
                    ui,
                    ui.id().with(("view_cube", pane.index())),
                    &camera,
                    &mut controls,
                )
                && !is_input_blocked
            {
                self.apply_gizmo_event(pane, event);
            }
            // The view ball only in the 3D view; side views always show the axes.
            match orientation_gizmo_of(preferences.orientation_gizmo) {
                OrientationGizmo::ViewBall if pane == PaneId::Main => {
                    if let Some(event) = show_view_ball(
                        ui,
                        ui.id().with(("view_ball", pane.index())),
                        &camera,
                        &mut controls,
                        !shows_cube,
                    ) && !is_input_blocked
                    {
                        self.apply_gizmo_event(pane, event);
                    }
                }
                _ => {
                    let place = draw_axes_gizmo(&camera, &painter, &mut controls);
                    let response = ui
                        .interact(
                            place,
                            ui.id().with(("axes_gizmo", pane.index())),
                            egui::Sense::click(),
                        )
                        .help(text_src::help::status_bar::UP_AXIS);
                    response.context_menu(|ui| {
                        if let Some(axis) = up_axis_menu(ui, camera.up_axis) {
                            chosen_up_axis = Some(axis);
                        }
                    });
                }
            }
            if is_quad {
                let colour = if pane == self.panes.active() {
                    visuals.selection.stroke.color.gamma_multiply(0.8)
                } else {
                    visuals.widgets.noninteractive.bg_stroke.color
                };
                painter.rect_stroke(
                    pane_rect.shrink(0.5),
                    0.0,
                    egui::Stroke::new(1.0, colour),
                    egui::StrokeKind::Inside,
                );
            }
        }
        self.remember_pointer(ui.input(|i| i.pointer.latest_pos()), &pane_rects);
        if let Some(axis) = chosen_up_axis {
            self.set_up_axis(axis);
        }
        self.hovered = hovered;
        self.hovered_reference = hovered_reference;
        let mut overlay = OverlayLayout::new(rect, preferences.has_controls_on_right);
        if !self.docks_dialogs() {
            if let Some(event) = show_legend(
                ui.ctx(),
                None,
                Some(&mut overlay),
                &self.scene.region_rows(&self.view_options),
                &self.scene.legend_rows(&self.view_options),
                &self.scene.group_names(),
                self.view_options.colours_by_region,
            ) && !is_input_blocked
            {
                let is_shift_held = ui.input(|i| i.modifiers.shift);
                self.handle_legend_event(event, is_shift_held);
            }
            if self.legend_hover != hovered_region {
                ui.ctx().request_repaint();
            }
        }
        if !self.docks_dialogs() {
            self.show_tool_dialog(ui.ctx(), None, Some(&mut overlay));
            self.show_patch_dialog(ui.ctx(), None, Some(&mut overlay));
            self.show_region_dialog(ui.ctx(), None, Some(&mut overlay));
        }
        self.overlay = Some(overlay);
        rect
    }
}

/// Draws a pane's name (its view and projection) at the top of its controls side.
/// Draws a pane's name in its corner; returns where.
fn draw_pane_label(
    painter: &egui::Painter,
    overlay: &mut OverlayLayout,
    text: &str,
    visuals: &egui::Visuals,
) -> egui::Rect {
    let galley = painter.layout_no_wrap(
        text.to_string(),
        egui::FontId::proportional(12.0),
        visuals.text_color(),
    );
    let padding = egui::vec2(6.0, 3.0);
    let place = overlay.place(
        OverlaySide::Controls,
        OverlayEdge::Top,
        galley.size() + padding * 2.0,
    );
    painter.rect_filled(place, 3.0, visuals.extreme_bg_color.gamma_multiply(0.75));
    painter.galley(place.min + padding, galley, visuals.text_color());
    place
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

/// How far the world axes reach each way, in camera distances: past every edge of the view.
const WORLD_AXIS_REACH: f64 = 1.0e3;
/// How strongly the world axes show: faint, behind the model.
const WORLD_AXIS_OPACITY: f32 = 0.35;
/// The radius of the origin's ring, in points.
const ORIGIN_RADIUS_PX: f32 = 5.0;

/// Draws the orientation guides under the model: the faint world axes through the origin
/// (X red, Y green, Z blue), each cut where it passes the camera, and a small ring at the
/// origin, as the view options ask.
fn draw_world_guides(
    painter: &egui::Painter,
    camera: &crate::viewport::camera::CameraState,
    rect: egui::Rect,
    options: &crate::viewport::scene::ViewOptions,
    visuals: &egui::Visuals,
) {
    use crate::viewport::camera::DEFAULT_FOCAL_LENGTH_PX;
    use crate::viewport::{clip_segment_at_near_plane, rect_centre};
    let centre = rect_centre(rect);
    let to_screen = |view: DVec3| {
        camera
            .project_view_to_screen(view, centre, DEFAULT_FOCAL_LENGTH_PX)
            .map(|s| egui::pos2(s.x as f32, s.y as f32))
    };
    if options.show_world_axes {
        let reach = WORLD_AXIS_REACH * camera.distance.max(1.0e-9);
        for axis in mesh_model::Axis::ALL {
            let along = axis.vector() * reach;
            let (a, b) = (camera.world_to_view(-along), camera.world_to_view(along));
            let Some((a, b)) = clip_segment_at_near_plane(a, b, camera.near_plane()) else {
                continue;
            };
            if let (Some(a), Some(b)) = (to_screen(a), to_screen(b)) {
                let colour = crate::viewport::gizmos::axes::axis_colour(axis)
                    .gamma_multiply(WORLD_AXIS_OPACITY);
                painter.line_segment([a, b], egui::Stroke::new(1.0, colour));
            }
        }
    }
    if options.show_origin
        && let Some(at) = to_screen(camera.world_to_view(DVec3::ZERO))
    {
        let ink = visuals.strong_text_color();
        painter.circle_stroke(
            at,
            ORIGIN_RADIUS_PX,
            egui::Stroke::new(1.2, ink.gamma_multiply(0.7)),
        );
        painter.circle_filled(at, 1.5, ink.gamma_multiply(0.7));
    }
}
