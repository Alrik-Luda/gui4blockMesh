//! Degrees of freedom: how much of the related geometry the relations and locks pin down.
//!
//! The question a CAD sketcher answers with "under-defined", "fully defined" and
//! "over-defined", asked of the whole model at once:
//!
//! - The *unknowns* are the coordinates of every point a relation or a lock names, and the
//!   handles the relations read (arc points, tangent spline pins), less the locked
//!   coordinates and the anchored points: those are the ground.
//! - The *equations* are the relations' residuals and the locks against turning. Their
//!   Jacobian at the model as it is says which small moves keep every one of them true.
//! - A *free* direction is such a move. An element's degrees of freedom are how many
//!   independent free directions move it (its points, and the handles read on it): 0 is
//!   fully defined, all of its coordinates is free (nothing holds it), anything between is
//!   partly defined. Without a lock or an anchored point nothing is fully defined, since
//!   the whole drawing can still slide: being fully defined takes a chain back to the
//!   ground.
//! - A relation is *over-defined* (redundant) when its equations say nothing the relations
//!   and locks before it did not already say: two ways of keeping one thing, which a solve
//!   cannot tell apart from a contradiction the moment either is touched.
//!
//! The rank tests run on the rows scaled to unit length, by Gram–Schmidt (twice, for
//! rounding) in settings order, locks first; a row that is less than `DEPENDENT_SHARE` of
//! itself after taking out the rows before it adds nothing. The counts are of small moves:
//! at a singular place (an arc exactly flat, two edges exactly on top of each other) they
//! may say more freedom than a finite move has.

use std::collections::{BTreeMap, BTreeSet};

use super::measure::model_scale;
use super::solve::{Goal, Unknown, jacobian_at};
use super::{LockAxes, LockedElement, RelatedElement, pinned_coordinates};
use crate::ids::{LineId, VertexId};
use crate::model::BlockMeshModel;
use crate::vector::Axis;
use text_src::Message;

/// A row that keeps less than this share of its length after taking out the rows before
/// it adds nothing new.
const DEPENDENT_SHARE: f64 = 1e-6;

/// How much an element is pinned down.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Definition {
    /// Nothing holds it: every coordinate may still move.
    Free(usize),
    /// Some of its coordinates are held: this many free directions are left.
    Partly(usize),
    /// Held through a chain back to the ground: it cannot move.
    Fully,
}

impl Definition {
    /// In words, for the window and the marks: "3 free", "fully defined".
    pub fn text(self) -> String {
        let message = match self {
            Definition::Free(n) => {
                Message::new(text_src::status::relations::FREE).with("n_free", n)
            }
            Definition::Partly(n) => {
                Message::new(text_src::status::relations::PARTLY_FREE).with("n_free", n)
            }
            Definition::Fully => Message::new(text_src::status::relations::FULLY_DEFINED),
        };
        message.resolve()
    }
}

/// What [`count`] found.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Freedom {
    /// Per relation, in the settings' order: true if it is over-defined (redundant).
    pub redundant: Vec<bool>,
    /// For every element a relation names: how much it is pinned down.
    pub elements: BTreeMap<RelatedElement, Definition>,
    /// Free directions of all the related geometry together.
    pub total_free: usize,
}

impl Freedom {
    /// The number of over-defined relations.
    pub fn n_redundant(&self) -> usize {
        self.redundant.iter().filter(|r| **r).count()
    }
}

/// Counts the degrees of freedom of the related geometry of `model` (see the module
/// documentation).
pub fn count(model: &BlockMeshModel) -> Freedom {
    let settings = model.settings();
    let relations = &settings.relations;
    if relations.is_empty() {
        return Freedom::default();
    }
    let scale = model_scale(model);
    let fixed = pinned_coordinates(model, &settings.locks);
    // The unknowns: every coordinate of the named points that is not locked, and the
    // handles read.
    let mut points: BTreeSet<VertexId> = BTreeSet::new();
    let mut handles: BTreeSet<(LineId, usize)> = BTreeSet::new();
    let mut element_handles: BTreeMap<LineId, Vec<usize>> = BTreeMap::new();
    for relation in relations {
        points.extend(relation.points.iter().copied());
        for id in &relation.edges {
            if let Some(line) = model.line(*id) {
                points.extend([line.start, line.end]);
            }
        }
        for (line, index) in relation.read_handles(model) {
            handles.insert((line, index));
            element_handles.entry(line).or_default().push(index);
        }
    }
    let direction_locks = direction_goals(model, &settings.locks);
    for goal in &direction_locks {
        if let Goal::KeepsDirection { start, end, .. } = goal {
            points.extend([*start, *end]);
        }
    }
    let mut unknowns = Vec::new();
    for point in &points {
        let flags = fixed.get(point).copied().unwrap_or_default();
        unknowns.extend(
            Axis::ALL
                .into_iter()
                .filter(|axis| !flags[axis.index()])
                .map(|axis| Unknown::Point(*point, axis)),
        );
    }
    for (line, index) in &handles {
        unknowns.extend(Axis::ALL.map(|axis| Unknown::Handle(*line, *index, axis)));
    }
    let n = unknowns.len();
    // The equations: locks first (they are the ground), then the relations in order.
    let mut goals: Vec<Goal> = direction_locks;
    let n_locks = goals.len();
    goals.extend(relations.iter().map(Goal::Holds));
    let (jacobian, row_starts) = jacobian_at(model, &goals, &unknowns, scale);
    let mut basis: Vec<Vec<f64>> = Vec::new();
    let mut redundant = Vec::with_capacity(relations.len());
    for (g, goal) in goals.iter().enumerate() {
        let rows: Vec<Vec<f64>> = (row_starts[g]..row_starts[g + 1])
            .map(|r| jacobian[r * n..(r + 1) * n].to_vec())
            .collect();
        let own_rank = rank_of(&rows);
        let mut added = 0;
        for row in rows {
            if let Some(direction) = orthogonal_part(&basis, row) {
                basis.push(direction);
                added += 1;
            }
        }
        if g >= n_locks {
            redundant.push(added < own_rank && matches!(goal, Goal::Holds(_)));
        }
    }
    let total_free = n - basis.len();
    // An element's freedom: how many independent free directions move its coordinates.
    let column = |u: &Unknown| unknowns.iter().position(|v| v == u);
    let mut elements = BTreeMap::new();
    for relation in relations {
        for element in relation.elements() {
            if elements.contains_key(&element) {
                continue;
            }
            let mut columns = Vec::new();
            let mut n_coordinates = 0;
            let mut push_point = |p: VertexId, columns: &mut Vec<usize>| {
                for axis in Axis::ALL {
                    n_coordinates += 1;
                    columns.extend(column(&Unknown::Point(p, axis)));
                }
            };
            match element {
                RelatedElement::Point(p) => push_point(p, &mut columns),
                RelatedElement::Edge(id) => {
                    if let Some(line) = model.line(id) {
                        push_point(line.start, &mut columns);
                        push_point(line.end, &mut columns);
                    }
                    for index in element_handles.get(&id).into_iter().flatten() {
                        for axis in Axis::ALL {
                            n_coordinates += 1;
                            columns.extend(column(&Unknown::Handle(id, *index, axis)));
                        }
                    }
                }
            }
            // Rows of the projector onto the free directions, I − QᵀQ, at those columns.
            let projected: Vec<Vec<f64>> = columns
                .iter()
                .map(|c| {
                    let mut row = vec![0.0; n];
                    row[*c] = 1.0;
                    for q in &basis {
                        let weight = q[*c];
                        if weight != 0.0 {
                            row.iter_mut().zip(q).for_each(|(r, qv)| *r -= weight * qv);
                        }
                    }
                    row
                })
                .collect();
            // These rows are at most of unit length (a column of the identity, less its
            // part along the equations): one that is next to nothing is rounding, and
            // would look like a whole direction once scaled up.
            let projected: Vec<Vec<f64>> = projected
                .into_iter()
                .filter(|row| norm(row) > DEPENDENT_SHARE)
                .collect();
            let free = rank_of(&projected);
            let definition = if free == 0 {
                Definition::Fully
            } else if free >= n_coordinates {
                Definition::Free(free)
            } else {
                Definition::Partly(free)
            };
            elements.insert(element, definition);
        }
    }
    Freedom {
        redundant,
        elements,
        total_free,
    }
}

/// The locks against turning as goals (each locked edge keeps its direction now).
fn direction_goals<'a>(
    model: &BlockMeshModel,
    locks: &BTreeMap<LockedElement, LockAxes>,
) -> Vec<Goal<'a>> {
    let mut goals = Vec::new();
    for (element, axes) in locks {
        for (start, end) in element.edge_ends(model) {
            let Some(reference) = model
                .vertex(start)
                .zip(model.vertex(end))
                .and_then(|(p, q)| (q.world_position - p.world_position).try_normalize())
            else {
                continue;
            };
            for axis in Axis::ALL {
                if axes.rotation[axis.index()] {
                    goals.push(Goal::KeepsDirection {
                        start,
                        end,
                        axis,
                        reference,
                    });
                }
            }
        }
    }
    goals
}

/// The part of `row` (scaled to unit length) that the unit, mutually orthogonal `basis`
/// rows do not already have, scaled to unit length; `None` if that is less than
/// `DEPENDENT_SHARE` of it (or the row is zero).
fn orthogonal_part(basis: &[Vec<f64>], mut row: Vec<f64>) -> Option<Vec<f64>> {
    let length = norm(&row);
    if length == 0.0 || !length.is_finite() {
        return None;
    }
    row.iter_mut().for_each(|v| *v /= length);
    // Twice: one pass leaves rounding that a second takes out.
    for _ in 0..2 {
        for q in basis {
            let along: f64 = row.iter().zip(q).map(|(a, b)| a * b).sum();
            row.iter_mut().zip(q).for_each(|(r, qv)| *r -= along * qv);
        }
    }
    let left = norm(&row);
    (left > DEPENDENT_SHARE).then(|| row.into_iter().map(|v| v / left).collect())
}

/// The number of independent rows among `rows`.
fn rank_of(rows: &[Vec<f64>]) -> usize {
    let mut basis = Vec::new();
    for row in rows {
        if let Some(direction) = orthogonal_part(&basis, row.clone()) {
            basis.push(direction);
        }
    }
    basis.len()
}

/// The Euclidean length.
fn norm(values: &[f64]) -> f64 {
    values.iter().map(|v| v * v).sum::<f64>().sqrt()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Line, LineShape, ModelCommand, Relation, RelationKind, Vertex};

    /// Two loose edges: (p0 p1) along X at the origin, (p2 p3) one up.
    fn two_edges() -> (BlockMeshModel, [VertexId; 4], [LineId; 2]) {
        let mut model = BlockMeshModel::new();
        let at = [
            glam::DVec3::ZERO,
            glam::DVec3::X,
            glam::DVec3::Y,
            glam::DVec3::new(1.0, 1.0, 0.0),
        ];
        let points: [VertexId; 4] = std::array::from_fn(|_| model.allocate_vertex_id());
        let lines: [LineId; 2] = std::array::from_fn(|_| model.allocate_line_id());
        let mut commands: Vec<ModelCommand> = points
            .iter()
            .zip(at)
            .map(|(id, p)| ModelCommand::add_vertex(*id, Vertex::at(p)))
            .collect();
        for (line, [a, b]) in lines.iter().zip([[0, 1], [2, 3]]) {
            commands.push(ModelCommand::add_line(
                *line,
                Line {
                    start: points[a],
                    end: points[b],
                    shape: LineShape::Straight,
                },
            ));
        }
        crate::History::new()
            .execute(&mut model, "test", commands)
            .unwrap();
        (model, points, lines)
    }

    /// `model` with `relations` and the points `locked` locked in place.
    fn with(
        mut model: BlockMeshModel,
        relations: Vec<Relation>,
        locked: &[VertexId],
    ) -> BlockMeshModel {
        let mut settings = model.settings().clone();
        settings.relations = relations;
        for p in locked {
            let element = LockedElement::Point(*p);
            settings
                .locks
                .insert(element, LockAxes::IN_PLACE.fitted_to(element));
        }
        crate::History::new()
            .execute(
                &mut model,
                "test",
                vec![ModelCommand::set_settings(settings)],
            )
            .unwrap();
        model
    }

    #[test]
    fn a_chain_to_the_ground_is_fully_defined_and_a_loose_end_is_not() {
        let (model, p, l) = two_edges();
        let parallel = Relation::new(RelationKind::Parallel, l.to_vec(), vec![]);
        let length =
            |id| Relation::new(RelationKind::FixedLength, vec![id], vec![]).with_value(1.0);
        // Without a lock, everything can still slide and turn: each edge alone can go
        // anywhere, the other turning with it.
        let loose = count(&with(model.clone(), vec![parallel.clone()], &[]));
        assert_eq!(loose.redundant, vec![false]);
        for line in l {
            assert_eq!(
                loose.elements[&RelatedElement::Edge(line)],
                Definition::Free(6)
            );
        }
        assert_eq!(loose.total_free, 12 - 2);
        // Lock the first edge's points: it is fully defined; the second keeps sliding and
        // turning in the plane it may not leave, less what parallel takes.
        let grounded = count(&with(model.clone(), vec![parallel.clone()], &[p[0], p[1]]));
        assert_eq!(
            grounded.elements[&RelatedElement::Edge(l[0])],
            Definition::Fully
        );
        assert_eq!(
            grounded.elements[&RelatedElement::Edge(l[1])],
            Definition::Partly(4),
            "6 coordinates, parallel holds 2"
        );
        // Lock one end of the second edge and fix its length: only parallel to the first,
        // so fully defined.
        let full = count(&with(
            model.clone(),
            vec![parallel.clone(), length(l[1])],
            &[p[0], p[1], p[2]],
        ));
        assert_eq!(
            full.elements[&RelatedElement::Edge(l[1])],
            Definition::Fully
        );
        assert_eq!(full.total_free, 0);
        // Two relations on one follower: never freer than the whole drawing.
        let mixed = count(&with(
            model.clone(),
            vec![parallel.clone(), length(l[1])],
            &[p[0], p[1]],
        ));
        assert_eq!(
            mixed.elements[&RelatedElement::Edge(l[1])],
            Definition::Partly(3)
        );
        assert_eq!(mixed.total_free, 3);
        // The same length twice says nothing new: over-defined.
        let twice = count(&with(
            model,
            vec![parallel, length(l[1]), length(l[1])],
            &[p[0], p[1], p[2]],
        ));
        assert_eq!(twice.redundant, vec![false, false, true]);
        assert_eq!(twice.n_redundant(), 1);
    }
}
