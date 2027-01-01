//! The relation solver: moves points, and the points of arcs, as little as it
//! can until every goal holds.
//!
//! # How it works
//!
//! A solve gets goals (relations, and locks against turning) and unknowns (single
//! coordinates of points and handles that may move); everything else stays where the
//! model has it. It is Gauss–Newton with Levenberg–Marquardt damping in its
//! *minimum-norm* form: each step is the smallest weighted move that would fix the
//! residuals if they were linear,
//!
//! ```text
//! dx = −W⁻¹ Jᵀ (J W⁻¹ Jᵀ + λ I)⁻¹ r
//! ```
//!
//! so coordinates no goal reads do not move, and redundant goals (two ways of saying the
//! same thing) do no harm: the damping `λ` keeps the system solvable and shrinks as the
//! steps succeed. A handle weighs less than a point (`HANDLE_WEIGHT`), so of the two in one
//! problem the handle does most of the work. *Who* may move at all is the caller's
//! business (only followers, smallest part first); the solver only moves what
//! it is given.
//!
//! # No drift
//!
//! Steps that are each the smallest fix still add up, along a curved set of solutions, to
//! a place a little to the side of the nearest one, and the nudged third try (below) starts
//! off to the side on purpose. So a found solution is *pulled back*: steps that go straight
//! for the starting values and correct only what the goals need,
//!
//! ```text
//! dx = d − W⁻¹ Jᵀ (J W⁻¹ Jᵀ)⁻¹ (r + J d),   d = x₀ − x
//! ```
//!
//! until they settle on the solution nearest the start. Then every coordinate that ended
//! within `SNAP_SHARE` of the model's size of where it started is put back *exactly* (if
//! the goals still hold without it): coordinates a goal does not need to change come out
//! bit for bit as they went in, not a rounding error away.
//!
//! The Jacobian is taken by central differences, goal by goal over the unknowns that goal
//! actually reads, so a solve costs about as much as the goals involved, not the model.
//!
//! A solve has up to three tries ([`solve`]). The first divides directions by the lengths
//! the edges had at the start, which makes its smallest steps the smallest *moves*; when
//! that "solves" a contradiction by squashing an edge to a point (an edge of no length is
//! parallel and perpendicular to everything), the second try measures true angles, where
//! squashing gains nothing, and either turns things properly or admits defeat; the third
//! starts from a nudge off a flat spot of true angles (and the pull-back below takes the
//! nudge back out).
//! Coordinates are measured in shares of the model's size, which keeps millimetre and
//! kilometre models equally well-behaved.
//!
//! A solve that cannot get every residual below [`SOLVED_TOLERANCE`] says so
//! ([`Outcome::is_solved`]) and leaves the judging to the caller, who knows whether to
//! refuse the edit or break a relation. It never pretends.

mod system;

use std::borrow::Cow;
use std::collections::BTreeMap;

use glam::DVec3;

use super::Relation;

use self::system::{System, differentiate, max_abs};
use super::measure::{Positions, direction_between, push_residuals, row_count};
use crate::curve::{handle_points, with_handle_moved};
use crate::element::LineShape;
use crate::ids::{LineId, VertexId};
use crate::model::BlockMeshModel;
use crate::vector::Axis;

/// The solve stops early once every residual is below this.
const SOLVE_TARGET: f64 = 1e-13;
/// A solve counts as having found a solution when every residual is below this.
pub const SOLVED_TOLERANCE: f64 = 1e-9;
/// At most this many steps; a healthy solve needs a handful, turning an edge a quarter round
/// in short steps needs about a hundred.
const MAX_STEPS: usize = 240;
/// How many times a step is retried with more damping before the solve gives up.
const MAX_RETRIES: usize = 14;
/// A solve gives up after this many steps in a row that were not cut short and still hardly
/// got closer ([`HARDLY_CLOSER`]): it sits in a hollow, where no solution is.
const MOST_IDLE_STEPS: usize = 10;
/// A step that takes less than this share off the cost hardly got closer.
const HARDLY_CLOSER: f64 = 1e-3;
/// The finite-difference step, as a share of the model's size.
const DIFFERENCE_STEP: f64 = 1e-7;
/// The longest step any unknown may take at once, as a share of the model's size: big
/// jumps across a model are never what a relation meant.
const MAX_STEP_SHARE: f64 = 0.5;
/// The same for the tries on true angles. A step there moves points across their edges;
/// each straight step lengthens the edge a little (it turns on a tangent, not on the
/// circle), so short steps keep a quarter turn from stretching the edge noticeably.
const MAX_TURNING_STEP_SHARE: f64 = 0.01;
/// How readily a handle moves compared with a point (weights are inverse: smaller moves
/// more).
const HANDLE_WEIGHT: f64 = 0.1;
/// A coordinate that ends within this share of the model's size of where it started is put
/// back exactly (0.1 nm on a 1 m model): what is left is rounding, not a move.
const SNAP_SHARE: f64 = 1e-10;
/// The least share of its length (at the start, and as solved) an edge the goals read keeps
/// in a pull-back; less, and the pull-back is dropped.
const PULL_KEPT_SHARE: f64 = 0.99;
/// At most this many pull-back steps.
const MAX_PULL_STEPS: usize = 40;

/// Something a solve makes true.
#[derive(Clone, Debug)]
pub enum Goal<'a> {
    /// A relation holds.
    Holds(&'a Relation),
    /// A lock against turning: seen along `axis`, the edge from `start` to
    /// `end` keeps the unit direction `reference` it had before the edit.
    KeepsDirection {
        /// The edge's first point.
        start: VertexId,
        /// The edge's second point.
        end: VertexId,
        /// The axis it may not turn about.
        axis: Axis,
        /// Its unit direction before the edit.
        reference: DVec3,
    },
    /// The edge from `start` to `end` keeps the length `length` (metres): what a pull-back
    /// holds when the nearest solution would squash an edge.
    KeepsLength {
        /// The edge's first point.
        start: VertexId,
        /// The edge's second point.
        end: VertexId,
        /// Its length.
        length: f64,
    },
}

impl Goal<'_> {
    /// How many residual rows it gives on `model`.
    fn rows(&self, model: &BlockMeshModel) -> usize {
        match self {
            Goal::Holds(relation) => row_count(relation, model),
            Goal::KeepsDirection { .. } | Goal::KeepsLength { .. } => 1,
        }
    }

    /// Appends its residuals.
    fn push_residuals(&self, at: &impl Positions, scale: f64, out: &mut Vec<f64>) {
        match self {
            Goal::Holds(relation) => push_residuals(relation, at, scale, out),
            Goal::KeepsDirection {
                start,
                end,
                axis,
                reference,
            } => {
                // (u × u₀)·a only sees the parts of u and u₀ across the axis: the turn about it.
                let turned = direction_between(at, *start, *end)
                    .map_or(1.0, |u| u.cross(*reference).dot(axis.vector()));
                out.push(turned);
            }
            Goal::KeepsLength { start, end, length } => {
                let now = at.point(*start).zip(at.point(*end));
                out.push(now.map_or(1.0, |(p, q)| (p.distance(q) - length) / scale));
            }
        }
    }

    /// Its worst residual with positions from `at`: 0 when it holds exactly.
    pub fn worst_residual(&self, at: &impl Positions, scale: f64) -> f64 {
        let mut rows = Vec::with_capacity(self.rows(at.model()));
        self.push_residuals(at, scale, &mut rows);
        max_abs(&rows)
    }

    /// True if its residuals read `unknown`.
    fn reads(&self, model: &BlockMeshModel, unknown: &Unknown) -> bool {
        match (self, unknown) {
            (Goal::Holds(relation), Unknown::Point(id, _)) => relation.touches_point(model, *id),
            (Goal::Holds(relation), Unknown::Handle(line, _, _)) => relation.edges.contains(line),
            (
                Goal::KeepsDirection { start, end, .. } | Goal::KeepsLength { start, end, .. },
                Unknown::Point(id, _),
            ) => id == start || id == end,
            (Goal::KeepsDirection { .. } | Goal::KeepsLength { .. }, Unknown::Handle(..)) => false,
        }
    }
}

/// One unknown of a solve: a single coordinate that may move.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Unknown {
    /// Coordinate `axis` of a point.
    Point(VertexId, Axis),
    /// Coordinate `axis` of handle `index` (see [`handle_points`]) of a line.
    Handle(LineId, usize, Axis),
}

impl Unknown {
    /// The weight of its move in the minimum-norm step: [`HANDLE_WEIGHT`] for a handle, 1
    /// for a point.
    fn weight(self) -> f64 {
        match self {
            Unknown::Point(..) => 1.0,
            Unknown::Handle(..) => HANDLE_WEIGHT,
        }
    }

    /// Its axis.
    fn axis(self) -> Axis {
        match self {
            Unknown::Point(_, axis) | Unknown::Handle(_, _, axis) => axis,
        }
    }
}

/// What a solve gets.
#[derive(Clone, Debug)]
pub struct Problem<'a> {
    /// What must hold.
    pub goals: Vec<Goal<'a>>,
    /// What may move; everything else stays as the model has it.
    pub unknowns: Vec<Unknown>,
    /// The model's size ([`crate::model_scale`]).
    pub scale: f64,
}

/// What a solve found.
#[derive(Clone, Debug, PartialEq)]
pub struct Outcome {
    /// True if every goal holds (within [`SOLVED_TOLERANCE`]).
    pub is_solved: bool,
    /// Where each point with an unknown ended up.
    pub points: BTreeMap<VertexId, DVec3>,
    /// Where each handle with an unknown ended up, by line and handle index.
    pub handles: BTreeMap<(LineId, usize), DVec3>,
    /// The worst residual of each goal at the end, in the problem's order: the goals in the
    /// way are the ones still above [`SOLVED_TOLERANCE`].
    pub goal_errors: Vec<f64>,
}

/// The model with a solve's trial positions laid over it.
struct Trial<'m> {
    model: &'m BlockMeshModel,
    points: BTreeMap<VertexId, DVec3>,
    handles: BTreeMap<(LineId, usize), DVec3>,
    /// True while directions are divided by the lengths of the model (the first try), false
    /// for true unit vectors (the second).
    holds_lengths: bool,
}

impl Positions for Trial<'_> {
    fn model(&self) -> &BlockMeshModel {
        self.model
    }

    fn reference_length(&self, a: VertexId, b: VertexId) -> Option<f64> {
        if self.holds_lengths {
            Some(self.model.point(a)?.distance(self.model.point(b)?))
        } else {
            Some(self.point(a)?.distance(self.point(b)?))
        }
    }

    fn point(&self, id: VertexId) -> Option<DVec3> {
        self.points
            .get(&id)
            .copied()
            .or_else(|| self.model.point(id))
    }

    fn edge(&self, id: LineId) -> Option<(DVec3, DVec3, Cow<'_, LineShape>)> {
        let line = self.model.line(id)?;
        let (start, end) = (self.point(line.start)?, self.point(line.end)?);
        let mut moved = self.handles.range((id, 0)..=(id, usize::MAX)).peekable();
        if moved.peek().is_none() {
            return Some((start, end, Cow::Borrowed(&line.shape)));
        }
        let shape = moved.fold(line.shape.clone(), |shape, ((_, index), at)| {
            with_handle_moved(&shape, *index, *at)
        });
        Some((start, end, Cow::Owned(shape)))
    }
}

impl Trial<'_> {
    /// The value of `unknown` now, in metres.
    fn value(&self, unknown: Unknown) -> f64 {
        let at = match unknown {
            Unknown::Point(id, _) => self.points[&id],
            Unknown::Handle(line, index, _) => self.handles[&(line, index)],
        };
        at[unknown.axis().index()]
    }

    /// Sets `unknown` to `value` (metres).
    fn set(&mut self, unknown: Unknown, value: f64) {
        let at = match unknown {
            Unknown::Point(id, _) => self.points.get_mut(&id),
            Unknown::Handle(line, index, _) => self.handles.get_mut(&(line, index)),
        }
        .expect("every unknown has a trial position");
        at[unknown.axis().index()] = value;
    }
}

/// Solves `problem` on `model` (which is not changed): see the module documentation.
///
/// The first try holds the lengths directions are divided by, for the smallest move; if
/// it gets there only by squashing an edge it reads (to under `LEAST_KEPT_SHARE` of its
/// length), a second try on true unit vectors turns things instead. True angles have flat
/// spots: an edge exactly across the axis it should run along is as far off as it gets, so
/// no small turn looks better than another and the steps go nowhere. If the second try
/// fails, a third starts from a nudge (`NUDGE_SHARE`) off that balance; a real
/// contradiction fails that one too.
pub fn solve(model: &BlockMeshModel, problem: &Problem) -> Outcome {
    let first = attempt(model, problem, true, 0.0);
    if first.is_solved && !squashes_an_edge(model, problem, &first) {
        return first;
    }
    let second = attempt(model, problem, false, 0.0);
    if second.is_solved {
        return second;
    }
    let third = attempt(model, problem, false, NUDGE_SHARE);
    if third.is_solved { third } else { second }
}

/// How far the third try of a solve nudges the unknowns off a balance, as a share of the
/// model's size (each by a different amount, so no symmetry survives).
const NUDGE_SHARE: f64 = 1e-3;

/// The least share of its length an edge whose direction a goal reads may keep in the
/// first try of a solve.
const LEAST_KEPT_SHARE: f64 = 0.5;

/// True if `outcome` leaves an edge whose direction a goal reads with less than
/// [`LEAST_KEPT_SHARE`] of its length.
fn squashes_an_edge(model: &BlockMeshModel, problem: &Problem, outcome: &Outcome) -> bool {
    let at = |id: VertexId| outcome.points.get(&id).copied().or_else(|| model.point(id));
    read_edges(model, &problem.goals).into_iter().any(|(a, b)| {
        match (model.point(a), model.point(b), at(a), at(b)) {
            (Some(a0), Some(b0), Some(a1), Some(b1)) => {
                a1.distance(b1) < LEAST_KEPT_SHARE * a0.distance(b0)
            }
            _ => false,
        }
    })
}

/// The ends of every edge whose direction or length `goals` read.
fn read_edges(model: &BlockMeshModel, goals: &[Goal]) -> Vec<(VertexId, VertexId)> {
    goals
        .iter()
        .flat_map(|goal| match goal {
            Goal::Holds(relation) => relation
                .edges
                .iter()
                .filter_map(|id| model.line(*id).map(|line| (line.start, line.end)))
                .collect::<Vec<_>>(),
            Goal::KeepsDirection { start, end, .. } | Goal::KeepsLength { start, end, .. } => {
                vec![(*start, *end)]
            }
        })
        .collect()
}

/// One try of a solve, with directions divided by the model's lengths (`holds_lengths`) or
/// by the trial's own (true unit vectors), the unknowns nudged off their start by up to
/// `nudge` shares of the model's size.
fn attempt(model: &BlockMeshModel, problem: &Problem, holds_lengths: bool, nudge: f64) -> Outcome {
    let scale = problem.scale;
    let (mut trial, unknowns) = Trial::start(model, problem, holds_lengths);
    // Where everything started: what the pull-back and the snap return to.
    let anchor: Vec<f64> = unknowns.iter().map(|u| trial.value(*u)).collect();
    if nudge > 0.0 {
        for (j, unknown) in unknowns.iter().enumerate() {
            let shift = nudge * scale * (1.7 * j as f64 + 1.0).sin();
            trial.set(*unknown, trial.value(*unknown) + shift);
        }
    }
    let weights: Vec<f64> = unknowns.iter().map(|u| u.weight()).collect();
    let goals = &problem.goals;
    let system = System::new(model, goals, &unknowns, &weights, scale);
    let mut residuals = system.approach(&mut trial);
    if max_abs(&residuals) <= SOLVED_TOLERANCE && !unknowns.is_empty() {
        residuals = system.settle_near(&mut trial, &anchor, residuals);
    }
    let rows = &system.row_starts;
    let goal_errors = (rows.windows(2))
        .map(|row| max_abs(&residuals[row[0]..row[1]]))
        .collect();
    Outcome {
        is_solved: max_abs(&residuals) <= SOLVED_TOLERANCE,
        points: trial.points,
        handles: trial.handles,
        goal_errors,
    }
}

impl<'a> Trial<'a> {
    /// The points and handles of the problem's unknowns where the model has them, and the
    /// unknowns; those whose element vanished are dropped rather than trusted.
    fn start(
        model: &'a BlockMeshModel,
        problem: &Problem,
        holds_lengths: bool,
    ) -> (Self, Vec<Unknown>) {
        let mut trial = Self {
            model,
            points: BTreeMap::new(),
            handles: BTreeMap::new(),
            holds_lengths,
        };
        let mut unknowns = Vec::new();
        for unknown in &problem.unknowns {
            let is_there = match *unknown {
                Unknown::Point(id, _) => {
                    let at = model.point(id);
                    trial.points.extend(at.map(|at| (id, at)));
                    at.is_some()
                }
                Unknown::Handle(line, index, _) => {
                    let handles = (model.edge(line))
                        .map(|(start, end, shape)| handle_points(start, end, &shape));
                    let at = handles.and_then(|handles| handles.get(index).copied());
                    trial.handles.extend(at.map(|at| ((line, index), at)));
                    at.is_some()
                }
            };
            if is_there {
                unknowns.push(*unknown);
            }
        }
        (trial, unknowns)
    }
}

/// The Jacobian of `goals` over `unknowns` at the model as it is (row-major, rows ×
/// unknowns, per unit share of `scale`), and each goal's first row with the total at the
/// end: what [`super::freedom`] counts degrees of freedom with. Unknowns whose element is
/// missing get zero columns.
pub(crate) fn jacobian_at(
    model: &BlockMeshModel,
    goals: &[Goal],
    unknowns: &[Unknown],
    scale: f64,
) -> (Vec<f64>, Vec<usize>) {
    let mut trial = Trial {
        model,
        points: BTreeMap::new(),
        handles: BTreeMap::new(),
        holds_lengths: false,
    };
    for unknown in unknowns {
        match *unknown {
            Unknown::Point(id, _) => {
                let at = model.point(id).unwrap_or_default();
                trial.points.insert(id, at);
            }
            Unknown::Handle(line, index, _) => {
                let at = model
                    .edge(line)
                    .and_then(|(start, end, shape)| {
                        handle_points(start, end, &shape).get(index).copied()
                    })
                    .unwrap_or_default();
                trial.handles.insert((line, index), at);
            }
        }
    }
    let weights = vec![1.0; unknowns.len()];
    let system = System::new(model, goals, unknowns, &weights, scale);
    let jacobian = differentiate(
        &mut trial,
        goals,
        unknowns,
        &system.readers,
        &system.row_starts,
        scale,
    );
    (jacobian, system.row_starts)
}

#[cfg(test)]
mod tests {
    use super::super::RelationKind;
    use super::super::measure::is_met;
    use super::*;
    use crate::model_scale;
    use crate::relations::solve::system::cholesky_solve;
    use crate::{Line, ModelCommand, Vertex};

    /// Points at `positions`, straight lines between consecutive pairs.
    fn model_with_lines(positions: &[DVec3]) -> (BlockMeshModel, Vec<VertexId>, Vec<LineId>) {
        let mut model = BlockMeshModel::new();
        let mut commands = Vec::new();
        let mut points = Vec::new();
        for position in positions {
            let id = model.allocate_vertex_id();
            points.push(id);
            commands.push(ModelCommand::add_vertex(id, Vertex::at(*position)));
        }
        let mut lines = Vec::new();
        for pair in points.chunks(2) {
            let id = model.allocate_line_id();
            lines.push(id);
            commands.push(ModelCommand::add_line(
                id,
                Line {
                    start: pair[0],
                    end: pair[1],
                    shape: LineShape::Straight,
                },
            ));
        }
        crate::History::new()
            .execute(&mut model, "test", commands)
            .unwrap();
        (model, points, lines)
    }

    /// Every coordinate of `points` as unknowns.
    fn free(points: &[VertexId]) -> Vec<Unknown> {
        points
            .iter()
            .flat_map(|p| Axis::ALL.map(|a| Unknown::Point(*p, a)))
            .collect()
    }

    /// The model with the outcome's points moved.
    fn moved(model: &BlockMeshModel, outcome: &Outcome) -> BlockMeshModel {
        let mut after = model.clone();
        for (id, at) in &outcome.points {
            let mut vertex = after.vertex(*id).unwrap().clone();
            vertex.world_position = *at;
            ModelCommand::set_vertex(*id, vertex)
                .apply(&mut after)
                .unwrap();
        }
        after
    }

    #[test]
    fn a_slanted_edge_turns_about_its_middle_onto_the_axis() {
        let (model, points, lines) = model_with_lines(&[DVec3::ZERO, DVec3::new(1.0, 0.2, 0.0)]);
        let relation = Relation::new(RelationKind::AlongAxis(Axis::X), vec![lines[0]], vec![]);
        let problem = Problem {
            goals: vec![Goal::Holds(&relation)],
            unknowns: free(&points),
            scale: model_scale(&model),
        };
        let outcome = solve(&model, &problem);
        assert!(outcome.is_solved, "{outcome:?}");
        let after = moved(&model, &outcome);
        assert!(is_met(&relation, &after, 1.0));
        let (a, b) = (outcome.points[&points[0]], outcome.points[&points[1]]);
        assert!(
            (a.y - 0.1).abs() < 1e-6 && (b.y - 0.1).abs() < 1e-6,
            "{a} {b}"
        );
        assert!(((a + b) / 2.0).distance(DVec3::new(0.5, 0.1, 0.0)) < 1e-6);
    }

    #[test]
    fn fixed_points_stay_and_the_free_end_does_the_work() {
        let (model, points, lines) = model_with_lines(&[
            DVec3::ZERO,
            DVec3::X,
            DVec3::new(0.0, 1.0, 0.0),
            DVec3::new(1.0, 1.3, 0.0),
        ]);
        let relation = Relation::new(RelationKind::Parallel, vec![lines[0], lines[1]], vec![]);
        let problem = Problem {
            goals: vec![Goal::Holds(&relation)],
            unknowns: free(&points[3..]),
            scale: model_scale(&model),
        };
        let outcome = solve(&model, &problem);
        assert!(outcome.is_solved);
        assert!(!outcome.points.contains_key(&points[0]));
        let end = outcome.points[&points[3]];
        assert!((end.y - 1.0).abs() < 1e-9);
        assert_eq!(
            (end.x, end.z),
            (1.0, 0.0),
            "straight down to the nearest place, bit for bit: no sideways drift"
        );
    }

    #[test]
    fn contradicting_goals_are_reported_not_hidden() {
        let (model, points, lines) =
            model_with_lines(&[DVec3::ZERO, DVec3::X, DVec3::Y, DVec3::new(1.0, 1.0, 0.0)]);
        let parallel = Relation::new(RelationKind::Parallel, vec![lines[0], lines[1]], vec![]);
        let perpendicular = Relation::new(
            RelationKind::Perpendicular,
            vec![lines[0], lines[1]],
            vec![],
        );
        let problem = Problem {
            goals: vec![Goal::Holds(&parallel), Goal::Holds(&perpendicular)],
            unknowns: free(&points),
            scale: model_scale(&model),
        };
        let outcome = solve(&model, &problem);
        assert!(!outcome.is_solved);
        assert!(outcome.goal_errors.iter().any(|e| *e > SOLVED_TOLERANCE));
    }

    #[test]
    fn a_lock_against_turning_lets_the_edge_slide_but_not_turn() {
        let (model, points, lines) = model_with_lines(&[DVec3::ZERO, DVec3::X]);
        let fixed_length =
            Relation::new(RelationKind::FixedLength, vec![lines[0]], vec![]).with_value(2.0);
        let problem = Problem {
            goals: vec![
                Goal::Holds(&fixed_length),
                Goal::KeepsDirection {
                    start: points[0],
                    end: points[1],
                    axis: Axis::Z,
                    reference: DVec3::X,
                },
            ],
            unknowns: free(&points[1..]),
            scale: model_scale(&model),
        };
        let outcome = solve(&model, &problem);
        assert!(outcome.is_solved);
        let end = outcome.points[&points[1]];
        assert!(end.distance(DVec3::X * 2.0) < 1e-9, "{end}");
    }

    #[test]
    fn an_edge_exactly_across_its_axis_turns_instead_of_squashing() {
        let (model, points, lines) = model_with_lines(&[DVec3::ZERO, DVec3::Y]);
        let relation = Relation::new(RelationKind::AlongAxis(Axis::X), vec![lines[0]], vec![]);
        let problem = Problem {
            goals: vec![Goal::Holds(&relation)],
            unknowns: free(&points),
            scale: model_scale(&model),
        };
        let outcome = solve(&model, &problem);
        assert!(outcome.is_solved, "{outcome:?}");
        let (a, b) = (outcome.points[&points[0]], outcome.points[&points[1]]);
        assert!(
            (a.distance(b) - 1.0).abs() < 0.05,
            "about as long as it was: {a} {b}"
        );
        assert!((a.y - b.y).abs() < 1e-9 && (a.z - b.z).abs() < 1e-9);
        assert_eq!(
            (a.z, b.z),
            (0.0, 0.0),
            "the nudge that broke the balance is taken back exactly"
        );
    }

    #[test]
    fn cholesky_solves_and_refuses_what_is_not_positive() {
        let a = [4.0, 2.0, 2.0, 3.0];
        let x = cholesky_solve(&a, 2, &[2.0, 1.0]).unwrap();
        assert!((4.0 * x[0] + 2.0 * x[1] - 2.0).abs() < 1e-12);
        assert!((2.0 * x[0] + 3.0 * x[1] - 1.0).abs() < 1e-12);
        assert!(cholesky_solve(&[1.0, 2.0, 2.0, 1.0], 2, &[1.0, 1.0]).is_none());
    }
}
