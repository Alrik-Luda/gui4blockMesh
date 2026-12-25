//! The side panel's Element section: the one picked element, its measures as fields to type
//! into, its editor, and its family (what it is made of, what it is part of) as folding
//! lists. It took over the Edit block, Edit face and Edit edge windows.
//!
//! Measures apply on Enter or when the field is left, each as one undo step through the
//! relations like any edit: a point's position, a block's point 0 and lengths, a block's
//! region. The editor below them (cells and grading; a face's patch; an edge's shape) is
//! staged instead: once something in it changes, the view previews it and Apply and Cancel
//! appear; picking another element drops what was not applied, as Cancel does. In the lists,
//! resting the pointer on an element lights it up in the view, a click picks it (the section
//! then shows it), and Shift+click adds it to the picks or takes it out, as in the legend and
//! the reports panel.

use diagnostics::Severity;
use glam::DVec3;
use mesh_model::{BlockId, ElementKey, FaceId, LineId, ModelCommand, VertexId};
use text_src::{LabelId, Message, labels, report, status};

use super::ViewportApp;
use super::tool_dialog::field_text;
use crate::editing::element_info::{
    Family, Subject, block_lengths, commands_to_place_block, commands_to_place_point,
    commands_to_set_block_length, family_of,
};
use crate::editing::patches::faces_of_keys;
use crate::editing::steps::StepValue;
use crate::editing::variables::commands_to_bind_coordinates;
use crate::selection::{ElementKind, element_key};
use crate::ui::help::HelpHover;
use crate::ui::number_field::{FieldUnit, typed_number, typed_text};
use crate::viewport::scene::legend::LegendEvent;
use crate::viewport::scene::{block_label, face_label, line_label, point_label};

/// The width of each of a position's x, y and z fields, so the three and the unit share a line.
const POSITION_FIELD_WIDTH: f32 = 56.0;
/// The width of a number field, in points.
const FIELD_WIDTH: f32 = 72.0;
/// The width of the column of field names, in points.
const NAME_WIDTH: f32 = 96.0;

/// An edit typed into the section.
#[derive(Clone, Debug, PartialEq)]
pub(super) enum Edit {
    /// Move a point to a position (metres).
    PointTo(VertexId, DVec3),
    /// Give a point's coordinate on an axis by an expression of variables, or a number,
    /// which ends a binding (in the dictionary's units).
    BindCoordinate(VertexId, usize, String),
    /// [`Self::BindCoordinate`] for several axes in one step.
    BindCoordinates(VertexId, Vec<(usize, String)>),
    /// Move a block so its point 0 lands on a position (metres).
    BlockTo(BlockId, DVec3),
    /// Make a block this long along a direction (metres).
    BlockLength(BlockId, usize, StepValue),
    /// Put a block into a region (`None`: the default region).
    Region(BlockId, Option<String>),
}

/// Something in the family lists, as the pointer meets it.
#[derive(Clone, Debug, PartialEq)]
pub(super) enum Member {
    /// An element or a patch.
    Key(ElementKey),
    /// A region (`None`: the default region).
    Region(Option<String>),
    /// A reference plane or axis, by name.
    Reference(String),
}

/// A row: its name in a fixed column, then what `add` draws.
fn row(ui: &mut egui::Ui, name: &str, add: impl FnOnce(&mut egui::Ui)) {
    ui.horizontal_wrapped(|ui| {
        ui.allocate_ui_with_layout(
            egui::vec2(NAME_WIDTH, ui.spacing().interact_size.y),
            egui::Layout::left_to_right(egui::Align::Center),
            |ui| {
                ui.set_min_width(NAME_WIDTH);
                ui.label(egui::RichText::new(name).weak());
            },
        );
        add(ui);
    });
}

/// The x, y and z fields of a position (shown in the display unit, `factor` metres per unit),
/// returning the new position (metres) once one is typed.
fn position_fields(
    ui: &mut egui::Ui,
    key: &str,
    at: DVec3,
    factor: f64,
    unit: &str,
) -> Option<DVec3> {
    let mut typed = None;
    for (i, axis) in ["x", "y", "z"].into_iter().enumerate() {
        ui.label(
            egui::RichText::new(axis).color(crate::viewport::gizmos::axes::axis_colour(
                mesh_model::Axis::ALL[i],
            )),
        );
        if let Some(input) = typed_number(
            ui,
            &format!("{key}.{axis}"),
            at[i] / factor,
            None,
            POSITION_FIELD_WIDTH,
            FieldUnit::Length,
        ) {
            let mut to = at;
            to[i] = input.value() * factor;
            typed = Some(to);
        }
    }
    ui.label(egui::RichText::new(unit).weak());
    typed
}

/// A direction's name: x1, x2 or x3.
fn direction_name(direction: usize) -> String {
    format!("x{}", direction + 1)
}

impl ViewportApp {
    /// The one picked element, if exactly one is picked; else how many are.
    pub(super) fn element_subject(&self) -> Result<Subject, usize> {
        let picks = self.selection.in_pick_order(&[
            ElementKind::Point,
            ElementKind::Line,
            ElementKind::Face,
            ElementKind::Block,
        ]);
        let Some(model) = self.document.as_ref().map(|d| &d.model) else {
            return Err(0);
        };
        let [(kind, key)] = picks.as_slice() else {
            return Err(picks.len());
        };
        let subject = match (kind, key.as_slice()) {
            (ElementKind::Point, [p]) => Some(Subject::Point(*p)),
            (ElementKind::Line, [a, b]) => model.find_line_between(*a, *b).map(Subject::Line),
            (ElementKind::Face, _) => faces_of_keys(model, std::slice::from_ref(key))
                .first()
                .map(|(id, _)| Subject::Face(*id)),
            (ElementKind::Block, _) => model
                .iter_blocks()
                .find(|(_, block)| element_key(&block.vertices) == *key)
                .map(|(id, _)| Subject::Block(id)),
            _ => None,
        };
        subject.ok_or(1)
    }

    /// The Element section of the side panel.
    pub(super) fn show_element_section(&mut self, ctx: &egui::Context, ui: &mut egui::Ui) {
        if self.document.is_none() {
            return;
        }
        let subject = self.element_subject();
        let shown = subject.ok();
        if shown != self.last_element_subject {
            self.last_element_subject = shown;
            self.inventory_reveal = shown;
        }
        self.sync_element_editor(shown);
        let is_focused = std::mem::take(&mut self.is_element_focused);
        let mut edits = Vec::new();
        let mut met = None;
        let mut clicked = None;
        let header = egui::CollapsingHeader::new(
            egui::RichText::new(text_src::label(labels::element::ELEMENT)).strong(),
        )
        .id_salt("side_panel_element")
        .default_open(true)
        .open(is_focused.then_some(true))
        .show(ui, |ui| match (shown, subject) {
            (Some(subject), _) => {
                edits = self.show_element_fields(ui, subject);
                // One place to type is enough: the open step has the same fields.
                if self.is_editor_pending || !self.has_fields_of_editor() {
                    self.show_element_editor(ui, subject);
                }
                let family = family_of(&self.document.as_ref().expect("open").model, subject);
                let is_block = matches!(subject, Subject::Block(_));
                (met, clicked) = self.show_family(ui, &family, is_block);
            }
            (None, Err(0)) => {
                ui.label(egui::RichText::new(text_src::label(labels::element::PICK_ONE)).weak());
            }
            (None, Err(n)) => {
                ui.label(
                    egui::RichText::new(
                        Message::new(labels::element::SEVERAL)
                            .with("n", n)
                            .resolve(),
                    )
                    .weak(),
                );
            }
            (None, Ok(_)) => {}
        });
        if is_focused {
            header.header_response.scroll_to_me(Some(egui::Align::TOP));
        }
        ui.add_space(6.0);
        // The Inventory section below is drawn after this one: its entry from the frame
        // before counts too.
        let from_inventory = self.inventory_met.take();
        self.meet_member(met.or(from_inventory));
        if let Some(member) = clicked {
            let is_shift_held = ctx.input(|i| i.modifiers.shift);
            self.pick_member(member, is_shift_held);
        }
        for edit in edits {
            self.apply_element_edit(edit);
        }
    }

    /// The name and measure fields of `subject`; the edits typed this frame.
    fn show_element_fields(&mut self, ui: &mut egui::Ui, subject: Subject) -> Vec<Edit> {
        let (factor, unit) = (self.metres_per_unit(), self.unit_label());
        let expression_factor = self.expression_factor();
        let model = &self.document.as_ref().expect("open").model;
        let mut edits = Vec::new();
        let at = |id: VertexId| {
            model
                .vertex(id)
                .map(|v| v.world_position)
                .unwrap_or_default()
        };
        let shown = |p: DVec3| {
            format!(
                "{} {} {} {unit}",
                field_text(p.x / factor),
                field_text(p.y / factor),
                field_text(p.z / factor)
            )
        };
        let label = |id: LabelId| text_src::label(id);
        match subject {
            Subject::Point(id) => {
                let name = model.vertex(id).and_then(|v| v.name.clone());
                ui.label(egui::RichText::new(point_label(id, name.as_deref())).strong());
                row(ui, label(labels::element::POSITION), |ui| {
                    let bounds = model.settings().point_expressions.get(&id);
                    // Each coordinate keeps an expression of variables (in the dictionary's
                    // units, which the expressions use).
                    let position = at(id);
                    for (i, axis) in ["x", "y", "z"].into_iter().enumerate() {
                        ui.label(egui::RichText::new(axis).color(
                            crate::viewport::gizmos::axes::axis_colour(mesh_model::Axis::ALL[i]),
                        ));
                        let bound = bounds
                            .and_then(|b| b[i].as_ref())
                            .map(|b| b.expression.as_str());
                        let Some(input) = typed_number(
                            ui,
                            &format!("point.{axis}"),
                            position[i] / factor,
                            bound,
                            POSITION_FIELD_WIDTH,
                            FieldUnit::Length,
                        ) else {
                            continue;
                        };
                        if let Some(expression) = input.expression() {
                            edits.push(Edit::BindCoordinate(id, i, expression.to_string()));
                        } else if bound.is_some() {
                            let in_dictionary = input.value() * factor / expression_factor;
                            edits.push(Edit::BindCoordinate(id, i, in_dictionary.to_string()));
                        } else {
                            let mut to = position;
                            to[i] = input.value() * factor;
                            edits.push(Edit::PointTo(id, to));
                        }
                    }
                    ui.label(egui::RichText::new(&unit).weak());
                });
            }
            Subject::Line(id) => {
                let Some(line) = model.line(id) else {
                    return edits;
                };
                let (p, q) = (at(line.start), at(line.end));
                let samples = mesh_model::points_along(p, q, &line.shape, 64);
                let length: f64 = samples.windows(2).map(|w| w[0].distance(w[1])).sum();
                ui.label(egui::RichText::new(line_label((line.start, line.end))).strong());
                row(ui, label(labels::element::LENGTH), |ui| {
                    ui.label(format!("{} {unit}", field_text(length / factor)));
                });
                row(ui, label(labels::element::ENDS), |ui| {
                    ui.label(format!("{}  ·  {}", shown(p), shown(q)));
                });
                if let Some(middle) = samples.get(samples.len() / 2) {
                    row(ui, label(labels::element::MIDPOINT), |ui| {
                        ui.label(shown(*middle));
                    });
                }
            }
            Subject::Face(id) => {
                let Some(face) = model.face(id) else {
                    return edits;
                };
                ui.label(egui::RichText::new(face_label(&face.vertices)).strong());
                let corners: Vec<DVec3> = face.vertices.iter().map(|v| at(*v)).collect();
                let centre = corners.iter().sum::<DVec3>() / corners.len().max(1) as f64;
                row(ui, label(labels::element::CENTRE), |ui| {
                    ui.label(shown(centre));
                });
            }
            Subject::Block(id) => {
                let Some(block) = model.block(id) else {
                    return edits;
                };
                ui.label(egui::RichText::new(block_label(id, &block.vertices)).strong());
                row(ui, label(labels::element::REGION), |ui| {
                    let current = block.zone.clone().unwrap_or_default();
                    let (_, typed) = typed_text(
                        ui,
                        "block.region",
                        &current,
                        FIELD_WIDTH * 2.0,
                        false,
                        text_src::label(labels::legend::DEFAULT_REGION),
                    );
                    if let Some(typed) = typed {
                        edits.push(Edit::Region(id, (!typed.is_empty()).then_some(typed)));
                    }
                    egui::ComboBox::from_id_salt("element_region_pick")
                        .selected_text("")
                        .width(18.0)
                        .show_ui(ui, |ui| {
                            if ui
                                .selectable_label(
                                    current.is_empty(),
                                    text_src::label(labels::legend::DEFAULT_REGION),
                                )
                                .clicked()
                                && !current.is_empty()
                            {
                                edits.push(Edit::Region(id, None));
                            }
                            for name in crate::editing::regions::region_names(model) {
                                if ui.selectable_label(current == name, &name).clicked()
                                    && current != name
                                {
                                    edits.push(Edit::Region(id, Some(name)));
                                }
                            }
                        })
                        .response
                        .help(text_src::help::edit_block::REGION_PICK);
                });
                row(ui, label(labels::element::POINT_0), |ui| {
                    let p0 = at(block.vertices[0]);
                    if let Some(to) = position_fields(ui, "block.at", p0, factor, &unit) {
                        edits.push(Edit::BlockTo(id, to));
                    }
                });
                let lengths = block_lengths(model, id).unwrap_or_default();
                for (direction, standing) in lengths.into_iter().enumerate() {
                    let name = direction_name(direction);
                    row(
                        ui,
                        &Message::new(labels::element::LENGTH_ALONG)
                            .with("direction", &name)
                            .resolve(),
                        |ui| {
                            let key = format!("block.length.{direction}");
                            let value = standing / factor;
                            if let Some(input) =
                                typed_number(ui, &key, value, None, FIELD_WIDTH, FieldUnit::Length)
                            {
                                let length = super::step_moves::step_value(&input, factor);
                                edits.push(Edit::BlockLength(id, direction, length));
                            }
                            ui.label(egui::RichText::new(&unit).weak());
                        },
                    );
                }
                let total: u64 = block.cells.iter().map(|c| u64::from(*c)).product();
                ui.label(
                    egui::RichText::new(
                        Message::new(labels::element::TOTAL_CELLS)
                            .with("n", total)
                            .resolve(),
                    )
                    .weak(),
                );
            }
        }
        edits
    }

    /// The family as folding lists: Made of, then Part of. Returns the member the pointer
    /// rests on and the one clicked, if any.
    fn show_family(
        &self,
        ui: &mut egui::Ui,
        family: &Family,
        is_block: bool,
    ) -> (Option<Member>, Option<Member>) {
        let model = &self.document.as_ref().expect("open").model;
        let mut met = None;
        let mut clicked = None;
        let mut list = |ui: &mut egui::Ui,
                        id: &str,
                        heading: LabelId,
                        members: Vec<(Member, String)>| {
            if members.is_empty() {
                return;
            }
            egui::CollapsingHeader::new(Message::new(heading).with("n", members.len()).resolve())
                .id_salt(id)
                .default_open(members.len() <= 3)
                .show(ui, |ui| {
                    ui.style_mut().interaction.selectable_labels = false;
                    for (member, text) in members {
                        let response = ui
                            .add(egui::Label::new(text).sense(egui::Sense::click()))
                            .on_hover_cursor(egui::CursorIcon::PointingHand);
                        if response.hovered() {
                            met = Some(member.clone());
                        }
                        if response.clicked() {
                            clicked = Some(member);
                        }
                    }
                });
        };
        let points = |ids: &[VertexId]| -> Vec<(Member, String)> {
            ids.iter()
                .map(|id| {
                    let name = model.vertex(*id).and_then(|v| v.name.clone());
                    (
                        Member::Key(ElementKey::Vertex(*id)),
                        point_label(*id, name.as_deref()),
                    )
                })
                .collect()
        };
        let lines = |ids: &[LineId]| -> Vec<(Member, String)> {
            ids.iter()
                .filter_map(|id| {
                    let line = model.line(*id)?;
                    Some((
                        Member::Key(ElementKey::Line(*id)),
                        line_label((line.start, line.end)),
                    ))
                })
                .collect()
        };
        let faces = |ids: &[FaceId]| -> Vec<(Member, String)> {
            ids.iter()
                .filter_map(|id| {
                    let face = model.face(*id)?;
                    Some((
                        Member::Key(ElementKey::Face(*id)),
                        face_label(&face.vertices),
                    ))
                })
                .collect()
        };
        let blocks = |ids: &[BlockId]| -> Vec<(Member, String)> {
            ids.iter()
                .filter_map(|id| {
                    let block = model.block(*id)?;
                    Some((
                        Member::Key(ElementKey::Block(*id)),
                        block_label(*id, &block.vertices),
                    ))
                })
                .collect()
        };
        let patches = |names: &[String]| -> Vec<(Member, String)> {
            names
                .iter()
                .map(|name| (Member::Key(ElementKey::Patch(name.clone())), name.clone()))
                .collect()
        };
        let regions = |names: &[Option<String>]| -> Vec<(Member, String)> {
            names
                .iter()
                .map(|name| {
                    let text = name.clone().unwrap_or_else(|| {
                        text_src::label(labels::legend::DEFAULT_REGION).to_string()
                    });
                    (Member::Region(name.clone()), text)
                })
                .collect()
        };
        let down = &family.down;
        let up = &family.up;
        let has_down = !(down.points.is_empty() && down.lines.is_empty() && down.faces.is_empty());
        if has_down {
            ui.label(egui::RichText::new(text_src::label(labels::element::MADE_OF)).weak());
            list(
                ui,
                "element_down_faces",
                labels::element::FACES,
                faces(&down.faces),
            );
            list(
                ui,
                "element_down_edges",
                labels::element::EDGES,
                lines(&down.lines),
            );
            list(
                ui,
                "element_down_points",
                labels::element::POINTS,
                points(&down.points),
            );
        }
        ui.label(egui::RichText::new(text_src::label(labels::element::PART_OF)).weak());
        list(
            ui,
            "element_up_edges",
            labels::element::EDGES,
            lines(&up.lines),
        );
        list(
            ui,
            "element_up_faces",
            labels::element::FACES,
            faces(&up.faces),
        );
        if !is_block {
            list(
                ui,
                "element_up_blocks",
                labels::element::BLOCKS,
                blocks(&up.blocks),
            );
        }
        list(
            ui,
            "element_up_patches",
            labels::element::PATCHES,
            patches(&up.patches),
        );
        list(
            ui,
            "element_up_regions",
            labels::element::REGIONS,
            regions(&up.regions),
        );
        // A block is part of no other block; the blocks found above it share a face with it.
        if is_block && !up.blocks.is_empty() {
            ui.label(egui::RichText::new(text_src::label(labels::element::NEIGHBOURS)).weak());
            list(
                ui,
                "element_neighbours",
                labels::element::BLOCKS,
                blocks(&up.blocks),
            );
        }
        (met, clicked)
    }

    /// Lights up the member the pointer rests on in the view, or takes the light away once
    /// it moves off the lists.
    fn meet_member(&mut self, member: Option<Member>) {
        let Some(document) = &self.document else {
            return;
        };
        match member {
            Some(member) => {
                self.lit_reference = None;
                self.highlight = match &member {
                    Member::Key(key) => self.scene.highlight_of(&document.model, key),
                    Member::Region(region) => self
                        .scene
                        .highlight_of_region(&document.model, region.as_deref()),
                    Member::Reference(name) => {
                        self.lit_reference = Some(name.clone());
                        Default::default()
                    }
                };
                self.is_element_lit = true;
            }
            None if self.is_element_lit => {
                self.highlight = Default::default();
                self.lit_reference = None;
                self.is_element_lit = false;
            }
            None => {}
        }
    }

    /// Picks a member, as a click in the legend or the reports panel does: alone, or with
    /// Shift added to the picks or taken out.
    pub(super) fn pick_member(&mut self, member: Member, is_shift_held: bool) {
        match member {
            Member::Region(region) => {
                self.handle_legend_event(LegendEvent::SelectRegion(region), is_shift_held);
            }
            Member::Reference(name) => {
                if is_shift_held {
                    self.selection.toggle_reference(&name);
                } else {
                    self.selection.replace_reference(&name);
                }
            }
            Member::Key(key) => {
                if let Some((kind, elements)) = self.scene.selection_of(&key) {
                    if is_shift_held {
                        self.selection.toggle_all(kind, &elements);
                    } else {
                        self.select_explicitly(kind, &elements);
                    }
                }
            }
        }
    }

    /// Applies an edit typed into the section as one undo step.
    pub(super) fn apply_element_edit(&mut self, edit: Edit) {
        if self.has_step_tree {
            return self.take_element_edit(edit);
        }
        let Some(document) = &self.document else {
            return;
        };
        let model = &document.model;
        let (step, commands): (Message<_>, Vec<ModelCommand>) = match edit {
            Edit::Region(block, name) => {
                self.set_region_of(&[block], name.as_deref());
                return;
            }
            Edit::PointTo(id, to) => (
                Message::new(status::step::MOVE_POINTS),
                commands_to_place_point(model, id, to),
            ),
            Edit::BindCoordinate(id, axis, expression) => {
                return self
                    .apply_element_edit(Edit::BindCoordinates(id, vec![(axis, expression)]));
            }
            Edit::BindCoordinates(id, coordinates) => {
                let factor = self.expression_factor();
                match commands_to_bind_coordinates(model, id, &coordinates, factor) {
                    Ok(commands) => (Message::new(status::step::MOVE_POINTS), commands),
                    Err(problem) => {
                        self.notices.post(Severity::Error, problem);
                        return;
                    }
                }
            }
            Edit::BlockTo(id, to) => (
                Message::new(status::step::MOVE_POINTS),
                commands_to_place_block(model, id, to),
            ),
            Edit::BlockLength(_, _, length) if length.value.is_nan() || length.value <= 0.0 => {
                self.notices.post(
                    Severity::Warning,
                    Message::new(report::steps::LENGTH_NOT_POSITIVE),
                );
                return;
            }
            Edit::BlockLength(id, direction, length) => (
                Message::new(status::step::SET_BLOCK_LENGTH),
                commands_to_set_block_length(model, id, direction, length.value),
            ),
        };
        if !commands.is_empty() {
            self.apply_edit(step, commands);
        }
    }

    /// Gives the shown element its editor: Edit block's for a block, Edit face's for a face,
    /// Edit edge's for an edge, none for a point or nothing. An editor with edits in it is
    /// pending; while it is untouched it is filled from the model again each frame, so an
    /// undo or a change elsewhere shows. In a pending one the counts given by variables
    /// follow them ([`Self::follow_variables_in_editors`]). Another element drops what was pending.
    fn sync_element_editor(&mut self, shown: Option<Subject>) {
        self.follow_variables_in_editors();
        let Some(model) = self.document.as_ref().map(|d| &d.model) else {
            self.close_element_editors();
            return;
        };
        match shown {
            Some(Subject::Block(id)) => {
                let Some(vertices) = model.block(id).map(|b| b.vertices) else {
                    return self.close_element_editors();
                };
                let old = self.block_window.clone().filter(|w| w.block == id);
                if old.as_ref().is_some_and(|w| !w.is_untouched()) {
                    self.is_editor_pending = true;
                    return;
                }
                self.is_editor_pending = false;
                self.open_block_window_on(vertices);
                if let (Some(old), Some(window)) = (old, &mut self.block_window) {
                    window.keep_typing_of(&old);
                }
            }
            Some(Subject::Face(id)) => {
                let Some(key) = model.face(id).map(|f| element_key(&f.vertices)) else {
                    return self.close_element_editors();
                };
                let old = self.face_window.clone().filter(|w| w.face == id);
                if old.as_ref().is_some_and(|w| !w.is_untouched()) {
                    self.is_editor_pending = true;
                    return;
                }
                self.is_editor_pending = false;
                self.open_face_window_on(&key);
                if let (Some(old), Some(window)) = (old, &mut self.face_window) {
                    window.keep_typing_of(&old);
                }
            }
            Some(Subject::Line(id)) => {
                let Some((a, b)) = model.line(id).map(|l| (l.start, l.end)) else {
                    return self.close_element_editors();
                };
                let old = self
                    .edge_window
                    .clone()
                    .filter(|w| element_key(&[w.start, w.end]) == element_key(&[a, b]));
                if old.as_ref().is_some_and(|w| !w.is_untouched()) {
                    self.is_editor_pending = true;
                    return;
                }
                self.is_editor_pending = false;
                self.open_edge_window_on(a, b);
                if let (Some(old), Some(window)) = (old, &mut self.edge_window) {
                    window.keep_typing_of(&old);
                }
            }
            Some(Subject::Point(_)) | None => self.close_element_editors(),
        }
    }

    /// Works out the counts of the open editors that expressions give, so an edit waiting for
    /// Apply has what the variables are now, not what they were when it was typed. One whose
    /// expression no longer works (its variable is gone) stays as a plain number.
    fn follow_variables_in_editors(&mut self) {
        let block = self.block_window.as_mut().into_iter();
        let block = block.flat_map(|w| w.counts.iter_mut().zip(&mut w.links));
        let face = self.face_window.as_mut().into_iter();
        let face = face.flat_map(|w| w.counts.iter_mut().zip(&mut w.links));
        for (count, link) in block.chain(face) {
            let Some(expression) = link else { continue };
            match foam_dict::expressions::evaluate(expression, &self.variable_values.1) {
                Ok(value) => {
                    *count = value
                        .value()
                        .round()
                        .clamp(1.0, f64::from(super::block_window::MAX_CELLS))
                        as u32
                }
                Err(_) => *link = None,
            }
        }
    }

    /// Calls the variable `old` by its `new` name in the open editors.
    pub(super) fn rename_in_editors(&mut self, old: &str, new: &str) {
        let block = self.block_window.as_mut().into_iter();
        let face = self.face_window.as_mut().into_iter();
        let links = block
            .flat_map(|w| w.links.iter_mut().chain(&mut w.opening_links))
            .chain(face.flat_map(|w| w.links.iter_mut().chain(&mut w.opening_links)));
        for expression in links.flatten() {
            *expression = foam_dict::expressions::renamed(expression, old, new);
        }
    }

    /// Drops the Element section's editors and anything pending in them.
    pub(super) fn close_element_editors(&mut self) {
        self.block_window = None;
        self.face_window = None;
        self.edge_window = None;
        self.is_editor_pending = false;
    }

    /// Draws the editor of `subject`.
    fn show_element_editor(&mut self, ui: &mut egui::Ui, subject: Subject) {
        let is_shown = match subject {
            Subject::Block(_) => self.block_window.is_some(),
            Subject::Face(_) => self.face_window.is_some(),
            Subject::Line(_) => self.edge_window.is_some(),
            Subject::Point(_) => false,
        };
        if !is_shown {
            return;
        }
        ui.separator();
        match subject {
            Subject::Block(_) => self.show_block_editor(ui),
            Subject::Face(_) => self.show_face_editor(ui),
            Subject::Line(_) => self.show_edge_editor(ui),
            Subject::Point(_) => {}
        }
        ui.add_space(4.0);
    }

    /// After an Edit command opened an editor: picks its element (so the section shows it),
    /// switches the side panel on if it was off, and opens the Element section and scrolls
    /// it into view.
    pub(super) fn focus_element_editor(&mut self) {
        let Some(model) = self.document.as_ref().map(|d| &d.model) else {
            return;
        };
        let picked = if let Some(window) = &self.block_window {
            model
                .block(window.block)
                .map(|b| (ElementKind::Block, element_key(&b.vertices)))
        } else if let Some(window) = &self.face_window {
            model
                .face(window.face)
                .map(|f| (ElementKind::Face, element_key(&f.vertices)))
        } else {
            self.edge_window
                .as_ref()
                .map(|w| (ElementKind::Line, element_key(&[w.start, w.end])))
        };
        let Some((kind, key)) = picked else {
            return;
        };
        self.select_explicitly(kind, &[key]);
        if self.has_fields_of_editor() {
            self.step_tree.open = None;
        }
        self.is_editor_pending = false;
        if !self.session.settings().viewport.shows_side_panel {
            let problem = self
                .session
                .update_viewport_preferences(|p| p.shows_side_panel = true);
            self.settle_save(report::program::SETTINGS_NOT_SAVED, problem);
        }
        self.is_element_focused = true;
    }
}

/// Apply and Cancel, for an editor with something pending; which was clicked.
pub(super) fn pending_bar(ui: &mut egui::Ui) -> (bool, bool) {
    ui.horizontal(|ui| {
        let is_applied = ui.button(text_src::label(labels::common::APPLY)).clicked();
        let is_cancelled = ui.button(text_src::label(labels::common::CANCEL)).clicked();
        (is_applied, is_cancelled)
    })
    .inner
}
