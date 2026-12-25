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

use crate::ui::help::HelpHover;
use crate::ui::number_field::{FieldInput, FieldUnit, read};
use std::collections::BTreeMap;

use glam::DVec3;
use mesh_model::relations::freedom::{self, Freedom};

use mesh_model::model_scale;
use mesh_model::relations::measure::{is_met, shared_point};
use mesh_model::{
    Axis, BlockMeshModel, LineId, LockAxes, LockedElement, RelatedElement, Relation, RelationKind,
    VertexId, points_along,
};
use project_storage::RelationConflictSetting;

use super::ViewportApp;
use super::step_relations::lock_ticks;
use super::tool_dialog::field_text;
use crate::editing::face_relations::{FaceRelationKind, face_relation_for};
use crate::editing::patches::faces_of_keys;
use crate::editing::relations::{
    ConflictPolicy, Refusal, SettledEdit, applicable_face_kinds, applicable_kinds,
    command_to_change_relations, commands_to_flip, commands_to_set_anchored, commands_to_solve,
    describe, locked_element_text, oriented_for_adding, relation_for,
};
use crate::editing::step_relations::{Relate, RelationChange};
use crate::selection::ElementKind;
use crate::viewport::camera::CameraState;
use crate::viewport::gizmos::axes::axis_colour;
use crate::viewport::panes::PaneId;
use crate::viewport::scene::SELECTION_COLOUR;
use crate::viewport::screen_position;
use diagnostics::{Report, ReportSource, Severity};
use text_src::{
    HelpId, HelpMessage, LabelId, Message, ReportId, StatusId, help, labels, report, status,
};

/// The height of a mark's badge on screen, in points (times the gizmo size).
const MARK_SIZE_PX: f32 = 15.0;
/// How far the first badge of an edge sits from the edge, in points (times the gizmo size).
const MARK_OFFSET_PX: f32 = 12.0;
/// The rim of a badge whose relation is not met.
const UNMET_COLOUR: egui::Color32 = egui::Color32::from_rgb(235, 80, 60);

/// A relation button: an edge or point relation, or a face relation (two edge relations
/// added at once).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum RelationButton {
    /// A relation of this kind between the picked points and edges.
    Kind(RelationKind),
    /// A face relation between the two picked faces.
    Faces(FaceRelationKind),
}

impl RelationButton {
    /// The full name, as the hover text and the notices say it.
    fn name(self) -> String {
        match self {
            RelationButton::Kind(kind) => kind.label(),
            RelationButton::Faces(FaceRelationKind::Tangent) => {
                text_src::label(labels::relations::FACE_TANGENT).to_string()
            }
            RelationButton::Faces(FaceRelationKind::Collinear) => {
                text_src::label(labels::relations::FACE_COLLINEAR).to_string()
            }
        }
    }

    /// What resting the pointer on it says: its name and what it takes.
    fn hover(self) -> HelpMessage {
        match self {
            RelationButton::Kind(kind) => HelpMessage::new(help::relations::NAMED_KIND_TAKES)
                .with("name", kind.label())
                .with("picks", kind.takes()),
            RelationButton::Faces(FaceRelationKind::Tangent) => {
                HelpMessage::new(help::relations::FACE_TANGENT)
            }
            RelationButton::Faces(FaceRelationKind::Collinear) => {
                HelpMessage::new(help::relations::FACE_COLLINEAR)
            }
        }
    }
}

/// One row of relation buttons.
#[derive(Clone, Copy, Debug)]
pub(super) enum ButtonRow {
    /// Buttons with their full names, side by side.
    Plain(&'static [RelationKind]),
    /// "Type: [where] [where]": the type of relation, then one short button for each thing
    /// it can be about.
    Labelled(LabelId, &'static [(RelationButton, LabelId)]),
    /// A line between rows whose relations work differently underneath.
    Separator,
}

/// The planes as short buttons for a kind made from the axis normal to the plane.
macro_rules! plane_buttons {
    ($kind:path) => {
        &[
            (
                RelationButton::Kind($kind(Axis::Z)),
                labels::relations::SHORT_XY,
            ),
            (
                RelationButton::Kind($kind(Axis::Y)),
                labels::relations::SHORT_XZ,
            ),
            (
                RelationButton::Kind($kind(Axis::X)),
                labels::relations::SHORT_YZ,
            ),
        ]
    };
}

/// The symmetry row: about the three planes and about an edge.
const SYMMETRY_ROW: ButtonRow = ButtonRow::Labelled(
    labels::relations::ROW_SYMMETRY,
    &[
        (
            RelationButton::Kind(RelationKind::SymmetricAboutPlane(Axis::Z)),
            labels::relations::SHORT_XY,
        ),
        (
            RelationButton::Kind(RelationKind::SymmetricAboutPlane(Axis::Y)),
            labels::relations::SHORT_XZ,
        ),
        (
            RelationButton::Kind(RelationKind::SymmetricAboutPlane(Axis::X)),
            labels::relations::SHORT_YZ,
        ),
        (
            RelationButton::Kind(RelationKind::SymmetricAboutEdge),
            labels::relations::SHORT_EDGE,
        ),
    ],
);

/// The Add sections of the Relations window and the edge menu, by what the relation acts
/// on; a kind that acts on more than one sits in each. Rows of one type of relation read
/// "Type: [where]", and the kinds of no such type share the section's last row; Parallel to
/// plane sits apart below the edge relations, since it holds an edge level rather than
/// tying it to another element.
pub(super) const RELATION_CATEGORIES: [(LabelId, &[ButtonRow]); 4] = [
    (
        labels::relations::POINTS,
        &[
            ButtonRow::Labelled(
                labels::relations::ROW_DIMENSION,
                &[
                    (
                        RelationButton::Kind(RelationKind::Distance),
                        labels::relations::SHORT_SPACE,
                    ),
                    (
                        RelationButton::Kind(RelationKind::DistanceAlong(Axis::X)),
                        labels::relations::SHORT_X,
                    ),
                    (
                        RelationButton::Kind(RelationKind::DistanceAlong(Axis::Y)),
                        labels::relations::SHORT_Y,
                    ),
                    (
                        RelationButton::Kind(RelationKind::DistanceAlong(Axis::Z)),
                        labels::relations::SHORT_Z,
                    ),
                ],
            ),
            SYMMETRY_ROW,
            ButtonRow::Plain(&[
                RelationKind::Midpoint,
                RelationKind::Coincident,
                RelationKind::Concentric,
            ]),
        ],
    ),
    (
        labels::relations::EDGES,
        &[
            ButtonRow::Labelled(
                labels::relations::ROW_ALONG,
                &[
                    (
                        RelationButton::Kind(RelationKind::AlongAxis(Axis::X)),
                        labels::relations::SHORT_X,
                    ),
                    (
                        RelationButton::Kind(RelationKind::AlongAxis(Axis::Y)),
                        labels::relations::SHORT_Y,
                    ),
                    (
                        RelationButton::Kind(RelationKind::AlongAxis(Axis::Z)),
                        labels::relations::SHORT_Z,
                    ),
                ],
            ),
            ButtonRow::Labelled(
                labels::relations::PARALLEL,
                &[(
                    RelationButton::Kind(RelationKind::Parallel),
                    labels::relations::SHORT_EDGE,
                )],
            ),
            ButtonRow::Labelled(
                labels::relations::PERPENDICULAR,
                &[(
                    RelationButton::Kind(RelationKind::Perpendicular),
                    labels::relations::SHORT_EDGE,
                )],
            ),
            ButtonRow::Labelled(
                labels::relations::ROW_LENGTH,
                &[
                    (
                        RelationButton::Kind(RelationKind::EqualLength),
                        labels::relations::SHORT_EQUAL,
                    ),
                    (
                        RelationButton::Kind(RelationKind::FixedLength),
                        labels::relations::SHORT_FIXED,
                    ),
                    (
                        RelationButton::Kind(RelationKind::LengthRatio),
                        labels::relations::SHORT_RATIO,
                    ),
                ],
            ),
            SYMMETRY_ROW,
            ButtonRow::Plain(&[RelationKind::Collinear, RelationKind::Tangent]),
            ButtonRow::Plain(&[RelationKind::Angle]),
            ButtonRow::Separator,
            ButtonRow::Labelled(
                labels::relations::ROW_PARALLEL_TO_PLANE,
                plane_buttons!(RelationKind::ParallelToPlane),
            ),
        ],
    ),
    (
        labels::relations::ARCS,
        &[
            ButtonRow::Labelled(
                labels::relations::ROW_RADIUS,
                &[
                    (
                        RelationButton::Kind(RelationKind::EqualRadius),
                        labels::relations::SHORT_EQUAL,
                    ),
                    (
                        RelationButton::Kind(RelationKind::FixedRadius),
                        labels::relations::SHORT_FIXED,
                    ),
                ],
            ),
            ButtonRow::Labelled(
                labels::relations::ROW_IN_PLANE,
                plane_buttons!(RelationKind::InPlane),
            ),
            ButtonRow::Plain(&[
                RelationKind::Concentric,
                RelationKind::Coradial,
                RelationKind::Tangent,
            ]),
        ],
    ),
    (
        labels::relations::FACES,
        &[
            ButtonRow::Labelled(
                labels::relations::TANGENT,
                &[(
                    RelationButton::Faces(FaceRelationKind::Tangent),
                    labels::relations::SHORT_FACE,
                )],
            ),
            ButtonRow::Labelled(
                labels::relations::COLLINEAR,
                &[(
                    RelationButton::Faces(FaceRelationKind::Collinear),
                    labels::relations::SHORT_FACE,
                )],
            ),
            ButtonRow::Labelled(
                labels::relations::ROW_AREA,
                &[
                    (
                        RelationButton::Kind(RelationKind::EqualArea),
                        labels::relations::SHORT_EQUAL,
                    ),
                    (
                        RelationButton::Kind(RelationKind::FixedArea),
                        labels::relations::SHORT_FIXED,
                    ),
                    (
                        RelationButton::Kind(RelationKind::AreaRatio),
                        labels::relations::SHORT_RATIO,
                    ),
                ],
            ),
        ],
    ),
];

/// Every button of a row, each with the text it shows.
pub(super) fn row_buttons(row: &ButtonRow) -> Vec<(RelationButton, String)> {
    match row {
        ButtonRow::Plain(kinds) => kinds
            .iter()
            .map(|kind| (RelationButton::Kind(*kind), kind.label()))
            .collect(),
        ButtonRow::Labelled(_, buttons) => buttons
            .iter()
            .map(|(button, short)| (*button, text_src::label(*short).to_string()))
            .collect(),
        ButtonRow::Separator => Vec::new(),
    }
}

/// The width of the column of row labels ("Symmetry:", "Parallel to plane:"), in points.
const ROW_LABEL_WIDTH: f32 = 120.0;

/// The relation buttons of the Add sections, one collapsible level per category: every
/// button is shown, greyed out until the picks fit it (`applicable`); the button clicked,
/// if any.
pub(super) fn relation_kind_buttons(
    ui: &mut egui::Ui,
    id_salt: &str,
    applicable: &[RelationButton],
) -> Option<RelationButton> {
    let mut clicked = None;
    for (category, rows) in RELATION_CATEGORIES {
        let buttons: Vec<RelationButton> = rows
            .iter()
            .flat_map(|row| row_buttons(row).into_iter().map(|(button, _)| button))
            .collect();
        let fitting = buttons.iter().filter(|b| applicable.contains(b)).count();
        let title = Message::new(status::relations::CATEGORY_FITTING)
            .with("category", text_src::label(category))
            .with("n_fitting", fitting)
            .with("n_kinds", buttons.len())
            .resolve();
        egui::CollapsingHeader::new(title)
            .id_salt((id_salt, category))
            .default_open(true)
            .show(ui, |ui| {
                for (row_index, row) in rows.iter().enumerate() {
                    if let ButtonRow::Separator = row {
                        ui.separator();
                        continue;
                    }
                    let entries = row_buttons(row);
                    // One icon before a row whose buttons all show the same badge; otherwise
                    // each button carries its own.
                    let row_icon = match row {
                        ButtonRow::Labelled(..) => shared_icon(&entries),
                        _ => None,
                    };
                    ui.horizontal_wrapped(|ui| {
                        if let ButtonRow::Labelled(name, _) = row {
                            let height = ui.spacing().interact_size.y;
                            ui.allocate_ui_with_layout(
                                egui::vec2(ROW_LABEL_WIDTH, height),
                                egui::Layout::left_to_right(egui::Align::Center),
                                |ui| {
                                    ui.set_min_width(ROW_LABEL_WIDTH);
                                    let size = icon_size(ui, row_icon);
                                    let (place, _) =
                                        ui.allocate_exact_size(size, egui::Sense::hover());
                                    if let Some(glyph) = row_icon {
                                        let is_fitting = entries
                                            .iter()
                                            .any(|(button, _)| applicable.contains(button));
                                        paint_icon(ui.painter(), place, glyph, is_fitting);
                                    }
                                    ui.label(format!("{}:", text_src::label(*name)));
                                },
                            );
                        }
                        for (index, (button, text)) in entries.into_iter().enumerate() {
                            let is_enabled = applicable.contains(&button);
                            let hover = button.hover();
                            let response = if row_icon.is_some() {
                                ui.add_enabled(is_enabled, egui::Button::new(text))
                            } else {
                                // The icon inside the button, beside its name.
                                let glyph = button.glyph();
                                let id = ui.id().with((id_salt, category, row_index, index));
                                let shown = ui
                                    .add_enabled_ui(is_enabled, |ui| {
                                        egui::Button::new((
                                            egui::Atom::custom(id, icon_size(ui, Some(glyph))),
                                            text,
                                        ))
                                        .atom_ui(ui)
                                    })
                                    .inner;
                                if let Some(place) = shown.rect(id) {
                                    paint_icon(ui.painter(), place, glyph, is_enabled);
                                }
                                shown.response
                            }
                            .help_message(&hover)
                            .disabled_help_message(&hover);
                            if response.clicked() {
                                clicked = Some(button);
                            }
                        }
                    });
                }
                if category == labels::relations::FACES {
                    ui.label(
                        egui::RichText::new(text_src::label(labels::relations::AREA_LIMITS_NOTE))
                            .small()
                            .weak(),
                    )
                    .help(help::preferences::FACE_ASPECT_RATIO_LIMIT);
                }
            });
    }
    clicked
}

/// The icon a labelled row shows before its name: the badge its buttons share, if they all
/// draw the same one (Symmetry, Parallel); `None` when each button has its own (Along X, Y
/// and Z read their axis on the badge).
fn shared_icon(entries: &[(RelationButton, String)]) -> Option<Glyph> {
    let first = entries.first()?.0.glyph();
    entries
        .iter()
        .all(|(button, _)| draws_alike(button.glyph(), first))
        .then_some(first)
}

/// True if two glyphs are drawn the same: kinds that share a picture (the four symmetries,
/// equal length and equal radius) count as alike.
fn draws_alike(a: Glyph, b: Glyph) -> bool {
    let picture = |glyph: Glyph| match glyph {
        Glyph::Relation(
            RelationKind::SymmetricAboutPlane(_) | RelationKind::SymmetricAboutEdge,
        ) => Glyph::Relation(RelationKind::SymmetricAboutEdge),
        Glyph::Relation(RelationKind::EqualLength | RelationKind::EqualRadius) => {
            Glyph::Relation(RelationKind::EqualLength)
        }
        other => other,
    };
    picture(a) == picture(b)
}

/// The size of an icon in a button row: a little under a button's height, as wide as its
/// badge is for that height (or square when there is none).
fn icon_size(ui: &egui::Ui, glyph: Option<Glyph>) -> egui::Vec2 {
    let height = (ui.spacing().interact_size.y - 4.0).max(12.0);
    let width = glyph.map_or(height, |glyph| glyph_width(glyph, height));
    egui::vec2(width, height)
}

/// Paints an icon: the badge of the view, a dark chip with the glyph, without its rim and
/// role marks; faded while its relation does not fit the picks.
fn paint_icon(painter: &egui::Painter, place: egui::Rect, glyph: Glyph, is_fitting: bool) {
    let mut painter = painter.clone();
    if !is_fitting {
        painter.multiply_opacity(0.45);
    }
    painter.rect_filled(place, 3.0, egui::Color32::from_black_alpha(200));
    paint_glyph(&painter, place, glyph);
}

impl RelationButton {
    /// The glyph of its badge: a face relation shows the edge relation it adds.
    fn glyph(self) -> Glyph {
        Glyph::Relation(match self {
            RelationButton::Kind(kind) => kind,
            RelationButton::Faces(FaceRelationKind::Tangent) => RelationKind::Tangent,
            RelationButton::Faces(FaceRelationKind::Collinear) => RelationKind::Collinear,
        })
    }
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
#[derive(Clone, Debug, PartialEq)]
enum WindowChoice {
    Add(RelationButton),
    Light(usize),
    Select(usize),
    Remove(usize),
    Swap(usize),
    Flip(usize),
    Solve(usize),
    /// Give the relation at an index the value typed: a number or an expression.
    SetTyped(usize, String),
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
    /// What hovering it says, as a help text with its values.
    message: HelpMessage,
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
        self.notices.post(loudest, message.clone());
        self.relations.last_notes = Some(message);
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

    /// The picked faces as point loops, in the order they were picked.
    fn picked_face_loops(&self) -> Vec<Vec<VertexId>> {
        let Some(document) = &self.document else {
            return Vec::new();
        };
        let model = &document.model;
        self.selection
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
            self.notices.post(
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
            self.notices.post(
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
        let is_done = if self.has_step_tree {
            self.take_relations(Message::new(status::step::ADD_RELATION), new)
        } else {
            let command = command_to_change_relations(model, |relations, _| relations.extend(new));
            self.apply_edit_with_policy(
                Message::new(status::step::ADD_RELATION),
                vec![command],
                ConflictPolicy::Refuse,
            )
        };
        if is_done {
            let added = Message::new(report::relations::ADDED).with("relation", text);
            let message = diagnostics::joined_sentences(
                [added].into_iter().chain(self.relations.last_notes.take()),
            );
            self.notices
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
            self.notices.post(
                Severity::Note,
                Message::new(report::relations::KIND_TAKES_PICK_FIRST)
                    .with("relation", kind.label())
                    .with_text("picks", kind.takes()),
            );
            return;
        };
        if model.settings().relations.contains(&relation) {
            self.notices.post(
                Severity::Note,
                Message::new(report::relations::RELATION_EXISTS),
            );
            return;
        }
        let (relation, swap_note) = oriented_for_adding(model, relation);
        let text = describe(&relation, model);
        let is_done = if self.has_step_tree {
            self.take_relations(Message::new(status::step::ADD_RELATION), vec![relation])
        } else {
            let command =
                command_to_change_relations(model, |relations, _| relations.push(relation));
            self.apply_edit_with_policy(
                Message::new(status::step::ADD_RELATION),
                vec![command],
                ConflictPolicy::Refuse,
            )
        };
        if is_done {
            let added = Message::new(report::relations::ADDED).with("relation", text);
            let message = diagnostics::joined_sentences(
                [added]
                    .into_iter()
                    .chain(swap_note)
                    .chain(self.relations.last_notes.take()),
            );
            self.notices
                .post(Severity::Note, message.expect("one sentence at least"));
        }
    }

    /// Removes the relation at `index`, one undo step.
    pub(super) fn remove_relation(&mut self, index: usize) {
        let Some(document) = &self.document else {
            return;
        };
        let label = Message::new(status::step::REMOVE_RELATION);
        if self.has_step_tree {
            let Some(relation) = document.model.settings().relations.get(index).cloned() else {
                return;
            };
            self.take_relate(label, Relate::Remove(vec![relation]));
        } else {
            let command = command_to_change_relations(&document.model, |relations, _| {
                if index < relations.len() {
                    relations.remove(index);
                }
            });
            self.apply_edit(label, vec![command]);
        }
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
        if self.has_step_tree {
            let label = Message::new(status::step::SWAP_RELATION_ROLES);
            self.take_relation_change(label, RelationChange::Swap, swapped);
            return;
        }
        let command = command_to_change_relations(&document.model, |relations, _| {
            relations[index] = swapped;
        });
        self.apply_edit_with_policy(
            Message::new(status::step::SWAP_RELATION_ROLES),
            vec![command],
            ConflictPolicy::Refuse,
        );
    }

    /// Holds the relation at `index` the other of its two ways ([`commands_to_flip`]), one
    /// undo step "Flip relation"; refused (and nothing changes) if that cannot be met.
    pub(super) fn flip_relation(&mut self, index: usize) {
        if self.has_step_tree {
            if let Some(flipped) = self.flipped_relation(index) {
                let label = Message::new(status::step::FLIP_RELATION);
                self.take_relation_change(label, RelationChange::Flip, flipped);
            }
            return;
        }
        let Some(commands) = self
            .document
            .as_ref()
            .and_then(|document| commands_to_flip(&document.model, index))
        else {
            return;
        };
        self.apply_edit_with_policy(
            Message::new(status::step::FLIP_RELATION),
            commands,
            ConflictPolicy::Refuse,
        );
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
        self.give_relation_value(index, to);
    }

    /// Makes the relation at `index` `to`, the same one with another value.
    fn give_relation_value(&mut self, index: usize, to: Relation) {
        if self.has_step_tree {
            let label = Message::new(status::step::SET_RELATION_VALUE);
            self.take_relation_change(label, RelationChange::Value, to);
            return;
        }
        let Some(document) = &self.document else {
            return;
        };
        let command = command_to_change_relations(&document.model, |relations, _| {
            relations[index] = to;
        });
        self.apply_edit_with_policy(
            Message::new(status::step::SET_RELATION_VALUE),
            vec![command],
            ConflictPolicy::Refuse,
        );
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
            Err(problem) => self.notices.post(Severity::Error, problem),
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
                self.notices.post(Severity::Note, problem);
                return;
            }
        };
        to.value =
            crate::editing::variables::relation_value(to.kind, value, self.expression_factor());
        let is_expression = !foam_dict::expressions::names_in(expression).is_empty();
        to.expression = is_expression.then(|| expression.trim().to_string());
        self.give_relation_value(index, to);
    }

    /// Makes the relation at `index` hold again (it was not met), one undo step "Solve
    /// relation".
    pub(super) fn solve_relation(&mut self, index: usize) {
        let limits = self.area_limits();
        let Some(document) = &self.document else {
            return;
        };
        match commands_to_solve(&document.model, &[index], limits) {
            Ok(settled) if settled.commands.is_empty() => {
                self.notices.post(
                    Severity::Note,
                    Message::new(report::relations::HOLDS_ALREADY),
                );
            }
            Ok(_) if self.has_step_tree => {
                let to = document.model.settings().relations[index].clone();
                let label = Message::new(status::step::SOLVE_RELATION);
                self.take_relation_change(label, RelationChange::Solve, to);
            }
            Ok(settled) => {
                self.apply_edit_with_policy(
                    Message::new(status::step::SOLVE_RELATION),
                    settled.commands,
                    ConflictPolicy::Refuse,
                );
            }
            Err(refusal) => {
                let text = self.refusal_text(&Message::new(status::step::SOLVE_RELATION), &refusal);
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
        let is_done = if self.has_step_tree {
            self.take_lock(Message::new(label), &elements, axes.unwrap_or_default())
        } else {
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
            self.apply_edit(Message::new(label), vec![command])
        };
        if is_done {
            self.notices.post(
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
        let (label, done_id, nothing_id) = if is_anchored {
            (
                status::step::ANCHOR,
                report::relations::ANCHORED,
                report::relations::NOTHING_TO_ANCHOR,
            )
        } else {
            (
                status::step::RELEASE_ANCHORS,
                report::relations::RELEASED,
                report::relations::NOTHING_TO_RELEASE,
            )
        };
        if commands.is_empty() {
            self.notices.post(Severity::Note, Message::new(nothing_id));
            return;
        }
        let n = Message::new(report::count::POINTS).with("n", commands.len());
        let is_done = if self.has_step_tree {
            self.take_anchors(points, is_anchored)
        } else {
            self.apply_edit(Message::new(label), commands)
        };
        if is_done {
            self.notices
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
    pub(super) fn show_relations_window(
        &mut self,
        ctx: &egui::Context,
        dock: Option<&mut egui::Ui>,
    ) {
        let factor = self.metres_per_unit();
        let unit = self.unit_label();
        let kinds = self.applicable_relation_buttons();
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
        super::side_panel::dialog_frame(
            ctx,
            dock,
            text_src::label(labels::relations::RELATIONS_AND_LOCKS),
            egui::Id::new("relations_window"),
            &mut is_open,
            egui::Align2::RIGHT_BOTTOM,
            |ui| {
                crate::ui::help::window_area(ui, text_src::help::relations::WINDOW);
                ui.heading(text_src::label(labels::relations::ADD_FOR_PICKS));
                ui.label(
                    egui::RichText::new(text_src::label(
                        labels::relations::GREYED_OUT_UNTIL_PICKS_FIT,
                    ))
                    .small()
                    .weak(),
                );
                if let Some(kind) = relation_kind_buttons(ui, "relations_window", &kinds) {
                    choice = Some(WindowChoice::Add(kind));
                }
                ui.separator();
                ui.heading(text_src::label(labels::relations::LOCK_PICKS));
                ui.label(
                    egui::RichText::new(
                        Message::new(status::window::relations::LOCK_PICKED)
                            .with_text(
                                "elements",
                                Message::new(report::count::ELEMENTS).with("n", lockables.len()),
                            )
                            .resolve(),
                    )
                    .small()
                    .weak(),
                );
                let has_picks = !lockables.is_empty();
                ui.horizontal_wrapped(|ui| {
                    lock_ticks(ui, &mut window.lock_draft);
                    ui.separator();
                    if ui
                        .add_enabled(
                            has_picks,
                            egui::Button::new(text_src::label(labels::relations::LOCK_AS_TICKED)),
                        )
                        .clicked()
                    {
                        choice = Some(WindowChoice::LockDraft);
                    }
                });
                ui.horizontal_wrapped(|ui| {
                    if ui
                        .add_enabled(
                            has_picks,
                            egui::Button::new(text_src::label(labels::common::LOCK_IN_PLACE)),
                        )
                        .clicked()
                    {
                        choice = Some(WindowChoice::LockInPlace);
                    }
                    if ui
                        .add_enabled(
                            has_picks,
                            egui::Button::new(text_src::label(labels::common::UNLOCK)),
                        )
                        .clicked()
                    {
                        choice = Some(WindowChoice::Unlock);
                    }
                });
                ui.horizontal_wrapped(|ui| {
                    if ui
                        .add_enabled(
                            has_points,
                            egui::Button::new(text_src::label(labels::relations::ANCHOR_POINTS)),
                        )
                        .help(help::relations::ANCHOR_POINTS)
                        .clicked()
                    {
                        choice = Some(WindowChoice::Anchor);
                    }
                    if ui
                        .add_enabled(
                            has_points,
                            egui::Button::new(text_src::label(labels::relations::RELEASE_ANCHORS)),
                        )
                        .clicked()
                    {
                        choice = Some(WindowChoice::Release);
                    }
                    ui.label(
                        Message::new(status::window::relations::ANCHORED)
                            .with_text(
                                "points",
                                Message::new(report::count::POINTS)
                                    .with("n", model.iter_anchored().count()),
                            )
                            .resolve(),
                    );
                });
                ui.separator();
                ui.heading(
                    Message::new(status::window::relations::RELATIONS_HEADING)
                        .with("n", settings.relations.len())
                        .resolve(),
                );
                if !settings.relations.is_empty() {
                    ui.horizontal_wrapped(|ui| {
                        ui.label(freedom_summary(freedom));
                        if freedom.n_redundant() > 0 {
                            ui.colored_label(
                                UNMET_COLOUR,
                                Message::new(status::window::relations::OVER_DEFINED)
                                    .with_text(
                                        "relations",
                                        Message::new(report::count::RELATIONS)
                                            .with("n", freedom.n_redundant()),
                                    )
                                    .resolve(),
                            );
                        }
                    })
                    .response
                    .help(help::relations::FREEDOM);
                }
                egui::ScrollArea::vertical()
                    .id_salt("relation_list")
                    .max_height(260.0)
                    .show(ui, |ui| {
                        for (index, relation) in settings.relations.iter().enumerate() {
                            let holds = met.get(index).copied().unwrap_or(true);
                            ui.horizontal_wrapped(|ui| {
                                // The badge it shows in the view, so the two can be matched.
                                let glyph = Glyph::Relation(relation.kind);
                                let (place, _) = ui.allocate_exact_size(
                                    icon_size(ui, Some(glyph)),
                                    egui::Sense::hover(),
                                );
                                paint_icon(ui.painter(), place, glyph, true);
                                let text = describe(relation, model);
                                if ui
                                    .selectable_label(window.lit == Some(index), text)
                                    .clicked()
                                {
                                    choice = Some(WindowChoice::Light(index));
                                }
                                if freedom.redundant.get(index).copied().unwrap_or(false) {
                                    ui.colored_label(
                                        UNMET_COLOUR,
                                        text_src::label(labels::relations::OVER_DEFINED),
                                    )
                                    .help(help::relations::OVER_DEFINED);
                                } else if let Some(state) = followers_state(relation, freedom) {
                                    ui.label(egui::RichText::new(state).small().weak())
                                        .help(help::relations::FOLLOWERS_FREE);
                                }
                                if holds {
                                    ui.label(
                                        egui::RichText::new(text_src::label(
                                            labels::relations::MET,
                                        ))
                                        .small()
                                        .weak(),
                                    );
                                } else {
                                    ui.colored_label(
                                        UNMET_COLOUR,
                                        text_src::label(labels::relations::NOT_MET),
                                    );
                                    if ui
                                        .small_button(text_src::label(labels::relations::SOLVE))
                                        .clicked()
                                    {
                                        choice = Some(WindowChoice::Solve(index));
                                    }
                                }
                                if ui
                                    .small_button(text_src::label(labels::relations::SELECT))
                                    .clicked()
                                {
                                    choice = Some(WindowChoice::Select(index));
                                }
                                if relation.swapped().is_some()
                                    && ui
                                        .small_button(text_src::label(labels::relations::SWAP))
                                        .help(help::relations::SWAP)
                                        .clicked()
                                {
                                    choice = Some(WindowChoice::Swap(index));
                                }
                                if relation.can_flip()
                                    && ui
                                        .small_button(text_src::label(labels::common::FLIP))
                                        .help(flip_hint_id(relation))
                                        .clicked()
                                {
                                    choice = Some(WindowChoice::Flip(index));
                                }
                                if ui
                                    .small_button(text_src::label(labels::common::REMOVE))
                                    .clicked()
                                {
                                    choice = Some(WindowChoice::Remove(index));
                                }
                            });
                            if relation.kind.has_value() {
                                ui.horizontal_wrapped(|ui| {
                                    ui.add_space(16.0);
                                    ui.label(value_name(relation.kind));
                                    // Angles in degrees, lengths and areas in the display
                                    // unit, ratios as they are.
                                    let value_unit = relation.kind.value_unit();
                                    let unit = value_unit_text(value_unit, &unit);
                                    let mut text = match &window.value_edit {
                                        Some((i, text)) if *i == index => text.clone(),
                                        _ => relation.expression.clone().unwrap_or_else(|| {
                                            field_text(value_unit.shown(relation.value, factor))
                                        }),
                                    };
                                    let mut field =
                                        egui::TextEdit::singleline(&mut text).desired_width(90.0);
                                    if relation.expression.is_some() {
                                        field = field.text_color(ui.visuals().hyperlink_color);
                                    }
                                    let response = ui.add(field);
                                    ui.label(&unit);
                                    if response.changed() {
                                        window.value_edit = Some((index, text.clone()));
                                    }
                                    let is_entered = response.lost_focus()
                                        && ui.input(|i| i.key_pressed(egui::Key::Enter));
                                    if ui
                                        .small_button(text_src::label(labels::common::SET))
                                        .clicked()
                                        || is_entered
                                    {
                                        choice = Some(WindowChoice::SetTyped(index, text));
                                    }
                                });
                            }
                        }
                        if settings.relations.is_empty() {
                            ui.label(
                                egui::RichText::new(text_src::label(labels::relations::NONE_YET))
                                    .weak(),
                            );
                        }
                    });
                ui.separator();
                ui.heading(
                    Message::new(status::window::relations::LOCKS_HEADING)
                        .with("n", settings.locks.len())
                        .resolve(),
                );
                for (element, axes) in &settings.locks {
                    ui.horizontal_wrapped(|ui| {
                        let row = if axes.is_in_place() {
                            Message::new(status::window::relations::LOCK_ROW_IN_PLACE)
                        } else {
                            Message::new(status::window::relations::LOCK_ROW)
                                .with("axes", axes.text())
                        };
                        ui.label(
                            row.with("element", locked_element_text(*element, model))
                                .resolve(),
                        );
                        if ui
                            .small_button(text_src::label(labels::common::UNLOCK))
                            .clicked()
                        {
                            choice = Some(WindowChoice::UnlockOne(*element));
                        }
                    });
                }
            },
        );
        if !is_open {
            self.relations.window = None;
        }
        let Some(choice) = choice else {
            return;
        };
        match choice {
            WindowChoice::Add(button) => self.add_relation_button(button),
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
            WindowChoice::SetTyped(index, text) => {
                if let Some(window) = &mut self.relations.window {
                    window.value_edit = None;
                }
                self.set_typed_relation(index, &text);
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
                if self.has_step_tree {
                    let label = Message::new(status::step::UNLOCK);
                    self.take_lock(label, &[element], LockAxes::default());
                } else if let Some(document) = &self.document {
                    let command = command_to_change_relations(&document.model, |_, locks| {
                        locks.remove(&element);
                    });
                    self.apply_edit(Message::new(status::step::UNLOCK), vec![command]);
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
            let relation_text =
                relation_mark_text(relation, model, self.metres_per_unit(), &self.unit_label());
            let mark = Mark {
                glyph: Glyph::Relation(relation.kind),
                message: HelpMessage::new(help::relations::MARK_RELATION)
                    .with("relation", &relation_text),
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
                    mark.message = HelpMessage::new(help::relations::MARK_RELATION_STAYS)
                        .with("relation", &relation_text);
                } else {
                    mark.role = Some(Role::Follower);
                    mark.message = match freedom.elements.get(&element) {
                        Some(definition) => {
                            HelpMessage::new(help::relations::MARK_RELATION_FOLLOWS_FREEDOM)
                                .with("relation", &relation_text)
                                .with("freedom", definition.text())
                        }
                        None => HelpMessage::new(help::relations::MARK_RELATION_FOLLOWS)
                            .with("relation", &relation_text),
                    };
                }
                mark
            };
            // An area's mark sits at the middle of each of its faces.
            if relation.kind.takes_faces() {
                for face in relation.points.chunks_exact(4) {
                    let found: Vec<DVec3> = face.iter().filter_map(|p| position(*p)).collect();
                    if found.len() < 4 {
                        continue;
                    }
                    let at = found.iter().sum::<DVec3>() / 4.0;
                    let face_mark = match relation.kind.reference_count() {
                        0 => mark.clone(),
                        _ => with_role(RelatedElement::Point(face[0])),
                    };
                    elsewhere.push((at, face_mark));
                }
                continue;
            }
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
                message: if axes.is_in_place() {
                    HelpMessage::new(help::relations::MARK_LOCK_IN_PLACE)
                        .with("element", locked_element_text(*element, model))
                } else {
                    HelpMessage::new(help::relations::MARK_LOCK)
                        .with("element", locked_element_text(*element, model))
                        .with("axes", axes.text())
                },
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
                    message: HelpMessage::new(help::relations::MARK_ANCHORED),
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
    ) -> Option<HelpMessage> {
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
                    hovered = Some(mark.message.clone());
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

/// What hovering a relation's badge says: the relation, its value in the display unit.
pub(super) fn relation_mark_text(
    relation: &Relation,
    model: &BlockMeshModel,
    metres_per_unit: f64,
    unit: &str,
) -> String {
    let value = if relation.kind.has_value() {
        let value_unit = relation.kind.value_unit();
        format!(
            " = {}{}",
            field_text(value_unit.shown(relation.value, metres_per_unit)),
            value_unit_text(value_unit, unit)
        )
    } else {
        String::new()
    };
    format!("{}{value}", describe(relation, model))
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

/// The width of a badge for `glyph` at height `size`: wider for two letters.
fn glyph_width(glyph: Glyph, size: f32) -> f32 {
    match glyph {
        Glyph::Relation(
            RelationKind::ParallelToPlane(_)
            | RelationKind::InPlane(_)
            | RelationKind::DistanceAlong(_)
            | RelationKind::LengthRatio
            | RelationKind::EqualArea
            | RelationKind::AreaRatio,
        ) => size * 1.5,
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
        Glyph::Relation(RelationKind::ParallelToPlane(normal) | RelationKind::InPlane(normal)) => {
            let plane = match normal {
                Axis::X => "YZ",
                Axis::Y => "XZ",
                Axis::Z => "XY",
            };
            text(plane, egui::Color32::WHITE);
            // The curve laid flat into the plane: a bar beneath the plane's name.
            if matches!(glyph, Glyph::Relation(RelationKind::InPlane(_))) {
                line(v(-1.1, 1.15), v(1.1, 1.15));
            }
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
        Glyph::Relation(RelationKind::Distance) => text("D", egui::Color32::WHITE),
        Glyph::Relation(RelationKind::DistanceAlong(axis)) => text(
            match axis {
                Axis::X => "Δx",
                Axis::Y => "Δy",
                Axis::Z => "Δz",
            },
            egui::Color32::WHITE,
        ),
        Glyph::Relation(RelationKind::Angle) => text("∠", egui::Color32::WHITE),
        Glyph::Relation(RelationKind::LengthRatio) => text("L:", egui::Color32::WHITE),
        Glyph::Relation(RelationKind::FixedArea) => text("A", egui::Color32::WHITE),
        Glyph::Relation(RelationKind::EqualArea) => text("=A", egui::Color32::WHITE),
        Glyph::Relation(RelationKind::AreaRatio) => text("A:", egui::Color32::WHITE),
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
        Glyph::Relation(RelationKind::OnPlane) => {
            // A plane seen at a slant, with a point on it.
            line(v(-1.1, 0.6), v(0.5, 0.6));
            line(v(0.5, 0.6), v(1.1, -0.6));
            line(v(1.1, -0.6), v(-0.5, -0.6));
            line(v(-0.5, -0.6), v(-1.1, 0.6));
            painter.circle_filled(c, ink.width * 1.4, ink.color);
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
