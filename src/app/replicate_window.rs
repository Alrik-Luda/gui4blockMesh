//! The Replicate window (Mesh > Replicate > Mirror…, Linear…, Polar…) and the Merge points
//! window (Mesh > Merge points…).
//!
//! Replicate copies what is selected ([`ReplicaSource`]) and previews the copies as faint
//! lines in the viewport while the window is open; Apply makes them one undo step and
//! selects them. The mirror plane and the polar axis go through a point the user types, puts
//! at the pivot, or drags by its round handle in the viewport, and the direction turns by
//! dragging the square handle at the tip of its arrow; a polar axis can also come from one
//! picked edge (a straight edge's line, an arc's axis). Merge points merges the selected
//! points into one, or every pair closer than a tolerance.

mod fields;
mod guide;
mod merge;

use crate::editing::replicate::commands_to_replicate_joining;
use crate::input::shortcuts::ReplicateKind;
use crate::ui::help::HelpHover;
use crate::ui::number_field::NumberField;
use crate::ui::widgets::button_if;
use crate::ui::widgets::length_field;
use std::collections::BTreeSet;

use glam::DVec3;
use mesh_model::{VertexId, sample_line_shape};

pub(super) use self::fields::{
    AxisRows, DirectionChoice, TurnRows, axis_rows, direction_row, turn_rows, vector_fields,
};
pub(super) use self::guide::ReplicateHandle;
pub(super) use self::merge::MergeWindow;
use super::ViewportApp;
use super::side_panel::DockedDialog;
use crate::editing::replicate::{
    CellMismatch, JoinChoice, ReplicaSource, Replication, axis_of_edge, extent_along,
    full_circle_angle,
};
use crate::editing::steps::Part;
use crate::selection::ElementKind;
use crate::viewport::camera::CameraState;
use crate::viewport::scene::SELECTION_COLOUR;
use crate::viewport::screen_position;
use diagnostics::Severity;
use text_src::{Message, help, labels, report, status};

/// Half the side of the drawn mirror plane, as a share of the model's size.
pub(super) const PLANE_HALF_SHARE: f64 = 0.35;
/// Half the length of the drawn polar axis, as a share of the model's size.
const AXIS_HALF_SHARE: f64 = 0.6;
/// Most copies a pattern makes.
const MAX_COPIES: u32 = 500;

/// The Replicate window's state.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct ReplicateWindow {
    /// The replication.
    pub(super) mode: ReplicateKind,
    /// What is copied, fixed when the window opens.
    pub(super) source: ReplicaSource,
    /// The elements picked for it, for the step tree.
    pub(super) picked: Vec<Part>,
    /// The plane's or the axis's point (metres).
    pub(super) point: DVec3,
    /// The mirror normal, the linear direction or the polar axis.
    pub(super) direction: DirectionChoice,
    /// Mirror: remove the original after copying.
    pub(super) removes_original: bool,
    /// Linear and polar: how many copies.
    pub(super) copies: u32,
    /// Linear: the copies start where the one before ends.
    pub(super) is_one_instance: bool,
    /// Linear: the spacing (metres) otherwise.
    pub(super) spacing: f64,
    /// Polar: copies around the full rotation.
    pub(super) is_full_rotation: bool,
    /// Polar: the angle between copies (degrees) otherwise.
    pub(super) angle_deg: f64,
    /// Polar: the edge the axis came from, if any.
    pub(super) axis_edge: Option<(VertexId, VertexId)>,
    /// The reference axis the axis was picked from, if it was.
    pub(super) axis_reference: Option<String>,
    /// Polar: true while the next click in the view picks the axis (an edge or a reference
    /// axis).
    pub(super) is_picking_axis: bool,
    /// The handle being dragged in the view, if any.
    pub(super) grabbed: Option<ReplicateHandle>,
    /// Faces where the last Apply would join blocks with different cell counts; while there
    /// are some, the window asks how to resolve them instead of offering Apply.
    pub(super) mismatches: Vec<CellMismatch>,
}

/// What the rows of a point or a length need besides the window's values.
struct Place<'a> {
    pivot: Option<DVec3>,
    /// Metres in the shown unit.
    factor: f64,
    unit: &'a str,
}

impl ReplicateWindow {
    /// The plane to mirror in, and whether the original stays.
    fn show_mirror_rows(&mut self, ui: &mut egui::Ui, place: &Place) {
        let normal = text_src::label(labels::replicate::PLANE_NORMAL);
        direction_row(ui, normal, &mut self.direction, None);
        ui.horizontal(|ui| {
            ui.label(text_src::label(labels::replicate::PLANE_THROUGH));
            let at_pivot = button_if(ui, place.pivot.is_some(), labels::common::AT_PIVOT)
                .help(help::replicate::DIRECTION_HANDLE);
            if at_pivot.clicked()
                && let Some(pivot) = place.pivot
            {
                self.point = pivot;
            }
        });
        vector_fields(ui, &mut self.point, place.factor, place.unit);
        ui.checkbox(
            &mut self.removes_original,
            text_src::label(labels::replicate::REMOVE_ORIGINAL),
        );
    }

    /// The direction of a row of copies, their number and how far apart they are.
    fn show_linear_rows(&mut self, ui: &mut egui::Ui, place: &Place) {
        let direction = text_src::label(labels::replicate::DIRECTION);
        direction_row(ui, direction, &mut self.direction, None);
        self.show_copies(ui);
        ui.checkbox(
            &mut self.is_one_instance,
            text_src::label(labels::replicate::ONE_INSTANCE_APART),
        )
        .help(help::replicate::ONE_INSTANCE);
        if self.is_one_instance {
            return;
        }
        ui.horizontal(|ui| {
            ui.label(text_src::label(labels::replicate::SPACING));
            length_field(ui, &mut self.spacing, place.factor, place.unit);
        });
    }

    /// The axis of a ring of copies, their number and the angle between them.
    fn show_polar_rows(&mut self, ui: &mut egui::Ui, place: &Place) {
        axis_rows(
            ui,
            AxisRows {
                point: &mut self.point,
                direction: &mut self.direction,
                axis_edge: &mut self.axis_edge,
                is_picking: &mut self.is_picking_axis,
                is_edge_kept_on_move: true,
            },
            place.pivot,
            place.factor,
            place.unit,
        );
        self.show_copies(ui);
        turn_rows(
            ui,
            TurnRows {
                is_full_rotation: &mut self.is_full_rotation,
                angle_deg: &mut self.angle_deg,
                count: self.copies,
                full_angle_deg: full_circle_angle(self.copies).to_degrees(),
                max_angle_deg: 360.0,
                between: labels::replicate::ANGLE_BETWEEN_COPIES,
                to_last: labels::replicate::ANGLE_TO_LAST_COPY,
            },
        );
    }

    fn show_copies(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.label(text_src::label(labels::replicate::COPIES));
            ui.add(NumberField::new(&mut self.copies).range(1..=MAX_COPIES));
        });
    }
}

impl ViewportApp {
    /// True while Pattern's polar mode or Revolve waits for a click that picks its axis.
    pub(super) fn is_picking_pattern_axis(&self) -> bool {
        if let Some(window) = &self.windows.revolve {
            return window.is_picking_axis;
        }
        self.windows
            .replicate
            .as_ref()
            .is_some_and(|w| w.mode == ReplicateKind::Polar && w.is_picking_axis)
    }

    /// A click while the Pattern window picks its axis: a hovered edge gives the axis of
    /// [`axis_of_edge`] (a straight edge its line, an arc its circle's axis), a hovered
    /// reference axis itself; then picking ends. Anything else leaves it waiting, with a
    /// note.
    pub(super) fn pick_pattern_axis(&mut self, hovered: Option<&crate::viewport::scene::Hovered>) {
        let Some(document) = &self.document else {
            return;
        };
        let model = &document.model;
        let from_edge = match hovered {
            Some(crate::viewport::scene::Hovered::Line(line)) => {
                axis_of_edge(model, line.ends.0, line.ends.1).map(|axis| (axis, Some(line.ends)))
            }
            _ => None,
        };
        let from_reference = || {
            let name = self.pick.hovered_reference.as_ref()?;
            let reference = model
                .settings()
                .references
                .iter()
                .find(|r| &r.name == name)?;
            match reference.shape {
                mesh_model::ReferenceShape::Axis { origin, direction } => {
                    Some(((origin, direction), None))
                }
                mesh_model::ReferenceShape::Plane { .. } => None,
            }
        };
        let picked = if hovered.is_some() {
            from_edge
        } else {
            from_reference()
        };
        let Some(((point, direction), edge)) = picked else {
            self.messages.notices.post(
                Severity::Note,
                Message::new(report::replicate::PICK_AN_AXIS),
            );
            return;
        };
        let reference = (hovered.is_none())
            .then(|| self.pick.hovered_reference.clone())
            .flatten();
        if let Some(window) = &mut self.windows.revolve {
            window.point = point;
            window.direction = DirectionChoice::Typed(direction);
            window.axis_edge = edge;
            window.axis_reference = reference;
            window.is_picking_axis = false;
        } else if let Some(window) = &mut self.windows.replicate {
            window.point = point;
            window.direction = DirectionChoice::Typed(direction);
            window.axis_edge = edge;
            window.axis_reference = reference;
            window.is_picking_axis = false;
        }
    }

    /// The distance below which two positions in the open model are the same place
    /// ([`mesh_model::same_position_tolerance`]).
    pub(super) fn shared_position_tolerance(&self) -> f64 {
        self.document
            .as_ref()
            .map_or(mesh_model::SAME_POSITION_SHARE, |document| {
                mesh_model::same_position_tolerance(&document.model)
            })
    }

    /// Mesh > Replicate > `mode`…: opens the window on what is selected; with exactly one
    /// edge picked among other elements, a polar pattern takes its axis from that edge and
    /// copies the rest. A note if nothing is selected.
    pub(super) fn open_replicate_window(&mut self, mode: ReplicateKind) {
        let Some(document) = &self.document else {
            return;
        };
        let lines = self.pick.selection.explicit(ElementKind::Line);
        let mut axis_edge = None;
        let mut points: BTreeSet<VertexId> = self.pick.selection.points().clone();
        if mode == ReplicateKind::Polar
            && let [line] = lines.iter().collect::<Vec<_>>().as_slice()
            && let [a, b] = line.as_slice()
        {
            let others: BTreeSet<VertexId> =
                [ElementKind::Point, ElementKind::Face, ElementKind::Block]
                    .iter()
                    .flat_map(|kind| {
                        self.pick
                            .selection
                            .explicit(*kind)
                            .iter()
                            .flatten()
                            .copied()
                    })
                    .collect();
            if !others.is_empty() {
                axis_edge = Some((*a, *b));
                points = others;
            }
        }
        let source = ReplicaSource::of(&document.model, &points);
        if source.is_empty() {
            self.messages.notices.post(
                Severity::Note,
                Message::new(report::replicate::SELECT_TO_REPLICATE),
            );
            return;
        }
        let axis_line = axis_edge.and_then(|(a, b)| document.model.find_line_between(a, b));
        let Some(mut picked) = self.picked_parts() else {
            return;
        };
        picked.retain(|part| axis_line.is_none_or(|line| *part != Part::Line(line)));
        let Some(document) = &self.document else {
            return;
        };
        let pivot = self.resting_pivot().unwrap_or(DVec3::ZERO);
        let mut window = ReplicateWindow {
            mode,
            source,
            picked,
            point: pivot,
            direction: DirectionChoice::Axis(if mode == ReplicateKind::Polar { 2 } else { 0 }),
            removes_original: false,
            copies: if mode == ReplicateKind::Polar { 3 } else { 2 },
            is_one_instance: true,
            spacing: 0.0,
            is_full_rotation: true,
            angle_deg: 90.0,
            axis_edge,
            axis_reference: None,
            is_picking_axis: false,
            grabbed: None,
            mismatches: Vec::new(),
        };
        if let Some((a, b)) = axis_edge
            && let Some((point, direction)) = axis_of_edge(&document.model, a, b)
        {
            window.point = point;
            window.direction = DirectionChoice::Typed(direction);
        }
        window.spacing = extent_along(&document.model, &window.source.points, DVec3::X);
        self.close_tool_windows();
        self.windows.replicate = Some(window);
    }

    /// True if a tool's dialog is open ([`DockedDialog::is_tool`]).
    pub(super) fn has_tool_window(&self) -> bool {
        DockedDialog::ALL
            .into_iter()
            .filter(|dialog| dialog.is_tool() && self.is_dialog_open(*dialog))
            // The step the transform tool goes on with is open as long as the tool is on.
            .any(|dialog| dialog != DockedDialog::Step || !self.is_transform_tool_active())
    }

    /// Closes the element editors and the tools' dialogs, so one opens at a time.
    pub(super) fn close_tool_windows(&mut self) {
        self.windows.block = None;
        self.windows.edge = None;
        self.windows.face = None;
        for dialog in DockedDialog::ALL.into_iter().filter(|d| d.is_tool()) {
            self.close_dialog(dialog);
        }
    }

    /// The replication the window describes.
    fn replication_of(&self, window: &ReplicateWindow) -> Replication {
        let direction = window.direction.vector();
        match window.mode {
            ReplicateKind::Mirror => Replication::Mirror {
                point: window.point,
                normal: direction,
            },
            ReplicateKind::Linear => Replication::Linear {
                direction,
                spacing: if window.is_one_instance {
                    self.document.as_ref().map_or(0.0, |d| {
                        extent_along(&d.model, &window.source.points, direction)
                    })
                } else {
                    window.spacing
                },
                copies: window.copies,
            },
            ReplicateKind::Polar => Replication::Polar {
                point: window.point,
                direction,
                angle: if window.is_full_rotation {
                    full_circle_angle(window.copies)
                } else {
                    window.angle_deg.to_radians()
                },
                copies: window.copies,
            },
        }
    }

    /// The Replicate window: the mode, its settings, Apply and Cancel.
    pub(super) fn show_replicate_window(
        &mut self,
        ctx: &egui::Context,
        dock: Option<&mut egui::Ui>,
    ) {
        let Some(mut window) = self.windows.replicate.clone() else {
            return;
        };
        let before = window.clone();
        let mut choice = None;
        let unit = self.unit_label();
        let factor = self.metres_per_unit();
        let pivot = self.resting_pivot();
        let n_source = (window.source.blocks.len(), window.source.points.len());
        let (mut is_open, mut is_applied, mut is_cancelled) = (true, false, false);
        super::side_panel::Dialog::new(
            "replicate_window",
            text_src::label(labels::tools::PATTERN),
            text_src::help::replicate::WINDOW,
        )
        .show(ctx, dock, &mut is_open, |ui| {
            ui.horizontal(|ui| {
                for mode in [
                    ReplicateKind::Mirror,
                    ReplicateKind::Linear,
                    ReplicateKind::Polar,
                ] {
                    ui.selectable_value(&mut window.mode, mode, mode.label());
                }
            });
            ui.label(
                egui::RichText::new(
                    Message::new(status::window::replicate::COPIES)
                        .with_text(
                            "blocks",
                            Message::new(report::count::BLOCKS).with("n", n_source.0),
                        )
                        .with_text(
                            "points",
                            Message::new(report::count::POINTS).with("n", n_source.1),
                        )
                        .resolve(),
                )
                .small()
                .weak(),
            );
            ui.separator();
            let place = Place {
                pivot,
                factor,
                unit: &unit,
            };
            match window.mode {
                ReplicateKind::Mirror => window.show_mirror_rows(ui, &place),
                ReplicateKind::Linear => window.show_linear_rows(ui, &place),
                ReplicateKind::Polar => window.show_polar_rows(ui, &place),
            }
            if window.mismatches.is_empty() {
                ui.horizontal(|ui| {
                    is_applied = ui.button(text_src::label(labels::common::APPLY)).clicked();
                    is_cancelled = ui.button(text_src::label(labels::common::CANCEL)).clicked();
                });
            } else {
                choice = show_mismatches(ui, &window.mismatches);
                if choice.is_none() && ui.button(text_src::label(labels::common::CANCEL)).clicked()
                {
                    // Back to the settings.
                    window.mismatches.clear();
                }
            }
        });
        if !is_open || is_cancelled {
            self.windows.replicate = None;
            return;
        }
        // A changed setting makes the found mismatches stale.
        let mut settings = before;
        settings.mismatches = window.mismatches.clone();
        settings.grabbed = window.grabbed;
        if settings != window {
            window.mismatches.clear();
        }
        self.windows.replicate = Some(window);
        if is_applied {
            self.apply_replicate_window();
        } else if let Some(choice) = choice {
            self.apply_replicate_window_resolving(choice);
        }
    }

    /// Applies the Pattern window as one undo step and selects the copies; the window
    /// closes. A problem leaves it open with a warning. If the copies would join existing
    /// blocks on faces with different cell counts, nothing is applied: the window lists
    /// those faces and asks how to resolve them (`apply_replicate_window_resolving`).
    pub(super) fn apply_replicate_window(&mut self) {
        self.apply_replicate_with(None);
    }

    /// Applies the Pattern window, resolving faces with different cell counts by `choice`.
    pub(super) fn apply_replicate_window_resolving(&mut self, choice: JoinChoice) {
        self.apply_replicate_with(Some(choice));
    }

    /// [`Self::apply_replicate_window`], with the resolution of mismatched faces if one was
    /// chosen.
    fn apply_replicate_with(&mut self, choice: Option<JoinChoice>) {
        let (Some(window), Some(document)) = (self.windows.replicate.clone(), &self.document)
        else {
            return;
        };
        let replication = self.replication_of(&window);
        let tolerance = self.shared_position_tolerance();
        let model = &document.model;
        // What is left of the source after an undo or redo while the window was open.
        let mut window = window;
        window.source = ReplicaSource::of(model, &window.source.points);
        if window.source.is_empty() {
            self.windows.replicate = None;
            self.messages.notices.post(
                Severity::Note,
                Message::new(report::replicate::REPLICATE_SOURCE_GONE),
            );
            return;
        }
        let worked_out =
            commands_to_replicate_joining(model, &window.source, &replication, tolerance, choice);
        let (replica, mismatches) = match worked_out {
            Ok(worked_out) => worked_out,
            Err(problem) => {
                self.messages.notices.post(
                    Severity::Warning,
                    Message::new(report::replicate::NOT_REPLICATED).with_text("problem", problem),
                );
                return;
            }
        };
        if !mismatches.is_empty() {
            match choice {
                None => {
                    window.mismatches = mismatches;
                    self.windows.replicate = Some(window);
                    return;
                }
                Some(JoinChoice::ThinWall) => {
                    let faces = Message::new(report::count::FACES).with("n", mismatches.len());
                    self.messages.notices.post(
                        Severity::Note,
                        Message::new(report::replicate::THIN_WALLS).with_text("faces", faces),
                    );
                }
                Some(_) => {}
            }
        }
        let step = window.step(model, choice);
        self.windows.replicate = None;
        if self.take_step(step) {
            let copies = Message::new(report::count::COPIES).with("n", replica.n_copies);
            let message = if replica.n_shared > 0 {
                Message::new(report::replicate::REPLICATED_SHARED).with_text(
                    "points",
                    Message::new(report::count::POINTS).with("n", replica.n_shared),
                )
            } else {
                Message::new(report::replicate::REPLICATED)
            };
            self.messages.notices.post(
                Severity::Note,
                message
                    .with("mode", window.mode.label())
                    .with_text("copies", copies),
            );
        }
    }

    /// Draws the copies the Replicate window would make as faint lines, the mirror plane or
    /// the polar axis, and the handle of their point.
    pub(super) fn draw_replicate_preview(
        &self,
        painter: &egui::Painter,
        camera: &CameraState,
        rect: egui::Rect,
    ) {
        let (Some(window), Some(document)) = (&self.windows.replicate, &self.document) else {
            return;
        };
        let model = &document.model;
        let screen = |at: DVec3| screen_position(camera, rect, at);
        let ghost = egui::Stroke::new(1.5, SELECTION_COLOUR.gamma_multiply(0.6));
        let curves: Vec<Vec<DVec3>> = window
            .source
            .lines
            .iter()
            .filter_map(|id| model.line(*id))
            .filter_map(|line| {
                let a = model.vertex(line.start)?.world_position;
                let b = model.vertex(line.end)?.world_position;
                Some(sample_line_shape(a, b, &line.shape, 8))
            })
            .collect();
        for mapping in self.replication_of(window).mappings() {
            for curve in &curves {
                let points: Option<Vec<egui::Pos2>> =
                    curve.iter().map(|p| screen(mapping.apply(*p))).collect();
                if let Some(points) = points {
                    painter.add(egui::Shape::line(points, ghost));
                }
            }
        }
        let direction = window.direction.vector();
        let half = self.replicate_tip_length(window.mode);
        match window.mode {
            ReplicateKind::Mirror => {
                self.draw_plane(painter, camera, rect, (window.point, direction, half));
            }
            ReplicateKind::Polar => {
                let ends = [-half, half].map(|along| screen(window.point + direction * along));
                if let [Some(a), Some(b)] = ends {
                    let guide = egui::Stroke::new(1.5 * self.gizmo_scale(), SELECTION_COLOUR);
                    painter.line_segment([a, b], guide);
                }
            }
            ReplicateKind::Linear => {}
        }
        self.draw_guide_handles(painter, camera, rect);
    }
}

/// The faces where the copies would join existing blocks with different cell counts, and
/// the three ways to resolve them; the way clicked, if any.
fn show_mismatches(ui: &mut egui::Ui, mismatches: &[CellMismatch]) -> Option<JoinChoice> {
    /// The most faces listed; more are counted.
    const MAX_LISTED: usize = 4;
    ui.label(
        egui::RichText::new(
            Message::new(labels::replicate::CELLS_DIFFER)
                .with_text(
                    "faces",
                    Message::new(report::count::FACES).with("n", mismatches.len()),
                )
                .resolve(),
        )
        .color(ui.visuals().warn_fg_color),
    );
    let pair = |cells: [u32; 2]| format!("{} × {}", cells[0], cells[1]);
    for mismatch in mismatches.iter().take(MAX_LISTED) {
        ui.label(
            egui::RichText::new(
                Message::new(labels::replicate::MISMATCH_ROW)
                    .with("copy", pair(mismatch.copy_cells))
                    .with("existing", pair(mismatch.existing_cells))
                    .resolve(),
            )
            .small(),
        );
    }
    if mismatches.len() > MAX_LISTED {
        ui.label(
            egui::RichText::new(
                Message::new(labels::replicate::MORE_MISMATCHES)
                    .with("n", mismatches.len() - MAX_LISTED)
                    .resolve(),
            )
            .small()
            .weak(),
        );
    }
    let mut choice = None;
    for (label, hint, way) in [
        (
            labels::replicate::ADAPT_COPY,
            help::replicate::ADAPT_COPY,
            JoinChoice::AdaptCopy,
        ),
        (
            labels::replicate::ADAPT_EXISTING,
            help::replicate::ADAPT_EXISTING,
            JoinChoice::AdaptExisting,
        ),
        (
            labels::replicate::THIN_WALL,
            help::replicate::THIN_WALL,
            JoinChoice::ThinWall,
        ),
    ] {
        if ui.button(text_src::label(label)).help(hint).clicked() {
            choice = Some(way);
        }
    }
    choice
}
