//! Builders that turn one user interaction into a sequence of primitive commands.
//!
//! The model never guesses that something could be closed. A tool that knows the user has just
//! closed a loop calls these builders; the builders create the missing lines and the face or
//! block together, so the element is registered at the moment it closes.

use crate::command::ModelCommand;
use crate::element::{Block, Face, FaceKind, Line, LineShape};
use crate::ids::VertexId;
use crate::model::{BlockMeshModel, hex_face_loops, is_same_loop};

/// Collects the lines and faces to create, skipping ones that already exist or are pending.
struct Builder<'a> {
    model: &'a mut BlockMeshModel,
    commands: Vec<ModelCommand>,
    pending_sides: Vec<(VertexId, VertexId)>,
    pending_loops: Vec<Vec<VertexId>>,
}

impl<'a> Builder<'a> {
    fn new(model: &'a mut BlockMeshModel) -> Self {
        Self {
            model,
            commands: Vec::new(),
            pending_sides: Vec::new(),
            pending_loops: Vec::new(),
        }
    }

    /// Adds a straight line between two points unless one exists or is pending.
    fn ensure_line(&mut self, a: VertexId, b: VertexId) {
        let is_pending = self
            .pending_sides
            .iter()
            .any(|(x, y)| (*x, *y) == (a, b) || (*x, *y) == (b, a));
        if a == b || is_pending || self.model.find_line_between(a, b).is_some() {
            return;
        }
        let id = self.model.allocate_line_id();
        self.pending_sides.push((a, b));
        self.commands.push(ModelCommand::add_line(
            id,
            Line {
                start: a,
                end: b,
                shape: LineShape::Straight,
            },
        ));
    }

    /// Adds the sides and the face for `loop_ids` (3 or 4 points) unless they exist.
    fn ensure_face(&mut self, loop_ids: &[VertexId], kind: FaceKind) {
        let n = loop_ids.len();
        for i in 0..n {
            self.ensure_line(loop_ids[i], loop_ids[(i + 1) % n]);
        }
        let is_pending = self.pending_loops.iter().any(|l| is_same_loop(l, loop_ids));
        if is_pending || self.model.find_face_by_loop(loop_ids).is_some() {
            return;
        }
        let id = self.model.allocate_face_id();
        self.pending_loops.push(loop_ids.to_vec());
        self.commands.push(ModelCommand::add_face(
            id,
            Face {
                vertices: loop_ids.to_vec(),
                kind,
            },
        ));
    }
}

/// Commands to draw a closed face: missing straight lines for each side, then the face.
///
/// Allocates ids from `model` but does not change its elements.
pub fn commands_to_add_closed_face(
    model: &mut BlockMeshModel,
    loop_ids: &[VertexId],
    kind: FaceKind,
) -> Vec<ModelCommand> {
    let mut builder = Builder::new(model);
    builder.ensure_face(loop_ids, kind);
    builder.commands
}

/// Commands to create a block together with every missing side: lines, faces, then the block.
///
/// Existing lines and faces are reused. Allocates ids from `model` but does not change its
/// elements.
pub fn commands_to_add_closed_block(model: &mut BlockMeshModel, block: Block) -> Vec<ModelCommand> {
    let mut builder = Builder::new(model);
    for loop_ids in hex_face_loops(&block.vertices) {
        match loop_ids.len() {
            2 => builder.ensure_line(loop_ids[0], loop_ids[1]),
            3 | 4 => builder.ensure_face(&loop_ids, FaceKind::Plain),
            _ => {}
        }
    }
    let id = builder.model.allocate_block_id();
    builder.commands.push(ModelCommand::add_block(id, block));
    builder.commands
}

/// Commands to delete a point: first its lines, then the point. Faces and blocks that used it
/// stay and become Broken until the user redraws or replaces it.
pub fn commands_to_remove_vertex(model: &BlockMeshModel, vertex: VertexId) -> Vec<ModelCommand> {
    let mut commands: Vec<ModelCommand> = model
        .lines_at(vertex)
        .into_iter()
        .map(|id| ModelCommand::RemoveLine { id })
        .collect();
    commands.push(ModelCommand::RemoveVertex { id: vertex });
    commands
}

/// Commands to make every line, face and block that uses `old` use `new` instead.
///
/// A line that would become degenerate or a duplicate is removed instead. A face whose two
/// corners merge loses the repeat (a quad becomes a collapsed quad of three); a face that
/// would keep fewer than three corners is left as it is, for the caller to remove. `old`
/// itself is not removed; follow up with [`commands_to_remove_vertex`] if wanted.
pub fn commands_to_replace_vertex(
    model: &BlockMeshModel,
    old: VertexId,
    new: VertexId,
) -> Vec<ModelCommand> {
    let swap = |v: VertexId| if v == old { new } else { v };
    let mut commands = Vec::new();
    let mut taken_pairs: Vec<(VertexId, VertexId)> = Vec::new();
    let lines = model.lines_at(old).into_iter();
    for (id, line) in lines.filter_map(|id| Some((id, model.line(id)?))) {
        let (start, end) = (swap(line.start), swap(line.end));
        let is_taken = taken_pairs
            .iter()
            .any(|(a, b)| (*a, *b) == (start, end) || (*a, *b) == (end, start));
        if start == end || is_taken || model.find_line_between(start, end).is_some() {
            commands.push(ModelCommand::RemoveLine { id });
        } else {
            taken_pairs.push((start, end));
            commands.push(ModelCommand::set_line(
                id,
                Line {
                    start,
                    end,
                    shape: line.shape.clone(),
                },
            ));
        }
    }
    let faces = model.faces_at(old).into_iter();
    for (id, face) in faces.filter_map(|id| Some((id, model.face(id)?))) {
        let mut vertices: Vec<VertexId> = face.vertices.iter().map(|v| swap(*v)).collect();
        vertices.dedup();
        if vertices.len() > 1 && vertices.first() == vertices.last() {
            vertices.pop();
        }
        if vertices.len() < 3 {
            // Collapsed to an edge: the caller removes it (it may be in a patch).
            continue;
        }
        commands.push(ModelCommand::set_face(
            id,
            Face {
                vertices,
                kind: face.kind.clone(),
            },
        ));
    }
    let blocks = model.blocks_at(old).into_iter();
    for (id, block) in blocks.filter_map(|id| Some((id, model.block(id)?))) {
        let mut replaced = block.clone();
        replaced.vertices = block.vertices.map(swap);
        commands.push(ModelCommand::set_block(id, replaced));
    }
    commands
}
