//! Which relations and locks an edit brings into play, and who follows whom.

use super::describe;
use glam::DVec3;
use mesh_model::relations::solve::{Goal, Unknown};
use mesh_model::{Axis, BlockMeshModel, LineId, LockedElement, RelatedElement, Relation, VertexId};
use std::collections::{BTreeMap, BTreeSet};
use text_src::{Message, status};

/// One thing a solve keeps: a relation (by its place in the settings), or a lock against
/// turning on one edge of a locked element.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Keeper {
    /// The relation at this index.
    Relation(usize),
    /// Seen along `axis`, the edge from `start` to `end` keeps the direction it had. Its
    /// reference is the world; the edge follows.
    Direction {
        element: LockedElement,
        start: VertexId,
        end: VertexId,
        axis: Axis,
    },
}

impl Keeper {
    /// The points it reads.
    fn points(self, model: &BlockMeshModel, relations: &[Relation]) -> Vec<VertexId> {
        match self {
            Keeper::Relation(index) => relations[index]
                .elements()
                .into_iter()
                .flat_map(|element| element_points(element, model))
                .collect(),
            Keeper::Direction { start, end, .. } => vec![start, end],
        }
    }

    /// The points of its reference, which it never moves (none for the world).
    fn reference_points(
        self,
        model: &BlockMeshModel,
        relations: &[Relation],
    ) -> BTreeSet<VertexId> {
        match self {
            Keeper::Relation(index) => relations[index]
                .references()
                .into_iter()
                .flat_map(|element| element_points(element, model))
                .collect(),
            Keeper::Direction { .. } => BTreeSet::new(),
        }
    }

    /// The lines of its reference (their shapes stay too).
    fn reference_lines(self, relations: &[Relation]) -> BTreeSet<LineId> {
        match self {
            Keeper::Relation(index) => relations[index]
                .references()
                .into_iter()
                .filter_map(|element| match element {
                    RelatedElement::Edge(id) => Some(id),
                    RelatedElement::Point(_) => None,
                })
                .collect(),
            Keeper::Direction { .. } => BTreeSet::new(),
        }
    }

    /// What it may move: its followers, without the points it shares with its reference.
    fn followers(self, model: &BlockMeshModel, relations: &[Relation]) -> Followers {
        let index = match self {
            Keeper::Relation(index) => index,
            Keeper::Direction { start, end, .. } => {
                return Followers {
                    ends: vec![(start, end)],
                    ..Followers::default()
                };
            }
        };
        let relation = &relations[index];
        let references = self.reference_points(model, relations);
        let mut found = Followers::default();
        let mut follower_lines = BTreeSet::new();
        for element in relation.followers() {
            match element {
                RelatedElement::Point(p) => {
                    if !references.contains(&p) {
                        found.points.push(p);
                    }
                }
                RelatedElement::Edge(id) => {
                    if let Some(line) = model.line(id) {
                        found.ends.push((line.start, line.end));
                        follower_lines.insert(id);
                    }
                }
            }
        }
        found.handles = relation
            .read_handles(model)
            .into_iter()
            .filter(|(id, _)| follower_lines.contains(id))
            .collect();
        found
    }
}

/// What a keeper may move, part by part (see the module documentation).
#[derive(Clone, Debug, Default)]
pub(super) struct Followers {
    /// The handles of its follower edges that it reads: arc points, a tangent spline's pin.
    pub(super) handles: Vec<(LineId, usize)>,
    /// Its follower points that are points of their own (a midpoint's point).
    pub(super) points: Vec<VertexId>,
    /// The ends of its follower edges (the locked edge's, for a lock against turning).
    pub(super) ends: Vec<(VertexId, VertexId)>,
}

impl Followers {
    /// Every point among them.
    fn all_points(&self) -> BTreeSet<VertexId> {
        self.points
            .iter()
            .copied()
            .chain(self.ends.iter().flat_map(|(a, b)| [*a, *b]))
            .collect()
    }
}

/// What an edit moved: the driven points and the lines whose shape changed.
#[derive(Clone, Debug, Default)]
pub(super) struct Driven {
    /// Points the edit moved or made.
    pub(super) points: BTreeSet<VertexId>,
    /// Lines whose shape or ends changed in any way (also by following a moved end).
    pub(super) changed_lines: BTreeSet<LineId>,
}

/// Compares the model before and after an edit.
pub(super) fn driven(before: &BlockMeshModel, after: &BlockMeshModel, scale: f64) -> Driven {
    let mut found = Driven::default();
    for (id, vertex) in after.iter_vertices() {
        let moved = before.vertex(id).is_none_or(|old| {
            old.world_position.distance(vertex.world_position) > STILL_SHARE * scale
        });
        if moved {
            found.points.insert(id);
        }
    }
    for (id, line) in after.iter_lines() {
        let is_changed = before.line(id).is_none_or(|old| {
            old.shape != line.shape || (old.start, old.end) != (line.start, line.end)
        });
        if is_changed {
            found.changed_lines.insert(id);
        }
    }
    found
}

/// What may not move in a solve, whatever follows: the driven points, the locked
/// coordinates and the projected points.
pub(super) struct Held<'a> {
    pub(super) model: &'a BlockMeshModel,
    pub(super) driven: &'a Driven,
    pub(super) fixed: &'a BTreeMap<VertexId, [bool; 3]>,
}

impl Held<'_> {
    /// The axes of `point` a solve may move (none for a driven or projected point).
    fn free_axes(&self, point: VertexId) -> Vec<Axis> {
        let is_projected = self
            .model
            .vertex(point)
            .is_none_or(|v| !v.projection_geometry.is_empty());
        if self.driven.points.contains(&point) || is_projected {
            return Vec::new();
        }
        let flags = self.fixed.get(&point).copied().unwrap_or_default();
        Axis::ALL
            .into_iter()
            .filter(|axis| !flags[axis.index()])
            .collect()
    }

    /// True if no coordinate of `point` may move.
    fn holds(&self, point: VertexId) -> bool {
        self.free_axes(point).is_empty()
    }
}

/// The points of a related element: the point, or the edge's two ends.
pub(super) fn element_points(element: RelatedElement, model: &BlockMeshModel) -> Vec<VertexId> {
    match element {
        RelatedElement::Point(p) => vec![p],
        RelatedElement::Edge(id) => model
            .line(id)
            .map_or_else(Vec::new, |line| vec![line.start, line.end]),
    }
}

/// The relations, and the edges of locks against turning, that an edit touched, with all
/// that hangs on them through followers that may move.
pub(super) fn keepers_in_play(
    model: &BlockMeshModel,
    before: &BlockMeshModel,
    relations: &[Relation],
    held: &Held,
    forced: &[Relation],
) -> Vec<Keeper> {
    let driven = held.driven;
    let mut all: Vec<Keeper> = (0..relations.len()).map(Keeper::Relation).collect();
    for (element, axes) in &model.settings().locks {
        for (start, end) in element.edge_ends(model) {
            for axis in Axis::ALL {
                if axes.rotation[axis.index()] {
                    all.push(Keeper::Direction {
                        element: *element,
                        start,
                        end,
                        axis,
                    });
                }
            }
        }
    }
    let is_new = |index: usize| {
        !before.settings().relations.contains(&relations[index])
            || forced.contains(&relations[index])
    };
    let edges_of = |keeper: &Keeper| -> Vec<LineId> {
        match keeper {
            Keeper::Relation(index) => relations[*index].edges.clone(),
            Keeper::Direction { .. } => Vec::new(),
        }
    };
    let is_seed = |keeper: &Keeper| {
        matches!(keeper, Keeper::Relation(index) if is_new(*index))
            || keeper
                .points(model, relations)
                .iter()
                .any(|p| driven.points.contains(p))
            || edges_of(keeper)
                .iter()
                .any(|id| driven.changed_lines.contains(id))
    };
    let mut in_play: Vec<bool> = all.iter().map(is_seed).collect();
    loop {
        let mut moving_points = BTreeSet::new();
        let mut moving_lines = BTreeSet::new();
        for (keeper, _) in all.iter().zip(&in_play).filter(|(_, is_in)| **is_in) {
            let followers = keeper.followers(model, relations);
            moving_points.extend(
                followers
                    .all_points()
                    .into_iter()
                    .filter(|p| !held.holds(*p)),
            );
            moving_lines.extend(followers.handles.iter().map(|(id, _)| *id));
        }
        let mut has_grown = false;
        for (keeper, is_in) in all.iter().zip(in_play.iter_mut()) {
            if !*is_in
                && (keeper
                    .points(model, relations)
                    .iter()
                    .any(|p| moving_points.contains(p))
                    || edges_of(keeper).iter().any(|id| moving_lines.contains(id)))
            {
                *is_in = true;
                has_grown = true;
            }
        }
        if !has_grown {
            break;
        }
    }
    all.into_iter()
        .zip(in_play)
        .filter(|(_, is_in)| *is_in)
        .map(|(keeper, _)| keeper)
        .collect()
}

/// The keepers in play in the order they are solved: stages, each a set of keepers that
/// hold each other (a ring, or followers in common), upstream first. A keeper comes after
/// every keeper whose followers are its reference.
pub(super) fn stages(
    keepers: &[Keeper],
    model: &BlockMeshModel,
    relations: &[Relation],
    held: &Held,
) -> Vec<Vec<Keeper>> {
    let n = keepers.len();
    let followers: Vec<Followers> = keepers
        .iter()
        .map(|k| k.followers(model, relations))
        .collect();
    let moving: Vec<BTreeSet<VertexId>> = followers
        .iter()
        .map(|f| {
            f.all_points()
                .into_iter()
                .filter(|p| !held.holds(*p))
                .collect()
        })
        .collect();
    let bent: Vec<BTreeSet<LineId>> = followers
        .iter()
        .map(|f| f.handles.iter().map(|(id, _)| *id).collect())
        .collect();
    let references: Vec<BTreeSet<VertexId>> = keepers
        .iter()
        .map(|k| k.reference_points(model, relations))
        .collect();
    let reference_lines: Vec<BTreeSet<LineId>> = keepers
        .iter()
        .map(|k| k.reference_lines(relations))
        .collect();
    // reach[i][j]: keeper i is solved no later than keeper j must see it.
    let mut reach = vec![vec![false; n]; n];
    for i in 0..n {
        reach[i][i] = true;
        for j in 0..n {
            let feeds =
                !moving[i].is_disjoint(&references[j]) || !bent[i].is_disjoint(&reference_lines[j]);
            let shares = !moving[i].is_disjoint(&moving[j]) || !bent[i].is_disjoint(&bent[j]);
            if feeds || shares {
                reach[i][j] = true;
            }
            if shares {
                reach[j][i] = true;
            }
        }
    }
    // Warshall's closure: who reaches whom through any chain.
    for k in 0..n {
        let through = reach[k].clone();
        for row in reach.iter_mut().filter(|row| row[k]) {
            for (cell, step) in row.iter_mut().zip(&through) {
                *cell |= *step;
            }
        }
    }
    // A stage is a set that reaches itself both ways; stages with fewer keepers upstream
    // of them go first (upstream of a stage means upstream of all it feeds, too).
    let mut grouped: BTreeMap<(usize, usize), Vec<Keeper>> = BTreeMap::new();
    for i in 0..n {
        let first = (0..n)
            .find(|j| reach[i][*j] && reach[*j][i])
            .expect("a keeper reaches itself");
        let upstream = (0..n).filter(|j| reach[*j][i] && !reach[i][*j]).count();
        grouped
            .entry((upstream, first))
            .or_default()
            .push(keepers[i]);
    }
    grouped.into_values().collect()
}

/// The unknowns of a stage, tier by tier (see the module documentation): each tier holds
/// the one before it; tiers that add nothing are left out.
pub(super) fn tiers(
    stage: &[Keeper],
    model: &BlockMeshModel,
    relations: &[Relation],
    held: &Held,
) -> Vec<Vec<Unknown>> {
    let in_a_block: BTreeSet<VertexId> = model
        .iter_blocks()
        .flat_map(|(_, block)| block.vertices)
        .collect();
    // Points other relations and locks name: a reference shared with one of them stays,
    // so moving it cannot break what this stage does not solve.
    let in_stage: BTreeSet<usize> = stage
        .iter()
        .filter_map(|keeper| match keeper {
            Keeper::Relation(index) => Some(*index),
            Keeper::Direction { .. } => None,
        })
        .collect();
    let named_elsewhere: BTreeSet<VertexId> = relations
        .iter()
        .enumerate()
        .filter(|(index, _)| !in_stage.contains(index))
        .flat_map(|(_, relation)| relation.elements())
        .flat_map(|element| element_points(element, model))
        .chain(
            model
                .settings()
                .locks
                .keys()
                .flat_map(|element| element.points(model)),
        )
        .collect();
    let mut handles = BTreeSet::new();
    let mut loose = BTreeSet::new();
    let mut swinging = BTreeSet::new();
    let mut every = BTreeSet::new();
    let mut free_references = BTreeSet::new();
    for keeper in stage {
        let followers = keeper.followers(model, relations);
        let references = keeper.reference_points(model, relations);
        free_references.extend(
            references
                .iter()
                .copied()
                .filter(|p| !held.holds(*p) && !named_elsewhere.contains(p)),
        );
        handles.extend(followers.handles.iter().copied());
        let movable = |p: &VertexId| !held.holds(*p) && !references.contains(p);
        for point in followers.all_points().into_iter().filter(movable) {
            every.insert(point);
            if !in_a_block.contains(&point) {
                loose.insert(point);
            }
        }
        swinging.extend(followers.points.iter().copied().filter(movable));
        for (a, b) in &followers.ends {
            match (movable(a), movable(b)) {
                (true, true) => swinging.insert(*a.max(b)),
                (true, false) => swinging.insert(*a),
                (false, true) => swinging.insert(*b),
                (false, false) => false,
            };
        }
    }
    let of_points = |points: &BTreeSet<VertexId>| -> Vec<Unknown> {
        points
            .iter()
            .flat_map(|p| {
                held.free_axes(*p)
                    .into_iter()
                    .map(move |axis| Unknown::Point(*p, axis))
            })
            .collect()
    };
    let first: Vec<Unknown> = handles
        .iter()
        .flat_map(|(line, index)| Axis::ALL.map(|axis| Unknown::Handle(*line, *index, axis)))
        .collect();
    let mut found: Vec<Vec<Unknown>> = Vec::new();
    let mut points = BTreeSet::new();
    for extra in [BTreeSet::new(), loose, swinging, every, free_references] {
        points.extend(extra);
        let mut tier = first.clone();
        tier.extend(of_points(&points));
        if !tier.is_empty() && found.last().is_none_or(|last| last.len() != tier.len()) {
            found.push(tier);
        }
    }
    found
}

/// The keeper as the solver's goal (`before` gives a locked edge the direction it keeps).
pub(super) fn goal_of<'a>(
    keeper: Keeper,
    relations: &'a [Relation],
    before: &BlockMeshModel,
    after: &BlockMeshModel,
) -> Goal<'a> {
    match keeper {
        Keeper::Relation(index) => Goal::Holds(&relations[index]),
        Keeper::Direction {
            start, end, axis, ..
        } => {
            let at =
                |model: &BlockMeshModel, id: VertexId| model.vertex(id).map(|v| v.world_position);
            let reference = at(before, start)
                .zip(at(before, end))
                .or_else(|| at(after, start).zip(at(after, end)))
                .and_then(|(p, q)| (q - p).try_normalize())
                .unwrap_or(DVec3::X);
            Goal::KeepsDirection {
                start,
                end,
                axis,
                reference,
            }
        }
    }
}

/// A keeper in words.
pub(super) fn keeper_text(
    keeper: Keeper,
    relations: &[Relation],
    model: &BlockMeshModel,
) -> String {
    match keeper {
        Keeper::Relation(index) => describe(&relations[index], model),
        Keeper::Direction { element, axis, .. } => {
            Message::new(status::relations::LOCK_AGAINST_TURNING)
                .with("element", locked_element_text(element, model))
                .with("axis", axis.label())
                .resolve()
        }
    }
}

/// A locked element in words, such as `point v3` or `edge (v0 v1)`.
pub fn locked_element_text(element: LockedElement, model: &BlockMeshModel) -> String {
    let points = mesh_model::ids::point_list;
    let message = match element {
        LockedElement::Point(id) => Message::new(status::element::POINT).with("point", id),
        LockedElement::Edge(id) => Message::new(status::element::EDGE).with(
            "edge",
            model
                .line(id)
                .map_or_else(|| id.to_string(), |line| points(&[line.start, line.end])),
        ),
        LockedElement::Face(id) => Message::new(status::element::FACE).with(
            "points",
            model
                .face(id)
                .map_or_else(|| id.to_string(), |face| points(&face.vertices)),
        ),
        LockedElement::Block(id) => Message::new(status::element::BLOCK_ID).with("block", id),
    };
    message.resolve()
}

/// A point moved by less than this share of the model's size has not moved.
pub(super) const STILL_SHARE: f64 = 1e-14;
