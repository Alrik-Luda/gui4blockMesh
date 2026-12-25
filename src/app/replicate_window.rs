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

use crate::ui::help::HelpHover;
use crate::ui::number_field::NumberField;
use std::collections::BTreeSet;

use glam::DVec3;
use mesh_model::{VertexId, sample_line_shape};

use super::ViewportApp;
use super::side_panel::DockedDialog;
use crate::editing::replicate::{
    CellMismatch, JoinChoice, MergeTarget, ReplicaSource, Replication, axis_of_edge,
    cell_mismatches, commands_to_merge_points, commands_to_merge_within,
    commands_to_remove_original, commands_to_replicate, commands_to_replicate_keeping_apart,
    commands_to_resolve_mismatches, extent_along, full_circle_angle, points_to_keep_apart,
};
use crate::editing::steps::Part;
use crate::selection::{ElementKind, Selection, element_key};
use crate::viewport::camera::{CameraState, DEFAULT_FOCAL_LENGTH_PX};
use crate::viewport::panes::PaneId;
use crate::viewport::scene::SELECTION_COLOUR;
use crate::viewport::screen_position;
use diagnostics::Severity;
use text_src::{LabelId, Message, help, labels, report, status};

/// The merge distance the Merge points window starts with, as a share of the model's size:
/// generous, as the user picked the points to merge.
const MERGE_DISTANCE_SHARE: f64 = 1e-3;

/// Radius of the handles of the plane's or axis's point and tip, in pixels.
const HANDLE_RADIUS_PX: f32 = 7.0;
/// Half the side of the drawn mirror plane, as a share of the model's size.
pub(super) const PLANE_HALF_SHARE: f64 = 0.35;
/// Half the length of the drawn polar axis, as a share of the model's size.
const AXIS_HALF_SHARE: f64 = 0.6;
/// Most copies a pattern makes.
const MAX_COPIES: u32 = 500;

/// Which replication the window sets up.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum ReplicateMode {
    /// One mirror image.
    Mirror,
    /// Copies along a direction.
    Linear,
    /// Copies about an axis.
    Polar,
}

impl ReplicateMode {
    /// Its name.
    fn label(self) -> &'static str {
        match self {
            ReplicateMode::Mirror => text_src::label(labels::tools::MIRROR),
            ReplicateMode::Linear => text_src::label(labels::tools::LINEAR),
            ReplicateMode::Polar => text_src::label(labels::tools::POLAR),
        }
    }
}

/// A direction picked from the world axes, the view, or typed.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum DirectionChoice {
    /// A world axis.
    Axis(usize),
    /// Typed components.
    Typed(DVec3),
}

impl DirectionChoice {
    /// The unit direction (X for a typed zero).
    pub(super) fn vector(self) -> DVec3 {
        match self {
            DirectionChoice::Axis(i) => DVec3::AXES[i],
            DirectionChoice::Typed(v) => v.try_normalize().unwrap_or(DVec3::X),
        }
    }
}

/// A copy of the plane or axis a window is setting ([`ViewportApp::open_guide`]).
#[derive(Clone, Copy, Debug)]
struct GuideView {
    point: DVec3,
    direction: DVec3,
    /// Mirror for a plane, Polar for an axis: sets the tip handle's length.
    mode: ReplicateMode,
    grabbed: Option<ReplicateHandle>,
}

/// The plane or axis a window is setting, to change ([`ViewportApp::open_guide_mut`]).
struct GuideMut<'a> {
    point: &'a mut DVec3,
    direction: &'a mut DirectionChoice,
    grabbed: &'a mut Option<ReplicateHandle>,
    /// The edge an axis came from, for windows that take one.
    axis_edge: Option<&'a mut Option<(VertexId, VertexId)>>,
    /// True if moving the point keeps that edge (Pattern), false if any change drops it
    /// (Revolve).
    is_edge_kept_on_move: bool,
}

/// The Replicate window's state.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct ReplicateWindow {
    /// The replication.
    pub(super) mode: ReplicateMode,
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

/// The two handles of the mirror plane and the polar axis in the view.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum ReplicateHandle {
    /// The point the plane or axis goes through: dragging moves it in the view plane.
    Point,
    /// The tip of the normal or axis arrow: dragging turns the direction.
    Tip,
}

/// The Merge points window's state.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct MergeWindow {
    /// The selected points.
    pub(super) points: Vec<VertexId>,
    /// 0: keep one point where it is (`kept`), 1: the centroid, 2: a typed position,
    /// 3: every pair within the tolerance.
    pub(super) how: usize,
    /// The point kept where it is.
    pub(super) kept: usize,
    /// The typed position (metres).
    pub(super) position: DVec3,
    /// The tolerance (metres).
    pub(super) tolerance: f64,
}

/// Three fields for a position or vector shown in `factor` metres per unit.
pub(super) fn vector_fields(ui: &mut egui::Ui, value: &mut DVec3, factor: f64, unit: &str) {
    ui.horizontal(|ui| {
        for (i, axis) in ["x", "y", "z"].iter().enumerate() {
            ui.label(*axis);
            let mut shown = value[i] / factor;
            if ui
                .add(
                    NumberField::new(&mut shown)
                        .speed(0.01)
                        .max_decimals(6)
                        .suffix(format!(" {unit}"))
                        .length(),
                )
                .changed()
            {
                value[i] = shown * factor;
            }
        }
    });
}

/// The direction row: X, Y, Z or typed, and with `picking` a button that makes the next
/// click in the view pick it (an edge or a reference axis); `picking` is true while armed.
pub(super) fn direction_row(
    ui: &mut egui::Ui,
    label: &str,
    direction: &mut DirectionChoice,
    picking: Option<&mut bool>,
) {
    ui.horizontal(|ui| {
        ui.label(label);
        let is_picking = picking.as_deref().copied().unwrap_or(false);
        let mut stop_picking = false;
        for (i, name) in ["X", "Y", "Z"].iter().enumerate() {
            if ui
                .selectable_label(!is_picking && *direction == DirectionChoice::Axis(i), *name)
                .clicked()
            {
                *direction = DirectionChoice::Axis(i);
                stop_picking = true;
            }
        }
        let is_typed = matches!(direction, DirectionChoice::Typed(_));
        if ui
            .selectable_label(
                !is_picking && is_typed,
                text_src::label(labels::common::TYPED),
            )
            .clicked()
        {
            if !is_typed {
                *direction = DirectionChoice::Typed(direction.vector());
            }
            stop_picking = true;
        }
        if let Some(picking) = picking {
            if ui
                .selectable_label(*picking, text_src::label(labels::replicate::PICK_AXIS))
                .help(help::replicate::PICK_AXIS)
                .clicked()
            {
                *picking = !*picking;
            } else if stop_picking {
                *picking = false;
            }
        }
    });
    if let DirectionChoice::Typed(vector) = direction {
        vector_fields(ui, vector, 1.0, "");
    }
}

/// The axis an axis dialog (Pattern's polar mode, Revolve) sets, for [`axis_rows`].
pub(super) struct AxisRows<'a> {
    /// A point of the axis (metres).
    pub(super) point: &'a mut DVec3,
    /// Its direction.
    pub(super) direction: &'a mut DirectionChoice,
    /// The edge the axis came from, if any.
    pub(super) axis_edge: &'a mut Option<(VertexId, VertexId)>,
    /// True while the next click in the view picks the axis.
    pub(super) is_picking: &'a mut bool,
    /// True if moving the point keeps the edge note (Pattern), false if any change drops
    /// it (Revolve).
    pub(super) is_edge_kept_on_move: bool,
}

/// The axis rows Pattern's polar mode and Revolve share: where the axis came from, its
/// direction (X, Y, Z, typed or picked in the view), and the point it runs through (at the
/// pivot or typed).
pub(super) fn axis_rows(
    ui: &mut egui::Ui,
    axis: AxisRows<'_>,
    pivot: Option<DVec3>,
    factor: f64,
    unit: &str,
) {
    if axis.axis_edge.is_some() {
        ui.label(
            egui::RichText::new(text_src::label(labels::replicate::AXIS_FROM_PICKED_EDGE))
                .small()
                .weak(),
        );
    }
    let (direction_before, point_before) = (*axis.direction, *axis.point);
    direction_row(
        ui,
        text_src::label(labels::replicate::AXIS),
        axis.direction,
        Some(&mut *axis.is_picking),
    );
    if *axis.is_picking {
        ui.label(
            egui::RichText::new(text_src::label(labels::replicate::PICK_AXIS_HINT))
                .small()
                .weak(),
        );
    }
    ui.horizontal(|ui| {
        ui.label(text_src::label(labels::replicate::AXIS_THROUGH));
        if ui
            .add_enabled(
                pivot.is_some(),
                egui::Button::new(text_src::label(labels::common::AT_PIVOT)),
            )
            .help(help::replicate::DIRECTION_HANDLE)
            .clicked()
            && let Some(pivot) = pivot
        {
            *axis.point = pivot;
        }
    });
    vector_fields(ui, axis.point, factor, unit);
    let is_moved = *axis.point != point_before && !axis.is_edge_kept_on_move;
    if *axis.direction != direction_before || is_moved {
        *axis.axis_edge = None;
    }
}

/// The turn an axis dialog sets, for [`turn_rows`]: Pattern's polar copies or Revolve's
/// segments, each `angle_deg` on from the one before.
pub(super) struct TurnRows<'a> {
    /// All the way round: the instances share the circle evenly.
    pub(super) is_full_rotation: &'a mut bool,
    /// The angle from one instance to the next (degrees), when not all the way round.
    pub(super) angle_deg: &'a mut f64,
    /// How many copies or segments.
    pub(super) count: u32,
    /// The angle the full rotation gives each instance (degrees), which the fields start
    /// from when it is switched off.
    pub(super) full_angle_deg: f64,
    /// The largest angle from one instance to the next (degrees).
    pub(super) max_angle_deg: f64,
    /// "Angle between copies" or between segments.
    pub(super) between: LabelId,
    /// "Angle between original and last copy" or segment.
    pub(super) to_last: LabelId,
}

/// The "Full rotation" row Pattern's polar mode and Revolve share, and with it off two
/// linked fields: the angle from one instance to the next and from the original to the last
/// (that times the count); changing either changes the other.
pub(super) fn turn_rows(ui: &mut egui::Ui, turn: TurnRows<'_>) {
    let was_full = *turn.is_full_rotation;
    ui.horizontal(|ui| {
        ui.label(text_src::label(labels::replicate::FULL_ROTATION))
            .help(help::replicate::FULL_ROTATION);
        ui.checkbox(turn.is_full_rotation, "")
            .help(help::replicate::FULL_ROTATION);
    });
    if *turn.is_full_rotation {
        return;
    }
    if was_full {
        *turn.angle_deg = turn.full_angle_deg;
    }
    let limit = turn.max_angle_deg;
    ui.horizontal(|ui| {
        ui.label(text_src::label(turn.between))
            .help(help::replicate::ANGLE_BETWEEN);
        ui.add(
            NumberField::new(&mut *turn.angle_deg)
                .range(-limit..=limit)
                .speed(0.5)
                .suffix("°"),
        );
    });
    let count = f64::from(turn.count.max(1));
    let mut to_last = *turn.angle_deg * count;
    ui.horizontal(|ui| {
        ui.label(text_src::label(turn.to_last))
            .help(help::replicate::ANGLE_TO_LAST);
        if ui
            .add(
                NumberField::new(&mut to_last)
                    .range(-limit * count..=limit * count)
                    .speed(0.5)
                    .suffix("°"),
            )
            .changed()
        {
            *turn.angle_deg = to_last / count;
        }
    });
}

impl ViewportApp {
    /// True while Pattern's polar mode or Revolve waits for a click that picks its axis.
    pub(super) fn is_picking_pattern_axis(&self) -> bool {
        if let Some(window) = &self.revolve_window {
            return window.is_picking_axis;
        }
        self.replicate_window
            .as_ref()
            .is_some_and(|w| w.mode == ReplicateMode::Polar && w.is_picking_axis)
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
            let name = self.hovered_reference.as_ref()?;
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
            self.notices.post(
                Severity::Note,
                Message::new(report::replicate::PICK_AN_AXIS),
            );
            return;
        };
        let reference = (hovered.is_none())
            .then(|| self.hovered_reference.clone())
            .flatten();
        if let Some(window) = &mut self.revolve_window {
            window.point = point;
            window.direction = DirectionChoice::Typed(direction);
            window.axis_edge = edge;
            window.axis_reference = reference;
            window.is_picking_axis = false;
        } else if let Some(window) = &mut self.replicate_window {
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
    pub(super) fn open_replicate_window(&mut self, mode: ReplicateMode) {
        let Some(document) = &self.document else {
            return;
        };
        let lines = self.selection.explicit(ElementKind::Line);
        let mut axis_edge = None;
        let mut points: BTreeSet<VertexId> = self.selection.points().clone();
        if mode == ReplicateMode::Polar
            && let [line] = lines.iter().collect::<Vec<_>>().as_slice()
            && let [a, b] = line.as_slice()
        {
            let others: BTreeSet<VertexId> =
                [ElementKind::Point, ElementKind::Face, ElementKind::Block]
                    .iter()
                    .flat_map(|kind| self.selection.explicit(*kind).iter().flatten().copied())
                    .collect();
            if !others.is_empty() {
                axis_edge = Some((*a, *b));
                points = others;
            }
        }
        let source = ReplicaSource::of(&document.model, &points);
        if source.is_empty() {
            self.notices.post(
                Severity::Note,
                Message::new(report::replicate::SELECT_TO_REPLICATE),
            );
            return;
        }
        let axis_line = axis_edge.and_then(|(a, b)| document.model.find_line_between(a, b));
        let mut picked = Vec::new();
        if self.has_step_tree {
            let Some(parts) = self.picked_parts() else {
                return;
            };
            picked = parts;
            picked.retain(|part| axis_line.is_none_or(|line| *part != Part::Line(line)));
        }
        let Some(document) = &self.document else {
            return;
        };
        let pivot = self.resting_pivot().unwrap_or(DVec3::ZERO);
        let mut window = ReplicateWindow {
            mode,
            source,
            picked,
            point: pivot,
            direction: DirectionChoice::Axis(if mode == ReplicateMode::Polar { 2 } else { 0 }),
            removes_original: false,
            copies: if mode == ReplicateMode::Polar { 3 } else { 2 },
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
        self.replicate_window = Some(window);
    }

    /// True if a tool's dialog is open ([`DockedDialog::is_tool`]).
    pub(super) fn has_tool_window(&self) -> bool {
        DockedDialog::ALL
            .into_iter()
            .any(|dialog| dialog.is_tool() && self.is_dialog_open(dialog))
    }

    /// Closes the element editors and the tools' dialogs, so one opens at a time.
    pub(super) fn close_tool_windows(&mut self) {
        self.block_window = None;
        self.edge_window = None;
        self.face_window = None;
        for dialog in DockedDialog::ALL.into_iter().filter(|d| d.is_tool()) {
            self.close_dialog(dialog);
        }
    }

    /// The replication the window describes.
    fn replication_of(&self, window: &ReplicateWindow) -> Replication {
        let direction = window.direction.vector();
        match window.mode {
            ReplicateMode::Mirror => Replication::Mirror {
                point: window.point,
                normal: direction,
            },
            ReplicateMode::Linear => Replication::Linear {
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
            ReplicateMode::Polar => Replication::Polar {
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
        let Some(mut window) = self.replicate_window.clone() else {
            return;
        };
        let before = window.clone();
        let mut choice = None;
        let unit = self.unit_label();
        let factor = self.metres_per_unit();
        let pivot = self.resting_pivot();
        let n_source = (window.source.blocks.len(), window.source.points.len());
        let (mut is_open, mut is_applied, mut is_cancelled) = (true, false, false);
        super::side_panel::dialog_frame(
            ctx,
            dock,
            text_src::label(labels::tools::PATTERN),
            egui::Id::new("replicate_window"),
            &mut is_open,
            egui::Align2::RIGHT_BOTTOM,
            |ui| {
                crate::ui::help::window_area(ui, text_src::help::replicate::WINDOW);
                ui.horizontal(|ui| {
                    for mode in [
                        ReplicateMode::Mirror,
                        ReplicateMode::Linear,
                        ReplicateMode::Polar,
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
                let point_rows = |ui: &mut egui::Ui, window: &mut ReplicateWindow, what: &str| {
                    ui.horizontal(|ui| {
                        ui.label(what);
                        if ui
                            .add_enabled(
                                pivot.is_some(),
                                egui::Button::new(text_src::label(labels::common::AT_PIVOT)),
                            )
                            .help(help::replicate::DIRECTION_HANDLE)
                            .clicked()
                            && let Some(pivot) = pivot
                        {
                            window.point = pivot;
                        }
                    });
                    vector_fields(ui, &mut window.point, factor, &unit);
                };
                match window.mode {
                    ReplicateMode::Mirror => {
                        direction_row(
                            ui,
                            text_src::label(labels::replicate::PLANE_NORMAL),
                            &mut window.direction,
                            None,
                        );
                        point_rows(
                            ui,
                            &mut window,
                            text_src::label(labels::replicate::PLANE_THROUGH),
                        );
                        ui.checkbox(
                            &mut window.removes_original,
                            text_src::label(labels::replicate::REMOVE_ORIGINAL),
                        );
                    }
                    ReplicateMode::Linear => {
                        direction_row(
                            ui,
                            text_src::label(labels::replicate::DIRECTION),
                            &mut window.direction,
                            None,
                        );
                        ui.horizontal(|ui| {
                            ui.label(text_src::label(labels::replicate::COPIES));
                            ui.add(NumberField::new(&mut window.copies).range(1..=MAX_COPIES));
                        });
                        ui.checkbox(
                            &mut window.is_one_instance,
                            text_src::label(labels::replicate::ONE_INSTANCE_APART),
                        )
                        .help(help::replicate::ONE_INSTANCE);
                        if !window.is_one_instance {
                            ui.horizontal(|ui| {
                                ui.label(text_src::label(labels::replicate::SPACING));
                                let mut shown = window.spacing / factor;
                                if ui
                                    .add(
                                        NumberField::new(&mut shown)
                                            .speed(0.01)
                                            .max_decimals(6)
                                            .suffix(format!(" {unit}"))
                                            .length(),
                                    )
                                    .changed()
                                {
                                    window.spacing = shown * factor;
                                }
                            });
                        }
                    }
                    ReplicateMode::Polar => {
                        axis_rows(
                            ui,
                            AxisRows {
                                point: &mut window.point,
                                direction: &mut window.direction,
                                axis_edge: &mut window.axis_edge,
                                is_picking: &mut window.is_picking_axis,
                                is_edge_kept_on_move: true,
                            },
                            pivot,
                            factor,
                            &unit,
                        );
                        ui.horizontal(|ui| {
                            ui.label(text_src::label(labels::replicate::COPIES));
                            ui.add(NumberField::new(&mut window.copies).range(1..=MAX_COPIES));
                        });
                        turn_rows(
                            ui,
                            TurnRows {
                                is_full_rotation: &mut window.is_full_rotation,
                                angle_deg: &mut window.angle_deg,
                                count: window.copies,
                                full_angle_deg: full_circle_angle(window.copies).to_degrees(),
                                max_angle_deg: 360.0,
                                between: labels::replicate::ANGLE_BETWEEN_COPIES,
                                to_last: labels::replicate::ANGLE_TO_LAST_COPY,
                            },
                        );
                    }
                }
                if window.mismatches.is_empty() {
                    ui.horizontal(|ui| {
                        is_applied = ui.button(text_src::label(labels::common::APPLY)).clicked();
                        is_cancelled = ui.button(text_src::label(labels::common::CANCEL)).clicked();
                    });
                } else {
                    choice = show_mismatches(ui, &window.mismatches);
                    if choice.is_none()
                        && ui.button(text_src::label(labels::common::CANCEL)).clicked()
                    {
                        // Back to the settings.
                        window.mismatches.clear();
                    }
                }
            },
        );
        if !is_open || is_cancelled {
            self.replicate_window = None;
            return;
        }
        // A changed setting makes the found mismatches stale.
        let mut settings = before.clone();
        settings.mismatches = window.mismatches.clone();
        settings.grabbed = window.grabbed;
        if settings != window {
            window.mismatches.clear();
        }
        self.replicate_window = Some(window);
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
        let (Some(window), Some(document)) = (self.replicate_window.clone(), &self.document) else {
            return;
        };
        let replication = self.replication_of(&window);
        let tolerance = self.shared_position_tolerance();
        let model = &document.model;
        // What is left of the source after an undo or redo while the window was open.
        let mut window = window;
        window.source = ReplicaSource::of(model, &window.source.points);
        if window.source.is_empty() {
            self.replicate_window = None;
            self.notices.post(
                Severity::Note,
                Message::new(report::replicate::REPLICATE_SOURCE_GONE),
            );
            return;
        }
        let mut replica =
            match commands_to_replicate(model, &window.source, &replication, tolerance) {
                Ok(replica) => replica,
                Err(problem) => {
                    self.notices.post(
                        Severity::Warning,
                        Message::new(report::replicate::NOT_REPLICATED)
                            .with_text("problem", problem),
                    );
                    return;
                }
            };
        let mut after = model.clone();
        if crate::editing::apply_to_scratch(&mut after, &replica.commands).is_ok() {
            let mismatches = cell_mismatches(&after, &replica.blocks);
            if !mismatches.is_empty() {
                let resolved = match choice {
                    None => {
                        window.mismatches = mismatches;
                        self.replicate_window = Some(window);
                        return;
                    }
                    Some(JoinChoice::ThinWall) => {
                        let apart = points_to_keep_apart(&after, &replica.blocks, &mismatches);
                        commands_to_replicate_keeping_apart(
                            model,
                            &window.source,
                            &replication,
                            tolerance,
                            &apart,
                        )
                        .map(|walled| {
                            replica = walled;
                        })
                    }
                    Some(choice) => commands_to_resolve_mismatches(&after, &replica.blocks, choice)
                        .map(|fix| replica.commands.extend(fix)),
                };
                if let Err(problem) = resolved {
                    self.notices.post(
                        Severity::Warning,
                        Message::new(report::replicate::NOT_REPLICATED)
                            .with_text("problem", problem),
                    );
                    return;
                }
                if choice == Some(JoinChoice::ThinWall) {
                    self.notices.post(
                        Severity::Note,
                        Message::new(report::replicate::THIN_WALLS).with_text(
                            "faces",
                            Message::new(report::count::FACES).with("n", mismatches.len()),
                        ),
                    );
                }
            }
        }
        if window.mode == ReplicateMode::Mirror && window.removes_original {
            let mut after = model.clone();
            if crate::editing::apply_to_scratch(&mut after, &replica.commands).is_ok() {
                let removal = commands_to_remove_original(&after, &window.source, &replica);
                replica.commands.extend(removal);
            }
        }
        let mut selection = Selection::default();
        if replica.blocks.is_empty() {
            let points: Vec<Vec<VertexId>> = replica.points.iter().map(|p| vec![*p]).collect();
            selection.replace_all(ElementKind::Point, &points);
        } else {
            let keys: Vec<Vec<VertexId>> = replica.blocks.iter().map(|b| element_key(b)).collect();
            selection.replace_all(ElementKind::Block, &keys);
        }
        let label = Message::new(status::step::REPLICATE)
            .with("family", text_src::label(labels::tools::PATTERN))
            .with("mode", window.mode.label().to_lowercase());
        self.replicate_window = None;
        let is_done = if self.has_step_tree {
            let step = window.step(model, choice);
            self.take_step(step)
        } else {
            self.apply_edit_selecting(label, replica.commands, selection)
        };
        if is_done {
            let copies = Message::new(report::count::COPIES).with("n", replica.n_copies);
            let message = if replica.n_shared > 0 {
                Message::new(report::replicate::REPLICATED_SHARED).with_text(
                    "points",
                    Message::new(report::count::POINTS).with("n", replica.n_shared),
                )
            } else {
                Message::new(report::replicate::REPLICATED)
            };
            self.notices.post(
                Severity::Note,
                message
                    .with("mode", window.mode.label())
                    .with_text("copies", copies),
            );
        }
    }

    /// How far the tip handle sits from the point: a share of the model's size.
    pub(super) fn replicate_tip_length(&self, mode: ReplicateMode) -> f64 {
        let size = self
            .scene
            .bounds()
            .map_or(1.0, |(min, max)| (max - min).length().max(1e-6));
        size * match mode {
            ReplicateMode::Polar => AXIS_HALF_SHARE,
            _ => PLANE_HALF_SHARE,
        }
    }

    /// The plane or axis being set, in whichever window sets one: Split (a plane), Revolve
    /// (an axis) or Pattern (Mirror's plane, Polar's axis; Linear has none). The one place
    /// that knows which window holds the guide.
    fn open_guide(&self) -> Option<GuideView> {
        if let Some(window) = &self.split_window {
            return Some(GuideView {
                point: window.point,
                direction: window.direction.vector(),
                mode: ReplicateMode::Mirror,
                grabbed: window.grabbed,
            });
        }
        if let Some(window) = &self.revolve_window {
            return Some(GuideView {
                point: window.point,
                direction: window.direction.vector(),
                mode: ReplicateMode::Polar,
                grabbed: window.grabbed,
            });
        }
        let window = self.replicate_window.as_ref()?;
        (window.mode != ReplicateMode::Linear).then(|| GuideView {
            point: window.point,
            direction: window.direction.vector(),
            mode: window.mode,
            grabbed: window.grabbed,
        })
    }

    /// The guide of [`Self::open_guide`], to change.
    fn open_guide_mut(&mut self) -> Option<GuideMut<'_>> {
        if let Some(window) = &mut self.split_window {
            return Some(GuideMut {
                point: &mut window.point,
                direction: &mut window.direction,
                grabbed: &mut window.grabbed,
                axis_edge: None,
                is_edge_kept_on_move: false,
            });
        }
        if let Some(window) = &mut self.revolve_window {
            return Some(GuideMut {
                point: &mut window.point,
                direction: &mut window.direction,
                grabbed: &mut window.grabbed,
                axis_edge: Some(&mut window.axis_edge),
                is_edge_kept_on_move: false,
            });
        }
        let window = self.replicate_window.as_mut()?;
        if window.mode == ReplicateMode::Linear {
            return None;
        }
        Some(GuideMut {
            point: &mut window.point,
            direction: &mut window.direction,
            grabbed: &mut window.grabbed,
            axis_edge: Some(&mut window.axis_edge),
            is_edge_kept_on_move: true,
        })
    }

    /// The open guide: its point, its unit direction and the length of its tip handle.
    fn active_guide(&self) -> Option<(DVec3, DVec3, f64)> {
        let guide = self.open_guide()?;
        let length = self.replicate_tip_length(guide.mode);
        Some((guide.point, guide.direction, length))
    }

    /// The handle of the guide being dragged.
    fn guide_grabbed(&self) -> Option<ReplicateHandle> {
        self.open_guide()?.grabbed
    }

    /// Sets the handle of the guide being dragged.
    fn set_guide_grabbed(&mut self, grabbed: Option<ReplicateHandle>) {
        if let Some(guide) = self.open_guide_mut() {
            *guide.grabbed = grabbed;
        }
    }

    /// Moves the guide's point by `delta` or points it along `direction`; the edge an axis
    /// came from is forgotten once the axis no longer lies along it.
    fn change_guide(&mut self, delta: DVec3, direction: Option<DVec3>) {
        let Some(guide) = self.open_guide_mut() else {
            return;
        };
        *guide.point += delta;
        if let Some(direction) = direction {
            *guide.direction = DirectionChoice::Typed(direction);
        }
        if let Some(edge) = guide.axis_edge
            && (direction.is_some() || !guide.is_edge_kept_on_move)
        {
            *edge = None;
        }
    }

    /// The world positions of the point handle and the tip handle of the plane or axis being
    /// set; `None` without one (no window, or a linear pattern).
    pub(super) fn replicate_handles(&self) -> Option<(DVec3, DVec3)> {
        let (point, direction, length) = self.active_guide()?;
        Some((point, point + direction * length))
    }

    /// A drag of a handle of the plane or axis in `pane`: the point handle moves the point
    /// in the view plane, the tip handle turns the direction toward where it is dragged.
    /// True while a handle takes the left button.
    pub(super) fn handle_replicate_drag(
        &mut self,
        pane: PaneId,
        response: &egui::Response,
    ) -> bool {
        let camera = *self.panes.camera(pane);
        let Some((point, tip)) = self.replicate_handles() else {
            return false;
        };
        let rect = response.rect;
        let screen = |at: DVec3| screen_position(&camera, rect, at);
        let grab_radius = HANDLE_RADIUS_PX * self.gizmo_scale() + 3.0;
        if response.drag_started_by(egui::PointerButton::Primary) {
            let origin = response.ctx.input(|i| i.pointer.press_origin());
            let near = |at: DVec3| {
                origin
                    .zip(screen(at))
                    .is_some_and(|(o, s)| o.distance(s) <= grab_radius)
            };
            let grabbed = if near(tip) {
                Some(ReplicateHandle::Tip)
            } else if near(point) {
                Some(ReplicateHandle::Point)
            } else {
                None
            };
            self.set_guide_grabbed(grabbed);
        }
        let Some(grabbed) = self.guide_grabbed() else {
            return false;
        };
        if !response.dragged_by(egui::PointerButton::Primary) {
            self.set_guide_grabbed(None);
            return true;
        }
        let delta = response.drag_delta();
        let basis = camera.compute_basis();
        let metres_per_px_at = |at: DVec3| {
            let depth = match camera.projection {
                crate::viewport::camera::Projection::Orthographic => camera.distance,
                crate::viewport::camera::Projection::Perspective => (at
                    - camera.compute_eye_position())
                .dot(basis.forward)
                .max(1e-9),
            };
            depth / DEFAULT_FOCAL_LENGTH_PX
        };
        let shift = |at: DVec3| {
            (basis.right * f64::from(delta.x) - basis.up * f64::from(delta.y))
                * metres_per_px_at(at)
        };
        match grabbed {
            ReplicateHandle::Point => self.change_guide(shift(point), None),
            ReplicateHandle::Tip => {
                if let Some(direction) = (tip + shift(tip) - point).try_normalize() {
                    self.change_guide(DVec3::ZERO, Some(direction));
                }
            }
        }
        true
    }

    /// Draws the copies the Replicate window would make as faint lines, the mirror plane or
    /// the polar axis, and the handle of their point.
    pub(super) fn draw_replicate_preview(
        &self,
        painter: &egui::Painter,
        camera: &CameraState,
        rect: egui::Rect,
    ) {
        let (Some(window), Some(document)) = (&self.replicate_window, &self.document) else {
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
        let size = self
            .scene
            .bounds()
            .map_or(1.0, |(min, max)| (max - min).length().max(1e-6));
        let direction = window.direction.vector();
        let guide = egui::Stroke::new(1.5 * self.gizmo_scale(), SELECTION_COLOUR);
        match window.mode {
            ReplicateMode::Mirror => {
                let u = direction.any_orthonormal_vector();
                let v = direction.cross(u);
                let half = size * PLANE_HALF_SHARE;
                let corners: Option<Vec<egui::Pos2>> =
                    [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)]
                        .iter()
                        .map(|(a, b)| screen(window.point + (u * *a + v * *b) * half))
                        .collect();
                if let Some(corners) = corners {
                    painter.add(egui::Shape::convex_polygon(
                        corners,
                        SELECTION_COLOUR.gamma_multiply(0.12),
                        guide,
                    ));
                }
            }
            ReplicateMode::Polar => {
                let half = size * AXIS_HALF_SHARE;
                if let (Some(a), Some(b)) = (
                    screen(window.point - direction * half),
                    screen(window.point + direction * half),
                ) {
                    painter.line_segment([a, b], guide);
                }
            }
            ReplicateMode::Linear => {}
        }
        self.draw_guide_handles(painter, camera, rect);
    }

    /// Draws the guide's arrow with its round point handle and square tip handle.
    pub(super) fn draw_guide_handles(
        &self,
        painter: &egui::Painter,
        camera: &CameraState,
        rect: egui::Rect,
    ) {
        let screen = |at: DVec3| screen_position(camera, rect, at);
        let guide = egui::Stroke::new(1.5 * self.gizmo_scale(), SELECTION_COLOUR);
        if let Some((point, tip)) = self.replicate_handles()
            && let (Some(at), Some(tip_at)) = (screen(point), screen(tip))
        {
            let radius = HANDLE_RADIUS_PX * self.gizmo_scale();
            painter.line_segment([at, tip_at], guide);
            painter.circle_filled(at, radius, SELECTION_COLOUR.gamma_multiply(0.5));
            painter.circle_stroke(at, radius, egui::Stroke::new(1.5, SELECTION_COLOUR));
            let tip_size = egui::Vec2::splat(radius * 1.6);
            painter.rect_filled(
                egui::Rect::from_center_size(tip_at, tip_size),
                2.0,
                SELECTION_COLOUR,
            );
        }
    }

    /// Draws a square of half side `half` on the plane through `point` with normal `normal`.
    pub(super) fn draw_plane(
        &self,
        painter: &egui::Painter,
        camera: &CameraState,
        rect: egui::Rect,
        (point, normal, half): (DVec3, DVec3, f64),
    ) {
        let screen = |at: DVec3| screen_position(camera, rect, at);
        let u = normal.any_orthonormal_vector();
        let v = normal.cross(u);
        let corners: Option<Vec<egui::Pos2>> = [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)]
            .iter()
            .map(|(a, b)| screen(point + (u * *a + v * *b) * half))
            .collect();
        if let Some(corners) = corners {
            painter.add(egui::Shape::convex_polygon(
                corners,
                SELECTION_COLOUR.gamma_multiply(0.12),
                egui::Stroke::new(1.5 * self.gizmo_scale(), SELECTION_COLOUR),
            ));
        }
    }

    /// Mesh > Merge points…: opens the window on the selected points (two or more).
    pub(super) fn open_merge_window(&mut self) {
        let Some(document) = &self.document else {
            return;
        };
        let points: Vec<VertexId> = self.selection.points().iter().copied().collect();
        if points.len() < 2 {
            self.notices.post(
                Severity::Note,
                Message::new(report::replicate::SELECT_POINTS_TO_MERGE),
            );
            return;
        }
        let position = points
            .iter()
            .filter_map(|p| document.model.vertex(*p))
            .map(|v| v.world_position)
            .sum::<DVec3>()
            / points.len() as f64;
        let tolerance = self
            .document
            .as_ref()
            .map_or(1.0, |document| mesh_model::model_scale(&document.model))
            * MERGE_DISTANCE_SHARE;
        self.close_tool_windows();
        self.merge_window = Some(MergeWindow {
            points,
            how: 0,
            kept: 0,
            position,
            tolerance,
        });
    }

    /// The Merge points window.
    pub(super) fn show_merge_window(&mut self, ctx: &egui::Context, dock: Option<&mut egui::Ui>) {
        let (Some(mut window), Some(document)) = (self.merge_window.clone(), &self.document) else {
            return;
        };
        let unit = self.unit_label();
        let factor = self.metres_per_unit();
        let label_of = |id: VertexId| {
            crate::viewport::scene::point_label(
                id,
                document.model.vertex(id).and_then(|v| v.name.as_deref()),
            )
        };
        let (mut is_open, mut is_applied, mut is_cancelled) = (true, false, false);
        super::side_panel::dialog_frame(
            ctx,
            dock,
            text_src::label(labels::replicate::MERGE_POINTS),
            egui::Id::new("merge_window"),
            &mut is_open,
            egui::Align2::RIGHT_BOTTOM,
            |ui| {
                crate::ui::help::window_area(ui, text_src::help::merge_points::WINDOW);
                ui.label(
                    egui::RichText::new(
                        Message::new(status::window::merge::SELECTED)
                            .with_text(
                                "points",
                                Message::new(report::count::POINTS).with("n", window.points.len()),
                            )
                            .resolve(),
                    )
                    .small()
                    .weak(),
                );
                ui.radio_value(
                    &mut window.how,
                    0,
                    text_src::label(labels::replicate::INTO_ONE_OF_THEM_WHERE),
                );
                if window.how == 0 {
                    egui::ComboBox::from_id_salt("merge_kept")
                        .selected_text(label_of(window.points[window.kept]))
                        .show_ui(ui, |ui| {
                            for (i, id) in window.points.iter().enumerate() {
                                ui.selectable_value(&mut window.kept, i, label_of(*id));
                            }
                        });
                }
                ui.radio_value(
                    &mut window.how,
                    1,
                    text_src::label(labels::replicate::INTO_ONE_IN_THEIR_MIDDLE),
                );
                ui.radio_value(
                    &mut window.how,
                    2,
                    text_src::label(labels::replicate::INTO_ONE_AT_POSITION),
                );
                if window.how == 2 {
                    vector_fields(ui, &mut window.position, factor, &unit);
                }
                ui.radio_value(
                    &mut window.how,
                    3,
                    text_src::label(labels::replicate::ONLY_THOSE_CLOSER_THAN),
                );
                if window.how == 3 {
                    let mut shown = window.tolerance / factor;
                    if ui
                        .add(
                            NumberField::new(&mut shown)
                                .range(0.0..=f64::MAX)
                                .speed(0.001)
                                .max_decimals(9)
                                .suffix(format!(" {unit}"))
                                .length(),
                        )
                        .changed()
                    {
                        window.tolerance = shown * factor;
                    }
                }
                ui.horizontal(|ui| {
                    is_applied = ui.button(text_src::label(labels::common::APPLY)).clicked();
                    is_cancelled = ui.button(text_src::label(labels::common::CANCEL)).clicked();
                });
            },
        );
        if !is_open || is_cancelled {
            self.merge_window = None;
            return;
        }
        self.merge_window = Some(window);
        if is_applied {
            self.apply_merge_window();
        }
    }

    /// Applies the Merge points window as one undo step; the kept points stay selected.
    pub(super) fn apply_merge_window(&mut self) {
        let (Some(window), Some(document)) = (self.merge_window.clone(), &self.document) else {
            return;
        };
        let model = &document.model;
        if window.points.iter().any(|p| model.vertex(*p).is_none()) {
            self.merge_window = None;
            self.notices.post(
                Severity::Note,
                Message::new(report::replicate::MERGE_POINTS_GONE),
            );
            return;
        }
        let result = if window.how == 3 {
            let scope: BTreeSet<VertexId> = window.points.iter().copied().collect();
            commands_to_merge_within(model, &scope, window.tolerance)
        } else {
            let mut order = window.points.clone();
            let kept = order.remove(window.kept.min(order.len() - 1));
            order.insert(0, kept);
            let target = match window.how {
                1 => MergeTarget::Centroid,
                2 => MergeTarget::At(window.position),
                _ => MergeTarget::First,
            };
            commands_to_merge_points(model, &order, target)
        };
        let merge = match result {
            Ok(merge) => merge,
            Err(problem) => {
                self.notices.post(
                    Severity::Warning,
                    Message::new(report::replicate::NOT_MERGED).with_text("problem", problem),
                );
                return;
            }
        };
        self.merge_window = None;
        if merge.n_merged == 0 {
            self.notices.post(
                Severity::Note,
                Message::new(report::replicate::NOTHING_TO_MERGE),
            );
            return;
        }
        let mut selection = Selection::default();
        let kept: Vec<Vec<VertexId>> = merge.kept.iter().map(|p| vec![*p]).collect();
        selection.replace_all(ElementKind::Point, &kept);
        let is_done = if self.has_step_tree {
            self.take_step(window.step())
        } else {
            self.apply_edit_selecting(
                Message::new(status::step::MERGE_POINTS),
                merge.commands,
                selection,
            )
        };
        if is_done {
            self.notices.post(
                Severity::Note,
                Message::new(report::replicate::POINTS_MERGED).with_text(
                    "points",
                    Message::new(report::count::POINTS).with("n", merge.n_merged),
                ),
            );
        }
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
