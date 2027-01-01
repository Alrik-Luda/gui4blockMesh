//! The commands of the patch tool and the patch editor: assigning faces to
//! a patch (moving them out of the one they were in), unassigning them, creating, editing,
//! renaming and deleting patches.
//!
//! Faces come as selection keys (their sorted distinct points) and are looked up in the
//! model. Internal faces (between two blocks) are never assigned: blockMesh would reject
//! them. A face belongs to at most one patch; a face in none goes to the default patch.

use std::collections::{BTreeMap, BTreeSet};

use mesh_model::{
    BlockMeshModel, CoupleTransform, FaceId, MappedCoupling, ModelCommand, NonConformalCouple,
    Patch, PatchType, Settings, VertexId,
};

use crate::selection::element_key;
use dialects::openfoam14::is_valid_word;
use text_src::{HelpId, Message, ReportId, help, labels, report};

/// The name blockMesh gives the faces in no patch when the dictionary has no `defaultPatch`.
pub const BLOCKMESH_DEFAULT_PATCH: &str = "defaultFaces";

/// Where faces go.
#[derive(Clone, Debug, PartialEq)]
pub enum PatchTarget {
    /// A patch that exists, by name.
    Existing(String),
    /// A new patch with this name, type and groups (its faces are the assigned ones).
    New {
        /// Its name.
        name: String,
        /// Its type.
        patch_type: PatchType,
        /// Its groups.
        groups: Vec<String>,
    },
}

/// What an assignment or unassignment will do, for its note.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PatchChange {
    /// The commands, as one undoable step.
    pub commands: Vec<ModelCommand>,
    /// Faces now in the target patch (or out of every patch).
    pub n_changed: usize,
    /// Faces taken out of another patch, by that patch's name.
    pub moved_from: BTreeMap<String, usize>,
    /// Internal faces left out.
    pub n_internal: usize,
    /// Faces that were already where they were sent.
    pub n_unchanged: usize,
}

/// The model faces of `keys` (selection keys), each with whether it is internal (used by two
/// blocks). Keys with no face in the model are skipped.
pub fn faces_of_keys(model: &BlockMeshModel, keys: &[Vec<VertexId>]) -> Vec<(FaceId, bool)> {
    let found: BTreeSet<FaceId> = (keys.iter().map(|key| element_key(key)))
        .flat_map(|key| {
            let at_one = key.first().map(|point| model.faces_at(*point));
            let is_it = move |id: &FaceId| {
                (model.face(*id)).is_some_and(|face| element_key(&face.vertices) == key)
            };
            at_one.unwrap_or_default().into_iter().filter(is_it)
        })
        .collect();
    (found.into_iter())
        .map(|id| (id, model.find_blocks_using_face(id).len() >= 2))
        .collect()
}

/// The patch a face is in, if any.
fn patch_of(model: &BlockMeshModel, face: FaceId) -> Option<&Patch> {
    model.iter_patches().find(|p| p.faces.contains(&face))
}

/// The name of the patch the faces in no patch go to: the dictionary's `defaultPatch`, or
/// blockMesh's own `defaultFaces`.
pub fn default_patch_name(model: &BlockMeshModel) -> String {
    model
        .settings()
        .default_patch
        .as_ref()
        .map_or_else(|| BLOCKMESH_DEFAULT_PATCH.to_string(), |p| p.name.clone())
}

/// Why `name` cannot name a new or renamed patch, if it cannot: empty, not one word, or
/// taken by another patch (`except` is the patch being renamed).
pub fn patch_name_problem(
    model: &BlockMeshModel,
    name: &str,
    except: Option<&str>,
) -> Option<Message<ReportId>> {
    if name.is_empty() {
        return Some(Message::new(report::patches::NAME_MISSING));
    }
    if !is_valid_word(name) {
        return Some(
            Message::new(report::edit::NOT_A_SINGLE_WORD)
                .with("name", name)
                .with_text("rules", Message::new(report::edit::WORD_RULES)),
        );
    }
    if Some(name) != except && model.patch(name).is_some() {
        return Some(Message::new(report::patches::NAME_TAKEN).with("name", name));
    }
    None
}

/// The commands that put `faces` into `target`: each face leaves the patch it was in, and
/// internal faces are left out. A new patch is added at the end of the patch order, so the
/// colours of the others stay. Errors for a bad new name or a missing patch.
pub fn commands_to_assign(
    model: &BlockMeshModel,
    faces: &[(FaceId, bool)],
    target: &PatchTarget,
) -> Result<PatchChange, Message<ReportId>> {
    let target_name = match target {
        PatchTarget::Existing(name) => {
            if model.patch(name).is_none() {
                return Err(Message::new(report::patches::NO_PATCH_NAMED).with("name", name));
            }
            name.clone()
        }
        PatchTarget::New { name, .. } => {
            if let Some(problem) = patch_name_problem(model, name, None) {
                return Err(problem);
            }
            name.clone()
        }
    };
    let mut change = PatchChange::default();
    let mut taken_out: BTreeMap<String, BTreeSet<FaceId>> = BTreeMap::new();
    let mut joining: Vec<FaceId> = Vec::new();
    for (face, is_internal) in faces {
        if *is_internal {
            change.n_internal += 1;
            continue;
        }
        match patch_of(model, *face) {
            Some(patch) if patch.name == target_name => change.n_unchanged += 1,
            Some(patch) => {
                taken_out
                    .entry(patch.name.clone())
                    .or_default()
                    .insert(*face);
                joining.push(*face);
            }
            None => joining.push(*face),
        }
    }
    for (name, faces) in &taken_out {
        let mut patch = model.patch(name).expect("found above").clone();
        patch.faces.retain(|f| !faces.contains(f));
        change.commands.push(ModelCommand::set_patch(patch));
        change.moved_from.insert(name.clone(), faces.len());
    }
    change.n_changed = joining.len();
    match target {
        PatchTarget::Existing(name) => {
            if !joining.is_empty() {
                let mut patch = model.patch(name).expect("checked above").clone();
                patch.faces.extend(joining);
                change.commands.push(ModelCommand::set_patch(patch));
            }
        }
        PatchTarget::New {
            name,
            patch_type,
            groups,
        } => {
            change.commands.push(ModelCommand::add_patch(Patch {
                name: name.clone(),
                patch_type: patch_type.clone(),
                faces: joining,
                groups: groups.clone(),
            }));
            change.commands.push(command_to_list(model, [name.clone()]));
        }
    }
    Ok(change)
}

/// The command that puts the patches `new`, just added to `model`, after all others, in this
/// order. Without it they would be sorted in by name until the file is read again.
pub(super) fn command_to_list(
    model: &BlockMeshModel,
    new: impl IntoIterator<Item = String>,
) -> ModelCommand {
    let new: Vec<String> = new.into_iter().collect();
    let mut settings = model.settings().clone();
    ensure_in_order(model, &mut settings);
    settings.patch_order.retain(|name| !new.contains(name));
    settings.patch_order.extend(new);
    ModelCommand::set_settings(settings)
}

/// Writes the current order of all patches into `settings`, so a patch added at the end
/// stays there instead of being sorted in by name.
fn ensure_in_order(model: &BlockMeshModel, settings: &mut Settings) {
    let mut names: Vec<String> = model.iter_patches().map(|p| p.name.clone()).collect();
    let order = &settings.patch_order;
    names.sort_by_key(|name| {
        (
            order.iter().position(|o| o == name).unwrap_or(usize::MAX),
            name.clone(),
        )
    });
    settings.patch_order = names;
}

/// The commands that take `faces` out of their patches, so they go to the default patch.
/// Faces in no patch are counted as unchanged; internal faces are in no patch anyway.
pub fn commands_to_unassign(model: &BlockMeshModel, faces: &[(FaceId, bool)]) -> PatchChange {
    let mut change = PatchChange::default();
    let mut taken_out: BTreeMap<String, BTreeSet<FaceId>> = BTreeMap::new();
    for (face, _) in faces {
        match patch_of(model, *face) {
            Some(patch) => {
                taken_out
                    .entry(patch.name.clone())
                    .or_default()
                    .insert(*face);
            }
            None => change.n_unchanged += 1,
        }
    }
    for (name, faces) in &taken_out {
        let mut patch = model.patch(name).expect("found above").clone();
        patch.faces.retain(|f| !faces.contains(f));
        change.commands.push(ModelCommand::set_patch(patch));
        change.moved_from.insert(name.clone(), faces.len());
        change.n_changed += faces.len();
    }
    change
}

/// What editing a patch does: the commands (one undo step) and notes on what changed
/// besides the patch itself.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PatchEdit {
    /// The commands.
    pub commands: Vec<ModelCommand>,
    /// Notes for the user: partners coupled or uncoupled, entries dropped.
    pub notes: Vec<Message<ReportId>>,
}

/// The commands that give patch `old_name` the name, type and groups given (its faces stay).
///
/// A new name is carried into the patch order, the entries kept for the patch, the
/// degenerate faces, `mergePatchPairs`, the non-conformal couples and every patch of this
/// mesh that names it as its neighbour. With `does_couple_partner` the partner the new type names gets
/// the matching type ([`PatchType::partner_type`]: the same type naming this patch, with the
/// inverse transform), and a former partner that named this patch is uncoupled: it becomes
/// `patch` while this one stays coupled, else this patch's new type. A patch whose type word
/// changes loses the entries kept as written for it (they belonged to the old type).
///
/// # Errors
/// A missing patch, an unusable name, or a partner that does not exist.
pub fn commands_to_edit_patch(
    model: &BlockMeshModel,
    old_name: &str,
    new_name: &str,
    patch_type: PatchType,
    groups: Vec<String>,
    does_couple_partner: bool,
) -> Result<PatchEdit, Message<ReportId>> {
    let Some(old) = model.patch(old_name) else {
        return Err(Message::new(report::patches::NO_PATCH_NAMED).with("name", old_name));
    };
    if let Some(problem) = patch_name_problem(model, new_name, Some(old_name)) {
        return Err(problem);
    }
    let edited = Patch {
        name: new_name.to_string(),
        patch_type,
        faces: old.faces.clone(),
        groups,
    };
    let mut others = OtherPatches::naming(model, old_name, new_name);
    if does_couple_partner {
        others.uncouple_former_partner(old, &edited);
        others.couple_partner(&edited)?;
    }

    let mut settings = model.settings().clone();
    // Entries kept as written belong to the type they were read with.
    let mut notes = others.notes;
    let n_notes = notes.len();
    notes.extend(drop_stale_entries(&mut settings, old, &edited.patch_type));
    for other in others.changed.values() {
        if let Some(before) = model.patch(&other.name) {
            notes.extend(drop_stale_entries(&mut settings, before, &other.patch_type));
        }
    }
    let mut is_settings_changed = notes.len() > n_notes;
    let mut commands = Vec::new();
    if new_name == old_name {
        commands.push(ModelCommand::set_patch(edited));
    } else {
        commands.push(ModelCommand::RemovePatch {
            name: old_name.to_string(),
        });
        commands.push(ModelCommand::add_patch(edited));
        ensure_in_order(model, &mut settings);
        rename_in_settings(&mut settings, old_name, new_name);
        is_settings_changed = true;
    }
    commands.extend(others.changed.into_values().map(ModelCommand::set_patch));
    if is_settings_changed {
        commands.push(ModelCommand::set_settings(settings));
    }
    Ok(PatchEdit { commands, notes })
}

/// The patches that change because another one is edited.
struct OtherPatches<'a> {
    model: &'a BlockMeshModel,
    /// By name, each in its final state.
    changed: BTreeMap<String, Patch>,
    notes: Vec<Message<ReportId>>,
}

/// The patch of this mesh a type names as its neighbour.
fn partner_of(patch_type: &PatchType) -> Option<&str> {
    (patch_type.neighbour_patch()).filter(|_| patch_type.neighbour_region().is_none())
}

impl<'a> OtherPatches<'a> {
    /// The patches that name `old_name` as their neighbour, naming `new_name` instead.
    fn naming(model: &'a BlockMeshModel, old_name: &str, new_name: &str) -> Self {
        let is_affected = |patch: &&Patch| {
            new_name != old_name
                && patch.name != old_name
                && partner_of(&patch.patch_type) == Some(old_name)
        };
        let renamed = |patch: &Patch| {
            let mut renamed = patch.clone();
            renamed.patch_type = patch.patch_type.with_neighbour_patch(new_name);
            (patch.name.clone(), renamed)
        };
        Self {
            model,
            changed: (model.iter_patches().filter(is_affected))
                .map(renamed)
                .collect(),
            notes: Vec::new(),
        }
    }

    /// A patch as it stands with the changes so far.
    fn current(&self, name: &str) -> Option<Patch> {
        (self.changed.get(name).or_else(|| self.model.patch(name))).cloned()
    }

    /// Uncouples the partner `old` had if `edited` names another one: it becomes `patch`, or
    /// what the edited patch becomes if that is no longer coupled.
    fn uncouple_former_partner(&mut self, old: &Patch, edited: &Patch) {
        let former = partner_of(&old.patch_type).filter(|former| {
            *former != old.name && Some(*former) != partner_of(&edited.patch_type)
        });
        let Some(mut partner) = former.and_then(|former| self.current(former)) else {
            return;
        };
        let named = partner.patch_type.neighbour_patch();
        if !named.is_some_and(|n| n == old.name || n == edited.name) {
            return;
        }
        partner.patch_type = if edited.patch_type.is_coupled() {
            PatchType::Patch
        } else {
            edited.patch_type.clone()
        };
        self.notes.push(
            Message::new(report::patches::UNCOUPLED)
                .with("patch", &partner.name)
                .with("partner", &edited.name)
                .with("patch_type", partner.patch_type.type_word()),
        );
        self.changed.insert(partner.name.clone(), partner);
    }

    /// Gives the partner `edited` names the matching type.
    ///
    /// # Errors
    /// A partner that does not exist.
    fn couple_partner(&mut self, edited: &Patch) -> Result<(), Message<ReportId>> {
        let Some(name) = partner_of(&edited.patch_type).filter(|name| *name != edited.name) else {
            return Ok(());
        };
        let Some(mut partner) = self.current(name) else {
            return Err(Message::new(report::patches::NO_PARTNER_PATCH).with("partner", name));
        };
        let wanted = (edited.patch_type.partner_type(&edited.name))
            .expect("a type naming a partner in this mesh has a partner type");
        if partner.patch_type == wanted {
            return Ok(());
        }
        partner.patch_type = wanted;
        let has_transform = partner.patch_type.transform().is_some_and(|t| {
            matches!(
                t,
                CoupleTransform::Rotational { .. } | CoupleTransform::Translational { .. }
            )
        });
        let note = if has_transform {
            report::patches::COUPLED_BACK_INVERSE
        } else {
            report::patches::COUPLED_BACK
        };
        self.notes.push(
            Message::new(note)
                .with("patch", name)
                .with("patch_type", partner.patch_type.type_word())
                .with("partner", &edited.name),
        );
        self.changed.insert(name.to_string(), partner);
        Ok(())
    }
}

/// Drops the entries kept as written for `before` if its type word changes to that of
/// `after`; says so if there were any.
fn drop_stale_entries(
    settings: &mut Settings,
    before: &Patch,
    after: &PatchType,
) -> Option<Message<ReportId>> {
    let word = before.patch_type.type_word();
    if word == after.type_word() {
        return None;
    }
    let entries = settings.patch_passthrough.remove(&before.name)?;
    let keywords = (entries.iter()).map(|e| e.split_whitespace().next().unwrap_or(""));
    let note = Message::new(report::patches::KEPT_ENTRIES_LOST)
        .with("patch", &before.name)
        .with("n", entries.len())
        .with("patch_type", word);
    Some(
        match text_src::joined_names(keywords, report::common::LIST_COMMA) {
            Some(names) => note.with_text("keywords", names),
            None => note.with("keywords", ""),
        },
    )
}

/// Renames a patch wherever the settings name it.
fn rename_in_settings(settings: &mut Settings, old_name: &str, new_name: &str) {
    if let Some(entries) = settings.patch_passthrough.remove(old_name) {
        (settings.patch_passthrough).insert(new_name.to_string(), entries);
    }
    if let Some(faces) = settings.patch_degenerate_faces.remove(old_name) {
        (settings.patch_degenerate_faces).insert(new_name.to_string(), faces);
    }
    let pairs = settings.merge_patch_pairs.iter_mut();
    let couples = settings.non_conformal.couples.iter_mut();
    let names = (settings.patch_order.iter_mut())
        .chain(pairs.flat_map(|(master, slave)| [master, slave]))
        .chain(couples.flat_map(|c| [&mut c.owner_patch, &mut c.neighbour_patch]));
    for name in names.filter(|name| *name == old_name) {
        *name = new_name.to_string();
    }
}

/// What a coincident patch pair from Split becomes in OpenFOAM 14.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PairKind {
    /// `patch` on both sides, not coupled: to be coupled later, for example non-conformally
    /// with createNonConformalCouples after blockMesh.
    #[default]
    Uncoupled,
    /// `cyclic` naming each other, with `transformType none`: the sides stay connected for
    /// the flow, and jump conditions (a fan, a porous baffle) can be set on them.
    Cyclic,
    /// `mappedWall` naming each other: a baffle whose two walls exchange values, as a
    /// thermal baffle.
    MappedWalls,
    /// `wall` on both sides: a thin solid baffle.
    Walls,
    /// `patch` on both sides and a non-conformal couple of the two in
    /// `createNonConformalCouplesDict`: createNonConformalCouples couples them after
    /// blockMesh, even once their cells no longer match.
    NonConformal,
}

impl PairKind {
    /// All kinds, in the order of the dropdown.
    pub const ALL: [PairKind; 5] = [
        PairKind::Uncoupled,
        PairKind::Cyclic,
        PairKind::NonConformal,
        PairKind::MappedWalls,
        PairKind::Walls,
    ];

    /// The name in the dropdown.
    pub fn label(self) -> &'static str {
        match self {
            PairKind::Uncoupled => text_src::label(labels::split::UNCOUPLED_PATCH),
            PairKind::Cyclic => text_src::label(labels::split::COUPLED_CYCLIC),
            PairKind::MappedWalls => {
                text_src::label(labels::split::BAFFLE_COUPLED_WALLS_MAPPEDWALL)
            }
            PairKind::Walls => text_src::label(labels::split::BAFFLE_PLAIN_WALLS_WALL),
            PairKind::NonConformal => {
                text_src::label(labels::split::NON_CONFORMAL_COUPLE_AFTER_BLOCKMESH)
            }
        }
    }

    /// The id of the help text saying what it is for.
    pub fn hint_id(self) -> HelpId {
        match self {
            PairKind::Uncoupled => help::split::PAIR_UNCOUPLED,
            PairKind::Cyclic => help::split::PAIR_CYCLIC,
            PairKind::MappedWalls => help::split::PAIR_MAPPED_WALLS,
            PairKind::Walls => help::split::PAIR_WALLS,
            PairKind::NonConformal => help::split::PAIR_NON_CONFORMAL,
        }
    }

    /// The types of the first and second patch of a pair named `first` and `second`.
    pub fn patch_types(self, first: &str, second: &str) -> [PatchType; 2] {
        let pair = |make: &dyn Fn(&str) -> PatchType| [make(second), make(first)];
        match self {
            PairKind::Uncoupled | PairKind::NonConformal => [PatchType::Patch, PatchType::Patch],
            PairKind::Walls => [PatchType::Wall, PatchType::Wall],
            PairKind::Cyclic => pair(&|partner| PatchType::Cyclic {
                neighbour_patch: partner.to_string(),
                transform: CoupleTransform::None,
            }),
            PairKind::MappedWalls => pair(&|partner| {
                PatchType::MappedWall(MappedCoupling {
                    neighbour_region: None,
                    neighbour_patch: partner.to_string(),
                    transform: CoupleTransform::Automatic,
                })
            }),
        }
    }
}

/// The commands that delete patch `name`: its faces go to the default patch, and what the
/// settings keep for it goes too (a `mergePatchPairs` entry naming it stays, and the check
/// reports it).
pub fn commands_to_delete_patch(model: &BlockMeshModel, name: &str) -> Vec<ModelCommand> {
    if model.patch(name).is_none() {
        return Vec::new();
    }
    let mut settings = model.settings().clone();
    ensure_in_order(model, &mut settings);
    settings.patch_order.retain(|n| n != name);
    settings.patch_passthrough.remove(name);
    settings.patch_degenerate_faces.remove(name);
    vec![
        ModelCommand::RemovePatch {
            name: name.to_string(),
        },
        ModelCommand::set_settings(settings),
    ]
}

/// The commands that put each patch of `patches` (by name) into `group`; patches in it
/// already stay as they are.
pub fn commands_to_add_to_group(
    model: &BlockMeshModel,
    patches: &[String],
    group: &str,
) -> Vec<ModelCommand> {
    patches
        .iter()
        .filter_map(|name| model.patch(name))
        .filter(|patch| !patch.groups.iter().any(|g| g == group))
        .map(|patch| {
            let mut grouped = patch.clone();
            grouped.groups.push(group.to_string());
            ModelCommand::set_patch(grouped)
        })
        .collect()
}

/// The names of the patches the faces are in, each once.
pub fn patches_of_faces(model: &BlockMeshModel, faces: &[(FaceId, bool)]) -> Vec<String> {
    let mut names: Vec<String> = Vec::new();
    for (face, _) in faces {
        if let Some(patch) = patch_of(model, *face)
            && !names.contains(&patch.name)
        {
            names.push(patch.name.clone());
        }
    }
    names
}

/// The group names typed in a field: separated by spaces or commas, each once.
pub fn parse_groups(text: &str) -> Vec<String> {
    let mut groups: Vec<String> = Vec::new();
    for word in text
        .split([' ', ',', ';'])
        .map(str::trim)
        .filter(|w| !w.is_empty())
    {
        if !groups.iter().any(|g| g == word) {
            groups.push(word.to_string());
        }
    }
    groups
}

/// The note after an assignment: how many faces went where, how many moved from which
/// patch, and the internal faces left out.
pub fn assignment_note(change: &PatchChange, target_name: &str) -> Message<ReportId> {
    let faces = |n: usize| Message::new(report::count::FACES).with("n", n);
    let mut parts = vec![
        Message::new(report::patches::CLAUSE_ASSIGNED)
            .with_text("faces", faces(change.n_changed))
            .with("patch", target_name),
    ];
    for (from, n) in &change.moved_from {
        parts.push(
            Message::new(report::patches::CLAUSE_MOVED_FROM)
                .with_text("faces", faces(*n))
                .with("patch", from),
        );
    }
    if change.n_unchanged > 0 {
        parts.push(
            Message::new(report::patches::CLAUSE_ALREADY_THERE)
                .with_text("faces", faces(change.n_unchanged)),
        );
    }
    if change.n_internal > 0 {
        parts.push(
            Message::new(report::patches::CLAUSE_INTERNAL_LEFT_OUT)
                .with_text("faces", faces(change.n_internal)),
        );
    }
    Message::new(report::patches::ASSIGNMENT).with_text(
        "clauses",
        text_src::joined(parts, report::common::LIST_SEMICOLON).expect("not empty"),
    )
}

/// A name for a new non-conformal couple from `wanted`, not yet used by another couple.
pub fn free_couple_name(model: &BlockMeshModel, wanted: &str) -> String {
    let couples = &model.settings().non_conformal.couples;
    super::free_name(wanted, |name| couples.iter().any(|c| c.name == name))
}

/// Why `couple` cannot be set as the couple at `index` (`None`: a new one), if it cannot.
pub fn couple_problem(
    model: &BlockMeshModel,
    couple: &NonConformalCouple,
    index: Option<usize>,
) -> Option<Message<ReportId>> {
    let name = couple.name.trim();
    if !is_valid_word(name) {
        return Some(
            Message::new(report::couples::NAME_NOT_A_WORD)
                .with_text("rules", Message::new(report::edit::WORD_RULES)),
        );
    }
    let couples = &model.settings().non_conformal.couples;
    if couples
        .iter()
        .enumerate()
        .any(|(i, c)| Some(i) != index && c.name == name)
    {
        return Some(Message::new(report::patches::COUPLE_NAME_TAKEN).with("name", name));
    }
    for side in [&couple.owner_patch, &couple.neighbour_patch] {
        if side.is_empty() {
            return Some(Message::new(report::patches::COUPLE_NEEDS_PATCHES));
        }
        if model.patch(side).is_none() {
            return Some(Message::new(report::patches::NO_PATCH_NAMED).with("name", side));
        }
    }
    if couple.owner_patch == couple.neighbour_patch {
        return Some(Message::new(report::patches::COUPLE_WITH_ITSELF));
    }
    None
}

/// The commands that set the couple at `index` to `couple` (`None`: add it), or remove it
/// (`couple` `None`), as one undo step.
pub fn commands_to_set_couple(
    model: &BlockMeshModel,
    index: Option<usize>,
    couple: Option<NonConformalCouple>,
) -> Vec<ModelCommand> {
    let mut settings = model.settings().clone();
    let couples = &mut settings.non_conformal.couples;
    match (index, couple) {
        (Some(i), Some(couple)) if i < couples.len() => couples[i] = couple,
        (Some(i), None) if i < couples.len() => {
            couples.remove(i);
        }
        (None, Some(couple)) => couples.push(couple),
        _ => return Vec::new(),
    }
    vec![ModelCommand::set_settings(settings)]
}

#[cfg(test)]
mod tests {
    use dialects::Dialect;

    use super::*;

    /// Two blocks side by side: `inlet` on the left end, `outlet` on the right end.
    fn two_blocks() -> BlockMeshModel {
        dialects::openfoam14::OpenFoam14
            .read(
                "
vertices ((0 0 0) (1 0 0) (1 1 0) (0 1 0) (0 0 1) (1 0 1) (1 1 1) (0 1 1)
          (2 0 0) (2 1 0) (2 0 1) (2 1 1));
blocks (hex (0 1 2 3 4 5 6 7) (1 1 1) simpleGrading (1 1 1)
        hex (1 8 9 2 5 10 11 6) (1 1 1) simpleGrading (1 1 1));
boundary (
    inlet { type patch; faces ((0 4 7 3)); }
    outlet { type patch; faces ((8 9 11 10)); }
    back { type cyclic; neighbourPatch outlet; faces (); }
);
",
                &foam_dict::NoIncludes,
            )
            .unwrap()
            .model
    }

    fn key(ids: &[u64]) -> Vec<VertexId> {
        ids.iter().map(|i| VertexId(*i)).collect()
    }

    fn apply(model: &mut BlockMeshModel, commands: Vec<ModelCommand>) {
        mesh_model::History::new()
            .execute(model, "test", commands)
            .unwrap();
    }

    #[test]
    fn assigning_moves_faces_over_and_leaves_internal_faces_out() {
        let mut model = two_blocks();
        let faces = faces_of_keys(
            &model,
            &[key(&[0, 4, 7, 3]), key(&[1, 2, 6, 5]), key(&[0, 1, 5, 4])],
        );
        assert_eq!(faces.len(), 3);
        assert_eq!(faces.iter().filter(|(_, internal)| *internal).count(), 1);
        let change =
            commands_to_assign(&model, &faces, &PatchTarget::Existing("outlet".into())).unwrap();
        assert_eq!(change.n_changed, 2);
        assert_eq!(change.moved_from["inlet"], 1);
        assert_eq!(change.n_internal, 1);
        assert_eq!(
            assignment_note(&change, "outlet").to_string(),
            "2 faces assigned to outlet; 1 face moved from inlet; 1 face left out (internal faces cannot be in a patch)."
        );
        apply(&mut model, change.commands);
        assert!(model.patch("inlet").unwrap().faces.is_empty());
        assert_eq!(model.patch("outlet").unwrap().faces.len(), 3);
    }

    #[test]
    fn a_new_patch_goes_last_with_its_type_and_groups() {
        let mut model = two_blocks();
        let faces = faces_of_keys(&model, &[key(&[0, 1, 5, 4])]);
        let target = PatchTarget::New {
            name: "floor".into(),
            patch_type: PatchType::Wall,
            groups: vec!["walls".into()],
        };
        let change = commands_to_assign(&model, &faces, &target).unwrap();
        apply(&mut model, change.commands);
        let floor = model.patch("floor").unwrap();
        assert_eq!(floor.patch_type, PatchType::Wall);
        assert_eq!(floor.groups, ["walls"]);
        assert_eq!(model.settings().patch_order.last().unwrap(), "floor");
        assert_eq!(model.settings().patch_order[..2], ["inlet", "outlet"]);
        let taken = commands_to_assign(
            &model,
            &faces,
            &PatchTarget::New {
                name: "inlet".into(),
                patch_type: PatchType::Patch,
                groups: Vec::new(),
            },
        );
        assert!(taken.unwrap_err().to_string().contains("exists already"));
        assert!(patch_name_problem(&model, "two words", None).is_some());
    }

    #[test]
    fn unassigning_only_counts_faces_that_had_a_patch() {
        let model = two_blocks();
        let faces = faces_of_keys(&model, &[key(&[0, 4, 7, 3]), key(&[0, 1, 5, 4])]);
        let change = commands_to_unassign(&model, &faces);
        assert_eq!((change.n_changed, change.n_unchanged), (1, 1));
        assert_eq!(default_patch_name(&model), "defaultFaces");
    }

    #[test]
    fn renaming_a_patch_follows_it_everywhere() {
        let mut model = two_blocks();
        let edit = commands_to_edit_patch(
            &model,
            "outlet",
            "exit",
            PatchType::Wall,
            vec!["g".into()],
            true,
        )
        .unwrap();
        apply(&mut model, edit.commands);
        assert!(model.patch("outlet").is_none());
        let exit = model.patch("exit").unwrap();
        assert_eq!(
            (exit.faces.len(), &exit.groups[..]),
            (1, &["g".to_string()][..])
        );
        assert_eq!(
            model.patch("back").unwrap().patch_type,
            PatchType::Cyclic {
                neighbour_patch: "exit".into(),
                transform: CoupleTransform::Automatic,
            }
        );
        assert_eq!(model.settings().patch_order, ["inlet", "exit", "back"]);
        let delete = commands_to_delete_patch(&model, "exit");
        apply(&mut model, delete);
        assert!(model.patch("exit").is_none());
        assert_eq!(model.settings().patch_order, ["inlet", "back"]);
    }

    #[test]
    fn coupling_one_side_couples_the_other_and_uncoupling_frees_it() {
        let mut model = two_blocks();
        let mut settings = model.settings().clone();
        settings
            .patch_passthrough
            .insert("outlet".into(), vec!["method nearest;".into()]);
        apply(&mut model, vec![ModelCommand::set_settings(settings)]);
        let shift = CoupleTransform::Translational {
            separation: Some(glam::DVec3::new(-2.0, 0.0, 0.0)),
        };
        let cyclic = PatchType::Cyclic {
            neighbour_patch: "outlet".into(),
            transform: shift.clone(),
        };
        let edit =
            commands_to_edit_patch(&model, "inlet", "inlet", cyclic, Vec::new(), true).unwrap();
        assert_eq!(edit.notes.len(), 2, "{:?}", edit.notes);
        apply(&mut model, edit.commands);
        assert_eq!(
            model.patch("outlet").unwrap().patch_type,
            PatchType::Cyclic {
                neighbour_patch: "inlet".into(),
                transform: shift.inverse(),
            }
        );
        assert!(
            model.settings().patch_passthrough.is_empty(),
            "the entry of the old type went"
        );
        let issues = dialects::openfoam14::OpenFoam14
            .check(&model, &dialects::ExportOptions::default())
            .unwrap();
        assert!(
            issues
                .iter()
                .all(|i| i.severity != dialects::Severity::Error),
            "{issues:?}"
        );

        let renamed =
            commands_to_edit_patch(&model, "outlet", "exit", PatchType::Wall, Vec::new(), true)
                .unwrap();
        apply(&mut model, renamed.commands);
        assert_eq!(model.patch("inlet").unwrap().patch_type, PatchType::Wall);
        assert!(matches!(
            model.patch("back").unwrap().patch_type,
            PatchType::Cyclic { ref neighbour_patch, .. } if neighbour_patch == "exit"
        ));
        let missing = PatchType::Cyclic {
            neighbour_patch: "nowhere".into(),
            transform: CoupleTransform::None,
        };
        assert!(
            commands_to_edit_patch(&model, "inlet", "inlet", missing, Vec::new(), true).is_err()
        );
    }

    #[test]
    fn a_pair_kind_gives_both_sides_matching_types() {
        let [a, b] = PairKind::Cyclic.patch_types("i_a", "i_b");
        assert_eq!(a.neighbour_patch(), Some("i_b"));
        assert_eq!(b.neighbour_patch(), Some("i_a"));
        assert_eq!(a.partner_type("i_a"), Some(b.clone()));
        let [a, b] = PairKind::MappedWalls.patch_types("i_a", "i_b");
        assert_eq!((a.type_word(), b.type_word()), ("mappedWall", "mappedWall"));
    }

    #[test]
    fn a_group_is_added_once_to_the_patches_of_the_faces() {
        let mut model = two_blocks();
        let faces = faces_of_keys(&model, &[key(&[0, 4, 7, 3]), key(&[0, 1, 5, 4])]);
        let patches = patches_of_faces(&model, &faces);
        assert_eq!(patches, ["inlet"], "the unassigned face has no patch");
        let commands = commands_to_add_to_group(&model, &patches, "ends");
        apply(&mut model, commands);
        assert_eq!(model.patch("inlet").unwrap().groups, ["ends"]);
        assert!(commands_to_add_to_group(&model, &patches, "ends").is_empty());
    }

    #[test]
    fn groups_are_read_from_spaces_or_commas_once_each() {
        assert_eq!(
            parse_groups(" walls, heated walls ;x"),
            ["walls", "heated", "x"]
        );
        assert!(parse_groups("  ").is_empty());
    }
}
