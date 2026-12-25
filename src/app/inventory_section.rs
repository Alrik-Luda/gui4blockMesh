//! The side panel's Inventory section: the whole model, by type or as a tree.
//!
//! - By type: one folding list per kind (points, edges, faces, blocks, patches, regions).
//! - By hierarchy: region → block → face → edge → point, patch → face → …, and a branch
//!   for the points, edges and faces that are in no block.
//!
//! Entries behave like the Element section's family lists: the pointer lights an entry up
//! in the view, a click picks it, Shift and click adds it or takes it out. Elements in no
//! block are marked. The inventory is worked out only while the section is open.

use mesh_model::{BlockId, BlockMeshModel, ElementKey, FaceId, LineId, VertexId};
use text_src::{LabelId, Message, help, labels};

use super::ViewportApp;
use super::element_section::Member;
use crate::editing::element_info::Subject;
use crate::editing::inventory::{
    Inventory, Node, faces_of_block, lines_of_face, path_to, points_of_line,
};
use crate::ui::help::HelpHover;
use crate::viewport::scene::{block_label, face_label, line_label, point_label};

/// The tallest the section's lists get before they scroll, in points.
const MAX_LIST_HEIGHT: f32 = 360.0;

/// What the pointer met and clicked in the section this frame, and the element to reveal.
#[derive(Default)]
struct Outcome {
    /// The entry the pointer rests on.
    met: Option<Member>,
    /// The entry clicked.
    clicked: Option<Member>,
    /// The element just picked, to open the way to and scroll to (this frame only).
    reveal: Option<ElementKey>,
    /// The tree nodes on the way to it, from the top.
    path: Vec<Node>,
    /// Where its line is (its top, on screen), once drawn.
    revealed_at: Option<f32>,
}

impl Outcome {
    /// Notes where `entry`'s line starts if it is the element to reveal.
    fn note(&mut self, entry: &Entry, top: f32) {
        if self.revealed_at.is_none()
            && self
                .reveal
                .as_ref()
                .is_some_and(|key| entry.member == Member::Key(key.clone()))
        {
            self.revealed_at = Some(top);
        }
    }

    /// True if the element to reveal is of the kind `is_kind` accepts.
    fn reveals_kind(&self, is_kind: fn(&ElementKey) -> bool) -> bool {
        self.reveal.as_ref().is_some_and(is_kind)
    }

    /// True if `node` is the one to open at `depth` on the way to the revealed element.
    fn is_on_path(&self, depth: usize, node: &Node) -> bool {
        self.reveal.is_some() && self.path.get(depth) == Some(node)
    }
}

/// The key of a subject.
fn key_of(subject: Subject) -> ElementKey {
    match subject {
        Subject::Point(id) => ElementKey::Vertex(id),
        Subject::Line(id) => ElementKey::Line(id),
        Subject::Face(id) => ElementKey::Face(id),
        Subject::Block(id) => ElementKey::Block(id),
    }
}

/// One entry: its member, its text, and whether it is in no block.
struct Entry {
    member: Member,
    text: String,
    is_loose: bool,
}

/// The entry of an element (a point, an edge, a face or a block).
fn entry_of(model: &BlockMeshModel, inventory: &Inventory, key: ElementKey) -> Option<Entry> {
    let (text, is_loose) = match &key {
        ElementKey::Vertex(id) => {
            let name = model.vertex(*id)?.name.clone();
            (
                point_label(*id, name.as_deref()),
                inventory.loose_points.contains(id),
            )
        }
        ElementKey::Line(id) => {
            let line = model.line(*id)?;
            (
                line_label((line.start, line.end)),
                inventory.loose_lines.contains(id),
            )
        }
        ElementKey::Face(id) => (
            face_label(&model.face(*id)?.vertices),
            inventory.loose_faces.contains(id),
        ),
        ElementKey::Block(id) => (block_label(*id, &model.block(*id)?.vertices), false),
        _ => return None,
    };
    Some(Entry {
        member: Member::Key(key),
        text,
        is_loose,
    })
}

/// The model's reference planes and axes as entries: their name and kind.
fn reference_entries(model: &BlockMeshModel) -> Vec<Entry> {
    model
        .settings()
        .references
        .iter()
        .map(|reference| {
            let kind = if reference.is_plane() {
                labels::references::PLANE
            } else {
                labels::references::AXIS
            };
            Entry {
                member: Member::Reference(reference.name.clone()),
                text: format!(
                    "{} ({})",
                    reference.name,
                    text_src::label(kind).to_lowercase()
                ),
                is_loose: false,
            }
        })
        .collect()
}

/// A region's name on screen.
fn region_name(region: &Option<String>) -> String {
    region
        .clone()
        .unwrap_or_else(|| text_src::label(labels::legend::DEFAULT_REGION).to_string())
}

/// The view switch and the counts.
fn show_inventory_header(ui: &mut egui::Ui, is_by_hierarchy: &mut bool, inventory: &Inventory) {
    ui.horizontal(|ui| {
        ui.selectable_value(
            is_by_hierarchy,
            false,
            text_src::label(labels::inventory::BY_TYPE),
        )
        .help(help::inventory::BY_TYPE);
        ui.selectable_value(
            is_by_hierarchy,
            true,
            text_src::label(labels::inventory::BY_HIERARCHY),
        )
        .help(help::inventory::BY_HIERARCHY);
    });
    ui.weak(
        Message::new(labels::inventory::SUMMARY)
            .with("points", inventory.points.len())
            .with("edges", inventory.lines.len())
            .with("faces", inventory.faces.len())
            .with("blocks", inventory.blocks.len())
            .resolve(),
    );
    if inventory.n_loose() > 0 {
        ui.colored_label(
            ui.visuals().warn_fg_color,
            Message::new(labels::inventory::N_LOOSE)
                .with("n", inventory.n_loose())
                .resolve(),
        );
    }
}

impl ViewportApp {
    /// The Inventory section of the side panel.
    pub(super) fn show_inventory_section(&mut self, ctx: &egui::Context, ui: &mut egui::Ui) {
        if self.document.is_none() {
            return;
        }
        let mut outcome = Outcome::default();
        let mut is_by_hierarchy = self.is_inventory_by_hierarchy;
        let reveal = self.inventory_reveal.take();
        let scroll_to = self.inventory_scroll_to.take();
        // Collapsed until opened: a long list would push the panel's dialogs down. Only the
        // drawing stops: the list is built from the model each frame it shows, so it is
        // current the moment it opens.
        let is_open = self.is_inventory_open;
        let header = egui::CollapsingHeader::new(
            egui::RichText::new(text_src::label(labels::inventory::INVENTORY)).strong(),
        )
        .id_salt("side_panel_inventory")
        .open(Some(is_open))
        .show(ui, |ui| {
            crate::ui::help::panel_area(ui, help::inventory::WINDOW);
            let model = &self.document.as_ref().expect("open").model;
            let inventory = Inventory::of(model);
            show_inventory_header(ui, &mut is_by_hierarchy, &inventory);
            if let Some(subject) = reveal {
                outcome.reveal = Some(key_of(subject));
                if is_by_hierarchy {
                    outcome.path = path_to(model, subject);
                }
            }
            let mut area = egui::ScrollArea::vertical()
                .id_salt("inventory_lists")
                .max_height(MAX_LIST_HEIGHT)
                // Inside the panel's scrolling the room left is no guide: long lists get
                // their full height, short ones shrink to their content.
                .min_scrolled_height(MAX_LIST_HEIGHT)
                .auto_shrink([false, true]);
            if let Some(offset) = scroll_to {
                area = area.vertical_scroll_offset(offset);
            }
            let shown = area.show(ui, |ui| {
                ui.style_mut().interaction.selectable_labels = false;
                if inventory.points.is_empty() {
                    ui.weak(text_src::label(labels::inventory::EMPTY));
                } else if is_by_hierarchy {
                    self.show_inventory_tree(ui, model, &inventory, &mut outcome);
                } else {
                    self.show_inventory_by_type(ui, model, &inventory, &mut outcome);
                }
            });
            // Scroll the lists (not the panel) to the revealed line next frame, with two
            // lines above it, unless it is in sight already.
            let row_height = ui.spacing().interact_size.y;
            let view = shown.inner_rect;
            if let Some(top) = outcome.revealed_at
                && !(view.top()..=view.bottom() - row_height).contains(&top)
            {
                let in_content = top - view.top() + shown.state.offset.y;
                self.inventory_scroll_to = Some((in_content - 2.0 * row_height).max(0.0));
            }
        });
        if header.header_response.clicked() {
            self.is_inventory_open = !is_open;
            // Opening shows the element picked while it was collapsed.
            if !is_open {
                self.inventory_reveal = self.last_element_subject;
            }
        }
        ui.add_space(6.0);
        self.is_inventory_by_hierarchy = is_by_hierarchy;
        self.inventory_met = outcome.met;
        if let Some(member) = outcome.clicked {
            let is_shift_held = ctx.input(|i| i.modifiers.shift);
            self.pick_member(member, is_shift_held);
        }
    }

    /// One entry as a line: lit while picked, marked if in no block.
    fn inventory_row(&self, ui: &mut egui::Ui, entry: &Entry, outcome: &mut Outcome) {
        let is_picked = match &entry.member {
            Member::Key(key) => self
                .scene
                .selection_of(key)
                .is_some_and(|(kind, elements)| {
                    elements
                        .iter()
                        .all(|element| self.selection.is_covered(kind, element))
                }),
            Member::Region(_) => false,
            Member::Reference(name) => self.selection.references().contains(name),
        };
        let mut text = egui::text::LayoutJob::default();
        text.append(
            &entry.text,
            0.0,
            egui::TextFormat {
                color: ui.visuals().text_color(),
                ..Default::default()
            },
        );
        if entry.is_loose {
            text.append(
                text_src::label(labels::inventory::LOOSE),
                8.0,
                egui::TextFormat {
                    color: ui.visuals().warn_fg_color,
                    ..Default::default()
                },
            );
        }
        let response = ui
            .selectable_label(is_picked, text)
            .on_hover_cursor(egui::CursorIcon::PointingHand);
        if response.hovered() {
            outcome.met = Some(entry.member.clone());
        }
        if response.clicked() {
            outcome.clicked = Some(entry.member.clone());
        }
    }

    /// A folding list of entries; only the lines in view are laid out, so long lists stay
    /// quick.
    fn inventory_list(
        &self,
        ui: &mut egui::Ui,
        id: &str,
        heading: String,
        entries: impl ExactSizeIterator<Item = Entry>,
        reveals: bool,
        outcome: &mut Outcome,
    ) {
        if entries.len() == 0 {
            return;
        }
        egui::CollapsingHeader::new(heading)
            .id_salt(id)
            .default_open(false)
            .open(reveals.then_some(true))
            .show(ui, |ui| {
                let row_height = ui.spacing().interact_size.y;
                for entry in entries {
                    let next = egui::Rect::from_min_size(
                        ui.cursor().min,
                        egui::vec2(ui.available_width(), row_height),
                    );
                    outcome.note(&entry, next.top());
                    if ui.is_rect_visible(next) {
                        self.inventory_row(ui, &entry, outcome);
                    } else {
                        ui.allocate_space(egui::vec2(1.0, row_height));
                    }
                }
            });
    }

    /// A list's heading: its count, and how many are in no block if any are.
    fn list_heading(n: usize, n_loose: usize, plain: LabelId, with_loose: LabelId) -> String {
        if n_loose == 0 {
            Message::new(plain).with("n", n).resolve()
        } else {
            Message::new(with_loose)
                .with("n", n)
                .with("loose", n_loose)
                .resolve()
        }
    }

    /// By type: one folding list per kind.
    fn show_inventory_by_type(
        &self,
        ui: &mut egui::Ui,
        model: &BlockMeshModel,
        inventory: &Inventory,
        outcome: &mut Outcome,
    ) {
        let keys = |keys: Vec<ElementKey>| -> Vec<Entry> {
            keys.into_iter()
                .filter_map(|key| entry_of(model, inventory, key))
                .collect()
        };
        let points = keys(
            inventory
                .points
                .iter()
                .map(|id| ElementKey::Vertex(*id))
                .collect(),
        );
        let lines = keys(
            inventory
                .lines
                .iter()
                .map(|id| ElementKey::Line(*id))
                .collect(),
        );
        let faces = keys(
            inventory
                .faces
                .iter()
                .map(|id| ElementKey::Face(*id))
                .collect(),
        );
        let blocks = keys(
            inventory
                .blocks
                .iter()
                .map(|id| ElementKey::Block(*id))
                .collect(),
        );
        let heading = Self::list_heading(
            points.len(),
            inventory.loose_points.len(),
            labels::element::POINTS,
            labels::inventory::POINTS_LOOSE,
        );
        self.inventory_list(
            ui,
            "inventory_points",
            heading,
            points.into_iter(),
            outcome.reveals_kind(|k| matches!(k, ElementKey::Vertex(_))),
            outcome,
        );
        let heading = Self::list_heading(
            lines.len(),
            inventory.loose_lines.len(),
            labels::element::EDGES,
            labels::inventory::EDGES_LOOSE,
        );
        self.inventory_list(
            ui,
            "inventory_edges",
            heading,
            lines.into_iter(),
            outcome.reveals_kind(|k| matches!(k, ElementKey::Line(_))),
            outcome,
        );
        let heading = Self::list_heading(
            faces.len(),
            inventory.loose_faces.len(),
            labels::element::FACES,
            labels::inventory::FACES_LOOSE,
        );
        self.inventory_list(
            ui,
            "inventory_faces",
            heading,
            faces.into_iter(),
            outcome.reveals_kind(|k| matches!(k, ElementKey::Face(_))),
            outcome,
        );
        let heading = Message::new(labels::element::BLOCKS)
            .with("n", blocks.len())
            .resolve();
        self.inventory_list(
            ui,
            "inventory_blocks",
            heading,
            blocks.into_iter(),
            outcome.reveals_kind(|k| matches!(k, ElementKey::Block(_))),
            outcome,
        );
        let patches: Vec<_> = inventory
            .patches
            .iter()
            .map(|(name, faces)| Entry {
                member: Member::Key(ElementKey::Patch(name.clone())),
                text: Message::new(labels::inventory::PATCH_ROW)
                    .with("patch", name)
                    .with("n", faces.len())
                    .resolve(),
                is_loose: false,
            })
            .collect();
        let heading = Message::new(labels::element::PATCHES)
            .with("n", patches.len())
            .resolve();
        self.inventory_list(
            ui,
            "inventory_patches",
            heading,
            patches.into_iter(),
            false,
            outcome,
        );
        let regions: Vec<_> = inventory
            .regions
            .iter()
            .map(|(region, blocks)| Entry {
                member: Member::Region(region.clone()),
                text: Message::new(labels::inventory::REGION_ROW)
                    .with("region", region_name(region))
                    .with("n", blocks.len())
                    .resolve(),
                is_loose: false,
            })
            .collect();
        let heading = Message::new(labels::element::REGIONS)
            .with("n", regions.len())
            .resolve();
        let references = reference_entries(model);
        let references_heading = Message::new(labels::references::REFERENCES)
            .with("n", references.len())
            .resolve();
        self.inventory_list(
            ui,
            "inventory_regions",
            heading,
            regions.into_iter(),
            false,
            outcome,
        );
        self.inventory_list(
            ui,
            "inventory_references",
            references_heading,
            references.into_iter(),
            false,
            outcome,
        );
    }

    /// By hierarchy: regions, patches and what is in no block, each as a tree.
    fn show_inventory_tree(
        &self,
        ui: &mut egui::Ui,
        model: &BlockMeshModel,
        inventory: &Inventory,
        outcome: &mut Outcome,
    ) {
        for (region, blocks) in &inventory.regions {
            let entry = Entry {
                member: Member::Region(region.clone()),
                text: Message::new(labels::inventory::REGION_ROW)
                    .with("region", region_name(region))
                    .with("n", blocks.len())
                    .resolve(),
                is_loose: false,
            };
            self.tree_node(
                ui,
                ("region", region),
                Some((0, Node::Region(region.clone()))),
                &entry,
                outcome,
                |ui, outcome| {
                    for block in blocks {
                        self.block_node(ui, model, inventory, *block, outcome);
                    }
                },
            );
        }
        for (name, faces) in &inventory.patches {
            let entry = Entry {
                member: Member::Key(ElementKey::Patch(name.clone())),
                text: Message::new(labels::inventory::PATCH_ROW)
                    .with("patch", name)
                    .with("n", faces.len())
                    .resolve(),
                is_loose: false,
            };
            self.tree_node(ui, ("patch", name), None, &entry, outcome, |ui, outcome| {
                for face in faces {
                    self.face_node(ui, model, inventory, ("patch", name), *face, outcome);
                }
            });
        }
        let references = reference_entries(model);
        if !references.is_empty() {
            let heading = Message::new(labels::references::REFERENCES)
                .with("n", references.len())
                .resolve();
            egui::CollapsingHeader::new(heading)
                .id_salt("inventory_tree_references")
                .show(ui, |ui| {
                    for entry in &references {
                        outcome.note(entry, ui.cursor().top());
                        ui.horizontal(|ui| {
                            ui.add_space(ui.spacing().icon_width + ui.spacing().item_spacing.x);
                            self.inventory_row(ui, entry, outcome);
                        });
                    }
                });
        }
        if inventory.n_loose() > 0 {
            let heading = Message::new(labels::inventory::NOT_IN_A_BLOCK)
                .with("n", inventory.n_loose())
                .resolve();
            egui::CollapsingHeader::new(
                egui::RichText::new(heading).color(ui.visuals().warn_fg_color),
            )
            .id_salt("inventory_loose")
            .open(outcome.is_on_path(0, &Node::Loose).then_some(true))
            .show(ui, |ui| {
                for face in &inventory.loose_faces {
                    self.face_node(ui, model, inventory, ("loose", ""), *face, outcome);
                }
                for line in &inventory.loose_lines {
                    self.line_node(ui, model, inventory, ("loose", ""), *line, outcome);
                }
                for point in &inventory.loose_points {
                    self.point_leaf(ui, model, inventory, *point, outcome);
                }
            });
        }
    }

    /// A tree node: a fold arrow, the entry as a row, and its children while open.
    /// `at` is the node's depth and what it is, to open it on the way to a revealed
    /// element; `None` for nodes off the regions' tree (patches).
    fn tree_node(
        &self,
        ui: &mut egui::Ui,
        id: impl std::hash::Hash + std::fmt::Debug,
        at: Option<(usize, Node)>,
        entry: &Entry,
        outcome: &mut Outcome,
        children: impl FnOnce(&mut egui::Ui, &mut Outcome),
    ) {
        let id = ui.make_persistent_id(("inventory_node", id));
        let mut state =
            egui::collapsing_header::CollapsingState::load_with_default_open(ui.ctx(), id, false);
        if at.is_some_and(|(depth, node)| outcome.is_on_path(depth, &node)) {
            state.set_open(true);
        }
        outcome.note(entry, ui.cursor().top());
        state
            .show_header(ui, |ui| self.inventory_row(ui, entry, outcome))
            .body(|ui| children(ui, outcome));
    }

    /// A block with its faces.
    fn block_node(
        &self,
        ui: &mut egui::Ui,
        model: &BlockMeshModel,
        inventory: &Inventory,
        block: BlockId,
        outcome: &mut Outcome,
    ) {
        let Some(entry) = entry_of(model, inventory, ElementKey::Block(block)) else {
            return;
        };
        self.tree_node(
            ui,
            ("block", block),
            Some((1, Node::Block(block))),
            &entry,
            outcome,
            |ui, outcome| {
                for face in faces_of_block(model, block) {
                    self.face_node(ui, model, inventory, ("block", block), face, outcome);
                }
            },
        );
    }

    /// A face with its edges; `parent` tells apart the same face under two parents.
    fn face_node(
        &self,
        ui: &mut egui::Ui,
        model: &BlockMeshModel,
        inventory: &Inventory,
        parent: impl std::hash::Hash + std::fmt::Debug + Copy,
        face: FaceId,
        outcome: &mut Outcome,
    ) {
        let Some(entry) = entry_of(model, inventory, ElementKey::Face(face)) else {
            return;
        };
        self.tree_node(
            ui,
            (parent, "face", face),
            Some((2, Node::Face(face))),
            &entry,
            outcome,
            |ui, outcome| {
                for line in lines_of_face(model, face) {
                    self.line_node(ui, model, inventory, (parent, face), line, outcome);
                }
            },
        );
    }

    /// An edge with its two points.
    fn line_node(
        &self,
        ui: &mut egui::Ui,
        model: &BlockMeshModel,
        inventory: &Inventory,
        parent: impl std::hash::Hash + std::fmt::Debug + Copy,
        line: LineId,
        outcome: &mut Outcome,
    ) {
        let Some(entry) = entry_of(model, inventory, ElementKey::Line(line)) else {
            return;
        };
        self.tree_node(
            ui,
            (parent, "line", line),
            Some((3, Node::Line(line))),
            &entry,
            outcome,
            |ui, outcome| {
                for point in points_of_line(model, line) {
                    self.point_leaf(ui, model, inventory, point, outcome);
                }
            },
        );
    }

    /// A point: a leaf, indented like the nodes beside it.
    fn point_leaf(
        &self,
        ui: &mut egui::Ui,
        model: &BlockMeshModel,
        inventory: &Inventory,
        point: VertexId,
        outcome: &mut Outcome,
    ) {
        if let Some(entry) = entry_of(model, inventory, ElementKey::Vertex(point)) {
            outcome.note(&entry, ui.cursor().top());
            ui.horizontal(|ui| {
                ui.add_space(ui.spacing().icon_width + ui.spacing().item_spacing.x);
                self.inventory_row(ui, &entry, outcome);
            });
        }
    }
}
