//! What a drawn view shows, painted one layer over the other: faces, geometry, cell
//! divisions, hatches, lines, points and marks.

use super::draw::{
    DASH_PX, DIMMED_ALPHA, DIVISION_ALPHA, DIVISION_WIDTH_PX, HALO_COLOUR, HATCH_WIDTH_PX,
    HIGHLIGHT_RING_RADIUS_PX, HIGHLIGHT_WIDTH_PX, IMPLIED_WIDTH_PX, LINE_WIDTH_PX,
    LOOSE_STRIPE_WIDTH_PX, POINT_RADIUS_PX, POINT_RING_WIDTH_PX, SELECTION_WIDTH_PX,
    STACK_RING_RADIUS_PX, face_hatch, front_pieces, push_run, visible_runs,
};
use super::palette::{LOOSE_STRIPE_COLOUR, SURFACE_EDGE_COLOUR};
use super::*;

/// The layers of a drawn view, as shapes from the back to the front.
pub(super) struct Layers<'a> {
    pub(super) scene: &'a ModelScene,
    pub(super) drawn: &'a DrawnView,
    pub(super) view: &'a SceneView<'a>,
    pub(super) projector: &'a Projector<'a>,
    /// The colour of text, and of lines and points but in Surface.
    pub(super) ink: egui::Color32,
    /// The colour of what a report highlights.
    pub(super) accent: egui::Color32,
    pub(super) shapes: Vec<egui::Shape>,
}

impl Layers<'_> {
    /// All layers; `implied_faces` are the faces whose corners all happen to be selected.
    pub(super) fn push_all(&mut self, implied_faces: &[usize]) {
        if let Some(mesh) = &self.drawn.face_mesh {
            self.shapes.push(egui::Shape::Mesh(mesh.clone()));
        }
        self.shapes.extend(self.view.geometry.cloned());
        let division_colour = self.line_colour().gamma_multiply(DIVISION_ALPHA);
        let division_stroke = egui::Stroke::new(DIVISION_WIDTH_PX, division_colour);
        for run in &self.drawn.division_runs {
            (self.shapes).push(egui::Shape::line(run.clone(), division_stroke));
        }
        if self.view.options.mode.draws_faces() {
            self.push_hatches(implied_faces);
        }
        self.push_lines();
        self.push_projection_leaders();
        self.push_points();
        self.push_highlight();
    }

    /// True in Surface, where faces hide what is behind them.
    fn is_surface(&self) -> bool {
        self.view.options.mode == DisplayMode::Surface
    }

    /// The colour of the lines before a filter dims them.
    fn line_colour(&self) -> egui::Color32 {
        if self.is_surface() {
            SURFACE_EDGE_COLOUR
        } else {
            self.ink.gamma_multiply(0.8)
        }
    }

    /// `colour`, faint if the filter leaves out elements of `kind`.
    fn dimmed(&self, colour: egui::Color32, kind: ElementKind) -> egui::Color32 {
        if self.view.filter.dims(kind) {
            colour.gamma_multiply(DIMMED_ALPHA)
        } else {
            colour
        }
    }

    /// The stripes of loose faces and the cross-hatch of the implied ones.
    fn push_hatches(&mut self, implied_faces: &[usize]) {
        let stripe_colour = if self.view.options.mode == DisplayMode::XRay {
            LOOSE_STRIPE_COLOUR.gamma_multiply(0.5)
        } else {
            LOOSE_STRIPE_COLOUR
        };
        let stripe_stroke = egui::Stroke::new(LOOSE_STRIPE_WIDTH_PX, stripe_colour);
        for (index, face) in self.scene.faces.iter().enumerate() {
            if face.role == FaceRole::Loose
                && !implied_faces.contains(&index)
                && !self.scene.is_face_hidden(index)
            {
                self.push_hatch(index, true, stripe_stroke);
            }
        }
        let hatch_stroke = egui::Stroke::new(HATCH_WIDTH_PX, SELECTION_COLOUR.gamma_multiply(0.7));
        for index in implied_faces {
            self.push_hatch(*index, false, hatch_stroke);
        }
    }

    /// The hatch of face `index` where the face is in front: stripes one way, or crossed.
    fn push_hatch(&mut self, index: usize, is_one_way: bool, stroke: egui::Stroke) {
        let front_test = self.drawn.depth.as_ref().filter(|_| self.is_surface());
        let patch = &self.scene.faces[index].patch;
        for run in face_hatch(patch, self.projector, is_one_way) {
            for pair in run.windows(2) {
                let pieces = front_pieces(pair[0], pair[1], index, front_test);
                let lines = pieces
                    .into_iter()
                    .map(|piece| egui::Shape::line_segment(piece, stroke));
                self.shapes.extend(lines);
            }
        }
    }

    /// The lines: free ones with a halo in Surface, selected ones in the selection colour,
    /// implied ones dashed.
    fn push_lines(&mut self) {
        let selection = self.view.selection;
        let is_selected =
            |(a, b): (VertexId, VertexId)| selection.contains(a) && selection.contains(b);
        if self.is_surface() {
            let halo = egui::Stroke::new(
                LINE_WIDTH_PX + 2.0 * POINT_RING_WIDTH_PX,
                self.dimmed(HALO_COLOUR, ElementKind::Line),
            );
            for run in &self.drawn.line_runs {
                let line = &self.scene.lines[run.line];
                if line.is_free && !is_selected(line.ends) {
                    push_run(&mut self.shapes, run, halo);
                }
            }
        }
        let line_colour = self.dimmed(self.line_colour(), ElementKind::Line);
        let line_stroke = egui::Stroke::new(LINE_WIDTH_PX, line_colour);
        let selected_stroke = egui::Stroke::new(SELECTION_WIDTH_PX, SELECTION_COLOUR);
        let implied_stroke = egui::Stroke::new(IMPLIED_WIDTH_PX, SELECTION_COLOUR);
        for run in &self.drawn.line_runs {
            let (a, b) = self.scene.lines[run.line].ends;
            if !is_selected((a, b)) {
                push_run(&mut self.shapes, run, line_stroke);
            } else if selection.is_covered(ElementKind::Line, &[a, b]) {
                push_run(&mut self.shapes, run, selected_stroke);
            } else {
                let (dash, gap) = (DASH_PX, DASH_PX * 0.6);
                let dashes = egui::Shape::dashed_line(&run.points, implied_stroke, dash, gap);
                self.shapes.extend(dashes);
            }
        }
    }

    /// For each projected point a thin dashed line from its place on the geometry back to a
    /// small cross where the dictionary has it.
    fn push_projection_leaders(&mut self) {
        let colour = self
            .dimmed(self.ink, ElementKind::Point)
            .gamma_multiply(0.6);
        let stroke = egui::Stroke::new(1.0, colour);
        for [on_geometry, written] in &self.drawn.projection_leaders {
            let dash = DASH_PX * 0.5;
            let line = [*on_geometry, *written];
            (self.shapes).extend(egui::Shape::dashed_line(&line, stroke, dash, dash));
            let r = POINT_RADIUS_PX;
            for diagonal in [egui::vec2(r, r), egui::vec2(r, -r)] {
                let ends = [*written - diagonal, *written + diagonal];
                self.shapes.push(egui::Shape::line_segment(ends, stroke));
            }
        }
    }

    /// The points, and the rings of elements exactly on top of each other.
    fn push_points(&mut self) {
        let colour = if self.is_surface() {
            SURFACE_EDGE_COLOUR
        } else {
            self.ink
        };
        let colour = self.dimmed(colour, ElementKind::Point);
        let ring = self.is_surface().then(|| {
            let halo = self.dimmed(HALO_COLOUR, ElementKind::Point);
            egui::Stroke::new(POINT_RING_WIDTH_PX, halo)
        });
        for mark in &self.drawn.point_marks {
            let point = &self.scene.points[mark.index];
            let (at, radius) = (mark.screen, POINT_RADIUS_PX);
            if self.view.selection.contains(point.id) {
                let dot = egui::Shape::circle_filled(at, radius * 1.5, SELECTION_COLOUR);
                self.shapes.push(dot);
            } else if point.is_projected {
                let stroke = egui::Stroke::new(1.2, colour);
                (self.shapes).push(egui::Shape::circle_stroke(at, radius, stroke));
            } else {
                (self.shapes).push(egui::Shape::circle_filled(at, radius, colour));
                self.shapes.extend(ring.map(|ring| {
                    egui::Shape::circle_stroke(at, radius + POINT_RING_WIDTH_PX / 2.0, ring)
                }));
            }
        }
        for (index, screen) in &self.drawn.stack_marks {
            let colour = self.dimmed(self.ink, self.scene.stacks[*index].kind);
            let stroke = egui::Stroke::new(1.3, colour.gamma_multiply(0.85));
            let ring = egui::Shape::circle_stroke(*screen, STACK_RING_RADIUS_PX, stroke);
            self.shapes.push(ring);
        }
    }

    /// The lines and points a report highlights, never hidden.
    fn push_highlight(&mut self) {
        let stroke = egui::Stroke::new(HIGHLIGHT_WIDTH_PX, self.accent);
        for index in &self.view.highlight.lines {
            let line = &self.scene.lines[*index];
            for points in visible_runs(&line.points, self.projector, None, self.view.rect) {
                let run = LineRun {
                    points,
                    is_stand_in: line.is_stand_in,
                    line: *index,
                };
                push_run(&mut self.shapes, &run, stroke);
            }
        }
        for mark in &self.drawn.highlighted_marks {
            let ring = egui::Stroke::new(2.0, self.accent);
            self.shapes.push(egui::Shape::circle_stroke(
                mark.screen,
                HIGHLIGHT_RING_RADIUS_PX,
                ring,
            ));
            let radius = POINT_RADIUS_PX * 1.6;
            let dot = egui::Shape::circle_filled(mark.screen, radius, self.accent);
            self.shapes.push(dot);
        }
    }
}
