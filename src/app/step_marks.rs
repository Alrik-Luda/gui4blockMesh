//! Patches, regions, references and geometry as steps of the step tree: what their windows
//! hand over, what the tree says about them, and the rows their dialog shows.
//!
//! A patch's name, type and groups have the fields of Edit patch, with Apply and Cancel once
//! something is changed ([`MarkEditor`]); everything else applies as it is chosen.

use mesh_model::{BlockMeshModel, FaceId, PatchType};
use text_src::{Message, ReportId, StatusId, help, labels, report};

use super::ViewportApp;
use super::couples_window::CoupleFields;
use super::element_section::pending_bar;
use super::patch_types::TypeFields;
use super::patches::{GroupFields, worked_out};
use super::reference_window::{axis_label, plane_label, same_plane_way};
use super::step_builds::BuildRows;
use crate::editing::patches::PatchTarget;
use crate::editing::references::{axis_methods, picks_of, plane_methods};
use crate::editing::regions::region_name_problem;
use crate::editing::step_marks::{Mark, ReferenceStep, ReferenceWay};
use crate::editing::steps::{StepAction, elements_text};
use crate::ui::help::HelpHover;
use crate::ui::number_field::{FieldUnit, refuse, typed_text};

/// The width of a name's field and of a choice, in points.
const NAME_WIDTH: f32 = 140.0;

/// A patch's fields.
#[derive(Clone, Debug, PartialEq)]
struct PatchFields {
    name: String,
    patch_type: TypeFields,
    groups: GroupFields,
    couples_partner: bool,
}

/// The fields of the open step that wait for Apply.
#[derive(Clone, Debug)]
pub(super) struct MarkEditor {
    index: usize,
    /// The step as the fields were filled from it.
    own: Mark,
    /// The patch's fields, as edited and as filled.
    patch: Option<[PatchFields; 2]>,
    /// The same for a couple.
    couple: Option<[CoupleFields; 2]>,
}

/// What `mark` gives the patch it makes or edits: name, type, groups, and whether its partner
/// is coupled back.
fn patch_of(mark: &Mark) -> Option<(&String, &PatchType, &[String], bool)> {
    match mark {
        Mark::Faces {
            to:
                Some(PatchTarget::New {
                    name,
                    patch_type,
                    groups,
                }),
            ..
        } => Some((name, patch_type, groups, false)),
        Mark::EditPatch {
            name,
            patch_type,
            groups,
            couples_partner,
            ..
        } => Some((name, patch_type, groups, *couples_partner)),
        _ => None,
    }
}

impl MarkEditor {
    /// The editor of `own`, step `index`, lengths in units of `factor` metres.
    pub(super) fn of(index: usize, own: &Mark, factor: f64) -> Self {
        let patch = patch_of(own).map(|(name, patch_type, groups, couples_partner)| {
            let fields = PatchFields {
                name: name.clone(),
                patch_type: TypeFields::of(patch_type, factor),
                groups: GroupFields::of(groups),
                couples_partner,
            };
            [fields.clone(), fields]
        });
        let couple = match own {
            Mark::Couple { to, .. } => {
                let fields = CoupleFields::of(to, factor);
                Some([fields.clone(), fields])
            }
            _ => None,
        };
        Self {
            index,
            own: own.clone(),
            patch,
            couple,
        }
    }

    /// True while it is the editor of `own`, step `index`, as that is now.
    pub(super) fn is_of(&self, index: usize, own: &Mark) -> bool {
        self.index == index && self.own == *own
    }

    /// The step with what is in the fields that wait for Apply.
    fn value(&self) -> Result<Mark, Message<ReportId>> {
        let mut new = self.own.clone();
        if let (Some([edited, _]), Mark::Couple { to, .. }) = (&self.couple, &mut new) {
            *to = edited.value()?;
        }
        let Some([edited, _]) = &self.patch else {
            return Ok(new);
        };
        if let Mark::Faces {
            to:
                Some(PatchTarget::New {
                    name,
                    patch_type,
                    groups,
                }),
            ..
        }
        | Mark::EditPatch {
            name,
            patch_type,
            groups,
            ..
        } = &mut new
        {
            *name = edited.name.trim().to_string();
            *patch_type = edited.patch_type.patch_type()?;
            *groups = edited.groups.chosen();
        }
        if let Mark::EditPatch {
            couples_partner, ..
        } = &mut new
        {
            *couples_partner = edited.couples_partner;
        }
        Ok(new)
    }

    /// The rows of the step; the step with what was changed, and problems to tell.
    /// `names` are the patches and `groups` the groups of the mesh.
    pub(super) fn show(
        &mut self,
        ui: &mut egui::Ui,
        rows: &BuildRows,
        names: &[String],
        groups: &[String],
    ) -> (Option<Mark>, Vec<Message<ReportId>>) {
        let mut problems = Vec::new();
        if let Some([edited, filled]) = &mut self.patch {
            let is_default = matches!(self.own, Mark::EditPatch { patch: None, .. });
            ui.push_id(&rows.key, |ui| {
                ui.horizontal(|ui| {
                    ui.label(text_src::label(labels::common::NAME));
                    ui.add(egui::TextEdit::singleline(&mut edited.name).desired_width(NAME_WIDTH));
                });
                let neighbours: Vec<String> = (names.iter())
                    .filter(|name| **name != filled.name)
                    .cloned()
                    .collect();
                let event =
                    (edited.patch_type).show(ui, "step_patch", !is_default, &neighbours, rows.unit);
                if event.is_work_out_clicked {
                    let own = Some(filled.name.as_str());
                    problems.extend(worked_out(rows.model, own, &mut edited.patch_type));
                }
                if !is_default {
                    edited.groups.show(ui, "step_patch", groups);
                }
                let is_edit = matches!(self.own, Mark::EditPatch { .. });
                if is_edit && !is_default && edited.patch_type.has_partner_here() {
                    ui.checkbox(
                        &mut edited.couples_partner,
                        text_src::label(labels::patches::COUPLE_BOTH_SIDES),
                    )
                    .help(help::patch_editor::COUPLE_BOTH_SIDES);
                }
            });
        }
        if let Some([edited, _]) = &mut self.couple
            && edited.show(ui, &rows.key, names, rows.unit)
        {
            problems.extend(edited.work_out(rows.model));
        }
        if self.patch.is_some() || self.couple.is_some() {
            let is_same = (self.patch.iter().all(|[edited, filled]| edited == filled))
                && (self.couple.iter()).all(|[edited, filled]| edited == filled);
            if is_same {
                return (None, problems);
            }
            let (is_applied, is_cancelled) = pending_bar(ui);
            if is_cancelled {
                *self = Self::of(self.index, &self.own, rows.factor);
            }
            if !is_applied {
                return (None, problems);
            }
            return match self.value() {
                Ok(new) => (Some(new), problems),
                Err(problem) => {
                    problems.push(problem);
                    (None, problems)
                }
            };
        }
        let mut new = self.own.clone();
        egui::Grid::new((&rows.key, "mark"))
            .num_columns(2)
            .spacing([8.0, 6.0])
            .show(ui, |ui| match &mut new {
                Mark::Faces {
                    to: Some(PatchTarget::Existing(name)),
                    ..
                } => {
                    ui.label(text_src::label(labels::edit_face::PATCH));
                    egui::ComboBox::from_id_salt((&rows.key, "patch"))
                        .selected_text(name.as_str())
                        .width(NAME_WIDTH)
                        .show_ui(ui, |ui| {
                            for other in names {
                                ui.selectable_value(name, other.clone(), other);
                            }
                        });
                    ui.end_row();
                }
                Mark::Group { group, .. } => {
                    name_row(ui, &rows.key, labels::patches::GROUPS, group);
                }
                Mark::Region {
                    region: Some(region),
                    ..
                } => name_row(ui, &rows.key, labels::element::REGION, region),
                Mark::Reference(reference) => reference_rows(ui, rows, reference),
                _ => {}
            });
        ((new != self.own).then_some(new), problems)
    }
}

/// A row with a name, one dictionary word.
fn name_row(ui: &mut egui::Ui, key: &str, label: text_src::LabelId, name: &mut String) {
    ui.label(text_src::label(label));
    let key = format!("{key}.{label:?}");
    let (_, typed) = typed_text(ui, &key, name, NAME_WIDTH, false, "");
    ui.end_row();
    if let Some(typed) = typed {
        match region_name_problem(typed.trim()) {
            Some(problem) => refuse(ui.ctx(), problem),
            None => *name = typed.trim().to_string(),
        }
    }
}

/// The way a reference is made, its distance or angle, its side and its name.
fn reference_rows(ui: &mut egui::Ui, rows: &BuildRows, reference: &mut ReferenceStep) {
    let picks = picks_of(rows.model, &reference.parts, &reference.references);
    let label = |way: ReferenceWay| {
        text_src::label(match way {
            ReferenceWay::Plane(method) => plane_label(method),
            ReferenceWay::Axis(method) => axis_label(method),
        })
    };
    let is_same = |a: ReferenceWay, b: ReferenceWay| match (a, b) {
        (ReferenceWay::Plane(a), ReferenceWay::Plane(b)) => same_plane_way(a, b),
        (a, b) => a == b,
    };
    let ways: Vec<ReferenceWay> = match reference.way {
        ReferenceWay::Plane(_) => (plane_methods(&picks, 0.0, 0.0).into_iter())
            .map(ReferenceWay::Plane)
            .collect(),
        ReferenceWay::Axis(_) => (axis_methods(&picks).into_iter())
            .map(ReferenceWay::Axis)
            .collect(),
    };
    ui.label(text_src::label(labels::references::MADE_BY));
    egui::ComboBox::from_id_salt((&rows.key, "way"))
        .selected_text(label(reference.way))
        .show_ui(ui, |ui| {
            for way in ways {
                if ui
                    .selectable_label(is_same(way, reference.way), label(way))
                    .clicked()
                {
                    reference.way = way;
                }
            }
        });
    ui.end_row();
    if reference.way.has_value() {
        let is_offset = matches!(
            reference.way,
            ReferenceWay::Plane(crate::editing::references::PlaneMethod::Offset(_))
        );
        let (name, kind) = if is_offset {
            (labels::references::DISTANCE, (FieldUnit::Length, rows.unit))
        } else {
            (labels::common::ANGLE, (FieldUnit::Plain, "°"))
        };
        let name = text_src::label(name);
        rows.value_named(ui, (name, "value"), &mut reference.value, kind);
    }
    ui.label("");
    ui.checkbox(
        &mut reference.is_flipped,
        text_src::label(labels::references::FLIP),
    )
    .help(help::references::FLIP);
    ui.end_row();
    name_row(ui, &rows.key, labels::references::NAME, &mut reference.name);
}

/// What `mark` does, in words.
pub(super) fn mark_text(mark: &Mark) -> Message<ReportId> {
    let elements = || elements_text(&mark.targets());
    match mark {
        Mark::Faces { to: None, .. } => {
            Message::new(report::steps::UNASSIGNS).with_text("elements", elements())
        }
        Mark::Faces {
            to: Some(PatchTarget::Existing(name)),
            ..
        } => (Message::new(report::steps::ASSIGNS))
            .with_text("elements", elements())
            .with("name", name),
        Mark::Faces {
            to: Some(PatchTarget::New { name, .. }),
            ..
        } => (Message::new(report::steps::ASSIGNS_NEW))
            .with_text("elements", elements())
            .with("name", name),
        Mark::Group { patches, group } => {
            let names = text_src::joined_names(patches, report::common::LIST_AND)
                .unwrap_or_else(|| Message::new(report::common::AS_GIVEN).with("text", ""));
            (Message::new(report::steps::GROUPS))
                .with_text("patches", names)
                .with("group", group)
        }
        Mark::EditPatch { patch: None, .. } => Message::new(report::steps::EDITS_DEFAULT_PATCH),
        Mark::EditPatch {
            patch: Some(patch), ..
        } => Message::new(report::steps::EDITS_PATCH).with("name", patch),
        Mark::DeletePatch(name) => Message::new(report::steps::DELETES_PATCH).with("name", name),
        Mark::Region {
            region: Some(region),
            ..
        } => (Message::new(report::steps::PUTS_INTO_REGION))
            .with_text("elements", elements())
            .with("name", region),
        Mark::Region { region: None, .. } => {
            Message::new(report::steps::TAKES_OUT_OF_REGION).with_text("elements", elements())
        }
        Mark::Reference(reference) => {
            Message::new(report::steps::MAKES_REFERENCE).with("name", &reference.name)
        }
        Mark::Geometry(entry) => {
            Message::new(report::steps::ADDS_GEOMETRY).with("name", &entry.name)
        }
        Mark::Couple { to, .. } => Message::new(report::steps::SETS_COUPLE)
            .with("name", &to.name)
            .with("owner", &to.owner_patch)
            .with("neighbour", &to.neighbour_patch),
        Mark::RemoveCouple(name) => Message::new(report::steps::REMOVES_COUPLE).with("name", name),
    }
}

/// True if the dialog of `mark` has no values, only what it does.
pub(super) fn is_plain_deed(mark: &Mark) -> bool {
    matches!(
        mark,
        Mark::Faces { to: None, .. }
            | Mark::Region { region: None, .. }
            | Mark::DeletePatch(_)
            | Mark::RemoveCouple(_)
            | Mark::Geometry(_)
    )
}

impl ViewportApp {
    /// Takes `mark` as a step called `label`; true if it is done.
    pub(super) fn take_mark(&mut self, label: Message<StatusId>, mark: Mark) -> bool {
        let is_done = self.take_actions(label, vec![StepAction::Mark(Box::new(mark))]);
        if is_done && self.is_assign_window_open() {
            // The Assign window stays, for the next faces or blocks.
            self.step_tree.open = None;
        }
        is_done
    }

    /// The faces of `found` that are not between two blocks, as a step keeps them.
    pub(super) fn faces_to_assign(found: &[(FaceId, bool)]) -> Vec<FaceId> {
        let mut faces: Vec<FaceId> = (found.iter())
            .filter(|(_, is_internal)| !is_internal)
            .map(|(id, _)| *id)
            .collect();
        faces.sort();
        faces
    }

    /// The groups of the mesh.
    pub(super) fn known_groups(model: &BlockMeshModel) -> Vec<String> {
        let groups = model.iter_patches().flat_map(|patch| patch.groups.clone());
        let groups: std::collections::BTreeSet<String> = groups.collect();
        groups.into_iter().collect()
    }

    /// Selects the references step `index` is about too.
    pub(super) fn select_references_of(&mut self, index: usize) {
        let steps = self.history.edits.steps().steps();
        let names: Vec<String> = match steps.get(index).map(|step| &step.action) {
            Some(StepAction::Transform(transform)) => transform.references.clone(),
            Some(StepAction::Mark(mark)) => match &**mark {
                Mark::Reference(reference) => vec![reference.name.clone()],
                _ => return,
            },
            _ => return,
        };
        for name in names {
            if !self.pick.selection.references().contains(&name) {
                self.pick.selection.toggle_reference(&name);
            }
        }
    }
}
