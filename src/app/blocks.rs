//! Blocks in the app (with grading): Create > Block,
//! Shape > Extrude.
//!
//! A new block takes the cell counts and grading of the blocks it shares edges with (10
//! cells, uniform, elsewhere), and the block editor (`block_window`) opens on it at
//! once.

use mesh_model::{FaceId, VertexId};
use text_src::{Message, report};

use super::ViewportApp;
use crate::editing::blocks::plan_block;
use crate::editing::create::Corner;
use crate::editing::patches::faces_of_keys;
use crate::editing::steps::{StepAction, StepCells, StepCount, StepValue};
use crate::selection::{ElementKind, element_key};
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
        if !self.pick.selection.explicit(ElementKind::Line).is_empty()
            || !self.pick.selection.explicit(ElementKind::Block).is_empty()
        {
            self.messages.notices.post(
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
                .pick
                .selection
                .explicit(ElementKind::Point)
                .iter()
                .flatten()
                .any(|point| !loops.iter().any(|l| l.contains(point)));
        if has_loose_points {
            self.messages.notices.post(
                Severity::Note,
                Message::new(report::create::CREATE_BLOCK_MIXED_PICK),
            );
            return;
        }
        let points = self.selected_positions();
        match plan_block(&points, &loops, &frame) {
            Ok(corners) => self.create_block_from(corners, &loops),
            Err(note) => self.messages.notices.post(Severity::Note, note),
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
            self.messages
                .notices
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
    /// default depth at the faces' centre. The new outer faces are selected, so a transform
    /// tool can move them at once; the step's dialog opens with the depth and the cells along
    /// it. Faces two blocks share are left out with a note.
    pub(super) fn extrude_faces(&mut self) {
        let Some(frame) = self.create_frame() else {
            return;
        };
        let faces: Vec<FaceId> = self.picked_faces().into_iter().map(|(id, _)| id).collect();
        let default_cells = self.default_block_cells();
        if faces.is_empty() {
            self.messages.notices.post(
                Severity::Note,
                Message::new(report::create::PICK_FACES_TO_EXTRUDE),
            );
            return;
        }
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
    }
}
