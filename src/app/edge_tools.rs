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

mod handles;
mod project_window;

use crate::app::relations::RelationButton;
use crate::ui::widgets::button_if;
use crate::ui::widgets::remark;
use glam::DVec3;
use mesh_model::{LineShape, VertexId};

pub(super) use self::handles::HandleDrag;
pub(super) use self::project_window::ProjectWindow;
use super::ViewportApp;
use super::relations::relation_kind_buttons;
use crate::editing::edge_shapes::{
    Conversion, ShapeKind, across, commands_to_copy_to_matching, commands_to_shape_edges,
    converted, edge_shape, interior_points,
};
use crate::editing::step_adjustments::{Adjustment, EdgeFrom, NEW_SPLINE_POINTS};
use crate::input::shortcuts::EdgeShapeChoice;
use crate::selection::ElementKind;
use crate::viewport::panes::PaneId;
use crate::viewport::scene::Hovered;
use diagnostics::Severity;
use text_src::{LabelId, Message, labels, report, status};

/// An edge seen from its first point.
pub(super) type EdgeEnds = (VertexId, VertexId);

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

/// The menu of a handle: points put in or taken out of a spline, or an arc flipped.
fn handle_menu(ui: &mut egui::Ui, shape: &LineShape) -> Option<EdgeMenuChoice> {
    let choices: &[(LabelId, EdgeMenuChoice)] = if interior_points(shape).is_some() {
        &[
            (
                labels::edge_tools::INSERT_POINT_BEFORE,
                EdgeMenuChoice::InsertBefore,
            ),
            (
                labels::edge_tools::INSERT_POINT_AFTER,
                EdgeMenuChoice::InsertAfter,
            ),
            (labels::edge_tools::DELETE_POINT, EdgeMenuChoice::Delete),
        ]
    } else {
        &[(labels::edge_tools::FLIP_TO_OTHER_SIDE, EdgeMenuChoice::Flip)]
    };
    buttons_of(ui, choices)
}

/// A button for each choice; the one that was pressed.
fn buttons_of(ui: &mut egui::Ui, choices: &[(LabelId, EdgeMenuChoice)]) -> Option<EdgeMenuChoice> {
    let mut chosen = None;
    for (label, choice) in choices {
        if ui.button(text_src::label(*label)).clicked() {
            chosen = Some(*choice);
        }
    }
    chosen
}

/// The menu of `n_edges` edges: their shape, the edge's own window, relations and locks.
fn edge_menu(
    ui: &mut egui::Ui,
    n_edges: usize,
    kinds: &[RelationButton],
) -> Option<EdgeMenuChoice> {
    let mut chosen = None;
    let count = Message::new(report::count::EDGES).with("n", n_edges);
    remark(ui, count.resolve());
    ui.menu_button(text_src::label(labels::edge_tools::EDGE_SHAPE), |ui| {
        let shapes = [
            (labels::edge_tools::STRAIGHT, EdgeShapeChoice::Straight),
            (labels::edge_tools::ARC, EdgeShapeChoice::Arc),
            (labels::edge_tools::SPLINE, EdgeShapeChoice::Spline),
            (labels::edge_tools::POLY_LINE, EdgeShapeChoice::PolyLine),
            (labels::edge_tools::B_SPLINE, EdgeShapeChoice::BSpline),
            (
                labels::edge_tools::PROJECT_ONTO_GEOMETRY,
                EdgeShapeChoice::Project,
            ),
        ];
        chosen = buttons_of(
            ui,
            &shapes.map(|(l, shape)| (l, EdgeMenuChoice::Shape(shape))),
        );
    });
    let is_one = n_edges == 1;
    if button_if(ui, is_one, labels::edge_tools::COPY_TO_MATCHING_EDGES).clicked() {
        chosen = Some(EdgeMenuChoice::CopyToMatching);
    }
    if button_if(ui, is_one, labels::edge_tools::EDIT_EDGE).clicked() {
        chosen = Some(EdgeMenuChoice::EditEdge);
    }
    ui.separator();
    ui.menu_button(text_src::label(labels::edge_tools::ADD_RELATION), |ui| {
        if let Some(kind) = relation_kind_buttons(ui, "edge_menu", kinds) {
            chosen = Some(EdgeMenuChoice::AddRelation(kind));
        }
    });
    let rest = [
        (labels::common::LOCK_IN_PLACE, EdgeMenuChoice::LockInPlace),
        (labels::common::UNLOCK, EdgeMenuChoice::Unlock),
        (
            labels::edge_tools::RELATIONS_AND_LOCKS,
            EdgeMenuChoice::ShowRelations,
        ),
    ];
    buttons_of(ui, &rest).or(chosen)
}

impl ViewportApp {
    /// The edges picked (else those implied by the picked points), each from its lower id.
    pub(super) fn selected_edges(&self) -> Vec<EdgeEnds> {
        let picked: Vec<Vec<VertexId>> = self
            .pick
            .selection
            .explicit(ElementKind::Line)
            .iter()
            .cloned()
            .collect();
        let keys = if picked.is_empty() {
            self.scene
                .elements_of(ElementKind::Line)
                .into_iter()
                .filter(|key| self.pick.selection.contains_all(key))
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
        self.view.panes.camera(PaneId::Main).compute_basis().up
    }

    /// Mesh > Edge shape: gives the picked edges the shape, one undo step; Project opens the
    /// Project edges window.
    pub(super) fn set_edge_shape(&mut self, choice: EdgeShapeChoice) {
        let edges = self.selected_edges();
        if edges.is_empty() {
            self.messages.notices.post(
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
                converted(
                    start,
                    end,
                    current,
                    side,
                    Conversion {
                        kind,
                        n_points: NEW_SPLINE_POINTS,
                        geometry: &[],
                    },
                )
            },
            self.view_side(),
        );
        let n = commands.len();
        if n == 0 {
            self.messages.notices.post(
                Severity::Note,
                Message::new(report::edges::EDGES_SHAPED_ALREADY)
                    .with("shape", kind.label().to_lowercase()),
            );
            return;
        }
        let label = Message::new(status::step::EDGE_SHAPE).with("shape", kind.label());
        let is_done = {
            let step = Adjustment::Shape {
                edges: Self::lines_of(&document.model, edges),
                kind,
                geometry: Vec::new(),
                side: self.view_side(),
            };
            self.take_adjustments(label, vec![step])
        };
        if is_done {
            let message_id = if kind == ShapeKind::Straight {
                report::edges::SHAPE_MADE
            } else {
                report::edges::SHAPE_MADE_CURVED
            };
            self.messages.notices.post(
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
            self.messages.notices.post(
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
        let (_, n) = commands_to_copy_to_matching(&document.model, *a, *b);
        if n == 0 {
            self.messages.notices.post(
                Severity::Note,
                Message::new(report::edges::NO_MATCHING_EDGES),
            );
            return;
        }
        let label = Message::new(status::step::COPY_EDGE_SHAPE);
        let edge = EdgeFrom::between(&document.model, *a, *b);
        let steps = edge.map(Adjustment::CopyShape).into_iter().collect();
        if self.take_adjustments(label, steps) {
            self.messages.notices.post(
                Severity::Note,
                Message::new(report::edges::SHAPE_COPIED).with_text(
                    "edges",
                    Message::new(report::count::MATCHING_EDGES).with("n", n),
                ),
            );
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
                        self.pick.selection.replace(ElementKind::Line, &key);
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
            let document = self.document.as_ref()?;
            edge_shape(&document.model, a, b).map(|(_, _, shape)| shape)
        });
        let kinds = self.applicable_relation_buttons();
        let mut choice = None;
        let shown = response.context_menu(|ui| {
            choice = match &shape {
                Some(shape) => handle_menu(ui, shape),
                None => edge_menu(ui, edges.len(), &kinds),
            };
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

    /// A side across `edge` for an arc made on it without a block around it.
    pub(super) fn arc_side(&self, start: DVec3, end: DVec3) -> DVec3 {
        across(start, end, self.view_side())
    }
}
