//! Keeping relations and locks through every edit.
//!
//! Every change to the model passes [`settle`] on its way to the history, whichever tool made
//! it: a drag, a dialog, a menu, the Merge window. `settle` looks at what the edit did and
//! answers with the commands that should really happen:
//!
//! 1. Locked coordinates the edit moved go back, and the curves at those points follow them
//!    back as they followed them away.
//! 2. Relations and locks whose elements are gone, or that no longer fit (an arc of "equal
//!    radius" made straight), are removed and named in a note.
//!    A tangent loses its footing when one of its edges falls back to straight (its last
//!    spline point deleted, or its type set to straight): it is removed and said so, never
//!    swapped for something that looks similar.
//! 3. The relations touched by the edit are solved, followers only (below).
//! 4. If the followers cannot meet them, the edit is refused ([`Refusal`]), or, when the
//!    user asked for it ([`ConflictPolicy::Break`]), the relations in the way are broken one
//!    at a time, worst first, until it fits. Locks never break; they are undone by
//!    unlocking.
//!
//! The answer is one list of commands, so the edit with everything it set off is one undo
//! step. Nothing here touches the GUI; the app turns notes into notices.
//!
//! # Who moves
//!
//! Every relation has a reference, which stays, and followers, which move
//! ([`Relation::references`], [`Relation::followers`]); the world, locks and anchored
//! points are the ground.
//! What the edit moved is *driven*: it stays where the user put it. A solve then runs in
//! stages, downstream: first the relations whose followers nothing else depends on being
//! still, then the relations that take those followers as their reference, and so on
//! (relations that hold each other in a ring share a stage). Nothing a stage has settled,
//! and nothing upstream of it, moves again.
//!
//! Inside a stage the smallest part gives way first, and a bigger part only when the
//! smaller ones cannot do it:
//!
//! 1. the handles of the follower edges the relation reads: arc points, a tangent spline's
//!    pin;
//! 2. and the loose follower points (points no block uses);
//! 3. and one end of each follower edge, the *swinging* end: not the end it shares with
//!    the reference, not a driven, locked or projected one, and of two free ends the one
//!    with the higher number (the lower one is the hinge); and the follower points of
//!    their own (a midpoint's point);
//! 4. and every follower point;
//! 5. and, as the last resort, the reference's points that are not anchored, locked,
//!    driven or projected, and that no relation outside the stage and no lock names
//!    (a reference stays put only when it is anchored, so dragging a
//!    follower can still turn an unanchored reference).
//!
//! Points outside the stage's set do not move at all, and the solver gives back the points
//! inside it bit for bit where it did not need them ([`mesh_model::relations::solve`]: no
//! drift). A block corner that does move is reported with how far ([`SettledEdit::moved_corners`]).
//!
//! A tangent spline's pin: a spline, poly-line or B-spline leaves its end towards its nearest
//! interior point, so that point alone decides the way it leaves, and a tangent whose
//! follower is the spline moves it onto the line through the shared end along the partner,
//! how far along being its own business. The pin is found afresh at every edit
//! ([`mesh_model::end_handle`]): insert a point before it and the new one is the pin; delete it and its
//! neighbour is, both put on the line in the same step. A dragged pin of a follower slides
//! along its line instead of leaving it (handles are always the first to give way, from
//! where the edit put them).

use std::collections::{BTreeMap, BTreeSet};

use diagnostics::Severity;
use glam::DVec3;

use mesh_model::model_scale;
use mesh_model::relations::measure::{
    Positions, face_limit_problem, fit_problem, shared_point, with_nearer_way, worst_residual,
};
use mesh_model::relations::solve::{Goal, Outcome, Problem, SOLVED_TOLERANCE, Unknown, solve};
use mesh_model::relations::{AreaLimits, element_text, locked_coordinates, pinned_coordinates};
use mesh_model::{
    Axis, BlockMeshModel, LineId, LineShape, LockAxes, LockedElement, ModelCommand, RelatedElement,
    Relation, RelationKind, Settings, VertexId, arc_geometry, end_handle, handle_points,
    interior_points, with_handle_moved,
};

use super::apply_to_scratch;
use super::edge_shapes::arc_by_angle;
use super::transform::commands_to_move;
use text_src::{Message, ReportId, report, status};

/// A point moved by less than this share of the model's size has not moved.
const STILL_SHARE: f64 = 1e-14;

/// What to do with an edit the relations do not allow.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ConflictPolicy {
    /// Refuse it (the default).
    #[default]
    Refuse,
    /// Break the relations in the way: remove them, and say which.
    Break,
}

/// An edit after the relations and locks had their say.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SettledEdit {
    /// The edit's own commands, then whatever keeps the relations: locked coordinates put
    /// back, the solved points and arcs, and the relations and locks that went.
    pub commands: Vec<ModelCommand>,
    /// What the user should be told, and how loudly: points that kept their place (a
    /// note), relations removed or broken (warnings: something is gone).
    pub notes: Vec<(Severity, Message<ReportId>)>,
    /// The block corners the relations moved (not the ones the edit moved itself), with
    /// how far in metres, for the notice: a corner moves only when it follows and nothing
    /// smaller could give way.
    pub moved_corners: Vec<(VertexId, f64)>,
}

/// Why an edit was refused.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Refusal {
    /// The relations and locks in the way, in words.
    pub in_the_way: Vec<String>,
    /// True if breaking relations could let the edit through (false when a lock against
    /// turning is in the way, or a relation being added contradicts the others).
    pub can_break: bool,
    /// Why, when the relations could hold but only by reshaping a face past the
    /// [`AreaLimits`] (empty otherwise).
    pub reasons: Vec<Message<ReportId>>,
}

impl Refusal {
    /// The refusal as one sentence: "Along X (v0 v1) stops this edit.", with the reasons
    /// and where to change the limits when a face would be reshaped too far.
    pub fn text(&self) -> Message<ReportId> {
        if !self.reasons.is_empty() {
            return Message::new(report::relations::STOPS_EDIT_BECAUSE)
                .with("n", self.in_the_way.len())
                .with_text(
                    "names",
                    text_src::joined_names(&self.in_the_way, report::common::LIST_AND)
                        .expect("not empty"),
                )
                .with_text(
                    "reasons",
                    text_src::joined(self.reasons.clone(), report::common::LIST_SEMICOLON)
                        .expect("not empty"),
                );
        }
        Message::new(report::relations::STOPS_EDIT)
            .with("n", self.in_the_way.len())
            .with_text(
                "names",
                text_src::joined_names(&self.in_the_way, report::common::LIST_AND)
                    .expect("not empty"),
            )
    }
}

/// A relation in words: its kind and elements with their roles, such as
/// `Parallel (v0 v1) -> (v3 v2)` (the reference stays, the arrow points at who follows).
pub fn describe(relation: &Relation, model: &BlockMeshModel) -> String {
    format!("{} {}", relation.kind.label(), relation.roles_text(model))
}

/// One thing a solve keeps: a relation (by its place in the settings), or a lock against
/// turning on one edge of a locked element.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Keeper {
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

/// What a keeper may move, part by part (see the module documentation).
#[derive(Clone, Debug, Default)]
struct Followers {
    /// The handles of its follower edges that it reads: arc points, a tangent spline's pin.
    handles: Vec<(LineId, usize)>,
    /// Its follower points that are points of their own (a midpoint's point).
    points: Vec<VertexId>,
    /// The ends of its follower edges (the locked edge's, for a lock against turning).
    ends: Vec<(VertexId, VertexId)>,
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

/// The points of a related element: the point, or the edge's two ends.
fn element_points(element: RelatedElement, model: &BlockMeshModel) -> Vec<VertexId> {
    match element {
        RelatedElement::Point(p) => vec![p],
        RelatedElement::Edge(id) => model
            .line(id)
            .map_or_else(Vec::new, |line| vec![line.start, line.end]),
    }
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
        let Keeper::Relation(index) = self else {
            let Keeper::Direction { start, end, .. } = self else {
                unreachable!("two kinds of keeper")
            };
            return Followers {
                ends: vec![(start, end)],
                ..Followers::default()
            };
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

/// What an edit moved: the driven points and the lines whose shape changed.
#[derive(Clone, Debug, Default)]
struct Driven {
    /// Points the edit moved or made.
    points: BTreeSet<VertexId>,
    /// Lines whose shape or ends changed in any way (also by following a moved end).
    changed_lines: BTreeSet<LineId>,
}

/// Compares the model before and after an edit.
fn driven(before: &BlockMeshModel, after: &BlockMeshModel, scale: f64) -> Driven {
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
struct Held<'a> {
    model: &'a BlockMeshModel,
    driven: &'a Driven,
    fixed: &'a BTreeMap<VertexId, [bool; 3]>,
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

/// The relations, and the edges of locks against turning, that an edit touched, with all
/// that hangs on them through followers that may move.
fn keepers_in_play(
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
fn stages(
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
fn tiers(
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
fn goal_of<'a>(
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
fn keeper_text(keeper: Keeper, relations: &[Relation], model: &BlockMeshModel) -> String {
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

/// Settles `commands` against the relations and locks of `model` (see the module
/// documentation): the commands to run instead, with notes, or why not.
///
/// # Errors
/// A [`Refusal`] when the relations or locks do not allow the edit and `policy` does not
/// break them (or they cannot be broken).
pub fn settle(
    model: &BlockMeshModel,
    commands: Vec<ModelCommand>,
    policy: ConflictPolicy,
) -> Result<SettledEdit, Refusal> {
    settle_within(model, commands, policy, AreaLimits::default())
}

/// [`settle`], with the area relations reshaping faces no further than `limits` (the
/// user's preferences).
///
/// # Errors
/// A [`Refusal`] as for [`settle`], or when holding an area would reshape a face past the
/// limits (breakable).
pub fn settle_within(
    model: &BlockMeshModel,
    commands: Vec<ModelCommand>,
    policy: ConflictPolicy,
    limits: AreaLimits,
) -> Result<SettledEdit, Refusal> {
    settle_with(model, commands, policy, &[], limits)
}

/// The commands that make the relations at `indices` hold again (Relations window >
/// Solve): what [`settle`] does after an edit, with those relations taking part whether
/// or not anything near them moved.
///
/// # Errors
/// A [`Refusal`] when they cannot hold as things are.
pub fn commands_to_solve(
    model: &BlockMeshModel,
    indices: &[usize],
    limits: AreaLimits,
) -> Result<SettledEdit, Refusal> {
    settle_with(model, Vec::new(), ConflictPolicy::Refuse, indices, limits)
}

/// [`settle`], with the relations at `forced` (indices into the settings after the edit)
/// solved even if the edit did not touch them; then the bindings to variables the edit
/// broke end ([`command_to_drop_broken_bindings`]).
fn settle_with(
    model: &BlockMeshModel,
    commands: Vec<ModelCommand>,
    policy: ConflictPolicy,
    forced: &[usize],
    limits: AreaLimits,
) -> Result<SettledEdit, Refusal> {
    let mut settled = settle_relations(model, commands, policy, forced, limits)?;
    let settings = model.settings();
    let sets_values = |command: &ModelCommand| !matches!(command, ModelCommand::SetLine { .. });
    if settings.point_expressions.is_empty() && settings.cell_expressions.is_empty()
        || !settled.commands.iter().any(sets_values)
    {
        return Ok(settled);
    }
    let mut after = model.clone();
    if apply_to_scratch(&mut after, &settled.commands).is_ok()
        && let Some(drop) = crate::editing::variables::command_to_drop_broken_bindings(&after)
    {
        settled.commands.push(drop);
    }
    Ok(settled)
}

/// The relations' part of [`settle_with`].
fn settle_relations(
    model: &BlockMeshModel,
    commands: Vec<ModelCommand>,
    policy: ConflictPolicy,
    forced: &[usize],
    limits: AreaLimits,
) -> Result<SettledEdit, Refusal> {
    let has_relations =
        |settings: &Settings| !settings.relations.is_empty() || !settings.locks.is_empty();
    let sets_settings =
        |command: &ModelCommand| matches!(command, ModelCommand::SetSettings { .. });
    if !has_relations(model.settings()) && !commands.iter().any(sets_settings) {
        return Ok(SettledEdit {
            commands,
            ..SettledEdit::default()
        });
    }
    let mut after = model.clone();
    if apply_to_scratch(&mut after, &commands).is_err() {
        // The history runs them again and says what failed; nothing to keep here.
        return Ok(SettledEdit {
            commands,
            ..SettledEdit::default()
        });
    }
    if !has_relations(model.settings()) && !has_relations(after.settings()) {
        return Ok(SettledEdit {
            commands,
            ..SettledEdit::default()
        });
    }
    let mut settled = SettledEdit {
        commands,
        ..SettledEdit::default()
    };
    put_locked_coordinates_back(model, &mut after, &mut settled);
    let mut relations = after.settings().relations.clone();
    let mut locks = after.settings().locks.clone();
    let n_kept = relations.len();
    let mut removed: Vec<Message<ReportId>> = Vec::new();
    relations.retain(|relation| {
        match straightened(relation, model, &after).or_else(|| fit_problem(relation, &after)) {
            None => true,
            Some(reason) => {
                let seen_in = if fit_problem(relation, model).is_none() {
                    model
                } else {
                    &after
                };
                removed.push(
                    Message::new(report::relations::REMOVED_ITEM)
                        .with("relation", describe(relation, seen_in))
                        .with_text("reason", reason),
                );
                false
            }
        }
    });
    locks.retain(|element, _| element.exists(&after));
    if relations.len() < n_kept {
        settled.notes.push((
            Severity::Warning,
            Message::new(report::relations::REMOVED_NO_LONGER_FIT)
                .with("n", removed.len())
                .with_text(
                    "relations",
                    text_src::joined(removed, report::common::LIST_SEMICOLON).expect("not empty"),
                ),
        ));
    }
    // A reference plane the edit moved or turned (or made) takes the points kept on it along.
    let moved_planes: Vec<String> = after
        .settings()
        .references
        .iter()
        .filter(|plane| {
            plane.is_plane() && !model.settings().references.iter().any(|old| old == *plane)
        })
        .map(|plane| plane.name.clone())
        .collect();
    let mut forced = forced.to_vec();
    for (i, relation) in relations.iter().enumerate() {
        if relation.kind == RelationKind::OnPlane
            && relation
                .plane
                .as_ref()
                .is_some_and(|plane| moved_planes.contains(plane))
            && !forced.contains(&i)
        {
            forced.push(i);
        }
    }
    // Forced relations, by value: breaking one for the area limits shifts the indices.
    let forced: Vec<Relation> = forced
        .iter()
        .filter_map(|i| relations.get(*i).cloned())
        .collect();
    let (unsolved, n_commands) = (after.clone(), settled.commands.len());
    let mut broken = Vec::new();
    loop {
        let indices: Vec<usize> = forced
            .iter()
            .filter_map(|relation| relations.iter().position(|r| r == relation))
            .collect();
        broken.extend(solve_relations(
            model,
            &mut after,
            &mut relations,
            policy,
            &indices,
            &mut settled,
        )?);
        // The areas held; were the faces reshaped too far for it?
        let too_far: Vec<(usize, Message<ReportId>)> = relations
            .iter()
            .enumerate()
            .filter_map(|(i, relation)| {
                let limits = relation.limits.unwrap_or(limits);
                face_limit_problem(relation, model, &after, limits).map(|reason| (i, reason))
            })
            .collect();
        if too_far.is_empty() {
            break;
        }
        // A relation being added is not broken to make way for itself.
        let can_break = too_far
            .iter()
            .all(|(i, _)| model.settings().relations.contains(&relations[*i]));
        if policy == ConflictPolicy::Refuse || !can_break {
            return Err(Refusal {
                in_the_way: too_far
                    .iter()
                    .map(|(i, _)| describe(&relations[*i], model))
                    .collect(),
                can_break,
                reasons: too_far.into_iter().map(|(_, reason)| reason).collect(),
            });
        }
        // Break them and solve again without them, from the edit as it was.
        for (i, _) in too_far.iter().rev() {
            broken.push(describe(&relations[*i], model));
            relations.remove(*i);
        }
        after = unsolved.clone();
        settled.commands.truncate(n_commands);
        settled.moved_corners.clear();
    }
    if !broken.is_empty() {
        settled.notes.push((
            Severity::Warning,
            Message::new(report::relations::BROKE_TO_EDIT)
                .with_text(
                    "relations",
                    Message::new(report::count::RELATIONS).with("n", broken.len()),
                )
                .with_text(
                    "names",
                    text_src::joined_names(&broken, report::common::LIST_SEMICOLON)
                        .expect("not empty"),
                ),
        ));
    }
    if relations != after.settings().relations || locks != after.settings().locks {
        let mut settings = after.settings().clone();
        settings.relations = relations;
        settings.locks = locks;
        settled.commands.push(ModelCommand::set_settings(settings));
    }
    Ok(settled)
}

/// Why a tangent lost its footing: "edge (v0 v1) is straight now" if one of its edges was
/// curved before the edit and is straight after it. `None` for anything else.
fn straightened(
    relation: &Relation,
    before: &BlockMeshModel,
    after: &BlockMeshModel,
) -> Option<Message<ReportId>> {
    if relation.kind != RelationKind::Tangent {
        return None;
    }
    let is_straight = |model: &BlockMeshModel, id: &LineId| {
        model
            .line(*id)
            .map(|line| line.shape == LineShape::Straight)
    };
    relation
        .edges
        .iter()
        .find(|id| is_straight(before, id) == Some(false) && is_straight(after, id) == Some(true))
        .map(|id| {
            Message::new(report::relations::NOW_STRAIGHT)
                .with("edge", locked_element_text(LockedElement::Edge(*id), after))
        })
}

/// Puts back every locked coordinate the edit moved (curves at the point follow it back),
/// with a note.
fn put_locked_coordinates_back(
    before: &BlockMeshModel,
    after: &mut BlockMeshModel,
    settled: &mut SettledEdit,
) {
    let locked = locked_coordinates(after, &after.settings().locks);
    let mut n_kept = 0;
    for (id, flags) in locked {
        let (Some(old), Some(now)) = (before.vertex(id), after.vertex(id)) else {
            continue;
        };
        let mut back = now.world_position;
        for axis in Axis::ALL {
            if flags[axis.index()] {
                back[axis.index()] = old.world_position[axis.index()];
            }
        }
        let delta = back - now.world_position;
        if delta == DVec3::ZERO {
            continue;
        }
        let commands = commands_to_move(after, &BTreeSet::from([id]), delta);
        let _ = apply_to_scratch(after, &commands);
        settled.commands.extend(commands);
        n_kept += 1;
    }
    if n_kept > 0 {
        settled.notes.push((
            Severity::Note,
            Message::new(report::relations::POINTS_KEPT_PLACE).with("n", n_kept),
        ));
    }
}

/// Solves the relations the edit touched on `after`, stage by stage, and adds the moves to
/// `settled`; with [`ConflictPolicy::Break`], removes relations in the way from `relations`
/// (and starts over without them) and returns them in words.
fn solve_relations(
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
type StageMoves = (Vec<ModelCommand>, Vec<(VertexId, f64)>);

/// Solves one stage on `model` (see the module documentation): nothing if its goals hold
/// already, else the moves of the first tier that meets them, with the block corners they
/// move and how far. `Err` with the keepers still in the way (and how far off) if no tier
/// does.
fn solve_stage(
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
fn commands_for_outcome(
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

/// `relation` the way round it can be added to `model`: as picked if it can be met; swapped
/// once ([`Relation::swapped`]) if it cannot, or if a follower is anchored or locked, and
/// the swapped one can, with a note naming who stays; as picked otherwise (adding it then
/// says why not, or meets it as picked).
pub fn oriented_for_adding(
    model: &BlockMeshModel,
    relation: Relation,
) -> (Relation, Option<Message<ReportId>>) {
    let can_add = |relation: &Relation| {
        let add =
            command_to_change_relations(model, |relations, _| relations.push(relation.clone()));
        settle(model, vec![add], ConflictPolicy::Refuse).is_ok()
    };
    // A follower that cannot move at all (anchored or locked) makes the better reference:
    // swap first then, though the reference could turn to meet it.
    let pinned = pinned_coordinates(model, &model.settings().locks);
    let is_follower_pinned = relation.followers().into_iter().any(|element| {
        let points = element_points(element, model);
        !points.is_empty()
            && points
                .iter()
                .all(|p| pinned.get(p).is_some_and(|axes| axes.iter().all(|a| *a)))
    });
    if !is_follower_pinned && can_add(&relation) {
        return (relation, None);
    }
    let Some(swapped) = relation.swapped().filter(|swapped| can_add(swapped)) else {
        return (relation, None);
    };
    let first = |elements: Vec<RelatedElement>| {
        elements
            .last()
            .map_or_else(String::new, |element| element_text(*element, model))
    };
    let note = Message::new(report::relations::SWAPPED_ROLES)
        .with("reference", first(swapped.references()))
        .with("follower", first(relation.references()));
    (swapped, Some(note))
}

/// The relation of `kind` between the picked `points` and `edges` (each in pick order,
/// `points_first` if a point was picked before any edge) as it would be added: the first
/// pick is the reference, the rest follow. A fixed length or radius takes the
/// edge's current one, a mirror plane goes through the middle of what it mirrors, and of
/// three picked edges the one the other two are most nearly mirrored about becomes the
/// mirror (the other two keep their order). `None` if it does not fit them.
pub fn relation_for(
    model: &BlockMeshModel,
    kind: RelationKind,
    points: &[VertexId],
    edges: &[LineId],
    points_first: bool,
) -> Option<Relation> {
    if kind == RelationKind::SymmetricAboutEdge && edges.len() == 3 {
        let scale = model_scale(model);
        return (0..3)
            .filter_map(|m| {
                let mut ordered = edges.to_vec();
                let mirror = ordered.remove(m);
                ordered.insert(0, mirror);
                let relation = with_nearer_way(Relation::new(kind, ordered, Vec::new()), model);
                fit_problem(&relation, model).is_none().then_some(relation)
            })
            .min_by(|a, b| {
                worst_residual(a, model, scale).total_cmp(&worst_residual(b, model, scale))
            });
    }
    let mut relation =
        Relation::new(kind, edges.to_vec(), points.to_vec()).with_points_first(points_first);
    let edge = edges.first().and_then(|id| model.line(*id));
    let position = |id: VertexId| model.vertex(id).map(|v| v.world_position);
    relation.value = match (kind, edge) {
        (RelationKind::FixedLength, Some(line)) => {
            position(line.start)?.distance(position(line.end)?)
        }
        (RelationKind::FixedRadius, Some(line)) => {
            arc_geometry(position(line.start)?, position(line.end)?, &line.shape)?.radius
        }
        // Dimensions start at what the model measures now.
        (RelationKind::Distance, _) => {
            position(*points.first()?)?.distance(position(*points.get(1)?)?)
        }
        (RelationKind::DistanceAlong(axis), _) => {
            (position(*points.get(1)?)? - position(*points.first()?)?)[axis.index()]
        }
        (RelationKind::Angle, _) => mesh_model::relations::measure::angle_between_edges(
            model,
            *edges.first()?,
            *edges.get(1)?,
        )?,
        // Ratios and areas, like dimensions, start at what the model measures now.
        (RelationKind::LengthRatio, _) => {
            let length = |id: &LineId| mesh_model::relations::measure::edge_length(model, *id);
            length(edges.get(1)?)? / length(edges.first()?)?
        }
        (RelationKind::FixedArea, _) => {
            mesh_model::relations::measure::face_area(model, points.get(..4)?)?
        }
        (RelationKind::AreaRatio, _) => {
            let area =
                |corners: &[VertexId]| mesh_model::relations::measure::face_area(model, corners);
            area(points.get(4..8)?)? / area(points.get(..4)?)?
        }
        (RelationKind::SymmetricAboutPlane(axis), _) => {
            let mirrored: Vec<VertexId> = if points.is_empty() {
                edges
                    .iter()
                    .filter_map(|id| model.line(*id))
                    .flat_map(|line| [line.start, line.end])
                    .collect()
            } else {
                points.to_vec()
            };
            let coordinates: Vec<f64> = mirrored
                .iter()
                .filter_map(|id| position(*id).map(|p| p[axis.index()]))
                .collect();
            coordinates.iter().sum::<f64>() / coordinates.len().max(1) as f64
        }
        _ => 0.0,
    };
    let relation = with_nearer_way(relation, model);
    fit_problem(&relation, model).is_none().then_some(relation)
}

/// The kinds of relation the picked `points` and `edges` can have, in menu order (the area
/// kinds take faces, [`applicable_face_kinds`]).
pub fn applicable_kinds(
    model: &BlockMeshModel,
    points: &[VertexId],
    edges: &[LineId],
) -> Vec<RelationKind> {
    RelationKind::ALL
        .into_iter()
        .filter(|kind| !kind.takes_faces())
        .filter(|kind| relation_for(model, *kind, points, edges, false).is_some())
        .collect()
}

/// The area kinds the picked faces can have (each face its four corners in loop order, in
/// pick order), in menu order.
pub fn applicable_face_kinds(model: &BlockMeshModel, faces: &[[VertexId; 4]]) -> Vec<RelationKind> {
    let corners: Vec<VertexId> = faces.iter().flatten().copied().collect();
    RelationKind::ALL
        .into_iter()
        .filter(|kind| kind.takes_faces())
        .filter(|kind| relation_for(model, *kind, &corners, &[], false).is_some())
        .collect()
}

/// The commands that hold the relation at `index` the other of its two ways ([`Relation::flipped`]),
/// `None` if it has only one. A tangent's follower edge is first put on the other
/// side of the shared point, where no solve would take it (the nearest place not behind the
/// point is the point itself): a spline's pin, or a straight edge's far end, mirrored
/// through the point; an arc swapped for the rest of its circle. The edit then settles the
/// flipped relation as usual.
pub fn commands_to_flip(model: &BlockMeshModel, index: usize) -> Option<Vec<ModelCommand>> {
    let relation = model.settings().relations.get(index)?;
    let flipped = relation.flipped()?;
    let mut commands = Vec::new();
    if let (RelationKind::Tangent, [one, follower]) = (relation.kind, &relation.edges[..]) {
        let shared = shared_point(model, *one, *follower)?;
        let line = model.line(*follower)?.clone();
        let at = |id: VertexId| model.vertex(id).map(|v| v.world_position);
        let (start, end, pivot) = (at(line.start)?, at(line.end)?, at(shared)?);
        let mirror = |p: DVec3| 2.0 * pivot - p;
        let is_start = line.start == shared;
        let shape = match (&line.shape, end_handle(&line.shape, is_start)) {
            (shape, Some(pin)) => Some(with_handle_moved(
                shape,
                pin,
                mirror(interior_points(shape)?[pin]),
            )),
            (LineShape::Straight, None) => {
                let far = if is_start { line.end } else { line.start };
                let far_at = at(far)?;
                commands.extend(commands_to_move(
                    model,
                    &BTreeSet::from([far]),
                    mirror(far_at) - far_at,
                ));
                None
            }
            (shape, None) => {
                let arc = arc_geometry(start, end, shape)?;
                let through =
                    LineShape::ArcThroughPoint(2.0 * arc.centre - arc.point_at(start, 0.5));
                Some(match shape {
                    LineShape::ArcAngleAxis { .. } => {
                        arc_by_angle(start, end, &through).unwrap_or(through)
                    }
                    _ => through,
                })
            }
        };
        if let Some(shape) = shape {
            commands.push(ModelCommand::set_line(
                *follower,
                mesh_model::Line { shape, ..line },
            ));
        }
    }
    commands.push(command_to_change_relations(model, |relations, _| {
        relations[index] = flipped;
    }));
    Some(commands)
}

/// Marks the points among `points` that `commands` set as anchored, in those same commands
/// (so one undo step covers the move and the anchor).
pub fn mark_anchored(commands: &mut [ModelCommand], points: &BTreeSet<VertexId>) {
    for command in commands {
        if let ModelCommand::SetVertex { id, vertex, .. } = command
            && points.contains(id)
        {
            vertex.is_anchored = true;
        }
    }
}

/// The commands that anchor (`is_anchored`) or release `points`, those whose state differs.
pub fn commands_to_set_anchored(
    model: &BlockMeshModel,
    points: &BTreeSet<VertexId>,
    is_anchored: bool,
) -> Vec<ModelCommand> {
    points
        .iter()
        .filter_map(|id| {
            let vertex = model.vertex(*id).filter(|v| v.is_anchored != is_anchored)?;
            Some(ModelCommand::set_vertex(
                *id,
                mesh_model::Vertex {
                    is_anchored,
                    ..vertex.clone()
                },
            ))
        })
        .collect()
}

/// The command that gives `model` the relations and locks `change` makes of its own.
pub fn command_to_change_relations(
    model: &BlockMeshModel,
    change: impl FnOnce(&mut Vec<Relation>, &mut BTreeMap<LockedElement, LockAxes>),
) -> ModelCommand {
    let mut settings = model.settings().clone();
    change(&mut settings.relations, &mut settings.locks);
    ModelCommand::set_settings(settings)
}

#[cfg(test)]
mod tests {
    use super::*;
    use dialects::Dialect;
    use mesh_model::end_handle;

    /// A 2 × 1 × 1 box, points 0 to 7 as in the blockMesh hex.
    fn box_model() -> BlockMeshModel {
        dialects::openfoam14::OpenFoam14
            .read(
                "vertices ((0 0 0) (2 0 0) (2 1 0) (0 1 0) (0 0 1) (2 0 1) (2 1 1) (0 1 1)); \
                 blocks (hex (0 1 2 3 4 5 6 7) (2 2 2) simpleGrading (1 1 1));",
                &foam_dict::NoIncludes,
            )
            .unwrap()
            .model
    }

    fn point(model: &BlockMeshModel, index: usize) -> VertexId {
        model.iter_vertices().nth(index).unwrap().0
    }

    fn line(model: &BlockMeshModel, a: usize, b: usize) -> LineId {
        model
            .find_line_between(point(model, a), point(model, b))
            .unwrap()
    }

    fn position(model: &BlockMeshModel, index: usize) -> DVec3 {
        model.vertex(point(model, index)).unwrap().world_position
    }

    /// Runs `commands` as one step.
    fn run(model: &mut BlockMeshModel, commands: Vec<ModelCommand>) {
        mesh_model::History::new()
            .execute(model, "test", commands)
            .unwrap();
    }

    /// The box with `relation` added (and settled).
    fn with_relation(mut model: BlockMeshModel, relation: Relation) -> BlockMeshModel {
        let add = command_to_change_relations(&model, |relations, _| relations.push(relation));
        let settled = settle(&model, vec![add], ConflictPolicy::Refuse).unwrap();
        run(&mut model, settled.commands);
        model
    }

    /// The commands that move point `index` by `delta`.
    fn move_point(model: &BlockMeshModel, index: usize, delta: DVec3) -> Vec<ModelCommand> {
        commands_to_move(model, &BTreeSet::from([point(model, index)]), delta)
    }

    /// Interior points listed from point `from`'s end of `id`, as the line stores them.
    fn spline_from(model: &BlockMeshModel, id: LineId, from: usize, points: &[DVec3]) -> LineShape {
        let mut points = points.to_vec();
        if model.line(id).unwrap().start != point(model, from) {
            points.reverse();
        }
        LineShape::Spline(points)
    }

    /// The commands that give `id` the shape `shape`.
    fn reshape(model: &BlockMeshModel, id: LineId, shape: LineShape) -> Vec<ModelCommand> {
        let line = model.line(id).unwrap().clone();
        vec![ModelCommand::set_line(
            id,
            mesh_model::Line { shape, ..line },
        )]
    }

    /// The box with edge (1 2) a spline bulging out past x = 2, tangent at point 1 to the
    /// bottom edge (0 1), which runs along X: the spline's pin must come down to y = 0.
    fn tangent_box() -> (BlockMeshModel, LineId) {
        let mut model = box_model();
        let side = line(&model, 1, 2);
        let shape = spline_from(
            &model,
            side,
            1,
            &[DVec3::new(2.4, 0.3, 0.0), DVec3::new(2.4, 0.7, 0.0)],
        );
        let commands = reshape(&model, side, shape);
        run(&mut model, commands);
        let tangent = Relation::new(
            RelationKind::Tangent,
            vec![line(&model, 0, 1), side],
            vec![],
        );
        (with_relation(model, tangent), side)
    }

    /// The pin of `side` (the spline point next to point 1) and how many points it has.
    fn pin_of(model: &BlockMeshModel, side: LineId) -> (DVec3, usize) {
        let line = model.line(side).unwrap();
        let is_start = line.start == point(model, 1);
        let points = mesh_model::interior_points(&line.shape).unwrap();
        (
            points[end_handle(&line.shape, is_start).unwrap()],
            points.len(),
        )
    }

    /// The box's corners that are not where `box_model` has them, bit for bit (not "close").
    fn moved_corners(model: &BlockMeshModel) -> Vec<usize> {
        let fresh = box_model();
        (0..8)
            .filter(|i| position(model, *i) != position(&fresh, *i))
            .collect()
    }

    /// True if every relation of `model` holds.
    fn all_met(model: &BlockMeshModel) -> bool {
        let scale = model_scale(model);
        model
            .settings()
            .relations
            .iter()
            .all(|r| mesh_model::relations::measure::is_met(r, model, scale))
    }

    #[test]
    fn a_tangent_brings_the_spline_pin_onto_the_line() {
        let (model, side) = tangent_box();
        assert_eq!(model.settings().relations.len(), 1);
        assert!(all_met(&model));
        let (pin, _) = pin_of(&model, side);
        assert!(pin.y.abs() < 1e-12 && pin.z == 0.0, "on the X line: {pin}");
        assert_eq!(pin.x, 2.4, "straight down, not along: {pin}");
        assert!(
            moved_corners(&model).is_empty(),
            "the spline follows, the corners stay: {:?}",
            moved_corners(&model)
        );
    }

    #[test]
    fn the_pin_moves_with_inserted_and_deleted_points() {
        let (mut model, side) = tangent_box();
        let (old_pin, n) = pin_of(&model, side);
        // A point inserted between point 1 and the pin becomes the pin, and comes down.
        let line = model.line(side).unwrap().clone();
        let is_start = line.start == point(&model, 1);
        let at = if is_start { 0 } else { n };
        let (start, end) = (
            model.vertex(line.start).unwrap().world_position,
            model.vertex(line.end).unwrap().world_position,
        );
        let inserted =
            crate::editing::edge_shapes::with_point_inserted(start, end, &line.shape, at);
        let settled = settle(
            &model,
            reshape(&model, side, inserted),
            ConflictPolicy::Refuse,
        )
        .unwrap();
        run(&mut model, settled.commands);
        let (pin, n_now) = pin_of(&model, side);
        assert_eq!(n_now, n + 1);
        assert!(pin.distance(old_pin) > 0.1, "a new pin: {pin}");
        assert!(pin.y.abs() < 1e-12 && pin.z == 0.0, "on the line: {pin}");
        assert!(moved_corners(&model).is_empty());
        assert!(all_met(&model));
        // Deleting the pin hands the pin to its neighbour, put on the line in the same step.
        let line = model.line(side).unwrap().clone();
        let index = end_handle(&line.shape, line.start == point(&model, 1)).unwrap();
        let (before, _) = pin_of(&model, side);
        let fewer = crate::editing::edge_shapes::with_point_removed(&line.shape, index);
        let settled = settle(&model, reshape(&model, side, fewer), ConflictPolicy::Refuse).unwrap();
        run(&mut model, settled.commands);
        let (pin, n_now) = pin_of(&model, side);
        assert_eq!(n_now, n);
        assert!(pin.distance(before) > 0.1, "the neighbour took over: {pin}");
        assert!(pin.y.abs() < 1e-12 && pin.z == 0.0, "on the line: {pin}");
        assert!(moved_corners(&model).is_empty());
        assert!(all_met(&model));
    }

    #[test]
    fn a_dragged_pin_slides_along_its_line() {
        let (mut model, side) = tangent_box();
        let line = model.line(side).unwrap().clone();
        let index = end_handle(&line.shape, line.start == point(&model, 1)).unwrap();
        let dragged = with_handle_moved(&line.shape, index, DVec3::new(2.7, 0.2, 0.0));
        let settled = settle(
            &model,
            reshape(&model, side, dragged),
            ConflictPolicy::Refuse,
        )
        .unwrap();
        run(&mut model, settled.commands);
        let (pin, _) = pin_of(&model, side);
        assert!(pin.y.abs() < 1e-12, "kept on the line: {pin}");
        assert_eq!(pin.x, 2.7, "and exactly as far along as dragged: {pin}");
        assert!(moved_corners(&model).is_empty());
        assert!(all_met(&model));
    }

    #[test]
    fn curved_kinds_keep_a_tangent_and_straight_ends_it() {
        use crate::editing::edge_shapes::{ShapeKind, converted};
        let (mut model, side) = tangent_box();
        let line = model.line(side).unwrap().clone();
        let (start, end) = (
            model.vertex(line.start).unwrap().world_position,
            model.vertex(line.end).unwrap().world_position,
        );
        let arc = converted(start, end, &line.shape, ShapeKind::Arc, 1, DVec3::X, &[]);
        let settled = settle(&model, reshape(&model, side, arc), ConflictPolicy::Refuse).unwrap();
        run(&mut model, settled.commands);
        assert_eq!(model.settings().relations.len(), 1, "kept on the arc");
        assert!(all_met(&model), "and solved again: the arc bent to fit");
        let settled = settle(
            &model,
            reshape(&model, side, LineShape::Straight),
            ConflictPolicy::Refuse,
        )
        .unwrap();
        assert!(
            settled
                .notes
                .iter()
                .any(|(severity, n)| *severity == Severity::Warning
                    && n.to_string().contains("is straight now")),
            "{:?}",
            settled.notes
        );
        run(&mut model, settled.commands);
        assert!(
            model.settings().relations.is_empty(),
            "removed, not replaced"
        );
    }

    /// The box with point 3 lifted by 0.2 (edge (3 2) no longer along X) and `relation`
    /// added between the edges `edges` (by their ends, reference first).
    fn skewed_box_with(
        kind: RelationKind,
        edges: &[(usize, usize)],
    ) -> (BlockMeshModel, SettledEdit) {
        let mut model = box_model();
        let lift = move_point(&model, 3, DVec3::Y * 0.2);
        run(&mut model, lift);
        let ids: Vec<LineId> = edges.iter().map(|(a, b)| line(&model, *a, *b)).collect();
        let relation = Relation::new(kind, ids, Vec::new());
        let add = command_to_change_relations(&model, |relations, _| relations.push(relation));
        let settled = settle(&model, vec![add], ConflictPolicy::Refuse).unwrap();
        run(&mut model, settled.commands.clone());
        (model, settled)
    }

    #[test]
    fn the_follower_moves_its_swinging_end_and_nothing_else() {
        let (model, settled) = skewed_box_with(RelationKind::Parallel, &[(0, 1), (3, 2)]);
        assert!(all_met(&model));
        assert_eq!(
            moved_corners(&model),
            vec![3],
            "v3 only; v2, the hinge, stays"
        );
        let back = position(&model, 3);
        assert!((back.y - 1.0).abs() < 1e-12, "straight back down: {back}");
        assert_eq!((back.x, back.z), (0.0, 0.0), "not a hair sideways: {back}");
        assert_eq!(settled.moved_corners.len(), 1, "and it is told");
        assert!((settled.moved_corners[0].1 - 0.2).abs() < 1e-12);
    }

    #[test]
    fn the_hinge_is_the_lower_numbered_free_end() {
        // Turned round: (3 2) is the reference now, so (0 1) follows, and of its two free
        // ends v1 swings about v0.
        let (model, _) = skewed_box_with(RelationKind::Parallel, &[(3, 2), (0, 1)]);
        assert!(all_met(&model));
        assert_eq!(
            moved_corners(&model),
            vec![1, 3],
            "3 was lifted by hand, 1 swung"
        );
        assert_eq!(
            position(&model, 0),
            DVec3::ZERO,
            "the hinge stays, bit for bit"
        );
    }

    #[test]
    fn dragging_a_reference_moves_followers_and_dragging_a_follower_never_moves_the_reference() {
        let model = box_model();
        let relation = Relation::new(
            RelationKind::Parallel,
            vec![line(&model, 0, 1), line(&model, 3, 2)],
            vec![],
        );
        let model = with_relation(model, relation);
        // Drag the follower's v3 up: its other end v2 comes along, the reference stays.
        let mut dragged = model.clone();
        let settled = settle(
            &model,
            move_point(&model, 3, DVec3::Y * 0.5),
            ConflictPolicy::Refuse,
        )
        .unwrap();
        run(&mut dragged, settled.commands);
        assert_eq!(moved_corners(&dragged), vec![2, 3]);
        assert!(all_met(&dragged));
        // Drag the reference's v0 up: the follower swings v3 about v2.
        let mut dragged = model.clone();
        let settled = settle(
            &model,
            move_point(&model, 0, DVec3::Y * 0.5),
            ConflictPolicy::Refuse,
        )
        .unwrap();
        run(&mut dragged, settled.commands);
        assert_eq!(moved_corners(&dragged), vec![0, 3]);
        assert!(all_met(&dragged));
    }

    #[test]
    fn a_chain_settles_downstream_one_stage_after_another() {
        let model = box_model();
        let first = Relation::new(
            RelationKind::Parallel,
            vec![line(&model, 0, 1), line(&model, 3, 2)],
            vec![],
        );
        let model = with_relation(model, first);
        let second = Relation::new(
            RelationKind::Parallel,
            vec![line(&model, 3, 2), line(&model, 7, 6)],
            vec![],
        );
        let model = with_relation(model, second);
        let mut dragged = model.clone();
        let settled = settle(
            &model,
            move_point(&model, 0, DVec3::Y * 0.3),
            ConflictPolicy::Refuse,
        )
        .unwrap();
        run(&mut dragged, settled.commands);
        assert!(all_met(&dragged));
        assert_eq!(
            moved_corners(&dragged),
            vec![0, 3, 7],
            "v0 by hand, v3 for the first, v7 for the second; every hinge stays"
        );
    }

    #[test]
    fn a_held_follower_swaps_the_roles_once_with_a_note() {
        let mut model = box_model();
        let lift = move_point(&model, 3, DVec3::Y * 0.2);
        run(&mut model, lift);
        let lock = command_to_change_relations(&model, |_, locks| {
            for i in [2, 3] {
                let element = LockedElement::Point(point(&model, i));
                locks.insert(element, LockAxes::IN_PLACE.fitted_to(element));
            }
        });
        run(&mut model, vec![lock]);
        let relation = Relation::new(
            RelationKind::Parallel,
            vec![line(&model, 0, 1), line(&model, 3, 2)],
            vec![],
        );
        let (oriented, note) = oriented_for_adding(&model, relation.clone());
        assert_eq!(Some(oriented.clone()), relation.swapped());
        assert!(note.unwrap().to_string().contains("cannot move"));
        let model = with_relation(model, oriented);
        assert!(all_met(&model));
        assert_eq!(position(&model, 0), DVec3::ZERO, "v0 is the hinge");
    }

    #[test]
    fn without_relations_an_edit_passes_untouched() {
        let model = box_model();
        let commands = move_point(&model, 0, DVec3::X * 0.1);
        let settled = settle(&model, commands.clone(), ConflictPolicy::Refuse).unwrap();
        assert_eq!(settled.commands, commands);
        assert!(settled.notes.is_empty());
    }

    #[test]
    fn a_dragged_point_takes_its_partner_along() {
        let model = box_model();
        let top = line(&model, 3, 2);
        let mut model = with_relation(
            model,
            Relation::new(RelationKind::AlongAxis(Axis::X), vec![top], vec![]),
        );
        let commands = move_point(&model, 3, DVec3::Y * 0.5);
        let settled = settle(&model, commands, ConflictPolicy::Refuse).unwrap();
        run(&mut model, settled.commands);
        assert!(
            (position(&model, 3).y - 1.5).abs() < 1e-12,
            "where it was put"
        );
        assert!(
            (position(&model, 2).y - 1.5).abs() < 1e-9,
            "the other end follows: {}",
            position(&model, 2)
        );
        assert!(
            (position(&model, 2).x - 2.0).abs() < 1e-9,
            "and only as far as needed"
        );
    }

    #[test]
    fn a_locked_partner_refuses_or_breaks() {
        let model = box_model();
        let top = line(&model, 3, 2);
        let mut model = with_relation(
            model,
            Relation::new(RelationKind::AlongAxis(Axis::X), vec![top], vec![]),
        );
        let lock = command_to_change_relations(&model, |_, locks| {
            locks.insert(
                LockedElement::Point(point(&model, 2)),
                LockAxes::IN_PLACE.fitted_to(LockedElement::Point(point(&model, 2))),
            );
        });
        run(&mut model, vec![lock]);
        let commands = move_point(&model, 3, DVec3::Y * 0.5);
        let refusal = settle(&model, commands.clone(), ConflictPolicy::Refuse).unwrap_err();
        assert!(refusal.can_break);
        assert!(
            refusal.text().to_string().starts_with("Along X"),
            "{}",
            refusal.text()
        );
        let settled = settle(&model, commands, ConflictPolicy::Break).unwrap();
        assert!(
            settled
                .notes
                .iter()
                .any(|(_, n)| n.to_string().starts_with("Broke 1 relation"))
        );
        run(&mut model, settled.commands);
        assert!(model.settings().relations.is_empty(), "removed, hard");
        assert!((position(&model, 3).y - 1.5).abs() < 1e-12);
    }

    #[test]
    fn locked_coordinates_go_back_and_say_so() {
        let mut model = box_model();
        let lock = command_to_change_relations(&model, |_, locks| {
            locks.insert(
                LockedElement::Point(point(&model, 0)),
                LockAxes {
                    translation: [false, false, true],
                    rotation: [false; 3],
                },
            );
        });
        run(&mut model, vec![lock]);
        let commands = move_point(&model, 0, DVec3::new(0.1, 0.0, 0.3));
        let settled = settle(&model, commands, ConflictPolicy::Refuse).unwrap();
        assert!(
            settled.notes[0].1.to_string().contains("kept its place"),
            "{:?}",
            settled.notes
        );
        run(&mut model, settled.commands);
        assert_eq!(position(&model, 0), DVec3::new(0.1, 0.0, 0.0));
    }

    #[test]
    fn a_contradicting_relation_is_refused_even_when_breaking() {
        let model = box_model();
        let (bottom, side) = (line(&model, 0, 1), line(&model, 1, 2));
        let model = with_relation(
            model,
            Relation::new(RelationKind::Perpendicular, vec![bottom, side], vec![]),
        );
        let add = command_to_change_relations(&model, |relations, _| {
            relations.push(Relation::new(
                RelationKind::Parallel,
                vec![bottom, side],
                vec![],
            ));
        });
        let refusal = settle(&model, vec![add], ConflictPolicy::Break).unwrap_err();
        assert!(!refusal.can_break, "over-defined, not broken: {refusal:?}");
    }

    #[test]
    fn a_relation_that_no_longer_fits_goes_with_a_note() {
        let model = box_model();
        let bottom = line(&model, 0, 1);
        let mut model = with_relation(
            model,
            Relation::new(RelationKind::FixedLength, vec![bottom], vec![]).with_value(2.0),
        );
        let mut curved = model.line(bottom).unwrap().clone();
        curved.shape = LineShape::ArcThroughPoint(DVec3::new(1.0, -0.4, 0.0));
        let settled = settle(
            &model,
            vec![ModelCommand::set_line(bottom, curved)],
            ConflictPolicy::Refuse,
        )
        .unwrap();
        assert!(
            settled.notes[0].1.to_string().contains("Fixed length"),
            "{:?}",
            settled.notes
        );
        run(&mut model, settled.commands);
        assert!(model.settings().relations.is_empty());
    }

    #[test]
    fn a_fixed_radius_bends_the_arc_and_keeps_its_form() {
        let mut model = box_model();
        let bottom = line(&model, 0, 1);
        let mut arc = model.line(bottom).unwrap().clone();
        arc.shape = LineShape::ArcAngleAxis {
            angle_deg: 90.0,
            axis: DVec3::Z,
        };
        run(&mut model, vec![ModelCommand::set_line(bottom, arc)]);
        let radius = 2.0_f64.sqrt();
        let fixed = relation_for(&model, RelationKind::FixedRadius, &[], &[bottom], false).unwrap();
        let mut model = with_relation(model, fixed);
        assert!((model.settings().relations[0].value - radius).abs() < 1e-12);
        // Pull the far end out: the arc must bend to keep its radius.
        let commands = move_point(&model, 1, DVec3::X * 0.5);
        let settled = settle(&model, commands, ConflictPolicy::Refuse).unwrap();
        run(&mut model, settled.commands);
        let line = model.line(bottom).unwrap();
        assert!(
            matches!(line.shape, LineShape::ArcAngleAxis { .. }),
            "{:?}",
            line.shape
        );
        let geometry = arc_geometry(position(&model, 0), position(&model, 1), &line.shape).unwrap();
        assert!(
            (geometry.radius - radius).abs() < 1e-8,
            "{}",
            geometry.radius
        );
        assert_eq!(position(&model, 1), DVec3::new(2.5, 0.0, 0.0));
    }

    #[test]
    fn applicable_kinds_follow_the_picked_shapes() {
        let model = box_model();
        let (bottom, top) = (line(&model, 0, 1), line(&model, 3, 2));
        let one = applicable_kinds(&model, &[], &[bottom]);
        assert!(one.contains(&RelationKind::AlongAxis(Axis::Y)));
        assert!(one.contains(&RelationKind::FixedLength));
        assert!(!one.contains(&RelationKind::FixedRadius));
        let two = applicable_kinds(&model, &[], &[bottom, top]);
        assert!(two.contains(&RelationKind::Parallel) && two.contains(&RelationKind::EqualLength));
        assert!(!two.contains(&RelationKind::AlongAxis(Axis::X)));
    }

    #[test]
    fn an_arc_in_a_plane_is_laid_into_it_whole() {
        // The bottom edge (along X at z = 0) bent through a point above and before it.
        let mut model = box_model();
        let bottom = make_arc(&mut model, 0, 1, DVec3::new(1.0, -0.4, 0.3));
        let flat = relation_for(
            &model,
            RelationKind::InPlane(Axis::Z),
            &[],
            &[bottom],
            false,
        )
        .unwrap();
        let model = with_relation(model, flat);
        let LineShape::ArcThroughPoint(through) = model.line(bottom).unwrap().shape else {
            panic!("{:?}", model.line(bottom).unwrap().shape);
        };
        assert!(through.z.abs() < 1e-8, "{through}");
        assert!(
            through.y < -0.1,
            "the arc keeps its bend in the plane: {through}"
        );
        assert_eq!(position(&model, 0).z, 0.0);
        assert!(position(&model, 1).z.abs() < 1e-8);
    }

    #[test]
    fn an_arc_parallel_to_a_plane_keeps_its_ends_level_and_its_point_free() {
        let mut model = box_model();
        let bottom = make_arc(&mut model, 0, 1, DVec3::new(1.0, -0.4, 0.3));
        let level = relation_for(
            &model,
            RelationKind::ParallelToPlane(Axis::Z),
            &[],
            &[bottom],
            false,
        )
        .unwrap();
        let model = with_relation(model, level);
        assert_eq!(
            model.line(bottom).unwrap().shape,
            LineShape::ArcThroughPoint(DVec3::new(1.0, -0.4, 0.3))
        );
        assert!(applicable_kinds(&model, &[], &[bottom]).contains(&RelationKind::InPlane(Axis::Z)));
        let straight = line(&model, 3, 2);
        assert!(
            !applicable_kinds(&model, &[], &[straight]).contains(&RelationKind::InPlane(Axis::Z))
        );
    }

    #[test]
    fn a_spline_in_a_plane_has_every_point_laid_into_it() {
        let mut model = box_model();
        let bottom = line(&model, 0, 1);
        let mut spline = model.line(bottom).unwrap().clone();
        spline.shape = LineShape::Spline(vec![
            DVec3::new(0.5, -0.2, 0.1),
            DVec3::new(1.0, -0.3, -0.2),
            DVec3::new(1.5, -0.2, 0.4),
        ]);
        run(&mut model, vec![ModelCommand::set_line(bottom, spline)]);
        let flat = relation_for(
            &model,
            RelationKind::InPlane(Axis::Z),
            &[],
            &[bottom],
            false,
        )
        .unwrap();
        let model = with_relation(model, flat);
        let LineShape::Spline(points) = &model.line(bottom).unwrap().shape else {
            panic!("{:?}", model.line(bottom).unwrap().shape);
        };
        let level = position(&model, 0).z;
        assert_eq!(points.len(), 3);
        assert!(
            points.iter().all(|p| (p.z - level).abs() < 1e-8),
            "{points:?}"
        );
    }

    /// Gives the edge between points `a` and `b` (file indices) the arc through `through`.
    fn make_arc(model: &mut BlockMeshModel, a: usize, b: usize, through: DVec3) -> LineId {
        let id = line(model, a, b);
        let mut arc = model.line(id).unwrap().clone();
        arc.shape = LineShape::ArcThroughPoint(through);
        run(model, vec![ModelCommand::set_line(id, arc)]);
        id
    }

    #[test]
    fn a_midpoint_relation_pulls_the_point_and_follows_the_edge() {
        // A free point added above the bottom edge.
        let mut model = box_model();
        let free = model.allocate_vertex_id();
        run(
            &mut model,
            vec![ModelCommand::add_vertex(
                free,
                mesh_model::Vertex::at(DVec3::new(0.7, 0.3, 0.0)),
            )],
        );
        let bottom = line(&model, 0, 1);
        let relation =
            relation_for(&model, RelationKind::Midpoint, &[free], &[bottom], false).unwrap();
        let mut model = with_relation(model, relation);
        let at = |m: &BlockMeshModel| m.vertex(free).unwrap().world_position;
        // The edge was picked first: it stays, the loose point follows.
        assert!(
            at(&model).distance(DVec3::new(1.0, 0.0, 0.0)) < 1e-12,
            "{}",
            at(&model)
        );
        assert!(moved_corners(&model).is_empty());
        let commands = move_point(&model, 1, DVec3::X);
        let settled = settle(&model, commands, ConflictPolicy::Refuse).unwrap();
        run(&mut model, settled.commands);
        assert!(
            at(&model).distance(DVec3::new(1.5, 0.0, 0.0)) < 1e-12,
            "{}",
            at(&model)
        );
        assert_eq!(moved_corners(&model), vec![1], "only the dragged corner");
        // It does not take an end of its own edge.
        let end = point(&model, 0);
        assert!(relation_for(&model, RelationKind::Midpoint, &[end], &[bottom], false).is_none());
    }

    #[test]
    fn symmetric_points_mirror_each_other_about_the_plane_through_their_middle() {
        let model = box_model();
        let (p0, p1) = (point(&model, 0), point(&model, 1));
        let relation = relation_for(
            &model,
            RelationKind::SymmetricAboutPlane(Axis::X),
            &[p0, p1],
            &[],
            false,
        )
        .unwrap();
        assert!((relation.value - 1.0).abs() < 1e-12, "the plane x = 1");
        let mut model = with_relation(model, relation);
        let commands = move_point(&model, 0, DVec3::new(-0.5, 0.2, 0.0));
        let settled = settle(&model, commands, ConflictPolicy::Refuse).unwrap();
        run(&mut model, settled.commands);
        assert!(
            position(&model, 1).distance(DVec3::new(2.5, 0.2, 0.0)) < 1e-9,
            "{}",
            position(&model, 1)
        );
    }

    #[test]
    fn three_picked_edges_find_their_mirror_and_two_arcs_their_centre() {
        let mut model = box_model();
        // No one of these three mirrors the other two exactly; the one that comes closest
        // becomes the mirror, and the solve does the rest.
        let picks = [line(&model, 0, 1), line(&model, 3, 2), line(&model, 0, 3)];
        let relation = relation_for(&model, RelationKind::SymmetricAboutEdge, &[], &picks, false)
            .expect("one of the three is a mirror");
        assert_eq!(relation.edges.len(), 3);
        // Concentric arcs: two arcs on the box's front and back bottom edges.
        let front = make_arc(&mut model, 0, 1, DVec3::new(1.0, -0.4, 0.0));
        let back = make_arc(&mut model, 4, 5, DVec3::new(1.0, -0.2, 1.0));
        let concentric =
            relation_for(&model, RelationKind::Concentric, &[], &[front, back], false).unwrap();
        let model = with_relation(model, concentric);
        let scale = model_scale(&model);
        assert!(mesh_model::relations::measure::is_met(
            &model.settings().relations[0],
            &model,
            scale
        ));
        let centre = |id: LineId| {
            let line = model.line(id).unwrap();
            let p = |v: VertexId| model.vertex(v).unwrap().world_position;
            arc_geometry(p(line.start), p(line.end), &line.shape)
                .unwrap()
                .centre
        };
        assert!(centre(front).distance(centre(back)) < 1e-8);
        assert!(
            relation_for(&model, RelationKind::Coradial, &[], &[front, back], false).is_some(),
            "arcs, so coradial is offered too"
        );
    }

    /// The box with the points at `indices` anchored.
    fn with_anchors(mut model: BlockMeshModel, indices: &[usize]) -> BlockMeshModel {
        let points: BTreeSet<VertexId> = indices.iter().map(|i| point(&model, *i)).collect();
        let commands = commands_to_set_anchored(&model, &points, true);
        run(&mut model, commands);
        model
    }

    #[test]
    fn an_anchored_partner_stays_and_the_edit_is_refused_or_breaks() {
        let model = box_model();
        let top = line(&model, 3, 2);
        let model = with_relation(
            model,
            Relation::new(RelationKind::AlongAxis(Axis::X), vec![top], vec![]),
        );
        let mut model = with_anchors(model, &[2]);
        let commands = move_point(&model, 3, DVec3::Y * 0.5);
        let refusal = settle(&model, commands.clone(), ConflictPolicy::Refuse).unwrap_err();
        assert!(refusal.can_break);
        let settled = settle(&model, commands, ConflictPolicy::Break).unwrap();
        run(&mut model, settled.commands);
        assert!(model.settings().relations.is_empty());
        assert_eq!(
            position(&model, 2),
            DVec3::new(2.0, 1.0, 0.0),
            "never moved"
        );
    }

    #[test]
    fn an_unanchored_corner_follows_with_a_note_and_an_anchored_one_does_not() {
        let model = box_model();
        let top = line(&model, 3, 2);
        let model = with_relation(
            model,
            Relation::new(RelationKind::AlongAxis(Axis::X), vec![top], vec![]),
        );
        let commands = move_point(&model, 3, DVec3::Y * 0.5);
        let settled = settle(&model, commands, ConflictPolicy::Refuse).unwrap();
        assert!(
            settled
                .moved_corners
                .iter()
                .any(|(id, _)| *id == point(&model, 2)),
            "the corner that had to move is reported: {:?}",
            settled.moved_corners
        );
        let anchored = with_anchors(model, &[2]);
        let commands = move_point(&anchored, 3, DVec3::Y * 0.5);
        assert!(
            settle(&anchored, commands, ConflictPolicy::Refuse).is_err(),
            "with the corner anchored the same edit cannot be met"
        );
    }

    #[test]
    fn anchored_edges_cannot_be_related_unless_they_already_agree() {
        let model = with_anchors(box_model(), &[0, 1, 2, 3]);
        let lifted = {
            let mut model = model.clone();
            let lift = move_point(&model, 3, DVec3::Y * 0.2);
            run(&mut model, lift);
            model
        };
        let cannot = Relation::new(
            RelationKind::Parallel,
            vec![line(&lifted, 0, 1), line(&lifted, 3, 2)],
            vec![],
        );
        let add = command_to_change_relations(&lifted, |relations, _| relations.push(cannot));
        assert!(
            settle(&lifted, vec![add], ConflictPolicy::Refuse).is_err(),
            "all four ends are anchored and the edges are not parallel"
        );
        let agrees = Relation::new(
            RelationKind::AlongAxis(Axis::X),
            vec![line(&model, 3, 2)],
            vec![],
        );
        let add = command_to_change_relations(&model, |relations, _| relations.push(agrees));
        assert!(
            settle(&model, vec![add], ConflictPolicy::Refuse).is_ok(),
            "it already holds, so nothing has to move"
        );
    }

    #[test]
    fn anchored_points_count_as_ground_for_the_degrees_of_freedom() {
        let model = box_model();
        let relation = Relation::new(
            RelationKind::AlongAxis(Axis::X),
            vec![line(&model, 3, 2)],
            vec![],
        );
        let free =
            mesh_model::relations::freedom::count(&with_relation(model.clone(), relation.clone()));
        let pinned = mesh_model::relations::freedom::count(&with_anchors(
            with_relation(model, relation),
            &[2, 3],
        ));
        assert!(
            pinned.total_free < free.total_free,
            "{} free with anchors, {} without",
            pinned.total_free,
            free.total_free
        );
    }

    /// Four loose points on the x axis joined by three edges, all collinear (first edge
    /// the reference); the points and the edges.
    fn collinear_chain() -> (BlockMeshModel, Vec<VertexId>, Vec<LineId>) {
        let mut model = BlockMeshModel::default();
        let points: Vec<VertexId> = (0..4)
            .map(|i| {
                let id = model.allocate_vertex_id();
                let at = mesh_model::Vertex::at(DVec3::X * i as f64);
                run(&mut model, vec![ModelCommand::add_vertex(id, at)]);
                id
            })
            .collect();
        let lines: Vec<LineId> = points
            .windows(2)
            .map(|pair| {
                let id = model.allocate_line_id();
                let line = mesh_model::Line {
                    start: pair[0],
                    end: pair[1],
                    shape: LineShape::Straight,
                };
                run(&mut model, vec![ModelCommand::add_line(id, line)]);
                id
            })
            .collect();
        let relation = Relation::new(RelationKind::Collinear, lines.clone(), vec![]);
        (with_relation(model, relation), points, lines)
    }

    #[test]
    fn a_dragged_follower_turns_an_unanchored_reference_but_never_an_anchored_one() {
        let (mut model, points, _) = collinear_chain();
        let last = points[3];
        let sideways = DVec3::Y * 0.3;
        let commands = commands_to_move(&model, &BTreeSet::from([last]), sideways);
        let settled = settle(&model, commands, ConflictPolicy::Refuse).unwrap();
        run(&mut model, settled.commands);
        assert_eq!(
            model.vertex(last).unwrap().world_position,
            DVec3::new(3.0, 0.3, 0.0),
            "exactly where it was put"
        );
        assert!(all_met(&model), "the whole line turned to meet it");
        let (chain, points, _) = collinear_chain();
        let anchored = {
            let reference = BTreeSet::from([points[0], points[1]]);
            let mut model = chain.clone();
            run(
                &mut model,
                commands_to_set_anchored(&chain, &reference, true),
            );
            model
        };
        let commands = commands_to_move(&anchored, &BTreeSet::from([points[3]]), sideways);
        assert!(
            settle(&anchored, commands, ConflictPolicy::Refuse).is_err(),
            "an anchored reference stays put, so the drag is refused"
        );
        let commands = commands_to_move(&anchored, &BTreeSet::from([points[3]]), DVec3::X * 0.5);
        assert!(
            settle(&anchored, commands, ConflictPolicy::Refuse).is_ok(),
            "along the line it still slides"
        );
    }

    #[test]
    fn a_reference_with_its_own_relation_moves_only_as_that_relation_allows() {
        let (chain, points, lines) = collinear_chain();
        let mut model = with_relation(
            chain,
            Relation::new(RelationKind::AlongAxis(Axis::X), vec![lines[0]], vec![]),
        );
        let commands = commands_to_move(&model, &BTreeSet::from([points[3]]), DVec3::Y * 0.3);
        let settled = settle(&model, commands, ConflictPolicy::Refuse).unwrap();
        run(&mut model, settled.commands);
        assert!(all_met(&model), "still along X and still collinear");
        for id in &points {
            assert!(
                (model.vertex(*id).unwrap().world_position.y - 0.3).abs() < 1e-9,
                "the line shifted up without turning"
            );
        }
    }

    #[test]
    fn flipping_a_tangent_puts_the_pin_on_the_other_side_and_back() {
        let (mut model, side) = tangent_box();
        let flip = |model: &BlockMeshModel| commands_to_flip(model, 0).unwrap();
        let settled = settle(&model, flip(&model), ConflictPolicy::Refuse).unwrap();
        run(&mut model, settled.commands);
        assert!(all_met(&model));
        let (pin, _) = pin_of(&model, side);
        assert!(
            pin.x < 2.0 && pin.y.abs() < 1e-9,
            "back along the bottom edge, a cusp: {pin}"
        );
        assert!(moved_corners(&model).is_empty(), "only the spline gave way");
        let settled = settle(&model, flip(&model), ConflictPolicy::Refuse).unwrap();
        run(&mut model, settled.commands);
        let (pin, _) = pin_of(&model, side);
        assert!(pin.x > 2.0 && pin.y.abs() < 1e-9, "smooth again: {pin}");
    }

    #[test]
    fn symmetric_edges_pair_their_ends_the_way_they_were_added_until_flipped() {
        let model = box_model();
        let (front, back) = (line(&model, 0, 1), line(&model, 4, 5));
        let relation = relation_for(
            &model,
            RelationKind::SymmetricAboutPlane(Axis::Z),
            &[],
            &[front, back],
            false,
        )
        .unwrap();
        assert!(all_met(&with_relation(model.clone(), relation.clone())));
        let other_way = relation.flipped().unwrap();
        let scale = model_scale(&model);
        assert!(
            !mesh_model::relations::measure::is_met(&other_way, &model, scale),
            "start with end would cross the back edge over"
        );
        assert!(
            Relation::new(RelationKind::Parallel, vec![front, back], vec![])
                .flipped()
                .is_none(),
            "parallel has only one way"
        );
    }

    #[test]
    fn flipping_a_tangent_arc_takes_the_rest_of_its_circle() {
        let mut model = box_model();
        let side = make_arc(&mut model, 1, 2, DVec3::new(2.5, 0.5, 0.0));
        let tangent = Relation::new(
            RelationKind::Tangent,
            vec![line(&model, 0, 1), side],
            vec![],
        );
        let mut model = with_relation(model, tangent);
        assert!(all_met(&model), "a half circle leaving along +X: smooth");
        let settled = settle(
            &model,
            commands_to_flip(&model, 0).unwrap(),
            ConflictPolicy::Refuse,
        )
        .unwrap();
        run(&mut model, settled.commands);
        assert!(all_met(&model));
        assert!(model.settings().relations[0].is_flipped);
        let LineShape::ArcThroughPoint(through) = model.line(side).unwrap().shape else {
            panic!("still an arc through a point");
        };
        assert!(
            through.distance(DVec3::new(1.5, 0.5, 0.0)) < 1e-9,
            "the other half of the same circle: {through}"
        );
        assert!(moved_corners(&model).is_empty());
    }

    /// The corners of face (a b c d) of the box, as an area relation names it.
    fn corners(model: &BlockMeshModel, indices: [usize; 4]) -> Vec<VertexId> {
        indices.iter().map(|i| point(model, *i)).collect()
    }

    /// The area of face `indices` of `model`.
    fn area_of(model: &BlockMeshModel, indices: [usize; 4]) -> f64 {
        mesh_model::relations::measure::face_area(model, &corners(model, indices)).unwrap()
    }

    /// The box with a fixed area on its bottom face (0 1 2 3), 2 square units.
    fn fixed_area_box() -> BlockMeshModel {
        let model = box_model();
        let relation = relation_for(
            &model,
            RelationKind::FixedArea,
            &corners(&model, [0, 1, 2, 3]),
            &[],
            false,
        )
        .expect("a face fits a fixed area");
        assert!(
            (relation.value - 2.0).abs() < 1e-9,
            "starts at what it measures"
        );
        with_relation(model, relation)
    }

    #[test]
    fn a_fixed_area_holds_while_a_side_is_dragged_longer() {
        let model = fixed_area_box();
        let commands = move_point(&model, 1, DVec3::new(1.0, 0.0, 0.0));
        let settled = settle(&model, commands, ConflictPolicy::Refuse).unwrap();
        let mut after = model.clone();
        run(&mut after, settled.commands);
        assert!(
            (position(&after, 1).x - 3.0).abs() < 1e-12,
            "the dragged point stays"
        );
        assert!((area_of(&after, [0, 1, 2, 3]) - 2.0).abs() < 1e-6);
    }

    #[test]
    fn an_area_that_would_squash_its_face_refuses_the_edit_and_says_why() {
        let model = fixed_area_box();
        let commands = move_point(&model, 1, DVec3::new(300.0, 0.0, 0.0));
        let refusal = settle(&model, commands.clone(), ConflictPolicy::Refuse).unwrap_err();
        assert!(refusal.can_break);
        assert_eq!(refusal.reasons.len(), 1);
        let text = refusal.text().to_string();
        assert!(text.starts_with("Fixed area (v0 v1 v2 v3) stops"), "{text}");
        assert!(text.contains("face (v0 v1 v2 v3) would"), "{text}");
        assert!(text.contains("Preferences > Editing"), "{text}");
        // Looser limits let it through.
        let loose = AreaLimits {
            max_aspect_ratio: 1e9,
            min_corner_angle_deg: 0.0,
        };
        assert!(settle_within(&model, commands.clone(), ConflictPolicy::Refuse, loose).is_ok());
        // Breaking removes the area and makes the edit as asked.
        let settled = settle(&model, commands, ConflictPolicy::Break).unwrap();
        let mut after = model.clone();
        run(&mut after, settled.commands);
        assert!(after.settings().relations.is_empty());
        assert!(
            (position(&after, 2).y - 1.0).abs() < 1e-12,
            "nothing squashed"
        );
    }

    #[test]
    fn a_face_already_past_the_limits_may_stay_so() {
        let model = fixed_area_box();
        let shape = |model: &BlockMeshModel| {
            mesh_model::relations::measure::face_shape(model, &corners(model, [0, 1, 2, 3]))
                .unwrap()
        };
        let strict = AreaLimits {
            max_aspect_ratio: 1.5,
            min_corner_angle_deg: 10.0,
        };
        assert!(shape(&model).0 > 1.5, "the box's bottom is 2:1 already");
        // A move along the face's own line changes nothing about its shape.
        let commands = move_point(&model, 4, DVec3::new(0.0, 0.0, 1.0));
        assert!(settle_within(&model, commands, ConflictPolicy::Refuse, strict).is_ok());
    }

    #[test]
    fn an_equal_area_follows_the_first_face() {
        let model = box_model();
        let faces: Vec<VertexId> = [[0, 1, 2, 3], [4, 5, 6, 7]]
            .into_iter()
            .flat_map(|face| corners(&model, face))
            .collect();
        let relation = relation_for(&model, RelationKind::EqualArea, &faces, &[], false).unwrap();
        let model = with_relation(model, relation);
        let commands = move_point(&model, 1, DVec3::new(1.0, 0.0, 0.0));
        let settled = settle(&model, commands, ConflictPolicy::Refuse).unwrap();
        let mut after = model.clone();
        run(&mut after, settled.commands);
        assert!(
            (area_of(&after, [0, 1, 2, 3]) - 2.5).abs() < 1e-9,
            "the first face is as dragged"
        );
        assert!(
            (area_of(&after, [4, 5, 6, 7]) - 2.5).abs() < 1e-6,
            "the second follows"
        );
    }

    #[test]
    fn an_area_ratio_starts_at_the_ratio_the_faces_have() {
        let model = box_model();
        let faces: Vec<VertexId> = [[0, 1, 2, 3], [0, 1, 5, 4]]
            .into_iter()
            .flat_map(|face| corners(&model, face))
            .collect();
        let relation = relation_for(&model, RelationKind::AreaRatio, &faces, &[], false).unwrap();
        assert!((relation.value - 1.0).abs() < 1e-9);
        let faces: Vec<VertexId> = [[0, 1, 2, 3], [0, 3, 7, 4]]
            .into_iter()
            .flat_map(|face| corners(&model, face))
            .collect();
        let relation = relation_for(&model, RelationKind::AreaRatio, &faces, &[], false).unwrap();
        assert!((relation.value - 0.5).abs() < 1e-9);
    }

    #[test]
    fn a_length_ratio_keeps_the_second_edge_in_proportion() {
        let model = box_model();
        let edges = [line(&model, 0, 1), line(&model, 0, 3)];
        let relation = relation_for(&model, RelationKind::LengthRatio, &[], &edges, false).unwrap();
        assert!((relation.value - 0.5).abs() < 1e-12);
        let model = with_relation(model, relation);
        let commands = move_point(&model, 1, DVec3::new(2.0, 0.0, 0.0));
        let settled = settle(&model, commands, ConflictPolicy::Refuse).unwrap();
        let mut after = model.clone();
        run(&mut after, settled.commands);
        let length = |a, b| position(&after, a).distance(position(&after, b));
        assert!((length(0, 1) - 4.0).abs() < 1e-12);
        assert!((length(0, 3) - 2.0).abs() < 1e-6, "{}", length(0, 3));
    }

    #[test]
    fn swapping_a_ratio_turns_the_faces_or_edges_round_and_inverts_it() {
        let model = box_model();
        let faces: Vec<VertexId> = [[0, 1, 2, 3], [0, 3, 7, 4]]
            .into_iter()
            .flat_map(|face| corners(&model, face))
            .collect();
        let relation = relation_for(&model, RelationKind::AreaRatio, &faces, &[], false).unwrap();
        let swapped = relation.swapped().unwrap();
        assert_eq!(swapped.points[..4], faces[4..]);
        assert_eq!(swapped.points[4..], faces[..4]);
        assert!((swapped.value - 2.0).abs() < 1e-9);
        assert!(mesh_model::relations::measure::is_met(
            &swapped,
            &model,
            model_scale(&model)
        ));
        let edges = [line(&model, 0, 1), line(&model, 0, 3), line(&model, 4, 5)];
        let ratio =
            relation_for(&model, RelationKind::LengthRatio, &[], &edges[..2], false).unwrap();
        assert!((ratio.swapped().unwrap().value - 2.0).abs() < 1e-12);
        let three = relation_for(&model, RelationKind::LengthRatio, &[], &edges, false).unwrap();
        assert!(three.swapped().is_none(), "no one ratio for both followers");
    }
}
