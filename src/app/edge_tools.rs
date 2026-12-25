//! The edge tools: Mesh > Edge shape on the picked edges, the right-click menu
//! on an edge, the Project edges window, and the handles of a picked curved edge.
//!
//! A picked edge with interior points (the point of an arc, the points of a spline,
//! poly-line or B-spline) shows them as diamonds; only one edge at a time shows them: the one
//! picked edge, or the edge of the picked control points. The diamonds are control points of the selection:
//! a click picks one, `Shift` + click adds it, the box tool takes those inside it, and the
//! move, rotate and scale tools transform them with the points, with their locks, snapping,
//! gizmo and dialog, the pivot among them. In the select tool a diamond dragged slides
//! along its edge (an arc keeps its circle); the drag shows live and is one undo step.
//! Right-click on a diamond inserts or deletes points, or flips an arc to the other side.
//! Right-click on an edge also adds a relation between the picks or locks them (see
//! `relations.rs`).

use glam::{DVec2, DVec3};
use mesh_model::{LineShape, ModelCommand, VertexId};

use super::ViewportApp;
use super::live_preview::LivePreview;
use super::relations::relation_kind_buttons;
use crate::editing::edge_shapes::{
    ShapeKind, across, command_to_set_shape, commands_to_copy_to_matching, commands_to_shape_edges,
    converted, edge_shape, flipped_arc, handle_points, interior_points, with_handle_moved,
    with_point_inserted, with_point_removed,
};
use crate::editing::step_adjustments::{
    Adjustment, EdgeFrom, NEW_SPLINE_POINTS, PointEdit, curves_of_commands, without_points,
};
use crate::input::shortcuts::EdgeShapeChoice;
use crate::selection::{ControlPoint, ElementKind};
use crate::viewport::camera::{CameraState, DEFAULT_FOCAL_LENGTH_PX};
use crate::viewport::panes::PaneId;
use crate::viewport::scene::{Hovered, ProjectionPreview, SELECTION_COLOUR};
use crate::viewport::{rect_centre, screen_position};
use diagnostics::Severity;
use text_src::{Message, labels, report, status};

/// Half the width of a handle diamond, in points (times the gizmo size).
const HANDLE_HALF_WIDTH_PX: f32 = 5.5;

/// Width of the dashed lines through a spline's points, in points.
const GUIDE_WIDTH_PX: f32 = 1.5;

/// An edge seen from its first point.
pub(super) type EdgeEnds = (VertexId, VertexId);

/// A handle being dragged.
#[derive(Clone, Debug)]
pub(super) struct HandleDrag {
    /// The pane it is dragged in.
    pane: PaneId,
    /// The edge, seen from its first point.
    edge: EdgeEnds,
    /// Which handle.
    index: usize,
    /// The shape when the drag started (seen from the edge's first point).
    shape_at_start: LineShape,
    /// The shape asked for last that the relations allowed.
    shape_now: LineShape,
    /// The shape shown in the model.
    preview: LivePreview,
}

/// The Project edges window: onto which geometry the picked edges go.
#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct ProjectWindow {
    /// The edges.
    pub(super) edges: Vec<EdgeEnds>,
    /// The surface (or curve) geometry.
    pub(super) first: String,
    /// A second surface for the intersection of two; empty for none.
    pub(super) second: String,
    /// True for `projectCurve` (onto a curve geometry).
    pub(super) is_curve: bool,
}

/// A choice of the menus on an edge or a handle.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum EdgeMenuChoice {
    Shape(EdgeShapeChoice),
    CopyToMatching,
    EditEdge,
    InsertBefore,
    InsertAfter,
    Delete,
    Flip,
    /// Add a relation between the picks.
    AddRelation(super::relations::RelationButton),
    LockInPlace,
    Unlock,
    ShowRelations,
}

/// What the edge tools keep between frames.
#[derive(Clone, Debug, Default)]
pub(super) struct EdgeToolState {
    /// The handle drag under way.
    pub(super) drag: Option<HandleDrag>,
    /// The handle a right-click menu is open on.
    handle_menu: Option<(EdgeEnds, usize)>,
    /// The edges a right-click menu is open on.
    edge_menu: Option<Vec<EdgeEnds>>,
    /// The Project edges window, while open.
    pub(super) project_window: Option<ProjectWindow>,
}

/// The kind of shape a menu choice makes.
fn kind_of(choice: EdgeShapeChoice) -> ShapeKind {
    match choice {
        EdgeShapeChoice::Straight => ShapeKind::Straight,
        EdgeShapeChoice::Arc => ShapeKind::Arc,
        EdgeShapeChoice::Spline => ShapeKind::Spline,
        EdgeShapeChoice::PolyLine => ShapeKind::PolyLine,
        EdgeShapeChoice::BSpline => ShapeKind::BSpline,
        EdgeShapeChoice::Project => ShapeKind::Project,
    }
}

impl ViewportApp {
    /// The edges picked (else those implied by the picked points), each from its lower id.
    pub(super) fn selected_edges(&self) -> Vec<EdgeEnds> {
        let picked: Vec<Vec<VertexId>> = self
            .selection
            .explicit(ElementKind::Line)
            .iter()
            .cloned()
            .collect();
        let keys = if picked.is_empty() {
            self.scene
                .elements_of(ElementKind::Line)
                .into_iter()
                .filter(|key| self.selection.contains_all(key))
                .collect()
        } else {
            picked
        };
        keys.iter()
            .filter_map(|key| match key.as_slice() {
                [a, b] => Some((*a, *b)),
                _ => None,
            })
            .collect()
    }

    /// The direction across the view, for arcs on edges no block uses: the main view's up.
    fn view_side(&self) -> DVec3 {
        self.panes.camera(PaneId::Main).compute_basis().up
    }

    /// Mesh > Edge shape: gives the picked edges the shape, one undo step; Project opens the
    /// Project edges window.
    pub(super) fn set_edge_shape(&mut self, choice: EdgeShapeChoice) {
        let edges = self.selected_edges();
        if edges.is_empty() {
            self.notices.post(
                Severity::Note,
                Message::new(report::edges::PICK_EDGES_TO_SHAPE),
            );
            return;
        }
        if choice == EdgeShapeChoice::Project {
            self.open_project_window(edges);
            return;
        }
        self.shape_edges(&edges, choice);
    }

    /// Gives `edges` the shape of `choice` (not Project), one undo step, and says so.
    fn shape_edges(&mut self, edges: &[EdgeEnds], choice: EdgeShapeChoice) {
        let Some(document) = &self.document else {
            return;
        };
        let kind = kind_of(choice);
        let commands = commands_to_shape_edges(
            &document.model,
            edges,
            |start, end, current, side| {
                converted(start, end, current, kind, NEW_SPLINE_POINTS, side, &[])
            },
            self.view_side(),
        );
        let n = commands.len();
        if n == 0 {
            self.notices.post(
                Severity::Note,
                Message::new(report::edges::EDGES_SHAPED_ALREADY)
                    .with("shape", kind.label().to_lowercase()),
            );
            return;
        }
        let label = Message::new(status::step::EDGE_SHAPE).with("shape", kind.label());
        let is_done = if self.has_step_tree {
            let step = Adjustment::Shape {
                edges: Self::lines_of(&document.model, edges),
                kind,
                geometry: Vec::new(),
                side: self.view_side(),
            };
            self.take_adjustments(label, vec![step])
        } else {
            self.apply_edit(label, commands)
        };
        if is_done {
            let message_id = if kind == ShapeKind::Straight {
                report::edges::SHAPE_MADE
            } else {
                report::edges::SHAPE_MADE_CURVED
            };
            self.notices.post(
                Severity::Note,
                Message::new(message_id)
                    .with_text("edges", Message::new(report::count::EDGES).with("n", n))
                    .with("shape", kind.label().to_lowercase()),
            );
        }
    }

    /// Mesh > Edge shape > Copy to the matching edges: the other edges of the picked edge's
    /// direction in its blocks take its shape, one undo step.
    pub(super) fn copy_edge_shape(&mut self) {
        let edges = self.selected_edges();
        let [(a, b)] = edges.as_slice() else {
            self.notices.post(
                Severity::Note,
                Message::new(report::edges::PICK_ONE_SHAPED_EDGE).with_text(
                    "edges",
                    Message::new(report::count::EDGES_ARE).with("n", edges.len()),
                ),
            );
            return;
        };
        let Some(document) = &self.document else {
            return;
        };
        let (commands, n) = commands_to_copy_to_matching(&document.model, *a, *b);
        if n == 0 {
            self.notices.post(
                Severity::Note,
                Message::new(report::edges::NO_MATCHING_EDGES),
            );
            return;
        }
        let label = Message::new(status::step::COPY_EDGE_SHAPE);
        let is_done = if self.has_step_tree {
            let edge = EdgeFrom::between(&document.model, *a, *b);
            let steps = edge.map(Adjustment::CopyShape).into_iter().collect();
            self.take_adjustments(label, steps)
        } else {
            self.apply_edit(label, commands)
        };
        if is_done {
            self.notices.post(
                Severity::Note,
                Message::new(report::edges::SHAPE_COPIED).with_text(
                    "edges",
                    Message::new(report::count::MATCHING_EDGES).with("n", n),
                ),
            );
        }
    }

    /// Opens the Project edges window on `edges`; with one geometry in the model it is
    /// preset, with none a note says geometry comes first.
    fn open_project_window(&mut self, edges: Vec<EdgeEnds>) {
        let names: Vec<String> = self.document.as_ref().map_or_else(Vec::new, |d| {
            d.model
                .settings()
                .geometry
                .iter()
                .map(|g| g.name.clone())
                .collect()
        });
        if names.is_empty() {
            self.notices
                .post(Severity::Note, Message::new(report::edges::NO_GEOMETRY));
            return;
        }
        self.edge_tools.project_window = Some(ProjectWindow {
            edges,
            first: names[0].clone(),
            ..ProjectWindow::default()
        });
    }

    /// The geometry names the open Project edges window projects onto, for surfaces only.
    fn project_window_names(&self) -> Option<Vec<String>> {
        let window = self.edge_tools.project_window.as_ref()?;
        if window.is_curve {
            return None;
        }
        Some(
            [&window.first, &window.second]
                .into_iter()
                .filter(|name| !name.is_empty())
                .cloned()
                .collect(),
        )
    }

    /// Why the open Project edges window shows no preview, if it shows none.
    fn project_preview_note(&self) -> Option<String> {
        let window = self.edge_tools.project_window.as_ref()?;
        if window.is_curve {
            return Some(Message::new(status::window::project_edges::NO_PREVIEW_CURVE).resolve());
        }
        if self.is_reading_geometry() {
            return Some(Message::new(status::window::project_edges::NO_PREVIEW_READING).resolve());
        }
        let preview = ProjectionPreview::new(&self.geometry, &self.projection_cache);
        preview.missing(&self.project_window_names()?).map(|why| {
            Message::new(status::window::project_edges::NO_PREVIEW)
                .with_text("why", why)
                .resolve()
        })
    }

    /// Where blockMesh would put the edges of the open Project edges window on the geometry
    /// chosen in it: each edge as the points along it, in metres. Empty without a preview.
    pub(super) fn project_window_preview(&self) -> Vec<std::sync::Arc<Vec<DVec3>>> {
        let (Some(window), Some(names), Some(document)) = (
            &self.edge_tools.project_window,
            self.project_window_names(),
            &self.document,
        ) else {
            return Vec::new();
        };
        let preview = ProjectionPreview::new(&self.geometry, &self.projection_cache);
        let unit =
            dialects::openfoam14::metres_per_dictionary_unit(&document.model.settings().scaling);
        window
            .edges
            .iter()
            .filter_map(|(a, b)| {
                let start = self.scene.point_position(*a)?;
                let end = self.scene.point_position(*b)?;
                preview.drawn_edge(start, end, &names, unit)
            })
            .collect()
    }

    /// Draws the preview of the open Project edges window into a pane.
    pub(super) fn draw_project_preview(
        &self,
        painter: &egui::Painter,
        camera: &CameraState,
        rect: egui::Rect,
    ) {
        let stroke = egui::Stroke::new(2.5 * self.gizmo_scale(), SELECTION_COLOUR);
        for edge in self.project_window_preview() {
            let points: Option<Vec<egui::Pos2>> = edge
                .iter()
                .map(|p| screen_position(camera, rect, *p))
                .collect();
            if let Some(points) = points {
                painter.add(egui::Shape::line(points, stroke));
            }
        }
    }

    /// The Project edges window.
    pub(super) fn show_project_window(&mut self, ctx: &egui::Context, dock: Option<&mut egui::Ui>) {
        let names: Vec<String> = self.document.as_ref().map_or_else(Vec::new, |d| {
            d.model
                .settings()
                .geometry
                .iter()
                .map(|g| g.name.clone())
                .collect()
        });
        let preview_note = self.project_preview_note();
        let Some(window) = &mut self.edge_tools.project_window else {
            return;
        };
        let (mut is_open, mut is_applied, mut is_cancelled) = (true, false, false);
        super::side_panel::dialog_frame(
            ctx,
            dock,
            text_src::label(labels::edge_tools::PROJECT_EDGES),
            egui::Id::new("project_edges_window"),
            &mut is_open,
            egui::Align2::CENTER_CENTER,
            |ui| {
                crate::ui::help::window_area(ui, text_src::help::edge_shape::PROJECT_WINDOW);
                ui.label(
                    egui::RichText::new(
                        Message::new(status::window::project_edges::INTRO)
                            .with_text(
                                "edges",
                                Message::new(report::count::EDGES).with("n", window.edges.len()),
                            )
                            .resolve(),
                    )
                    .small()
                    .weak(),
                );
                ui.horizontal(|ui| {
                    ui.radio_value(
                        &mut window.is_curve,
                        false,
                        text_src::label(labels::edge_tools::ONTO_SURFACES_PROJECT),
                    );
                    ui.radio_value(
                        &mut window.is_curve,
                        true,
                        text_src::label(labels::edge_tools::ONTO_CURVE_PROJECTCURVE),
                    );
                });
                let combo = |ui: &mut egui::Ui, label: &str, value: &mut String, salt, can_skip| {
                    ui.horizontal(|ui| {
                        ui.label(label);
                        egui::ComboBox::from_id_salt(salt)
                            .selected_text(if value.is_empty() {
                                text_src::label(labels::common::NONE)
                            } else {
                                value.as_str()
                            })
                            .show_ui(ui, |ui| {
                                if can_skip {
                                    ui.selectable_value(
                                        value,
                                        String::new(),
                                        text_src::label(labels::common::NONE),
                                    );
                                }
                                for name in &names {
                                    ui.selectable_value(value, name.clone(), name);
                                }
                            });
                    });
                };
                combo(
                    ui,
                    text_src::label(labels::edge_tools::GEOMETRY),
                    &mut window.first,
                    "project_first",
                    false,
                );
                if !window.is_curve {
                    combo(
                        ui,
                        text_src::label(labels::edge_tools::AND_INTERSECTION),
                        &mut window.second,
                        "project_second",
                        true,
                    );
                }
                if let Some(note) = &preview_note {
                    ui.label(egui::RichText::new(note).small().weak());
                }
                ui.horizontal(|ui| {
                    is_applied = ui
                        .button(text_src::label(labels::edge_tools::PROJECT))
                        .clicked();
                    is_cancelled = ui.button(text_src::label(labels::common::CANCEL)).clicked();
                });
            },
        );
        if !is_open || is_cancelled {
            self.edge_tools.project_window = None;
            return;
        }
        if is_applied {
            self.apply_project_window();
        }
    }

    /// Projects the window's edges, one undo step; the window closes.
    pub(super) fn apply_project_window(&mut self) {
        let (Some(window), Some(document)) =
            (self.edge_tools.project_window.take(), &self.document)
        else {
            return;
        };
        let mut names = vec![window.first.clone()];
        if !window.is_curve && !window.second.is_empty() && window.second != window.first {
            names.push(window.second.clone());
        }
        let kind = if window.is_curve {
            ShapeKind::ProjectCurve
        } else {
            ShapeKind::Project
        };
        let commands = commands_to_shape_edges(
            &document.model,
            &window.edges,
            |start, end, current, side| converted(start, end, current, kind, 0, side, &names),
            DVec3::Z,
        );
        let n = commands.len();
        if n == 0 {
            return;
        }
        let label = Message::new(status::step::PROJECT_EDGES);
        let is_done = if self.has_step_tree {
            let step = Adjustment::Shape {
                edges: Self::lines_of(&document.model, &window.edges),
                kind,
                geometry: names.clone(),
                side: DVec3::Z,
            };
            self.take_adjustments(label, vec![step])
        } else {
            self.apply_edit(label, commands)
        };
        if is_done {
            self.notices.post(
                Severity::Note,
                Message::new(report::edges::EDGES_PROJECTED)
                    .with_text("edges", Message::new(report::count::EDGES).with("n", n))
                    .with_text(
                        "geometry",
                        text_src::joined_names(&names, report::common::LIST_AND)
                            .expect("not empty"),
                    ),
            );
        }
    }

    /// The picked edges with handles, each from its first point, with the handles.
    pub(super) fn edges_with_handles(&self) -> Vec<(EdgeEnds, Vec<DVec3>)> {
        let Some(document) = &self.document else {
            return Vec::new();
        };
        // One edge at a time: the edge of the picked control points, else the one picked
        // edge (with nothing else picked).
        let picked_lines = self.selection.explicit(ElementKind::Line);
        let edges: Vec<EdgeEnds> = if let Some(point) = self.selection.control_points().first() {
            vec![(point.edge[0], point.edge[1])]
        } else if picked_lines.len() == 1
            && [ElementKind::Point, ElementKind::Face, ElementKind::Block]
                .iter()
                .all(|k| self.selection.explicit(*k).is_empty())
        {
            picked_lines
                .iter()
                .filter_map(|key| match key.as_slice() {
                    [a, b] => Some((*a, *b)),
                    _ => None,
                })
                .collect()
        } else {
            Vec::new()
        };
        edges
            .into_iter()
            .filter_map(|(a, b)| {
                let (start, end, shape) = edge_shape(&document.model, a, b)?;
                let handles = handle_points(start, end, &shape);
                (!handles.is_empty()).then_some(((a, b), handles))
            })
            .collect()
    }

    /// The control points whose handles are drawn inside `area` of the pane drawn in
    /// `rect` with `camera` (for the box tool).
    pub(super) fn control_points_in(
        &self,
        camera: &CameraState,
        rect: egui::Rect,
        area: egui::Rect,
    ) -> Vec<ControlPoint> {
        self.edges_with_handles()
            .into_iter()
            .flat_map(|((a, b), handles)| {
                handles
                    .into_iter()
                    .enumerate()
                    .filter_map(move |(index, point)| {
                        let screen = screen_position(camera, rect, point)?;
                        area.contains(screen)
                            .then(|| ControlPoint::new(a, b, index))
                    })
            })
            .collect()
    }

    /// The handle under `at` in a pane drawn in `rect` with `camera`, if any.
    fn handle_at(
        &self,
        camera: &CameraState,
        rect: egui::Rect,
        at: egui::Pos2,
    ) -> Option<(EdgeEnds, usize, DVec3)> {
        let reach = HANDLE_HALF_WIDTH_PX * self.gizmo_scale() + 3.0;
        let mut best: Option<(f32, (EdgeEnds, usize, DVec3))> = None;
        for (edge, handles) in self.edges_with_handles() {
            for (index, point) in handles.into_iter().enumerate() {
                let Some(screen) = screen_position(camera, rect, point) else {
                    continue;
                };
                let distance = screen.distance(at);
                if distance <= reach && best.as_ref().is_none_or(|(d, _)| distance < *d) {
                    best = Some((distance, (edge, index, point)));
                }
            }
        }
        best.map(|(_, found)| found)
    }

    /// Draws the handles of the picked curved edges: a diamond per interior point, and for
    /// the spline kinds faint lines through the points in order.
    pub(super) fn draw_edge_handles(
        &self,
        pane: PaneId,
        painter: &egui::Painter,
        camera: &CameraState,
        rect: egui::Rect,
    ) {
        let Some(document) = &self.document else {
            return;
        };
        let screen = |at: DVec3| screen_position(camera, rect, at);
        let hovered = self
            .pointer_in_pane
            .filter(|(in_pane, _)| *in_pane == pane)
            .and_then(|(_, at)| self.handle_at(camera, rect, at))
            .map(|(edge, index, _)| (edge, index));
        let dragged = self.edge_tools.drag.as_ref().map(|d| (d.edge, d.index));
        let scale = self.gizmo_scale();
        let outline = egui::Stroke::new(1.5 * scale, egui::Color32::from_black_alpha(200));
        let guide = egui::Stroke::new(GUIDE_WIDTH_PX, SELECTION_COLOUR.gamma_multiply(0.45));
        for ((a, b), handles) in self.edges_with_handles() {
            let Some((start, end, shape)) = edge_shape(&document.model, a, b) else {
                continue;
            };
            if interior_points(&shape).is_some() {
                let mut polygon = vec![start];
                polygon.extend_from_slice(&handles);
                polygon.push(end);
                let points: Option<Vec<egui::Pos2>> = polygon.iter().map(|p| screen(*p)).collect();
                if let Some(points) = points {
                    for pair in points.windows(2) {
                        painter.add(egui::Shape::dashed_line(pair, guide, 4.0, 3.0));
                    }
                }
            }
            for (index, point) in handles.iter().enumerate() {
                let Some(at) = screen(*point) else {
                    continue;
                };
                let is_lit = hovered == Some(((a, b), index)) || dragged == Some(((a, b), index));
                let is_picked = self
                    .selection
                    .contains_control_point(&ControlPoint::new(a, b, index));
                let half =
                    HANDLE_HALF_WIDTH_PX * scale * if is_lit || is_picked { 1.35 } else { 1.0 };
                let corners = vec![
                    at + egui::vec2(0.0, -half),
                    at + egui::vec2(half, 0.0),
                    at + egui::vec2(0.0, half),
                    at + egui::vec2(-half, 0.0),
                ];
                let fill = if is_picked {
                    egui::Color32::WHITE
                } else if is_lit {
                    SELECTION_COLOUR.gamma_multiply(1.4)
                } else {
                    SELECTION_COLOUR
                };
                let outline = if is_picked {
                    egui::Stroke::new(2.0 * scale, SELECTION_COLOUR)
                } else {
                    outline
                };
                painter.add(egui::Shape::convex_polygon(corners, fill, outline));
            }
        }
    }

    /// The handles' part of the mouse in `pane`: a click picks the control point (`Shift`
    /// adds or takes it out); a right-click opens its menu. A drag that starts on a handle
    /// in the select tool slides it along its edge (true while it runs, so nothing else
    /// takes the drag); in a transform tool the handle is picked and the tool moves the
    /// selection as with points, under its locks (false: the tool takes the drag).
    pub(super) fn handle_edge_handle_drag(
        &mut self,
        pane: PaneId,
        response: &egui::Response,
    ) -> bool {
        let camera = *self.panes.camera(pane);
        if response.secondary_clicked()
            && let Some(at) = response.interact_pointer_pos()
            && let Some((edge, index, _)) = self.handle_at(&camera, response.rect, at)
        {
            self.edge_tools.handle_menu = Some((edge, index));
            self.edge_tools.edge_menu = None;
        }
        if response.clicked_by(egui::PointerButton::Primary)
            && let Some(at) = response.interact_pointer_pos()
            && let Some((edge, index, _)) = self.handle_at(&camera, response.rect, at)
        {
            let point = ControlPoint::new(edge.0, edge.1, index);
            if response.ctx.input(|i| i.modifiers.shift) {
                self.selection.toggle_control_point(point);
            } else {
                self.selection.replace_control_points(&[point]);
            }
            return true;
        }
        if response.drag_started_by(egui::PointerButton::Primary)
            && let Some(origin) = response.ctx.input(|i| i.pointer.press_origin())
            && let Some((edge, index, _)) = self.handle_at(&camera, response.rect, origin)
        {
            let point = ControlPoint::new(edge.0, edge.1, index);
            if !self.selection.contains_control_point(&point) {
                self.selection.replace_control_points(&[point]);
            }
            if self.is_transform_tool_active() {
                return false;
            }
            if let Some(document) = &self.document
                && let Some((_, _, shape)) = edge_shape(&document.model, edge.0, edge.1)
            {
                self.edge_tools.drag = Some(HandleDrag {
                    pane,
                    edge,
                    index,
                    shape_now: shape.clone(),
                    shape_at_start: shape,
                    preview: LivePreview::default(),
                });
            }
        }
        let Some(drag) = &self.edge_tools.drag else {
            return false;
        };
        if drag.pane != pane {
            return true;
        }
        if response.dragged_by(egui::PointerButton::Primary)
            && let Some(pointer) = response.interact_pointer_pos()
            && let Some(to) = self.slid_handle(pane, response.rect, pointer)
        {
            self.show_handle_preview(to);
        }
        if response.drag_stopped_by(egui::PointerButton::Primary)
            || !response.ctx.input(|i| i.pointer.primary_down())
        {
            self.finish_handle_drag();
        }
        true
    }

    /// Where the handle slid along its edge goes with the cursor at `pointer`: the point of
    /// the edge's curve (as it was when the drag started) nearest the cursor on screen. An
    /// arc keeps its circle exactly; a spline's curve changes only as its point moves along
    /// it.
    fn slid_handle(&self, pane: PaneId, rect: egui::Rect, pointer: egui::Pos2) -> Option<DVec3> {
        let drag = self.edge_tools.drag.as_ref()?;
        let model = &self.document.as_ref()?.model;
        let start = model.vertex(drag.edge.0)?.world_position;
        let end = model.vertex(drag.edge.1)?.world_position;
        let samples = mesh_model::sample_line_shape(start, end, &drag.shape_at_start, 48);
        let camera = self.panes.camera(pane);
        let centre = rect_centre(rect);
        let to = DVec2::new(pointer.x as f64, pointer.y as f64);
        let mut best: Option<(f64, DVec3)> = None;
        // Keep away from the ends: a point there would collapse the curve.
        let n = samples.len();
        let inner = &samples[1.min(n)..n.saturating_sub(1).max(1)];
        for pair in inner.windows(2) {
            let (Some(a), Some(b)) = (
                camera.project_world_to_screen(pair[0], centre, DEFAULT_FOCAL_LENGTH_PX),
                camera.project_world_to_screen(pair[1], centre, DEFAULT_FOCAL_LENGTH_PX),
            ) else {
                continue;
            };
            let along = b - a;
            let share = if along.length_squared() > 0.0 {
                ((to - a).dot(along) / along.length_squared()).clamp(0.0, 1.0)
            } else {
                0.0
            };
            let distance = (a + along * share).distance(to);
            if best.is_none_or(|(d, _)| distance < d) {
                best = Some((distance, pair[0].lerp(pair[1], share)));
            }
        }
        let at = best.map(|(_, at)| at)?;
        // On an arc the point goes onto the circle itself, so the arc stays exactly as it is.
        Some(
            match mesh_model::arc_geometry(start, end, &drag.shape_at_start) {
                Some(arc) if arc.rise == 0.0 => {
                    let off = at - arc.centre;
                    let across = off - arc.axis * arc.axis.dot(off);
                    across
                        .try_normalize()
                        .map_or(at, |d| arc.centre + d * arc.radius)
                }
                _ => at,
            },
        )
    }

    /// Shows the dragged handle at `to`: takes the shown shape back and sets the new one
    /// straight in the model (not in the history).
    fn show_handle_preview(&mut self, to: DVec3) {
        let policy = self.relation_policy();
        let limits = self.area_limits();
        let Some(drag) = &mut self.edge_tools.drag else {
            return;
        };
        let shape = with_handle_moved(&drag.shape_at_start, drag.index, to);
        if shape == drag.shape_now && drag.preview.policy == policy {
            return;
        }
        let Some(document) = &mut self.document else {
            return;
        };
        let was_refused = drag.preview.refusal.is_some();
        drag.preview.take_back(&mut document.model);
        let commands: Vec<ModelCommand> =
            command_to_set_shape(&document.model, drag.edge.0, drag.edge.1, &shape)
                .into_iter()
                .collect();
        if drag
            .preview
            .show(&mut document.model, commands, policy, limits)
        {
            drag.shape_now = shape;
        }
        let refusal = (!was_refused)
            .then(|| drag.preview.refusal.clone())
            .flatten();
        if let Some(refusal) = refusal {
            let text = self.refusal_text(&Message::new(status::step::SHAPE_EDGE), &refusal);
            self.notices.post(Severity::Warning, text);
        }
        if self.has_live_check() {
            self.refresh_scene_and_check();
        } else {
            self.refresh_scene();
        }
    }

    /// Ends a handle drag: the shape (the last the relations allowed) becomes one undo step
    /// ("Shape edge").
    fn finish_handle_drag(&mut self) {
        let Some(mut drag) = self.edge_tools.drag.take() else {
            return;
        };
        if let Some(document) = &mut self.document {
            drag.preview.take_back(&mut document.model);
        }
        if drag.shape_now == drag.shape_at_start {
            self.refresh_scene_and_check();
            return;
        }
        let Some(document) = &self.document else {
            return;
        };
        let commands: Vec<ModelCommand> =
            command_to_set_shape(&document.model, drag.edge.0, drag.edge.1, &drag.shape_now)
                .into_iter()
                .collect();
        let label = Message::new(status::step::SHAPE_EDGE);
        if self.has_step_tree {
            let curves = curves_of_commands(&document.model, &commands);
            self.under_policy(drag.preview.policy, |app| {
                app.take_adjustments(label, curves);
            });
        } else {
            self.apply_edit_with_policy(label, commands, drag.preview.policy);
        }
        if let Some(refusal) = &drag.preview.refusal {
            let message = Message::new(report::relations::STOPPED_WHERE_ALLOWED).with_text(
                "refusal",
                self.refusal_text(&Message::new(status::step::SHAPE_EDGE), refusal),
            );
            self.notices.post(Severity::Warning, message);
        }
    }

    /// The right-click menus: on a handle (insert, delete, flip) and, while no Assign window
    /// is open, on an edge (its shape, copy to the matching edges, Edit edge). They act on
    /// the picked edges when the clicked one is among them, else on the clicked one.
    pub(super) fn handle_edge_menus(
        &mut self,
        response: &egui::Response,
        hovered: Option<&Hovered>,
    ) {
        if self.is_assign_window_open() {
            self.edge_tools.edge_menu = None;
        } else if response.secondary_clicked() && self.edge_tools.handle_menu.is_none() {
            self.edge_tools.edge_menu = match hovered {
                Some(element @ Hovered::Line(_)) => {
                    let key = crate::selection::element_key(&element.points());
                    let picked = self.selected_edges();
                    let clicked = (key[0], key[1]);
                    if picked.contains(&clicked) {
                        Some(picked)
                    } else {
                        self.selection.replace(ElementKind::Line, &key);
                        Some(vec![clicked])
                    }
                }
                _ => None,
            };
        }
        if self.edge_tools.handle_menu.is_none() && self.edge_tools.edge_menu.is_none() {
            return;
        }
        let handle = self.edge_tools.handle_menu;
        let edges = self.edge_tools.edge_menu.clone().unwrap_or_default();
        let shape = handle.and_then(|((a, b), _)| {
            self.document
                .as_ref()
                .and_then(|d| edge_shape(&d.model, a, b))
                .map(|(_, _, s)| s)
        });
        let kinds = self.applicable_relation_buttons();
        let mut choice = None;
        let shown = response.context_menu(|ui| match (&handle, &shape) {
            (Some(_), Some(shape)) if interior_points(shape).is_some() => {
                if ui
                    .button(text_src::label(labels::edge_tools::INSERT_POINT_BEFORE))
                    .clicked()
                {
                    choice = Some(EdgeMenuChoice::InsertBefore);
                }
                if ui
                    .button(text_src::label(labels::edge_tools::INSERT_POINT_AFTER))
                    .clicked()
                {
                    choice = Some(EdgeMenuChoice::InsertAfter);
                }
                if ui
                    .button(text_src::label(labels::edge_tools::DELETE_POINT))
                    .clicked()
                {
                    choice = Some(EdgeMenuChoice::Delete);
                }
            }
            (Some(_), Some(_)) => {
                if ui
                    .button(text_src::label(labels::edge_tools::FLIP_TO_OTHER_SIDE))
                    .clicked()
                {
                    choice = Some(EdgeMenuChoice::Flip);
                }
            }
            _ => {
                ui.label(
                    egui::RichText::new(
                        Message::new(report::count::EDGES)
                            .with("n", edges.len())
                            .resolve(),
                    )
                    .small()
                    .weak(),
                );
                ui.menu_button(text_src::label(labels::edge_tools::EDGE_SHAPE), |ui| {
                    for (label, shape_choice) in [
                        (
                            text_src::label(labels::edge_tools::STRAIGHT),
                            EdgeShapeChoice::Straight,
                        ),
                        (
                            text_src::label(labels::edge_tools::ARC),
                            EdgeShapeChoice::Arc,
                        ),
                        (
                            text_src::label(labels::edge_tools::SPLINE),
                            EdgeShapeChoice::Spline,
                        ),
                        (
                            text_src::label(labels::edge_tools::POLY_LINE),
                            EdgeShapeChoice::PolyLine,
                        ),
                        (
                            text_src::label(labels::edge_tools::B_SPLINE),
                            EdgeShapeChoice::BSpline,
                        ),
                        (
                            text_src::label(labels::edge_tools::PROJECT_ONTO_GEOMETRY),
                            EdgeShapeChoice::Project,
                        ),
                    ] {
                        if ui.button(label).clicked() {
                            choice = Some(EdgeMenuChoice::Shape(shape_choice));
                        }
                    }
                });
                if ui
                    .add_enabled(
                        edges.len() == 1,
                        egui::Button::new(text_src::label(
                            labels::edge_tools::COPY_TO_MATCHING_EDGES,
                        )),
                    )
                    .clicked()
                {
                    choice = Some(EdgeMenuChoice::CopyToMatching);
                }
                if ui
                    .add_enabled(
                        edges.len() == 1,
                        egui::Button::new(text_src::label(labels::edge_tools::EDIT_EDGE)),
                    )
                    .clicked()
                {
                    choice = Some(EdgeMenuChoice::EditEdge);
                }
                ui.separator();
                ui.menu_button(text_src::label(labels::edge_tools::ADD_RELATION), |ui| {
                    if let Some(kind) = relation_kind_buttons(ui, "edge_menu", &kinds) {
                        choice = Some(EdgeMenuChoice::AddRelation(kind));
                    }
                });
                if ui
                    .button(text_src::label(labels::common::LOCK_IN_PLACE))
                    .clicked()
                {
                    choice = Some(EdgeMenuChoice::LockInPlace);
                }
                if ui.button(text_src::label(labels::common::UNLOCK)).clicked() {
                    choice = Some(EdgeMenuChoice::Unlock);
                }
                if ui
                    .button(text_src::label(labels::edge_tools::RELATIONS_AND_LOCKS))
                    .clicked()
                {
                    choice = Some(EdgeMenuChoice::ShowRelations);
                }
            }
        });
        if (shown.is_none() && !response.secondary_clicked()) || choice.is_some() {
            self.edge_tools.handle_menu = None;
            self.edge_tools.edge_menu = None;
        }
        let Some(choice) = choice else {
            return;
        };
        match choice {
            EdgeMenuChoice::Shape(EdgeShapeChoice::Project) => self.open_project_window(edges),
            EdgeMenuChoice::Shape(shape_choice) => self.shape_edges(&edges, shape_choice),
            EdgeMenuChoice::CopyToMatching => self.copy_edge_shape(),
            EdgeMenuChoice::EditEdge => self.open_edge_window(),
            EdgeMenuChoice::AddRelation(button) => self.add_relation_button(button),
            EdgeMenuChoice::LockInPlace => self.lock_picked_in_place(),
            EdgeMenuChoice::Unlock => self.unlock_picked(),
            EdgeMenuChoice::ShowRelations => {
                if self.relations.window.is_none() {
                    self.toggle_relations_window();
                }
            }
            EdgeMenuChoice::InsertBefore
            | EdgeMenuChoice::InsertAfter
            | EdgeMenuChoice::Delete
            | EdgeMenuChoice::Flip => {
                if let Some((edge, index)) = handle {
                    self.change_handle(edge, index, choice);
                }
            }
        }
    }

    /// Inserts or deletes a point at handle `index` of `edge`, or flips its arc; one undo
    /// step.
    fn change_handle(&mut self, edge: EdgeEnds, index: usize, choice: EdgeMenuChoice) {
        if self.has_step_tree {
            self.take_point_edit(
                edge,
                match choice {
                    EdgeMenuChoice::InsertBefore => PointEdit::Insert(index),
                    EdgeMenuChoice::InsertAfter => PointEdit::Insert(index + 1),
                    EdgeMenuChoice::Delete => PointEdit::Remove(index),
                    _ => PointEdit::Flip,
                },
            );
            return;
        }
        let Some(document) = &self.document else {
            return;
        };
        let Some((start, end, shape)) = edge_shape(&document.model, edge.0, edge.1) else {
            return;
        };
        let (label, changed) = match choice {
            EdgeMenuChoice::InsertBefore => (
                status::step::INSERT_EDGE_POINT,
                with_point_inserted(start, end, &shape, index),
            ),
            EdgeMenuChoice::InsertAfter => (
                status::step::INSERT_EDGE_POINT,
                with_point_inserted(start, end, &shape, index + 1),
            ),
            EdgeMenuChoice::Delete => (
                status::step::DELETE_EDGE_POINT,
                with_point_removed(&shape, index),
            ),
            _ => (status::step::FLIP_ARC, flipped_arc(start, end, &shape)),
        };
        let commands: Vec<ModelCommand> =
            command_to_set_shape(&document.model, edge.0, edge.1, &changed)
                .into_iter()
                .collect();
        self.apply_edit(Message::new(label), commands);
    }

    /// Edit > Delete with only control points picked: they leave their edges (an arc's
    /// point, or a spline's last one, makes the edge straight), one undo step.
    pub(super) fn delete_control_points(&mut self) {
        let Some(document) = &self.document else {
            return;
        };
        let model = &document.model;
        let picked: Vec<ControlPoint> = self.selection.control_points().iter().copied().collect();
        let mut edges: Vec<[VertexId; 2]> = picked.iter().map(|p| p.edge).collect();
        edges.dedup();
        let mut commands = Vec::new();
        let mut removed = Vec::new();
        for edge in edges {
            let (Some((_, _, shape)), Some(from)) = (
                edge_shape(model, edge[0], edge[1]),
                EdgeFrom::between(model, edge[0], edge[1]),
            ) else {
                continue;
            };
            let on_edge = picked.iter().filter(|p| p.edge == edge);
            let indices: Vec<usize> = on_edge.map(|p| p.index).collect();
            let shape = without_points(&shape, &indices);
            commands.extend(command_to_set_shape(model, edge[0], edge[1], &shape));
            removed.push((from, indices));
        }
        let n = picked.len();
        let label = Message::new(status::step::DELETE_CONTROL_POINTS);
        let is_done = if self.has_step_tree {
            self.take_adjustments(label, vec![Adjustment::RemovePoints(removed)])
        } else {
            self.apply_edit(label, commands)
        };
        if is_done {
            self.selection.clear();
            self.notices.post(
                Severity::Note,
                Message::new(report::edges::CONTROL_POINTS_DELETED).with_text(
                    "control_points",
                    Message::new(report::count::CONTROL_POINTS).with("n", n),
                ),
            );
        }
    }

    /// A side across `edge` for an arc made on it without a block around it.
    pub(super) fn arc_side(&self, start: DVec3, end: DVec3) -> DVec3 {
        across(start, end, self.view_side())
    }
}
