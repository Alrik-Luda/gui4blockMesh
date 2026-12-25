//! Patches, regions, references and geometry as steps of the step tree: what is written on
//! the mesh, or beside it, without changing its elements.
//!
//! Patches, references and geometry go by their names ([`StepName`]). A step that needs a
//! patch an earlier step no longer makes is refused and says so; a name changed in a step's
//! dialog is changed in the later steps too (`Mark::rename`).
//!
//! A reference plane or axis keeps the elements it was made from and the way
//! ([`ReferenceStep`]), so it follows them.

use ::geometry::GeometryEntry;
use mesh_model::{
    BlockId, BlockMeshModel, DefaultPatch, FaceId, ModelCommand, NonConformalCouple, PatchType,
    Reference,
};
use text_src::{Message, ReportId, StatusId, report, status};

use super::patches::{
    PatchTarget, commands_to_add_to_group, commands_to_assign, commands_to_delete_patch,
    commands_to_edit_patch, commands_to_set_couple, commands_to_unassign, couple_problem,
    patch_name_problem,
};
use super::references::{
    AxisMethod, PickKind, PlaneMethod, axis_from, command_to_add_reference, kind_of_part,
    kind_of_reference, picks_of, plane_from,
};
use super::regions::commands_to_set_region;
use super::step_relations::RelationKey;
use super::steps::{Part, Run, StepOutcome, StepValue};

/// Something steps know by its name.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum StepName {
    /// A patch.
    Patch(String),
    /// A reference plane or axis.
    Reference(String),
    /// A geometry to project onto.
    Geometry(String),
    /// A relation, by its kind and elements.
    Relation(RelationKey),
    /// A non-conformal couple.
    Couple(String),
}

/// The way a reference is made; the distance or angle of a plane is kept beside it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ReferenceWay {
    /// A plane.
    Plane(PlaneMethod),
    /// An axis.
    Axis(AxisMethod),
}

/// A reference plane or axis made from elements.
#[derive(Clone, Debug, PartialEq)]
pub struct ReferenceStep {
    /// Its name.
    pub name: String,
    /// The way.
    pub way: ReferenceWay,
    /// The distance of an offset plane (metres), or the angle of a tilted one (degrees).
    pub value: StepValue,
    /// Turned round.
    pub is_flipped: bool,
    /// The elements it is made from, in the order they were picked.
    pub parts: Vec<Part>,
    /// The references it is made from.
    pub references: Vec<String>,
}

/// A step that marks something.
#[derive(Clone, Debug, PartialEq)]
pub enum Mark {
    /// Assign faces, or (without a target) Unassign faces.
    Faces {
        /// The faces; those between two blocks are left out.
        faces: Vec<FaceId>,
        /// The patch they go to.
        to: Option<PatchTarget>,
    },
    /// Assign group.
    Group {
        /// The patches.
        patches: Vec<String>,
        /// The group they go into.
        group: String,
    },
    /// Edit patch, or (without a patch) Edit default patch.
    EditPatch {
        /// The patch.
        patch: Option<String>,
        /// Its new name.
        name: String,
        /// Its new type.
        patch_type: PatchType,
        /// Its new groups.
        groups: Vec<String>,
        /// True if the partner it names is coupled back.
        couples_partner: bool,
    },
    /// Delete patch.
    DeletePatch(String),
    /// Assign blocks to a region, or (without one) take them out.
    Region {
        /// The blocks.
        blocks: Vec<BlockId>,
        /// The region.
        region: Option<String>,
    },
    /// Add a reference plane or axis.
    Reference(ReferenceStep),
    /// Add geometry; its file is in the case already.
    Geometry(GeometryEntry),
    /// Add or edit a non-conformal couple.
    Couple {
        /// The couple as it was called; `None` for a new one.
        couple: Option<String>,
        /// What it is to be.
        to: NonConformalCouple,
    },
    /// Remove a non-conformal couple.
    RemoveCouple(String),
}

impl ReferenceWay {
    /// How many points, lines, planes and arcs it takes at most.
    fn takes(&self) -> [usize; 4] {
        match self {
            ReferenceWay::Plane(method) => match method {
                PlaneMethod::Offset(_) => [0, 0, 1, 0],
                PlaneMethod::ParallelThroughPoint => [1, 0, 1, 0],
                PlaneMethod::AtAngle(_) => [0, 1, 1, 0],
                PlaneMethod::ThreePoints => [3, 0, 0, 0],
                PlaneMethod::LineAndPoint | PlaneMethod::NormalToLine => [1, 1, 0, 0],
                PlaneMethod::MidPlane => [0, 0, 2, 0],
                PlaneMethod::World(_) => [1, 0, 0, 0],
            },
            ReferenceWay::Axis(method) => match method {
                AxisMethod::AlongLine => [0, 1, 0, 0],
                AxisMethod::TwoPoints => [2, 0, 0, 0],
                AxisMethod::TwoPlanes => [0, 0, 2, 0],
                AxisMethod::NormalThroughPoint => [1, 0, 1, 0],
                AxisMethod::ArcAxis => [0, 0, 0, 1],
                AxisMethod::World(_) => [1, 0, 0, 0],
            },
        }
    }

    /// True if it has a distance or an angle.
    pub fn has_value(&self) -> bool {
        matches!(
            self,
            ReferenceWay::Plane(PlaneMethod::Offset(_) | PlaneMethod::AtAngle(_))
        )
    }
}

impl ReferenceStep {
    /// It with only those of its elements that its way uses.
    pub fn trimmed(mut self, model: &BlockMeshModel) -> Self {
        let mut left = self.way.takes();
        let mut takes = |kind: Option<PickKind>| {
            let Some(left) = kind.map(|kind| &mut left[kind as usize]) else {
                return false;
            };
            let is_taken = *left > 0;
            *left = left.saturating_sub(1);
            is_taken
        };
        self.parts.retain(|part| takes(kind_of_part(model, *part)));
        (self.references).retain(|name| takes(kind_of_reference(model, name)));
        self
    }

    /// The plane or axis it gives on `model`, `unit` metres being one dictionary unit.
    ///
    /// # Errors
    /// Why there is none.
    pub fn work_out(
        &mut self,
        model: &BlockMeshModel,
        unit: f64,
    ) -> Result<Reference, StepOutcome> {
        for name in &self.references {
            if kind_of_reference(model, name).is_none() {
                return Err(StepOutcome::Refused(
                    Message::new(report::steps::NO_REFERENCE_NAMED).with("name", name),
                ));
            }
        }
        let picks = picks_of(model, &self.parts, &self.references);
        let settings = model.settings();
        let found = match self.way {
            ReferenceWay::Plane(method) => {
                let method = match method {
                    PlaneMethod::Offset(_) => {
                        PlaneMethod::Offset(self.value.follow(settings, unit)?)
                    }
                    PlaneMethod::AtAngle(_) => {
                        PlaneMethod::AtAngle(self.value.follow(settings, 1.0)?.to_radians())
                    }
                    method => method,
                };
                plane_from(method, &picks, self.is_flipped)
                    .and_then(|(at, normal)| Reference::plane(self.name.clone(), at, normal))
            }
            ReferenceWay::Axis(method) => axis_from(method, &picks, self.is_flipped)
                .and_then(|(at, along)| Reference::axis(self.name.clone(), at, along)),
        };
        found.ok_or_else(|| {
            StepOutcome::Refused(Message::new(report::steps::NO_REFERENCE_FROM_THESE))
        })
    }
}

impl Mark {
    /// Its name, as the undo history has it.
    pub fn title(&self) -> Message<StatusId> {
        match self {
            Mark::Faces { to: None, .. } => Message::new(status::step::UNASSIGN_FACES),
            Mark::Faces {
                to: Some(PatchTarget::Existing(name) | PatchTarget::New { name, .. }),
                ..
            } => Message::new(status::step::ASSIGN_FACES).with("patch", name),
            Mark::Group { group, .. } => {
                Message::new(status::step::ASSIGN_GROUP).with("group", group)
            }
            Mark::EditPatch { patch: None, .. } => Message::new(status::step::EDIT_DEFAULT_PATCH),
            Mark::EditPatch { name, .. } => {
                Message::new(status::step::EDIT_PATCH).with("name", name)
            }
            Mark::DeletePatch(name) => Message::new(status::step::DELETE_PATCH).with("name", name),
            Mark::Region {
                region: Some(region),
                ..
            } => Message::new(status::step::ASSIGN_BLOCKS).with("region", region),
            Mark::Region { region: None, .. } => Message::new(status::step::UNASSIGN_BLOCKS),
            Mark::Reference(reference) => {
                Message::new(status::step::ADD_REFERENCE).with("name", &reference.name)
            }
            Mark::Geometry(_) => Message::new(status::step::ADD_GEOMETRY),
            Mark::Couple { couple, to } => Message::new(match couple {
                None => status::step::ADD_COUPLE,
                Some(_) => status::step::EDIT_COUPLE,
            })
            .with("name", &to.name),
            Mark::RemoveCouple(name) => {
                Message::new(status::step::REMOVE_COUPLE).with("name", name)
            }
        }
    }

    /// What it does the same to, each on its own.
    pub fn targets(&self) -> Vec<Part> {
        match self {
            Mark::Faces { faces, .. } => faces.iter().copied().map(Part::Face).collect(),
            Mark::Region { blocks, .. } => blocks.iter().copied().map(Part::Block).collect(),
            _ => Vec::new(),
        }
    }

    /// What it cannot do without.
    pub fn parts(&self) -> Vec<Part> {
        match self {
            Mark::Reference(reference) => reference.parts.clone(),
            _ => Vec::new(),
        }
    }

    /// The names it needs.
    pub fn names_used(&self) -> Vec<StepName> {
        let patch = |name: &String| StepName::Patch(name.clone());
        let partner = |patch_type: &PatchType| {
            let own = patch_type.neighbour_region().is_none();
            (patch_type.neighbour_patch().filter(|_| own))
                .map(|name| StepName::Patch(name.to_string()))
        };
        match self {
            Mark::Faces { to: None, .. }
            | Mark::Region { .. }
            | Mark::Geometry(_)
            | Mark::EditPatch { patch: None, .. } => Vec::new(),
            Mark::Faces {
                to: Some(PatchTarget::Existing(name)),
                ..
            } => vec![patch(name)],
            Mark::Faces {
                to: Some(PatchTarget::New { patch_type, .. }),
                ..
            } => partner(patch_type).into_iter().collect(),
            Mark::Group { patches, .. } => patches.iter().map(patch).collect(),
            Mark::EditPatch {
                patch: Some(name),
                patch_type,
                ..
            } => (std::iter::once(patch(name)).chain(partner(patch_type))).collect(),
            Mark::DeletePatch(name) => vec![patch(name)],
            Mark::Couple { couple, to } => (couple.iter().cloned().map(StepName::Couple))
                .chain([patch(&to.owner_patch), patch(&to.neighbour_patch)])
                .collect(),
            Mark::RemoveCouple(name) => vec![StepName::Couple(name.clone())],
            Mark::Reference(reference) => (reference.references.iter())
                .map(|name| StepName::Reference(name.clone()))
                .collect(),
        }
    }

    /// The names it gives.
    pub fn names_made(&self) -> Vec<StepName> {
        match self {
            Mark::Faces {
                to: Some(PatchTarget::New { name, .. }),
                ..
            }
            | Mark::EditPatch {
                patch: Some(_),
                name,
                ..
            } => vec![StepName::Patch(name.clone())],
            Mark::Reference(reference) => vec![StepName::Reference(reference.name.clone())],
            Mark::Geometry(entry) => vec![StepName::Geometry(entry.name.clone())],
            Mark::Couple { to, .. } => vec![StepName::Couple(to.name.clone())],
            _ => Vec::new(),
        }
    }

    /// Calls what it uses by a new name. True if the old name means nothing any more after
    /// this step: it renames or deletes what had it.
    pub(super) fn rename(&mut self, old: &StepName, new: &StepName) -> bool {
        let is_partner = |patch_type: &PatchType, old: &str| {
            patch_type.neighbour_region().is_none() && patch_type.neighbour_patch() == Some(old)
        };
        match (self, old, new) {
            (
                Mark::Faces {
                    to: Some(PatchTarget::Existing(name)),
                    ..
                },
                StepName::Patch(old),
                StepName::Patch(new),
            ) if name == old => name.clone_from(new),
            (
                Mark::Faces {
                    to: Some(PatchTarget::New { patch_type, .. }),
                    ..
                },
                StepName::Patch(old),
                StepName::Patch(new),
            ) if is_partner(patch_type, old) => *patch_type = patch_type.with_neighbour_patch(new),
            (Mark::Group { patches, .. }, StepName::Patch(old), StepName::Patch(new)) => {
                for name in patches.iter_mut().filter(|name| *name == old) {
                    name.clone_from(new);
                }
            }
            (
                Mark::EditPatch {
                    patch,
                    name,
                    patch_type,
                    ..
                },
                StepName::Patch(old),
                StepName::Patch(new),
            ) => {
                if is_partner(patch_type, old) {
                    *patch_type = patch_type.with_neighbour_patch(new);
                }
                if patch.as_ref() == Some(old) {
                    *patch = Some(new.clone());
                    if name != old {
                        return true;
                    }
                    name.clone_from(new);
                }
            }
            (Mark::DeletePatch(name), StepName::Patch(old), StepName::Patch(new))
                if name == old =>
            {
                name.clone_from(new);
                return true;
            }
            (Mark::Couple { to, .. }, StepName::Patch(old), StepName::Patch(new)) => {
                for name in [&mut to.owner_patch, &mut to.neighbour_patch] {
                    if name == old {
                        name.clone_from(new);
                    }
                }
            }
            (Mark::Couple { couple, to }, StepName::Couple(old), StepName::Couple(new))
                if couple.as_ref() == Some(old) =>
            {
                *couple = Some(new.clone());
                if to.name != *old {
                    return true;
                }
                to.name.clone_from(new);
            }
            (Mark::RemoveCouple(name), StepName::Couple(old), StepName::Couple(new))
                if name == old =>
            {
                name.clone_from(new);
                return true;
            }
            (Mark::Reference(own), StepName::Reference(old), StepName::Reference(new)) => {
                for name in own.references.iter_mut().filter(|name| *name == old) {
                    name.clone_from(new);
                }
            }
            _ => {}
        }
        false
    }

    /// It with `one` in place of each part and `all` in place of its targets.
    pub(super) fn with_stand_ins(
        &self,
        one: &dyn Fn(Part) -> Part,
        all: &dyn Fn(&[Part]) -> Vec<Part>,
    ) -> Self {
        let mut mark = self.clone();
        let by_now = all(&self.targets());
        match &mut mark {
            Mark::Faces { faces, .. } => {
                *faces = (by_now.into_iter())
                    .filter_map(|part| match part {
                        Part::Face(id) => Some(id),
                        _ => None,
                    })
                    .collect();
            }
            Mark::Region { blocks, .. } => {
                *blocks = (by_now.into_iter())
                    .filter_map(|part| match part {
                        Part::Block(id) => Some(id),
                        _ => None,
                    })
                    .collect();
            }
            Mark::Reference(reference) => {
                for part in &mut reference.parts {
                    *part = one(*part);
                }
            }
            _ => {}
        }
        mark
    }

    /// Its values, in a fixed order.
    pub(super) fn values_mut(&mut self) -> Vec<&mut StepValue> {
        match self {
            Mark::Reference(reference) => vec![&mut reference.value],
            _ => Vec::new(),
        }
    }

    /// This and then `next`, the step right after it, as one: more faces for the same patch,
    /// more blocks for the same region, the same patch edited again. `None` if they are not.
    pub fn extended_by(&self, next: &Self) -> Option<Self> {
        let mut both = self.clone();
        match (&mut both, next) {
            (
                Mark::Faces { faces, to },
                Mark::Faces {
                    faces: more,
                    to: then,
                },
            ) => {
                let is_same = match (&*to, then) {
                    (None, None) => true,
                    (
                        Some(PatchTarget::Existing(name) | PatchTarget::New { name, .. }),
                        Some(PatchTarget::Existing(then)),
                    ) => name == then,
                    _ => false,
                };
                faces.extend(more);
                faces.sort();
                faces.dedup();
                is_same.then_some(both)
            }
            (
                Mark::Region { blocks, region },
                Mark::Region {
                    blocks: more,
                    region: then,
                },
            ) => {
                blocks.extend(more);
                blocks.sort();
                blocks.dedup();
                (region == then).then_some(both)
            }
            (
                Mark::EditPatch { patch, name, .. },
                Mark::EditPatch {
                    patch: then,
                    name: new_name,
                    patch_type,
                    groups,
                    couples_partner,
                },
            ) if match then {
                Some(then) => patch.is_some() && then == name,
                None => patch.is_none(),
            } =>
            {
                Some(Mark::EditPatch {
                    patch: patch.clone(),
                    name: new_name.clone(),
                    patch_type: patch_type.clone(),
                    groups: groups.clone(),
                    couples_partner: *couples_partner,
                })
            }
            (
                Mark::Couple { to, .. },
                Mark::Couple {
                    couple: Some(then),
                    to: next,
                },
            ) if to.name == *then => {
                to.clone_from(next);
                Some(both)
            }
            _ => None,
        }
    }

    /// Carries it out in `run`, `unit` metres being one dictionary unit; how many of its
    /// targets were not fit for it.
    pub(super) fn carry_out(&mut self, run: &mut Run, unit: f64) -> Result<usize, StepOutcome> {
        let refused = StepOutcome::Refused;
        let model = &*run.model;
        let no_patch =
            |name: &str| refused(Message::new(report::patches::NO_PATCH_NAMED).with("name", name));
        let mut n_left_out = 0;
        let commands: Vec<ModelCommand> = match self {
            Mark::Faces { faces, to } => {
                let found: Vec<(FaceId, bool)> = (faces.iter())
                    .filter(|id| model.face(**id).is_some())
                    .map(|id| (*id, model.find_blocks_using_face(*id).len() >= 2))
                    .collect();
                match to {
                    None => commands_to_unassign(model, &found).commands,
                    Some(target) => {
                        let change = commands_to_assign(model, &found, target).map_err(refused)?;
                        n_left_out = change.n_internal;
                        if n_left_out > 0 && n_left_out == found.len() {
                            return Err(refused(Message::new(report::steps::FACES_ARE_INTERNAL)));
                        }
                        change.commands
                    }
                }
            }
            Mark::Group { patches, group } => {
                if patches.iter().all(|name| model.patch(name).is_none()) {
                    return Err(no_patch(patches.first().map_or("", String::as_str)));
                }
                commands_to_add_to_group(model, patches, group)
            }
            Mark::EditPatch {
                patch: Some(patch),
                name,
                patch_type,
                groups,
                couples_partner,
            } => {
                let (patch_type, groups) = (patch_type.clone(), groups.clone());
                commands_to_edit_patch(model, patch, name, patch_type, groups, *couples_partner)
                    .map_err(refused)?
                    .commands
            }
            Mark::EditPatch {
                patch: None,
                name,
                patch_type,
                ..
            } => {
                if let Some(problem) = patch_name_problem(model, name, None) {
                    return Err(refused(problem));
                }
                let mut settings = model.settings().clone();
                settings.default_patch = Some(DefaultPatch {
                    name: name.clone(),
                    patch_type: patch_type.clone(),
                });
                vec![ModelCommand::set_settings(settings)]
            }
            Mark::DeletePatch(name) => {
                if model.patch(name).is_none() {
                    return Err(no_patch(name));
                }
                commands_to_delete_patch(model, name)
            }
            Mark::Region { blocks, region } => {
                commands_to_set_region(model, blocks, region.as_deref())
                    .map_err(refused)?
                    .commands
            }
            Mark::Reference(reference) => {
                let made = reference.work_out(model, unit)?;
                if kind_of_reference(model, &made.name).is_some() {
                    return Err(refused(taken(&made.name)));
                }
                vec![command_to_add_reference(model, made)]
            }
            Mark::Couple { couple, to } => {
                let index = match couple {
                    None => None,
                    Some(name) => Some(couple_named(model, name)?),
                };
                if let Some(problem) = couple_problem(model, to, index) {
                    return Err(refused(problem));
                }
                commands_to_set_couple(model, index, Some(to.clone()))
            }
            Mark::RemoveCouple(name) => {
                commands_to_set_couple(model, Some(couple_named(model, name)?), None)
            }
            Mark::Geometry(entry) => {
                let mut settings = model.settings().clone();
                if settings.geometry.iter().any(|own| own.name == entry.name) {
                    return Err(refused(taken(&entry.name)));
                }
                settings.geometry.push(entry.clone());
                vec![ModelCommand::set_settings(settings)]
            }
        };
        run.settle(commands)?;
        Ok(n_left_out)
    }
}

/// The place of the couple `name`.
fn couple_named(model: &BlockMeshModel, name: &str) -> Result<usize, StepOutcome> {
    let couples = &model.settings().non_conformal.couples;
    (couples.iter())
        .position(|couple| couple.name == name)
        .ok_or_else(|| {
            StepOutcome::Refused(Message::new(report::steps::NO_COUPLE_NAMED).with("name", name))
        })
}

fn taken(name: &str) -> Message<ReportId> {
    Message::new(report::steps::NAME_TAKEN).with("name", name)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn faces_for_one_patch_go_into_one_step_and_names_follow() {
        let faces = |ids: &[u64], to: Option<PatchTarget>| Mark::Faces {
            faces: ids.iter().copied().map(FaceId).collect(),
            to,
        };
        let new = |name: &str| {
            Some(PatchTarget::New {
                name: name.to_string(),
                patch_type: PatchType::Wall,
                groups: Vec::new(),
            })
        };
        let existing = |name: &str| Some(PatchTarget::Existing(name.to_string()));
        let first = faces(&[4, 1], new("walls"));
        assert_eq!(
            first.extended_by(&faces(&[2, 1], existing("walls"))),
            Some(faces(&[1, 2, 4], new("walls")))
        );
        assert_eq!(first.extended_by(&faces(&[2], existing("inlet"))), None);
        assert_eq!(first.extended_by(&faces(&[2], None)), None);

        let patch = |name: &str| StepName::Patch(name.to_string());
        let mut later = faces(&[2], existing("walls"));
        assert!(!later.rename(&patch("walls"), &patch("sides")));
        assert_eq!(later, faces(&[2], existing("sides")));
        let edit = |old: &str, new: &str| Mark::EditPatch {
            patch: Some(old.to_string()),
            name: new.to_string(),
            patch_type: PatchType::Patch,
            groups: Vec::new(),
            couples_partner: false,
        };
        let mut kept = edit("walls", "walls");
        assert!(!kept.rename(&patch("walls"), &patch("sides")));
        assert_eq!(kept, edit("sides", "sides"));
        let mut renamed = edit("walls", "outer");
        assert!(renamed.rename(&patch("walls"), &patch("sides")), "no more");
        assert_eq!(renamed, edit("sides", "outer"));
        assert_eq!(
            edit("a", "b").extended_by(&edit("b", "c")),
            Some(edit("a", "c"))
        );
    }
}
