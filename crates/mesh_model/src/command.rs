//! Serialisable model commands. Every edit is a command; `apply` returns the exact inverse.

use serde::{Deserialize, Serialize};

use crate::element::{Block, Face, Line, Patch, Settings, Vertex};
use crate::ids::{BlockId, ElementKey, FaceId, LineId, VertexId};
use crate::model::BlockMeshModel;
use text_src::{Message, ReportId, report};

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
/// Field names (`id`, `vertex`, ...) are self-describing, so only variants are documented.
///
/// Higher-level interactions (deleting a point with its lines, replacing a point, drawing a
/// closed face) are sequences of these, built by the helpers in [`crate::compose`].
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[allow(missing_docs)]
pub enum ModelCommand {
    /// Add a point.
    AddVertex { id: VertexId, vertex: Vertex },
    /// Remove a point (fails while a line uses it).
    RemoveVertex { id: VertexId },
    /// Replace a point's data (move, rename, project).
    SetVertex { id: VertexId, vertex: Vertex },
    /// Add a line between two existing points.
    AddLine { id: LineId, line: Line },
    /// Remove a line (faces and blocks that used it become Broken).
    RemoveLine { id: LineId },
    /// Replace a line's data.
    SetLine { id: LineId, line: Line },
    /// Add a face; all its sides must already have lines.
    AddFace { id: FaceId, face: Face },
    /// Remove a face (blocks that used it become Broken).
    RemoveFace { id: FaceId },
    /// Replace a face's data.
    SetFace { id: FaceId, face: Face },
    /// Add a block; its six sides must already be closed.
    AddBlock { id: BlockId, block: Block },
    /// Remove a block.
    RemoveBlock { id: BlockId },
    /// Replace a block's data.
    SetBlock { id: BlockId, block: Block },
    /// Add a patch.
    AddPatch { patch: Patch },
    /// Remove a patch by name.
    RemovePatch { name: String },
    /// Replace the patch of the same name.
    SetPatch { patch: Patch },
    /// Replace the global settings (boxed: they are by far the biggest payload, and every
    /// other command would carry their size around otherwise).
    SetSettings { settings: Box<Settings> },
}

impl ModelCommand {
    /// Adds a point.
    pub fn add_vertex(id: VertexId, vertex: Vertex) -> Self {
        Self::AddVertex { id, vertex }
    }

    /// Replaces a point.
    pub fn set_vertex(id: VertexId, vertex: Vertex) -> Self {
        Self::SetVertex { id, vertex }
    }

    /// Adds a line.
    pub fn add_line(id: LineId, line: Line) -> Self {
        Self::AddLine { id, line }
    }

    /// Replaces a line.
    pub fn set_line(id: LineId, line: Line) -> Self {
        Self::SetLine { id, line }
    }

    /// Adds a face.
    pub fn add_face(id: FaceId, face: Face) -> Self {
        Self::AddFace { id, face }
    }

    /// Replaces a face.
    pub fn set_face(id: FaceId, face: Face) -> Self {
        Self::SetFace { id, face }
    }

    /// Adds a block.
    pub fn add_block(id: BlockId, block: Block) -> Self {
        Self::AddBlock { id, block }
    }

    /// Replaces a block.
    pub fn set_block(id: BlockId, block: Block) -> Self {
        Self::SetBlock { id, block }
    }

    /// Adds a patch.
    pub fn add_patch(patch: Patch) -> Self {
        Self::AddPatch { patch }
    }

    /// Replaces a patch.
    pub fn set_patch(patch: Patch) -> Self {
        Self::SetPatch { patch }
    }

    /// Replaces the settings.
    pub fn set_settings(settings: Settings) -> Self {
        Self::SetSettings {
            settings: Box::new(settings),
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
            Self::AddVertex { id, vertex } => add_vertex(model, *id, vertex),
            Self::RemoveVertex { id } => remove_vertex(model, *id),
            Self::SetVertex { id, vertex } => set_vertex(model, *id, vertex),
            Self::AddLine { id, line } => add_line(model, *id, line),
            Self::RemoveLine { id } => remove_line(model, *id),
            Self::SetLine { id, line } => set_line(model, *id, line),
            Self::AddFace { id, face } => add_face(model, *id, face),
            Self::RemoveFace { id } => remove_face(model, *id),
            Self::SetFace { id, face } => set_face(model, *id, face),
            Self::AddBlock { id, block } => add_block(model, *id, block),
            Self::RemoveBlock { id } => remove_block(model, *id),
            Self::SetBlock { id, block } => set_block(model, *id, block),
            Self::AddPatch { patch } => add_patch(model, patch),
            Self::RemovePatch { name } => remove_patch(model, name),
            Self::SetPatch { patch } => set_patch(model, patch),
            Self::SetSettings { settings } => {
                let old = std::mem::replace(&mut model.settings, settings.as_ref().clone());
                Ok(Self::SetSettings {
                    settings: Box::new(old),
                })
            }
        }
    }
}

/// What applying a command returns: the command that undoes it.
type Applied = Result<ModelCommand, CommandError>;

fn add_vertex(model: &mut BlockMeshModel, id: VertexId, vertex: &Vertex) -> Applied {
    let key = ElementKey::Vertex(id);
    if model.vertices.contains_key(&id) {
        return Err(CommandError::AlreadyExists(key));
    }
    model.vertices.insert(id, vertex.clone());
    model.reserve_raw_id(id.raw());
    Ok(ModelCommand::RemoveVertex { id })
}

fn remove_vertex(model: &mut BlockMeshModel, id: VertexId) -> Applied {
    let key = ElementKey::Vertex(id);
    if let Some(line) = model.lines_at(id).first() {
        let line = *line;
        return Err(CommandError::VertexStillUsed { vertex: id, line });
    }
    let Some(vertex) = model.vertices.remove(&id) else {
        return Err(CommandError::NotFound(key));
    };
    Ok(ModelCommand::AddVertex { id, vertex })
}

fn set_vertex(model: &mut BlockMeshModel, id: VertexId, vertex: &Vertex) -> Applied {
    let key = ElementKey::Vertex(id);
    let Some(slot) = model.vertices.get_mut(&id) else {
        return Err(CommandError::NotFound(key));
    };
    let vertex = std::mem::replace(slot, vertex.clone());
    Ok(ModelCommand::SetVertex { id, vertex })
}

fn add_line(model: &mut BlockMeshModel, id: LineId, line: &Line) -> Applied {
    let key = ElementKey::Line(id);
    if model.lines.contains_key(&id) {
        return Err(CommandError::AlreadyExists(key));
    }
    check_line(model, line, None)?;
    model.insert_line(id, line.clone());
    model.reserve_raw_id(id.raw());
    Ok(ModelCommand::RemoveLine { id })
}

fn remove_line(model: &mut BlockMeshModel, id: LineId) -> Applied {
    let key = ElementKey::Line(id);
    let Some(line) = model.remove_line(id) else {
        return Err(CommandError::NotFound(key));
    };
    Ok(ModelCommand::AddLine { id, line })
}

fn set_line(model: &mut BlockMeshModel, id: LineId, line: &Line) -> Applied {
    let key = ElementKey::Line(id);
    if !model.lines.contains_key(&id) {
        return Err(CommandError::NotFound(key));
    }
    check_line(model, line, Some(id))?;
    let line = model.insert_line(id, line.clone()).expect("checked above");
    Ok(ModelCommand::SetLine { id, line })
}

fn add_face(model: &mut BlockMeshModel, id: FaceId, face: &Face) -> Applied {
    let key = ElementKey::Face(id);
    if model.faces.contains_key(&id) {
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
    model.insert_face(id, face.clone());
    model.reserve_raw_id(id.raw());
    Ok(ModelCommand::RemoveFace { id })
}

fn remove_face(model: &mut BlockMeshModel, id: FaceId) -> Applied {
    let key = ElementKey::Face(id);
    let Some(face) = model.remove_face(id) else {
        return Err(CommandError::NotFound(key));
    };
    Ok(ModelCommand::AddFace { id, face })
}

fn set_face(model: &mut BlockMeshModel, id: FaceId, face: &Face) -> Applied {
    let key = ElementKey::Face(id);
    if !model.faces.contains_key(&id) {
        return Err(CommandError::NotFound(key));
    }
    check_face_shape(face)?;
    let face = model.insert_face(id, face.clone()).expect("checked above");
    Ok(ModelCommand::SetFace { id, face })
}

fn add_block(model: &mut BlockMeshModel, id: BlockId, block: &Block) -> Applied {
    let key = ElementKey::Block(id);
    if model.blocks.contains_key(&id) {
        return Err(CommandError::AlreadyExists(key));
    }
    check_block_shape(block)?;
    let loops = crate::model::hex_face_loops(&block.vertices);
    let is_open = |points: &Vec<VertexId>| match points.len() {
        2 => model.find_line_between(points[0], points[1]).is_none(),
        3 | 4 => (model.find_face_by_loop(points))
            .is_none_or(|f| model.face_state(f) != Some(crate::ElementState::Closed)),
        _ => true,
    };
    if let Some(side) = loops.iter().position(is_open) {
        return Err(CommandError::BlockSideNotClosed { side });
    }
    model.insert_block(id, block.clone());
    model.reserve_raw_id(id.raw());
    Ok(ModelCommand::RemoveBlock { id })
}

fn remove_block(model: &mut BlockMeshModel, id: BlockId) -> Applied {
    let key = ElementKey::Block(id);
    let Some(block) = model.remove_block(id) else {
        return Err(CommandError::NotFound(key));
    };
    Ok(ModelCommand::AddBlock { id, block })
}

fn set_block(model: &mut BlockMeshModel, id: BlockId, block: &Block) -> Applied {
    let key = ElementKey::Block(id);
    if !model.blocks.contains_key(&id) {
        return Err(CommandError::NotFound(key));
    }
    check_block_shape(block)?;
    let block = (model.insert_block(id, block.clone())).expect("checked above");
    Ok(ModelCommand::SetBlock { id, block })
}

fn add_patch(model: &mut BlockMeshModel, patch: &Patch) -> Applied {
    let name = patch.name.clone();
    let key = ElementKey::Patch(name.clone());
    if name.is_empty() {
        return Err(CommandError::EmptyPatchName);
    }
    if model.patches.contains_key(&name) {
        return Err(CommandError::AlreadyExists(key));
    }
    model.patches.insert(name.clone(), patch.clone());
    Ok(ModelCommand::RemovePatch { name })
}

fn remove_patch(model: &mut BlockMeshModel, name: &str) -> Applied {
    let key = ElementKey::Patch(name.to_string());
    let Some(patch) = model.patches.remove(name) else {
        return Err(CommandError::NotFound(key));
    };
    Ok(ModelCommand::AddPatch { patch })
}

fn set_patch(model: &mut BlockMeshModel, patch: &Patch) -> Applied {
    let key = ElementKey::Patch(patch.name.clone());
    let Some(slot) = model.patches.get_mut(&patch.name) else {
        return Err(CommandError::NotFound(key));
    };
    let patch = std::mem::replace(slot, patch.clone());
    Ok(ModelCommand::SetPatch { patch })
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
