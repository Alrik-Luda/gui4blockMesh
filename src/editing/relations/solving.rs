//! Solving the relations an edit touched.

use super::{ConflictPolicy, Refusal, SettledEdit, describe};
use crate::editing::apply_to_scratch;
use crate::editing::edge_shapes::arc_by_angle;
use crate::editing::relations::keepers::{
    Held, Keeper, STILL_SHARE, driven, goal_of, keeper_text, keepers_in_play, stages, tiers,
};
use crate::editing::transform::commands_to_move;
use mesh_model::model_scale;
use mesh_model::relations::measure::{Positions, face_limit_problem};
use mesh_model::relations::pinned_coordinates;
use mesh_model::relations::solve::{Goal, Outcome, Problem, SOLVED_TOLERANCE, solve};
use mesh_model::{
    BlockMeshModel, LineShape, ModelCommand, Relation, VertexId, handle_points, with_handle_moved,
};
use std::collections::{BTreeMap, BTreeSet};
use text_src::{Message, ReportId};

/// Solves the relations the edit touched and those `forced`; where that reshapes a face
/// beyond its limits, breaks the relation that did it, if the policy allows, and solves again
/// without it. Returns the names of the broken ones.
pub(super) fn solve_within_limits(
    model: &BlockMeshModel,
    after: &mut BlockMeshModel,
    relations: &mut Vec<Relation>,
    policy: ConflictPolicy,
    forced: &[Relation],
    settled: &mut SettledEdit,
) -> Result<Vec<String>, Refusal> {
    let (unsolved, n_commands) = (after.clone(), settled.commands.len());
    let mut broken = Vec::new();
    loop {
        let indices: Vec<usize> = (forced.iter())
            .filter_map(|relation| relations.iter().position(|r| r == relation))
            .collect();
        broken.extend(solve_relations(
            model, after, relations, policy, &indices, settled,
        )?);
        // The areas held; were the faces reshaped too far for it?
        let too_far: Vec<(usize, Message<ReportId>)> = (relations.iter().enumerate())
            .filter_map(|(i, relation)| {
                let limits = relation.limits.unwrap_or_default();
                face_limit_problem(relation, model, after, limits).map(|reason| (i, reason))
            })
            .collect();
        if too_far.is_empty() {
            return Ok(broken);
        }
        let names = (too_far.iter()).map(|(i, _)| describe(&relations[*i], model));
        let names: Vec<String> = names.collect();
        // A relation being added is not broken to make way for itself.
        let standing = &model.settings().relations;
        let can_break = (too_far.iter()).all(|(i, _)| standing.contains(&relations[*i]));
        if policy == ConflictPolicy::Refuse || !can_break {
            return Err(Refusal {
                in_the_way: names,
                can_break,
                reasons: too_far.into_iter().map(|(_, reason)| reason).collect(),
            });
        }
        // Break them and solve again without them, from the edit as it was.
        broken.extend(names.into_iter().rev());
        for (i, _) in too_far.iter().rev() {
            relations.remove(*i);
        }
        *after = unsolved.clone();
        settled.commands.truncate(n_commands);
        settled.moved_corners.clear();
    }
}

/// Solves the relations the edit touched on `after`, stage by stage, and adds the moves to
/// `settled`; with [`ConflictPolicy::Break`], removes relations in the way from `relations`
/// (and starts over without them) and returns them in words.
pub(super) fn solve_relations(
    before: &BlockMeshModel,
    after: &mut BlockMeshModel,
    relations: &mut Vec<Relation>,
    policy: ConflictPolicy,
    forced: &[usize],
    settled: &mut SettledEdit,
) -> Result<Vec<String>, Refusal> {
    let scale = model_scale(after);
    let driven = driven(before, after, scale);
    let fixed = pinned_coordinates(after, &after.settings().locks);
    // Forced relations, by value: breaking one shifts the indices of the rest.
    let forced: Vec<Relation> = forced
        .iter()
        .filter_map(|i| relations.get(*i).cloned())
        .collect();
    let (start, n_commands) = (after.clone(), settled.commands.len());
    let mut broken = Vec::new();
    'over: loop {
        *after = start.clone();
        settled.commands.truncate(n_commands);
        settled.moved_corners.clear();
        let held = Held {
            model: &start,
            driven: &driven,
            fixed: &fixed,
        };
        let keepers = keepers_in_play(&start, before, relations, &held, &forced);
        for stage in stages(&keepers, &start, relations, &held) {
            let in_the_way = match solve_stage(&stage, before, after, relations, &held, scale) {
                Ok((moves, moved_corners)) => {
                    let _ = apply_to_scratch(after, &moves);
                    settled.commands.extend(moves);
                    settled.moved_corners.extend(moved_corners);
                    continue;
                }
                Err(in_the_way) => in_the_way,
            };
            let has_new_relation = keepers.iter().any(|k| match k {
                Keeper::Relation(index) => {
                    !before.settings().relations.contains(&relations[*index])
                }
                Keeper::Direction { .. } => false,
            });
            let worst_relation = in_the_way
                .iter()
                .filter_map(|(keeper, error)| match keeper {
                    Keeper::Relation(index) => Some((*index, *error)),
                    Keeper::Direction { .. } => None,
                })
                .max_by(|a, b| a.1.total_cmp(&b.1))
                .map(|(index, _)| index);
            let can_break = !has_new_relation
                && in_the_way
                    .iter()
                    .all(|(keeper, _)| matches!(keeper, Keeper::Relation(_)));
            match (policy, worst_relation) {
                (ConflictPolicy::Break, Some(index)) if can_break => {
                    broken.push(describe(&relations[index], before));
                    relations.remove(index);
                    continue 'over;
                }
                _ => {
                    return Err(Refusal {
                        in_the_way: in_the_way
                            .iter()
                            .map(|(keeper, _)| keeper_text(*keeper, relations, before))
                            .collect(),
                        can_break,
                        reasons: Vec::new(),
                    });
                }
            }
        }
        // Corners moved in more than one stage are told once, with their whole move.
        let mut whole: BTreeMap<VertexId, f64> = BTreeMap::new();
        for (id, _) in &settled.moved_corners {
            if let (Some(from), Some(to)) = (start.point(*id), after.point(*id)) {
                whole.insert(*id, from.distance(to));
            }
        }
        settled.moved_corners = whole.into_iter().collect();
        return Ok(broken);
    }
}

/// What a solved stage does: its commands, and the block corners they move with how far.
pub(super) type StageMoves = (Vec<ModelCommand>, Vec<(VertexId, f64)>);

/// Solves one stage on `model` (see the module documentation): nothing if its goals hold
/// already, else the moves of the first tier that meets them, with the block corners they
/// move and how far. `Err` with the keepers still in the way (and how far off) if no tier
/// does.
pub(super) fn solve_stage(
    stage: &[Keeper],
    before: &BlockMeshModel,
    model: &BlockMeshModel,
    relations: &[Relation],
    held: &Held,
    scale: f64,
) -> Result<StageMoves, Vec<(Keeper, f64)>> {
    let goals: Vec<Goal> = stage
        .iter()
        .map(|k| goal_of(*k, relations, before, model))
        .collect();
    let errors: Vec<f64> = goals
        .iter()
        .map(|goal| goal.worst_residual(model, scale))
        .collect();
    if errors.iter().all(|e| *e <= SOLVED_TOLERANCE) {
        return Ok((Vec::new(), Vec::new()));
    }
    let mut last_errors = errors;
    for unknowns in tiers(stage, model, relations, held) {
        let outcome = solve(
            model,
            &Problem {
                goals: goals.clone(),
                unknowns,
                scale,
            },
        );
        if outcome.is_solved {
            let in_a_block: BTreeSet<VertexId> = model
                .iter_blocks()
                .flat_map(|(_, block)| block.vertices)
                .collect();
            let moved_corners = outcome
                .points
                .iter()
                .filter(|(id, _)| in_a_block.contains(id))
                .filter_map(|(id, at)| {
                    let distance = model.point(*id)?.distance(*at);
                    (distance > STILL_SHARE * scale).then_some((*id, distance))
                })
                .collect();
            return Ok((commands_for_outcome(model, &outcome, scale), moved_corners));
        }
        last_errors = outcome.goal_errors;
    }
    Err(stage
        .iter()
        .copied()
        .zip(last_errors)
        .filter(|(_, error)| *error > SOLVED_TOLERANCE)
        .collect())
}

/// The commands that put the solved positions into the model: each moved point with its
/// curves following (as a move does), then the bent handles, each curve in the form it had.
pub(super) fn commands_for_outcome(
    model: &BlockMeshModel,
    outcome: &Outcome,
    scale: f64,
) -> Vec<ModelCommand> {
    let mut scratch = model.clone();
    let mut commands = Vec::new();
    for (id, at) in &outcome.points {
        let Some(now) = scratch.vertex(*id).map(|v| v.world_position) else {
            continue;
        };
        if now == *at {
            continue;
        }
        // Coordinates the solve did not move go in untouched: the move is built per axis,
        // so a zero there stays an exact zero.
        let moved = commands_to_move(&scratch, &BTreeSet::from([*id]), *at - now);
        let _ = apply_to_scratch(&mut scratch, &moved);
        commands.extend(moved);
    }
    for ((id, index), at) in &outcome.handles {
        let Some(line) = scratch.line(*id).cloned() else {
            continue;
        };
        let (Some(start), Some(end)) = (
            scratch.vertex(line.start).map(|v| v.world_position),
            scratch.vertex(line.end).map(|v| v.world_position),
        ) else {
            continue;
        };
        if handle_points(start, end, &line.shape)
            .get(*index)
            .is_some_and(|now| now.distance(*at) <= STILL_SHARE * scale)
        {
            continue;
        }
        let through = with_handle_moved(&line.shape, *index, *at);
        let shape = match line.shape {
            // An arc given by angle and axis stays one, the same curve.
            LineShape::ArcAngleAxis { .. } => arc_by_angle(start, end, &through).unwrap_or(through),
            _ => through,
        };
        if shape != line.shape {
            let command = ModelCommand::set_line(*id, mesh_model::Line { shape, ..line });
            let _ = command.apply(&mut scratch);
            commands.push(command);
        }
    }
    commands
}
