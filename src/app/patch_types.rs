//! The patch type fields of the patch editor and the Assign patch window: the
//! type dropdown with OpenFOAM 14's coupled and mapped types, the partner (region and
//! patch), the transform (automatic, none, rotational or translational, with "Work out from
//! the geometry"), the offset of `mappedInternal` and the side of `mappedExtrudedWall`.
//!
//! Lengths are typed in the display unit; the fields keep the text as typed and turn it into
//! a [`PatchType`] (in metres) when applied.

use crate::ui::help::HelpHover;
use crate::ui::number_field::{FieldUnit, number_text_field};
use glam::DVec3;
use mesh_model::{CoupleTransform, MappedCoupling, MappedOffset, PatchType};

use super::tool_dialog::{field_text, parse_field};
use text_src::{HelpId, LabelId, Message, ReportId, help, labels, report};

/// Width of the text fields of the patch dialog and editor, in points.
pub(super) const FIELD_WIDTH: f32 = 150.0;

/// Width of one number of a vector, in points.
pub(super) const NUMBER_WIDTH: f32 = 58.0;

/// The patch types offered, with "other" for any other type word.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum TypeChoice {
    /// `patch`.
    #[default]
    Patch,
    /// `wall`.
    Wall,
    /// `empty`.
    Empty,
    /// `symmetryPlane`.
    SymmetryPlane,
    /// `symmetry`.
    Symmetry,
    /// `wedge`.
    Wedge,
    /// `cyclic`.
    Cyclic,
    /// `cyclicSlip`.
    CyclicSlip,
    /// `mapped`.
    Mapped,
    /// `mappedWall`.
    MappedWall,
    /// `mappedInternal`.
    MappedInternal,
    /// `mappedExtrudedWall`.
    MappedExtrudedWall,
    /// Any other type word, typed in.
    Other,
}

impl TypeChoice {
    /// The basic and constraint types (no partner), in the order of the dropdown.
    const BASIC: [TypeChoice; 6] = [
        TypeChoice::Patch,
        TypeChoice::Wall,
        TypeChoice::Empty,
        TypeChoice::SymmetryPlane,
        TypeChoice::Symmetry,
        TypeChoice::Wedge,
    ];

    /// The coupled and mapped types, in the order of the dropdown.
    const COUPLED: [TypeChoice; 6] = [
        TypeChoice::Cyclic,
        TypeChoice::CyclicSlip,
        TypeChoice::Mapped,
        TypeChoice::MappedWall,
        TypeChoice::MappedInternal,
        TypeChoice::MappedExtrudedWall,
    ];

    /// The name in the dropdown (the type word).
    fn label(self) -> &'static str {
        match self {
            TypeChoice::Patch => text_src::label(labels::patch_editor::PATCH),
            TypeChoice::Wall => text_src::label(labels::patch_editor::WALL),
            TypeChoice::Empty => text_src::label(labels::patch_editor::EMPTY),
            TypeChoice::SymmetryPlane => "symmetryPlane",
            TypeChoice::Symmetry => text_src::label(labels::patch_editor::SYMMETRY),
            TypeChoice::Wedge => text_src::label(labels::patch_editor::WEDGE),
            TypeChoice::Cyclic => text_src::label(labels::patch_editor::CYCLIC),
            TypeChoice::CyclicSlip => "cyclicSlip",
            TypeChoice::Mapped => text_src::label(labels::patch_editor::MAPPED),
            TypeChoice::MappedWall => "mappedWall",
            TypeChoice::MappedInternal => "mappedInternal",
            TypeChoice::MappedExtrudedWall => "mappedExtrudedWall",
            TypeChoice::Other => text_src::label(labels::patch_editor::OTHER),
        }
    }

    /// The id of the help text saying what the type is for (hover text in the dropdown).
    fn hint_id(self) -> HelpId {
        match self {
            TypeChoice::Patch => help::patch_editor::TYPE_PATCH,
            TypeChoice::Wall => help::patch_editor::TYPE_WALL,
            TypeChoice::Empty => help::patch_editor::TYPE_EMPTY,
            TypeChoice::SymmetryPlane => help::patch_editor::TYPE_SYMMETRY_PLANE,
            TypeChoice::Symmetry => help::patch_editor::TYPE_SYMMETRY,
            TypeChoice::Wedge => help::patch_editor::TYPE_WEDGE,
            TypeChoice::Cyclic => help::patch_editor::TYPE_CYCLIC,
            TypeChoice::CyclicSlip => help::patch_editor::TYPE_CYCLIC_SLIP,
            TypeChoice::Mapped => help::patch_editor::TYPE_MAPPED,
            TypeChoice::MappedWall => help::patch_editor::TYPE_MAPPED_WALL,
            TypeChoice::MappedInternal => help::patch_editor::TYPE_MAPPED_INTERNAL,
            TypeChoice::MappedExtrudedWall => help::patch_editor::TYPE_MAPPED_EXTRUDED_WALL,
            TypeChoice::Other => help::patch_editor::TYPE_OTHER,
        }
    }

    /// True for the types that name a partner patch.
    fn has_partner(self) -> bool {
        matches!(
            self,
            TypeChoice::Cyclic
                | TypeChoice::CyclicSlip
                | TypeChoice::Mapped
                | TypeChoice::MappedWall
                | TypeChoice::MappedExtrudedWall
        )
    }

    /// True for the types whose partner may be in another region.
    fn has_region(self) -> bool {
        matches!(
            self,
            TypeChoice::Mapped
                | TypeChoice::MappedWall
                | TypeChoice::MappedInternal
                | TypeChoice::MappedExtrudedWall
        )
    }

    /// True for the types with a transform.
    fn has_transform(self) -> bool {
        matches!(
            self,
            TypeChoice::Cyclic
                | TypeChoice::CyclicSlip
                | TypeChoice::Mapped
                | TypeChoice::MappedWall
        )
    }
}

/// Which transforms the dropdown offers.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum TransformChoice {
    /// No `transformType`.
    #[default]
    Automatic,
    /// `transformType none`.
    None,
    /// `transformType rotational`.
    Rotational,
    /// `transformType translational`.
    Translational,
}

/// The transform choices with their labels, where no `transformType` means automatic.
pub(super) const TRANSFORMS_AUTOMATIC: [(TransformChoice, LabelId); 4] = [
    (
        TransformChoice::Automatic,
        labels::patch_editor::AUTOMATIC_FROM_GEOMETRY,
    ),
    (
        TransformChoice::None,
        labels::patch_editor::NONE_SIDES_COINCIDE,
    ),
    (
        TransformChoice::Rotational,
        labels::patch_editor::ROTATIONAL,
    ),
    (
        TransformChoice::Translational,
        labels::patch_editor::TRANSLATIONAL,
    ),
];

/// The transform choices with their labels, where no `transformType` means none
/// (`mappedWall`, and the non-conformal couples).
pub(super) const TRANSFORMS_NONE_BY_DEFAULT: [(TransformChoice, LabelId); 3] = [
    (TransformChoice::Automatic, labels::patch_editor::NONE),
    (
        TransformChoice::Rotational,
        labels::patch_editor::ROTATIONAL,
    ),
    (
        TransformChoice::Translational,
        labels::patch_editor::TRANSLATIONAL,
    ),
];

/// Three numbers being typed.
pub(super) type VectorText = [String; 3];

/// The text of a vector in display units.
pub(super) fn vector_text(vector: DVec3, factor: f64) -> VectorText {
    [vector.x, vector.y, vector.z].map(|c| field_text(c / factor))
}

/// The vector typed, in metres; `what` names it in the problem.
pub(super) fn parse_vector(
    text: &VectorText,
    factor: f64,
    what: Message<ReportId>,
) -> Result<DVec3, Message<ReportId>> {
    let mut values = [0.0; 3];
    for (value, typed) in values.iter_mut().zip(text) {
        *value = parse_field(typed).ok_or_else(|| {
            Message::new(report::fields::NEEDS_THREE_NUMBERS).with_text("what", what.clone())
        })?;
    }
    Ok(DVec3::from_array(values) * factor)
}

/// A row of three number fields: lengths, unless `unit` is empty.
pub(super) fn vector_row(ui: &mut egui::Ui, label: &str, text: &mut VectorText, unit: &str) {
    ui.horizontal(|ui| {
        ui.label(label);
        let kind = if unit.is_empty() {
            FieldUnit::Plain
        } else {
            FieldUnit::Length
        };
        for value in text.iter_mut() {
            number_text_field(ui, value, NUMBER_WIDTH, kind);
        }
        if !unit.is_empty() {
            ui.label(unit);
        }
    });
}

/// A transform being edited: the choice and the text of its numbers, lengths in display
/// units of `factor` metres.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct TransformFields {
    choice: TransformChoice,
    axis: VectorText,
    centre: VectorText,
    has_angle: bool,
    angle: String,
    has_separation: bool,
    separation: VectorText,
    /// Metres per display unit, for the lengths.
    factor: f64,
}

impl TransformFields {
    /// The fields showing `transform`; `is_none_by_default` folds an explicit none into
    /// "no entry" (which means none there).
    pub(super) fn of(transform: &CoupleTransform, factor: f64, is_none_by_default: bool) -> Self {
        let mut fields = Self {
            choice: TransformChoice::Automatic,
            axis: ["0", "0", "1"].map(String::from),
            centre: ["0", "0", "0"].map(String::from),
            has_angle: false,
            angle: String::new(),
            has_separation: false,
            separation: ["0", "0", "0"].map(String::from),
            factor: if factor > 0.0 { factor } else { 1.0 },
        };
        fields.set(transform, is_none_by_default);
        fields
    }

    /// Shows `transform` in the fields.
    pub(super) fn set(&mut self, transform: &CoupleTransform, is_none_by_default: bool) {
        let factor = self.factor;
        self.choice = match transform {
            CoupleTransform::Automatic => TransformChoice::Automatic,
            CoupleTransform::None if is_none_by_default => TransformChoice::Automatic,
            CoupleTransform::None => TransformChoice::None,
            CoupleTransform::Rotational {
                axis,
                centre,
                angle_degrees,
            } => {
                self.axis = [axis.x, axis.y, axis.z].map(field_text);
                self.centre = vector_text(*centre, factor);
                self.has_angle = angle_degrees.is_some();
                self.angle = angle_degrees.map(field_text).unwrap_or_default();
                TransformChoice::Rotational
            }
            CoupleTransform::Translational { separation } => {
                self.has_separation = separation.is_some();
                if let Some(separation) = separation {
                    self.separation = vector_text(*separation, factor);
                }
                TransformChoice::Translational
            }
        };
    }

    /// The transform the fields describe, lengths in metres.
    ///
    /// # Errors
    /// A number that is not one, or a zero axis.
    pub(super) fn value(&self) -> Result<CoupleTransform, Message<ReportId>> {
        let factor = self.factor;
        Ok(match self.choice {
            TransformChoice::Automatic => CoupleTransform::Automatic,
            TransformChoice::None => CoupleTransform::None,
            TransformChoice::Rotational => {
                let axis =
                    parse_vector(&self.axis, 1.0, Message::new(report::fields::ROTATION_AXIS))?;
                if axis.length() == 0.0 {
                    return Err(Message::new(report::patches::ROTATION_AXIS_ZERO));
                }
                let angle_degrees =
                    if self.has_angle {
                        Some(parse_field(&self.angle).ok_or_else(|| {
                            Message::new(report::fields::ROTATION_ANGLE_NOT_NUMBER)
                        })?)
                    } else {
                        None
                    };
                CoupleTransform::Rotational {
                    axis,
                    centre: parse_vector(
                        &self.centre,
                        factor,
                        Message::new(report::fields::ROTATION_CENTRE),
                    )?,
                    angle_degrees,
                }
            }
            TransformChoice::Translational => CoupleTransform::Translational {
                separation: if self.has_separation {
                    Some(parse_vector(
                        &self.separation,
                        factor,
                        Message::new(report::fields::SEPARATION),
                    )?)
                } else {
                    None
                },
            },
        })
    }

    /// The transform dropdown of `offered` and the fields of the choice.
    pub(super) fn show(
        &mut self,
        ui: &mut egui::Ui,
        id: &str,
        offered: &[(TransformChoice, LabelId)],
        unit: &str,
    ) {
        if !offered.iter().any(|(c, _)| *c == self.choice) {
            self.choice = TransformChoice::Automatic;
        }
        let shown = offered
            .iter()
            .find(|(c, _)| *c == self.choice)
            .map_or("", |(_, label)| text_src::label(*label));
        ui.horizontal(|ui| {
            ui.label(text_src::label(labels::patch_editor::TRANSFORM));
            egui::ComboBox::from_id_salt((id, "transform"))
                .selected_text(shown)
                .width(FIELD_WIDTH)
                .show_ui(ui, |ui| {
                    for (choice, label) in offered {
                        ui.selectable_value(&mut self.choice, *choice, text_src::label(*label));
                    }
                });
        });
        match self.choice {
            TransformChoice::Rotational => {
                vector_row(
                    ui,
                    text_src::label(labels::patch_editor::AXIS),
                    &mut self.axis,
                    "",
                );
                vector_row(
                    ui,
                    text_src::label(labels::patch_editor::CENTRE),
                    &mut self.centre,
                    unit,
                );
                ui.horizontal(|ui| {
                    ui.checkbox(&mut self.has_angle, text_src::label(labels::common::ANGLE));
                    if self.has_angle {
                        number_text_field(ui, &mut self.angle, NUMBER_WIDTH, FieldUnit::Plain);
                        ui.label("°");
                    } else {
                        ui.label(
                            egui::RichText::new(text_src::label(
                                labels::patch_editor::FROM_GEOMETRY,
                            ))
                            .weak(),
                        );
                    }
                });
            }
            TransformChoice::Translational => {
                ui.horizontal(|ui| {
                    ui.checkbox(
                        &mut self.has_separation,
                        text_src::label(labels::patch_editor::SEPARATION),
                    );
                    if !self.has_separation {
                        ui.label(
                            egui::RichText::new(text_src::label(
                                labels::patch_editor::FROM_GEOMETRY,
                            ))
                            .weak(),
                        );
                    }
                });
                if self.has_separation {
                    vector_row(ui, "", &mut self.separation, unit);
                }
            }
            _ => {}
        }
    }
}

/// The "Work out from the geometry" button; true if clicked.
pub(super) fn work_out_button(ui: &mut egui::Ui, is_enabled: bool) -> bool {
    ui.add_enabled(
        is_enabled,
        egui::Button::new(text_src::label(
            labels::patch_editor::WORK_OUT_FROM_GEOMETRY,
        )),
    )
    .help(help::patch_editor::WORK_OUT)
    .disabled_help(help::patch_editor::WORK_OUT_DISABLED)
    .clicked()
}

/// A patch type being edited.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct TypeFields {
    choice: TypeChoice,
    other_word: String,
    /// The partner patch.
    pub(super) neighbour: String,
    /// The partner's region; empty for this mesh.
    region: String,
    transform: TransformFields,
    /// `mappedInternal`: along the normals (distance) or a fixed vector (offset).
    is_offset_normal: bool,
    distance: String,
    offset: VectorText,
    is_extruded_region: bool,
    /// Metres per display unit, for the lengths.
    factor: f64,
}

impl Default for TypeFields {
    fn default() -> Self {
        Self::of(&PatchType::Patch, 1.0)
    }
}

/// What the fields asked for beyond their own state.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct TypeFieldsEvent {
    /// "Work out from the geometry" was clicked.
    pub(super) is_work_out_clicked: bool,
}

impl TypeFields {
    /// The fields showing `patch_type`, lengths in display units of `factor` metres.
    pub(super) fn of(patch_type: &PatchType, factor: f64) -> Self {
        let factor = if factor > 0.0 { factor } else { 1.0 };
        let mut fields = Self {
            choice: TypeChoice::Patch,
            other_word: String::new(),
            neighbour: patch_type.neighbour_patch().unwrap_or_default().to_string(),
            region: patch_type
                .neighbour_region()
                .unwrap_or_default()
                .to_string(),
            transform: TransformFields::of(&CoupleTransform::Automatic, factor, false),
            is_offset_normal: false,
            distance: String::new(),
            offset: ["0", "0", "0"].map(String::from),
            is_extruded_region: false,
            factor,
        };
        fields.choice = match patch_type {
            PatchType::Patch => TypeChoice::Patch,
            PatchType::Wall => TypeChoice::Wall,
            PatchType::Empty => TypeChoice::Empty,
            PatchType::SymmetryPlane => TypeChoice::SymmetryPlane,
            PatchType::Symmetry => TypeChoice::Symmetry,
            PatchType::Wedge => TypeChoice::Wedge,
            PatchType::Cyclic { .. } => TypeChoice::Cyclic,
            PatchType::CyclicSlip { .. } => TypeChoice::CyclicSlip,
            PatchType::Mapped(_) => TypeChoice::Mapped,
            PatchType::MappedWall(_) => TypeChoice::MappedWall,
            PatchType::MappedInternal { offset, .. } => {
                match offset {
                    MappedOffset::Normal { distance } => {
                        fields.is_offset_normal = true;
                        fields.distance = field_text(distance / factor);
                    }
                    MappedOffset::Direction { offset } => {
                        fields.offset = vector_text(*offset, factor);
                    }
                }
                TypeChoice::MappedInternal
            }
            PatchType::MappedExtrudedWall {
                is_extruded_region, ..
            } => {
                fields.is_extruded_region = *is_extruded_region;
                TypeChoice::MappedExtrudedWall
            }
            PatchType::Other(word) => {
                fields.other_word = word.clone();
                TypeChoice::Other
            }
        };
        if let Some(transform) = patch_type.transform() {
            fields.set_transform(transform);
        }
        fields
    }

    /// Shows `transform` in the transform fields.
    pub(super) fn set_transform(&mut self, transform: &CoupleTransform) {
        let is_none_by_default = self.choice == TypeChoice::MappedWall;
        self.transform.set(transform, is_none_by_default);
    }

    /// The transform the fields describe.
    fn transform(&self) -> Result<CoupleTransform, Message<ReportId>> {
        self.transform.value()
    }

    /// True if the chosen type names a partner in this mesh (no region given).
    pub(super) fn has_partner_here(&self) -> bool {
        self.choice.has_partner() && self.region.trim().is_empty()
    }

    /// The patch type these fields describe; an empty "other" word means `patch`.
    ///
    /// # Errors
    /// A number that is not one, a zero axis, or a partner not chosen.
    pub(super) fn patch_type(&self) -> Result<PatchType, Message<ReportId>> {
        let neighbour_patch = self.neighbour.trim().to_string();
        if self.choice.has_partner() && neighbour_patch.is_empty() {
            return Err(Message::new(report::patches::TYPE_NEEDS_NEIGHBOUR)
                .with("patch_type", self.choice.label()));
        }
        let region = self.region.trim();
        let neighbour_region = (!region.is_empty()).then(|| region.to_string());
        Ok(match self.choice {
            TypeChoice::Patch => PatchType::Patch,
            TypeChoice::Wall => PatchType::Wall,
            TypeChoice::Empty => PatchType::Empty,
            TypeChoice::SymmetryPlane => PatchType::SymmetryPlane,
            TypeChoice::Symmetry => PatchType::Symmetry,
            TypeChoice::Wedge => PatchType::Wedge,
            TypeChoice::Cyclic => PatchType::Cyclic {
                neighbour_patch,
                transform: self.transform()?,
            },
            TypeChoice::CyclicSlip => PatchType::CyclicSlip {
                neighbour_patch,
                transform: self.transform()?,
            },
            TypeChoice::Mapped | TypeChoice::MappedWall => {
                let coupling = MappedCoupling {
                    neighbour_region,
                    neighbour_patch,
                    transform: self.transform()?,
                };
                if self.choice == TypeChoice::Mapped {
                    PatchType::Mapped(coupling)
                } else {
                    PatchType::MappedWall(coupling)
                }
            }
            TypeChoice::MappedInternal => PatchType::MappedInternal {
                neighbour_region,
                offset: if self.is_offset_normal {
                    MappedOffset::Normal {
                        distance: parse_field(&self.distance).ok_or_else(|| {
                            Message::new(report::fields::OFFSET_DISTANCE_NOT_NUMBER)
                        })? * self.factor,
                    }
                } else {
                    MappedOffset::Direction {
                        offset: parse_vector(
                            &self.offset,
                            self.factor,
                            Message::new(report::fields::OFFSET),
                        )?,
                    }
                },
            },
            TypeChoice::MappedExtrudedWall => PatchType::MappedExtrudedWall {
                neighbour_region,
                neighbour_patch,
                is_extruded_region: self.is_extruded_region,
            },
            TypeChoice::Other if self.other_word.trim().is_empty() => PatchType::Patch,
            TypeChoice::Other => PatchType::Other(self.other_word.trim().to_string()),
        })
    }

    /// The type dropdown and the fields of the chosen type. `is_coupling_offered` adds the
    /// coupled and mapped types (the patch editor; the Assign window and the default patch
    /// offer the others only); `neighbours` are the patches a partner can be (the patch
    /// itself left out by the caller); `unit` labels the lengths.
    pub(super) fn show(
        &mut self,
        ui: &mut egui::Ui,
        id: &str,
        is_coupling_offered: bool,
        neighbours: &[String],
        unit: &str,
    ) -> TypeFieldsEvent {
        let mut event = TypeFieldsEvent::default();
        ui.horizontal(|ui| {
            ui.label(text_src::label(labels::patch_editor::TYPE));
            egui::ComboBox::from_id_salt((id, "type"))
                .selected_text(self.choice.label())
                .width(FIELD_WIDTH)
                .show_ui(ui, |ui| {
                    for choice in TypeChoice::BASIC {
                        ui.selectable_value(&mut self.choice, choice, choice.label())
                            .help(choice.hint_id());
                    }
                    if is_coupling_offered {
                        ui.separator();
                        ui.label(
                            egui::RichText::new(text_src::label(
                                labels::patch_editor::COUPLED_AND_MAPPED,
                            ))
                            .small()
                            .weak(),
                        );
                        for choice in TypeChoice::COUPLED {
                            ui.selectable_value(&mut self.choice, choice, choice.label())
                                .help(choice.hint_id());
                        }
                    }
                    ui.separator();
                    ui.selectable_value(
                        &mut self.choice,
                        TypeChoice::Other,
                        TypeChoice::Other.label(),
                    )
                    .help(TypeChoice::Other.hint_id());
                })
                .response
                .help(self.choice.hint_id());
        });
        if !is_coupling_offered && TypeChoice::COUPLED.contains(&self.choice) {
            self.choice = TypeChoice::Patch;
        }
        if self.choice == TypeChoice::Other {
            ui.horizontal(|ui| {
                ui.label(text_src::label(labels::patch_editor::TYPE_WORD));
                ui.add(egui::TextEdit::singleline(&mut self.other_word).desired_width(FIELD_WIDTH));
            });
        }
        if self.choice.has_region() {
            ui.horizontal(|ui| {
                ui.label(text_src::label(labels::patch_editor::REGION));
                ui.add(
                    egui::TextEdit::singleline(&mut self.region)
                        .desired_width(FIELD_WIDTH)
                        .hint_text(text_src::label(labels::patch_editor::THIS_MESH)),
                )
                .help(help::patch_editor::NEIGHBOUR_REGION);
            });
        }
        if self.choice.has_partner() {
            ui.horizontal(|ui| {
                ui.label(text_src::label(labels::patch_editor::NEIGHBOUR));
                if self.region.trim().is_empty() {
                    let shown = if self.neighbour.is_empty() {
                        text_src::label(labels::patch_editor::PICK_PATCH)
                    } else {
                        self.neighbour.as_str()
                    };
                    egui::ComboBox::from_id_salt((id, "neighbour"))
                        .selected_text(shown)
                        .width(FIELD_WIDTH)
                        .show_ui(ui, |ui| {
                            for name in neighbours {
                                ui.selectable_value(&mut self.neighbour, name.clone(), name);
                            }
                        });
                } else {
                    ui.add(
                        egui::TextEdit::singleline(&mut self.neighbour)
                            .desired_width(FIELD_WIDTH)
                            .hint_text(text_src::label(labels::patch_editor::PATCH_OF_THAT_REGION)),
                    );
                }
            });
        }
        if self.choice.has_transform() {
            event.is_work_out_clicked = self.show_transform(ui, id, unit);
        }
        if self.choice == TypeChoice::MappedInternal {
            ui.horizontal(|ui| {
                ui.label(text_src::label(labels::patch_editor::SAMPLE_AT));
                ui.radio_value(
                    &mut self.is_offset_normal,
                    false,
                    text_src::label(labels::patch_editor::OFFSET_VECTOR),
                );
                ui.radio_value(
                    &mut self.is_offset_normal,
                    true,
                    text_src::label(labels::patch_editor::DISTANCE_ALONG_NORMALS),
                );
            });
            if self.is_offset_normal {
                ui.horizontal(|ui| {
                    ui.label(text_src::label(labels::patch_editor::DISTANCE));
                    number_text_field(ui, &mut self.distance, NUMBER_WIDTH, FieldUnit::Length);
                    ui.label(unit);
                });
                ui.label(
                    egui::RichText::new(text_src::label(
                        labels::patch_editor::NORMALS_POINT_OUT_OF_MESH,
                    ))
                    .small()
                    .weak(),
                );
            } else {
                vector_row(
                    ui,
                    text_src::label(labels::patch_editor::OFFSET),
                    &mut self.offset,
                    unit,
                );
            }
        }
        if self.choice == TypeChoice::MappedExtrudedWall {
            ui.checkbox(
                &mut self.is_extruded_region,
                text_src::label(labels::patch_editor::THIS_SIDE_IS_EXTRUDED_REGION),
            );
        }
        event
    }

    /// The transform dropdown and its fields; true if "Work out from the geometry" was
    /// clicked.
    fn show_transform(&mut self, ui: &mut egui::Ui, id: &str, unit: &str) -> bool {
        let offered: &[(TransformChoice, LabelId)] = if self.choice == TypeChoice::MappedWall {
            &TRANSFORMS_NONE_BY_DEFAULT
        } else {
            &TRANSFORMS_AUTOMATIC
        };
        self.transform.show(ui, id, offered, unit);
        let can_work_out = self.region.trim().is_empty() && !self.neighbour.trim().is_empty();
        work_out_button(ui, can_work_out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn type_fields_round_trip_every_type() {
        for patch_type in [
            PatchType::Patch,
            PatchType::Wall,
            PatchType::Empty,
            PatchType::SymmetryPlane,
            PatchType::Symmetry,
            PatchType::Wedge,
            PatchType::Cyclic {
                neighbour_patch: "right".into(),
                transform: CoupleTransform::Automatic,
            },
            PatchType::Cyclic {
                neighbour_patch: "right".into(),
                transform: CoupleTransform::Rotational {
                    axis: DVec3::Z,
                    centre: DVec3::new(0.0, 0.1, 0.0),
                    angle_degrees: Some(90.0),
                },
            },
            PatchType::CyclicSlip {
                neighbour_patch: "right".into(),
                transform: CoupleTransform::Translational {
                    separation: Some(DVec3::new(0.25, 0.0, 0.0)),
                },
            },
            PatchType::Mapped(MappedCoupling {
                neighbour_region: Some("solid".into()),
                neighbour_patch: "skin".into(),
                transform: CoupleTransform::None,
            }),
            PatchType::MappedWall(MappedCoupling {
                neighbour_region: None,
                neighbour_patch: "skin".into(),
                transform: CoupleTransform::Automatic,
            }),
            PatchType::MappedInternal {
                neighbour_region: None,
                offset: MappedOffset::Direction {
                    offset: DVec3::new(0.0495, 0.0, 0.0),
                },
            },
            PatchType::MappedInternal {
                neighbour_region: None,
                offset: MappedOffset::Normal { distance: -0.002 },
            },
            PatchType::MappedExtrudedWall {
                neighbour_region: Some("film".into()),
                neighbour_patch: "surface".into(),
                is_extruded_region: true,
            },
            PatchType::Other("nonConformalCyclic".into()),
        ] {
            let fields = TypeFields::of(&patch_type, 0.001);
            assert_eq!(
                fields.patch_type(),
                Ok(patch_type.clone()),
                "{patch_type:?}"
            );
        }
    }

    #[test]
    fn a_coupled_type_needs_its_neighbour_and_usable_numbers() {
        let mut fields = TypeFields::of(&PatchType::Patch, 1.0);
        fields.choice = TypeChoice::Cyclic;
        assert!(
            fields
                .patch_type()
                .unwrap_err()
                .to_string()
                .contains("neighbour")
        );
        fields.neighbour = "b".into();
        fields.transform.choice = TransformChoice::Rotational;
        fields.transform.axis = ["0", "0", "0"].map(String::from);
        assert!(
            fields
                .patch_type()
                .unwrap_err()
                .to_string()
                .contains("zero")
        );
        fields.transform.axis = ["0", "0", "1"].map(String::from);
        fields.transform.centre = ["0", "1,5", "x"].map(String::from);
        assert!(
            fields
                .patch_type()
                .unwrap_err()
                .to_string()
                .contains("centre")
        );
    }
}
