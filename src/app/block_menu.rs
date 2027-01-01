//! The right-click menu on blocks and faces, while no Assign window is open (the Assign
//! windows have menus of their own there).
//!
//! On a block (block filter, `4`) it offers the block's commands. On a face (what the auto
//! filter finds over a block) it offers the face's commands, then the same block commands for
//! the block or blocks the face belongs to: auto never finds a block, so the face is the way
//! to reach its block with a right-click. Every item is a menu command, with the menu's text
//! and key; a block item picks the blocks first, so the command acts on them.

use mesh_model::{BlockId, FaceId, VertexId};
use text_src::{Message, labels, report};

use super::ViewportApp;
use crate::input::shortcuts::{InputAction, ReplicateKind};
use crate::selection::{ElementKind, element_key};
use crate::ui::menu::action_item;
use crate::viewport::scene::Hovered;

/// What the open menu is about.
#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct ElementMenuState {
    /// The face right-clicked, if it was a face.
    pub(super) face: Option<FaceId>,
    /// The blocks the block commands act on.
    pub(super) blocks: Vec<BlockId>,
}

/// The face commands, in menu order.
const FACE_ACTIONS: [InputAction; 3] = [
    InputAction::EditFace,
    InputAction::ExtrudeFaces,
    InputAction::ToggleAssignPatch,
];

/// The block commands, in menu order; `None` draws a separator.
const BLOCK_ACTIONS: [Option<InputAction>; 12] = [
    Some(InputAction::EditBlock),
    Some(InputAction::ToggleAssignRegion),
    None,
    Some(InputAction::Replicate(ReplicateKind::Mirror)),
    Some(InputAction::Replicate(ReplicateKind::Linear)),
    Some(InputAction::Replicate(ReplicateKind::Polar)),
    None,
    Some(InputAction::LockInPlace),
    Some(InputAction::Unlock),
    Some(InputAction::ShowRelations),
    None,
    Some(InputAction::DeleteSelection),
];

impl ViewportApp {
    /// Opens the block and face menu on a right-click over a block or face, and carries out
    /// the command chosen in it.
    pub(super) fn handle_element_menu(
        &mut self,
        response: &egui::Response,
        hovered: Option<&Hovered>,
    ) {
        if self.is_assign_window_open() {
            self.windows.element_menu = None;
            return;
        }
        if response.secondary_clicked() {
            self.windows.element_menu = self.element_menu_for(hovered);
        }
        let Some(menu) = self.windows.element_menu.clone() else {
            return;
        };
        let mut chosen = None;
        let keymap = self.settings.keymap.clone();
        let shown = response.context_menu(|ui| {
            if menu.face.is_some() {
                ui.label(
                    egui::RichText::new(text_src::label(labels::block_menu::THIS_FACE))
                        .small()
                        .weak(),
                );
                for action in FACE_ACTIONS {
                    if action_item(ui, &keymap, action, true) {
                        chosen = Some((action, false));
                    }
                }
                ui.separator();
            }
            ui.label(
                egui::RichText::new(
                    Message::new(if menu.face.is_some() {
                        report::count::ITS_BLOCKS
                    } else {
                        report::count::BLOCKS
                    })
                    .with("n", menu.blocks.len())
                    .resolve(),
                )
                .small()
                .weak(),
            );
            for action in BLOCK_ACTIONS {
                match action {
                    None => {
                        ui.separator();
                    }
                    Some(action) => {
                        if action_item(ui, &keymap, action, !menu.blocks.is_empty()) {
                            chosen = Some((action, true));
                        }
                    }
                }
            }
        });
        if (shown.is_none() && !response.secondary_clicked()) || chosen.is_some() {
            self.windows.element_menu = None;
        }
        let Some((action, is_for_blocks)) = chosen else {
            return;
        };
        if is_for_blocks {
            self.pick_blocks(&menu.blocks);
        }
        self.handle_action(action, &response.ctx);
    }

    /// The menu a right-click over `hovered` opens: on a block, the picked blocks if it is
    /// one of them, else that block (now picked); on a face, that face (picked, unless it
    /// already is) and its blocks.
    pub(super) fn element_menu_for(
        &mut self,
        hovered: Option<&Hovered>,
    ) -> Option<ElementMenuState> {
        match hovered? {
            Hovered::Block(block) => {
                let picked = self.picked_block_ids();
                if picked.contains(&block.id) {
                    return Some(ElementMenuState {
                        face: None,
                        blocks: picked,
                    });
                }
                self.pick
                    .selection
                    .replace(ElementKind::Block, &element_key(&block.corners));
                self.history.edits.hold_selection(&self.pick.selection);
                Some(ElementMenuState {
                    face: None,
                    blocks: vec![block.id],
                })
            }
            Hovered::Face(face) => {
                let key: Vec<VertexId> = element_key(&face.corners);
                if !self
                    .pick
                    .selection
                    .explicit(ElementKind::Face)
                    .contains(&key)
                {
                    self.pick.selection.replace(ElementKind::Face, &key);
                    self.history.edits.hold_selection(&self.pick.selection);
                }
                let blocks = self
                    .document
                    .as_ref()?
                    .model
                    .find_blocks_using_face(face.id);
                Some(ElementMenuState {
                    face: Some(face.id),
                    blocks,
                })
            }
            _ => None,
        }
    }

    /// Picks exactly `blocks`, so that a block command acts on them.
    pub(super) fn pick_blocks(&mut self, blocks: &[BlockId]) {
        let Some(document) = &self.document else {
            return;
        };
        let keys: Vec<Vec<VertexId>> = blocks
            .iter()
            .filter_map(|id| document.model.block(*id))
            .map(|block| element_key(&block.vertices))
            .collect();
        self.pick.selection.clear();
        for key in &keys {
            self.pick.selection.add(ElementKind::Block, key);
        }
        self.history.edits.hold_selection(&self.pick.selection);
    }
}
