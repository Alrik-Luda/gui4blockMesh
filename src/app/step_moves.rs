//! Move, Rotate, Scale and Delete as steps of the step tree: the steps the tools take while
//! the tree is on, and the rows their dialog shows.
//!
//! What is dragged or typed in the tool, or typed as a position in the Element section, goes
//! into the last step of the same kind on the same picks, or becomes a new one
//! ([`StepTree::step_to_extend`]). A value typed with a variable keeps it; a point that was
//! snapped onto another one stays on it.

use std::collections::{BTreeMap, BTreeSet};

use diagnostics::Severity;
use glam::{DMat3, DVec3};
use mesh_model::{BlockMeshModel, VertexId, same_position_tolerance};
use text_src::numbers::field_text;
use text_src::{Message, ReportId, help, labels, report};

use super::ViewportApp;
use super::element_section::Edit;
use super::transform::{Placement, SnapMark};
use crate::editing::merge::commands_to_merge_coincident;
use crate::editing::step_adjustments::Adjustment;
use crate::editing::step_builds::{Build, MergeInto};
use crate::editing::step_changes::{Change, MoveAlong, StepPivot, Transform, middle_of};
use crate::editing::steps::{
    Part, Step, StepAction, StepOutcome, StepTree, StepValue, picks_text, plan_steps,
};
use crate::editing::{Axis, PointMap, TransformConstraint};
use crate::selection::{ElementKind, element_key};
use crate::ui::help::HelpHover;
use crate::ui::number_field::{FieldInput, FieldUnit, typed_number};
use crate::viewport::gizmos::axes::axis_colour;
use crate::viewport::scene::point_label;

/// The names of the axes.
const AXIS_NAMES: [&str; 3] = ["x", "y", "z"];
/// The width of a value's field, in points.
const FIELD_WIDTH: f32 = 72.0;
/// The width of a coordinate of the pivot, so that three fit beside each other.
const PIVOT_WIDTH: f32 = 48.0;
/// The share of a move that is no more than rounding.
const ROUNDING: f64 = 1e-12;
/// The digits an angle that was dragged keeps after the point, in degrees: a turn snapped to
/// 15° is not off by rounding.
const ANGLE_DECIMALS: f64 = 1e9;

/// A value typed in the dialog of a transform step.
pub(super) enum TypedChange {
    /// How far a move goes along an axis, or where to (true).
    Distance(usize, FieldInput, bool),
    /// Whether a move goes by a distance (false) or to a coordinate along an axis.
    IsToPlace(usize, bool),
    /// The angle of a turn.
    Angle(FieldInput),
    /// The factor of a scale along an axis.
    Factor(usize, FieldInput),
    /// A coordinate of a fixed pivot.
    Pivot(usize, FieldInput),
    /// A turn about an axis the step does not turn about, in the tool's dialog.
    Turn(DVec3, StepValue),
    /// Whether the points are anchored.
    Anchored(bool),
}

/// `input` as a step keeps it, `unit` being what one unit of the field stands for.
pub(super) fn step_value(input: &FieldInput, unit: f64) -> StepValue {
    StepValue {
        value: input.value() * unit,
        expression: input.expression().map(str::to_string),
    }
}

/// No move along an axis.
fn stays() -> MoveAlong {
    MoveAlong::By(StepValue::number(0.0))
}

/// `value` as the texts show it: its expression, or the number in units of `unit`.
fn value_text(value: &StepValue, unit: f64) -> String {
    (value.expression.clone()).unwrap_or_else(|| field_text(value.value / unit))
}

/// The direction a turn is about: `x`, or its three components.
fn axis_text(axis: DVec3) -> String {
    match (0..3).find(|i| (axis[*i].abs() - 1.0).abs() < 1e-9) {
        Some(i) => AXIS_NAMES[i].to_string(),
        None => format!(
            "({} {} {})",
            field_text(axis.x),
            field_text(axis.y),
            field_text(axis.z)
        ),
    }
}

/// What `transform` does, in words, lengths in units of `factor` metres called `unit`.
pub(super) fn transform_text(transform: &Transform, factor: f64, unit: &str) -> Message<ReportId> {
    let elements = picks_text(&transform.picked, transform.references.len());
    match &transform.change {
        Change::Move { along: axes, .. } => {
            let length = |value: &StepValue| match &value.expression {
                Some(expression) => expression.clone(),
                None => format!("{} {unit}", field_text(value.value / factor)),
            };
            let texts: Vec<Message<ReportId>> = (axes.iter().zip(AXIS_NAMES))
                .filter(|(along, _)| **along != stays())
                .map(|(along, axis)| {
                    match along {
                        MoveAlong::By(by) => {
                            Message::new(report::steps::AXIS_BY).with("value", length(by))
                        }
                        MoveAlong::To(to) => {
                            Message::new(report::steps::AXIS_TO).with("value", length(to))
                        }
                        MoveAlong::Onto(point, _) => Message::new(report::steps::AXIS_ONTO)
                            .with("point", point_label(*point, None)),
                    }
                    .with("axis", axis)
                })
                .collect();
            let axes = text_src::joined(texts, report::common::LIST_COMMA).unwrap_or_else(|| {
                (Message::new(report::steps::AXIS_BY).with("axis", AXIS_NAMES[0])).with("value", 0)
            });
            Message::new(report::steps::MOVES)
                .with_text("elements", elements)
                .with_text("axes", axes)
        }
        Change::Rotate { axis, angle } => Message::new(report::steps::ROTATES)
            .with_text("elements", elements)
            .with("angle", value_text(angle, 1.0))
            .with("axis", axis_text(*axis)),
        Change::Scale { factors, .. } => {
            let factors = factors.each_ref().map(|f| value_text(f, 1.0)).join(" ");
            Message::new(report::steps::SCALES)
                .with_text("elements", elements)
                .with("factors", format!("({factors})"))
        }
    }
}

impl ViewportApp {
    /// The picked reference planes and axes.
    pub(super) fn picked_references(&self) -> Vec<String> {
        self.selection.references().iter().cloned().collect()
    }

    /// What is picked, as a step keeps it, without the references; `None`, with a notice,
    /// while control points are picked too.
    pub(super) fn picked_parts(&mut self) -> Option<Vec<Part>> {
        let parts = self.parts_of_selection();
        if parts.is_none() && self.document.is_some() {
            self.notices
                .post(Severity::Note, Message::new(report::steps::NOT_MIXED));
        }
        parts
    }

    /// [`Self::picked_parts`] without the notice.
    pub(super) fn parts_of_selection(&self) -> Option<Vec<Part>> {
        if !self.selection.control_points().is_empty() {
            return None;
        }
        let model = &self.document.as_ref()?.model;
        let picks = |kind| self.selection.explicit(kind);
        let mut parts: BTreeSet<Part> = BTreeSet::new();
        // An element without one of its own in the model stands for its points.
        let mut add = |part: Option<Part>, key: &[VertexId]| match part {
            Some(part) => {
                parts.insert(part);
            }
            None => parts.extend(key.iter().copied().map(Part::Point)),
        };
        for key in picks(ElementKind::Point) {
            add(None, key);
        }
        for key in picks(ElementKind::Line) {
            let line = match key.as_slice() {
                [a, b] => model.find_line_between(*a, *b),
                _ => None,
            };
            add(line.map(Part::Line), key);
        }
        if !picks(ElementKind::Face).is_empty() {
            let faces: BTreeMap<Vec<VertexId>, Part> = (model.iter_faces())
                .map(|(id, face)| (element_key(&face.vertices), Part::Face(id)))
                .collect();
            for key in picks(ElementKind::Face) {
                add(faces.get(key).copied(), key);
            }
        }
        if !picks(ElementKind::Block).is_empty() {
            let blocks: BTreeMap<Vec<VertexId>, Part> = (model.iter_blocks())
                .map(|(id, block)| (element_key(&block.vertices), Part::Block(id)))
                .collect();
            for key in picks(ElementKind::Block) {
                add(blocks.get(key).copied(), key);
            }
        }
        Some(parts.into_iter().collect())
    }

    /// The pivot as a step keeps it: the middle of the picks unless the user put it
    /// elsewhere, then the point it is on, if there is one.
    pub(super) fn step_pivot(&self) -> Option<StepPivot> {
        let model = &self.document.as_ref()?.model;
        let pivot = self.resting_pivot()?;
        let tolerance = same_position_tolerance(model);
        let middle = middle_of(model, self.selection.points(), &self.picked_references())?;
        if middle.distance(pivot) <= tolerance {
            return Some(StepPivot::Middle);
        }
        let on_pivot = |id: &VertexId| {
            (model.vertex(*id)).is_some_and(|v| v.world_position.distance(pivot) <= tolerance)
        };
        let picked = self.selection.points().iter().copied().find(on_pivot);
        let point = picked.or_else(|| model.iter_vertices().map(|(id, _)| id).find(on_pivot));
        Some(point.map_or(StepPivot::At(pivot), StepPivot::Point))
    }

    /// The pivot a move can take to a place: only one that moves along.
    pub(super) fn moving_pivot(&self) -> Option<StepPivot> {
        self.step_pivot().filter(|pivot| match pivot {
            StepPivot::Middle => true,
            StepPivot::Point(id) => self.selection.contains(*id),
            StepPivot::At(_) => false,
        })
    }

    /// Takes `transform` as a step: into the last one it goes on with, or as a new one. The
    /// picks and the tool stay, so one can go on; the step's dialog opens.
    fn take_transform(&mut self, transform: Transform) {
        if self.is_busy() {
            return;
        }
        let unit = self.expression_factor();
        let Some(document) = &self.document else {
            return;
        };
        let model = &document.model;
        let action = StepAction::Transform(Box::new(transform.clone()));
        let label = action.title();
        let steps = self.history.steps();
        let gone_on = (steps.step_to_extend(model, &transform, unit)).and_then(|(index, both)| {
            let both = StepAction::Transform(Box::new(both));
            Some((
                index,
                self.gone_on_with(steps, model, &action, (index, both))?,
            ))
        });
        let (index, moved, told) = match gone_on {
            Some((index, redone)) => {
                let before = steps.steps()[index].made.pivot;
                let step = redone.0.steps()[index].clone();
                if step.outcome != StepOutcome::Active {
                    let problem = step.outcome.clone();
                    return self.note_refused(Severity::Warning, action, problem);
                }
                if !self.take_moved_steps(label, redone, index) {
                    return;
                }
                let after = step.made.pivot;
                let moved = before
                    .zip(after)
                    .map(|((_, before), (_, after))| after - before);
                (index, moved, step.told.clone())
            }
            None => {
                let (cells, policy) = (self.default_block_cells(), self.relation_policy());
                let new = match plan_steps(model, action.clone(), false, cells, policy) {
                    Ok(new) => new,
                    Err(problem) => {
                        return self.note_refused(Severity::Warning, action, problem);
                    }
                };
                let told = new.told.clone();
                let moved = new.steps[new.main].made.pivot.map(|(from, to)| to - from);
                let index = steps.steps().len() + new.main;
                let is_done = if self.merges_coincident_points() {
                    let redone = steps.with_new(model, new.steps).redone(model);
                    self.take_moved_steps(label, redone, index)
                } else {
                    let selection = self.selection.clone();
                    self.apply_steps(label, new, selection)
                };
                if !is_done {
                    return;
                }
                (index, moved, told)
            }
        };
        self.post_told(&told);
        self.carry_pivot(moved.unwrap_or_default());
        self.close_tool_windows();
        self.step_tree.open = Some(index);
    }

    /// Makes `redone`, in which step `index` moves points, the model as one undoable step.
    /// While merging coincident points is on, a step "Merge points" goes with it if a moved
    /// point landed on another; the picks then are on the points they went into.
    fn take_moved_steps(
        &mut self,
        label: Message<text_src::StatusId>,
        redone: (StepTree, BlockMeshModel),
        index: usize,
    ) -> bool {
        let (tree, model) = &redone;
        let moved = match &tree.steps()[index].action {
            StepAction::Transform(transform) if self.merges_coincident_points() => {
                transform.points(model)
            }
            _ => BTreeSet::new(),
        };
        let tolerance = same_position_tolerance(model);
        let landed = commands_to_merge_coincident(model, &moved, tolerance);
        let pairs = landed.map(|merge| merge.pairs).unwrap_or_default();
        if pairs.is_empty() {
            return self.take_redone_steps(label, redone);
        }
        let picked: BTreeSet<Part> = (pairs.iter())
            .flat_map(|(a, b)| [Part::Point(*a), Part::Point(*b)])
            .collect();
        let mut merge = Step::new(StepAction::Build(Box::new(Build::Merge {
            picked: picked.into_iter().collect(),
            into: MergeInto::Closer(StepValue::number(tolerance)),
        })));
        merge.is_automatic = true;
        let redone = tree.with_new(model, vec![merge]).redone(model);
        let Some(done) = redone.0.steps().last().cloned() else {
            return false;
        };
        let mut selection = self.selection.clone();
        selection.map_points(|id| {
            match done.made.pieces.get(&Part::Point(id)).map(Vec::as_slice) {
                Some([Part::Point(by)]) => *by,
                _ => id,
            }
        });
        let is_done =
            self.with_selection_after(selection, |app| app.take_redone_steps(label, redone));
        if is_done && done.outcome == StepOutcome::Active {
            let points = Message::new(report::count::POINTS).with("n", pairs.len());
            self.notices.post(
                Severity::Note,
                Message::new(report::transform::POINTS_MERGED_ON_LANDING)
                    .with_text("points", points),
            );
        }
        is_done
    }

    /// A move `along` the axes of `frame` of what is picked, as a step.
    pub(super) fn take_move(&mut self, frame: DMat3, along: [MoveAlong; 3], placement: Placement) {
        let is_anchored = placement != Placement::Dragged && self.anchors_placed_points();
        let is_by_only = along.iter().all(|along| matches!(along, MoveAlong::By(_)));
        let pivot = if is_by_only {
            Some(StepPivot::Middle)
        } else {
            self.moving_pivot()
        };
        self.take_change(Change::Move { frame, along }, pivot, is_anchored);
    }

    /// `change` of what is picked, about `pivot`, as a step; nothing if it does nothing.
    pub(super) fn take_change(
        &mut self,
        change: Change,
        pivot: Option<StepPivot>,
        is_anchored: bool,
    ) {
        let (Some(pivot), false) = (pivot, change.is_nothing()) else {
            return;
        };
        let Some(picked) = self.picked_parts() else {
            return;
        };
        let references = self.picked_references();
        if picked.is_empty() && references.is_empty() {
            return;
        }
        let (_, n_held) = self.transformable_points();
        let is_all_held = references.is_empty() && n_held == self.selection.points().len();
        self.take_transform(Transform {
            picked,
            references,
            pivot,
            change,
            is_anchored,
        });
        if !is_all_held {
            self.note_held_points(n_held);
        }
    }

    /// A transform that was dragged, or handed over as a map about the resting pivot, as a
    /// step.
    pub(super) fn take_map(
        &mut self,
        map: PointMap,
        snap: Option<SnapMark>,
        constraint: TransformConstraint,
        placement: Placement,
    ) {
        if self.take_moved_control_points(&map) {
            return;
        }
        let is_anchored = placement != Placement::Dragged && self.anchors_placed_points();
        match self.change_of_map(map, snap, constraint, placement) {
            (Change::Move { frame, along }, _) => self.take_move(frame, along, placement),
            (change, pivot) => self.take_change(change, pivot, is_anchored),
        }
    }

    /// `map` as a step keeps it, and its pivot. A move snapped onto a point goes onto it along
    /// the axes `constraint` leaves free.
    pub(super) fn change_of_map(
        &self,
        map: PointMap,
        snap: Option<SnapMark>,
        constraint: TransformConstraint,
        placement: Placement,
    ) -> (Change, Option<StepPivot>) {
        let change = match map {
            PointMap::Translate(delta) => {
                let frame = self.transform_axes();
                let by = if frame == DMat3::IDENTITY {
                    delta
                } else {
                    // What is left along a locked axis is rounding.
                    let by = frame.transpose() * delta;
                    DVec3::select(
                        by.abs().cmplt(DVec3::splat(ROUNDING * delta.length())),
                        DVec3::ZERO,
                        by,
                    )
                };
                let mut along = by.to_array().map(|d| MoveAlong::By(StepValue::number(d)));
                if let (Some(SnapMark::Point(at)), Placement::Snapped) = (snap, placement)
                    && frame == DMat3::IDENTITY
                    && self.moving_pivot().is_some()
                    && let Some((point, at)) = self.point_snapped_to(at)
                {
                    for (i, axis) in Axis::ALL.into_iter().enumerate() {
                        let is_free = match constraint {
                            TransformConstraint::Free => true,
                            TransformConstraint::Axis(locked) => axis == locked,
                            TransformConstraint::Plane(normal) => axis != normal,
                        };
                        if is_free {
                            along[i] = MoveAlong::Onto(point, at[i]);
                        }
                    }
                }
                Change::Move { frame, along }
            }
            PointMap::Rotate { axis, angle, .. } => {
                let degrees = (angle.to_degrees() * ANGLE_DECIMALS).round() / ANGLE_DECIMALS;
                turn(axis, StepValue::number(degrees))
            }
            PointMap::Scale { factors, .. } => Change::Scale {
                axes: DMat3::IDENTITY,
                factors: factors.to_array().map(StepValue::number),
            },
            PointMap::ScaleAlong { factors, axes, .. } => Change::Scale {
                axes,
                factors: factors.to_array().map(StepValue::number),
            },
        };
        (change, self.step_pivot())
    }

    /// A position or a length typed in the Element section as a step.
    pub(super) fn take_element_edit(&mut self, edit: Edit) {
        let unit = self.expression_factor();
        let Some(document) = &self.document else {
            return;
        };
        let model = &document.model;
        let position = |id: VertexId| model.vertex(id).map(|v| v.world_position);
        let to = |from: DVec3, to: DVec3| -> [MoveAlong; 3] {
            std::array::from_fn(|i| {
                if from[i] == to[i] {
                    stays()
                } else {
                    MoveAlong::To(StepValue::number(to[i]))
                }
            })
        };
        let (picked, pivot, axes) = match edit {
            Edit::PointTo(id, place) => {
                let Some(from) = position(id) else {
                    return;
                };
                (Part::Point(id), StepPivot::Middle, to(from, place))
            }
            Edit::BlockTo(id, place) => {
                let Some(corner) = model.block(id).map(|b| b.vertices[0]) else {
                    return;
                };
                let Some(from) = position(corner) else {
                    return;
                };
                (Part::Block(id), StepPivot::Point(corner), to(from, place))
            }
            Edit::BindCoordinate(id, axis, expression) => {
                return self.take_element_edit(Edit::BindCoordinates(id, vec![(axis, expression)]));
            }
            Edit::BindCoordinates(id, coordinates) => {
                let mut axes = [stays(), stays(), stays()];
                for (axis, text) in coordinates {
                    let is_number = foam_dict::expressions::names_in(&text).is_empty();
                    let value = text.trim().parse::<f64>().unwrap_or_default() * unit;
                    axes[axis] = MoveAlong::To(StepValue {
                        value,
                        expression: (!is_number).then_some(text),
                    });
                }
                (Part::Point(id), StepPivot::Middle, axes)
            }
            Edit::BlockLength(block, direction, length) => {
                let step = Adjustment::Length {
                    block,
                    direction,
                    length,
                };
                self.take_adjustments(step.title(), vec![step]);
                return;
            }
            // Refused where all edits pass.
            Edit::Region(block, name) => {
                self.set_region_of(&[block], name.as_deref());
                return;
            }
        };
        let change = Change::move_along(axes);
        if !change.is_nothing() {
            self.take_transform(Transform {
                picked: vec![picked],
                references: Vec::new(),
                pivot,
                change,
                is_anchored: self.anchors_placed_points(),
            });
        }
    }
}

/// A turn about `axis`, one along a coordinate axis always the positive way.
pub(super) fn turn(axis: DVec3, angle: StepValue) -> Change {
    let is_reversed = (0..3).any(|i| (axis[i] + 1.0).abs() < 1e-12);
    if !is_reversed {
        return Change::Rotate { axis, angle };
    }
    Change::Rotate {
        axis: -axis,
        angle: StepValue {
            value: -angle.value,
            expression: angle.expression.map(|e| format!("-({e})")),
        },
    }
}

/// Changes `transform` as `typed` says, `unit` being metres per shown unit and `pivot` where
/// its pivot was and went last. With `anchors`, a typed value anchors the points.
pub(super) fn change_transform(
    transform: &mut Transform,
    typed: &TypedChange,
    unit: f64,
    pivot: Option<(DVec3, DVec3)>,
    anchors: bool,
) {
    if let TypedChange::Distance(..) | TypedChange::Angle(_) | TypedChange::Factor(..) = typed {
        transform.is_anchored |= anchors;
    }
    match (typed, &mut transform.change) {
        (TypedChange::Distance(axis, input, is_to_place), Change::Move { along, .. }) => {
            let value = step_value(input, unit);
            along[*axis] = if *is_to_place {
                MoveAlong::To(value)
            } else {
                MoveAlong::By(value)
            };
        }
        (TypedChange::IsToPlace(axis, is_to_place), Change::Move { along: axes, .. }) => {
            let (from, to) = pivot.unwrap_or_default();
            axes[*axis] = if *is_to_place {
                MoveAlong::To(StepValue::number(to[*axis]))
            } else {
                MoveAlong::By(StepValue::number(to[*axis] - from[*axis]))
            };
        }
        (TypedChange::Angle(input), Change::Rotate { angle, .. }) => {
            *angle = step_value(input, 1.0);
        }
        (TypedChange::Factor(axis, input), Change::Scale { factors, .. }) => {
            factors[*axis] = step_value(input, 1.0);
        }
        (TypedChange::Pivot(axis, input), _) => {
            if let StepPivot::At(at) = &mut transform.pivot {
                at[*axis] = input.value() * unit;
            }
        }
        (TypedChange::Anchored(is_anchored), _) => transform.is_anchored = *is_anchored,
        _ => {}
    }
}

/// A transform as a dialog shows it.
pub(super) struct ShownTransform<'a> {
    /// Tells its fields from those of other dialogs.
    pub(super) key: &'a str,
    pub(super) transform: &'a Transform,
    /// Where its pivot was and is; `None` if it was not carried out.
    pub(super) pivot: Option<(DVec3, DVec3)>,
    /// The axes of the tool in whose dialog it is shown; `None` in the step's own.
    pub(super) tool_axes: Option<DMat3>,
    /// False if there is no step yet, only the tool.
    pub(super) has_step: bool,
}

/// The value fields of a transform, for the keyboard.
#[derive(Default)]
pub(super) struct TotalFields {
    /// The field to give the keyboard to.
    pub(super) focus: Option<usize>,
    /// The fields that were drawn.
    pub(super) ids: Vec<egui::Id>,
}

impl TotalFields {
    /// A [`typed_number`] field that takes part in the keyboard's way through the dialog.
    fn number(
        &mut self,
        ui: &mut egui::Ui,
        key: &str,
        value: f64,
        expression: Option<&str>,
        unit: FieldUnit,
    ) -> Option<FieldInput> {
        let id = crate::ui::number_field::typed_text_id(ui, key);
        if self.focus == Some(self.ids.len()) {
            ui.memory_mut(|memory| memory.request_focus(id));
        }
        self.ids.push(id);
        typed_number(ui, key, value, expression, FIELD_WIDTH, unit)
    }
}

/// The rows of `shown`, in a grid of two columns; what was typed. Lengths are in units of
/// `factor` metres called `unit`.
pub(super) fn transform_rows(
    ui: &mut egui::Ui,
    shown: &ShownTransform,
    factor: f64,
    unit: &str,
    fields: &mut TotalFields,
) -> Option<TypedChange> {
    let mut typed = None;
    let (key, transform) = (shown.key, shown.transform);
    let axis_name = |ui: &mut egui::Ui, axis: usize| {
        let colour = axis_colour(mesh_model::Axis::ALL[axis]);
        ui.label(egui::RichText::new(AXIS_NAMES[axis]).color(colour));
    };
    match &transform.change {
        Change::Move { frame, along } => {
            for (i, along) in along.iter().enumerate() {
                axis_name(ui, i);
                ui.horizontal(|ui| {
                    if *frame == DMat3::IDENTITY {
                        let choice = by_or_to(ui, (key, i), along, shown.pivot.is_some());
                        typed = choice
                            .map(|to| TypedChange::IsToPlace(i, to))
                            .or(typed.take());
                    }
                    let is_to_place = matches!(along, MoveAlong::To(_));
                    if let MoveAlong::By(value) | MoveAlong::To(value) = along {
                        let input = fields.number(
                            ui,
                            &format!("{key}.move.{i}"),
                            value.value / factor,
                            value.expression.as_deref(),
                            FieldUnit::Length,
                        );
                        if let Some(input) = input {
                            typed = Some(TypedChange::Distance(i, input, is_to_place));
                        }
                        ui.weak(unit);
                    }
                });
                ui.end_row();
            }
        }
        Change::Rotate { axis, angle } => {
            let axes = shown.tool_axes.unwrap_or(DMat3::ZERO);
            let own = (0..3).find(|i| axes.col(*i).abs_diff_eq(*axis, 1e-9));
            if own.is_none() {
                if shown.tool_axes.is_some() {
                    ui.label(axis_text(*axis));
                } else {
                    ui.label(text_src::label(labels::step_tree::ANGLE));
                }
                ui.horizontal(|ui| {
                    let (key, expression) = (format!("{key}.angle"), angle.expression.as_deref());
                    let input = fields.number(ui, &key, angle.value, expression, FieldUnit::Plain);
                    typed = input.map(TypedChange::Angle).or(typed.take());
                    ui.weak("°");
                });
                ui.end_row();
            }
            // In the tool the other axes stand ready for a turn about them.
            for i in (0..3).filter(|_| shown.tool_axes.is_some()) {
                axis_name(ui, i);
                ui.horizontal(|ui| {
                    let zero = StepValue::number(0.0);
                    let is_own = own == Some(i);
                    let value = if is_own { angle } else { &zero };
                    let input = fields.number(
                        ui,
                        &format!("{key}.turn.{i}"),
                        value.value,
                        value.expression.as_deref(),
                        FieldUnit::Plain,
                    );
                    if let Some(input) = input {
                        typed = Some(if is_own && shown.has_step {
                            TypedChange::Angle(input)
                        } else {
                            TypedChange::Turn(axes.col(i), step_value(&input, 1.0))
                        });
                    }
                    ui.weak("°");
                });
                ui.end_row();
            }
            if shown.tool_axes.is_none() {
                ui.label(text_src::label(labels::step_tree::ABOUT));
                ui.label(axis_text(*axis));
                ui.end_row();
            }
        }
        Change::Scale { factors, .. } => {
            for (i, value) in factors.iter().enumerate() {
                axis_name(ui, i);
                ui.horizontal(|ui| {
                    let input = fields.number(
                        ui,
                        &format!("{key}.factor.{i}"),
                        value.value,
                        value.expression.as_deref(),
                        FieldUnit::Plain,
                    );
                    if let Some(input) = input {
                        typed = Some(TypedChange::Factor(i, input));
                    }
                    ui.weak("×");
                });
                ui.end_row();
            }
        }
    }
    if !matches!(&transform.change, Change::Move { .. }) {
        ui.label(text_src::label(labels::step_tree::PIVOT));
        ui.horizontal(|ui| match &transform.pivot {
            StepPivot::Middle => {
                ui.label(text_src::label(labels::step_tree::MIDDLE));
            }
            StepPivot::Point(id) => {
                ui.label(point_label(*id, None));
            }
            StepPivot::At(at) => {
                for i in 0..3 {
                    axis_name(ui, i);
                    let key = format!("{key}.pivot.{i}");
                    let (value, kind) = (at[i] / factor, FieldUnit::Length);
                    if let Some(input) = typed_number(ui, &key, value, None, PIVOT_WIDTH, kind) {
                        typed = Some(TypedChange::Pivot(i, input));
                    }
                }
                ui.weak(unit);
            }
        });
        ui.end_row();
    }
    if shown.has_step {
        ui.label("");
        let mut is_anchored = transform.is_anchored;
        let text = text_src::label(labels::step_tree::ANCHORED);
        let anchored = ui
            .checkbox(&mut is_anchored, text)
            .help(help::step_tree::ANCHORED);
        if anchored.changed() {
            typed = Some(TypedChange::Anchored(is_anchored));
        }
        ui.end_row();
    }
    typed
}

/// The choice whether a move goes by a distance or to a place `along` an axis; true once "to"
/// is chosen, false once "by" is.
fn by_or_to(
    ui: &mut egui::Ui,
    salt: (&str, usize),
    along: &MoveAlong,
    is_enabled: bool,
) -> Option<bool> {
    let by = text_src::label(labels::step_tree::BY);
    let to = text_src::label(labels::step_tree::TO);
    let (is_by, is_to) = (
        matches!(along, MoveAlong::By(_)),
        matches!(along, MoveAlong::To(_)),
    );
    let shown = match along {
        MoveAlong::By(_) => by.to_string(),
        MoveAlong::To(_) => to.to_string(),
        MoveAlong::Onto(point, _) => Message::new(labels::step_tree::ONTO)
            .with("point", point_label(*point, None))
            .resolve(),
    };
    let mut chosen = None;
    ui.add_enabled_ui(is_enabled, |ui| {
        egui::ComboBox::from_id_salt(("by_or_to", salt))
            .selected_text(shown)
            .width(64.0)
            .show_ui(ui, |ui| {
                if ui.selectable_label(is_by, by).clicked() && !is_by {
                    chosen = Some(false);
                }
                if ui.selectable_label(is_to, to).clicked() && !is_to {
                    chosen = Some(true);
                }
            })
            .response
            .help(help::step_tree::BY_OR_TO);
    });
    chosen
}
