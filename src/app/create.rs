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
use mesh_model::VertexId;

use super::ViewportApp;
use crate::editing::create::{Corner, CreateFrame, plan_edge, plan_face, tidy_length};
use crate::editing::steps::{StepAction, StepCorner, plan_steps};
use crate::selection::{ElementKind, Selection, SelectionFilter};
use crate::viewport::camera::{CameraState, DEFAULT_FOCAL_LENGTH_PX};
use crate::viewport::panes::PaneId;
use crate::viewport::rect_centre;
use diagnostics::Severity;
use text_src::{Message, ReportId, report};

/// The length of new edges and the side of new squares on screen, in pixels, before it is
/// rounded to a tidy number of dictionary units.
const DEFAULT_SIZE_PX: f64 = 100.0;

/// Environment variable that, when set, logs to the console where each create command
/// places and what the pointer was: for the Windows placing problem (build with the
/// `console` feature there to see it).
const POINTER_LOG_VARIABLE: &str = "GUI4BLOCKMESH_LOG_POINTER";

impl ViewportApp {
    /// The middle of `pane` on screen as drawn last; half its size before the first frame.
    fn pane_centre(&self, pane: PaneId) -> DVec2 {
        self.view
            .panes
            .shown_panes(self.view.rect)
            .into_iter()
            .find(|(shown, rect)| *shown == pane && rect.is_positive())
            .map_or(self.view.panes.size(pane) / 2.0, |(_, rect)| {
                rect_centre(rect)
            })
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
        let (pane, cursor) = match self.view.pointer.or(self.view.remembered_pointer) {
            Some((pane, at)) => (pane, Some(at)),
            None => (self.view.panes.active(), None),
        };
        let camera = *self.view.panes.camera(pane);
        let basis = camera.compute_basis();
        let centre = self.pane_centre(pane);
        let focus = self.view.panes.main().world_target;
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
            plane_axes: None,
        };
        let work_plane = self.placed_work_plane();
        let on_work_plane = work_plane.map(|plane| {
            // New geometry lines up with the work plane, and the cursor meets it.
            let axes = plane.axes_facing(-basis.forward);
            frame.right = axes[0];
            frame.up = axes[1];
            frame.forward = -axes[2];
            frame.plane_axes = Some(axes);
            let on_plane = frame
                .cursor_on_plane(plane.origin)
                .unwrap_or_else(|| focus - plane.normal * (focus - plane.origin).dot(plane.normal));
            let step = self.grid_step_at(&camera, on_plane);
            plane.snapped(on_plane, step)
        });
        frame.point = self
            .resting_pivot()
            .or(on_work_plane)
            .or_else(|| frame.cursor_on_plane(focus))
            .unwrap_or(focus);
        frame.size = self
            .default_size_at(&camera, frame.point)
            .or_else(|| self.default_size_at(&camera, focus))
            .unwrap_or_else(|| self.metres_per_unit());
        if std::env::var_os(POINTER_LOG_VARIABLE).is_some() {
            eprintln!(
                "pointer log: live {:?}, remembered {:?}, pivot {:?}, placed at {:?}",
                self.view.pointer,
                self.view.remembered_pointer,
                self.resting_pivot(),
                frame.point
            );
        }
        Some(frame)
    }

    /// Keeps the last pointer position over a pane for [`Self::create_frame`]: taken while a
    /// pane reports one; kept while egui has no pointer position (`latest`, the pointer's
    /// last known place, is `None`) or the pointer is inside a pane that does not count as
    /// hovered; dropped once the pointer is known to be outside every pane (`pane_rects`).
    pub(super) fn remember_pointer(
        &mut self,
        latest: Option<egui::Pos2>,
        pane_rects: &[egui::Rect],
    ) {
        if self.view.pointer.is_some() {
            self.view.remembered_pointer = self.view.pointer;
        } else if latest.is_some_and(|at| !pane_rects.iter().any(|rect| rect.contains(at))) {
            self.view.remembered_pointer = None;
        }
    }

    /// The selected points with their positions, in id order.
    pub(super) fn selected_positions(&self) -> Vec<(VertexId, glam::DVec3)> {
        let Some(document) = &self.document else {
            return Vec::new();
        };
        self.pick
            .selection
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
        let Some(frame) = self.create_frame() else {
            return;
        };
        let Some(corner) = self.step_corner(Corner::New(frame.point)) else {
            return;
        };
        self.take_step(StepAction::Vertex { corner });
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
                if let Some(corners) = self.step_corners(corners) {
                    self.take_step(StepAction::Edge { corners });
                }
            }
            Err(note) => self.messages.notices.post(Severity::Note, note),
        }
    }

    /// Create > Face (`Alt+F`): see [`plan_face`], with the picked edges if any are picked,
    /// else the selected vertices; the new face is selected. Faces and blocks picked, or
    /// vertices picked beside edges, give a note instead.
    pub(super) fn create_face(&mut self) {
        let Some(frame) = self.create_frame() else {
            return;
        };
        if !self.pick.selection.explicit(ElementKind::Face).is_empty()
            || !self.pick.selection.explicit(ElementKind::Block).is_empty()
        {
            self.messages.notices.post(
                Severity::Note,
                Message::new(report::create::CREATE_FACE_WRONG_PICK),
            );
            return;
        }
        let edges: Vec<(VertexId, VertexId)> = self
            .pick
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
                .pick
                .selection
                .explicit(ElementKind::Point)
                .iter()
                .flatten()
                .any(|point| !edges.iter().any(|(a, b)| a == point || b == point));
        if has_loose_points {
            self.messages.notices.post(
                Severity::Note,
                Message::new(report::create::CREATE_FACE_MIXED_PICK),
            );
            return;
        }
        let points = self.selected_positions();
        let plan = plan_face(&points, &edges, |a, b| self.are_joined(a, b), &frame);
        match plan {
            Ok(corners) => self.create_face_through(&corners, &edges),
            Err(note) => self.messages.notices.post(Severity::Note, note),
        }
    }

    /// Creates the face through `corners` (new vertices first), with the edges it lacks, and
    /// selects it; a face that exists already is selected with a note instead. `edges` are
    /// the picked edges it is made from, by their ends.
    fn create_face_through(&mut self, corners: &[Corner], edges: &[(VertexId, VertexId)]) {
        let corners: Option<Vec<StepCorner>> =
            corners.iter().map(|c| self.step_corner(*c)).collect();
        let (Some(corners), Some(document)) = (corners, &self.document) else {
            return;
        };
        let loop_ids: Vec<VertexId> = corners.iter().map(|c| c.point).collect();
        if document.model.find_face_by_loop(&loop_ids).is_some() {
            self.select_explicitly(ElementKind::Face, &[loop_ids]);
            self.messages
                .notices
                .post(Severity::Note, Message::new(report::create::FACE_EXISTS));
            return;
        }
        let edges = edges
            .iter()
            .filter_map(|(a, b)| document.model.find_line_between(*a, *b))
            .collect();
        self.take_step(StepAction::Face { corners, edges });
    }

    /// `corner` as a step has it, a new vertex with its id. `None` without a dictionary.
    pub(super) fn step_corner(&mut self, corner: Corner) -> Option<StepCorner> {
        Some(match corner {
            Corner::Existing(id) => StepCorner::picked(id),
            Corner::New(at) => {
                let id = self.document.as_mut()?.model.allocate_vertex_id();
                StepCorner::new(id, at)
            }
        })
    }

    /// [`Self::step_corner`] of several corners.
    pub(super) fn step_corners<const N: usize>(
        &mut self,
        corners: [Corner; N],
    ) -> Option<[StepCorner; N]> {
        let corners: Option<Vec<StepCorner>> =
            corners.iter().map(|c| self.step_corner(*c)).collect();
        corners?.try_into().ok()
    }

    /// Carries out a tool's `action`, with the faces and blocks that close
    /// automatically if that is on, as one undoable step. What was made last is selected (in
    /// auto mode the active kind follows). A block opens the block editor; with the step tree
    /// on, the dialog of the step opens instead (none for a deletion). False if it is not done.
    pub(super) fn take_step(&mut self, action: StepAction) -> bool {
        let (default_cells, closes) = (self.default_block_cells(), self.closes_automatically());
        let Some(document) = &self.document else {
            return false;
        };
        let label = action.title();
        let policy = self.relation_policy();
        let new = match plan_steps(
            &document.model,
            action.clone(),
            closes,
            default_cells,
            policy,
        ) {
            Ok(new) => new,
            Err(problem) => {
                self.note_refused(Severity::Note, action, problem);
                return false;
            }
        };
        let made: Vec<Vec<(ElementKind, Vec<Vec<VertexId>>)>> =
            (new.steps.iter().map(|step| step.elements(&document.model))).collect();
        let main = new.main;
        let n_left_out = match &new.steps[main].action {
            StepAction::Extrude { .. } => new.steps[main].n_left_out,
            _ => 0,
        };
        let picks = made.last().cloned().unwrap_or_default();
        let Some((kind, elements)) = picks.first().cloned() else {
            // Nothing is there to go on with.
            self.close_tool_windows();
            return self.apply_steps(label, new, Selection::default());
        };
        let mut selection = Selection::default();
        selection.replace_all(kind, &elements);
        for (kind, more) in &picks[1..] {
            for key in more {
                selection.add(*kind, key);
            }
        }
        if !self.apply_steps(label, new, selection) {
            return false;
        }
        if self.pick.filter == SelectionFilter::Auto {
            self.pick.active_kind = kind;
        }
        self.open_step(self.history.edits.steps().steps().len() - 1);
        if n_left_out > 0 {
            self.messages.notices.post(
                Severity::Note,
                Message::new(report::create::SHARED_FACES_LEFT_OUT).with_text(
                    "faces",
                    Message::new(report::count::FACES).with("n", n_left_out),
                ),
            );
        }
        let count = |wanted| {
            (made[main + 1..].iter().flatten())
                .filter(|(kind, _)| *kind == wanted)
                .count()
        };
        let closed: Vec<Message<ReportId>> = [
            (report::count::FACES, count(ElementKind::Face)),
            (report::count::BLOCKS, count(ElementKind::Block)),
        ]
        .into_iter()
        .filter(|(_, n)| *n > 0)
        .map(|(id, n)| Message::new(id).with("n", n))
        .collect();
        if let Some(closed) = text_src::joined(closed, report::common::LIST_COMMA) {
            self.messages.notices.post(
                Severity::Note,
                Message::new(report::create::CLOSED_AUTOMATICALLY).with_text("made", closed),
            );
        }
        true
    }
}
