//! The Create menu in the app: new vertices, edges and faces from what is
//! selected, at the placement point.
//!
//! The commands are one-shot: the active tool stays. A command works in the pane under the
//! cursor (else the active pane); new geometry goes to the selection's centre (the transform
//! pivot), else to the cursor on the edit plane, else to the 3D camera's focus point. The edit
//! plane faces the pane's camera through that focus point, so in a 2D view it is the view's
//! plane. New edges and squares are about [`DEFAULT_SIZE_PX`] long on screen there, rounded
//! to 1, 2 or 5 times a power of ten in dictionary units; positions are never snapped to the
//! grid. What a command made is selected, so a transform tool can move it at once, and the
//! edit with the new selection is one undoable step.

use glam::DVec2;
use mesh_model::compose::commands_to_add_closed_face;
use mesh_model::{FaceKind, Line, LineShape, ModelCommand, Vertex, VertexId};

use super::ViewportApp;
use crate::editing::create::{Corner, CreateFrame, plan_edge, plan_face, tidy_length};
use crate::editing::joins::Created;
use crate::selection::{ElementKind, Selection, SelectionFilter};
use crate::viewport::camera::{CameraState, DEFAULT_FOCAL_LENGTH_PX};
use crate::viewport::panes::PaneId;
use crate::viewport::rect_centre;
use diagnostics::Severity;
use text_src::{Message, StatusId, report, status};

/// The length of new edges and the side of new squares on screen, in pixels, before it is
/// rounded to a tidy number of dictionary units.
const DEFAULT_SIZE_PX: f64 = 100.0;

impl ViewportApp {
    /// The middle of `pane` on screen as drawn last; half its size before the first frame.
    fn pane_centre(&self, pane: PaneId) -> DVec2 {
        self.panes
            .shown_panes(self.viewport_rect)
            .into_iter()
            .find(|(shown, rect)| *shown == pane && rect.is_positive())
            .map_or(self.panes.size(pane) / 2.0, |(_, rect)| rect_centre(rect))
    }

    /// The default size of new geometry at `at` seen by `camera`, in metres: what shows as
    /// [`DEFAULT_SIZE_PX`] there, rounded to a tidy number of dictionary units. `None` if `at`
    /// does not show (behind the eye).
    fn default_size_at(&self, camera: &CameraState, at: glam::DVec3) -> Option<f64> {
        let factor = self.metres_per_unit();
        let right = camera.compute_basis().right;
        let project = |p| camera.project_world_to_screen(p, DVec2::ZERO, DEFAULT_FOCAL_LENGTH_PX);
        let px_per_unit = project(at + right * factor)?.distance(project(at)?);
        (px_per_unit.is_finite() && px_per_unit > 0.0)
            .then(|| tidy_length(DEFAULT_SIZE_PX / px_per_unit) * factor)
    }

    /// The frame the create commands work in: the pane under the cursor (else the active
    /// one), its camera's directions, the ray under the cursor, the placement point and the
    /// default size there. `None` without a dictionary.
    pub(super) fn create_frame(&self) -> Option<CreateFrame> {
        self.document.as_ref()?;
        let (pane, cursor) = match self.pointer_in_pane {
            Some((pane, at)) => (pane, Some(at)),
            None => (self.panes.active(), None),
        };
        let camera = *self.panes.camera(pane);
        let basis = camera.compute_basis();
        let centre = self.pane_centre(pane);
        let focus = self.panes.main().world_target;
        let mut frame = CreateFrame {
            right: basis.right,
            up: basis.up,
            forward: basis.forward,
            cursor_ray: cursor.map(|at| {
                camera.ray_through(
                    DVec2::new(at.x as f64, at.y as f64),
                    centre,
                    DEFAULT_FOCAL_LENGTH_PX,
                )
            }),
            point: focus,
            size: 1.0,
        };
        frame.point = self
            .resting_pivot()
            .or_else(|| frame.cursor_on_plane(focus))
            .unwrap_or(focus);
        frame.size = self
            .default_size_at(&camera, frame.point)
            .or_else(|| self.default_size_at(&camera, focus))
            .unwrap_or_else(|| self.metres_per_unit());
        Some(frame)
    }

    /// The selected points with their positions, in id order.
    pub(super) fn selected_positions(&self) -> Vec<(VertexId, glam::DVec3)> {
        let Some(document) = &self.document else {
            return Vec::new();
        };
        self.selection
            .points()
            .iter()
            .filter_map(|id| {
                document
                    .model
                    .vertex(*id)
                    .map(|vertex| (*id, vertex.world_position))
            })
            .collect()
    }

    /// True if an edge joins `a` and `b` in the open model.
    fn are_joined(&self, a: VertexId, b: VertexId) -> bool {
        self.document
            .as_ref()
            .is_some_and(|document| document.model.find_line_between(a, b).is_some())
    }

    /// Create > Vertex (`Alt+V`): a new vertex at the placement point, selected. On a single
    /// selected vertex it is stacked on it.
    pub(super) fn create_vertex(&mut self) {
        let (Some(frame), Some(document)) = (self.create_frame(), &mut self.document) else {
            return;
        };
        let id = document.model.allocate_vertex_id();
        let commands = vec![ModelCommand::add_vertex(id, Vertex::at(frame.point))];
        self.finish_creation(
            Message::new(status::step::CREATE_VERTEX),
            commands,
            ElementKind::Point,
            &[id],
        );
    }

    /// Create > Edge (`Alt+E`): see [`plan_edge`]; the new edge is selected.
    pub(super) fn create_edge(&mut self) {
        let Some(frame) = self.create_frame() else {
            return;
        };
        let points = self.selected_positions();
        let plan = plan_edge(&points, |a, b| self.are_joined(a, b), &frame);
        match plan {
            Ok(corners) => {
                let Some(document) = &mut self.document else {
                    return;
                };
                let mut commands = Vec::new();
                let ends = corners.map(|corner| new_or_existing(corner, document, &mut commands));
                let line_id = document.model.allocate_line_id();
                commands.push(ModelCommand::add_line(
                    line_id,
                    Line {
                        start: ends[0],
                        end: ends[1],
                        shape: LineShape::Straight,
                    },
                ));
                self.finish_creation_joining(
                    Message::new(status::step::CREATE_EDGE),
                    commands,
                    &Created::Edge(ends),
                    ElementKind::Line,
                    &ends,
                );
            }
            Err(note) => self.notices.post(Severity::Note, note),
        }
    }

    /// Create > Face (`Alt+F`): see [`plan_face`], with the picked edges if any are picked,
    /// else the selected vertices; the new face is selected. Faces and blocks picked, or
    /// vertices picked beside edges, give a note instead.
    pub(super) fn create_face(&mut self) {
        let Some(frame) = self.create_frame() else {
            return;
        };
        if !self.selection.explicit(ElementKind::Face).is_empty()
            || !self.selection.explicit(ElementKind::Block).is_empty()
        {
            self.notices.post(
                Severity::Note,
                Message::new(report::create::CREATE_FACE_WRONG_PICK),
            );
            return;
        }
        let edges: Vec<(VertexId, VertexId)> = self
            .selection
            .explicit(ElementKind::Line)
            .iter()
            .filter_map(|key| match key.as_slice() {
                [a, b] => Some((*a, *b)),
                _ => None,
            })
            .collect();
        let has_loose_points = !edges.is_empty()
            && self
                .selection
                .explicit(ElementKind::Point)
                .iter()
                .flatten()
                .any(|point| !edges.iter().any(|(a, b)| a == point || b == point));
        if has_loose_points {
            self.notices.post(
                Severity::Note,
                Message::new(report::create::CREATE_FACE_MIXED_PICK),
            );
            return;
        }
        let points = self.selected_positions();
        let plan = plan_face(&points, &edges, |a, b| self.are_joined(a, b), &frame);
        match plan {
            Ok(corners) => self.create_face_through(&corners),
            Err(note) => self.notices.post(Severity::Note, note),
        }
    }

    /// Creates the face through `corners` (new vertices first), with the edges it lacks, and
    /// selects it; a face that exists already is selected with a note instead.
    fn create_face_through(&mut self, corners: &[Corner]) {
        let Some(document) = &mut self.document else {
            return;
        };
        let mut commands = Vec::new();
        let loop_ids: Vec<VertexId> = corners
            .iter()
            .map(|corner| new_or_existing(*corner, document, &mut commands))
            .collect();
        if document.model.find_face_by_loop(&loop_ids).is_some() {
            self.select_explicitly(ElementKind::Face, &[loop_ids]);
            self.notices
                .post(Severity::Note, Message::new(report::create::FACE_EXISTS));
            return;
        }
        commands.extend(commands_to_add_closed_face(
            &mut document.model,
            &loop_ids,
            FaceKind::Plain,
        ));
        self.finish_creation_joining(
            Message::new(status::step::CREATE_FACE),
            commands,
            &Created::Face(loop_ids.clone()),
            ElementKind::Face,
            &loop_ids,
        );
    }

    /// Runs a create command's `commands` as one undoable step called `label` that selects
    /// the new `element` of `kind` (in auto mode the active kind follows). Returns true if it
    /// was done.
    pub(super) fn finish_creation(
        &mut self,
        label: Message<StatusId>,
        commands: Vec<ModelCommand>,
        kind: ElementKind,
        element: &[VertexId],
    ) -> bool {
        let mut selection = Selection::default();
        selection.replace(kind, element);
        let is_done = self.apply_edit_selecting(label, commands, selection);
        if is_done && self.selection_filter == SelectionFilter::Auto {
            self.active_kind = kind;
        }
        is_done
    }
}

/// The vertex of `corner`: an existing one, or a new one whose command goes to `commands`.
pub(super) fn new_or_existing(
    corner: Corner,
    document: &mut crate::project::OpenDictionary,
    commands: &mut Vec<ModelCommand>,
) -> VertexId {
    match corner {
        Corner::Existing(id) => id,
        Corner::New(at) => {
            let id = document.model.allocate_vertex_id();
            commands.push(ModelCommand::add_vertex(id, Vertex::at(at)));
            id
        }
    }
}
