//! Relations and locks in the app: adding and removing them, the Relations
//! window, locking, the conflict policy with its `Alt` key, and the marks drawn on edges.
//!
//! The rules themselves live in [`crate::editing::relations`]; every edit already passes
//! through them in [`ViewportApp::apply_steps`]. This file is the furniture around them:
//!
//! - **Adding**: pick edges (and points), then the edge's right-click menu > Add relation, or
//!   the Relations window (Mesh > Relations > Relations and locks…), whose Add sections list
//!   every kind by what it acts on (points, edges, arcs, faces, blocks), greyed out until
//!   the picks fit (the edge menu has the same levels, `relations/buttons.rs`). A fixed
//!   length or radius starts at the edge's own; the window (`relations/window.rs`) changes
//!   it. Adding is refused when it would contradict the relations there are.
//! - **Locks**: Mesh > Relations > Lock in place (the simple way), or the window's lock row
//!   with a box per axis to keep and per axis not to turn about (the advanced way, for all
//!   picked elements at once). Unlock takes the picked elements' locks away.
//! - **Conflicts**: the preference "Edits that conflict with relations" decides; with "break
//!   while Alt is held", the key is read each frame, so it works for drags and for the
//!   Apply buttons of the windows alike.
//! - **Marks**: each relation shows a small badge on each of its edges (`∥`, `⊥`, `=`, the
//!   axis letter, …), a lock a padlock; unmet relations wear a red rim, the one picked in
//!   the window a yellow one, and hovering a badge says what it is. View > Relation marks
//!   hides them (`relations/marks.rs`).

pub(super) mod buttons;
mod glyphs;
mod marks;
mod window;

use crate::ui::number_field::{FieldInput, FieldUnit, read};

use mesh_model::relations::freedom::{self, Freedom};

use mesh_model::model_scale;
use mesh_model::relations::measure::is_met;
use mesh_model::{LineId, LockAxes, LockedElement, Relation, RelationKind, VertexId};
use project_storage::RelationConflictSetting;

use super::ViewportApp;
use super::tool_dialog::field_text;
use crate::editing::face_relations::{FaceRelationKind, face_relation_for};
use crate::editing::patches::faces_of_keys;
use crate::editing::relations::{
    ConflictPolicy, Refusal, SettledEdit, applicable_face_kinds, applicable_kinds,
    commands_to_set_anchored, commands_to_solve, describe, oriented_for_adding, relation_for,
};
use crate::editing::step_relations::{Relate, RelationChange};
use crate::selection::ElementKind;
use diagnostics::{Report, ReportSource, Severity};
use text_src::{HelpId, LabelId, Message, ReportId, StatusId, help, labels, report, status};

pub(super) use self::buttons::{RelationButton, relation_kind_buttons};
use self::glyphs::{Glyph, UNMET_COLOUR, icon_size, paint_icon};
pub(super) use self::marks::relation_mark_text;
pub(super) use self::window::RelationsWindow;

/// The relations' share of the app's state.
#[derive(Clone, Debug)]
pub(super) struct RelationState {
    /// The Relations window, while it is open.
    pub(super) window: Option<RelationsWindow>,
    /// Whether each relation of the model holds, in the settings' order; refreshed with the
    /// scene.
    pub(super) met: Vec<bool>,
    /// True while `Alt` is held this frame (it breaks relations if the preference says so).
    pub(super) is_alt_held: bool,
    /// The policy a drag was shown under, while it becomes a step.
    pub(super) policy_of_drag: Option<ConflictPolicy>,
    /// True to draw the marks on edges (View > Relation marks).
    pub(super) shows_marks: bool,
    /// The notice the last edit's settling posted, if any, so that a command that posts
    /// its own notice afterwards (Add relation) can keep it in.
    pub(super) last_notes: Option<Message<ReportId>>,
    /// How much the relations and locks pin the related geometry down (degrees of
    /// freedom); refreshed with `met`.
    pub(super) freedom: Freedom,
}

impl Default for RelationState {
    fn default() -> Self {
        Self {
            window: None,
            met: Vec::new(),
            is_alt_held: false,
            policy_of_drag: None,
            shows_marks: true,
            last_notes: None,
            freedom: Freedom::default(),
        }
    }
}

impl ViewportApp {
    /// How an edit the relations refuse is treated now: by the preference, and with "break
    /// while Alt is held", by the key.
    pub(super) fn relation_policy(&self) -> ConflictPolicy {
        if let Some(policy) = self.relations.policy_of_drag {
            return policy;
        }
        match self.relation_conflicts() {
            RelationConflictSetting::Refuse => ConflictPolicy::Refuse,
            RelationConflictSetting::BreakWithKey if self.relations.is_alt_held => {
                ConflictPolicy::Break
            }
            RelationConflictSetting::BreakWithKey => ConflictPolicy::Refuse,
            RelationConflictSetting::AlwaysBreak => ConflictPolicy::Break,
        }
    }

    /// The sentence a refused edit called `label` gets, with what would let it through.
    pub(super) fn refusal_text(
        &self,
        label: &Message<StatusId>,
        refusal: &Refusal,
    ) -> Message<ReportId> {
        self.refused_text(label, refusal.can_break, refusal.text())
    }

    /// [`Self::refusal_text`] for the `reason`, `can_break` saying if breaking relations could
    /// let the edit through.
    pub(super) fn refused_text(
        &self,
        label: &Message<StatusId>,
        can_break: bool,
        reason: Message<ReportId>,
    ) -> Message<ReportId> {
        let message_id = match (can_break, self.relation_conflicts()) {
            (true, RelationConflictSetting::Refuse) => report::relations::REFUSED_SETTING_HINT,
            (true, RelationConflictSetting::BreakWithKey) => report::relations::REFUSED_ALT_HINT,
            _ => report::relations::REFUSED,
        };
        Message::new(message_id)
            .with_text("step", label.clone())
            .with_text("reason", reason)
    }

    /// Tells what settling an edit did ([`SettledEdit`]): its notes in one notice (as loud
    /// as the loudest) and each in the reports, and the block corners the relations moved,
    /// with how far in the display unit (a corner moves only when it follows and nothing
    /// smaller could give way, so it is always worth saying).
    pub(super) fn post_relation_notes(&mut self, settled: &SettledEdit) {
        let mut notes = settled.notes.clone();
        if !settled.moved_corners.is_empty() {
            let unit = self.unit_label();
            let moves: Vec<Message<ReportId>> = settled
                .moved_corners
                .iter()
                .map(|(id, metres)| {
                    Message::new(report::relations::CORNER_MOVED_BY)
                        .with("corner", id)
                        .with("distance", field_text(metres / self.metres_per_unit()))
                        .with("unit", &unit)
                })
                .collect();
            notes.push((
                Severity::Note,
                Message::new(report::relations::CORNERS_MOVED)
                    .with("n", moves.len())
                    .with_text(
                        "moves",
                        text_src::joined(moves, report::common::LIST_COMMA).expect("not empty"),
                    ),
            ));
        }
        let Some(loudest) = notes.iter().map(|(severity, _)| *severity).max() else {
            self.relations.last_notes = None;
            return;
        };
        let joined =
            diagnostics::joined_sentences(notes.iter().map(|(_, message)| message.clone()));
        let message = joined.expect("notes are not empty");
        self.messages.notices.post(loudest, message.clone());
        self.relations.last_notes = Some(message);
        for (severity, text) in notes {
            self.messages
                .reports
                .push(Report::new(severity, ReportSource::Program, text));
        }
    }

    /// Whether each relation holds, for the marks and the window (after every change).
    pub(super) fn refresh_relation_states(&mut self) {
        self.relations.met = self.document.as_ref().map_or_else(Vec::new, |document| {
            let model = &document.model;
            let scale = model_scale(model);
            model
                .settings()
                .relations
                .iter()
                .map(|relation| is_met(relation, model, scale))
                .collect()
        });
        self.relations.freedom = self
            .document
            .as_ref()
            .map_or_else(Freedom::default, |document| freedom::count(&document.model));
    }

    /// The explicitly picked points and edges a relation can take, each in pick order, and
    /// whether a point was picked before any edge (the first pick is a relation's
    /// reference).
    pub(super) fn picked_relation_elements(&self) -> (Vec<VertexId>, Vec<LineId>, bool) {
        let Some(document) = &self.document else {
            return (Vec::new(), Vec::new(), false);
        };
        let mut points = Vec::new();
        let mut edges = Vec::new();
        let mut points_first = None;
        let picks = self
            .pick
            .selection
            .in_pick_order(&[ElementKind::Point, ElementKind::Line]);
        for (kind, key) in picks {
            match (kind, key.as_slice()) {
                (ElementKind::Point, [p]) => {
                    points.push(*p);
                    points_first.get_or_insert(true);
                }
                (ElementKind::Line, [a, b]) => {
                    if let Some(id) = document.model.find_line_between(*a, *b) {
                        edges.push(id);
                        points_first.get_or_insert(false);
                    }
                }
                _ => {}
            }
        }
        (points, edges, points_first.unwrap_or(false))
    }

    /// The picked elements a lock can hold: points, edges, faces and blocks.
    fn picked_lockables(&self) -> Vec<LockedElement> {
        let Some(document) = &self.document else {
            return Vec::new();
        };
        let (points, edges, _) = self.picked_relation_elements();
        let faces = faces_of_keys(&document.model, &self.picked_face_keys());
        points
            .into_iter()
            .map(LockedElement::Point)
            .chain(edges.into_iter().map(LockedElement::Edge))
            .chain(faces.into_iter().map(|(id, _)| LockedElement::Face(id)))
            .chain(
                self.picked_block_ids()
                    .into_iter()
                    .map(LockedElement::Block),
            )
            .collect()
    }

    /// The kinds of relation the picks can have (none without a model).
    pub(super) fn applicable_relation_kinds(&self) -> Vec<RelationKind> {
        let Some(document) = &self.document else {
            return Vec::new();
        };
        let (points, edges, _) = self.picked_relation_elements();
        applicable_kinds(&document.model, &points, &edges)
    }

    /// The picked faces as point loops, in the order they were picked.
    fn picked_face_loops(&self) -> Vec<Vec<VertexId>> {
        let Some(document) = &self.document else {
            return Vec::new();
        };
        let model = &document.model;
        self.pick
            .selection
            .in_pick_order(&[ElementKind::Face])
            .into_iter()
            .filter_map(|(_, key)| {
                let (id, _) = *faces_of_keys(model, &[key]).first()?;
                Some(model.face(id)?.vertices.clone())
            })
            .collect()
    }

    /// The two picked faces as point loops, in the order they were picked (face 0 first);
    /// `None` unless exactly two faces are picked.
    fn picked_face_pair(&self) -> Option<[Vec<VertexId>; 2]> {
        let [face_0, face_1] = <[Vec<VertexId>; 2]>::try_from(self.picked_face_loops()).ok()?;
        Some([face_0, face_1])
    }

    /// The picked faces as four corners each, in pick order, for the area relations: a
    /// triangle repeats its first corner; `None` if nothing but faces is picked, or a face
    /// has another number of corners.
    fn picked_face_corners(&self) -> Option<Vec<[VertexId; 4]>> {
        let (points, edges, _) = self.picked_relation_elements();
        if !points.is_empty() || !edges.is_empty() {
            return None;
        }
        let loops = self.picked_face_loops();
        if loops.is_empty() {
            return None;
        }
        loops
            .into_iter()
            .map(|corners| match corners[..] {
                [a, b, c, d] => Some([a, b, c, d]),
                [a, b, c] => Some([a, b, c, a]),
                _ => None,
            })
            .collect()
    }

    /// The buttons the picks fit: the kinds of relation the picked points and edges can
    /// have, and the face relation of two picked faces.
    pub(super) fn applicable_relation_buttons(&self) -> Vec<RelationButton> {
        let mut buttons: Vec<RelationButton> = self
            .applicable_relation_kinds()
            .into_iter()
            .map(RelationButton::Kind)
            .collect();
        if let (Some(document), Some([face_0, face_1])) = (&self.document, self.picked_face_pair())
            && let Some((kind, _)) = face_relation_for(&document.model, &face_0, &face_1)
        {
            buttons.push(RelationButton::Faces(kind));
        }
        if let (Some(document), Some(faces)) = (&self.document, self.picked_face_corners()) {
            buttons.extend(
                applicable_face_kinds(&document.model, &faces)
                    .into_iter()
                    .map(RelationButton::Kind),
            );
        }
        buttons
    }

    /// Adds what a relation button makes: a relation between the picked points and edges,
    /// or a face relation's two edge relations.
    pub(super) fn add_relation_button(&mut self, button: RelationButton) {
        match button {
            RelationButton::Kind(kind) => self.add_relation(kind),
            RelationButton::Faces(kind) => self.add_face_relation(kind),
        }
    }

    /// Adds the face relation `kind` between the two picked faces (the first stays): its
    /// two edge relations, solved as one undo step "Add relation". Refused, with the reason,
    /// if the faces cannot have it or it contradicts the relations there are.
    fn add_face_relation(&mut self, kind: FaceRelationKind) {
        let name = RelationButton::Faces(kind).name();
        let Some(document) = &self.document else {
            return;
        };
        let model = &document.model;
        let found = self
            .picked_face_pair()
            .and_then(|[face_0, face_1]| face_relation_for(model, &face_0, &face_1))
            .filter(|(found, _)| *found == kind);
        let Some((_, relations)) = found else {
            self.messages.notices.post(
                Severity::Note,
                Message::new(report::relations::KIND_TAKES_PICK_FIRST)
                    .with("relation", name)
                    .with_text("picks", Message::new(report::relations::NO_FACE_RELATION)),
            );
            return;
        };
        let new: Vec<Relation> = relations
            .into_iter()
            .filter(|relation| !model.settings().relations.contains(relation))
            .collect();
        if new.is_empty() {
            self.messages.notices.post(
                Severity::Note,
                Message::new(report::relations::RELATION_EXISTS),
            );
            return;
        }
        let text = format!(
            "{name} ({})",
            new.iter()
                .map(|relation| describe(relation, model))
                .collect::<Vec<_>>()
                .join("; ")
        );
        let is_done = self.take_relations(Message::new(status::step::ADD_RELATION), new);
        if is_done {
            let added = Message::new(report::relations::ADDED).with("relation", text);
            let message = diagnostics::joined_sentences(
                [added].into_iter().chain(self.relations.last_notes.take()),
            );
            self.messages
                .notices
                .post(Severity::Note, message.expect("one sentence at least"));
        }
    }

    /// Adds a relation of `kind` between the picks, solving the model to it as one undo
    /// step "Add relation"; refused if it contradicts the relations there are.
    pub(super) fn add_relation(&mut self, kind: RelationKind) {
        let (mut points, edges, points_first) = self.picked_relation_elements();
        if kind.takes_faces() {
            // A face is its four corners, in loop order; the faces in pick order.
            points = self
                .picked_face_corners()
                .unwrap_or_default()
                .into_iter()
                .flatten()
                .collect();
        }
        let Some(document) = &self.document else {
            return;
        };
        let model = &document.model;
        let Some(relation) = relation_for(model, kind, &points, &edges, points_first) else {
            self.messages.notices.post(
                Severity::Note,
                Message::new(report::relations::KIND_TAKES_PICK_FIRST)
                    .with("relation", kind.label())
                    .with_text("picks", kind.takes()),
            );
            return;
        };
        if model.settings().relations.contains(&relation) {
            self.messages.notices.post(
                Severity::Note,
                Message::new(report::relations::RELATION_EXISTS),
            );
            return;
        }
        let (relation, swap_note) = oriented_for_adding(model, relation);
        let text = describe(&relation, model);
        let is_done = self.take_relations(Message::new(status::step::ADD_RELATION), vec![relation]);
        if is_done {
            let added = Message::new(report::relations::ADDED).with("relation", text);
            let message = diagnostics::joined_sentences(
                [added]
                    .into_iter()
                    .chain(swap_note)
                    .chain(self.relations.last_notes.take()),
            );
            self.messages
                .notices
                .post(Severity::Note, message.expect("one sentence at least"));
        }
    }

    /// Removes the relation at `index`, one undo step.
    pub(super) fn remove_relation(&mut self, index: usize) {
        let Some(document) = &self.document else {
            return;
        };
        let label = Message::new(status::step::REMOVE_RELATION);
        let Some(relation) = document.model.settings().relations.get(index).cloned() else {
            return;
        };
        self.take_relate(label, Relate::Remove(vec![relation]));
        if let Some(window) = &mut self.relations.window {
            window.lit = None;
            window.value_edit = None;
        }
    }

    /// Turns the roles of the relation at `index` round ([`Relation::swapped`]), one undo
    /// step "Swap relation roles"; the new followers move if it was not met. Refused (and
    /// nothing changes) if they cannot.
    pub(super) fn swap_relation(&mut self, index: usize) {
        let Some(document) = &self.document else {
            return;
        };
        let Some(swapped) = document
            .model
            .settings()
            .relations
            .get(index)
            .and_then(Relation::swapped)
        else {
            return;
        };
        let label = Message::new(status::step::SWAP_RELATION_ROLES);
        self.take_relation_change(label, RelationChange::Swap, swapped);
    }

    /// Holds the relation at `index` the other of its two ways ([`commands_to_flip`]), one
    /// undo step "Flip relation"; refused (and nothing changes) if that cannot be met.
    pub(super) fn flip_relation(&mut self, index: usize) {
        if let Some(flipped) = self.flipped_relation(index) {
            let label = Message::new(status::step::FLIP_RELATION);
            self.take_relation_change(label, RelationChange::Flip, flipped);
        }
    }

    /// Gives the fixed length or radius at `index` the value `metres`, solving the model to
    /// it; refused if that contradicts the other relations.
    pub(super) fn set_relation_value(&mut self, index: usize, metres: f64) {
        let Some(document) = &self.document else {
            return;
        };
        let Some(mut to) = document.model.settings().relations.get(index).cloned() else {
            return;
        };
        to.value = metres;
        // A typed number ends the expression.
        to.expression = None;
        self.give_relation_value(to);
    }

    /// Makes the relation with the elements of `to` that one, the same with another value.
    fn give_relation_value(&mut self, to: Relation) {
        let label = Message::new(status::step::SET_RELATION_VALUE);
        self.take_relation_change(label, RelationChange::Value, to);
    }

    /// Gives the dimension at `index` what was typed for it: a number, or an expression of
    /// variables, which it keeps. Anything else is refused with an error.
    pub(super) fn set_typed_relation(&mut self, index: usize, text: &str) {
        if text.trim().is_empty() {
            return;
        }
        match read(&self.field_variables(), text, FieldUnit::Plain) {
            Ok(FieldInput::Number(value)) => {
                let unit = self
                    .document
                    .as_ref()
                    .and_then(|d| d.model.settings().relations.get(index))
                    .map_or(mesh_model::ValueUnit::Length, |r| r.kind.value_unit());
                self.set_relation_value(index, unit.from_shown(value, self.metres_per_unit()));
            }
            Ok(FieldInput::Expression { text, .. }) => self.set_relation_expression(index, &text),
            Err(problem) => self.messages.notices.post(Severity::Error, problem),
        }
    }

    /// Gives the dimension at `index` the value of `expression` (variables, in the
    /// dictionary's units; degrees for an angle) and keeps the expression, solving the model
    /// to it; what is wrong with the expression is posted.
    pub(super) fn set_relation_expression(&mut self, index: usize, expression: &str) {
        let Some(document) = &self.document else {
            return;
        };
        let model = &document.model;
        let Some(mut to) = model.settings().relations.get(index).cloned() else {
            return;
        };
        let value = crate::editing::variables::variable_values(&model.settings().variables)
            .map_err(|(_, problem)| problem)
            .and_then(|values| foam_dict::expressions::evaluate(expression, &values))
            .map(|v| v.value());
        let value = match value {
            Ok(value) => value,
            Err(problem) => {
                self.messages.notices.post(Severity::Note, problem);
                return;
            }
        };
        to.value =
            crate::editing::variables::relation_value(to.kind, value, self.expression_factor());
        let is_expression = !foam_dict::expressions::names_in(expression).is_empty();
        to.expression = is_expression.then(|| expression.trim().to_string());
        self.give_relation_value(to);
    }

    /// Makes the relation at `index` hold again (it was not met), one undo step "Solve
    /// relation".
    pub(super) fn solve_relation(&mut self, index: usize) {
        let Some(document) = &self.document else {
            return;
        };
        match commands_to_solve(&document.model, &[index]) {
            Ok(settled) if settled.commands.is_empty() => {
                self.messages.notices.post(
                    Severity::Note,
                    Message::new(report::relations::HOLDS_ALREADY),
                );
            }
            Ok(_) => {
                let to = document.model.settings().relations[index].clone();
                let label = Message::new(status::step::SOLVE_RELATION);
                self.take_relation_change(label, RelationChange::Solve, to);
            }
            Err(refusal) => {
                let text = self.refusal_text(&Message::new(status::step::SOLVE_RELATION), &refusal);
                self.messages.notices.post(Severity::Warning, text);
            }
        }
    }

    /// Selects the elements of the relation at `index`: its edges, and its points.
    fn select_relation_elements(&mut self, index: usize) {
        let Some(document) = &self.document else {
            return;
        };
        let Some(relation) = document.model.settings().relations.get(index) else {
            return;
        };
        let edges: Vec<Vec<VertexId>> = relation
            .edges
            .iter()
            .filter_map(|id| document.model.line(*id))
            .map(|line| vec![line.start, line.end])
            .collect();
        let points = relation.points.clone();
        self.select_explicitly(ElementKind::Line, &edges);
        for point in points {
            self.pick.selection.add(ElementKind::Point, &[point]);
        }
    }

    /// Locks the picked elements with `axes` (`None`: unlocks them), one undo step.
    pub(super) fn lock_picked(&mut self, axes: Option<LockAxes>) {
        let elements = self.picked_lockables();
        if elements.is_empty() {
            self.messages.notices.post(
                Severity::Note,
                Message::new(report::relations::PICK_TO_LOCK),
            );
            return;
        }
        let (label, message_id) = match axes {
            Some(axes) if axes.is_in_place() => {
                (status::step::LOCK, report::relations::LOCKED_IN_PLACE)
            }
            Some(_) => (status::step::LOCK, report::relations::LOCKED),
            None => (status::step::UNLOCK, report::relations::UNLOCKED),
        };
        let n = Message::new(report::count::ELEMENTS).with("n", elements.len());
        let is_done = self.take_lock(Message::new(label), &elements, axes.unwrap_or_default());
        if is_done {
            self.messages.notices.post(
                Severity::Note,
                Message::new(message_id).with_text("elements", n),
            );
        }
    }

    /// Anchors (`is_anchored`) or releases the picked points, one undo step: an anchored
    /// point is one no relation moves.
    pub(super) fn anchor_picked(&mut self, is_anchored: bool) {
        let (points, _, _) = self.picked_relation_elements();
        let Some(document) = &self.document else {
            return;
        };
        let points = points.into_iter().collect();
        let commands = commands_to_set_anchored(&document.model, &points, is_anchored);
        let (done_id, nothing_id) = if is_anchored {
            (
                report::relations::ANCHORED,
                report::relations::NOTHING_TO_ANCHOR,
            )
        } else {
            (
                report::relations::RELEASED,
                report::relations::NOTHING_TO_RELEASE,
            )
        };
        if commands.is_empty() {
            self.messages
                .notices
                .post(Severity::Note, Message::new(nothing_id));
            return;
        }
        let n = Message::new(report::count::POINTS).with("n", commands.len());
        let is_done = self.take_anchors(points, is_anchored);
        if is_done {
            self.messages
                .notices
                .post(Severity::Note, Message::new(done_id).with_text("points", n));
        }
    }

    /// Mesh > Relations > Lock in place.
    pub(super) fn lock_picked_in_place(&mut self) {
        self.lock_picked(Some(LockAxes::IN_PLACE));
    }

    /// Mesh > Relations > Unlock.
    pub(super) fn unlock_picked(&mut self) {
        self.lock_picked(None);
    }
}

/// The id of the Flip button's hint: which of its two ways the relation holds now, and the other.
pub(super) fn flip_hint_id(relation: &Relation) -> HelpId {
    match (relation.kind, relation.is_flipped) {
        (RelationKind::Tangent, false) => help::relations::FLIP_TANGENT_SMOOTH,
        (RelationKind::Tangent, true) => help::relations::FLIP_TANGENT_CUSP,
        (_, false) => help::relations::FLIP_START_TO_START,
        (_, true) => help::relations::FLIP_START_TO_END,
    }
}

/// The degrees of freedom of the related geometry in a few words: "Fully defined", or
/// "Degrees of freedom: 4 free".
fn freedom_summary(freedom: &Freedom) -> String {
    let message = if freedom.total_free == 0 {
        Message::new(status::relations::SUMMARY_FULLY_DEFINED)
    } else {
        Message::new(status::relations::SUMMARY_FREE).with("n_free", freedom.total_free)
    };
    message.resolve()
}

/// How free `relation`'s followers are, in words: `follows: 4 free`, one state per follower.
fn followers_state(relation: &Relation, freedom: &Freedom) -> Option<String> {
    let states: Vec<String> = relation
        .followers()
        .iter()
        .filter_map(|element| freedom.elements.get(element))
        .map(|definition| definition.text())
        .collect();
    (!states.is_empty()).then(|| {
        Message::new(status::relations::FOLLOWS)
            .with_text(
                "states",
                text_src::joined_names(&states, report::common::LIST_COMMA).expect("not empty"),
            )
            .resolve()
    })
}

/// The unit written after a value of `unit` (with its space): the display unit `length_unit`
/// for a length, squared for an area, `°` for an angle, nothing for a ratio.
pub(super) fn value_unit_text(unit: mesh_model::ValueUnit, length_unit: &str) -> String {
    match unit {
        mesh_model::ValueUnit::Length => format!(" {length_unit}"),
        mesh_model::ValueUnit::Area => format!(" {length_unit}²"),
        mesh_model::ValueUnit::Angle => "°".to_string(),
        mesh_model::ValueUnit::Ratio => String::new(),
    }
}

/// What a relation's number is, in front of its field: "length", "radius", "x =".
pub(super) fn value_name(kind: RelationKind) -> String {
    let word = |label: LabelId| text_src::label(label).to_string();
    match kind {
        RelationKind::FixedLength => word(labels::relations::VALUE_LENGTH),
        RelationKind::FixedRadius => word(labels::relations::VALUE_RADIUS),
        RelationKind::SymmetricAboutPlane(axis) => format!("{} =", axis.label().to_lowercase()),
        RelationKind::Distance => word(labels::relations::VALUE_DISTANCE),
        RelationKind::DistanceAlong(axis) => format!("Δ{}", axis.label().to_lowercase()),
        RelationKind::Angle => word(labels::relations::VALUE_ANGLE),
        RelationKind::FixedArea => word(labels::relations::VALUE_AREA),
        RelationKind::LengthRatio | RelationKind::AreaRatio => word(labels::relations::VALUE_RATIO),
        _ => String::new(),
    }
}
