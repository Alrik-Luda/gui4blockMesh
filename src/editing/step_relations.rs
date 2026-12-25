//! Relations, locks and anchors as steps of the step tree.
//!
//! Which relation a later step means is told by its kind and its elements ([`RelationKey`]),
//! never by its place in the list, so it stays the same one whatever comes before it. Its
//! value, which element stays and which way it holds may change; the key does not.
//!
//! An edit can end a relation whose elements stay: it does not fit any more (an arc of "equal
//! radius" made straight), or it was in the way and the user has such relations broken. Then
//! [`super::steps::plan_steps`] puts a step "Remove relation" before the edit.

use mesh_model::{
    AreaLimits, BlockMeshModel, LineId, LockAxes, LockedElement, ModelCommand, Relation,
    RelationKind, VertexId, relations::measure::fit_problem,
};
use text_src::{Message, StatusId, report, status};

use super::plane_snap::commands_to_snap_to_plane;
use super::references::reference_named;
use super::relations::{
    SettledEdit, command_to_change_relations, commands_to_flip, commands_to_set_anchored,
    commands_to_solve, settle,
};
use super::step_marks::StepName;
use super::steps::{Part, Run, StepOutcome, points_of_part};
use super::variables::{relation_value, variable_values};

/// Which relation is meant, whatever its value, its roles and the way it holds.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct RelationKey {
    kind: RelationKind,
    /// The mirror of a symmetry about an edge: the same three edges can have another one.
    mirror: Option<LineId>,
    edges: Vec<LineId>,
    /// The points; for the kinds that take faces, the corners of each face.
    points: Vec<Vec<VertexId>>,
    plane: Option<String>,
}

impl RelationKey {
    /// The key of `relation`.
    pub fn of(relation: &Relation) -> Self {
        let sorted = |points: &[VertexId]| {
            let mut points = points.to_vec();
            points.sort();
            points
        };
        let mut edges = relation.edges.clone();
        edges.sort();
        let n_together = if relation.kind.takes_faces() { 4 } else { 1 };
        let mut points: Vec<Vec<VertexId>> =
            relation.points.chunks(n_together).map(sorted).collect();
        points.sort();
        let is_mirrored = relation.kind == RelationKind::SymmetricAboutEdge;
        Self {
            kind: relation.kind,
            mirror: relation.edges.first().copied().filter(|_| is_mirrored),
            edges,
            points,
            plane: relation.plane.clone(),
        }
    }

    /// True if `relation` is the one meant. Points kept on a plane are each on their own: one
    /// of them in common is enough.
    fn means(&self, relation: &Relation) -> bool {
        if self.kind != RelationKind::OnPlane {
            return *self == Self::of(relation);
        }
        relation.kind == self.kind
            && relation.plane == self.plane
            && (relation.points.iter()).any(|id| self.points.contains(&vec![*id]))
    }
}

/// The place of the relation meant by `relation` in the list of `model`.
pub fn place_of(model: &BlockMeshModel, relation: &Relation) -> Option<usize> {
    let key = RelationKey::of(relation);
    let relations = &model.settings().relations;
    // Two of a kind can share points on a plane: the very same comes first.
    (relations.iter())
        .position(|own| RelationKey::of(own) == key)
        .or_else(|| relations.iter().position(|own| key.means(own)))
}

/// The relations of `before` that an edit ended, `after` being the model it gave. Those of
/// elements that are gone went with them, as their curves and patches do: no edit of its own.
pub fn relations_lost(before: &BlockMeshModel, after: &BlockMeshModel) -> Vec<Relation> {
    let is_there = |relation: &Relation| {
        let has_faces = !relation.kind.takes_faces()
            || faces_of(relation, after).count() == relation.points.len() / 4;
        has_faces && elements_of(relation).all(|part| !points_of_part(after, part).is_empty())
    };
    (before.settings().relations.iter())
        .filter(|relation| place_of(after, relation).is_none() && is_there(relation))
        .cloned()
        .collect()
}

/// What a step does to a relation that is there.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RelationChange {
    /// Gives it a value.
    Value,
    /// Turns its roles round.
    Swap,
    /// Holds it the other of its two ways.
    Flip,
    /// Makes it hold again.
    Solve,
}

/// A step about relations, locks or anchors.
#[derive(Clone, Debug, PartialEq)]
pub enum Relate {
    /// Add relations; two for a relation between faces.
    Add(Vec<Relation>),
    /// Change a relation.
    Change {
        /// What of it.
        change: RelationChange,
        /// The relation as it is to be.
        to: Relation,
    },
    /// Remove relations.
    Remove(Vec<Relation>),
    /// Lock elements, or unlock them (nothing locked).
    Lock {
        /// The elements, sorted.
        elements: Vec<Part>,
        /// What they keep.
        axes: LockAxes,
    },
    /// Anchor points, or release them.
    Anchor {
        /// The points, sorted.
        points: Vec<VertexId>,
        /// True to anchor them.
        is_anchored: bool,
    },
}

/// `part` as a lock names it.
pub fn locked_element(part: Part) -> LockedElement {
    match part {
        Part::Point(id) => LockedElement::Point(id),
        Part::Line(id) => LockedElement::Edge(id),
        Part::Face(id) => LockedElement::Face(id),
        Part::Block(id) => LockedElement::Block(id),
    }
}

/// `element` as a step names it.
pub fn part_of(element: LockedElement) -> Part {
    match element {
        LockedElement::Point(id) => Part::Point(id),
        LockedElement::Edge(id) => Part::Line(id),
        LockedElement::Face(id) => Part::Face(id),
        LockedElement::Block(id) => Part::Block(id),
    }
}

/// The elements of `relation`.
fn elements_of(relation: &Relation) -> impl Iterator<Item = Part> {
    (relation.edges.iter().copied().map(Part::Line))
        .chain(relation.points.iter().copied().map(Part::Point))
}

/// The faces of `model` a relation of areas names by their corners.
fn faces_of<'a>(
    relation: &'a Relation,
    model: &'a BlockMeshModel,
) -> impl Iterator<Item = Part> + 'a {
    relation.points.chunks(4).filter_map(|corners| {
        // A triangle repeats its first corner.
        let mut corners = corners.to_vec();
        if corners.first() == corners.last() {
            corners.pop();
        }
        model.find_face_by_loop(&corners).map(Part::Face)
    })
}

/// True for the relation Lock to plane makes: it keeps each of its points on its own.
fn is_on_plane(relation: &Relation) -> bool {
    relation.kind == RelationKind::OnPlane
}

/// Gives `relation` the value its expression has by the variables of `model`, `unit` metres
/// being one dictionary unit.
fn follow(relation: &mut Relation, model: &BlockMeshModel, unit: f64) -> Result<(), StepOutcome> {
    let Some(expression) = &relation.expression else {
        return Ok(());
    };
    let values = variable_values(&model.settings().variables)
        .map_err(|(_, problem)| StepOutcome::Refused(problem))?;
    let value =
        foam_dict::expressions::evaluate(expression, &values).map_err(StepOutcome::Refused)?;
    relation.value = relation_value(relation.kind, value.value(), unit);
    Ok(())
}

impl Relate {
    /// The relations it is about.
    pub fn relations(&self) -> &[Relation] {
        match self {
            Relate::Add(relations) | Relate::Remove(relations) => relations,
            Relate::Change { to, .. } => std::slice::from_ref(to),
            Relate::Lock { .. } | Relate::Anchor { .. } => &[],
        }
    }

    /// [`Self::relations`], to change.
    pub(super) fn relations_mut(&mut self) -> &mut [Relation] {
        match self {
            Relate::Add(relations) | Relate::Remove(relations) => relations,
            Relate::Change { to, .. } => std::slice::from_mut(to),
            Relate::Lock { .. } | Relate::Anchor { .. } => &mut [],
        }
    }

    /// Its name, as the undo history has it.
    pub fn title(&self) -> Message<StatusId> {
        Message::new(match self {
            Relate::Add(relations) => {
                if let Some(plane) = (relations.first())
                    .filter(|relation| is_on_plane(relation))
                    .and_then(|relation| relation.plane.as_ref())
                {
                    return Message::new(status::step::LOCK_TO_PLANE).with("plane", plane);
                }
                status::step::ADD_RELATION
            }
            Relate::Change { change, .. } => match change {
                RelationChange::Value => status::step::SET_RELATION_VALUE,
                RelationChange::Swap => status::step::SWAP_RELATION_ROLES,
                RelationChange::Flip => status::step::FLIP_RELATION,
                RelationChange::Solve => status::step::SOLVE_RELATION,
            },
            Relate::Remove(_) => status::step::REMOVE_RELATION,
            Relate::Lock { axes, .. } if axes.is_free() => status::step::UNLOCK,
            Relate::Lock { .. } => status::step::LOCK,
            Relate::Anchor {
                is_anchored: true, ..
            } => status::step::ANCHOR,
            Relate::Anchor { .. } => status::step::RELEASE_ANCHORS,
        })
    }

    /// What it does the same to, each on its own.
    pub fn targets(&self) -> Vec<Part> {
        match self {
            Relate::Add(relations) if relations.iter().all(is_on_plane) => {
                relations.iter().flat_map(elements_of).collect()
            }
            Relate::Lock { elements, .. } => elements.clone(),
            Relate::Anchor { points, .. } => points.iter().copied().map(Part::Point).collect(),
            _ => Vec::new(),
        }
    }

    /// What it cannot do without.
    pub fn parts(&self) -> Vec<Part> {
        match self {
            Relate::Add(relations) if relations.iter().all(is_on_plane) => Vec::new(),
            Relate::Change { to, .. } if is_on_plane(to) => Vec::new(),
            Relate::Add(_) | Relate::Change { .. } => {
                self.relations().iter().flat_map(elements_of).collect()
            }
            _ => Vec::new(),
        }
    }

    /// Everything it is about.
    pub fn elements(&self) -> Vec<Part> {
        let mut elements = self.targets();
        if elements.is_empty() {
            elements = self.relations().iter().flat_map(elements_of).collect();
        }
        elements
    }

    /// What is selected when its dialog opens: what it is about, the corners of a face as the
    /// face.
    pub fn elements_shown(&self, model: &BlockMeshModel) -> Vec<Part> {
        let faces: Vec<Part> = (self.relations().iter())
            .filter(|relation| relation.kind.takes_faces())
            .flat_map(|relation| faces_of(relation, model))
            .collect();
        if faces.is_empty() {
            self.elements()
        } else {
            faces
        }
    }

    /// The names it needs: the relation it changes or removes, and a reference plane.
    pub fn names_used(&self) -> Vec<StepName> {
        let planes = (self.relations().iter())
            .filter_map(|relation| relation.plane.clone())
            .map(StepName::Reference);
        let own = (self.relations().iter())
            .filter(|_| !matches!(self, Relate::Add(_)))
            .map(|relation| StepName::Relation(RelationKey::of(relation)));
        planes.chain(own).collect()
    }

    /// The names it gives: the relations it adds.
    pub fn names_made(&self) -> Vec<StepName> {
        match self {
            Relate::Add(relations) => (relations.iter())
                .map(|relation| StepName::Relation(RelationKey::of(relation)))
                .collect(),
            _ => Vec::new(),
        }
    }

    /// Calls the reference plane `old` `new`.
    pub(super) fn rename_plane(&mut self, old: &str, new: &str) {
        for relation in self.relations_mut() {
            if relation.plane.as_deref() == Some(old) {
                relation.plane = Some(new.to_string());
            }
        }
    }

    /// It with `one` in place of each part and `all` in place of its targets.
    pub(super) fn with_stand_ins(
        &self,
        one: &dyn Fn(Part) -> Part,
        all: &dyn Fn(&[Part]) -> Vec<Part>,
    ) -> Self {
        let mut relate = self.clone();
        let point = |id: &mut VertexId| {
            if let Part::Point(by) = one(Part::Point(*id)) {
                *id = by;
            }
        };
        match &mut relate {
            Relate::Lock { elements, .. } => *elements = all(elements),
            Relate::Anchor { points, .. } => points.iter_mut().for_each(point),
            _ => {
                for relation in relate.relations_mut() {
                    relation.points.iter_mut().for_each(point);
                    for edge in &mut relation.edges {
                        if let Part::Line(by) = one(Part::Line(*edge)) {
                            *edge = by;
                        }
                    }
                }
            }
        }
        relate
    }

    /// This and then `next` as one step: a value given to the relation this adds or gave a
    /// value, more elements locked or anchored the same way, or the same ones locked
    /// otherwise. `None` if they are not one.
    pub fn extended_by(&self, next: &Self) -> Option<Self> {
        let mut both = self.clone();
        match (&mut both, next) {
            (
                Relate::Add(_)
                | Relate::Change {
                    change: RelationChange::Value,
                    ..
                },
                Relate::Change {
                    change: RelationChange::Value,
                    to,
                },
            ) => {
                let key = RelationKey::of(to);
                let own = (both.relations_mut().iter_mut())
                    .find(|relation| RelationKey::of(relation) == key)?;
                own.value = to.value;
                own.expression.clone_from(&to.expression);
                // The value of a ratio is the other way round for the other roles.
                (own.elements() == to.elements()).then_some(both)
            }
            (
                Relate::Lock { elements, axes },
                Relate::Lock {
                    elements: more,
                    axes: then,
                },
            ) => {
                if axes != then {
                    return (elements == more).then(|| next.clone());
                }
                elements.extend(more);
                elements.sort();
                elements.dedup();
                Some(both)
            }
            (
                Relate::Anchor {
                    points,
                    is_anchored,
                },
                Relate::Anchor {
                    points: more,
                    is_anchored: then,
                },
            ) if is_anchored == then => {
                points.extend(more);
                points.sort();
                points.dedup();
                Some(both)
            }
            _ => None,
        }
    }

    /// Takes over the values the variables gave `done`, the same step on what stood in for
    /// its elements.
    pub(super) fn take_values(&mut self, done: &Self) {
        for (own, done) in self.relations_mut().iter_mut().zip(done.relations()) {
            own.value = done.value;
        }
    }

    /// Carries it out in `run`, `unit` metres being one dictionary unit.
    pub(super) fn carry_out(&mut self, run: &mut Run, unit: f64) -> Result<(), StepOutcome> {
        let refused = |id| StepOutcome::Refused(Message::new(id));
        match self {
            Relate::Add(relations) => {
                let mut new = Vec::new();
                for relation in relations {
                    follow(relation, run.model, unit)?;
                    let mut added = relation.clone();
                    if is_on_plane(relation) {
                        put_on_plane(&mut added, run)?;
                    }
                    if place_of(run.model, &added).is_some_and(|i| {
                        RelationKey::of(&run.model.settings().relations[i])
                            == RelationKey::of(&added)
                    }) {
                        continue;
                    }
                    if let Some(problem) = fit_problem(&added, run.model) {
                        return Err(StepOutcome::Refused(problem));
                    }
                    new.push(added);
                }
                if new.is_empty() {
                    return Err(refused(report::relations::RELATION_EXISTS));
                }
                let command =
                    command_to_change_relations(run.model, |relations, _| relations.extend(new));
                run.settle(vec![command])
            }
            Relate::Change { change, to } => {
                let place = place_of(run.model, to)
                    .ok_or_else(|| refused(report::steps::NO_SUCH_RELATION))?;
                let own = &run.model.settings().relations[place];
                let changed = match change {
                    RelationChange::Value => {
                        follow(to, run.model, unit)?;
                        let mut own = own.clone();
                        own.value = to.value;
                        own.expression.clone_from(&to.expression);
                        own
                    }
                    RelationChange::Swap if own.elements() == to.elements() => return Ok(()),
                    RelationChange::Swap => {
                        (own.swapped()).ok_or_else(|| refused(report::steps::NOTHING_TO_SWAP))?
                    }
                    RelationChange::Flip if own.is_flipped == to.is_flipped => return Ok(()),
                    RelationChange::Flip => {
                        let commands = commands_to_flip(run.model, place)
                            .ok_or_else(|| refused(report::steps::NOTHING_TO_FLIP))?;
                        return run.settle(commands);
                    }
                    RelationChange::Solve => {
                        // An area relation keeps the limits of its own.
                        let settled = commands_to_solve(run.model, &[place], AreaLimits::default())
                            .map_err(|refusal| StepOutcome::Refused(refusal.text()))?;
                        return run.take(settled);
                    }
                };
                let command = command_to_change_relations(run.model, |relations, _| {
                    relations[place] = changed;
                });
                run.settle(vec![command])
            }
            Relate::Remove(relations) => {
                let places: Vec<usize> = (relations.iter())
                    .filter_map(|relation| place_of(run.model, relation))
                    .collect();
                if places.is_empty() {
                    return Err(refused(report::steps::NO_SUCH_RELATION));
                }
                let command = command_to_change_relations(run.model, |relations, _| {
                    let mut place = 0..;
                    relations.retain(|_| !places.contains(&place.next().expect("no end")));
                });
                run.settle(vec![command])
            }
            Relate::Lock { elements, axes } => {
                let there: Vec<LockedElement> = (elements.iter())
                    .filter(|part| !points_of_part(run.model, **part).is_empty())
                    .map(|part| locked_element(*part))
                    .collect();
                let command = command_to_change_relations(run.model, |_, locks| {
                    for element in there {
                        let fitted = axes.fitted_to(element);
                        if fitted.is_free() {
                            locks.remove(&element);
                        } else {
                            locks.insert(element, fitted);
                        }
                    }
                });
                run.settle(vec![command])
            }
            Relate::Anchor {
                points,
                is_anchored,
            } => {
                let points = points.iter().copied().collect();
                run.run(commands_to_set_anchored(run.model, &points, *is_anchored))
            }
        }
    }
}

/// Puts the points of `relation` that are there onto its plane; the others leave it.
fn put_on_plane(relation: &mut Relation, run: &mut Run) -> Result<(), StepOutcome> {
    let name = relation.plane.clone().unwrap_or_default();
    let Some(plane) = reference_named(run.model, &name).filter(|own| own.is_plane()) else {
        return Err(StepOutcome::Refused(
            Message::new(report::steps::NO_REFERENCE_NAMED).with("name", &name),
        ));
    };
    let (origin, normal) = (plane.origin(), plane.direction());
    relation.points.retain(|id| run.model.vertex(*id).is_some());
    let points = relation.points.iter().copied().collect();
    let (commands, _) = commands_to_snap_to_plane(run.model, &points, origin, normal, None)
        .map_err(StepOutcome::Refused)?;
    run.settle(commands)
}

impl Run<'_> {
    /// Runs `commands` as the relations and locks settle them.
    pub(super) fn settle(&mut self, commands: Vec<ModelCommand>) -> Result<(), StepOutcome> {
        let settled = settle(self.model, commands, self.policy)
            .map_err(|refusal| StepOutcome::Refused(refusal.text()))?;
        self.take(settled)
    }

    /// Runs what the relations made of an edit, and keeps what there is to tell of it.
    pub(super) fn take(&mut self, settled: SettledEdit) -> Result<(), StepOutcome> {
        self.run(settled.commands)?;
        self.told.notes.extend(settled.notes);
        self.told.moved_corners.extend(settled.moved_corners);
        Ok(())
    }
}
