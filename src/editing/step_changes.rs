//! Move, Rotate and Scale as steps of the step tree: what was picked, about which pivot, and
//! by how much.
//!
//! A [`Transform`] keeps the *pick* (a block, not its eight points), so it still means the
//! whole block if an earlier step gives the block other points, and every value with the
//! expression that gave it. A move says for each axis whether it goes *by* a distance, *to*
//! a coordinate or *onto* a point ([`MoveAlong`]). Two transforms of one kind on one pick are
//! one ([`Transform::extended_by`]): moves add up, turns about one axis add up, scales
//! multiply.

use std::collections::BTreeSet;

use glam::{DMat3, DVec3};
use mesh_model::{BlockMeshModel, ModelCommand, VertexId, same_position_tolerance};
use text_src::{Message, report};

use super::references::{command_to_transform_references, reference_named};
use super::relations::mark_anchored;
use super::snap::commands_to_move_onto_points;
use super::steps::{Part, Run, StepOutcome, StepValue, points_of_part};
use super::transform::{MIN_SCALE_FACTOR, PointMap, commands_to_transform, selection_pivot};
use super::variables::commands_to_bind_coordinate;
use crate::selection::MouseTool;

/// How far two directions may differ and count as the same (the length of the difference).
const SAME_DIRECTION: f64 = 1e-9;

/// The point a transform works about, or a move takes to a place.
#[derive(Clone, Debug, PartialEq)]
pub enum StepPivot {
    /// The midpoint of what is picked, wherever that is by then.
    Middle,
    /// A point of the mesh, wherever that is by then.
    Point(VertexId),
    /// A fixed place (metres).
    At(DVec3),
}

/// How a move goes along one axis.
#[derive(Clone, Debug, PartialEq)]
pub enum MoveAlong {
    /// By a distance.
    By(StepValue),
    /// Until the pivot is at a coordinate.
    To(StepValue),
    /// Until the pivot is level with a point; the coordinate it had last stands in if the
    /// point is gone.
    Onto(VertexId, f64),
}

/// What a transform does.
#[derive(Clone, Debug, PartialEq)]
pub enum Change {
    /// Move.
    Move {
        /// The three directions, as columns: the world's, or a local frame's for a move by
        /// distances only.
        frame: DMat3,
        /// How it goes along each.
        along: [MoveAlong; 3],
    },
    /// Turn about the line through the pivot.
    Rotate {
        /// The direction of the line, unit length.
        axis: DVec3,
        /// The angle in degrees, right-handed.
        angle: StepValue,
    },
    /// Stretch away from the pivot.
    Scale {
        /// The three directions, as columns.
        axes: DMat3,
        /// The factor along each.
        factors: [StepValue; 3],
    },
}

/// A Move, Rotate or Scale step.
#[derive(Clone, Debug, PartialEq)]
pub struct Transform {
    /// The picked elements, sorted; those that are gone are left out.
    pub picked: Vec<Part>,
    /// The picked reference planes and axes, by name.
    pub references: Vec<String>,
    /// What it works about.
    pub pivot: StepPivot,
    /// What it does.
    pub change: Change,
    /// True if the points were placed on purpose, so that relations leave them there.
    pub is_anchored: bool,
}

impl MoveAlong {
    /// No move at all.
    pub fn is_nothing(&self) -> bool {
        matches!(self, MoveAlong::By(by) if by.value == 0.0 && by.expression.is_none())
    }

    /// True if where the pivot is matters.
    fn needs_pivot(&self) -> bool {
        !matches!(self, MoveAlong::By(_))
    }

    /// This and then `next` in one; `None` if one cannot say both.
    fn extended_by(&self, next: &Self, unit: f64) -> Option<Self> {
        Some(match (self, next) {
            (_, next) if next.needs_pivot() => next.clone(),
            (own, next) if next.is_nothing() => own.clone(),
            (MoveAlong::By(own), MoveAlong::By(next)) => MoveAlong::By(own.plus(next, unit)),
            (MoveAlong::To(own), MoveAlong::By(next)) => MoveAlong::To(own.plus(next, unit)),
            _ => return None,
        })
    }
}

impl Change {
    /// A move along the world's axes.
    pub fn move_along(along: [MoveAlong; 3]) -> Self {
        let frame = DMat3::IDENTITY;
        Change::Move { frame, along }
    }

    /// The tool that makes it.
    pub fn tool(&self) -> MouseTool {
        match self {
            Change::Move { .. } => MouseTool::Move,
            Change::Rotate { .. } => MouseTool::Rotate,
            Change::Scale { .. } => MouseTool::Scale,
        }
    }

    /// Its values, in a fixed order.
    pub(super) fn values_mut(&mut self) -> Vec<&mut StepValue> {
        match self {
            Change::Move { along, .. } => (along.iter_mut())
                .filter_map(|along| match along {
                    MoveAlong::By(value) | MoveAlong::To(value) => Some(value),
                    MoveAlong::Onto(..) => None,
                })
                .collect(),
            Change::Rotate { angle, .. } => vec![angle],
            Change::Scale { factors, .. } => factors.iter_mut().collect(),
        }
    }

    /// True if it does nothing.
    pub fn is_nothing(&self) -> bool {
        match self {
            Change::Move { along, .. } => along.iter().all(MoveAlong::is_nothing),
            Change::Rotate { angle, .. } => angle.is(0.0),
            Change::Scale { factors, .. } => factors.iter().all(|f| f.is(1.0)),
        }
    }
}

impl Transform {
    /// The points a move goes onto.
    pub fn points_moved_onto(&self) -> impl Iterator<Item = VertexId> {
        let axes = match &self.change {
            Change::Move { along, .. } => along.as_slice(),
            _ => &[],
        };
        axes.iter().filter_map(|axis| match axis {
            MoveAlong::Onto(point, _) => Some(*point),
            _ => None,
        })
    }

    /// This and then `next` as one step, `unit` being the metres per dictionary unit; `None`
    /// if they are of different kinds, on different picks, or one step could not say both.
    pub fn extended_by(&self, next: &Self, unit: f64) -> Option<Self> {
        if self.picked != next.picked || self.references != next.references {
            return None;
        }
        let mut pivot = self.pivot.clone();
        let change = match (&self.change, &next.change) {
            (
                Change::Move { frame, along: own },
                Change::Move {
                    frame: next_frame,
                    along: then,
                },
            ) if frame.abs_diff_eq(*next_frame, SAME_DIRECTION) => {
                let needs_pivot = |axes: &[MoveAlong; 3]| axes.iter().any(MoveAlong::needs_pivot);
                if needs_pivot(then) {
                    if needs_pivot(own) && self.pivot != next.pivot {
                        return None;
                    }
                    pivot = next.pivot.clone();
                }
                let axis = |i: usize| own[i].extended_by(&then[i], unit);
                Change::Move {
                    frame: *frame,
                    along: [axis(0)?, axis(1)?, axis(2)?],
                }
            }
            _ if self.pivot != next.pivot => return None,
            (
                Change::Rotate { axis, angle },
                Change::Rotate {
                    axis: next_axis,
                    angle: then,
                },
            ) => {
                let angle = if axis.distance(*next_axis) < SAME_DIRECTION {
                    angle.plus(then, 1.0)
                } else if axis.distance(-*next_axis) < SAME_DIRECTION {
                    angle.plus(&then.negated(), 1.0)
                } else {
                    return None;
                };
                Change::Rotate { axis: *axis, angle }
            }
            (
                Change::Scale { axes, factors },
                Change::Scale {
                    axes: next_axes,
                    factors: then,
                },
            ) if axes.abs_diff_eq(*next_axes, SAME_DIRECTION) => Change::Scale {
                axes: *axes,
                factors: std::array::from_fn(|i| factors[i].times(&then[i])),
            },
            _ => return None,
        };
        Some(Self {
            picked: self.picked.clone(),
            references: self.references.clone(),
            pivot,
            change,
            is_anchored: self.is_anchored || next.is_anchored,
        })
    }

    /// The points of what is picked in `model`.
    pub fn points(&self, model: &BlockMeshModel) -> BTreeSet<VertexId> {
        (self.picked.iter())
            .flat_map(|part| points_of_part(model, *part))
            .collect()
    }

    /// Carries it out in `run`, `unit` metres being one dictionary unit; where the pivot was
    /// and where it is then. The values follow their expressions.
    pub(super) fn carry_out(
        &mut self,
        run: &mut Run,
        unit: f64,
    ) -> Result<(DVec3, DVec3), StepOutcome> {
        let points = self.points(run.model);
        // Points projected onto geometry stay on it.
        let free: BTreeSet<VertexId> = (points.iter().copied())
            .filter(|id| (run.model.vertex(*id)).is_some_and(|v| v.projection_geometry.is_empty()))
            .collect();
        let position = |id: VertexId| run.model.vertex(id).map(|v| v.world_position);
        let from = match &self.pivot {
            StepPivot::Middle => middle_of(run.model, &points, &self.references),
            StepPivot::Point(id) => position(*id),
            StepPivot::At(at) => Some(*at),
        };
        let references: BTreeSet<String> = (self.references.iter())
            .filter(|name| reference_named(run.model, name).is_some())
            .cloned()
            .collect();
        if points.is_empty() && references.is_empty() {
            let name = self.references.first().map_or("", String::as_str);
            return Err(StepOutcome::Refused(
                Message::new(report::steps::NO_REFERENCE_NAMED).with("name", name),
            ));
        }
        if points.is_empty() && matches!(self.change, Change::Scale { .. }) {
            return Err(StepOutcome::Refused(Message::new(
                report::steps::REFERENCES_HAVE_NO_SIZE,
            )));
        }
        let has_none_free = free.is_empty() && references.is_empty();
        let (Some(from), false) = (from, has_none_free) else {
            let points = Message::new(report::count::POINTS).with("n", points.len());
            return Err(StepOutcome::Refused(
                Message::new(report::transform::POINTS_STAYED_ON_GEOMETRY)
                    .with_text("points", points),
            ));
        };
        let is_onto_point = self.points_moved_onto().next().is_some();
        let (map, to) = self.change.map_from(from, run.model, unit)?;
        let moved_references = command_to_transform_references(run.model, &references, &map);
        let mut commands = match map {
            PointMap::Translate(delta) if is_onto_point => {
                let tolerance = same_position_tolerance(run.model);
                commands_to_move_onto_points(run.model, &free, delta, tolerance)
            }
            map => commands_to_transform(run.model, &free, &map),
        };
        // The point that goes to a place is there exactly, not off by rounding.
        let single = (points.len() == 1 && references.is_empty())
            .then(|| points.first().copied())
            .flatten();
        let carried = match self.pivot {
            StepPivot::Point(id) => Some(id),
            _ => single,
        };
        if let Change::Move { along: axes, .. } = &self.change {
            for command in &mut commands {
                if let ModelCommand::SetVertex { id, vertex, .. } = command
                    && Some(*id) == carried
                {
                    for i in (0..3).filter(|i| axes[*i].needs_pivot()) {
                        vertex.world_position[i] = to[i];
                    }
                }
            }
        }
        if self.is_anchored {
            mark_anchored(&mut commands, &free);
        }
        commands.extend(moved_references);
        run.settle(commands)?;
        if let (Some(point), Change::Move { along: axes, .. }) = (single, &self.change) {
            bind_coordinates(run, point, axes, unit)?;
        }
        Ok((from, to))
    }
}

impl Change {
    /// How it moves points when its pivot is at `from`, and where the pivot goes. Its values
    /// follow their expressions.
    ///
    /// # Errors
    /// An expression without a value, or a factor that would flatten the points.
    fn map_from(
        &mut self,
        from: DVec3,
        model: &BlockMeshModel,
        unit: f64,
    ) -> Result<(PointMap, DVec3), StepOutcome> {
        let settings = model.settings();
        Ok(match self {
            Change::Move { frame, along: axes } if *frame != DMat3::IDENTITY => {
                let mut by = DVec3::ZERO;
                for (i, axis) in axes.iter_mut().enumerate() {
                    if let MoveAlong::By(value) = axis {
                        by[i] = value.follow(settings, unit)?;
                    }
                }
                let delta = *frame * by;
                (PointMap::Translate(delta), from + delta)
            }
            Change::Move { along: axes, .. } => {
                let mut to = from;
                for (i, axis) in axes.iter_mut().enumerate() {
                    match axis {
                        MoveAlong::By(by) => to[i] += by.follow(settings, unit)?,
                        MoveAlong::To(at) => to[i] = at.follow(settings, unit)?,
                        MoveAlong::Onto(point, last) => {
                            if let Some(vertex) = model.vertex(*point) {
                                *last = vertex.world_position[i];
                            }
                            to[i] = *last;
                        }
                    }
                }
                (PointMap::Translate(to - from), to)
            }
            Change::Rotate { axis, angle } => {
                let map = PointMap::Rotate {
                    pivot: from,
                    axis: *axis,
                    angle: angle.follow(settings, 1.0)?.to_radians(),
                };
                (map, from)
            }
            Change::Scale { axes, factors } => {
                let mut values = DVec3::ONE;
                for (i, factor) in factors.iter_mut().enumerate() {
                    values[i] = factor.follow(settings, 1.0)?;
                }
                if !(values.min_element() >= MIN_SCALE_FACTOR && values.is_finite()) {
                    return Err(StepOutcome::Refused(
                        Message::new(report::tools::SCALE_FACTOR_MINIMUM)
                            .with("minimum", format!("{MIN_SCALE_FACTOR:e}")),
                    ));
                }
                let (pivot, factors) = (from, values);
                let map = if *axes == DMat3::IDENTITY {
                    PointMap::Scale { pivot, factors }
                } else {
                    PointMap::ScaleAlong {
                        pivot,
                        factors,
                        axes: *axes,
                    }
                };
                (map, from)
            }
        })
    }
}

/// The middle of `points` and of the points the `references` go through.
pub fn middle_of(
    model: &BlockMeshModel,
    points: &BTreeSet<VertexId>,
    references: &[String],
) -> Option<DVec3> {
    if references.is_empty() {
        return selection_pivot(model, points);
    }
    let points = (points.iter()).filter_map(|id| Some(model.vertex(*id)?.world_position));
    let origins =
        (references.iter()).filter_map(|name| Some(reference_named(model, name)?.origin()));
    let all: Vec<DVec3> = points.chain(origins).collect();
    (!all.is_empty()).then(|| all.iter().sum::<DVec3>() / all.len() as f64)
}

/// Gives the coordinates of `point` that `axes` moved to a place by the expressions that
/// say where, so the dictionary has them; a plain number ends an expression it had.
fn bind_coordinates(
    run: &mut Run,
    point: VertexId,
    axes: &[MoveAlong; 3],
    unit: f64,
) -> Result<(), StepOutcome> {
    for (axis, along) in axes.iter().enumerate() {
        let MoveAlong::To(to) = along else {
            continue;
        };
        if let Some(expression) = &to.expression {
            let commands = commands_to_bind_coordinate(run.model, point, axis, expression, unit)
                .map_err(StepOutcome::Refused)?;
            run.run(commands)?;
            continue;
        }
        let mut settings = run.model.settings().clone();
        let Some(bounds) = settings.point_expressions.get_mut(&point) else {
            continue;
        };
        if bounds[axis].take().is_none() {
            continue;
        }
        if bounds.iter().all(Option::is_none) {
            settings.point_expressions.remove(&point);
        }
        run.run(vec![ModelCommand::set_settings(settings)])?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn value(value: f64, expression: Option<&str>) -> StepValue {
        StepValue {
            value,
            expression: expression.map(str::to_string),
        }
    }

    fn transform(change: Change) -> Transform {
        Transform {
            picked: vec![Part::Point(VertexId(0))],
            references: Vec::new(),
            pivot: StepPivot::Middle,
            change,
            is_anchored: false,
        }
    }

    #[test]
    fn moves_add_up_with_their_expressions_and_a_place_wins_over_what_was_before() {
        let by = |x: StepValue| {
            let rest = || MoveAlong::By(value(0.0, None));
            transform(Change::move_along([MoveAlong::By(x), rest(), rest()]))
        };
        let first_axis = |t: Transform| match t.change {
            Change::Move { along: [x, ..], .. } => x,
            _ => unreachable!(),
        };
        // Millimetres in the file: the numbers in an expression are in its units.
        let both = by(value(0.002, Some("L/2"))).extended_by(&by(value(-0.001, None)), 0.001);
        assert_eq!(
            first_axis(both.unwrap()),
            MoveAlong::By(value(0.001, Some("L/2 - 1")))
        );
        let place = transform(Change::move_along([
            MoveAlong::To(value(5.0, Some("H"))),
            MoveAlong::By(value(0.0, None)),
            MoveAlong::By(value(0.0, None)),
        ]));
        let both = by(value(3.0, None)).extended_by(&place, 1.0).unwrap();
        assert_eq!(both.change, place.change);
        let both = place.extended_by(&by(value(1.0, None)), 1.0).unwrap();
        assert_eq!(first_axis(both), MoveAlong::To(value(6.0, Some("H + 1"))));
    }

    #[test]
    fn turns_add_up_about_one_axis_only_and_scales_multiply() {
        let turn = |axis: DVec3, angle: StepValue| transform(Change::Rotate { axis, angle });
        let first = turn(DVec3::Z, value(30.0, Some("a")));
        let both = first.extended_by(&turn(-DVec3::Z, value(10.0, None)), 1.0);
        assert_eq!(
            both.unwrap().change,
            turn(DVec3::Z, value(20.0, Some("a - 10"))).change
        );
        assert_eq!(
            first.extended_by(&turn(DVec3::X, value(1.0, None)), 1.0),
            None
        );
        let elsewhere = Transform {
            pivot: StepPivot::At(DVec3::ONE),
            ..first.clone()
        };
        assert_eq!(first.extended_by(&elsewhere, 1.0), None);
        let scale = |x: StepValue| {
            transform(Change::Scale {
                axes: DMat3::IDENTITY,
                factors: [x, value(1.0, None), value(1.0, None)],
            })
        };
        let both = scale(value(2.0, Some("a + 1"))).extended_by(&scale(value(3.0, None)), 1.0);
        assert_eq!(
            both.unwrap().change,
            scale(value(6.0, Some("(a + 1) * 3"))).change
        );
    }
}
