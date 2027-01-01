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

use crate::editing::PointMap;
use crate::editing::edge_shapes::{edge_shape, handle_points};
use crate::selection::ControlPoint;
use glam::DVec3;
use mesh_model::{BlockId, BlockMeshModel, ElementKey, FaceId, LineId, VertexId};
use text_src::{LabelId, Message, labels};

use super::ViewportApp;
use super::tool_dialog::field_text;
use crate::editing::element_info::{Family, Subject, block_lengths, family_of};
use crate::editing::patches::faces_of_keys;
use crate::editing::steps::StepValue;
use crate::selection::{ElementKind, element_key};
use crate::ui::help::HelpHover;
use crate::ui::number_field::{FieldUnit, confirmed_number, typed_number, typed_text};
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

/// The name of control point `point`, which is `at`, and its place; where it is to go, once a
/// coordinate was typed.
pub(super) fn control_point_fields(
    ui: &mut egui::Ui,
    point: ControlPoint,
    at: DVec3,
    factor: f64,
    unit: &str,
) -> Option<DVec3> {
    let [a, b] = point.edge;
    let name = Message::new(labels::element::CONTROL_POINT)
        .with("n", point.index + 1)
        .with("edge", line_label((a, b)));
    title(ui, name.resolve());
    let mut typed = None;
    row(ui, text_src::label(labels::element::POSITION), |ui| {
        typed = position_fields(ui, "control.at", at, factor, unit);
    });
    typed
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

/// The name and measures of one element, and what is typed into them.
struct ElementFields<'a> {
    model: &'a BlockMeshModel,
    /// Metres in the shown unit.
    factor: f64,
    /// Metres in the unit expressions use, the dictionary's.
    expression_factor: f64,
    unit: &'a str,
    edits: Vec<Edit>,
}

/// The element's name, over its measures.
fn title(ui: &mut egui::Ui, name: String) {
    ui.label(egui::RichText::new(name).strong());
}

impl ElementFields<'_> {
    /// Where a point is.
    fn at(&self, id: VertexId) -> DVec3 {
        (self.model.vertex(id)).map_or(DVec3::ZERO, |v| v.world_position)
    }

    /// A position as text, in the shown unit.
    fn shown(&self, p: DVec3) -> String {
        let [x, y, z] = (p / self.factor).to_array().map(field_text);
        format!("{x} {y} {z} {}", self.unit)
    }

    /// A point's coordinates. Each keeps an expression of variables.
    fn show_point(&mut self, ui: &mut egui::Ui, id: VertexId) {
        let name = self.model.vertex(id).and_then(|v| v.name.clone());
        title(ui, point_label(id, name.as_deref()));
        row(ui, text_src::label(labels::element::POSITION), |ui| {
            let bounds = self.model.settings().point_expressions.get(&id);
            let position = self.at(id);
            for (i, axis) in ["x", "y", "z"].into_iter().enumerate() {
                let colour = crate::viewport::gizmos::axes::axis_colour(mesh_model::Axis::ALL[i]);
                ui.label(egui::RichText::new(axis).color(colour));
                let bound = (bounds.and_then(|b| b[i].as_ref())).map(|b| b.expression.as_str());
                let Some(input) = confirmed_number(
                    ui,
                    &format!("point.{axis}"),
                    position[i] / self.factor,
                    bound,
                    POSITION_FIELD_WIDTH,
                    FieldUnit::Length,
                ) else {
                    continue;
                };
                self.edits
                    .push(if let Some(expression) = input.expression() {
                        Edit::BindCoordinate(id, i, expression.to_string())
                    } else if bound.is_some() {
                        let in_dictionary = input.value() * self.factor / self.expression_factor;
                        Edit::BindCoordinate(id, i, in_dictionary.to_string())
                    } else {
                        let mut to = position;
                        to[i] = input.value() * self.factor;
                        Edit::PointTo(id, to)
                    });
            }
            ui.weak(self.unit);
        });
    }

    /// An edge's length, ends and middle.
    fn show_line(&self, ui: &mut egui::Ui, id: LineId) {
        let Some(line) = self.model.line(id) else {
            return;
        };
        let (p, q) = (self.at(line.start), self.at(line.end));
        let samples = mesh_model::points_along(p, q, &line.shape, 64);
        let length: f64 = samples.windows(2).map(|w| w[0].distance(w[1])).sum();
        title(ui, line_label((line.start, line.end)));
        row(ui, text_src::label(labels::element::LENGTH), |ui| {
            ui.label(format!(
                "{} {}",
                field_text(length / self.factor),
                self.unit
            ));
        });
        row(ui, text_src::label(labels::element::ENDS), |ui| {
            ui.label(format!("{}  ·  {}", self.shown(p), self.shown(q)));
        });
        if let Some(middle) = samples.get(samples.len() / 2) {
            row(ui, text_src::label(labels::element::MIDPOINT), |ui| {
                ui.label(self.shown(*middle));
            });
        }
    }

    /// The middle of a face's corners.
    fn show_face(&self, ui: &mut egui::Ui, id: FaceId) {
        let Some(face) = self.model.face(id) else {
            return;
        };
        title(ui, face_label(&face.vertices));
        let corners = face.vertices.iter().map(|v| self.at(*v));
        let centre = corners.sum::<DVec3>() / face.vertices.len().max(1) as f64;
        row(ui, text_src::label(labels::element::CENTRE), |ui| {
            ui.label(self.shown(centre));
        });
    }

    /// A block's region, place, lengths and number of cells.
    fn show_block(&mut self, ui: &mut egui::Ui, id: BlockId) {
        let Some(block) = self.model.block(id) else {
            return;
        };
        title(ui, block_label(id, &block.vertices));
        self.show_region(ui, id, block.zone.as_deref().unwrap_or_default());
        row(ui, text_src::label(labels::element::POINT_0), |ui| {
            let p0 = self.at(block.vertices[0]);
            if let Some(to) = position_fields(ui, "block.at", p0, self.factor, self.unit) {
                self.edits.push(Edit::BlockTo(id, to));
            }
        });
        let lengths = block_lengths(self.model, id).unwrap_or_default();
        for (direction, standing) in lengths.into_iter().enumerate() {
            let name = Message::new(labels::element::LENGTH_ALONG)
                .with("direction", direction_name(direction))
                .resolve();
            row(ui, &name, |ui| {
                let (key, value) = (format!("block.length.{direction}"), standing / self.factor);
                let input = typed_number(ui, &key, value, None, FIELD_WIDTH, FieldUnit::Length);
                if let Some(input) = input {
                    let length = super::step_moves::step_value(&input, self.factor);
                    self.edits.push(Edit::BlockLength(id, direction, length));
                }
                ui.weak(self.unit);
            });
        }
        let total = Message::new(labels::element::TOTAL_CELLS).with("n", block.n_cells());
        ui.weak(total.resolve());
    }

    /// The region of block `id`, typed or picked from the mesh's.
    fn show_region(&mut self, ui: &mut egui::Ui, id: BlockId, current: &str) {
        let default = text_src::label(labels::legend::DEFAULT_REGION);
        let mut put_into = |region: String| {
            let region = (!region.is_empty()).then_some(region);
            self.edits.push(Edit::Region(id, region));
        };
        row(ui, text_src::label(labels::element::REGION), |ui| {
            let width = FIELD_WIDTH * 2.0;
            let (_, typed) = typed_text(ui, "block.region", current, width, false, default);
            if let Some(typed) = typed {
                put_into(typed);
            }
            let list = egui::ComboBox::from_id_salt("element_region_pick")
                .selected_text("")
                .width(18.0);
            let shown = list.show_ui(ui, |ui| {
                let names = crate::editing::regions::region_names(self.model);
                for name in std::iter::once(String::new()).chain(names) {
                    let label = if name.is_empty() { default } else { &name };
                    let is_current = current == name;
                    if ui.selectable_label(is_current, label).clicked() && !is_current {
                        put_into(name);
                    }
                }
            });
            shown.response.help(text_src::help::edit_block::REGION_PICK);
        });
    }
}

/// The lists of what an element is made of and part of.
struct FamilyLists<'a> {
    model: &'a BlockMeshModel,
    /// The member the pointer rests on.
    met: Option<Member>,
    /// The member that was clicked.
    clicked: Option<Member>,
}

impl FamilyLists<'_> {
    /// Shows the family as folding lists: Made of, then Part of. A block is part of no other
    /// block: those found with it share a face, and are its neighbours.
    fn show(&mut self, ui: &mut egui::Ui, family: &Family, is_block: bool) {
        let (down, up) = (&family.down, &family.up);
        if !(down.points.is_empty() && down.lines.is_empty() && down.faces.is_empty()) {
            ui.weak(text_src::label(labels::element::MADE_OF));
            let faces = down.faces.iter().map(|id| ElementKey::Face(*id));
            self.list(ui, "element_down_faces", labels::element::FACES, faces);
            let lines = down.lines.iter().map(|id| ElementKey::Line(*id));
            self.list(ui, "element_down_edges", labels::element::EDGES, lines);
            let points = down.points.iter().map(|id| ElementKey::Vertex(*id));
            self.list(ui, "element_down_points", labels::element::POINTS, points);
        }
        ui.weak(text_src::label(labels::element::PART_OF));
        let lines = up.lines.iter().map(|id| ElementKey::Line(*id));
        self.list(ui, "element_up_edges", labels::element::EDGES, lines);
        let faces = up.faces.iter().map(|id| ElementKey::Face(*id));
        self.list(ui, "element_up_faces", labels::element::FACES, faces);
        let blocks = || up.blocks.iter().map(|id| ElementKey::Block(*id));
        if !is_block {
            self.list(ui, "element_up_blocks", labels::element::BLOCKS, blocks());
        }
        let patches = up.patches.iter().cloned().map(ElementKey::Patch);
        self.list(ui, "element_up_patches", labels::element::PATCHES, patches);
        let regions = up.regions.iter().map(|name| {
            let default = || text_src::label(labels::legend::DEFAULT_REGION).to_string();
            let text = name.clone().unwrap_or_else(default);
            (Member::Region(name.clone()), text)
        });
        self.rows(
            ui,
            "element_up_regions",
            labels::element::REGIONS,
            regions.collect(),
        );
        if is_block && !up.blocks.is_empty() {
            ui.weak(text_src::label(labels::element::NEIGHBOURS));
            self.list(ui, "element_neighbours", labels::element::BLOCKS, blocks());
        }
    }

    /// A list of elements or patches by their names.
    fn list(
        &mut self,
        ui: &mut egui::Ui,
        id: &str,
        heading: LabelId,
        keys: impl Iterator<Item = ElementKey>,
    ) {
        let members = keys
            .filter_map(|key| Some((Member::Key(key.clone()), self.name_of(&key)?)))
            .collect();
        self.rows(ui, id, heading, members);
    }

    /// The name of an element or a patch; `None` if it is gone.
    fn name_of(&self, key: &ElementKey) -> Option<String> {
        let model = self.model;
        Some(match key {
            ElementKey::Vertex(id) => {
                let name = model.vertex(*id).and_then(|v| v.name.as_deref());
                point_label(*id, name)
            }
            ElementKey::Line(id) => {
                let line = model.line(*id)?;
                line_label((line.start, line.end))
            }
            ElementKey::Face(id) => face_label(&model.face(*id)?.vertices),
            ElementKey::Block(id) => block_label(*id, &model.block(*id)?.vertices),
            ElementKey::Patch(name) => name.clone(),
            ElementKey::Settings => return None,
        })
    }

    /// A folding list, open if it is short; nothing without members.
    fn rows(
        &mut self,
        ui: &mut egui::Ui,
        id: &str,
        heading: LabelId,
        members: Vec<(Member, String)>,
    ) {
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
                        self.met = Some(member.clone());
                    }
                    if response.clicked() {
                        self.clicked = Some(member);
                    }
                }
            });
    }
}

impl ViewportApp {
    /// The one picked element, if exactly one is picked; else how many are.
    pub(super) fn element_subject(&self) -> Result<Subject, usize> {
        let picks = self.pick.selection.in_pick_order(&[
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
        if shown != self.section.last_subject {
            self.section.last_subject = shown;
            self.inventory.reveal = shown;
        }
        self.sync_element_editor(shown);
        let is_focused = std::mem::take(&mut self.section.is_focused);
        let mut edits = Vec::new();
        let mut met = None;
        let mut clicked = None;
        let control_point = self.single_control_point();
        let mut moved_control_point = None;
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
                if self.section.is_pending || !self.has_fields_of_editor() {
                    self.show_element_editor(ui, subject);
                }
                let model = &self.document.as_ref().expect("open").model;
                let is_block = matches!(subject, Subject::Block(_));
                let mut lists = FamilyLists {
                    model,
                    met: None,
                    clicked: None,
                };
                lists.show(ui, &family_of(model, subject), is_block);
                (met, clicked) = (lists.met, lists.clicked);
            }
            (None, Err(0)) if let Some((point, at)) = control_point => {
                let (factor, unit) = (self.metres_per_unit(), self.unit_label());
                let typed = control_point_fields(ui, point, at, factor, &unit);
                moved_control_point = typed.map(|to| to - at);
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
        let from_inventory = self.inventory.met.take();
        self.meet_member(met.or(from_inventory));
        if let Some(member) = clicked {
            let is_shift_held = ctx.input(|i| i.modifiers.shift);
            self.pick_member(member, is_shift_held);
        }
        for edit in edits {
            self.apply_element_edit(edit);
        }
        if let Some(delta) = moved_control_point {
            self.take_moved_control_points(&PointMap::Translate(delta));
        }
    }

    /// The control point that is picked alone, and where it is.
    pub(super) fn single_control_point(&self) -> Option<(ControlPoint, DVec3)> {
        let picked = self.pick.selection.control_points();
        let point = picked.first().copied().filter(|_| picked.len() == 1)?;
        let [a, b] = point.edge;
        let (start, end, shape) = edge_shape(&self.document.as_ref()?.model, a, b)?;
        let at = handle_points(start, end, &shape)
            .get(point.index)
            .copied()?;
        Some((point, at))
    }

    /// The name and measure fields of `subject`; the edits typed this frame.
    fn show_element_fields(&self, ui: &mut egui::Ui, subject: Subject) -> Vec<Edit> {
        let unit = self.unit_label();
        let mut fields = ElementFields {
            model: &self.document.as_ref().expect("open").model,
            factor: self.metres_per_unit(),
            expression_factor: self.expression_factor(),
            unit: &unit,
            edits: Vec::new(),
        };
        match subject {
            Subject::Point(id) => fields.show_point(ui, id),
            Subject::Line(id) => fields.show_line(ui, id),
            Subject::Face(id) => fields.show_face(ui, id),
            Subject::Block(id) => fields.show_block(ui, id),
        }
        fields.edits
    }

    /// Lights up the member the pointer rests on in the view, or takes the light away once
    /// it moves off the lists.
    fn meet_member(&mut self, member: Option<Member>) {
        let Some(document) = &self.document else {
            return;
        };
        match member {
            Some(member) => {
                self.pick.lit_reference = None;
                self.pick.highlight = match &member {
                    Member::Key(key) => self.scene.highlight_of(&document.model, key),
                    Member::Region(region) => self
                        .scene
                        .highlight_of_region(&document.model, region.as_deref()),
                    Member::Reference(name) => {
                        self.pick.lit_reference = Some(name.clone());
                        Default::default()
                    }
                };
                self.section.is_lit = true;
            }
            None if self.section.is_lit => {
                self.pick.highlight = Default::default();
                self.pick.lit_reference = None;
                self.section.is_lit = false;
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
                    self.pick.selection.toggle_reference(&name);
                } else {
                    self.pick.selection.replace_reference(&name);
                }
            }
            Member::Key(key) => {
                if let Some((kind, elements)) = self.scene.selection_of(&key) {
                    if is_shift_held {
                        self.pick.selection.toggle_all(kind, &elements);
                    } else {
                        self.select_explicitly(kind, &elements);
                    }
                }
            }
        }
    }

    /// Applies an edit typed into the section as one undo step.
    pub(super) fn apply_element_edit(&mut self, edit: Edit) {
        self.take_element_edit(edit)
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
                let old = self.windows.block.clone().filter(|w| w.block == id);
                if old.as_ref().is_some_and(|w| !w.is_untouched()) {
                    self.section.is_pending = true;
                    return;
                }
                self.section.is_pending = false;
                self.open_block_window_on(vertices);
                if let (Some(old), Some(window)) = (old, &mut self.windows.block) {
                    window.keep_typing_of(&old);
                }
            }
            Some(Subject::Face(id)) => {
                let Some(key) = model.face(id).map(|f| element_key(&f.vertices)) else {
                    return self.close_element_editors();
                };
                let old = self.windows.face.clone().filter(|w| w.face == id);
                if old.as_ref().is_some_and(|w| !w.is_untouched()) {
                    self.section.is_pending = true;
                    return;
                }
                self.section.is_pending = false;
                self.open_face_window_on(&key);
                if let (Some(old), Some(window)) = (old, &mut self.windows.face) {
                    window.keep_typing_of(&old);
                }
            }
            Some(Subject::Line(id)) => {
                let Some((a, b)) = model.line(id).map(|l| (l.start, l.end)) else {
                    return self.close_element_editors();
                };
                let old = self
                    .windows
                    .edge
                    .clone()
                    .filter(|w| element_key(&[w.start, w.end]) == element_key(&[a, b]));
                if old.as_ref().is_some_and(|w| !w.is_untouched()) {
                    self.section.is_pending = true;
                    return;
                }
                self.section.is_pending = false;
                self.open_edge_window_on(a, b);
                if let (Some(old), Some(window)) = (old, &mut self.windows.edge) {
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
        let block = self.windows.block.as_mut().into_iter();
        let block = block.flat_map(|w| w.counts.iter_mut().zip(&mut w.links));
        let face = self.windows.face.as_mut().into_iter();
        let face = face.flat_map(|w| w.counts.iter_mut().zip(&mut w.links));
        for (count, link) in block.chain(face) {
            let Some(expression) = link else { continue };
            match foam_dict::expressions::evaluate(expression, &self.variables.values.1) {
                Ok(value) => {
                    *count = value
                        .value()
                        .round()
                        .clamp(1.0, f64::from(mesh_model::MOST_CELLS_ALONG))
                        as u32
                }
                Err(_) => *link = None,
            }
        }
    }

    /// Calls the variable `old` by its `new` name in the open editors.
    pub(super) fn rename_in_editors(&mut self, old: &str, new: &str) {
        let block = self.windows.block.as_mut().into_iter();
        let face = self.windows.face.as_mut().into_iter();
        let links = block
            .flat_map(|w| w.links.iter_mut().chain(&mut w.opening_links))
            .chain(face.flat_map(|w| w.links.iter_mut().chain(&mut w.opening_links)));
        for expression in links.flatten() {
            *expression = foam_dict::expressions::renamed(expression, old, new);
        }
    }

    /// Drops the Element section's editors and anything pending in them.
    pub(super) fn close_element_editors(&mut self) {
        self.windows.block = None;
        self.windows.face = None;
        self.windows.edge = None;
        self.section.is_pending = false;
    }

    /// Draws the editor of `subject`.
    fn show_element_editor(&mut self, ui: &mut egui::Ui, subject: Subject) {
        let is_shown = match subject {
            Subject::Block(_) => self.windows.block.is_some(),
            Subject::Face(_) => self.windows.face.is_some(),
            Subject::Line(_) => self.windows.edge.is_some(),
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
        let picked = if let Some(window) = &self.windows.block {
            model
                .block(window.block)
                .map(|b| (ElementKind::Block, element_key(&b.vertices)))
        } else if let Some(window) = &self.windows.face {
            model
                .face(window.face)
                .map(|f| (ElementKind::Face, element_key(&f.vertices)))
        } else {
            self.windows
                .edge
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
        self.section.is_pending = false;
        if !self.settings.session.settings().viewport.shows_side_panel {
            self.change_viewport_preferences(|p| p.shows_side_panel = true);
        }
        self.section.is_focused = true;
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
