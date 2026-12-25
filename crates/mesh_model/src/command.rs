//! Serialisable model commands. Every edit is a command; `apply` returns the exact inverse.

use serde::{Deserialize, Serialize};

use crate::element::{Block, ChangeState, Face, Line, Patch, Settings, Vertex};
use crate::ids::{BlockId, ElementKey, FaceId, LineId, VertexId};
use crate::model::BlockMeshModel;
use text_src::{Message, ReportId, report};

/// How a command updates the change flag of the element it touches.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum FlagUpdate {
    /// Derive it: adds become `Added`; edits become `Edited` (an `Added` element stays `Added`).
    Auto,
    /// Set exactly this state. Inverse commands use it to restore the previous flag.
    Exact(ChangeState),
}

/// Why a command could not be applied. The model is unchanged when this is returned.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CommandError {
    /// The id (or patch name) is already used.
    AlreadyExists(ElementKey),
    /// The element does not exist.
    NotFound(ElementKey),
    /// A referenced point does not exist.
    MissingVertex(VertexId),
    /// A line needs two different end points.
    SameEndpoints,
    /// A line between these points already exists.
    DuplicateLine(LineId),
    /// A point cannot be removed while a line still uses it.
    VertexStillUsed {
        /// The point.
        vertex: VertexId,
        /// A line that uses it.
        line: LineId,
    },
    /// A face needs 3 or 4 different points.
    BadFaceVertices,
    /// A side of the face has no line yet: faces are created only when closed.
    FaceSideHasNoLine {
        /// First point of the open side.
        from: VertexId,
        /// Second point of the open side.
        to: VertexId,
    },
    /// A face with this loop already exists.
    DuplicateFace(FaceId),
    /// A block side has no closed face (or line, if collapsed): blocks are created only when closed.
    BlockSideNotClosed {
        /// Index of the side in blockMesh face order (0..6).
        side: usize,
    },
    /// A block needs at least four different points and cell counts of at least one.
    BadBlock,
    /// A patch needs a name.
    EmptyPatchName,
}

impl CommandError {
    /// What went wrong, as a message.
    pub fn message(&self) -> Message<ReportId> {
        match self {
            Self::AlreadyExists(key) => {
                Message::new(report::edit::ALREADY_EXISTS).with_text("element", key.message())
            }
            Self::NotFound(key) => {
                Message::new(report::edit::NOT_FOUND).with_text("element", key.message())
            }
            Self::MissingVertex(v) => Message::new(report::edit::POINT_MISSING).with("point", v),
            Self::SameEndpoints => Message::new(report::edit::SAME_ENDPOINTS),
            Self::DuplicateLine(l) => Message::new(report::edit::DUPLICATE_LINE).with("line", l),
            Self::VertexStillUsed { vertex, line } => Message::new(report::edit::POINT_STILL_USED)
                .with("point", vertex)
                .with("line", line),
            Self::BadFaceVertices => Message::new(report::edit::BAD_FACE_POINTS),
            Self::FaceSideHasNoLine { from, to } => {
                Message::new(report::edit::FACE_SIDE_WITHOUT_LINE)
                    .with("from", from)
                    .with("to", to)
            }
            Self::DuplicateFace(face) => {
                Message::new(report::edit::DUPLICATE_FACE).with("face", face)
            }
            Self::BlockSideNotClosed { side } => {
                Message::new(report::edit::BLOCK_SIDE_NOT_CLOSED).with("side", side)
            }
            Self::BadBlock => Message::new(report::edit::BAD_BLOCK),
            Self::EmptyPatchName => Message::new(report::edit::EMPTY_PATCH_NAME),
        }
    }
}

impl std::fmt::Display for CommandError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.message().resolve())
    }
}

impl std::error::Error for CommandError {}

/// One primitive, serialisable model edit.
///
/// Field names (`id`, `vertex`, `flag`, ...) are self-describing, so only variants are documented.
///
/// Higher-level interactions (deleting a point with its lines, replacing a point, drawing a
/// closed face) are sequences of these, built by the helpers in [`crate::compose`].
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[allow(missing_docs)]
pub enum ModelCommand {
    /// Add a point.
    AddVertex {
        id: VertexId,
        vertex: Vertex,
        flag: FlagUpdate,
    },
    /// Remove a point (fails while a line uses it).
    RemoveVertex { id: VertexId },
    /// Replace a point's data (move, rename, project).
    SetVertex {
        id: VertexId,
        vertex: Vertex,
        flag: FlagUpdate,
    },
    /// Add a line between two existing points.
    AddLine {
        id: LineId,
        line: Line,
        flag: FlagUpdate,
    },
    /// Remove a line (faces and blocks that used it become Broken).
    RemoveLine { id: LineId },
    /// Replace a line's data.
    SetLine {
        id: LineId,
        line: Line,
        flag: FlagUpdate,
    },
    /// Add a face; all its sides must already have lines.
    AddFace {
        id: FaceId,
        face: Face,
        flag: FlagUpdate,
    },
    /// Remove a face (blocks that used it become Broken).
    RemoveFace { id: FaceId },
    /// Replace a face's data.
    SetFace {
        id: FaceId,
        face: Face,
        flag: FlagUpdate,
    },
    /// Add a block; its six sides must already be closed.
    AddBlock {
        id: BlockId,
        block: Block,
        flag: FlagUpdate,
    },
    /// Remove a block.
    RemoveBlock { id: BlockId },
    /// Replace a block's data.
    SetBlock {
        id: BlockId,
        block: Block,
        flag: FlagUpdate,
    },
    /// Add a patch.
    AddPatch { patch: Patch, flag: FlagUpdate },
    /// Remove a patch by name.
    RemovePatch { name: String },
    /// Replace the patch of the same name.
    SetPatch { patch: Patch, flag: FlagUpdate },
    /// Replace the global settings (boxed: they are by far the biggest payload, and every
    /// other command would carry their size around otherwise).
    SetSettings {
        settings: Box<Settings>,
        flag: FlagUpdate,
    },
}

impl ModelCommand {
    /// Adds a point, flagged `Added`.
    pub fn add_vertex(id: VertexId, vertex: Vertex) -> Self {
        Self::AddVertex {
            id,
            vertex,
            flag: FlagUpdate::Auto,
        }
    }

    /// Replaces a point, flagged `Edited`.
    pub fn set_vertex(id: VertexId, vertex: Vertex) -> Self {
        Self::SetVertex {
            id,
            vertex,
            flag: FlagUpdate::Auto,
        }
    }

    /// Adds a line, flagged `Added`.
    pub fn add_line(id: LineId, line: Line) -> Self {
        Self::AddLine {
            id,
            line,
            flag: FlagUpdate::Auto,
        }
    }

    /// Replaces a line, flagged `Edited`.
    pub fn set_line(id: LineId, line: Line) -> Self {
        Self::SetLine {
            id,
            line,
            flag: FlagUpdate::Auto,
        }
    }

    /// Adds a face, flagged `Added`.
    pub fn add_face(id: FaceId, face: Face) -> Self {
        Self::AddFace {
            id,
            face,
            flag: FlagUpdate::Auto,
        }
    }

    /// Replaces a face, flagged `Edited`.
    pub fn set_face(id: FaceId, face: Face) -> Self {
        Self::SetFace {
            id,
            face,
            flag: FlagUpdate::Auto,
        }
    }

    /// Adds a block, flagged `Added`.
    pub fn add_block(id: BlockId, block: Block) -> Self {
        Self::AddBlock {
            id,
            block,
            flag: FlagUpdate::Auto,
        }
    }

    /// Replaces a block, flagged `Edited`.
    pub fn set_block(id: BlockId, block: Block) -> Self {
        Self::SetBlock {
            id,
            block,
            flag: FlagUpdate::Auto,
        }
    }

    /// Adds a patch, flagged `Added`.
    pub fn add_patch(patch: Patch) -> Self {
        Self::AddPatch {
            patch,
            flag: FlagUpdate::Auto,
        }
    }

    /// Replaces a patch, flagged `Edited`.
    pub fn set_patch(patch: Patch) -> Self {
        Self::SetPatch {
            patch,
            flag: FlagUpdate::Auto,
        }
    }

    /// Replaces the settings, flagged `Edited`.
    pub fn set_settings(settings: Settings) -> Self {
        Self::SetSettings {
            settings: Box::new(settings),
            flag: FlagUpdate::Auto,
        }
    }

    /// Puts the points `ids` gives in place of those it names, in the elements of the command
    /// (the settings are left alone).
    pub fn rename_points(&mut self, ids: &std::collections::BTreeMap<VertexId, VertexId>) {
        let rename = |id: &mut VertexId| *id = ids.get(id).copied().unwrap_or(*id);
        match self {
            Self::AddVertex { id, .. } | Self::RemoveVertex { id } | Self::SetVertex { id, .. } => {
                rename(id);
            }
            Self::AddLine { line, .. } | Self::SetLine { line, .. } => {
                rename(&mut line.start);
                rename(&mut line.end);
            }
            Self::AddFace { face, .. } | Self::SetFace { face, .. } => {
                face.vertices.iter_mut().for_each(rename);
            }
            Self::AddBlock { block, .. } | Self::SetBlock { block, .. } => {
                block.vertices.iter_mut().for_each(rename);
            }
            Self::RemoveLine { .. }
            | Self::RemoveFace { .. }
            | Self::RemoveBlock { .. }
            | Self::AddPatch { .. }
            | Self::RemovePatch { .. }
            | Self::SetPatch { .. }
            | Self::SetSettings { .. } => {}
        }
    }

    /// Applies the command and returns the command that exactly undoes it.
    ///
    /// # Errors
    /// Returns a [`CommandError`] and leaves the model unchanged if a precondition fails.
    pub fn apply(&self, model: &mut BlockMeshModel) -> Result<ModelCommand, CommandError> {
        match self {
            Self::AddVertex { id, vertex, flag } => {
                let key = ElementKey::Vertex(*id);
                if model.vertices.contains_key(id) {
                    return Err(CommandError::AlreadyExists(key));
                }
                model.vertices.insert(*id, vertex.clone());
                model.reserve_raw_id(id.raw());
                model.flag_added(key, *flag);
                Ok(Self::RemoveVertex { id: *id })
            }
            Self::RemoveVertex { id } => {
                let key = ElementKey::Vertex(*id);
                if !model.vertices.contains_key(id) {
                    return Err(CommandError::NotFound(key));
                }
                if let Some(line) = model.lines_at(*id).first() {
                    return Err(CommandError::VertexStillUsed {
                        vertex: *id,
                        line: *line,
                    });
                }
                let vertex = model.vertices.remove(id).expect("checked above");
                let previous = model.flag_removed(key);
                Ok(Self::AddVertex {
                    id: *id,
                    vertex,
                    flag: FlagUpdate::Exact(previous),
                })
            }
            Self::SetVertex { id, vertex, flag } => {
                let key = ElementKey::Vertex(*id);
                let slot = model
                    .vertices
                    .get_mut(id)
                    .ok_or(CommandError::NotFound(key.clone()))?;
                let old = std::mem::replace(slot, vertex.clone());
                let previous = model.current_flag(&key);
                model.flag_edited(key, *flag);
                Ok(Self::SetVertex {
                    id: *id,
                    vertex: old,
                    flag: FlagUpdate::Exact(previous),
                })
            }
            Self::AddLine { id, line, flag } => {
                let key = ElementKey::Line(*id);
                if model.lines.contains_key(id) {
                    return Err(CommandError::AlreadyExists(key));
                }
                check_line(model, line, None)?;
                model.insert_line(*id, line.clone());
                model.reserve_raw_id(id.raw());
                model.flag_added(key, *flag);
                Ok(Self::RemoveLine { id: *id })
            }
            Self::RemoveLine { id } => {
                let key = ElementKey::Line(*id);
                let line = model
                    .remove_line(*id)
                    .ok_or(CommandError::NotFound(key.clone()))?;
                let previous = model.flag_removed(key);
                Ok(Self::AddLine {
                    id: *id,
                    line,
                    flag: FlagUpdate::Exact(previous),
                })
            }
            Self::SetLine { id, line, flag } => {
                let key = ElementKey::Line(*id);
                if !model.lines.contains_key(id) {
                    return Err(CommandError::NotFound(key));
                }
                check_line(model, line, Some(*id))?;
                let old = model.insert_line(*id, line.clone()).expect("checked above");
                let previous = model.current_flag(&key);
                model.flag_edited(key, *flag);
                Ok(Self::SetLine {
                    id: *id,
                    line: old,
                    flag: FlagUpdate::Exact(previous),
                })
            }
            Self::AddFace { id, face, flag } => {
                let key = ElementKey::Face(*id);
                if model.faces.contains_key(id) {
                    return Err(CommandError::AlreadyExists(key));
                }
                check_face_shape(face)?;
                if let Some(existing) = model.find_face_by_loop(&face.vertices) {
                    return Err(CommandError::DuplicateFace(existing));
                }
                let n = face.vertices.len();
                for i in 0..n {
                    let (from, to) = (face.vertices[i], face.vertices[(i + 1) % n]);
                    for v in [from, to] {
                        if !model.vertices.contains_key(&v) {
                            return Err(CommandError::MissingVertex(v));
                        }
                    }
                    if model.find_line_between(from, to).is_none() {
                        return Err(CommandError::FaceSideHasNoLine { from, to });
                    }
                }
                model.insert_face(*id, face.clone());
                model.reserve_raw_id(id.raw());
                model.flag_added(key, *flag);
                Ok(Self::RemoveFace { id: *id })
            }
            Self::RemoveFace { id } => {
                let key = ElementKey::Face(*id);
                let face = model
                    .remove_face(*id)
                    .ok_or(CommandError::NotFound(key.clone()))?;
                let previous = model.flag_removed(key);
                Ok(Self::AddFace {
                    id: *id,
                    face,
                    flag: FlagUpdate::Exact(previous),
                })
            }
            Self::SetFace { id, face, flag } => {
                let key = ElementKey::Face(*id);
                if !model.faces.contains_key(id) {
                    return Err(CommandError::NotFound(key));
                }
                check_face_shape(face)?;
                let old = model.insert_face(*id, face.clone()).expect("checked above");
                let previous = model.current_flag(&key);
                model.flag_edited(key, *flag);
                Ok(Self::SetFace {
                    id: *id,
                    face: old,
                    flag: FlagUpdate::Exact(previous),
                })
            }
            Self::AddBlock { id, block, flag } => {
                let key = ElementKey::Block(*id);
                if model.blocks.contains_key(id) {
                    return Err(CommandError::AlreadyExists(key));
                }
                check_block_shape(block)?;
                for (side, loop_ids) in crate::model::hex_face_loops(&block.vertices)
                    .iter()
                    .enumerate()
                {
                    let is_closed = match loop_ids.len() {
                        2 => model.find_line_between(loop_ids[0], loop_ids[1]).is_some(),
                        3 | 4 => model.find_face_by_loop(loop_ids).is_some_and(|f| {
                            model.face_state(f) == Some(crate::ElementState::Closed)
                        }),
                        _ => false,
                    };
                    if !is_closed {
                        return Err(CommandError::BlockSideNotClosed { side });
                    }
                }
                model.insert_block(*id, block.clone());
                model.reserve_raw_id(id.raw());
                model.flag_added(key, *flag);
                Ok(Self::RemoveBlock { id: *id })
            }
            Self::RemoveBlock { id } => {
                let key = ElementKey::Block(*id);
                let block = model
                    .remove_block(*id)
                    .ok_or(CommandError::NotFound(key.clone()))?;
                let previous = model.flag_removed(key);
                Ok(Self::AddBlock {
                    id: *id,
                    block,
                    flag: FlagUpdate::Exact(previous),
                })
            }
            Self::SetBlock { id, block, flag } => {
                let key = ElementKey::Block(*id);
                if !model.blocks.contains_key(id) {
                    return Err(CommandError::NotFound(key));
                }
                check_block_shape(block)?;
                let old = model
                    .insert_block(*id, block.clone())
                    .expect("checked above");
                let previous = model.current_flag(&key);
                model.flag_edited(key, *flag);
                Ok(Self::SetBlock {
                    id: *id,
                    block: old,
                    flag: FlagUpdate::Exact(previous),
                })
            }
            Self::AddPatch { patch, flag } => {
                let key = ElementKey::Patch(patch.name.clone());
                if patch.name.is_empty() {
                    return Err(CommandError::EmptyPatchName);
                }
                if model.patches.contains_key(&patch.name) {
                    return Err(CommandError::AlreadyExists(key));
                }
                model.patches.insert(patch.name.clone(), patch.clone());
                model.flag_added(key, *flag);
                Ok(Self::RemovePatch {
                    name: patch.name.clone(),
                })
            }
            Self::RemovePatch { name } => {
                let key = ElementKey::Patch(name.clone());
                let patch = model
                    .patches
                    .remove(name)
                    .ok_or(CommandError::NotFound(key.clone()))?;
                let previous = model.flag_removed(key);
                Ok(Self::AddPatch {
                    patch,
                    flag: FlagUpdate::Exact(previous),
                })
            }
            Self::SetPatch { patch, flag } => {
                let key = ElementKey::Patch(patch.name.clone());
                let slot = model
                    .patches
                    .get_mut(&patch.name)
                    .ok_or(CommandError::NotFound(key.clone()))?;
                let old = std::mem::replace(slot, patch.clone());
                let previous = model.current_flag(&key);
                model.flag_edited(key, *flag);
                Ok(Self::SetPatch {
                    patch: old,
                    flag: FlagUpdate::Exact(previous),
                })
            }
            Self::SetSettings { settings, flag } => {
                let old = std::mem::replace(&mut model.settings, settings.as_ref().clone());
                let previous = model.current_flag(&ElementKey::Settings);
                model.flag_edited(ElementKey::Settings, *flag);
                Ok(Self::SetSettings {
                    settings: Box::new(old),
                    flag: FlagUpdate::Exact(previous),
                })
            }
        }
    }
}

/// Checks end points and uniqueness of a line; `own_id` is excluded from the duplicate search.
fn check_line(
    model: &BlockMeshModel,
    line: &Line,
    own_id: Option<LineId>,
) -> Result<(), CommandError> {
    if line.start == line.end {
        return Err(CommandError::SameEndpoints);
    }
    for v in [line.start, line.end] {
        if !model.vertices.contains_key(&v) {
            return Err(CommandError::MissingVertex(v));
        }
    }
    match model.find_line_between(line.start, line.end) {
        Some(existing) if Some(existing) != own_id => Err(CommandError::DuplicateLine(existing)),
        _ => Ok(()),
    }
}

/// A face has 3 or 4 different points.
fn check_face_shape(face: &Face) -> Result<(), CommandError> {
    let n = face.vertices.len();
    let is_distinct = (0..n).all(|i| (i + 1..n).all(|j| face.vertices[i] != face.vertices[j]));
    if (3..=4).contains(&n) && is_distinct {
        Ok(())
    } else {
        Err(CommandError::BadFaceVertices)
    }
}

/// A block has at least four different points and positive cell counts.
fn check_block_shape(block: &Block) -> Result<(), CommandError> {
    let mut distinct = block.vertices.to_vec();
    distinct.sort();
    distinct.dedup();
    if distinct.len() >= 4 && block.cells.iter().all(|c| *c >= 1) {
        Ok(())
    } else {
        Err(CommandError::BadBlock)
    }
}
