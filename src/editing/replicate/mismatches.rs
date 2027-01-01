//! Copies that join blocks with other cell counts.

use super::{
    Replica, ReplicaSource, Replication, commands_to_replicate, commands_to_replicate_keeping_apart,
};
use crate::editing::apply_to_scratch;
use crate::selection::element_key;
use mesh_model::{Block, BlockMeshModel, HEX_EDGE_CORNERS, ModelCommand, VertexId};
use std::collections::{BTreeMap, BTreeSet};
use text_src::{Message, ReportId};

/// A face where a copied block meets a block that was there before with different cell
/// counts: blockMesh needs the same counts on both sides of a shared face.
#[derive(Clone, Debug, PartialEq)]
pub struct CellMismatch {
    /// The copied block.
    pub copy_block: mesh_model::BlockId,
    /// The block that was there before.
    pub existing_block: mesh_model::BlockId,
    /// The face's corners.
    pub face: Vec<VertexId>,
    /// Two edges of the face, one in each of its directions.
    pub edges: [(VertexId, VertexId); 2],
    /// The copy's counts along those two edges.
    pub copy_cells: [u32; 2],
    /// The existing block's counts along them.
    pub existing_cells: [u32; 2],
}

/// How a join of faces with different cell counts is resolved.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum JoinChoice {
    /// The copies take the counts of the blocks they join.
    AdaptCopy,
    /// The blocks that were there take the copies' counts.
    AdaptExisting,
    /// The face is not joined: the copy keeps its own points there, a thin wall.
    ThinWall,
}

/// The direction of `block` along the edge from `a` to `b`, if it has that edge.
pub(super) fn direction_along(block: &Block, a: VertexId, b: VertexId) -> Option<usize> {
    HEX_EDGE_CORNERS
        .iter()
        .position(|&[i, j]| {
            let (p, q) = (block.vertices[i], block.vertices[j]);
            (p == a && q == b) || (p == b && q == a)
        })
        .map(|edge| edge / 4)
}

/// The faces of `model_after` (the model with a replica applied) where one of `copies` (the
/// replica's blocks, by their corners) meets another block with different cell counts.
pub fn cell_mismatches(
    model_after: &BlockMeshModel,
    copies: &[[VertexId; 8]],
) -> Vec<CellMismatch> {
    let copy_keys: BTreeSet<Vec<VertexId>> = copies.iter().map(|c| element_key(c)).collect();
    let (copied, others): (Vec<_>, Vec<_>) = model_after
        .iter_blocks()
        .partition(|(_, b)| copy_keys.contains(&element_key(&b.vertices)));
    let mut faces_of_others: BTreeMap<Vec<VertexId>, Vec<(mesh_model::BlockId, &Block)>> =
        BTreeMap::new();
    for (id, block) in &others {
        for face in mesh_model::hex_face_loops(&block.vertices) {
            if face.len() == 4 {
                faces_of_others
                    .entry(element_key(&face))
                    .or_default()
                    .push((*id, block));
            }
        }
    }
    let mut mismatches = Vec::new();
    for (copy_id, copy) in &copied {
        for face in mesh_model::hex_face_loops(&copy.vertices) {
            if face.len() != 4 {
                continue;
            }
            let Some(joined) = faces_of_others.get(&element_key(&face)) else {
                continue;
            };
            let edges = [(face[0], face[1]), (face[1], face[2])];
            let counts = |block: &Block| {
                edges.map(|(a, b)| direction_along(block, a, b).map_or(0, |d| block.cells[d]))
            };
            for (existing_id, existing) in joined {
                let (copy_cells, existing_cells) = (counts(copy), counts(existing));
                if copy_cells != existing_cells {
                    mismatches.push(CellMismatch {
                        copy_block: *copy_id,
                        existing_block: *existing_id,
                        face: face.clone(),
                        edges,
                        copy_cells,
                        existing_cells,
                    });
                }
            }
        }
    }
    mismatches
}

/// The copies `replication` makes of `source` ([`commands_to_replicate`]), and the faces where
/// they join blocks with other cell counts, resolved by `choice` if one was made.
///
/// # Errors
/// As [`commands_to_replicate`], or cell counts that cannot be resolved so.
pub fn commands_to_replicate_joining(
    model: &BlockMeshModel,
    source: &ReplicaSource,
    replication: &Replication,
    tolerance: f64,
    choice: Option<JoinChoice>,
) -> Result<(Replica, Vec<CellMismatch>), Message<ReportId>> {
    let mut replica = commands_to_replicate(model, source, replication, tolerance)?;
    let mut after = model.clone();
    apply_to_scratch(&mut after, &replica.commands)?;
    let mismatches = cell_mismatches(&after, &replica.blocks);
    match choice {
        Some(JoinChoice::ThinWall) if !mismatches.is_empty() => {
            let apart = points_to_keep_apart(&after, &replica.blocks, &mismatches);
            replica =
                commands_to_replicate_keeping_apart(model, source, replication, tolerance, &apart)?;
        }
        Some(choice) if !mismatches.is_empty() => {
            let fix = commands_to_resolve_mismatches(&after, &replica.blocks, choice)?;
            replica.commands.extend(fix);
        }
        _ => {}
    }
    Ok((replica, mismatches))
}

/// The commands that make the counts agree on every face of `cell_mismatches`, after the
/// replica is applied (`model_after`): with [`JoinChoice::AdaptCopy`] the copies take the
/// existing counts, with [`JoinChoice::AdaptExisting`] the existing blocks take the copies'.
/// A count goes on through every block sharing its direction, so one change can settle
/// several faces. [`JoinChoice::ThinWall`] needs the replica made again instead, see
/// [`points_to_keep_apart`]; here it changes nothing.
///
/// # Errors
/// A count change that cannot be made, in words.
pub fn commands_to_resolve_mismatches(
    model_after: &BlockMeshModel,
    copies: &[[VertexId; 8]],
    choice: JoinChoice,
) -> Result<Vec<ModelCommand>, Message<ReportId>> {
    let mut scratch = model_after.clone();
    let mut commands = Vec::new();
    if choice == JoinChoice::ThinWall {
        return Ok(commands);
    }
    // Each round settles at least one face; a chain that cannot agree stops the rounds.
    for _ in 0..copies.len().max(1) * 6 + 1 {
        let Some(mismatch) = cell_mismatches(&scratch, copies).into_iter().next() else {
            break;
        };
        let (target, values) = match choice {
            JoinChoice::AdaptCopy => (mismatch.copy_block, mismatch.existing_cells),
            _ => (mismatch.existing_block, mismatch.copy_cells),
        };
        let Some(block) = scratch.block(target).cloned() else {
            break;
        };
        let mut cells = block.cells;
        for ((a, b), value) in mismatch.edges.iter().zip(values) {
            if let Some(direction) = direction_along(&block, *a, *b) {
                cells[direction] = value;
            }
        }
        let changes =
            crate::editing::blocks::block_changes(&scratch, target, cells, &[None, None, None])?;
        if changes.is_empty() {
            break;
        }
        let step: Vec<ModelCommand> = changes
            .into_iter()
            .map(|(id, block)| ModelCommand::set_block(id, block))
            .collect();
        apply_to_scratch(&mut scratch, &step)?;
        commands.extend(step);
    }
    Ok(commands)
}

/// For [`JoinChoice::ThinWall`]: the points (of the model before the replica) that the
/// copies must not be merged into, so that the faces of `mismatches` stay apart: their
/// corners, except those also on a face the copies join with agreeing counts.
pub fn points_to_keep_apart(
    model_after: &BlockMeshModel,
    copies: &[[VertexId; 8]],
    mismatches: &[CellMismatch],
) -> BTreeSet<VertexId> {
    let mismatched: BTreeSet<Vec<VertexId>> =
        mismatches.iter().map(|m| element_key(&m.face)).collect();
    let copy_keys: BTreeSet<Vec<VertexId>> = copies.iter().map(|c| element_key(c)).collect();
    let mut faces_of_others: BTreeSet<Vec<VertexId>> = BTreeSet::new();
    for (_, block) in model_after.iter_blocks() {
        if !copy_keys.contains(&element_key(&block.vertices)) {
            for face in mesh_model::hex_face_loops(&block.vertices) {
                faces_of_others.insert(element_key(&face));
            }
        }
    }
    let joined_well: BTreeSet<VertexId> = copies
        .iter()
        .flat_map(mesh_model::hex_face_loops)
        .map(|f| element_key(&f))
        .filter(|key| faces_of_others.contains(key) && !mismatched.contains(key))
        .flatten()
        .collect();
    mismatches
        .iter()
        .flat_map(|m| m.face.iter().copied())
        .filter(|p| !joined_well.contains(p))
        .collect()
}
