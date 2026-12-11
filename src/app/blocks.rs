//! Blocks in the app (with grading): Create > Block,
//! Create > Extrude faces and joining automatically.
//!
//! A new block takes the cell counts and grading of the blocks it shares edges with (10
//! cells, uniform, elsewhere), and the Edit block window (`block_window`) opens on it at
//! once.

use mesh_model::{FaceId, ModelCommand, VertexId};
use text_src::{Message, StatusId, report, status};

use super::ViewportApp;
use super::block_window::ExtrusionDepth;
use super::create::new_or_existing;
use crate::editing::blocks::{commands_to_add_block, plan_block};
use crate::editing::create::Corner;
use crate::editing::extrude::commands_to_extrude;
use crate::editing::joins::{Created, Joined, joins_after};
use crate::editing::patches::faces_of_keys;
use crate::selection::{ElementKind, Selection, SelectionFilter, element_key};
use diagnostics::Severity;

impl ViewportApp {
    /// The picked faces (explicit, not implied) as the model's faces: ids and loops.
    fn picked_faces(&self) -> Vec<(FaceId, Vec<VertexId>)> {
        let Some(document) = &self.document else {
            return Vec::new();
        };
        faces_of_keys(&document.model, &self.picked_face_keys())
            .into_iter()
            .filter_map(|(id, _)| Some((id, document.model.face(id)?.vertices.clone())))
            .collect()
    }

    /// Create > Block (`Alt+B`): see [`plan_block`], with the picked faces if any are picked,
    /// else the selected vertices. The new block is selected and the Edit block window
    /// opens on it. Edges or blocks picked, or vertices picked beside faces, give a note.
    pub(super) fn create_block(&mut self) {
        let Some(frame) = self.create_frame() else {
            return;
        };
        if !self.selection.explicit(ElementKind::Line).is_empty()
            || !self.selection.explicit(ElementKind::Block).is_empty()
        {
            self.notices.post(
                Severity::Note,
                Message::new(report::create::CREATE_BLOCK_WRONG_PICK),
            );
            return;
        }
        let loops: Vec<Vec<VertexId>> = self
            .picked_faces()
            .into_iter()
            .map(|(_, loop_ids)| loop_ids)
            .collect();
        let has_loose_points = !loops.is_empty()
            && self
                .selection
                .explicit(ElementKind::Point)
                .iter()
                .flatten()
                .any(|point| !loops.iter().any(|l| l.contains(point)));
        if has_loose_points {
            self.notices.post(
                Severity::Note,
                Message::new(report::create::CREATE_BLOCK_MIXED_PICK),
            );
            return;
        }
        let points = self.selected_positions();
        match plan_block(&points, &loops, &frame) {
            Ok(corners) => self.create_block_from(corners),
            Err(note) => self.notices.post(Severity::Note, note),
        }
    }

    /// Creates the block with `corners` (new vertices first) and every edge and face it
    /// lacks, selects it and opens the Edit block window; a block that exists already is
    /// selected with a note instead.
    fn create_block_from(&mut self, corners: [Corner; 8]) {
        let default_cells = self.default_block_cells();
        let Some(document) = &mut self.document else {
            return;
        };
        let mut commands = Vec::new();
        let vertices = corners.map(|corner| new_or_existing(corner, document, &mut commands));
        let key = element_key(&vertices);
        if document
            .model
            .iter_blocks()
            .any(|(_, block)| element_key(&block.vertices) == key)
        {
            self.select_explicitly(ElementKind::Block, &[key]);
            self.notices
                .post(Severity::Note, Message::new(report::create::BLOCK_EXISTS));
            return;
        }
        commands.extend(commands_to_add_block(
            &mut document.model,
            vertices,
            default_cells,
        ));
        if self.finish_creation(
            Message::new(status::step::CREATE_BLOCK),
            commands,
            ElementKind::Block,
            &vertices,
        ) {
            self.open_block_window_on(vertices);
        }
    }

    /// Create > Extrude faces (`E`): every picked face grows a block along its normal by the
    /// default depth at the faces' centre ([`commands_to_extrude`]). The new outer faces are
    /// selected, so a transform tool can move them at once; the Edit block window opens on
    /// the first new block. Faces two blocks share are left out with a note.
    pub(super) fn extrude_faces(&mut self) {
        let Some(frame) = self.create_frame() else {
            return;
        };
        let faces: Vec<FaceId> = self.picked_faces().into_iter().map(|(id, _)| id).collect();
        let default_cells = self.default_block_cells();
        let Some(document) = self.document.as_ref().filter(|_| !faces.is_empty()) else {
            self.notices.post(
                Severity::Note,
                Message::new(report::create::PICK_FACES_TO_EXTRUDE),
            );
            return;
        };
        let extruded = match commands_to_extrude(
            &document.model,
            &faces,
            frame.size,
            -frame.forward,
            default_cells,
        ) {
            Ok(extruded) => extruded,
            Err(note) => {
                self.notices.post(Severity::Note, note);
                return;
            }
        };
        let mut selection = Selection::default();
        selection.replace_all(ElementKind::Face, &extruded.outer_faces);
        if !self.apply_edit_selecting(
            Message::new(status::step::EXTRUDE_FACES),
            extruded.commands,
            selection,
        ) {
            return;
        }
        if self.selection_filter == SelectionFilter::Auto {
            self.active_kind = ElementKind::Face;
        }
        if let Some(first) = extruded.blocks.first() {
            self.open_block_window_on(*first);
            let factor = self.metres_per_unit();
            if let Some(window) = &mut self.block_window {
                window.extrusion = Some(ExtrusionDepth {
                    copies: extruded.copies,
                    typed: extruded.depth / factor,
                });
            }
            self.is_editor_pending = false;
            self.extrusion_picks = Some(self.selection.clone());
        }
        if extruded.n_internal > 0 {
            self.notices.post(
                Severity::Note,
                Message::new(report::create::SHARED_FACES_LEFT_OUT).with_text(
                    "faces",
                    Message::new(report::count::FACES).with("n", extruded.n_internal),
                ),
            );
        }
    }

    /// Runs a create command's `commands`, with the joins after them while joining
    /// automatically is on, as one undoable step; selects what was made last (a joined block,
    /// else a joined face, else the new `element` of `kind`) and opens the Edit block window
    /// on a joined block.
    pub(super) fn finish_creation_joining(
        &mut self,
        label: Message<StatusId>,
        mut commands: Vec<ModelCommand>,
        created: &Created,
        kind: ElementKind,
        element: &[VertexId],
    ) {
        let default_cells = self.default_block_cells();
        let joined = match &self.document {
            Some(document) if self.closes_automatically() => {
                joins_after(&document.model, &commands, created, default_cells)
            }
            _ => Joined::default(),
        };
        commands.extend(joined.commands.iter().cloned());
        let (kind, element) = match (joined.blocks.last(), joined.faces.last()) {
            (Some(block), _) => (ElementKind::Block, block.to_vec()),
            (None, Some(face)) => (ElementKind::Face, face.clone()),
            (None, None) => (kind, element.to_vec()),
        };
        if !self.finish_creation(label, commands, kind, &element) {
            return;
        }
        if let Some(block) = joined.blocks.last() {
            self.open_block_window_on(*block);
        }
        let mut made = Vec::new();
        if !joined.faces.is_empty() {
            made.push(Message::new(report::count::FACES).with("n", joined.faces.len()));
        }
        if !joined.blocks.is_empty() {
            made.push(Message::new(report::count::BLOCKS).with("n", joined.blocks.len()));
        }
        if !made.is_empty() {
            self.notices.post(
                Severity::Note,
                Message::new(report::create::CLOSED_AUTOMATICALLY).with_text(
                    "made",
                    text_src::joined(made, report::common::LIST_COMMA).expect("not empty"),
                ),
            );
        }
    }
}
