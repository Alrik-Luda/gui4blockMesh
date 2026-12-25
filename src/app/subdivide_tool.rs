//! The Subdivide tool (Mesh > Subdivide, `Ctrl+R`) and Join blocks (Mesh > Join blocks,
//! `Ctrl+J`).
//!
//! With the Subdivide tool on, hovering an edge of a block shows the ring the cut would make
//! at the cursor's place along the edge; pressing on the edge and dragging along it moves
//! the ring (`Ctrl` snaps to tenths), and letting go cuts there; a click cuts where the
//! cursor is. With more than one cut set in the tool's window, the cuts are spread evenly
//! and the ring shows them all. The window also cuts a picked edge at a typed fraction.
//! `Esc` (or `Ctrl+R` again) leaves the tool. Each cut is one undo step and selects the new
//! points, so a transform tool can move the ring at once.

use crate::ui::help::HelpHover;
use crate::ui::number_field::NumberField;
use glam::DVec3;
use mesh_model::VertexId;

use super::ViewportApp;
use crate::editing::step_builds::Build;
use crate::editing::steps::StepAction;
use crate::editing::subdivide::{
    MIN_CUT_FRACTION, commands_to_join_blocks, commands_to_subdivide, commands_to_subdivide_evenly,
    plan_subdivision,
};
use crate::selection::{ElementKind, MouseTool, Selection, element_key};
use crate::viewport::camera::CameraState;
use crate::viewport::panes::PaneId;
use crate::viewport::scene::{Hovered, SELECTION_COLOUR};
use crate::viewport::screen_position;
use diagnostics::Severity;
use text_src::{Message, help, labels, report, status};

/// Most cuts at once.
const MAX_CUTS: u32 = 50;

/// The Subdivide tool's state.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct SubdivideTool {
    /// The edge under the cursor (or being dragged along) and the cut's fraction along it
    /// from its first point.
    pub(super) target: Option<((VertexId, VertexId), f64)>,
    /// True while a drag along `target`'s edge runs.
    pub(super) is_dragging: bool,
    /// How many cuts, spread evenly when more than one.
    pub(super) cuts: u32,
    /// The fraction typed in the window, for a picked edge.
    pub(super) typed_fraction: f64,
}

impl Default for SubdivideTool {
    fn default() -> Self {
        Self {
            target: None,
            is_dragging: false,
            cuts: 1,
            typed_fraction: 0.5,
        }
    }
}

/// Where along the screen segment from `a` to `b` the point `p` lies, kept inside the edge.
fn fraction_along(a: egui::Pos2, b: egui::Pos2, p: egui::Pos2, snaps: bool) -> f64 {
    let ab = b - a;
    let length_sq = ab.length_sq().max(f32::EPSILON);
    let t = f64::from((p - a).dot(ab) / length_sq);
    let t = if snaps { (t * 10.0).round() / 10.0 } else { t };
    let margin = if snaps {
        0.1
    } else {
        MIN_CUT_FRACTION.max(0.01)
    };
    t.clamp(margin, 1.0 - margin)
}

impl ViewportApp {
    /// Mesh > Subdivide (`Ctrl+R`): switches the Subdivide tool on or off.
    pub(super) fn toggle_subdivide_tool(&mut self) {
        if self.mouse_tool == MouseTool::Subdivide {
            self.mouse_tool = MouseTool::Select;
            return;
        }
        self.leave_transform_tools();
        self.box_drag = None;
        self.subdivide.target = None;
        self.subdivide.is_dragging = false;
        self.mouse_tool = MouseTool::Subdivide;
    }

    /// The screen points of the edge from `a` to `b` in `pane`.
    fn edge_on_screen(
        &self,
        camera: &CameraState,
        rect: egui::Rect,
        (a, b): (VertexId, VertexId),
    ) -> Option<(egui::Pos2, egui::Pos2)> {
        let model = &self.document.as_ref()?.model;
        let screen = |id: VertexId| screen_position(camera, rect, model.vertex(id)?.world_position);
        Some((screen(a)?, screen(b)?))
    }

    /// The left button in `pane` with the Subdivide tool (see the module text).
    pub(super) fn handle_subdivide(
        &mut self,
        pane: PaneId,
        response: &egui::Response,
        hovered: Option<&Hovered>,
    ) {
        let camera = *self.panes.camera(pane);
        let (pointer, snaps) = response
            .ctx
            .input(|i| (i.pointer.hover_pos(), i.modifiers.command));
        if self.subdivide.is_dragging {
            if let (Some((edge, _)), Some(p)) = (self.subdivide.target, pointer)
                && let Some((a, b)) = self.edge_on_screen(&camera, response.rect, edge)
            {
                self.subdivide.target = Some((edge, fraction_along(a, b, p, snaps)));
            }
            if response.drag_stopped() {
                self.subdivide.is_dragging = false;
                self.cut_at_target();
            }
            return;
        }
        let hovered_edge = match hovered {
            Some(Hovered::Line(line)) => Some(line.ends),
            _ => None,
        };
        self.subdivide.target = hovered_edge.zip(pointer).and_then(|(edge, p)| {
            let (a, b) = self.edge_on_screen(&camera, response.rect, edge)?;
            Some((edge, fraction_along(a, b, p, snaps)))
        });
        if response.drag_started_by(egui::PointerButton::Primary) && self.subdivide.target.is_some()
        {
            self.subdivide.is_dragging = self.subdivide.cuts == 1;
        }
        if response.clicked_by(egui::PointerButton::Primary) && self.subdivide.target.is_some() {
            self.cut_at_target();
        }
    }

    /// Cuts at the tool's target as one undo step.
    fn cut_at_target(&mut self) {
        let Some(((a, b), fraction)) = self.subdivide.target.take() else {
            return;
        };
        self.cut_edge(a, b, fraction);
    }

    /// Cuts the edge from `a` to `b` at `fraction` (or evenly, with more than one cut set)
    /// as one undo step, selecting the new points.
    pub(super) fn cut_edge(&mut self, a: VertexId, b: VertexId, fraction: f64) {
        let Some(document) = &self.document else {
            return;
        };
        let cuts = self.subdivide.cuts.max(1);
        let result = if cuts == 1 {
            commands_to_subdivide(&document.model, a, b, fraction)
        } else {
            commands_to_subdivide_evenly(&document.model, a, b, cuts)
        };
        let subdivision = match result {
            Ok(subdivision) => subdivision,
            Err(problem) => {
                self.notices.post(
                    Severity::Warning,
                    Message::new(report::subdivide::NOT_SUBDIVIDED).with_text("problem", problem),
                );
                return;
            }
        };
        let mut selection = Selection::default();
        let points: Vec<Vec<VertexId>> = subdivision.new_points.iter().map(|p| vec![*p]).collect();
        selection.replace_all(ElementKind::Point, &points);
        let is_done = if self.has_step_tree {
            self.take_subdivision((a, b), cuts, fraction)
        } else {
            self.apply_edit_selecting(
                Message::new(status::step::SUBDIVIDE),
                subdivision.commands,
                selection,
            )
        };
        if is_done {
            self.notices.post(
                Severity::Note,
                Message::new(report::subdivide::SUBDIVIDED)
                    .with_text(
                        "blocks",
                        Message::new(report::count::BLOCKS).with("n", subdivision.n_blocks),
                    )
                    .with_text(
                        "points",
                        Message::new(report::count::POINTS).with("n", subdivision.new_points.len()),
                    ),
            );
        }
    }

    /// Draws the ring the tool would cut at its target, and the fraction beside the cursor.
    pub(super) fn draw_subdivide_preview(
        &self,
        painter: &egui::Painter,
        camera: &CameraState,
        rect: egui::Rect,
    ) {
        if self.mouse_tool != MouseTool::Subdivide {
            return;
        }
        let (Some(((a, b), fraction)), Some(document)) = (self.subdivide.target, &self.document)
        else {
            return;
        };
        let model = &document.model;
        let cuts = self.subdivide.cuts.max(1);
        let fractions: Vec<f64> = if cuts == 1 {
            vec![fraction]
        } else {
            (1..=cuts)
                .map(|k| f64::from(k) / f64::from(cuts + 1))
                .collect()
        };
        let screen = |at: DVec3| screen_position(camera, rect, at);
        let stroke = egui::Stroke::new(2.0 * self.gizmo_scale(), SELECTION_COLOUR);
        let mut problem = None;
        for t in &fractions {
            match plan_subdivision(model, a, b, *t) {
                Ok(plan) => {
                    for ring in plan.ring_loops(model) {
                        let points: Option<Vec<egui::Pos2>> =
                            ring.iter().map(|p| screen(*p)).collect();
                        if let Some(mut points) = points {
                            points.push(points[0]);
                            painter.add(egui::Shape::line(points, stroke));
                        }
                    }
                }
                Err(text) => problem = Some(text),
            }
        }
        if let Some(pointer) = self.pointer_in_pane.map(|(_, p)| p) {
            let text = match problem {
                Some(problem) => problem.resolve(),
                None if cuts == 1 => text_src::numbers::decimals(fraction, 2),
                None => Message::new(report::count::CUTS).with("n", cuts).resolve(),
            };
            painter.text(
                pointer + egui::vec2(14.0, -14.0),
                egui::Align2::LEFT_BOTTOM,
                text,
                egui::FontId::proportional(12.0 * self.gizmo_scale()),
                SELECTION_COLOUR,
            );
        }
    }

    /// The Subdivide tool's window: the number of cuts, a typed fraction for a picked edge,
    /// and how to use the tool.
    pub(super) fn show_subdivide_window(
        &mut self,
        ctx: &egui::Context,
        dock: Option<&mut egui::Ui>,
    ) {
        if self.mouse_tool != MouseTool::Subdivide {
            return;
        }
        let picked: Vec<Vec<VertexId>> = self
            .selection
            .explicit(ElementKind::Line)
            .iter()
            .cloned()
            .collect();
        let picked_edge = match picked.as_slice() {
            [edge] if edge.len() == 2 => Some((edge[0], edge[1])),
            _ => None,
        };
        let mut cut_picked = false;
        let tool = &mut self.subdivide;
        // A tool's options close with the tool: their close button leaves it.
        let mut is_open = true;
        super::side_panel::dialog_frame(
            ctx,
            dock,
            text_src::label(labels::tools::SUBDIVIDE),
            egui::Id::new("subdivide_window"),
            &mut is_open,
            egui::Align2::RIGHT_BOTTOM,
            |ui| {
                crate::ui::help::window_area(ui, text_src::help::subdivide::WINDOW);
                ui.label(
                    egui::RichText::new(text_src::label(labels::subdivide::POINT_AT_EDGE_OF_BLOCK))
                        .small()
                        .weak(),
                );
                ui.horizontal(|ui| {
                    ui.label(text_src::label(labels::subdivide::CUTS));
                    ui.add(NumberField::new(&mut tool.cuts).range(1..=MAX_CUTS));
                    if tool.cuts > 1 {
                        ui.label(
                            egui::RichText::new(text_src::label(labels::subdivide::EVENLY_SPREAD))
                                .small()
                                .weak(),
                        );
                    }
                });
                ui.separator();
                ui.horizontal(|ui| {
                    ui.label(text_src::label(labels::subdivide::PICKED_EDGE_AT));
                    ui.add_enabled(
                        tool.cuts == 1,
                        NumberField::new(&mut tool.typed_fraction)
                            .range(MIN_CUT_FRACTION..=1.0 - MIN_CUT_FRACTION)
                            .speed(0.01)
                            .max_decimals(3),
                    );
                    cut_picked = ui
                        .add_enabled(
                            picked_edge.is_some(),
                            egui::Button::new(text_src::label(labels::subdivide::CUT)),
                        )
                        .disabled_help(help::subdivide::CUT_NEEDS_EDGE)
                        .clicked();
                });
            },
        );
        if !is_open {
            self.mouse_tool = MouseTool::Select;
            return;
        }
        if cut_picked && let Some((a, b)) = picked_edge {
            let fraction = self.subdivide.typed_fraction;
            self.cut_edge(a, b, fraction);
        }
    }

    /// Mesh > Join blocks (`Ctrl+J`): joins the two picked blocks into one, and with them the
    /// other pairs the same cut runs through, as one undo step.
    pub(super) fn join_picked_blocks(&mut self) {
        let Some(document) = &self.document else {
            return;
        };
        let ids = self.picked_block_ids();
        let [first, second] = ids.as_slice() else {
            self.notices.post(
                Severity::Note,
                Message::new(report::subdivide::PICK_TWO_BLOCKS).with_text(
                    "blocks",
                    Message::new(report::count::BLOCKS_ARE).with("n", ids.len()),
                ),
            );
            return;
        };
        let model = &document.model;
        let joining = match commands_to_join_blocks(model, *first, *second) {
            Ok(joining) => joining,
            Err(problem) => {
                self.notices.post(
                    Severity::Warning,
                    Message::new(report::subdivide::NOT_JOINED).with_text("problem", problem),
                );
                return;
            }
        };
        let keys: Vec<Vec<VertexId>> = joining.blocks.iter().map(|b| element_key(b)).collect();
        let mut selection = Selection::default();
        selection.replace_all(ElementKind::Block, &keys);
        let n_pairs = joining.blocks.len();
        let is_done = if self.has_step_tree {
            let blocks = [*first, *second];
            self.take_step(StepAction::Build(Box::new(Build::Join { blocks })))
        } else {
            self.apply_edit_selecting(
                Message::new(status::step::JOIN_BLOCKS),
                joining.commands,
                selection,
            )
        };
        if is_done {
            let message = if n_pairs == 1 {
                Message::new(report::subdivide::TWO_BLOCKS_JOINED)
            } else {
                Message::new(report::subdivide::JOINED_ACROSS_CUT)
                    .with_text(
                        "blocks",
                        Message::new(report::count::BLOCKS).with("n", 2 * n_pairs),
                    )
                    .with("n_pairs", n_pairs)
            };
            self.notices.post(Severity::Note, message);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_fraction_follows_the_pointer_and_snaps_to_tenths() {
        let (a, b) = (egui::pos2(0.0, 0.0), egui::pos2(100.0, 0.0));
        assert!((fraction_along(a, b, egui::pos2(33.0, 5.0), false) - 0.33).abs() < 1e-6);
        assert!((fraction_along(a, b, egui::pos2(33.0, 5.0), true) - 0.3).abs() < 1e-9);
        assert!((fraction_along(a, b, egui::pos2(-50.0, 0.0), false) - 0.01).abs() < 1e-9);
    }
}
