//! The face editor: one face's patch, and the cell counts and grading
//! of its two directions.
//!
//! The patch row assigns the one face through the same code as Assign patch
//! (`commands_to_assign`, `commands_to_unassign`); an internal face has no patch. The two
//! directions are the directions of the block the face belongs to that lie in the face, so
//! a change is a change of that block, carried over to the blocks sharing edges like in
//! Edit block (`block_changes`). A face in no block has a patch row only. Apply makes all
//! of it one undo step ("Edit face").

use crate::ui::help::HelpHover;
use mesh_model::{BlockId, FaceId, HEX_EDGE_CORNERS, HEX_FACE_CORNERS, ModelCommand, VertexId};

use super::ViewportApp;
use super::block_window::{CountField, DirectionGrading, changed_count, grading_ui};
use crate::editing::blocks::block_changes;
use crate::editing::patches::{
    PatchTarget, commands_to_assign, commands_to_unassign, default_patch_name, faces_of_keys,
};
use crate::editing::steps::StepValue;
use crate::editing::variables::{cell_links, command_to_link_cells};
use crate::selection::ElementKind;
use diagnostics::Severity;
use text_src::{Message, ReportId, labels, report, status};

/// The block side of a face: the block, its two directions in the face, and for each the
/// edge on the face that the direction marks follow.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct FaceSide {
    /// The block the face belongs to (the first, for an internal face).
    pub(super) block: BlockId,
    /// The block's directions that lie in the face.
    pub(super) directions: [usize; 2],
    /// For each, an edge index of the block on the face.
    pub(super) edges: [usize; 2],
}

/// The face editor: the face, its patch and its two directions as edited.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct FaceWindow {
    /// The face.
    pub(super) face: FaceId,
    /// True if two blocks share it (no patch).
    pub(super) is_internal: bool,
    /// Its patch as chosen; `None` for the default patch.
    pub(super) patch: Option<String>,
    /// The patch when the window opened.
    opening_patch: Option<String>,
    /// The block side, if a block uses the face.
    pub(super) side: Option<FaceSide>,
    /// The counts of the two directions as edited.
    pub(super) counts: [u32; 2],
    /// The counts when the editor opened.
    opening_counts: [u32; 2],
    /// The expressions of variables that give the counts, as edited.
    pub(super) links: [Option<String>; 2],
    /// Those when the editor opened.
    pub(super) opening_links: [Option<String>; 2],
    /// Their grading as edited.
    pub(super) gradings: [DirectionGrading; 2],
    /// Their grading when the window opened.
    opening_gradings: [DirectionGrading; 2],
    /// The first cell of the wall presets of each.
    wall_cells: [f64; 2],
}

impl FaceWindow {
    /// Its patch (`None`: the default patch), if it was changed.
    pub(super) fn changed_patch(&self) -> Option<Option<String>> {
        (self.patch != self.opening_patch && !self.is_internal).then(|| self.patch.clone())
    }

    /// The count of its direction `k` with its expression, if it was changed.
    pub(super) fn changed_count(&self, k: usize) -> Option<StepValue> {
        changed_count(
            (self.counts[k], &self.links[k]),
            (self.opening_counts[k], &self.opening_links[k]),
        )
    }

    /// The grading of its direction `k`, if it was changed.
    pub(super) fn changed_grading(&self, k: usize) -> Option<mesh_model::GradingEntry> {
        (self.gradings[k] != self.opening_gradings[k])
            .then(|| self.gradings[k].entry())
            .flatten()
    }

    /// True while nothing is edited: patch, counts and gradings as the editor opened with
    /// them.
    pub(super) fn is_untouched(&self) -> bool {
        self.patch == self.opening_patch
            && self.counts == self.opening_counts
            && self.links == self.opening_links
            && self.gradings == self.opening_gradings
    }

    /// Takes over the preset fields of `old`, the editor on the same face before it was
    /// filled from the model again.
    pub(super) fn keep_typing_of(&mut self, old: &Self) {
        self.wall_cells = old.wall_cells;
    }
}

impl ViewportApp {
    /// Mesh > Edit face…: opens the face editor on the one face selected (picked, or
    /// else implied by its corners); a note if there is not exactly one.
    pub(super) fn open_face_window(&mut self) {
        if self.document.is_none() {
            return;
        }
        let picked: Vec<Vec<VertexId>> = self
            .selection
            .explicit(ElementKind::Face)
            .iter()
            .cloned()
            .collect();
        let candidates: Vec<Vec<VertexId>> = if picked.is_empty() {
            self.scene
                .elements_of(ElementKind::Face)
                .into_iter()
                .filter(|key| self.selection.contains_all(key))
                .collect()
        } else {
            picked
        };
        let [key] = candidates.as_slice() else {
            self.notices.post(
                Severity::Note,
                Message::new(report::faces::SELECT_ONE_FACE).with_text(
                    "faces",
                    Message::new(report::count::FACES_ARE).with("n", candidates.len()),
                ),
            );
            return;
        };
        let key = key.clone();
        self.open_face_window_on(&key);
    }

    /// Opens the face editor on the face with the corners `key` (as `element_key` gives them).
    pub(super) fn open_face_window_on(&mut self, key: &[VertexId]) {
        let Some(document) = &self.document else {
            return;
        };
        let model = &document.model;
        let key = key.to_vec();
        let Some(&(face, is_internal)) = faces_of_keys(model, std::slice::from_ref(&key)).first()
        else {
            return;
        };
        let patch = model
            .iter_patches()
            .find(|p| p.faces.contains(&face))
            .map(|p| p.name.clone());
        let side = model
            .find_blocks_using_face(face)
            .first()
            .and_then(|block_id| {
                let block = model.block(*block_id)?;
                let loop_ids = &model.face(face)?.vertices;
                let index = (0..6).find(|f| {
                    let corners: Vec<VertexId> = HEX_FACE_CORNERS[*f]
                        .iter()
                        .map(|c| block.vertices[*c])
                        .collect();
                    let mut corners = crate::selection::element_key(&corners);
                    corners.dedup();
                    corners == crate::selection::element_key(loop_ids)
                })?;
                let normal = index / 2;
                let on_face: Vec<usize> = HEX_FACE_CORNERS[index].to_vec();
                let directions: Vec<usize> = (0..3).filter(|d| *d != normal).collect();
                let edges: Vec<usize> = directions
                    .iter()
                    .map(|d| {
                        (d * 4..d * 4 + 4)
                            .find(|e| {
                                let [a, b] = HEX_EDGE_CORNERS[*e];
                                on_face.contains(&a)
                                    && on_face.contains(&b)
                                    && block.vertices[a] != block.vertices[b]
                            })
                            .unwrap_or(d * 4)
                    })
                    .collect();
                Some(FaceSide {
                    block: *block_id,
                    directions: [directions[0], directions[1]],
                    edges: [edges[0], edges[1]],
                })
            });
        let (counts, gradings) = match &side {
            Some(side) => {
                let block = model.block(side.block).expect("found above");
                let entries = block.grading.edge_entries();
                let grading_of = |d: usize| DirectionGrading::of(&entries[d * 4..d * 4 + 4]);
                (
                    side.directions.map(|d| block.cells[d]),
                    side.directions.map(grading_of),
                )
            }
            None => (
                [1, 1],
                [DirectionGrading::Ratio(1.0), DirectionGrading::Ratio(1.0)],
            ),
        };
        let links = side.as_ref().map_or([None, None], |side| {
            let links = cell_links(model, side.block);
            side.directions.map(|d| links[d].clone())
        });
        self.block_window = None;
        self.edge_window = None;
        self.face_window = Some(FaceWindow {
            face,
            is_internal,
            opening_patch: patch.clone(),
            patch,
            side,
            opening_counts: counts,
            opening_links: links.clone(),
            links,
            counts,
            opening_gradings: gradings.clone(),
            gradings,
            wall_cells: [0.0; 2],
        });
    }

    /// The commands of the face editor: the patch change of its face and the block
    /// changes of its two directions. An error when linked directions disagree.
    pub(super) fn face_window_commands(
        &self,
        window: &FaceWindow,
    ) -> Result<Vec<ModelCommand>, Message<ReportId>> {
        let Some(document) = &self.document else {
            return Ok(Vec::new());
        };
        let model = &document.model;
        let mut commands = Vec::new();
        if window.patch != window.opening_patch && !window.is_internal {
            let faces = [(window.face, false)];
            let change = match &window.patch {
                Some(name) => {
                    commands_to_assign(model, &faces, &PatchTarget::Existing(name.clone()))?
                }
                None => commands_to_unassign(model, &faces),
            };
            commands.extend(change.commands);
        }
        if let Some(side) = &window.side {
            let Some(block) = model.block(side.block) else {
                return Ok(commands);
            };
            let mut counts = block.cells;
            let mut gradings = [None, None, None];
            let mut links = cell_links(model, side.block);
            for (k, direction) in side.directions.iter().enumerate() {
                counts[*direction] = window.counts[k];
                if window.links[k] != window.opening_links[k] {
                    links[*direction].clone_from(&window.links[k]);
                }
                gradings[*direction] = window.changed_grading(k);
            }
            commands.extend(command_to_link_cells(model, side.block, &links, counts));
            for (id, changed) in block_changes(model, side.block, counts, &gradings)? {
                if model.block(id) != Some(&changed) {
                    commands.push(ModelCommand::set_block(id, changed));
                }
            }
        }
        Ok(commands)
    }

    /// The face editor in the Element section: the patch, then the face's two directions
    /// (count, grading), and Apply and Cancel while something is pending. Closes by itself
    /// when the face is gone (an undo).
    pub(super) fn show_face_editor(&mut self, ui: &mut egui::Ui) {
        let is_pending = self.is_editor_pending;
        let unit = self.unit_label();
        let Some(window) = self.face_window.clone() else {
            return;
        };
        let Some(document) = &self.document else {
            return;
        };
        if document.model.face(window.face).is_none() {
            self.face_window = None;
            return;
        }
        let names = self.scene.patch_names();
        let default = default_patch_name(&document.model);
        let lengths: [f64; 2] = match &window.side {
            Some(side) => match document.model.block(side.block) {
                Some(block) => {
                    let all = self.edge_lengths(block);
                    side.edges.map(|e| all[e])
                }
                None => [0.0; 2],
            },
            None => [0.0; 2],
        };
        let preview = self.face_window_commands(&window);
        let Some(window) = &mut self.face_window else {
            return;
        };
        let shows_preview = &mut self.shows_grading_preview;
        let mut problems = Vec::new();
        let (mut is_applied, mut is_cancelled) = (false, false);
        ui.push_id("edit_face_window", |ui| {
            crate::ui::help::window_area(ui, text_src::help::edit_face::WINDOW);
            ui.horizontal(|ui| {
                ui.label(egui::RichText::new(text_src::label(labels::edit_face::PATCH)).strong());
                if window.is_internal {
                    ui.label(
                        egui::RichText::new(text_src::label(
                            labels::edit_face::INTERNAL_BETWEEN_TWO_BLOCKS_NO,
                        ))
                        .weak(),
                    );
                } else {
                    let shown = window.patch.clone().unwrap_or_else(|| {
                        Message::new(labels::edit_face::DEFAULT_PATCH)
                            .with("name", &default)
                            .resolve()
                    });
                    ui.scope(|ui| {
                        egui::ComboBox::from_id_salt("edit_face_patch")
                            .selected_text(shown)
                            .width(150.0)
                            .show_ui(ui, |ui| {
                                for name in &names {
                                    ui.selectable_value(
                                        &mut window.patch,
                                        Some(name.clone()),
                                        name,
                                    );
                                }
                                ui.selectable_value(
                                    &mut window.patch,
                                    None,
                                    Message::new(labels::edit_face::DEFAULT_PATCH)
                                        .with("name", &default)
                                        .resolve(),
                                );
                            });
                    });
                }
            });
            ui.add_space(4.0);
            match &window.side {
                Some(side) => {
                    for (k, (direction, length)) in side.directions.iter().zip(lengths).enumerate()
                    {
                        problems.extend(grading_ui(
                            ui,
                            ("edit_face", k),
                            &format!("x{}", direction + 1),
                            CountField::Editable(&mut window.counts[k], &mut window.links[k]),
                            &mut window.gradings[k],
                            &mut window.wall_cells[k],
                            length,
                            &unit,
                        ));
                        ui.add_space(4.0);
                    }
                    ui.label(
                        egui::RichText::new(text_src::label(
                            labels::edit_face::COUNTS_AND_GRADING_BELONG_TO,
                        ))
                        .small()
                        .weak(),
                    );
                }
                None => {
                    ui.label(
                        egui::RichText::new(text_src::label(
                            labels::edit_face::FACE_IN_NO_BLOCK_HAS,
                        ))
                        .small()
                        .weak(),
                    );
                }
            }
            if let Err(problem) = &preview {
                let colour = crate::reports::severity_colour(ui.visuals(), Severity::Warning);
                ui.label(egui::RichText::new(problem.resolve()).small().color(colour));
            }
            ui.checkbox(
                shows_preview,
                text_src::label(labels::edit_block::PREVIEW_IN_THE_VIEW),
            )
            .help(text_src::help::edit_block::PREVIEW);
            if is_pending {
                (is_applied, is_cancelled) = super::element_section::pending_bar(ui);
            }
        });
        for problem in problems {
            self.notices.post(Severity::Warning, problem);
        }
        if is_cancelled {
            self.face_window = None;
            return;
        }
        if is_applied {
            self.apply_face_window();
        }
    }

    /// Applies the face editor as one undo step ("Edit face"); the window closes. A
    /// conflict leaves it open with a warning.
    pub(super) fn apply_face_window(&mut self) {
        let Some(window) = self.face_window.clone() else {
            return;
        };
        let commands = match self.face_window_commands(&window) {
            Ok(commands) => commands,
            Err(problem) => {
                self.notices.post(Severity::Warning, problem);
                return;
            }
        };
        self.face_window = None;
        if commands.is_empty() {
            return;
        }
        let is_done = if self.has_step_tree {
            self.take_face_window(&window)
        } else {
            self.apply_edit(Message::new(status::step::EDIT_FACE), commands)
        };
        if is_done {
            let patch = match &window.patch {
                Some(name) => Message::new(report::common::AS_GIVEN).with("text", name),
                None => Message::new(report::common::DEFAULT_PATCH),
            };
            let message = match &window.side {
                Some(side) => Message::new(if window.is_internal {
                    report::faces::FACE_SET_INTERNAL_CELLS
                } else {
                    report::faces::FACE_SET_IN_PATCH_CELLS
                })
                .with("first_direction", side.directions[0] + 1)
                .with("first_cells", window.counts[0])
                .with("second_direction", side.directions[1] + 1)
                .with("second_cells", window.counts[1]),
                None => Message::new(report::faces::FACE_SET_IN_PATCH),
            };
            let message = if window.is_internal && window.side.is_some() {
                message
            } else {
                message.with_text("patch", patch)
            };
            self.notices.post(Severity::Note, message);
        }
    }
}
