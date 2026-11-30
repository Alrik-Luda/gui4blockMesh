//! Relations and locks in the app: adding and removing them, the Relations
//! window, locking, the conflict policy with its `Alt` key, and the marks drawn on edges.
//!
//! The rules themselves live in [`crate::editing::relations`]; every edit already passes
//! through them in [`ViewportApp::apply_edit`]. This file is the furniture around them:
//!
//! - **Adding**: pick edges (and points), then the edge's right-click menu > Add relation, or
//!   the Relations window (Mesh > Relations > Relations and locks…), whose Add sections list
//!   every kind by what it acts on (points, edges, arcs, faces, blocks), greyed out until
//!   the picks fit (the edge menu has the same levels). A fixed length or radius starts at the edge's own; the window
//!   changes it. Adding is refused when it would contradict the relations there are.
//! - **Locks**: Mesh > Relations > Lock in place (the simple way), or the window's lock row
//!   with a box per axis to keep and per axis not to turn about (the advanced way, for all
//!   picked elements at once). Unlock takes the picked elements' locks away.
//! - **Conflicts**: the preference "Edits that conflict with relations" decides; with "break
//!   while Alt is held", the key is read each frame, so it works for drags and for the
//!   Apply buttons of the windows alike.
//! - **Marks**: each relation shows a small badge on each of its edges (`∥`, `⊥`, `=`, the
//!   axis letter, …), a lock a padlock; unmet relations wear a red rim, the one picked in
//!   the window a yellow one, and hovering a badge says what it is. View > Relation marks
//!   hides them.

use std::collections::BTreeMap;

use glam::DVec3;
use mesh_model::relations::freedom::{self, Freedom};
use mesh_model::relations::measure::{is_met, model_scale, shared_point};
use mesh_model::{
    Axis, BlockMeshModel, LineId, LockAxes, LockedElement, RelatedElement, Relation, RelationKind,
    VertexId, points_along,
};
use project_storage::RelationConflictSetting;

use super::ViewportApp;
use super::tool_dialog::{field_text, parse_field};
use crate::editing::patches::faces_of_keys;
use crate::editing::relations::{
    ConflictPolicy, Refusal, SettledEdit, applicable_kinds, command_to_change_relations,
    commands_to_flip, commands_to_set_anchored, commands_to_solve, describe, locked_element_text,
    oriented_for_adding, relation_for,
};
use crate::selection::ElementKind;
use crate::viewport::camera::CameraState;
use crate::viewport::gizmos::axes::axis_colour;
use crate::viewport::panes::PaneId;
use crate::viewport::scene::SELECTION_COLOUR;
use crate::viewport::screen_position;
use diagnostics::{Report, ReportSource, Severity, count_text};

/// The height of a mark's badge on screen, in points (times the gizmo size).
const MARK_SIZE_PX: f32 = 15.0;
/// How far the first badge of an edge sits from the edge, in points (times the gizmo size).
const MARK_OFFSET_PX: f32 = 12.0;
/// The rim of a badge whose relation is not met.
const UNMET_COLOUR: egui::Color32 = egui::Color32::from_rgb(235, 80, 60);

/// The Add sections of the Relations window and the edge menu, by what the relation acts
/// on; a kind that acts on more than one sits in each. Faces and blocks have no relations
/// yet (they can be locked).
pub(super) const RELATION_CATEGORIES: [(&str, &[RelationKind]); 5] = [
    (
        "Points",
        &[
            RelationKind::Midpoint,
            RelationKind::Coincident,
            RelationKind::Concentric,
            RelationKind::SymmetricAboutPlane(Axis::X),
            RelationKind::SymmetricAboutPlane(Axis::Y),
            RelationKind::SymmetricAboutPlane(Axis::Z),
            RelationKind::SymmetricAboutEdge,
        ],
    ),
    (
        "Edges",
        &[
            RelationKind::AlongAxis(Axis::X),
            RelationKind::AlongAxis(Axis::Y),
            RelationKind::AlongAxis(Axis::Z),
            RelationKind::ParallelToPlane(Axis::Z),
            RelationKind::ParallelToPlane(Axis::X),
            RelationKind::ParallelToPlane(Axis::Y),
            RelationKind::Parallel,
            RelationKind::Perpendicular,
            RelationKind::Collinear,
            RelationKind::EqualLength,
            RelationKind::FixedLength,
            RelationKind::Tangent,
            RelationKind::SymmetricAboutPlane(Axis::X),
            RelationKind::SymmetricAboutPlane(Axis::Y),
            RelationKind::SymmetricAboutPlane(Axis::Z),
            RelationKind::SymmetricAboutEdge,
        ],
    ),
    (
        "Arcs",
        &[
            RelationKind::EqualRadius,
            RelationKind::FixedRadius,
            RelationKind::Concentric,
            RelationKind::Coradial,
            RelationKind::Tangent,
        ],
    ),
    ("Faces", &[]),
    ("Blocks", &[]),
];

/// The relation buttons of the Add sections, one collapsible level per category: every kind
/// is shown, greyed out until the picks fit it (`applicable`); the kind clicked, if any.
pub(super) fn relation_kind_buttons(
    ui: &mut egui::Ui,
    id_salt: &str,
    applicable: &[RelationKind],
) -> Option<RelationKind> {
    let mut clicked = None;
    for (category, kinds) in RELATION_CATEGORIES {
        let fitting = kinds.iter().filter(|k| applicable.contains(k)).count();
        let title = if kinds.is_empty() {
            category.to_string()
        } else {
            format!("{category} ({fitting} of {} fit the picks)", kinds.len())
        };
        egui::CollapsingHeader::new(title)
            .id_salt((id_salt, category))
            .default_open(!kinds.is_empty())
            .show(ui, |ui| {
                if kinds.is_empty() {
                    ui.label(egui::RichText::new("No relations yet; they can be locked.").weak());
                }
                ui.horizontal_wrapped(|ui| {
                    for kind in kinds {
                        let takes = format!("Takes {}.", kind.takes());
                        let button = ui
                            .add_enabled(applicable.contains(kind), egui::Button::new(kind.label()))
                            .on_hover_text(&takes)
                            .on_disabled_hover_text(&takes);
                        if button.clicked() {
                            clicked = Some(*kind);
                        }
                    }
                });
            });
    }
    clicked
}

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
    /// True to draw the marks on edges (View > Relation marks).
    pub(super) shows_marks: bool,
    /// The notice the last edit's settling posted, if any, so that a command that posts
    /// its own notice afterwards (Add relation) can keep it in.
    pub(super) last_notes: Option<String>,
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
            shows_marks: true,
            last_notes: None,
            freedom: Freedom::default(),
        }
    }
}

/// The Relations window's own state.
#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct RelationsWindow {
    /// The relation picked in the list, lit in the view.
    pub(super) lit: Option<usize>,
    /// The value being typed for a fixed length or radius: the relation and the text.
    value_edit: Option<(usize, String)>,
    /// The axes the window's Lock button applies to the picked elements.
    lock_draft: LockAxes,
}

/// What was clicked in the Relations window.
#[derive(Clone, Copy, Debug, PartialEq)]
enum WindowChoice {
    Add(RelationKind),
    Light(usize),
    Select(usize),
    Remove(usize),
    Swap(usize),
    Flip(usize),
    Solve(usize),
    SetValue(usize, f64),
    LockInPlace,
    LockDraft,
    Unlock,
    UnlockOne(LockedElement),
    Anchor,
    Release,
}

/// A badge on an edge or element.
#[derive(Clone, Debug)]
struct Mark {
    /// What it shows.
    glyph: Glyph,
    /// What hovering it says.
    text: String,
    /// False for an unmet relation (red rim).
    is_met: bool,
    /// True for the relation picked in the window (yellow rim).
    is_lit: bool,
    /// What the element under the badge does in its relation, if one role fits it: a bar
    /// left of the badge for the reference, an arrowhead right of it for a follower.
    role: Option<Role>,
}

/// An element's part in a relation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Role {
    /// It stays.
    Reference,
    /// It moves to meet the relation.
    Follower,
}

/// The badges of a model by where they go: the rows on edges, and single badges at points
/// (the middle of a locked point, face or block).
type PlacedMarks = (BTreeMap<LineId, Vec<Mark>>, Vec<(DVec3, Mark)>);

/// What a badge shows.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Glyph {
    Relation(RelationKind),
    Padlock,
    Anchor,
}

impl ViewportApp {
    /// How an edit the relations refuse is treated now: by the preference, and with "break
    /// while Alt is held", by the key.
    pub(super) fn relation_policy(&self) -> ConflictPolicy {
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
    pub(super) fn refusal_text(&self, label: &str, refusal: &Refusal) -> String {
        let hint = match (refusal.can_break, self.relation_conflicts()) {
            (true, RelationConflictSetting::Refuse) => {
                " (Preferences > Editing can let Alt break relations.)"
            }
            (true, RelationConflictSetting::BreakWithKey) => " Hold Alt to break them.",
            _ => "",
        };
        format!("{label} was refused: {}{hint}", refusal.text())
    }

    /// Tells what settling an edit did ([`SettledEdit`]): its notes in one notice (as loud
    /// as the loudest) and each in the reports, and the block corners the relations moved,
    /// with how far in the display unit (a corner moves only when it follows and nothing
    /// smaller could give way, so it is always worth saying).
    pub(super) fn post_relation_notes(&mut self, settled: &SettledEdit) {
        let mut notes = settled.notes.clone();
        if !settled.moved_corners.is_empty() {
            let unit = self.unit_label();
            let moves: Vec<String> = settled
                .moved_corners
                .iter()
                .map(|(id, metres)| {
                    format!(
                        "{id} by {} {unit}",
                        field_text(metres / self.metres_per_unit())
                    )
                })
                .collect();
            notes.push((
                Severity::Note,
                format!(
                    "The relations moved block {} {}.",
                    if moves.len() == 1 {
                        "corner"
                    } else {
                        "corners"
                    },
                    moves.join(", ")
                ),
            ));
        }
        let Some(loudest) = notes.iter().map(|(severity, _)| *severity).max() else {
            self.relations.last_notes = None;
            return;
        };
        let texts: Vec<&str> = notes.iter().map(|(_, text)| text.as_str()).collect();
        let text = texts.join(" ");
        self.notices.post(loudest, text.clone());
        self.relations.last_notes = Some(text);
        for (severity, text) in notes {
            self.reports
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

    /// Adds a relation of `kind` between the picks, solving the model to it as one undo
    /// step "Add relation"; refused if it contradicts the relations there are.
    pub(super) fn add_relation(&mut self, kind: RelationKind) {
        let (points, edges, points_first) = self.picked_relation_elements();
        let Some(document) = &self.document else {
            return;
        };
        let model = &document.model;
        let Some(relation) = relation_for(model, kind, &points, &edges, points_first) else {
            self.notices.post(
                Severity::Note,
                format!("{} takes {}: pick those first.", kind.label(), kind.takes()),
            );
            return;
        };
        if model.settings().relations.contains(&relation) {
            self.notices.post(
                Severity::Note,
                "That relation is there already.".to_string(),
            );
            return;
        }
        let (relation, swap_note) = oriented_for_adding(model, relation);
        let text = describe(&relation, model);
        let command = command_to_change_relations(model, |relations, _| relations.push(relation));
        if self.apply_edit_with_policy("Add relation", vec![command], ConflictPolicy::Refuse) {
            let more: String = swap_note
                .into_iter()
                .chain(self.relations.last_notes.take())
                .map(|note| format!(" {note}"))
                .collect();
            self.notices
                .post(Severity::Note, format!("Added the relation {text}.{more}"));
        }
    }

    /// Removes the relation at `index`, one undo step.
    fn remove_relation(&mut self, index: usize) {
        let Some(document) = &self.document else {
            return;
        };
        let command = command_to_change_relations(&document.model, |relations, _| {
            if index < relations.len() {
                relations.remove(index);
            }
        });
        self.apply_edit("Remove relation", vec![command]);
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
        let command = command_to_change_relations(&document.model, |relations, _| {
            relations[index] = swapped;
        });
        self.apply_edit_with_policy("Swap relation roles", vec![command], ConflictPolicy::Refuse);
    }

    /// Holds the relation at `index` the other of its two ways ([`commands_to_flip`]), one
    /// undo step "Flip relation"; refused (and nothing changes) if that cannot be met.
    pub(super) fn flip_relation(&mut self, index: usize) {
        let Some(commands) = self
            .document
            .as_ref()
            .and_then(|document| commands_to_flip(&document.model, index))
        else {
            return;
        };
        self.apply_edit_with_policy("Flip relation", commands, ConflictPolicy::Refuse);
    }

    /// Gives the fixed length or radius at `index` the value `metres`, solving the model to
    /// it; refused if that contradicts the other relations.
    fn set_relation_value(&mut self, index: usize, metres: f64) {
        let Some(document) = &self.document else {
            return;
        };
        let command = command_to_change_relations(&document.model, |relations, _| {
            if let Some(relation) = relations.get_mut(index) {
                relation.value = metres;
            }
        });
        self.apply_edit_with_policy("Set relation value", vec![command], ConflictPolicy::Refuse);
    }

    /// Makes the relation at `index` hold again (it was not met), one undo step "Solve
    /// relation".
    pub(super) fn solve_relation(&mut self, index: usize) {
        let Some(document) = &self.document else {
            return;
        };
        match commands_to_solve(&document.model, &[index]) {
            Ok(settled) if settled.commands.is_empty() => {
                self.notices
                    .post(Severity::Note, "It holds already.".to_string());
            }
            Ok(settled) => {
                self.apply_edit_with_policy(
                    "Solve relation",
                    settled.commands,
                    ConflictPolicy::Refuse,
                );
            }
            Err(refusal) => {
                let text = self.refusal_text("Solve relation", &refusal);
                self.notices.post(Severity::Warning, text);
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
            self.selection.add(ElementKind::Point, &[point]);
        }
    }

    /// Locks the picked elements with `axes` (`None`: unlocks them), one undo step.
    pub(super) fn lock_picked(&mut self, axes: Option<LockAxes>) {
        let elements = self.picked_lockables();
        let Some(document) = &self.document else {
            return;
        };
        if elements.is_empty() {
            self.notices.post(
                Severity::Note,
                "Pick the points, edges, faces or blocks to lock first.".to_string(),
            );
            return;
        }
        let command = command_to_change_relations(&document.model, |_, locks| {
            for element in &elements {
                match axes.map(|a| a.fitted_to(*element)) {
                    Some(fitted) if !fitted.is_free() => {
                        locks.insert(*element, fitted);
                    }
                    _ => {
                        locks.remove(element);
                    }
                }
            }
        });
        let (label, verb) = match axes {
            Some(axes) if axes.is_in_place() => ("Lock", "Locked in place"),
            Some(_) => ("Lock", "Locked"),
            None => ("Unlock", "Unlocked"),
        };
        let what = count_text(elements.len(), "element", "elements");
        if self.apply_edit(label, vec![command]) {
            self.notices
                .post(Severity::Note, format!("{verb}: {what}."));
        }
    }

    /// Anchors (`is_anchored`) or releases the picked points, one undo step: an anchored
    /// point is one no relation moves.
    pub(super) fn anchor_picked(&mut self, is_anchored: bool) {
        let (points, _, _) = self.picked_relation_elements();
        let Some(document) = &self.document else {
            return;
        };
        let commands =
            commands_to_set_anchored(&document.model, &points.into_iter().collect(), is_anchored);
        let (label, verb, nothing) = if is_anchored {
            (
                "Anchor",
                "Anchored",
                "Pick points that are not anchored yet first.",
            )
        } else {
            ("Release anchors", "Released", "Pick anchored points first.")
        };
        if commands.is_empty() {
            self.notices.post(Severity::Note, nothing.to_string());
            return;
        }
        let what = count_text(commands.len(), "point", "points");
        if self.apply_edit(label, commands) {
            self.notices
                .post(Severity::Note, format!("{verb}: {what}."));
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

    /// Mesh > Relations > Relations and locks…: opens the window, or closes it.
    pub(super) fn toggle_relations_window(&mut self) {
        self.relations.window = match self.relations.window.take() {
            Some(_) => None,
            None => {
                let draft = self
                    .picked_lockables()
                    .first()
                    .and_then(|element| {
                        let model = &self.document.as_ref()?.model;
                        model.settings().locks.get(element).copied()
                    })
                    .unwrap_or(LockAxes::IN_PLACE);
                Some(RelationsWindow {
                    lock_draft: draft,
                    ..RelationsWindow::default()
                })
            }
        };
    }

    /// The Relations window: adding for the picks, locking, and the list of what there is.
    pub(super) fn show_relations_window(&mut self, ctx: &egui::Context) {
        let factor = self.metres_per_unit();
        let unit = self.unit_label();
        let kinds = self.applicable_relation_kinds();
        let lockables = self.picked_lockables();
        let has_points = !self.picked_relation_elements().0.is_empty();
        let (Some(window), Some(document)) = (&mut self.relations.window, &self.document) else {
            return;
        };
        let model = &document.model;
        let settings = model.settings();
        let met = &self.relations.met;
        let freedom = &self.relations.freedom;
        let mut choice = None;
        let mut is_open = true;
        egui::Window::new("Relations and locks")
            .id(egui::Id::new("relations_window"))
            .open(&mut is_open)
            .collapsible(true)
            .resizable(true)
            .default_width(420.0)
            .anchor(egui::Align2::RIGHT_BOTTOM, egui::vec2(-16.0, -16.0))
            .show(ctx, |ui| {
                ui.heading("Add for the picks");
                ui.label(
                    egui::RichText::new(
                        "Greyed out until the picks fit; hover a button for what it takes.",
                    )
                    .small()
                    .weak(),
                );
                if let Some(kind) = relation_kind_buttons(ui, "relations_window", &kinds) {
                    choice = Some(WindowChoice::Add(kind));
                }
                ui.separator();
                ui.heading("Lock the picks");
                ui.label(
                    egui::RichText::new(format!(
                        "{} picked. A point keeps the coordinates ticked; an edge, face or \
                         block also keeps the directions of its edges seen along the axes \
                         ticked under \"turns\".",
                        count_text(lockables.len(), "element", "elements")
                    ))
                    .small()
                    .weak(),
                );
                ui.horizontal(|ui| {
                    ui.label("Keeps");
                    for axis in Axis::ALL {
                        ui.checkbox(
                            &mut window.lock_draft.translation[axis.index()],
                            axis.label().to_lowercase(),
                        );
                    }
                    ui.separator();
                    ui.label("turns not about");
                    for axis in Axis::ALL {
                        ui.checkbox(
                            &mut window.lock_draft.rotation[axis.index()],
                            axis.label().to_lowercase(),
                        );
                    }
                });
                ui.horizontal(|ui| {
                    let has_picks = !lockables.is_empty();
                    if ui
                        .add_enabled(has_picks, egui::Button::new("Lock as ticked"))
                        .clicked()
                    {
                        choice = Some(WindowChoice::LockDraft);
                    }
                    if ui
                        .add_enabled(has_picks, egui::Button::new("Lock in place"))
                        .clicked()
                    {
                        choice = Some(WindowChoice::LockInPlace);
                    }
                    if ui
                        .add_enabled(has_picks, egui::Button::new("Unlock"))
                        .clicked()
                    {
                        choice = Some(WindowChoice::Unlock);
                    }
                });
                ui.horizontal(|ui| {
                    if ui
                        .add_enabled(has_points, egui::Button::new("Anchor points"))
                        .on_hover_text("No relation moves an anchored point; only you do.")
                        .clicked()
                    {
                        choice = Some(WindowChoice::Anchor);
                    }
                    if ui
                        .add_enabled(has_points, egui::Button::new("Release anchors"))
                        .clicked()
                    {
                        choice = Some(WindowChoice::Release);
                    }
                    ui.label(format!(
                        "{} anchored",
                        count_text(model.iter_anchored().count(), "point", "points")
                    ));
                });
                ui.separator();
                ui.heading(format!("Relations ({})", settings.relations.len()));
                if !settings.relations.is_empty() {
                    ui.horizontal_wrapped(|ui| {
                        ui.label(freedom_summary(freedom));
                        if freedom.n_redundant() > 0 {
                            ui.colored_label(
                                UNMET_COLOUR,
                                format!(
                                    "{} over-defined",
                                    count_text(freedom.n_redundant(), "relation", "relations")
                                ),
                            );
                        }
                    })
                    .response
                    .on_hover_text(
                        "Free directions the related points and arc points can still move in \
                         without breaking a relation or lock. Fully defined takes a chain of \
                         relations back to a lock or an anchored point.",
                    );
                }
                egui::ScrollArea::vertical()
                    .id_salt("relation_list")
                    .max_height(260.0)
                    .show(ui, |ui| {
                        for (index, relation) in settings.relations.iter().enumerate() {
                            let holds = met.get(index).copied().unwrap_or(true);
                            ui.horizontal(|ui| {
                                let text = describe(relation, model);
                                if ui
                                    .selectable_label(window.lit == Some(index), text)
                                    .clicked()
                                {
                                    choice = Some(WindowChoice::Light(index));
                                }
                                if freedom.redundant.get(index).copied().unwrap_or(false) {
                                    ui.colored_label(UNMET_COLOUR, "over-defined")
                                        .on_hover_text(
                                            "It says nothing the relations and locks above it \
                                             do not already say; remove it or one of them.",
                                        );
                                } else if let Some(state) = followers_state(relation, freedom) {
                                    ui.label(egui::RichText::new(state).small().weak())
                                        .on_hover_text("How free its followers still are");
                                }
                                if holds {
                                    ui.label(egui::RichText::new("met").small().weak());
                                } else {
                                    ui.colored_label(UNMET_COLOUR, "not met");
                                    if ui.small_button("Solve").clicked() {
                                        choice = Some(WindowChoice::Solve(index));
                                    }
                                }
                                if ui.small_button("Select").clicked() {
                                    choice = Some(WindowChoice::Select(index));
                                }
                                if relation.swapped().is_some()
                                    && ui
                                        .small_button("Swap")
                                        .on_hover_text(
                                            "Turn the roles round: the first follower stays, \
                                             the reference follows",
                                        )
                                        .clicked()
                                {
                                    choice = Some(WindowChoice::Swap(index));
                                }
                                if relation.can_flip()
                                    && ui
                                        .small_button("Flip")
                                        .on_hover_text(flip_hint(relation))
                                        .clicked()
                                {
                                    choice = Some(WindowChoice::Flip(index));
                                }
                                if ui.small_button("Remove").clicked() {
                                    choice = Some(WindowChoice::Remove(index));
                                }
                            });
                            if relation.kind.has_value() {
                                ui.horizontal(|ui| {
                                    ui.add_space(16.0);
                                    ui.label(value_name(relation.kind));
                                    let mut text = match &window.value_edit {
                                        Some((i, text)) if *i == index => text.clone(),
                                        _ => field_text(relation.value / factor),
                                    };
                                    let response = ui.add(
                                        egui::TextEdit::singleline(&mut text).desired_width(90.0),
                                    );
                                    ui.label(&unit);
                                    if response.changed() {
                                        window.value_edit = Some((index, text.clone()));
                                    }
                                    let is_entered = response.lost_focus()
                                        && ui.input(|i| i.key_pressed(egui::Key::Enter));
                                    if (ui.small_button("Set").clicked() || is_entered)
                                        && let Some(value) = parse_field(&text)
                                    {
                                        choice =
                                            Some(WindowChoice::SetValue(index, value * factor));
                                    }
                                });
                            }
                        }
                        if settings.relations.is_empty() {
                            ui.label(egui::RichText::new("None yet.").weak());
                        }
                    });
                ui.separator();
                ui.heading(format!("Locks ({})", settings.locks.len()));
                for (element, axes) in &settings.locks {
                    ui.horizontal(|ui| {
                        ui.label(format!(
                            "{}: {}",
                            locked_element_text(*element, model),
                            if axes.is_in_place() {
                                "in place".to_string()
                            } else {
                                axes.text()
                            }
                        ));
                        if ui.small_button("Unlock").clicked() {
                            choice = Some(WindowChoice::UnlockOne(*element));
                        }
                    });
                }
            });
        if !is_open {
            self.relations.window = None;
        }
        let Some(choice) = choice else {
            return;
        };
        match choice {
            WindowChoice::Add(kind) => self.add_relation(kind),
            WindowChoice::Light(index) => {
                if let Some(window) = &mut self.relations.window {
                    window.lit = (window.lit != Some(index)).then_some(index);
                }
            }
            WindowChoice::Select(index) => self.select_relation_elements(index),
            WindowChoice::Remove(index) => self.remove_relation(index),
            WindowChoice::Swap(index) => self.swap_relation(index),
            WindowChoice::Flip(index) => self.flip_relation(index),
            WindowChoice::Solve(index) => self.solve_relation(index),
            WindowChoice::SetValue(index, metres) => {
                if let Some(window) = &mut self.relations.window {
                    window.value_edit = None;
                }
                self.set_relation_value(index, metres);
            }
            WindowChoice::LockInPlace => self.lock_picked_in_place(),
            WindowChoice::LockDraft => {
                let draft = self.relations.window.as_ref().map(|w| w.lock_draft);
                self.lock_picked(draft);
            }
            WindowChoice::Unlock => self.unlock_picked(),
            WindowChoice::Anchor => self.anchor_picked(true),
            WindowChoice::Release => self.anchor_picked(false),
            WindowChoice::UnlockOne(element) => {
                if let Some(document) = &self.document {
                    let command = command_to_change_relations(&document.model, |_, locks| {
                        locks.remove(&element);
                    });
                    self.apply_edit("Unlock", vec![command]);
                }
            }
        }
    }

    /// The badges for every edge and lock, by where they go: per edge, the relations on it
    /// and its lock; per point, face or block, its lock.
    fn relation_marks(&self, model: &BlockMeshModel) -> PlacedMarks {
        let settings = model.settings();
        let lit = self.relations.window.as_ref().and_then(|w| w.lit);
        let mut on_edges: BTreeMap<LineId, Vec<Mark>> = BTreeMap::new();
        let mut elsewhere = Vec::new();
        let position = |id: VertexId| model.vertex(id).map(|v| v.world_position);
        for (index, relation) in settings.relations.iter().enumerate() {
            let mark = Mark {
                glyph: Glyph::Relation(relation.kind),
                text: relation_mark_text(
                    relation,
                    model,
                    self.metres_per_unit(),
                    &self.unit_label(),
                ),
                is_met: self.relations.met.get(index).copied().unwrap_or(true),
                is_lit: lit == Some(index),
                role: None,
            };
            // A tangent is about one point, where its edges meet: its mark sits there.
            if let (RelationKind::Tangent, [one, other]) = (relation.kind, &relation.edges[..])
                && let Some(at) = shared_point(model, *one, *other).and_then(position)
            {
                elsewhere.push((at, mark));
                continue;
            }
            let references = relation.references();
            let freedom = &self.relations.freedom;
            let with_role = |element: RelatedElement| -> Mark {
                let mut mark = mark.clone();
                if references.contains(&element) {
                    mark.role = Some(Role::Reference);
                    mark.text.push_str(": it stays");
                } else {
                    mark.role = Some(Role::Follower);
                    mark.text.push_str(": it follows");
                    if let Some(definition) = freedom.elements.get(&element) {
                        mark.text.push_str(&format!(", {}", definition.text()));
                    }
                }
                mark
            };
            for edge in &relation.edges {
                on_edges
                    .entry(*edge)
                    .or_default()
                    .push(with_role(RelatedElement::Edge(*edge)));
            }
            // A centre point and symmetric points carry the mark too; a midpoint or a
            // coincident point sits on its edge, whose mark says enough.
            if matches!(
                relation.kind,
                RelationKind::Concentric
                    | RelationKind::SymmetricAboutPlane(_)
                    | RelationKind::SymmetricAboutEdge
            ) {
                for point in &relation.points {
                    if let Some(at) = position(*point) {
                        elsewhere.push((at, with_role(RelatedElement::Point(*point))));
                    }
                }
            }
        }
        let centre = |points: &[VertexId]| -> Option<DVec3> {
            let found: Vec<DVec3> = points.iter().filter_map(|p| position(*p)).collect();
            (!found.is_empty()).then(|| found.iter().sum::<DVec3>() / found.len() as f64)
        };
        for (element, axes) in &settings.locks {
            let mark = Mark {
                glyph: Glyph::Padlock,
                text: format!(
                    "Locked {}: {}",
                    locked_element_text(*element, model),
                    if axes.is_in_place() {
                        "in place".to_string()
                    } else {
                        axes.text()
                    }
                ),
                is_met: true,
                is_lit: false,
                role: None,
            };
            match element {
                LockedElement::Edge(id) => on_edges.entry(*id).or_default().push(mark),
                other => {
                    if let Some(at) = centre(&other.points(model)) {
                        elsewhere.push((at, mark));
                    }
                }
            }
        }
        for (_, vertex) in model.iter_anchored() {
            elsewhere.push((
                vertex.world_position,
                Mark {
                    glyph: Glyph::Anchor,
                    text: "Anchored: no relation moves this point".to_string(),
                    is_met: true,
                    is_lit: false,
                    role: None,
                },
            ));
        }
        (on_edges, elsewhere)
    }

    /// Draws the marks of the relations and locks in `pane` (drawn in `rect` with
    /// `camera`); the text of the badge under the pointer, if any, for a tooltip.
    pub(super) fn draw_relation_marks(
        &self,
        pane: PaneId,
        painter: &egui::Painter,
        camera: &CameraState,
        rect: egui::Rect,
    ) -> Option<String> {
        if !self.relations.shows_marks {
            return None;
        }
        let model = &self.document.as_ref()?.model;
        if model.settings().relations.is_empty()
            && model.settings().locks.is_empty()
            && model.iter_anchored().next().is_none()
        {
            return None;
        }
        let pointer = self
            .pointer_in_pane
            .filter(|(in_pane, _)| *in_pane == pane)
            .map(|(_, at)| at);
        let size = MARK_SIZE_PX * self.gizmo_scale();
        let screen = |at: DVec3| screen_position(camera, rect, at);
        let mut hovered = None;
        let mut place_row = |marks: &[Mark], anchor: egui::Pos2, along: egui::Vec2| {
            let mut at = anchor;
            for mark in marks {
                let width = glyph_width(mark.glyph, size);
                let badge = egui::Rect::from_center_size(at, egui::vec2(width, size));
                paint_badge(painter, badge, mark);
                if pointer.is_some_and(|p| badge.contains(p)) {
                    hovered = Some(mark.text.clone());
                }
                at += along * (width + 3.0);
            }
        };
        let (on_edges, elsewhere) = self.relation_marks(model);
        for (id, marks) in &on_edges {
            let Some(line) = model.line(*id) else {
                continue;
            };
            let (Some(start), Some(end)) = (
                model.vertex(line.start).map(|v| v.world_position),
                model.vertex(line.end).map(|v| v.world_position),
            ) else {
                continue;
            };
            let middle = points_along(start, end, &line.shape, 1)[0];
            let (Some(a), Some(b), Some(m)) = (screen(start), screen(end), screen(middle)) else {
                continue;
            };
            let along = (b - a).normalized();
            let along = if along.x < 0.0 { -along } else { along };
            // Off the edge, on its upper side on screen, so the badges never sit on it.
            let mut across = egui::vec2(along.y, -along.x);
            if across.y > 0.0 {
                across = -across;
            }
            let offset = MARK_OFFSET_PX * self.gizmo_scale();
            let total: f32 = marks.iter().map(|m| glyph_width(m.glyph, size) + 3.0).sum();
            let first = m + across * offset
                - along * (total / 2.0 - glyph_width(marks[0].glyph, size) / 2.0);
            place_row(marks, first, along);
        }
        for (at, mark) in &elsewhere {
            if let Some(point) = screen(*at) {
                let offset = egui::vec2(MARK_OFFSET_PX, -MARK_OFFSET_PX) * self.gizmo_scale();
                place_row(
                    std::slice::from_ref(mark),
                    point + offset,
                    egui::vec2(1.0, 0.0),
                );
            }
        }
        hovered
    }
}

/// The degrees of freedom of the related geometry in a few words: "Fully defined", or
/// "Degrees of freedom: 4 free".
/// The Flip button's hint: which of its two ways the relation holds now, and the other.
fn flip_hint(relation: &Relation) -> &'static str {
    match (relation.kind, relation.is_flipped) {
        (RelationKind::Tangent, false) => {
            "Now smooth: the curve carries on through the point. Flip: it turns back there \
             (a cusp)"
        }
        (RelationKind::Tangent, true) => {
            "Now a cusp: both edges leave the point the same way. Flip: smooth through it"
        }
        (_, false) => "Now start pairs with start. Flip: start pairs with end",
        (_, true) => "Now start pairs with end. Flip: start pairs with start",
    }
}

fn freedom_summary(freedom: &Freedom) -> String {
    if freedom.total_free == 0 {
        "Fully defined".to_string()
    } else {
        format!("Degrees of freedom: {} free", freedom.total_free)
    }
}

/// How free `relation`'s followers are, in words: `follows: 4 free`, one state per follower.
fn followers_state(relation: &Relation, freedom: &Freedom) -> Option<String> {
    let states: Vec<String> = relation
        .followers()
        .iter()
        .filter_map(|element| freedom.elements.get(element))
        .map(|definition| definition.text())
        .collect();
    (!states.is_empty()).then(|| format!("follows: {}", states.join(", ")))
}

/// What hovering a relation's badge says: the relation, its value in the display unit.
fn relation_mark_text(
    relation: &Relation,
    model: &BlockMeshModel,
    metres_per_unit: f64,
    unit: &str,
) -> String {
    let value = if relation.kind.has_value() {
        format!(" = {} {unit}", field_text(relation.value / metres_per_unit))
    } else {
        String::new()
    };
    format!("{}{value}", describe(relation, model))
}

/// What a relation's number is, in front of its field: "length", "radius", "x =".
fn value_name(kind: RelationKind) -> String {
    match kind {
        RelationKind::FixedLength => "length".to_string(),
        RelationKind::FixedRadius => "radius".to_string(),
        RelationKind::SymmetricAboutPlane(axis) => format!("{} =", axis.label().to_lowercase()),
        _ => String::new(),
    }
}

/// The width of a badge for `glyph` at height `size`: wider for two letters.
fn glyph_width(glyph: Glyph, size: f32) -> f32 {
    match glyph {
        Glyph::Relation(RelationKind::ParallelToPlane(_)) => size * 1.5,
        _ => size,
    }
}

/// Paints a badge: a dark chip with a rim (red when not met, yellow when lit) and the glyph.
fn paint_badge(painter: &egui::Painter, badge: egui::Rect, mark: &Mark) {
    let rim = if mark.is_lit {
        SELECTION_COLOUR
    } else if !mark.is_met {
        UNMET_COLOUR
    } else {
        egui::Color32::from_gray(150)
    };
    painter.rect_filled(badge, 3.0, egui::Color32::from_black_alpha(190));
    painter.rect_stroke(
        badge,
        3.0,
        egui::Stroke::new(
            if mark.is_met && !mark.is_lit {
                1.0
            } else {
                2.0
            },
            rim,
        ),
        egui::StrokeKind::Inside,
    );
    paint_glyph(painter, badge, mark.glyph);
    // The role, just outside the badge: what stays is held by a bar, what follows points on.
    let (c, s) = (badge.center(), badge.height() * 0.2);
    let ink = egui::Color32::from_gray(225);
    match mark.role {
        Some(Role::Reference) => {
            let bar = egui::Rect::from_center_size(
                egui::pos2(badge.left() - s * 0.75, c.y),
                egui::vec2(s * 0.6, badge.height() * 0.7),
            );
            painter.rect_filled(bar, 1.0, ink);
        }
        Some(Role::Follower) => {
            let x = badge.right() + 1.0;
            painter.add(egui::Shape::convex_polygon(
                vec![
                    egui::pos2(x, c.y - s),
                    egui::pos2(x + s * 1.2, c.y),
                    egui::pos2(x, c.y + s),
                ],
                ink,
                egui::Stroke::NONE,
            ));
        }
        None => {}
    }
}

/// Paints `glyph` inside `badge`: a few strokes each, drawn rather than typed so no font has
/// to have `∥` or `⊥`.
fn paint_glyph(painter: &egui::Painter, badge: egui::Rect, glyph: Glyph) {
    let c = badge.center();
    let h = badge.height() * 0.3;
    let ink = egui::Stroke::new((badge.height() / 10.0).max(1.2), egui::Color32::WHITE);
    let line = |a: egui::Vec2, b: egui::Vec2| painter.line_segment([c + a * h, c + b * h], ink);
    let text = |words: &str, colour: egui::Color32| {
        painter.text(
            c,
            egui::Align2::CENTER_CENTER,
            words,
            egui::FontId::monospace(badge.height() * 0.62),
            colour,
        );
    };
    let v = egui::vec2;
    match glyph {
        Glyph::Relation(RelationKind::AlongAxis(axis)) => text(axis.label(), axis_colour(axis)),
        Glyph::Relation(RelationKind::ParallelToPlane(normal)) => {
            let plane = match normal {
                Axis::X => "YZ",
                Axis::Y => "XZ",
                Axis::Z => "XY",
            };
            text(plane, egui::Color32::WHITE);
        }
        Glyph::Relation(RelationKind::Parallel) => {
            line(v(-0.7, 1.0), v(-0.1, -1.0));
            line(v(0.1, 1.0), v(0.7, -1.0));
        }
        Glyph::Relation(RelationKind::Perpendicular) => {
            line(v(0.0, -1.0), v(0.0, 1.0));
            line(v(-1.0, 1.0), v(1.0, 1.0));
        }
        Glyph::Relation(RelationKind::Collinear) => {
            line(v(-1.1, 0.0), v(-0.35, 0.0));
            line(v(0.35, 0.0), v(1.1, 0.0));
            painter.circle_filled(c, ink.width * 0.8, ink.color);
        }
        Glyph::Relation(RelationKind::EqualLength | RelationKind::EqualRadius) => {
            line(v(-0.9, -0.4), v(0.9, -0.4));
            line(v(-0.9, 0.4), v(0.9, 0.4));
        }
        Glyph::Relation(RelationKind::FixedLength) => text("L", egui::Color32::WHITE),
        Glyph::Relation(RelationKind::FixedRadius) => text("R", egui::Color32::WHITE),
        Glyph::Relation(RelationKind::Concentric) => {
            painter.circle_stroke(c, 1.1 * h, ink);
            painter.circle_stroke(c, 0.45 * h, ink);
        }
        Glyph::Relation(RelationKind::Coradial) => {
            painter.circle_stroke(c, 1.1 * h, ink);
            painter.circle_filled(c, ink.width, ink.color);
            line(v(0.0, 0.0), v(0.78, -0.78));
        }
        Glyph::Relation(RelationKind::Midpoint) => {
            line(v(-1.1, 0.4), v(1.1, 0.4));
            line(v(-1.1, 0.0), v(-1.1, 0.8));
            line(v(1.1, 0.0), v(1.1, 0.8));
            painter.circle_filled(c + v(0.0, 0.4) * h, ink.width * 1.4, ink.color);
        }
        Glyph::Relation(RelationKind::Coincident) => {
            line(v(-1.1, 0.5), v(1.1, -0.5));
            painter.circle_filled(c + v(0.35, -0.16) * h, ink.width * 1.4, ink.color);
        }
        Glyph::Relation(
            RelationKind::SymmetricAboutPlane(_) | RelationKind::SymmetricAboutEdge,
        ) => {
            line(v(0.0, -1.1), v(0.0, -0.45));
            line(v(0.0, -0.15), v(0.0, 0.15));
            line(v(0.0, 0.45), v(0.0, 1.1));
            painter.circle_filled(c + v(-0.75, 0.0) * h, ink.width * 1.3, ink.color);
            painter.circle_filled(c + v(0.75, 0.0) * h, ink.width * 1.3, ink.color);
        }
        Glyph::Relation(RelationKind::Tangent) => {
            // A wheel resting on the road: they touch once and agree on the way there.
            painter.circle_stroke(c + v(0.0, -0.15) * h, 0.65 * h, ink);
            line(v(-1.2, 0.5), v(1.2, 0.5));
        }
        Glyph::Anchor => {
            // A ship's anchor: ring, shaft, crossbar and the curved arms below.
            let blue = egui::Color32::from_rgb(120, 190, 240);
            let stroke = egui::Stroke::new(ink.width, blue);
            painter.circle_stroke(c + v(0.0, -0.8) * h, 0.25 * h, stroke);
            painter.line_segment([c + v(0.0, -0.55) * h, c + v(0.0, 0.8) * h], stroke);
            painter.line_segment([c + v(-0.5, -0.2) * h, c + v(0.5, -0.2) * h], stroke);
            let arms: Vec<egui::Pos2> = (0..=12)
                .map(|k| {
                    let angle = std::f32::consts::PI * k as f32 / 12.0;
                    c + v(-0.85 * angle.cos(), 0.35 + 0.45 * angle.sin()) * h
                })
                .collect();
            painter.add(egui::Shape::line(arms, stroke));
        }
        Glyph::Padlock => {
            let body = egui::Rect::from_min_max(c + v(-0.8, -0.1) * h, c + v(0.8, 1.1) * h);
            painter.rect_filled(body, 1.0, egui::Color32::from_rgb(240, 200, 80));
            let shackle: Vec<egui::Pos2> = (0..=12)
                .map(|k| {
                    let angle = std::f32::consts::PI * k as f32 / 12.0;
                    c + v(-0.5 * angle.cos(), -0.1 - 0.75 * angle.sin()) * h
                })
                .collect();
            painter.add(egui::Shape::line(
                shackle,
                egui::Stroke::new(ink.width, egui::Color32::from_rgb(240, 200, 80)),
            ));
        }
    }
}
