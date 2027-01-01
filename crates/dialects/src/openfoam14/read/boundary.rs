//! Reading faces and patches.

use super::{Importer, loop_of};
use crate::Severity;
use crate::openfoam14::read::items::{
    ParsedPatch, PatchFace, Ref, list_items, parse_boundary, parse_faces, parse_legacy_patches,
    patch_type_of,
};
use foam_dict::{Dict, Value};
use mesh_model::compose::commands_to_add_closed_face;
use mesh_model::{DefaultPatch, FaceId, FaceKind, HEX_FACE_CORNERS, ModelCommand, Patch, VertexId};
use text_src::{Message, ReportId, report, status};

impl Importer {
    pub(super) fn read_faces(&mut self, dict: &Dict) {
        let Some(values) = dict.find_values("faces") else {
            return;
        };
        let mut problems = Vec::new();
        let items = list_items(values, &mut problems, "faces");
        let faces = parse_faces(items, &mut problems);
        self.report_all(problems);
        for face in faces {
            let Some(raw) = self.vertices_of(&face.corners) else {
                self.report(
                    Severity::Error,
                    Message::new(report::import::FACE_POINT_MISSING),
                );
                continue;
            };
            let loop_ids = loop_of(&raw);
            if loop_ids.len() < 3 {
                self.report(
                    Severity::Warning,
                    Message::new(report::import::FACE_DEGENERATE),
                );
                continue;
            }
            let loop_ids = if matches!(face.kind, FaceKind::Sweep(_)) {
                // For `sweep` the order is part of the meaning; it is never reordered.
                loop_ids
            } else {
                self.block_face_order(loop_ids, Message::new(report::import::CROSSED_FACES_ENTRY))
            };
            self.set_face_kind(&loop_ids, face.kind);
        }
    }

    /// A loop as an existing face orders it, if the loop lists that face's four corners in a
    /// crossed order (for example `0 1 3 2` for the face `0 1 2 3`).
    ///
    /// blockMesh matches faces by their set of points, so such a loop means the same face; the
    /// model keeps faces as loops, so the face's own order is used and a note is reported.
    /// Loops that already match a face, or match none by their points, are returned unchanged.
    pub(super) fn block_face_order(
        &mut self,
        loop_ids: Vec<VertexId>,
        note: Message<ReportId>,
    ) -> Vec<VertexId> {
        if loop_ids.len() != 4 || self.model.find_face_by_loop(&loop_ids).is_some() {
            return loop_ids;
        }
        let mut wanted = loop_ids.clone();
        wanted.sort_unstable();
        let found = self.model.iter_faces().find_map(|(_, face)| {
            let mut corners = face.vertices.clone();
            corners.sort_unstable();
            (corners == wanted).then(|| face.vertices.clone())
        });
        match found {
            Some(ordered) => {
                self.report(Severity::Note, note);
                ordered
            }
            None => loop_ids,
        }
    }

    /// Gives the face with this loop its kind, creating the face if no block made it.
    ///
    /// The loop keeps the order the file gives: for a `sweep` face the start point and the
    /// direction decide how the face is interpolated, so the block's own order is not enough.
    pub(super) fn set_face_kind(&mut self, loop_ids: &[VertexId], kind: FaceKind) {
        match self.model.find_face_by_loop(loop_ids) {
            Some(id) => {
                let Some(mut face) = self.model.face(id).cloned() else {
                    return;
                };
                face.kind = kind;
                if loop_ids.len() == 4 {
                    face.vertices = loop_ids.to_vec();
                }
                self.run(
                    Message::new(status::step::IMPORT_FACE_KIND),
                    vec![ModelCommand::set_face(id, face)],
                );
            }
            None => {
                let commands = commands_to_add_closed_face(&mut self.model, loop_ids, kind);
                self.run(Message::new(status::step::IMPORT_FACE), commands);
            }
        }
    }

    pub(super) fn read_patches(&mut self, dict: &Dict) {
        let mut problems = Vec::new();
        let mut messages = Vec::new();
        let parsed = if let Some(values) = dict.find_values("boundary") {
            let items = list_items(values, &mut problems, "boundary");
            parse_boundary(items, self.factor, &mut problems, &mut messages)
        } else if let Some(values) = dict.find_values("patches") {
            self.report(
                Severity::Warning,
                Message::new(report::import::PATCHES_CONVERTED),
            );
            let items = list_items(values, &mut problems, "patches");
            parse_legacy_patches(items, &mut problems, &mut messages)
        } else {
            Vec::new()
        };
        self.report_all(problems);
        for (severity, message) in messages {
            self.report(severity, message);
        }
        for patch in parsed {
            self.add_patch(patch);
        }
    }

    /// The loop of a patch face, or `None` if it cannot be resolved.
    /// The four corners of a patch face as written (repeats kept), or `None` if unresolved.
    pub(super) fn patch_face_corners(&self, face: &PatchFace) -> Option<Vec<VertexId>> {
        match face {
            PatchFace::Corners(references) => self.vertices_of(references),
            PatchFace::BlockFace { block, index } => {
                let position = match block {
                    Ref::Index(i) => *i,
                    Ref::Name(name) => *self.block_names.get(name)?,
                };
                let corners = (*self.block_corners.get(position)?)?;
                Some(HEX_FACE_CORNERS[*index].map(|c| corners[c]).to_vec())
            }
        }
    }

    pub(super) fn add_patch(&mut self, parsed: ParsedPatch) {
        let mut faces: Vec<FaceId> = Vec::new();
        let mut degenerate_faces: Vec<Vec<VertexId>> = Vec::new();
        for face in &parsed.faces {
            let Some(corners) = self.patch_face_corners(face) else {
                self.report(
                    Severity::Error,
                    Message::new(report::import::PATCH_FACE_MISSING).with("patch", &parsed.name),
                );
                continue;
            };
            let loop_ids = loop_of(&corners);
            if loop_ids.len() < 3 {
                degenerate_faces.push(corners);
                continue;
            }
            let loop_ids = self.block_face_order(
                loop_ids,
                Message::new(report::import::CROSSED_PATCH_FACE).with("patch", &parsed.name),
            );
            match self.model.find_face_by_loop(&loop_ids) {
                Some(id) if !faces.contains(&id) => faces.push(id),
                Some(_) => {}
                None => self.report(
                    Severity::Error,
                    Message::new(report::import::PATCH_FACE_UNMATCHED).with("patch", &parsed.name),
                ),
            }
        }
        if !degenerate_faces.is_empty() {
            self.report(
                Severity::Note,
                Message::new(report::import::PATCH_COLLAPSED_FACES)
                    .with("patch", &parsed.name)
                    .with_text(
                        "faces",
                        Message::new(report::count::FACES).with("n", degenerate_faces.len()),
                    ),
            );
            self.patch_degenerate_faces
                .insert(parsed.name.clone(), degenerate_faces);
        }
        self.patch_order.push(parsed.name.clone());
        if !parsed.extra_entries.is_empty() {
            self.report(
                Severity::Note,
                Message::new(report::import::PATCH_ENTRIES_KEPT).with("patch", &parsed.name),
            );
            self.patch_passthrough
                .insert(parsed.name.clone(), parsed.extra_entries);
        }
        let patch = Patch {
            name: parsed.name,
            patch_type: parsed.patch_type,
            faces,
            groups: parsed.groups,
        };
        self.run(
            Message::new(status::step::IMPORT_PATCH),
            vec![ModelCommand::add_patch(patch)],
        );
    }

    pub(super) fn read_default_patch(&mut self, dict: &Dict) -> Option<DefaultPatch> {
        let body = dict.find_dict("defaultPatch")?;
        let word = |key: &str| {
            body.find_values(key)
                .and_then(|v| v.first())
                .and_then(Value::as_word)
        };
        // blockMesh's defaults when an entry is missing: name `defaultFaces`, type `empty`.
        let name = word("name").unwrap_or("defaultFaces").to_string();
        Some(DefaultPatch {
            name,
            patch_type: patch_type_of(word("type").unwrap_or("empty")),
        })
    }

    pub(super) fn read_merge_pairs(&mut self, dict: &Dict) -> Vec<(String, String)> {
        let Some(values) = dict.find_values("mergePatchPairs") else {
            return Vec::new();
        };
        let mut problems = Vec::new();
        let items = list_items(values, &mut problems, "mergePatchPairs");
        let pairs = items
            .iter()
            .filter_map(|pair| {
                let names = pair.as_list()?;
                Some((
                    names.first()?.as_word()?.to_string(),
                    names.get(1)?.as_word()?.to_string(),
                ))
            })
            .collect();
        self.report_all(problems);
        pairs
    }
}
