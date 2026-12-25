//! The Revolve dialog: the picked points, edges and faces swept about an axis into arcs,
//! faces and rings of blocks.
//!
//! The axis rows are Pattern's polar ones ([`axis_rows`]): X, Y, Z, a typed direction or
//! one picked in the view, through a typed point, the pivot, or dragged by its handles; one
//! edge picked among other elements gives it, as in Pattern. The view shows where every
//! segment ends until Apply, which sweeps ([`commands_to_revolve`]) as one undo step.

use std::collections::BTreeSet;

use glam::DVec3;
use mesh_model::VertexId;

use super::ViewportApp;
use super::replicate_window::{
    AxisRows, DirectionChoice, ReplicateHandle, TurnRows, axis_rows, turn_rows,
};
use crate::editing::replicate::axis_of_edge;
use crate::editing::revolve::{MAX_SEGMENT_DEG, Revolution, RevolveSource, commands_to_revolve};
use crate::editing::step_builds::picks_after_revolve;
use crate::selection::{ElementKind, Selection, SelectionFilter};
use crate::ui::help::HelpHover;
use crate::ui::number_field::NumberField;
use crate::viewport::scene::SELECTION_COLOUR;
use crate::viewport::screen_position;
use diagnostics::Severity;
use text_src::{Message, ReportId, help, labels, report, status};

/// Most segments a revolve makes.
const MAX_SEGMENTS: u32 = 360;
/// Most cells along one segment.
const MAX_CELLS: u32 = 10_000;
/// How many points each ghost arc is drawn with per segment.
const ARC_SAMPLES: usize = 8;

/// The Revolve dialog's state.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct RevolveWindow {
    /// What to sweep, fixed when the dialog opens.
    pub(super) source: RevolveSource,
    /// A point of the axis (metres).
    pub(super) point: DVec3,
    /// The axis direction.
    pub(super) direction: DirectionChoice,
    /// The edge the axis came from, if any.
    pub(super) axis_edge: Option<(VertexId, VertexId)>,
    /// The reference axis the axis was picked from, if it was.
    pub(super) axis_reference: Option<String>,
    /// All the way round.
    pub(super) is_full_rotation: bool,
    /// The turn of each segment otherwise (degrees).
    pub(super) angle_deg: f64,
    /// Blocks along the turn.
    pub(super) segments: u32,
    /// Cells of each block along the turn.
    pub(super) cells_per_segment: u32,
    /// True while the next click in the view picks the axis (an edge or a reference axis).
    pub(super) is_picking_axis: bool,
    /// The axis handle being dragged in the view, if any.
    pub(super) grabbed: Option<ReplicateHandle>,
}

impl RevolveWindow {
    /// The revolve the dialog describes.
    pub(super) fn revolution(&self) -> Revolution {
        Revolution {
            point: self.point,
            direction: self.direction.vector(),
            angle: if self.is_full_rotation {
                std::f64::consts::TAU
            } else {
                self.angle_deg.to_radians() * f64::from(self.segments)
            },
            segments: self.segments,
            cells_per_segment: self.cells_per_segment,
        }
    }
}

impl ViewportApp {
    /// Mesh > Shape > Revolve (`Shift+E`): opens the Revolve dialog for the picked points, edges
    /// and faces. One edge picked among other elements is the axis instead (as in Pattern),
    /// else the z axis through the pivot (or origin). Picked blocks are refused with a note.
    pub(super) fn open_revolve_window(&mut self) {
        let Some(document) = self.document.as_ref() else {
            return;
        };
        if !self.selection.explicit(ElementKind::Block).is_empty() {
            self.notices
                .post(Severity::Note, Message::new(report::revolve::NO_BLOCKS));
            return;
        }
        let pairs = |set: &BTreeSet<Vec<VertexId>>| -> Vec<(VertexId, VertexId)> {
            set.iter()
                .filter_map(|line| match line.as_slice() {
                    [a, b] => Some((*a, *b)),
                    _ => None,
                })
                .collect()
        };
        let mut source = RevolveSource {
            points: self
                .selection
                .explicit(ElementKind::Point)
                .iter()
                .flatten()
                .copied()
                .collect(),
            edges: pairs(self.selection.explicit(ElementKind::Line)),
            faces: self.picked_faces().into_iter().map(|(id, _)| id).collect(),
        };
        let axis_edge = match source.edges.as_slice() {
            [edge] if !source.points.is_empty() || !source.faces.is_empty() => Some(*edge),
            _ => None,
        };
        if axis_edge.is_some() {
            source.edges.clear();
        }
        if source.is_empty() {
            self.notices.post(
                Severity::Note,
                Message::new(report::create::PICK_TO_REVOLVE),
            );
            return;
        }
        let mut window = RevolveWindow {
            source,
            point: self.resting_pivot().unwrap_or(DVec3::ZERO),
            direction: DirectionChoice::Axis(2),
            axis_edge: None,
            axis_reference: None,
            is_full_rotation: true,
            angle_deg: 22.5,
            segments: 4,
            cells_per_segment: self.default_block_cells(),
            is_picking_axis: false,
            grabbed: None,
        };
        if let Some((a, b)) = axis_edge
            && let Some((point, direction)) = axis_of_edge(&document.model, a, b)
        {
            window.point = point;
            window.direction = DirectionChoice::Typed(direction);
            window.axis_edge = Some((a, b));
        }
        self.close_tool_windows();
        self.revolve_window = Some(window);
    }

    /// The Revolve dialog: the axis, the turn, its segments and cells, Apply and Cancel.
    pub(super) fn show_revolve_window(&mut self, ctx: &egui::Context, dock: Option<&mut egui::Ui>) {
        let Some(mut window) = self.revolve_window.clone() else {
            return;
        };
        let unit = self.unit_label();
        let factor = self.metres_per_unit();
        let pivot = self.resting_pivot();
        let (mut is_open, mut is_applied, mut is_cancelled) = (true, false, false);
        super::side_panel::dialog_frame(
            ctx,
            dock,
            text_src::label(labels::tools::REVOLVE),
            egui::Id::new("revolve_window"),
            &mut is_open,
            egui::Align2::RIGHT_BOTTOM,
            |ui| {
                crate::ui::help::window_area(ui, help::revolve::WINDOW);
                ui.label(
                    egui::RichText::new(
                        Message::new(labels::revolve::TURNS)
                            .with_text("what", source_text(&window.source))
                            .resolve(),
                    )
                    .small()
                    .weak(),
                );
                ui.separator();
                axis_rows(
                    ui,
                    AxisRows {
                        point: &mut window.point,
                        direction: &mut window.direction,
                        axis_edge: &mut window.axis_edge,
                        is_picking: &mut window.is_picking_axis,
                        is_edge_kept_on_move: false,
                    },
                    pivot,
                    factor,
                    &unit,
                );
                ui.separator();
                // A full rotation needs segments of under MAX_SEGMENT_DEG each.
                let fewest = if window.is_full_rotation {
                    Revolution::fewest_segments(std::f64::consts::TAU)
                } else {
                    1
                };
                ui.horizontal(|ui| {
                    ui.label(text_src::label(labels::revolve::SEGMENTS));
                    ui.add(NumberField::new(&mut window.segments).range(fewest..=MAX_SEGMENTS))
                        .help(help::revolve::SEGMENTS);
                });
                window.segments = window.segments.max(fewest);
                turn_rows(
                    ui,
                    TurnRows {
                        is_full_rotation: &mut window.is_full_rotation,
                        angle_deg: &mut window.angle_deg,
                        count: window.segments,
                        full_angle_deg: 360.0 / f64::from(window.segments),
                        max_angle_deg: MAX_SEGMENT_DEG,
                        between: labels::revolve::ANGLE_BETWEEN_SEGMENTS,
                        to_last: labels::revolve::ANGLE_TO_LAST_SEGMENT,
                    },
                );
                window.segments = window.segments.max(if window.is_full_rotation {
                    Revolution::fewest_segments(std::f64::consts::TAU)
                } else {
                    1
                });
                ui.horizontal(|ui| {
                    ui.label(text_src::label(labels::revolve::CELLS_PER_SEGMENT));
                    ui.add(NumberField::new(&mut window.cells_per_segment).range(1..=MAX_CELLS))
                        .help(help::revolve::CELLS_PER_SEGMENT);
                });
                ui.horizontal(|ui| {
                    is_applied = ui.button(text_src::label(labels::common::APPLY)).clicked();
                    is_cancelled = ui.button(text_src::label(labels::common::CANCEL)).clicked();
                });
            },
        );
        if !is_open || is_cancelled {
            self.revolve_window = None;
            return;
        }
        self.revolve_window = Some(window);
        if is_applied {
            self.apply_revolve_window();
        }
    }

    /// Makes the blocks the Revolve dialog describes, as one undo step, and picks the end
    /// faces (the new blocks after a full turn); the dialog closes. A note leaves it open.
    pub(super) fn apply_revolve_window(&mut self) {
        let (Some(window), Some(document)) = (self.revolve_window.clone(), &self.document) else {
            return;
        };
        let default_cells = self.default_block_cells();
        let revolved = match commands_to_revolve(
            &document.model,
            &window.source,
            &window.revolution(),
            default_cells,
        ) {
            Ok(revolved) => revolved,
            Err(note) => {
                self.notices.post(Severity::Warning, note);
                return;
            }
        };
        if self.has_step_tree {
            let step = window.step(&document.model, default_cells);
            if !self.take_step(step) {
                return;
            }
        } else {
            let (selection, kind) = selection_after(&revolved);
            if !self.apply_edit_selecting(
                Message::new(status::step::REVOLVE),
                revolved.commands,
                selection,
            ) {
                return;
            }
            if self.selection_filter == SelectionFilter::Auto {
                self.active_kind = kind;
            }
        }
        self.revolve_window = None;
        let made: Vec<Message<ReportId>> = [
            (report::count::BLOCKS, revolved.blocks.len()),
            (report::count::FACES, revolved.faces.len()),
            (report::count::ARCS, revolved.arcs.len()),
        ]
        .into_iter()
        .filter(|(_, n)| *n > 0)
        .map(|(id, n)| Message::new(id).with("n", n))
        .collect();
        let mut done = Message::new(report::revolve::REVOLVED)
            .with_text(
                "swept",
                Message::new(report::count::ELEMENTS).with("n", revolved.n_swept),
            )
            .with_text(
                "made",
                text_src::joined(made, report::common::LIST_AND)
                    .unwrap_or_else(|| Message::new(report::count::ELEMENTS).with("n", 0)),
            );
        if revolved.n_wedges > 0 {
            done = done.with_text(
                "wedges",
                Message::new(report::revolve::WEDGES).with("n", revolved.n_wedges),
            );
        }
        self.notices.post(Severity::Note, done);
        if revolved.n_skipped > 0 {
            self.notices.post(
                Severity::Note,
                Message::new(report::revolve::SKIPPED).with("n", revolved.n_skipped),
            );
        }
    }

    /// Draws where the Revolve dialog's sweep would end: the face loops and edges turned to
    /// every segment boundary, the arcs their corners (and the points) sweep, the axis and
    /// its handles.
    pub(super) fn draw_revolve_preview(
        &self,
        painter: &egui::Painter,
        camera: &crate::viewport::camera::CameraState,
        rect: egui::Rect,
    ) {
        let (Some(window), Some(document)) = (&self.revolve_window, &self.document) else {
            return;
        };
        let model = &document.model;
        let revolution = window.revolution();
        let Some(axis) = revolution.direction.try_normalize() else {
            return;
        };
        let screen = |at: DVec3| screen_position(camera, rect, at);
        let ghost = egui::Stroke::new(1.5, SELECTION_COLOUR.gamma_multiply(0.6));
        let turn = |at: DVec3, k: f64| {
            crate::editing::transform::PointMap::Rotate {
                pivot: revolution.point,
                axis,
                angle: revolution.angle * k / f64::from(revolution.segments),
            }
            .apply(at)
        };
        // Face outlines (closed), edges (open) and points (alone), as positions.
        let at = |ids: &[VertexId]| -> Option<Vec<DVec3>> {
            ids.iter()
                .map(|v| model.vertex(*v).map(|v| v.world_position))
                .collect()
        };
        let source = &window.source;
        let outlines: Vec<(Vec<DVec3>, bool)> = source
            .faces
            .iter()
            .filter_map(|face| model.face(*face))
            .filter_map(|face| at(&face.vertices).map(|p| (p, true)))
            .chain(
                source
                    .edges
                    .iter()
                    .filter_map(|&(a, b)| at(&[a, b]).map(|p| (p, false))),
            )
            .chain(
                source
                    .points
                    .iter()
                    .filter_map(|p| at(&[*p]).map(|p| (p, false))),
            )
            .collect();
        let n = revolution.segments as usize;
        for k in 1..=n {
            for (corners, is_closed) in outlines.iter().filter(|(c, _)| c.len() > 1) {
                let mut points: Vec<egui::Pos2> = corners
                    .iter()
                    .filter_map(|at| screen(turn(*at, k as f64)))
                    .collect();
                if *is_closed && let Some(first) = points.first().copied() {
                    points.push(first);
                }
                painter.add(egui::Shape::line(points, ghost));
            }
        }
        let corners: BTreeSet<_> = outlines
            .iter()
            .flat_map(|(corners, _)| corners)
            .map(|p| [p.x.to_bits(), p.y.to_bits(), p.z.to_bits()])
            .collect();
        let samples = n * ARC_SAMPLES;
        for bits in corners {
            let at = DVec3::new(
                f64::from_bits(bits[0]),
                f64::from_bits(bits[1]),
                f64::from_bits(bits[2]),
            );
            let points: Vec<egui::Pos2> = (0..=samples)
                .filter_map(|i| screen(turn(at, i as f64 / ARC_SAMPLES as f64)))
                .collect();
            painter.add(egui::Shape::line(points, ghost));
        }
        let half = self.replicate_tip_length(super::replicate_window::ReplicateMode::Polar);
        let guide = egui::Stroke::new(1.5 * self.gizmo_scale(), SELECTION_COLOUR);
        if let (Some(a), Some(b)) = (
            screen(revolution.point - axis * half),
            screen(revolution.point + axis * half),
        ) {
            painter.line_segment([a, b], guide);
        }
        self.draw_guide_handles(painter, camera, rect);
    }
}

/// What the dialog sweeps, as "2 faces and 1 edge".
fn source_text(source: &RevolveSource) -> Message<ReportId> {
    let parts: Vec<Message<ReportId>> = [
        (report::count::FACES, source.faces.len()),
        (report::count::EDGES, source.edges.len()),
        (report::count::POINTS, source.points.len()),
    ]
    .into_iter()
    .filter(|(_, n)| *n > 0)
    .map(|(id, n)| Message::new(id).with("n", n))
    .collect();
    text_src::joined(parts, report::common::LIST_AND)
        .unwrap_or_else(|| Message::new(report::count::ELEMENTS).with("n", 0))
}

/// What is picked after a revolve, and its kind: the ends of a partial turn (end faces, end
/// edges and end points), or what a full turn made (blocks, faces, arcs); the highest kind
/// becomes the active one.
fn selection_after(revolved: &crate::editing::revolve::Revolved) -> (Selection, ElementKind) {
    let mut selection = Selection::default();
    let mut kind = None;
    for (part_kind, elements) in picks_after_revolve(revolved) {
        if kind.is_none() {
            selection.replace_all(part_kind, &elements);
            kind = Some(part_kind);
        } else {
            for element in &elements {
                selection.add(part_kind, element);
            }
        }
    }
    (selection, kind.unwrap_or(ElementKind::Block))
}
