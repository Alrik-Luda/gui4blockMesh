//! The panes of the viewport, drawn one by one: the model, what the tools draw over it, and the
//! controls at the sides.

use crate::app::ViewportApp;
use crate::app::records::orientation_gizmo_of;
use crate::selection::{ElementKind, MouseTool, PickKinds};
use crate::ui::help::HelpHover;
use crate::ui::overlay::{OverlayEdge, OverlayLayout, OverlaySide};
use crate::ui::status_bar::up_axis_menu;
use crate::viewport::camera::CameraState;
use crate::viewport::gizmos::OrientationGizmo;
use crate::viewport::gizmos::axes::draw_axes_gizmo;
use crate::viewport::gizmos::ball::show_view_ball;
use crate::viewport::gizmos::cube::show_view_cube;
use crate::viewport::panes::{PaneId, PaneLayout};
use crate::viewport::scene::ViewOptions;
use crate::viewport::scene::legend::show_legend;
use crate::viewport::scene::{Highlight, Hovered, SELECTION_COLOUR, SceneView};
use crate::viewport::{WorldPainter, screen_position};
use glam::{DVec2, DVec3};
use project_storage::ViewportPreferences;

/// What holds for all panes of one frame.
pub(super) struct PanesFrame {
    /// While an undo or redo runs, the viewport is drawn but takes no input.
    pub(super) is_input_blocked: bool,
    pub(super) view_options: ViewOptions,
    /// The blocks of the region the pointer rests on in the legend.
    pub(super) region_highlight: Option<Highlight>,
    pub(super) preferences: ViewportPreferences,
    pub(super) visuals: egui::Visuals,
}

/// Where a pane is drawn, with what and from where.
pub(super) struct PanePlace {
    pub(super) pane: PaneId,
    pub(super) rect: egui::Rect,
    pub(super) camera: CameraState,
    pub(super) painter: egui::Painter,
}

/// Draws a pane's name (its view and projection) at the top of its controls side; returns
/// where.
pub(super) fn draw_pane_label(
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

/// How far the world axes reach each way, in camera distances: past every edge of the view.
pub(super) const WORLD_AXIS_REACH: f64 = 1.0e3;

/// How strongly the world axes show: faint, behind the model.
pub(super) const WORLD_AXIS_OPACITY: f32 = 0.35;

/// The radius of the origin's ring, in points.
pub(super) const ORIGIN_RADIUS_PX: f32 = 5.0;

/// Draws the orientation guides under the model: the faint world axes through the origin
/// (X red, Y green, Z blue), each cut where it passes the camera, and a small ring at the
/// origin, as the view options ask.
pub(super) fn draw_world_guides(
    painter: &egui::Painter,
    camera: &crate::viewport::camera::CameraState,
    rect: egui::Rect,
    options: &crate::viewport::scene::ViewOptions,
    visuals: &egui::Visuals,
) {
    let world = WorldPainter::new(painter, camera, rect);
    if options.show_world_axes {
        let reach = WORLD_AXIS_REACH * camera.distance.max(1.0e-9);
        for axis in mesh_model::Axis::ALL {
            let along = axis.vector() * reach;
            let colour =
                crate::viewport::gizmos::axes::axis_colour(axis).gamma_multiply(WORLD_AXIS_OPACITY);
            world.line(-along, along, egui::Stroke::new(1.0, colour));
        }
    }
    if options.show_origin
        && let Some(at) = world.at(DVec3::ZERO)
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

/// Radius of the orbit pivot marker, in points.
pub(super) const PIVOT_MARKER_RADIUS: f32 = 6.0;

impl ViewportApp {
    /// The viewport: its panes (one, or four in the quad view), each with navigation, the
    /// model in the chosen display mode, and its controls (name, view cube, axes); the patch
    /// legend over the whole. Runs the camera moves under way. Returns its rectangle.
    pub(in crate::app) fn show_viewport(&mut self, ui: &mut egui::Ui) -> egui::Rect {
        let (rect, _) = ui.allocate_exact_size(ui.available_size(), egui::Sense::hover());
        self.view.rect = rect;
        let shown = self.prepare_panes(ui, rect);
        // The region row the pointer rested on last frame lights up its blocks.
        let hovered_region = self.pick.legend_region.take();
        let region_highlight = hovered_region.as_ref().and_then(|region| {
            let model = &self.document.as_ref()?.model;
            Some(self.scene.highlight_of_region(model, region.as_deref()))
        });
        self.refresh_plane_views();
        // A grading preview draws the cell divisions, whatever Display says.
        let mut view_options = self.view.options;
        view_options.show_divisions |= self.preview.commands.is_some();
        let frame = PanesFrame {
            is_input_blocked: self.is_busy(),
            view_options,
            region_highlight,
            preferences: self.settings.session.settings().viewport.clone(),
            visuals: ui.visuals().clone(),
        };
        self.view.pointer = None;
        self.pick.hovered_reference = None;
        let mut hovered = None;
        for (pane, pane_rect) in &shown {
            hovered = hovered.or(self.show_pane(ui, *pane, *pane_rect, &frame));
        }
        self.pick.hovered = hovered;
        let pane_rects: Vec<egui::Rect> = shown.iter().map(|(_, rect)| *rect).collect();
        self.remember_pointer(ui.input(|i| i.pointer.latest_pos()), &pane_rects);
        let mut overlay = OverlayLayout::new(rect, frame.preferences.has_controls_on_right);
        if !self.docks_dialogs() {
            if let Some(event) = show_legend(
                ui.ctx(),
                None,
                Some(&mut overlay),
                &self.scene.legend(&self.view.options),
            ) && !frame.is_input_blocked
            {
                let is_shift_held = ui.input(|i| i.modifiers.shift);
                self.handle_legend_event(event, is_shift_held);
            }
            if self.pick.legend_region != hovered_region {
                ui.ctx().request_repaint();
            }
            self.show_tool_dialog(ui.ctx(), None, Some(&mut overlay));
            self.show_patch_dialog(ui.ctx(), None, Some(&mut overlay));
            self.show_region_dialog(ui.ctx(), None, Some(&mut overlay));
        }
        self.view.overlay = Some(overlay);
        rect
    }

    /// Sizes the panes in `rect`, goes on with the camera moves, fits the views that wait for
    /// it and notes the pane under the pointer. Returns the panes shown, each with its place.
    pub(super) fn prepare_panes(
        &mut self,
        ui: &egui::Ui,
        rect: egui::Rect,
    ) -> Vec<(PaneId, egui::Rect)> {
        if self.view.panes.advance_moves(ui.input(|i| i.time)) {
            ui.ctx().request_repaint();
        }
        let shown = self.view.panes.shown_panes(rect);
        for (pane, pane_rect) in &shown {
            let size = pane_rect.size();
            self.view
                .panes
                .set_size(*pane, DVec2::new(size.x as f64, size.y as f64));
        }
        if self.view.panes.is_quad() && self.view.panes.take_unfitted_sides() {
            for pane in [PaneId::Top, PaneId::Front, PaneId::Right] {
                let size = self.view.panes.size(pane);
                self.scene
                    .fit_camera(self.view.panes.camera_mut(pane), size);
            }
        }
        if self.view.is_fit_pending {
            for (pane, _) in &shown {
                let size = self.view.panes.size(*pane);
                self.scene
                    .fit_camera(self.view.panes.camera_mut(*pane), size);
            }
            // The size settles in the first frames: fitted until it stays the same.
            let viewport_size = DVec2::new(rect.width() as f64, rect.height() as f64);
            if self.view.last_fit_size == Some(viewport_size) {
                self.view.is_fit_pending = false;
                self.view.last_fit_size = None;
            } else {
                self.view.last_fit_size = Some(viewport_size);
                ui.ctx().request_repaint();
            }
        }
        let pointer = ui.input(|i| i.pointer.hover_pos());
        self.view.hovered_pane = pointer.and_then(|p| self.view.panes.pane_at(rect, p));
        if let Some(pane) = self.view.hovered_pane {
            self.view.panes.set_active(pane);
        }
        shown
    }

    /// One pane in `rect`: navigation, the model, what the tools draw over it, the menus and
    /// its controls. Returns the element under the pointer.
    pub(super) fn show_pane(
        &mut self,
        ui: &mut egui::Ui,
        pane: PaneId,
        rect: egui::Rect,
        frame: &PanesFrame,
    ) -> Option<Hovered> {
        // One id for the single layout, whichever pane it shows, so a drag goes on when a side
        // pane hands over to the 3D pane mid-drag.
        let is_quad = self.view.panes.is_quad();
        let slot = if is_quad { pane.index() } else { usize::MAX };
        let id = ui.id().with(("viewport_pane", slot));
        let response = ui.interact(rect, id, egui::Sense::click_and_drag());
        let is_over_disc = self.is_over_stack_disc(pane, response.hover_pos());
        if !frame.is_input_blocked {
            // egui turns the wheel sideways while `Shift` is held; both axes count.
            let scroll = ui.input(|i| {
                let delta = i.smooth_scroll_delta;
                delta.y + if i.modifiers.shift { delta.x } else { 0.0 }
            });
            self.handle_navigation(pane, &response, scroll);
        }
        // A side pane shown alone may have handed over to the 3D pane just now.
        let pane = match self.view.panes.layout() {
            PaneLayout::Single(shown) => shown,
            PaneLayout::Quad => pane,
        };
        // The open stack disc takes the cursor; the scene shows no hover under it.
        let pointer = response.hover_pos().filter(|_| !is_over_disc);
        if let Some(at) = pointer {
            self.view.pointer = Some((pane, at));
        }
        let place = PanePlace {
            pane,
            rect,
            camera: *self.view.panes.camera(pane),
            painter: ui.painter_at(rect),
        };
        let hovered = self.draw_model_in_pane(ui, &place, pointer, frame);
        if !frame.is_input_blocked && !is_over_disc {
            if !self.handle_replicate_drag(pane, &response)
                && !self.handle_edge_handle_drag(pane, &response)
            {
                self.handle_selection(pane, &response, hovered.as_ref());
            }
            self.handle_face_menu(&response, hovered.as_ref());
            self.handle_block_menu(&response, hovered.as_ref());
            self.handle_element_menu(&response, hovered.as_ref());
            self.handle_edge_menus(&response, hovered.as_ref());
        }
        self.update_stack_disc(ui, pane, &response, frame.is_input_blocked);
        self.draw_tools_in_pane(ui, &place, &response, frame);
        self.show_pane_controls(ui, &place, frame);
        hovered
    }

    /// The world axes, the grid, the geometry, the mesh and the references in a pane; the
    /// mesh element under `pointer`. A reference answers the pointer only where no mesh
    /// element does.
    pub(super) fn draw_model_in_pane(
        &mut self,
        ui: &egui::Ui,
        place: &PanePlace,
        pointer: Option<egui::Pos2>,
        frame: &PanesFrame,
    ) -> Option<Hovered> {
        let PanePlace {
            pane,
            rect,
            camera,
            painter,
        } = place;
        let pick = match self.pick.mouse_tool {
            MouseTool::Select | MouseTool::Move | MouseTool::Rotate | MouseTool::Scale => {
                let is_shift_held = ui.input(|i| i.modifiers.shift);
                PickKinds::for_filter(self.pick.filter, self.pick.active_kind, is_shift_held)
            }
            MouseTool::Box(_) => PickKinds::default(),
            MouseTool::Subdivide => PickKinds::only(ElementKind::Line),
        };
        let geometry = if self.view.options.show_geometry {
            let now = ui.input(|i| i.time);
            (self.geometry.layer).shape(pane.index(), ui.ctx(), camera, *rect, now)
        } else {
            None
        };
        draw_world_guides(painter, camera, *rect, &frame.view_options, &frame.visuals);
        self.draw_work_grid(painter, camera, *rect, &frame.visuals);
        let view = SceneView {
            camera,
            rect: *rect,
            options: &frame.view_options,
            highlight: frame
                .region_highlight
                .as_ref()
                .unwrap_or(&self.pick.highlight),
            selection: &self.pick.selection,
            filter: self.pick.filter,
            pick,
            pointer,
            geometry: geometry.as_ref(),
        };
        let hovered = self.scene.draw(pane.index(), painter, &view);
        let reference = match (&hovered, pointer) {
            (None, Some(at)) => self.reference_at(camera, *rect, at),
            _ => None,
        };
        let lit = reference.as_deref().or(self.pick.lit_reference.as_deref());
        self.draw_references(painter, camera, *rect, lit);
        self.pick.hovered_reference = self.pick.hovered_reference.take().or(reference);
        hovered
    }

    /// What the tools and windows draw over the model in a pane: the selection box, handles,
    /// marks, dimensions and previews.
    pub(super) fn draw_tools_in_pane(
        &mut self,
        ui: &mut egui::Ui,
        place: &PanePlace,
        response: &egui::Response,
        frame: &PanesFrame,
    ) {
        let PanePlace {
            pane,
            rect,
            camera,
            painter,
        } = place;
        let (pane, rect) = (*pane, *rect);
        if let Some((box_pane, start, end)) = self.pick.box_drag
            && box_pane == pane
        {
            let area = egui::Rect::from_two_pos(start, end);
            painter.rect(
                area,
                0.0,
                SELECTION_COLOUR.gamma_multiply(0.12),
                egui::Stroke::new(1.0, SELECTION_COLOUR),
                egui::StrokeKind::Inside,
            );
        }
        let ink = frame.visuals.strong_text_color();
        self.draw_transform_marks(pane, painter, camera, rect, ink);
        self.draw_block_directions(painter, camera, rect, ink);
        self.draw_edge_direction(painter, camera, rect, ink);
        let mark_text = self.draw_relation_marks(pane, painter, camera, rect);
        if !frame.is_input_blocked {
            self.show_dimensions(ui, pane.index(), camera, rect);
            if let Some(text) = mark_text {
                response.clone().help_message_at_pointer(&text);
            }
        }
        self.draw_edge_handles(pane, painter, camera, rect);
        self.draw_replicate_preview(painter, camera, rect);
        self.draw_revolve_preview(painter, camera, rect);
        self.draw_reference_preview(painter, camera, rect);
        self.draw_import_preview(painter, camera, rect);
        self.draw_project_preview(painter, camera, rect);
        self.draw_subdivide_preview(painter, camera, rect);
        self.draw_split_preview(painter, camera, rect, &frame.visuals);
        self.draw_reorder_marks(painter, camera, rect, ink);
        self.draw_worst_cells(&WorldPainter::new(painter, camera, rect));
        self.draw_orbit_pivot(pane, painter, rect);
    }

    /// The controls at the sides of a pane: its name, the view cube, and the view ball (in
    /// the 3D view) or the axes; in the quad view a frame that shows which one is active.
    pub(super) fn show_pane_controls(
        &mut self,
        ui: &mut egui::Ui,
        place: &PanePlace,
        frame: &PanesFrame,
    ) {
        let PanePlace {
            pane,
            rect,
            camera,
            painter,
        } = place;
        let (pane, is_quad) = (*pane, self.view.panes.is_quad());
        let preferences = &frame.preferences;
        let mut controls = OverlayLayout::new(*rect, preferences.has_controls_on_right)
            .with_gizmo_scale(self.gizmo_scale());
        if is_quad || pane != PaneId::Main {
            let label = self.view.panes.label(pane);
            let place = draw_pane_label(painter, &mut controls, &label, &frame.visuals);
            if pane != PaneId::Main && !frame.is_input_blocked {
                // A side pane's name chooses what it shows.
                let id = ui.id().with(("pane_label", pane.index()));
                ui.interact(place, id, egui::Sense::click())
                    .on_hover_cursor(egui::CursorIcon::ContextMenu)
                    .help(text_src::help::view_gizmos::PANE_VIEW)
                    .context_menu(|ui| self.pane_view_menu(ui, pane));
            }
        }
        let shows_cube = preferences.shows_view_cube && (!is_quad || pane == PaneId::Main);
        let mut event = None;
        if shows_cube {
            let id = ui.id().with(("view_cube", pane.index()));
            event = show_view_cube(ui, id, camera, &mut controls);
        }
        // The view ball only in the 3D view; side views always show the axes.
        let gizmo = orientation_gizmo_of(preferences.orientation_gizmo);
        if gizmo == OrientationGizmo::ViewBall && pane == PaneId::Main {
            let id = ui.id().with(("view_ball", pane.index()));
            event = show_view_ball(ui, id, camera, &mut controls, !shows_cube).or(event);
        } else {
            let place = draw_axes_gizmo(camera, painter, &mut controls);
            let id = ui.id().with(("axes_gizmo", pane.index()));
            let mut chosen = None;
            ui.interact(place, id, egui::Sense::click())
                .help(text_src::help::status_bar::UP_AXIS)
                .context_menu(|ui| chosen = up_axis_menu(ui, camera.up_axis));
            if let Some(axis) = chosen {
                self.set_up_axis(axis);
            }
        }
        if let Some(event) = event.filter(|_| !frame.is_input_blocked) {
            self.apply_gizmo_event(pane, event);
        }
        if is_quad {
            let colour = if pane == self.view.panes.active() {
                frame.visuals.selection.stroke.color.gamma_multiply(0.8)
            } else {
                frame.visuals.widgets.noninteractive.bg_stroke.color
            };
            painter.rect_stroke(
                rect.shrink(0.5),
                0.0,
                egui::Stroke::new(1.0, colour),
                egui::StrokeKind::Inside,
            );
        }
    }

    /// Marks the point an orbit turns around while the left button orbits in `pane`.
    pub(super) fn draw_orbit_pivot(&self, pane: PaneId, painter: &egui::Painter, rect: egui::Rect) {
        if self.view.orbiting_pane != Some(pane) {
            return;
        }
        let camera = self.view.panes.camera(pane);
        let pivot = self.view.orbit_pivot.unwrap_or(camera.world_target);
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
}
