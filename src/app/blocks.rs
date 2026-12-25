//! Blocks in the app (with grading): Create > Block,
//! Shape > Extrude.
//!
//! A new block takes the cell counts and grading of the blocks it shares edges with (10
//! cells, uniform, elsewhere), and the block editor (`block_window`) opens on it at
//! once.

use mesh_model::{FaceId, VertexId};
use text_src::{Message, report, status};

use super::ViewportApp;
use crate::editing::blocks::plan_block;
use crate::editing::create::Corner;
use crate::editing::extrude::commands_to_extrude;
use crate::editing::patches::faces_of_keys;
use crate::editing::steps::{StepAction, StepCells, StepCount, StepValue};
use crate::selection::{ElementKind, Selection, SelectionFilter, element_key};
use diagnostics::Severity;

impl ViewportApp {
    /// The picked faces (explicit, not implied) as the model's faces: ids and loops.
    pub(super) fn picked_faces(&self) -> Vec<(FaceId, Vec<VertexId>)> {
        let Some(document) = &self.document else {
            return Vec::new();
        };
        faces_of_keys(&document.model, &self.picked_face_keys())
            .into_iter()
            .filter_map(|(id, _)| Some((id, document.model.face(id)?.vertices.clone())))
            .collect()
    }

    /// Create > Block (`Alt+B`): see [`plan_block`], with the picked faces if any are picked,
    /// else the selected vertices. The new block is selected and the block editor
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
            Ok(corners) => self.create_block_from(corners, &loops),
            Err(note) => self.notices.post(Severity::Note, note),
        }
    }

    /// Creates the block with `corners` (new vertices first) and every edge and face it
    /// lacks, selects it and opens the block editor; a block that exists already is
    /// selected with a note instead. `loops` are the picked faces it is made from.
    fn create_block_from(&mut self, corners: [Corner; 8], loops: &[Vec<VertexId>]) {
        let default_cells = self.default_block_cells();
        let (Some(corners), Some(document)) = (self.step_corners(corners), &self.document) else {
            return;
        };
        let key = element_key(&corners.each_ref().map(|c| c.point));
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
        let faces = loops
            .iter()
            .filter_map(|loop_ids| document.model.find_face_by_loop(loop_ids))
            .collect();
        self.take_step(StepAction::Block {
            corners: Box::new(corners),
            faces,
            cells: StepCells {
                fallback: default_cells,
                typed: None,
                links: Default::default(),
            },
        });
    }

    /// Mesh > Shape > Extrude (`E`): every picked face grows a block along its normal by the
    /// default depth at the faces' centre ([`commands_to_extrude`]). The new outer faces are
    /// selected, so a transform tool can move them at once; the Extrude dialog opens with
    /// the depth and the cells along it. Faces two blocks share are left out with a note.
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
        if self.has_step_tree {
            self.take_step(StepAction::Extrude {
                faces,
                depth: StepValue {
                    value: frame.size,
                    expression: None,
                },
                toward: -frame.forward,
                along: StepCount {
                    fallback: default_cells,
                    typed: None,
                    link: None,
                },
            });
            return;
        }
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
        if !extruded.blocks.is_empty() {
            self.extrude_window = Some(super::extrude_window::ExtrudeWindow {
                copies: extruded.copies,
                blocks: extruded.blocks.clone(),
                typed: extruded.depth / self.metres_per_unit(),
                cells: default_cells,
                picks: self.selection.clone(),
            });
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
}
