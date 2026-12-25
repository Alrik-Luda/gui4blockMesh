//! The in-memory model: all elements plus derived state and change tracking.
//!
//! The model is the single source of truth. It is changed only through
//! [`ModelCommand`](crate::ModelCommand)s so every edit is undoable and replayable.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use crate::command::FlagUpdate;
use crate::element::{Block, ChangeState, ElementState, Face, Line, Patch, Settings, Vertex};
use crate::ids::{BlockId, ElementKey, FaceId, LineId, VertexId};

/// Corner indices of the six hex faces, in blockMesh `cellModel` order
/// (x-, x+, y-, y+, z-, z+).
pub const HEX_FACE_CORNERS: [[usize; 4]; 6] = [
    [0, 4, 7, 3],
    [1, 2, 6, 5],
    [0, 1, 5, 4],
    [3, 7, 6, 2],
    [0, 3, 2, 1],
    [4, 5, 6, 7],
];

/// Corner indices of the twelve hex edges, in blockMesh's `edgeGrading` order: four along
/// x1, four along x2, four along x3. Edge `e` runs in block direction `e / 4`.
pub const HEX_EDGE_CORNERS: [[usize; 2]; 12] = [
    [0, 1],
    [3, 2],
    [7, 6],
    [4, 5],
    [0, 3],
    [1, 2],
    [5, 6],
    [4, 7],
    [0, 4],
    [1, 5],
    [2, 6],
    [3, 7],
];

/// Returns the six face loops of a hex, with collapsed (repeated) corners removed.
///
/// A loop with 4 entries is a quad, 3 a collapsed quad, 2 a collapsed edge, 1 a point.
pub fn hex_face_loops(corners: &[VertexId; 8]) -> [Vec<VertexId>; 6] {
    HEX_FACE_CORNERS.map(|face| remove_repeats(face.map(|i| corners[i]).to_vec()))
}

/// Removes consecutive duplicates, including first == last, from a cyclic loop.
fn remove_repeats(mut loop_ids: Vec<VertexId>) -> Vec<VertexId> {
    loop_ids.dedup();
    while loop_ids.len() > 1 && loop_ids.first() == loop_ids.last() {
        loop_ids.pop();
    }
    loop_ids
}

/// True if two loops visit the same points in the same cyclic order, in either direction.
pub fn is_same_loop(a: &[VertexId], b: &[VertexId]) -> bool {
    if a.len() != b.len() || a.is_empty() {
        return false;
    }
    let n = a.len();
    let Some(offset) = b.iter().position(|v| *v == a[0]) else {
        return false;
    };
    let forward = (0..n).all(|i| a[i] == b[(offset + i) % n]);
    let backward = (0..n).all(|i| a[i] == b[(offset + n - i) % n]);
    forward || backward
}

/// Which lines, faces and blocks run through each point, so that they are found without
/// looking at all others. It follows from the elements: models compare equal without it, and
/// one that was read back without it is searched the long way.
#[derive(Clone, Debug, Default)]
struct UsersOfPoints {
    lines: BTreeSet<(VertexId, LineId)>,
    faces: BTreeSet<(VertexId, FaceId)>,
    blocks: BTreeSet<(VertexId, BlockId)>,
    /// How many lines, faces and blocks it covers.
    n: [usize; 3],
}

impl PartialEq for UsersOfPoints {
    fn eq(&self, _: &Self) -> bool {
        true
    }
}

/// The ids in `users` at `point`, in order.
fn at_point<Id: Copy + Ord>(
    users: &BTreeSet<(VertexId, Id)>,
    point: VertexId,
    first: Id,
    last: Id,
) -> impl Iterator<Item = Id> {
    users
        .range((point, first)..=(point, last))
        .map(|(_, id)| *id)
}

/// The complete blockMesh model.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct BlockMeshModel {
    pub(crate) vertices: BTreeMap<VertexId, Vertex>,
    pub(crate) lines: BTreeMap<LineId, Line>,
    pub(crate) faces: BTreeMap<FaceId, Face>,
    pub(crate) blocks: BTreeMap<BlockId, Block>,
    pub(crate) patches: BTreeMap<String, Patch>,
    pub(crate) settings: Settings,
    next_raw_id: u64,
    changes: BTreeMap<ElementKey, ChangeState>,
    removed_baseline: BTreeSet<ElementKey>,
    #[serde(skip)]
    users: UsersOfPoints,
}

impl BlockMeshModel {
    /// Puts a line in, in place of the one with that id if there is one; that one.
    pub(crate) fn insert_line(&mut self, id: LineId, line: Line) -> Option<Line> {
        let old = self.remove_line(id);
        for point in [line.start, line.end] {
            self.users.lines.insert((point, id));
        }
        self.users.n[0] += 1;
        self.lines.insert(id, line);
        old
    }

    /// Takes a line out.
    pub(crate) fn remove_line(&mut self, id: LineId) -> Option<Line> {
        let old = self.lines.remove(&id)?;
        let mut is_known = false;
        for point in [old.start, old.end] {
            is_known |= self.users.lines.remove(&(point, id));
        }
        self.users.n[0] -= usize::from(is_known);
        Some(old)
    }

    /// Puts a face in, in place of the one with that id if there is one; that one.
    pub(crate) fn insert_face(&mut self, id: FaceId, face: Face) -> Option<Face> {
        let old = self.remove_face(id);
        for point in &face.vertices {
            self.users.faces.insert((*point, id));
        }
        self.users.n[1] += 1;
        self.faces.insert(id, face);
        old
    }

    /// Takes a face out.
    pub(crate) fn remove_face(&mut self, id: FaceId) -> Option<Face> {
        let old = self.faces.remove(&id)?;
        let mut is_known = false;
        for point in &old.vertices {
            is_known |= self.users.faces.remove(&(*point, id));
        }
        self.users.n[1] -= usize::from(is_known);
        Some(old)
    }

    /// Puts a block in, in place of the one with that id if there is one; that one.
    pub(crate) fn insert_block(&mut self, id: BlockId, block: Block) -> Option<Block> {
        let old = self.remove_block(id);
        for point in &block.vertices {
            self.users.blocks.insert((*point, id));
        }
        self.users.n[2] += 1;
        self.blocks.insert(id, block);
        old
    }

    /// Takes a block out.
    pub(crate) fn remove_block(&mut self, id: BlockId) -> Option<Block> {
        let old = self.blocks.remove(&id)?;
        let mut is_known = false;
        for point in &old.vertices {
            is_known |= self.users.blocks.remove(&(*point, id));
        }
        self.users.n[2] -= usize::from(is_known);
        Some(old)
    }

    /// The lines at `point`, in creation order.
    pub fn lines_at(&self, point: VertexId) -> Vec<LineId> {
        if self.users.n[0] == self.lines.len() {
            return at_point(&self.users.lines, point, LineId(0), LineId(u64::MAX)).collect();
        }
        (self.lines.iter())
            .filter(|(_, l)| l.start == point || l.end == point)
            .map(|(id, _)| *id)
            .collect()
    }

    /// The faces through `point`, in creation order.
    pub fn faces_at(&self, point: VertexId) -> Vec<FaceId> {
        if self.users.n[1] == self.faces.len() {
            return at_point(&self.users.faces, point, FaceId(0), FaceId(u64::MAX)).collect();
        }
        (self.faces.iter())
            .filter(|(_, f)| f.vertices.contains(&point))
            .map(|(id, _)| *id)
            .collect()
    }

    /// The blocks with a corner at `point`, in creation order.
    pub fn blocks_at(&self, point: VertexId) -> Vec<BlockId> {
        if self.users.n[2] == self.blocks.len() {
            return at_point(&self.users.blocks, point, BlockId(0), BlockId(u64::MAX)).collect();
        }
        (self.blocks.iter())
            .filter(|(_, b)| b.vertices.contains(&point))
            .map(|(id, _)| *id)
            .collect()
    }

    /// An empty model.
    pub fn new() -> Self {
        Self::default()
    }

    fn allocate_raw_id(&mut self) -> u64 {
        let raw = self.next_raw_id;
        self.next_raw_id += 1;
        raw
    }

    /// Reserves a fresh point id (ids are never reused, even after undo).
    pub fn allocate_vertex_id(&mut self) -> VertexId {
        VertexId(self.allocate_raw_id())
    }

    /// Reserves a fresh line id.
    pub fn allocate_line_id(&mut self) -> LineId {
        LineId(self.allocate_raw_id())
    }

    /// Reserves a fresh face id.
    pub fn allocate_face_id(&mut self) -> FaceId {
        FaceId(self.allocate_raw_id())
    }

    /// Reserves a fresh block id.
    pub fn allocate_block_id(&mut self) -> BlockId {
        BlockId(self.allocate_raw_id())
    }

    /// Makes sure later allocations never collide with `raw` (used when replaying commands).
    pub(crate) fn reserve_raw_id(&mut self, raw: u64) {
        self.next_raw_id = self.next_raw_id.max(raw + 1);
    }

    /// Makes sure no id used in `other` so far is ever given out here (a model made again from
    /// its steps, beside the one it replaces).
    pub fn reserve_ids_of(&mut self, other: &Self) {
        self.next_raw_id = self.next_raw_id.max(other.next_raw_id);
    }

    /// Looks up a point.
    pub fn vertex(&self, id: VertexId) -> Option<&Vertex> {
        self.vertices.get(&id)
    }

    /// Looks up a line.
    pub fn line(&self, id: LineId) -> Option<&Line> {
        self.lines.get(&id)
    }

    /// Looks up a face.
    pub fn face(&self, id: FaceId) -> Option<&Face> {
        self.faces.get(&id)
    }

    /// Looks up a block.
    pub fn block(&self, id: BlockId) -> Option<&Block> {
        self.blocks.get(&id)
    }

    /// Looks up a patch by name.
    pub fn patch(&self, name: &str) -> Option<&Patch> {
        self.patches.get(name)
    }

    /// The global settings.
    pub fn settings(&self) -> &Settings {
        &self.settings
    }

    /// Iterates points in creation order.
    pub fn iter_vertices(&self) -> impl Iterator<Item = (VertexId, &Vertex)> {
        self.vertices.iter().map(|(id, v)| (*id, v))
    }

    /// The anchored points, in creation order.
    pub fn iter_anchored(&self) -> impl Iterator<Item = (VertexId, &Vertex)> {
        self.iter_vertices().filter(|(_, v)| v.is_anchored)
    }

    /// Iterates lines in creation order.
    pub fn iter_lines(&self) -> impl Iterator<Item = (LineId, &Line)> {
        self.lines.iter().map(|(id, l)| (*id, l))
    }

    /// Iterates faces in creation order.
    pub fn iter_faces(&self) -> impl Iterator<Item = (FaceId, &Face)> {
        self.faces.iter().map(|(id, f)| (*id, f))
    }

    /// Iterates blocks in creation order.
    pub fn iter_blocks(&self) -> impl Iterator<Item = (BlockId, &Block)> {
        self.blocks.iter().map(|(id, b)| (*id, b))
    }

    /// Iterates patches by name.
    pub fn iter_patches(&self) -> impl Iterator<Item = &Patch> {
        self.patches.values()
    }

    /// Finds the line joining two points, in either direction.
    pub fn find_line_between(&self, a: VertexId, b: VertexId) -> Option<LineId> {
        self.lines_at(a).into_iter().find(|id| {
            let line = &self.lines[id];
            (line.start == a && line.end == b) || (line.start == b && line.end == a)
        })
    }

    /// Finds the face whose loop equals `loop_ids` (same cyclic order, either direction).
    pub fn find_face_by_loop(&self, loop_ids: &[VertexId]) -> Option<FaceId> {
        (self.faces_at(*loop_ids.first()?).into_iter())
            .find(|id| is_same_loop(&self.faces[id].vertices, loop_ids))
    }

    /// Finds the block with these corners, in any order.
    pub fn find_block_by_corners(&self, corners: &[VertexId]) -> Option<BlockId> {
        let wanted: BTreeSet<VertexId> = corners.iter().copied().collect();
        (self.blocks_at(*corners.first()?).into_iter())
            .find(|id| wanted == self.blocks[id].vertices.iter().copied().collect())
    }

    /// True if a loop closes: all its points exist and every side (including the closing one)
    /// has a line. A 2-point loop needs just its one line.
    fn is_loop_closed(&self, loop_ids: &[VertexId]) -> bool {
        let n = loop_ids.len();
        if n < 2 || loop_ids.iter().any(|v| !self.vertices.contains_key(v)) {
            return false;
        }
        let n_sides = if n == 2 { 1 } else { n };
        (0..n_sides).all(|i| {
            self.find_line_between(loop_ids[i], loop_ids[(i + 1) % n])
                .is_some()
        })
    }

    /// State of a face, or `None` if it does not exist.
    ///
    /// Closed when all points exist and every side has a line; otherwise Broken.
    pub fn face_state(&self, id: FaceId) -> Option<ElementState> {
        let face = self.faces.get(&id)?;
        Some(if self.is_loop_closed(&face.vertices) {
            ElementState::Closed
        } else {
            ElementState::Broken
        })
    }

    /// Whether the six faces of `corners` all exist and are closed (needed to create a block).
    pub(crate) fn is_hex_boundary_closed(&self, corners: &[VertexId; 8]) -> bool {
        hex_face_loops(corners)
            .iter()
            .all(|loop_ids| match loop_ids.len() {
                0 | 1 => false,
                2 => self.is_loop_closed(loop_ids),
                _ => self
                    .find_face_by_loop(loop_ids)
                    .is_some_and(|f| self.face_state(f) == Some(ElementState::Closed)),
            })
    }

    /// State of a block, or `None` if it does not exist.
    ///
    /// Closed when all six boundary faces exist and are closed; otherwise Broken.
    pub fn block_state(&self, id: BlockId) -> Option<ElementState> {
        let block = self.blocks.get(&id)?;
        Some(if self.is_hex_boundary_closed(&block.vertices) {
            ElementState::Closed
        } else {
            ElementState::Broken
        })
    }

    /// The blocks that use the face as one of their six sides.
    pub fn find_blocks_using_face(&self, id: FaceId) -> Vec<BlockId> {
        let Some(face) = self.faces.get(&id) else {
            return Vec::new();
        };
        (self.blocks_at(face.vertices[0]).into_iter())
            .filter(|id| {
                hex_face_loops(&self.blocks[id].vertices)
                    .iter()
                    .any(|l| is_same_loop(l, &face.vertices))
            })
            .collect()
    }

    /// A face shared by two or more blocks is internal; otherwise it is external.
    pub fn is_face_internal(&self, id: FaceId) -> bool {
        self.find_blocks_using_face(id).len() >= 2
    }

    /// Whether an element exists.
    pub fn contains(&self, key: &ElementKey) -> bool {
        match key {
            ElementKey::Vertex(id) => self.vertices.contains_key(id),
            ElementKey::Line(id) => self.lines.contains_key(id),
            ElementKey::Face(id) => self.faces.contains_key(id),
            ElementKey::Block(id) => self.blocks.contains_key(id),
            ElementKey::Patch(name) => self.patches.contains_key(name),
            ElementKey::Settings => true,
        }
    }

    /// Change flag of an element relative to the last export; `None` if it does not exist.
    pub fn change_state(&self, key: &ElementKey) -> Option<ChangeState> {
        self.contains(key).then(|| self.current_flag(key))
    }

    /// Baseline elements deleted since the last export (never drawn, but needed to know
    /// that the exported file differs).
    pub fn iter_removed_baseline(&self) -> impl Iterator<Item = &ElementKey> {
        self.removed_baseline.iter()
    }

    /// True if anything differs from the last export.
    pub fn has_unexported_changes(&self) -> bool {
        !self.changes.is_empty() || !self.removed_baseline.is_empty()
    }

    /// Declares the current model as the exported baseline: clears all change flags.
    ///
    /// Not undoable; clear the undo history alongside it.
    pub fn mark_exported(&mut self) {
        self.changes.clear();
        self.removed_baseline.clear();
    }

    pub(crate) fn current_flag(&self, key: &ElementKey) -> ChangeState {
        self.changes
            .get(key)
            .copied()
            .unwrap_or(ChangeState::Unchanged)
    }

    fn store_flag(&mut self, key: ElementKey, state: ChangeState) {
        if state == ChangeState::Unchanged {
            self.changes.remove(&key);
        } else {
            self.changes.insert(key, state);
        }
    }

    /// Flags an element that was just added.
    pub(crate) fn flag_added(&mut self, key: ElementKey, update: FlagUpdate) {
        self.removed_baseline.remove(&key);
        let state = match update {
            FlagUpdate::Auto => ChangeState::Added,
            FlagUpdate::Exact(state) => state,
        };
        self.store_flag(key, state);
    }

    /// Flags an element that was just modified.
    pub(crate) fn flag_edited(&mut self, key: ElementKey, update: FlagUpdate) {
        let state = match update {
            FlagUpdate::Auto if self.current_flag(&key) == ChangeState::Added => ChangeState::Added,
            FlagUpdate::Auto => ChangeState::Edited,
            FlagUpdate::Exact(state) => state,
        };
        self.store_flag(key, state);
    }

    /// Drops the flag of a removed element and returns what it was, so undo can restore it.
    pub(crate) fn flag_removed(&mut self, key: ElementKey) -> ChangeState {
        let previous = self.changes.remove(&key).unwrap_or(ChangeState::Unchanged);
        if previous != ChangeState::Added {
            self.removed_baseline.insert(key);
        }
        previous
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ids(raw: &[u64]) -> Vec<VertexId> {
        raw.iter().map(|r| VertexId(*r)).collect()
    }

    #[test]
    fn loops_compare_cyclically_and_in_both_directions() {
        assert!(is_same_loop(&ids(&[1, 2, 3, 4]), &ids(&[3, 4, 1, 2])));
        assert!(is_same_loop(&ids(&[1, 2, 3, 4]), &ids(&[4, 3, 2, 1])));
        assert!(!is_same_loop(&ids(&[1, 2, 3, 4]), &ids(&[1, 3, 2, 4])));
        assert!(!is_same_loop(&ids(&[1, 2, 3]), &ids(&[1, 2, 3, 4])));
    }

    #[test]
    fn collapsed_hex_loses_repeated_corners() {
        let corners = [0, 1, 2, 3, 4, 5, 5, 4].map(VertexId);
        let loops = hex_face_loops(&corners);
        let lengths: Vec<usize> = loops.iter().map(Vec::len).collect();
        assert_eq!(
            lengths,
            [3, 3, 4, 4, 4, 2],
            "prism: 2 triangles, 3 quads, 1 ridge line"
        );
    }
}
