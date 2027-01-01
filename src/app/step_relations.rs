//! Relations, locks and anchors as steps of the step tree: what the Relations window, the
//! menus and the dimensions in the view hand over, what the tree says about them, and the
//! rows their dialog shows.

use diagnostics::Severity;
use mesh_model::{
    AreaLimits, Axis, BlockMeshModel, LockAxes, LockedElement, Relation, RelationKind, ValueUnit,
    VertexId,
};
use text_src::numbers::field_text;
use text_src::{Message, ReportId, StatusId, help, labels, report};

use super::ViewportApp;
use super::relations::{flip_hint_id, relation_mark_text, value_name, value_unit_text};
use super::step_builds::BuildRows;
use crate::editing::relations::{ConflictPolicy, SettledEdit, commands_to_flip, describe};
use crate::editing::step_relations::{Relate, RelationChange, part_of, place_of};
use crate::editing::steps::{
    Part, StepAction, StepOutcome, StepTree, StepValue, Told, elements_text, plan_steps,
};
use crate::ui::help::HelpHover;
use crate::ui::number_field::FieldUnit;
use crate::viewport::scene::point_label;

/// The relations in words, joined.
fn relations_text(relations: &[Relation], model: &BlockMeshModel) -> Message<ReportId> {
    let texts: Vec<String> = relations.iter().map(|r| describe(r, model)).collect();
    text_src::joined_names(&texts, report::common::LIST_SEMICOLON)
        .unwrap_or_else(|| Message::new(report::common::AS_GIVEN).with("text", ""))
}

/// What `relate` does, in words, lengths in units of `factor` metres called `unit`.
pub(super) fn relate_text(
    relate: &Relate,
    model: &BlockMeshModel,
    factor: f64,
    unit: &str,
) -> Message<ReportId> {
    let elements = elements_text(&relate.elements());
    match relate {
        Relate::Add(relations) => {
            let plane = (relations.first())
                .filter(|relation| relation.kind == RelationKind::OnPlane)
                .and_then(|relation| relation.plane.as_ref());
            if let Some(plane) = plane {
                return Message::new(report::steps::KEEPS_ON_PLANE)
                    .with_text("elements", elements)
                    .with("plane", plane);
            }
            let texts: Vec<String> = (relations.iter())
                .map(|relation| relation_mark_text(relation, model, factor, unit))
                .collect();
            Message::new(report::steps::ADDS_RELATIONS).with_text(
                "relations",
                text_src::joined_names(&texts, report::common::LIST_SEMICOLON)
                    .unwrap_or_else(|| relations_text(relations, model)),
            )
        }
        Relate::Change { change, to } => {
            let id = match change {
                RelationChange::Value => {
                    let value_unit = to.kind.value_unit();
                    let value = match &to.expression {
                        Some(expression) => expression.clone(),
                        None => format!(
                            "{}{}",
                            field_text(value_unit.shown(to.value, factor)),
                            value_unit_text(value_unit, unit)
                        ),
                    };
                    return Message::new(report::steps::SETS_RELATION_VALUE)
                        .with("relation", describe(to, model))
                        .with("value", value);
                }
                RelationChange::Swap => report::steps::SWAPS_ROLES,
                RelationChange::Flip => report::steps::FLIPS_RELATION,
                RelationChange::Solve => report::steps::SOLVES_RELATION,
            };
            Message::new(id).with("relation", describe(to, model))
        }
        Relate::Remove(relations) => Message::new(report::steps::REMOVES_RELATIONS)
            .with_text("relations", relations_text(relations, model)),
        Relate::Lock { axes, .. } if axes.is_free() => {
            Message::new(report::steps::UNLOCKS).with_text("elements", elements)
        }
        Relate::Lock { axes, .. } if axes.is_in_place() => {
            Message::new(report::steps::LOCKS_IN_PLACE).with_text("elements", elements)
        }
        Relate::Lock { axes, .. } => Message::new(report::steps::LOCKS)
            .with_text("elements", elements)
            .with("axes", axes.text()),
        Relate::Anchor {
            is_anchored: true, ..
        } => Message::new(report::steps::ANCHORS).with_text("elements", elements),
        Relate::Anchor { .. } => {
            Message::new(report::steps::RELEASES).with_text("elements", elements)
        }
    }
}

/// What the relations did with a step, a sentence each.
pub(super) fn told_texts(told: &Told) -> Vec<Message<ReportId>> {
    let corners: Vec<String> = (told.moved_corners.iter())
        .map(|(id, _)| point_label(*id, None))
        .collect();
    let along = text_src::joined_names(&corners, report::common::LIST_AND)
        .map(|corners| Message::new(report::steps::MOVED_ALONG).with_text("corners", corners));
    (told.notes.iter().map(|(_, note)| note.clone()))
        .chain(along)
        .collect()
}

/// True if the dialog of `relate` has no values, only what it does.
pub(super) fn is_plain_deed(relate: &Relate) -> bool {
    match relate {
        Relate::Add(relations) => (relations.iter()).all(|relation| {
            !relation.kind.has_value()
                && !relation.kind.takes_faces()
                && !relation.can_flip()
                && relation.swapped().is_none()
        }),
        Relate::Change { change, .. } => *change != RelationChange::Value,
        Relate::Lock { axes, .. } => axes.is_free(),
        Relate::Remove(_) | Relate::Anchor { .. } => true,
    }
}

/// The rows of a relation or a lock; the step with what was changed.
pub(super) fn relate_rows(ui: &mut egui::Ui, rows: &BuildRows, own: &Relate) -> Option<Relate> {
    let mut new = own.clone();
    match &mut new {
        Relate::Add(relations) => {
            for (index, relation) in relations.iter_mut().enumerate() {
                ui.label(describe(relation, rows.model));
                egui::Grid::new((&rows.key, index))
                    .num_columns(2)
                    .spacing([8.0, 6.0])
                    .show(ui, |ui| {
                        value_row(ui, rows, index, relation);
                        limit_rows(ui, rows, index, relation);
                    });
                ui.horizontal(|ui| {
                    if let Some(swapped) = relation.swapped()
                        && ui
                            .button(text_src::label(labels::relations::SWAP))
                            .help(help::relations::SWAP)
                            .clicked()
                    {
                        *relation = swapped;
                    }
                    if let Some(flipped) = relation.flipped()
                        && ui
                            .button(text_src::label(labels::common::FLIP))
                            .help(flip_hint_id(relation))
                            .clicked()
                    {
                        *relation = flipped;
                    }
                });
            }
        }
        Relate::Change { to, .. } => {
            ui.label(describe(to, rows.model));
            egui::Grid::new((&rows.key, "relation"))
                .num_columns(2)
                .spacing([8.0, 6.0])
                .show(ui, |ui| value_row(ui, rows, 0, to));
        }
        Relate::Lock { axes, elements } => {
            ui.label(elements_text(elements).resolve());
            ui.horizontal(|ui| lock_ticks(ui, axes));
            // Without a tick left it would unlock: that is another step.
            if axes.is_free() {
                return None;
            }
        }
        Relate::Remove(_) | Relate::Anchor { .. } => {}
    }
    (new != *own).then_some(new)
}

/// The ticks of a lock: the coordinates it keeps, and the axes the element may turn about.
pub(super) fn lock_ticks(ui: &mut egui::Ui, axes: &mut LockAxes) {
    ui.label(text_src::label(labels::relations::KEEPS));
    for axis in Axis::ALL {
        ui.checkbox(
            &mut axes.translation[axis.index()],
            axis.label().to_lowercase(),
        );
    }
    ui.separator();
    // The boxes say where it may turn; the lock keeps the other way round (the axes it does
    // not turn about), so empty boxes lock every turn.
    ui.label(text_src::label(labels::relations::TURNS_ABOUT));
    for axis in Axis::ALL {
        let mut is_turning = !axes.rotation[axis.index()];
        ui.checkbox(&mut is_turning, axis.label().to_lowercase());
        axes.rotation[axis.index()] = !is_turning;
    }
}

/// The row with the number of `relation`, if it has one.
fn value_row(ui: &mut egui::Ui, rows: &BuildRows, index: usize, relation: &mut Relation) {
    if !relation.kind.has_value() {
        return;
    }
    let value_unit = relation.kind.value_unit();
    let field_unit = match value_unit {
        ValueUnit::Length => FieldUnit::Length,
        _ => FieldUnit::Plain,
    };
    // A length goes in in metres, everything else as it is shown.
    let is_length = value_unit == ValueUnit::Length;
    let mut value = StepValue {
        value: if is_length {
            relation.value
        } else {
            value_unit.shown(relation.value, rows.factor)
        },
        expression: relation.expression.clone(),
    };
    let unit = value_unit_text(value_unit, rows.unit);
    let key = format!("relation.{index}");
    let name = value_name(relation.kind);
    if rows.value_named(ui, (&name, &key), &mut value, (field_unit, unit.trim())) {
        relation.value = if is_length {
            value.value
        } else {
            value_unit.from_shown(value.value, rows.factor)
        };
        relation.expression = value.expression;
    }
}

/// The rows with the limits of a relation of areas.
fn limit_rows(ui: &mut egui::Ui, rows: &BuildRows, index: usize, relation: &mut Relation) {
    if !relation.kind.takes_faces() {
        return;
    }
    let mut limits = relation.limits.unwrap_or_default();
    let is_changed = [
        (
            labels::step_tree::LARGEST_STRETCH,
            &mut limits.max_aspect_ratio,
            "",
            help::preferences::FACE_ASPECT_RATIO_LIMIT,
        ),
        (
            labels::step_tree::SMALLEST_CORNER,
            &mut limits.min_corner_angle_deg,
            "°",
            help::preferences::FACE_CORNER_ANGLE_LIMIT,
        ),
    ]
    .map(|(label, value, unit, tip)| {
        ui.label(text_src::label(label)).help(tip);
        let mut shown = StepValue::number(*value);
        let key = format!("relation.{index}.{label:?}");
        let is_typed = rows.field(ui, &key, &mut shown, (FieldUnit::Plain, unit));
        let is_changed = is_typed && shown.value > 0.0;
        if is_changed {
            *value = shown.value;
        }
        is_changed
    });
    if is_changed.contains(&true) {
        relation.limits = Some(limits);
    }
}

/// True if both hold the same points in the same places, and the same relations.
fn is_alike(a: &BlockMeshModel, b: &BlockMeshModel) -> bool {
    let tolerance = mesh_model::same_position_tolerance(a);
    let is_there = |relation: &Relation| place_of(b, relation).is_some();
    a.settings().relations.len() == b.settings().relations.len()
        && a.settings().relations.iter().all(is_there)
        && a.iter_vertices().count() == b.iter_vertices().count()
        && a.iter_vertices().all(|(id, vertex)| {
            b.vertex(id).is_some_and(|other| {
                other.world_position.distance(vertex.world_position) <= tolerance
            })
        })
}

impl ViewportApp {
    /// Runs `edit` with relations in the way treated by `policy`: a drag ends as it was shown.
    pub(super) fn under_policy(&mut self, policy: ConflictPolicy, edit: impl FnOnce(&mut Self)) {
        let before = self.relations.policy_of_drag.replace(policy);
        edit(self);
        self.relations.policy_of_drag = before;
    }

    /// `action` put into the step it goes on with, `extended` being that step and what it
    /// becomes: the steps carried out again. `None` if it has to be a step of its own: with
    /// relations about, what moves along can come out otherwise, or a relation would go.
    pub(super) fn gone_on_with(
        &self,
        tree: &StepTree,
        model: &BlockMeshModel,
        action: &StepAction,
        (index, both): (usize, StepAction),
    ) -> Option<(StepTree, BlockMeshModel)> {
        let redone = tree
            .with_changed(index, |step| step.action = both)
            .redone(model);
        let settings = model.settings();
        if settings.relations.is_empty() && settings.locks.is_empty() {
            return Some(redone);
        }
        let is_kept = redone.0.steps()[index].outcome == StepOutcome::Active
            && redone.1.settings().relations.len() == settings.relations.len();
        if !is_kept {
            return None;
        }
        if index + 1 == tree.steps().len() {
            return Some(redone);
        }
        let policy = self.relation_policy();
        let alone = plan_steps(model, action.clone(), false, 1, policy).ok()?;
        let mut after = model.clone();
        for command in alone.commands {
            command.apply(&mut after).ok()?;
        }
        is_alike(&after, &redone.1).then_some(redone)
    }

    /// Says why `action` was not done; if relations are in the way that could be broken, also
    /// how.
    pub(super) fn note_refused(
        &mut self,
        severity: Severity,
        action: StepAction,
        problem: StepOutcome,
    ) {
        let StepOutcome::Refused(reason) = problem else {
            return;
        };
        let label = action.title();
        let can_break = self.relation_policy() == ConflictPolicy::Refuse
            && self.document.as_ref().is_some_and(|document| {
                !document.model.settings().relations.is_empty()
                    && plan_steps(&document.model, action, false, 1, ConflictPolicy::Break).is_ok()
            });
        if can_break {
            let text = self.refused_text(&label, true, reason);
            self.messages.notices.post(Severity::Warning, text);
        } else {
            self.messages.notices.post(severity, reason);
        }
    }

    /// Tells what the relations did with a step.
    pub(super) fn post_told(&mut self, told: &Told) {
        self.post_relation_notes(&SettledEdit {
            commands: Vec::new(),
            notes: told.notes.clone(),
            moved_corners: told.moved_corners.clone(),
        });
    }

    /// Takes `relate` as a step called `label`; true if it is done. Its dialog opens only for
    /// what is new, and not beside the Relations window; else the one that was open stays.
    pub(super) fn take_relate(&mut self, label: Message<StatusId>, relate: Relate) -> bool {
        let has_dialog = matches!(relate, Relate::Add(_)) && self.relations.window.is_none();
        let before = self.step_tree.open;
        let is_done = self.take_actions(label, vec![StepAction::Relate(Box::new(relate))]);
        if is_done && !has_dialog {
            self.step_tree.open = before;
        }
        is_done
    }

    /// Takes new relations as a step; those of areas get the limits of the preferences.
    pub(super) fn take_relations(
        &mut self,
        label: Message<StatusId>,
        mut relations: Vec<Relation>,
    ) -> bool {
        let limits: AreaLimits = self.preferred_area_limits();
        for relation in relations.iter_mut().filter(|r| r.kind.takes_faces()) {
            relation.limits = Some(limits);
        }
        self.take_relate(label, Relate::Add(relations))
    }

    /// Changes the relation at `index` as `change` says, `to` being what it becomes.
    pub(super) fn take_relation_change(
        &mut self,
        label: Message<StatusId>,
        change: RelationChange,
        to: Relation,
    ) -> bool {
        self.take_relate(label, Relate::Change { change, to })
    }

    /// Locks `elements` as `axes` says, or unlocks them, as a step.
    pub(super) fn take_lock(
        &mut self,
        label: Message<StatusId>,
        elements: &[LockedElement],
        axes: LockAxes,
    ) -> bool {
        let mut elements: Vec<Part> = elements.iter().copied().map(part_of).collect();
        elements.sort();
        self.take_relate(label, Relate::Lock { elements, axes })
    }

    /// Anchors `points` or releases them, as a step.
    pub(super) fn take_anchors(
        &mut self,
        points: impl IntoIterator<Item = VertexId>,
        is_anchored: bool,
    ) -> bool {
        let mut points: Vec<VertexId> = points.into_iter().collect();
        points.sort();
        points.dedup();
        let relate = Relate::Anchor {
            points,
            is_anchored,
        };
        self.take_relate(relate.title(), relate)
    }

    /// The relation at `index` held the other way, if it can be.
    pub(super) fn flipped_relation(&self, index: usize) -> Option<Relation> {
        let model = &self.document.as_ref()?.model;
        commands_to_flip(model, index)?;
        model.settings().relations.get(index)?.flipped()
    }
}
