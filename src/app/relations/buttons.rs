//! The relation buttons of the Relations window and the edge menu: every kind of relation by
//! what it acts on, greyed out until the picks fit.

use crate::app::relations::glyphs::{Glyph, draws_alike, icon_size, paint_icon};
use crate::editing::face_relations::FaceRelationKind;
use crate::ui::help::HelpHover;
use crate::ui::widgets::remark;
use mesh_model::{Axis, RelationKind};
use text_src::{HelpMessage, LabelId, Message, help, labels, status};

/// A relation button: an edge or point relation, or a face relation (two edge relations
/// added at once).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::app) enum RelationButton {
    /// A relation of this kind between the picked points and edges.
    Kind(RelationKind),
    /// A face relation between the two picked faces.
    Faces(FaceRelationKind),
}

impl RelationButton {
    /// The full name, as the hover text and the notices say it.
    pub(super) fn name(self) -> String {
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

/// One row of relation buttons.
#[derive(Clone, Copy, Debug)]
pub(in crate::app) enum ButtonRow {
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
pub(super) const SYMMETRY_ROW: ButtonRow = ButtonRow::Labelled(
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
pub(in crate::app) const RELATION_CATEGORIES: [(LabelId, &[ButtonRow]); 4] = [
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
pub(in crate::app) fn row_buttons(row: &ButtonRow) -> Vec<(RelationButton, String)> {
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
pub(super) const ROW_LABEL_WIDTH: f32 = 120.0;

/// The relation buttons of the Add sections, one collapsible level per category: every
/// button is shown, greyed out until the picks fit it (`applicable`); the button clicked,
/// if any.
pub(in crate::app) fn relation_kind_buttons(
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
                for (index, row) in rows.iter().enumerate() {
                    let id = egui::Id::new((id_salt, category, index));
                    clicked = clicked.or(relation_row(ui, id, row, applicable));
                }
                if category == labels::relations::FACES {
                    remark(ui, text_src::label(labels::relations::AREA_LIMITS_NOTE))
                        .help(help::preferences::FACE_ASPECT_RATIO_LIMIT);
                }
            });
    }
    clicked
}

/// One row of the Add sections; the button clicked in it. A row whose buttons all show the
/// same badge has it once, before its name; otherwise each button carries its own.
pub(super) fn relation_row(
    ui: &mut egui::Ui,
    id: egui::Id,
    row: &ButtonRow,
    applicable: &[RelationButton],
) -> Option<RelationButton> {
    if let ButtonRow::Separator = row {
        ui.separator();
        return None;
    }
    let entries = row_buttons(row);
    let row_icon = match row {
        ButtonRow::Labelled(..) => shared_icon(&entries),
        _ => None,
    };
    let mut clicked = None;
    ui.horizontal_wrapped(|ui| {
        if let ButtonRow::Labelled(name, _) = row {
            let is_fitting = (entries.iter()).any(|(button, _)| applicable.contains(button));
            show_row_name(ui, *name, row_icon, is_fitting);
        }
        for (index, (button, text)) in entries.into_iter().enumerate() {
            let is_enabled = applicable.contains(&button);
            let hover = button.hover();
            let response = if row_icon.is_some() {
                ui.add_enabled(is_enabled, egui::Button::new(text))
            } else {
                button_with_icon(ui, id.with(index), button.glyph(), text, is_enabled)
            };
            if response
                .help_message(&hover)
                .disabled_help_message(&hover)
                .clicked()
            {
                clicked = Some(button);
            }
        }
    });
    clicked
}

/// The name of a labelled row in its column, after the badge its buttons share.
pub(super) fn show_row_name(
    ui: &mut egui::Ui,
    name: LabelId,
    icon: Option<Glyph>,
    is_fitting: bool,
) {
    let height = ui.spacing().interact_size.y;
    ui.allocate_ui_with_layout(
        egui::vec2(ROW_LABEL_WIDTH, height),
        egui::Layout::left_to_right(egui::Align::Center),
        |ui| {
            ui.set_min_width(ROW_LABEL_WIDTH);
            let (place, _) = ui.allocate_exact_size(icon_size(ui, icon), egui::Sense::hover());
            if let Some(glyph) = icon {
                paint_icon(ui.painter(), place, glyph, is_fitting);
            }
            ui.label(format!("{}:", text_src::label(name)));
        },
    );
}

/// A button with a badge inside, beside its text.
pub(super) fn button_with_icon(
    ui: &mut egui::Ui,
    id: egui::Id,
    glyph: Glyph,
    text: String,
    is_enabled: bool,
) -> egui::Response {
    let icon = egui::Atom::custom(id, icon_size(ui, Some(glyph)));
    let shown = ui
        .add_enabled_ui(is_enabled, |ui| egui::Button::new((icon, text)).atom_ui(ui))
        .inner;
    if let Some(place) = shown.rect(id) {
        paint_icon(ui.painter(), place, glyph, is_enabled);
    }
    shown.response
}

/// The icon a labelled row shows before its name: the badge its buttons share, if they all
/// draw the same one (Symmetry, Parallel); `None` when each button has its own (Along X, Y
/// and Z read their axis on the badge).
pub(super) fn shared_icon(entries: &[(RelationButton, String)]) -> Option<Glyph> {
    let first = entries.first()?.0.glyph();
    entries
        .iter()
        .all(|(button, _)| draws_alike(button.glyph(), first))
        .then_some(first)
}
