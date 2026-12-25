//! Regions in the app: the Assign region window and the right-click menu on
//! blocks while it is open. A region is blockMesh's cell zone, the name after a block's
//! corners; the region row of Edit block sets it for its one block through the same
//! `commands_to_set_region`.
//!
//! Mesh > Regions shows the Regions list: each region with its blocks; a click selects them
//! (`Shift` + click adds them to the selection).
//!
//! Assign region (`Shift+P`, Mesh > Assign region…) switches the filter to blocks and stays
//! open until `Shift+P` again or `Esc`; selecting works as always. Its window sits below the
//! legend: the target region (an existing one or a new name), Assign (`Enter`) and Unassign
//! (`U`) for all picked blocks at once; `N` starts a new region at its name field.

use crate::editing::step_marks::Mark;
use mesh_model::{BlockId, VertexId};

use super::ViewportApp;
use crate::editing::regions::{commands_to_set_region, region_names, region_note};
use crate::selection::{ElementKind, element_key};
use crate::ui::overlay::{OverlayEdge, OverlayLayout, OverlaySide};
use crate::viewport::scene::Hovered;
use diagnostics::Severity;
use text_src::{Message, labels, report, status};

/// Width of the name field and the dropdown, in points.
const FIELD_WIDTH: f32 = 150.0;

/// The region the window assigns to.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) enum RegionChoice {
    /// An existing region.
    Existing(String),
    /// A new region, named in the window.
    #[default]
    New,
}

/// The Assign region window's state.
#[derive(Clone, Debug, Default)]
pub(super) struct RegionDialog {
    /// The target.
    pub(super) target: RegionChoice,
    /// The name of a new region as typed.
    pub(super) new_name: String,
    /// Give the name field the keyboard next frame.
    pub(super) focus_name: bool,
    /// True if the name field had the keyboard at the end of the last frame (so `Esc`
    /// leaves the field, not the window).
    pub(super) had_focus: bool,
    /// Whether it has the keyboard after drawing this frame.
    has_focus_now: bool,
}

/// A choice from the right-click menu on blocks.
#[derive(Clone, Debug, PartialEq)]
enum BlockMenuChoice {
    Assign(String),
    Unassign,
    NewRegion,
}

/// Everything the region windows keep.
#[derive(Clone, Debug, Default)]
pub(super) struct RegionState {
    /// The Assign region window's state.
    pub(super) dialog: RegionDialog,
    /// The blocks a right-click menu acts on, while it is open.
    pub(super) menu_blocks: Option<Vec<BlockId>>,
}

/// The id of the new region's name field.
fn region_name_field_id() -> egui::Id {
    egui::Id::new("region_name_field")
}

impl ViewportApp {
    /// Readies the window when it opens: an existing target that is gone becomes a new one,
    /// and with nothing typed the first region is the target.
    pub(super) fn prepare_region_dialog(&mut self) {
        let names = self
            .document
            .as_ref()
            .map_or_else(Vec::new, |d| region_names(&d.model));
        let dialog = &mut self.region_state.dialog;
        if let RegionChoice::Existing(name) = &dialog.target
            && !names.contains(name)
        {
            dialog.target = RegionChoice::New;
        }
        if dialog.target == RegionChoice::New
            && dialog.new_name.is_empty()
            && let Some(first) = names.first()
        {
            dialog.target = RegionChoice::Existing(first.clone());
        }
    }

    /// `N`: a new region, at its name field.
    pub(super) fn start_new_region(&mut self) {
        self.region_state.dialog.target = RegionChoice::New;
        self.region_state.dialog.focus_name = true;
    }

    /// `Tab`: into the name field (a new region), or out of it.
    pub(super) fn focus_region_name(&mut self, ctx: &egui::Context) {
        if ctx.memory(|m| m.has_focus(region_name_field_id())) {
            ctx.memory_mut(|m| m.surrender_focus(region_name_field_id()));
        } else {
            self.start_new_region();
        }
    }

    /// The picked blocks (explicit, not implied).
    pub(super) fn picked_block_ids(&self) -> Vec<BlockId> {
        let Some(document) = &self.document else {
            return Vec::new();
        };
        let picked = self.selection.explicit(ElementKind::Block);
        document
            .model
            .iter_blocks()
            .filter(|(_, block)| picked.contains(&element_key(&block.vertices)))
            .map(|(id, _)| id)
            .collect()
    }

    /// The region the window's target names, if it can be used (a new name is checked when
    /// it is assigned).
    fn region_target(&self) -> String {
        match &self.region_state.dialog.target {
            RegionChoice::Existing(name) => name.clone(),
            RegionChoice::New => self.region_state.dialog.new_name.trim().to_string(),
        }
    }

    /// `Enter`: the picked blocks into the window's region.
    pub(super) fn assign_picked_blocks(&mut self) {
        let blocks = self.picked_block_ids();
        let region = self.region_target();
        if self.set_region_of(&blocks, Some(&region))
            && self.region_state.dialog.target == RegionChoice::New
        {
            self.region_state.dialog.target = RegionChoice::Existing(region);
            self.region_state.dialog.new_name.clear();
        }
    }

    /// `U`: the picked blocks out of their region.
    pub(super) fn unassign_picked_blocks(&mut self) {
        let blocks = self.picked_block_ids();
        self.set_region_of(&blocks, None);
    }

    /// Puts `blocks` into `region` (`None`: no region) as one undo step and says what
    /// happened; true if anything changed.
    pub(super) fn set_region_of(&mut self, blocks: &[BlockId], region: Option<&str>) -> bool {
        if blocks.is_empty() {
            self.notices.post(
                Severity::Note,
                Message::new(report::regions::PICK_BLOCKS_FIRST),
            );
            return false;
        }
        let Some(document) = &self.document else {
            return false;
        };
        let change = match commands_to_set_region(&document.model, blocks, region) {
            Ok(change) => change,
            Err(problem) => {
                self.notices.post(Severity::Warning, problem);
                return false;
            }
        };
        let note = region_note(&change, blocks.len(), region);
        if change.commands.is_empty() {
            self.notices.post(Severity::Note, note);
            return false;
        }
        let label = match region {
            Some(region) => Message::new(status::step::ASSIGN_BLOCKS).with("region", region),
            None => Message::new(status::step::UNASSIGN_BLOCKS),
        };
        let is_done = if self.has_step_tree {
            let mut blocks = blocks.to_vec();
            blocks.sort();
            let region = region.map(str::to_string);
            self.take_mark(label, Mark::Region { blocks, region })
        } else {
            self.apply_edit(label, change.commands)
        };
        if is_done {
            self.notices.post(Severity::Note, note);
        }
        is_done
    }

    /// The Assign region window below the legend: the target, the new region's name,
    /// Assign, Unassign and Close, and how many blocks are picked.
    pub(super) fn show_region_dialog(
        &mut self,
        ctx: &egui::Context,
        dock: Option<&mut egui::Ui>,
        overlay: Option<&mut OverlayLayout>,
    ) {
        if self.assign_window != Some(super::patches::AssignKind::Region) {
            return;
        }
        self.region_state.dialog.had_focus = self.region_state.dialog.has_focus_now;
        let id = egui::Id::new("region_dialog");
        let place =
            overlay.map(|o| o.place_area(ctx, id, OverlaySide::Information, OverlayEdge::Top));
        let names = self
            .document
            .as_ref()
            .map_or_else(Vec::new, |d| region_names(&d.model));
        let n_picked = self.picked_block_ids().len();
        if std::mem::take(&mut self.region_state.dialog.focus_name) {
            ctx.memory_mut(|m| m.request_focus(region_name_field_id()));
        }
        let (mut is_assign_clicked, mut is_unassign_clicked, mut is_open) = (false, false, true);
        super::side_panel::tool_frame(
            ctx,
            dock,
            id,
            place,
            &Message::new(labels::tools::FAMILY_TOOL)
                .with("family", text_src::label(labels::tools::ASSIGN))
                .with("tool", text_src::label(labels::tools::REGION))
                .resolve(),
            &mut is_open,
            text_src::help::patch_editor::ASSIGN_REGION_WINDOW,
            |ui| {
                let dialog = &mut self.region_state.dialog;
                let shown = match &dialog.target {
                    RegionChoice::Existing(name) => name.clone(),
                    RegionChoice::New => text_src::label(labels::regions::NEW_REGION).to_string(),
                };
                egui::ComboBox::from_id_salt("region_target")
                    .selected_text(shown)
                    .width(FIELD_WIDTH)
                    .show_ui(ui, |ui| {
                        for name in &names {
                            ui.selectable_value(
                                &mut dialog.target,
                                RegionChoice::Existing(name.clone()),
                                name,
                            );
                        }
                        ui.selectable_value(
                            &mut dialog.target,
                            RegionChoice::New,
                            text_src::label(labels::regions::NEW_REGION),
                        );
                    });
                if dialog.target == RegionChoice::New {
                    ui.horizontal(|ui| {
                        ui.label(text_src::label(labels::common::NAME));
                        let field = ui.add(
                            egui::TextEdit::singleline(&mut dialog.new_name)
                                .id(region_name_field_id())
                                .desired_width(FIELD_WIDTH)
                                .hint_text(text_src::label(labels::regions::FLUID)),
                        );
                        if field.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                            is_assign_clicked = true;
                        }
                    });
                }
                ui.horizontal(|ui| {
                    is_assign_clicked |= ui
                        .button(text_src::label(labels::common::ASSIGN_ENTER))
                        .clicked();
                    is_unassign_clicked |= ui
                        .button(text_src::label(labels::common::UNASSIGN_U))
                        .clicked();
                });
                let status = if n_picked == 0 {
                    Message::new(status::window::regions::NONE_PICKED)
                } else {
                    Message::new(status::window::regions::PICKED).with_text(
                        "blocks",
                        Message::new(report::count::BLOCKS).with("n", n_picked),
                    )
                };
                ui.label(egui::RichText::new(status.resolve()).small().weak());
                ui.label(
                    egui::RichText::new(text_src::label(
                        labels::regions::REGION_IS_WRITTEN_AS_BLOCK,
                    ))
                    .small()
                    .weak(),
                );
            },
        );
        self.region_state.dialog.has_focus_now =
            ctx.memory(|m| m.has_focus(region_name_field_id()));
        if is_assign_clicked {
            self.assign_picked_blocks();
        }
        if is_unassign_clicked {
            self.unassign_picked_blocks();
        }
        if !is_open {
            self.close_assign_window();
        }
    }

    /// The right-click menu on a block while Assign region is open: Assign region (the
    /// existing ones), Unassign, New region. It acts on all picked blocks when the clicked
    /// block is one of them, else on that block (which becomes the selection).
    pub(super) fn handle_block_menu(
        &mut self,
        response: &egui::Response,
        hovered: Option<&Hovered>,
    ) {
        if self.assign_window != Some(super::patches::AssignKind::Region) {
            self.region_state.menu_blocks = None;
            return;
        }
        if response.secondary_clicked() {
            self.region_state.menu_blocks = match hovered {
                Some(Hovered::Block(block)) => {
                    let picked = self.picked_block_ids();
                    if picked.contains(&block.id) {
                        Some(picked)
                    } else {
                        let key: Vec<VertexId> = element_key(&block.corners);
                        self.selection.replace(ElementKind::Block, &key);
                        self.history.hold_selection(&self.selection);
                        Some(vec![block.id])
                    }
                }
                _ => None,
            };
        }
        let Some(blocks) = self.region_state.menu_blocks.clone() else {
            return;
        };
        let names = self
            .document
            .as_ref()
            .map_or_else(Vec::new, |d| region_names(&d.model));
        let mut choice = None;
        let shown = response.context_menu(|ui| {
            let what = Message::new(report::count::BLOCKS)
                .with("n", blocks.len())
                .resolve();
            ui.label(egui::RichText::new(what).small().weak());
            ui.menu_button(
                Message::new(labels::tools::FAMILY_TOOL)
                    .with("family", text_src::label(labels::tools::ASSIGN))
                    .with("tool", text_src::label(labels::tools::REGION))
                    .resolve(),
                |ui| {
                    for name in &names {
                        if ui.button(name).clicked() {
                            choice = Some(BlockMenuChoice::Assign(name.clone()));
                        }
                    }
                    if names.is_empty() {
                        ui.label(
                            egui::RichText::new(text_src::label(labels::regions::NONE_YET)).weak(),
                        );
                    }
                },
            );
            if ui
                .button(text_src::label(labels::common::UNASSIGN))
                .clicked()
            {
                choice = Some(BlockMenuChoice::Unassign);
            }
            if ui
                .button(text_src::label(labels::regions::NEW_REGION))
                .clicked()
            {
                choice = Some(BlockMenuChoice::NewRegion);
            }
        });
        let is_closed = shown.is_none() && !response.secondary_clicked();
        if is_closed || choice.is_some() {
            self.region_state.menu_blocks = None;
        }
        let is_finished = is_closed || choice.is_some();
        let keeps_selection_held = choice == Some(BlockMenuChoice::NewRegion);
        match choice {
            Some(BlockMenuChoice::Assign(name)) => {
                self.set_region_of(&blocks, Some(&name));
            }
            Some(BlockMenuChoice::Unassign) => {
                self.set_region_of(&blocks, None);
            }
            Some(BlockMenuChoice::NewRegion) => self.start_new_region(),
            None => {}
        }
        if is_finished && !keeps_selection_held {
            self.history.release_held_selection(&self.selection);
        }
    }

    /// The keys of the blocks in `region` (`None`: in no region).
    pub(super) fn region_block_keys(&self, region: Option<&str>) -> Vec<Vec<VertexId>> {
        let Some(document) = &self.document else {
            return Vec::new();
        };
        document
            .model
            .iter_blocks()
            .filter(|(_, block)| block.zone.as_deref() == region)
            .map(|(_, block)| element_key(&block.vertices))
            .collect()
    }

    /// Selects the blocks of `region` (`None`: in no region), adding them to the picked
    /// blocks with `is_adding`.
    pub(super) fn select_region(&mut self, region: Option<&str>, is_adding: bool) {
        let mut keys = self.region_block_keys(region);
        if is_adding {
            keys.extend(self.selection.explicit(ElementKind::Block).iter().cloned());
        }
        self.selection.replace_all(ElementKind::Block, &keys);
        self.active_kind = ElementKind::Block;
    }
}
