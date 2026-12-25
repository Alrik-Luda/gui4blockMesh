//! Grading one edge: the grading of an edge lives in every block that uses it,
//! each seeing it from its own corner order. Setting it sets it in all of them (reversed
//! where a block runs the edge the other way), so the shared edge stays consistent, and
//! leaves the block's other edges of that direction as they are: the block becomes graded
//! edge by edge there (`edgeGrading`) unless all four agree again.

use mesh_model::{
    Block, BlockId, BlockMeshModel, Grading, GradingEntry, HEX_EDGE_CORNERS, VertexId,
};

/// One block's use of an edge.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EdgeUse {
    /// The block.
    pub block: BlockId,
    /// The edge's index in the block (0 to 11; its direction is `index / 4`).
    pub index: usize,
    /// True if the block runs the edge from its end to its start.
    pub is_reversed: bool,
}

/// Every block that has the edge from `start` to `end` among its (not collapsed) edges.
pub fn blocks_on_edge(model: &BlockMeshModel, start: VertexId, end: VertexId) -> Vec<EdgeUse> {
    let mut uses = Vec::new();
    let blocks = model.blocks_at(start).into_iter();
    for (id, block) in blocks.filter_map(|id| Some((id, model.block(id)?))) {
        for (index, [a, b]) in HEX_EDGE_CORNERS.iter().enumerate() {
            let (from, to) = (block.vertices[*a], block.vertices[*b]);
            if from == to {
                continue;
            }
            if (from, to) == (start, end) || (from, to) == (end, start) {
                uses.push(EdgeUse {
                    block: id,
                    index,
                    is_reversed: (from, to) == (end, start),
                });
            }
        }
    }
    uses
}

/// The grading of the edge from `start` to `end` as the first block using it has it, seen
/// from `start`, with that block's cell count along it; `None` if no block uses it.
pub fn edge_grading(
    model: &BlockMeshModel,
    start: VertexId,
    end: VertexId,
) -> Option<(GradingEntry, u32)> {
    let first = *blocks_on_edge(model, start, end).first()?;
    let block = model.block(first.block)?;
    let entry = block.grading.edge_entries()[first.index].clone();
    let entry = if first.is_reversed {
        entry.reversed()
    } else {
        entry
    };
    Some((entry, block.cells[first.index / 4]))
}

/// `block` with its edge `index` graded by `entry`, simple grading again when the four
/// edges of every direction agree.
pub fn with_edge_grading(block: &Block, index: usize, entry: GradingEntry) -> Block {
    let mut entries = block.grading.edge_entries();
    entries[index] = entry;
    Block {
        grading: Grading::from_edge_entries(entries),
        ..block.clone()
    }
}

/// The blocks that change when the edge from `start` to `end` is graded by `entry` (seen
/// from `start`): every block using it, the entry reversed where a block runs it the other
/// way. Blocks that already have it are left out.
pub fn edge_changes(
    model: &BlockMeshModel,
    start: VertexId,
    end: VertexId,
    entry: &GradingEntry,
) -> Vec<(BlockId, Block)> {
    let mut changes: Vec<(BlockId, Block)> = Vec::new();
    for edge_use in blocks_on_edge(model, start, end) {
        let current = changes
            .iter()
            .find(|(id, _)| *id == edge_use.block)
            .map(|(_, block)| block.clone())
            .or_else(|| model.block(edge_use.block).cloned());
        let Some(current) = current else {
            continue;
        };
        let oriented = if edge_use.is_reversed {
            entry.reversed()
        } else {
            entry.clone()
        };
        if current.grading.edge_entries()[edge_use.index].is_close_to(&oriented) {
            continue;
        }
        let changed = with_edge_grading(&current, edge_use.index, oriented);
        match changes.iter_mut().find(|(id, _)| *id == edge_use.block) {
            Some((_, block)) => *block = changed,
            None => changes.push((edge_use.block, changed)),
        }
    }
    changes
}

#[cfg(test)]
mod tests {
    use super::*;
    use dialects::Dialect;

    /// Two unit cubes side by side in x, sharing the face at x = 1 (points 1 2 6 5); the
    /// second runs its x2 edge 1 → 2 like the first.
    fn two_blocks() -> BlockMeshModel {
        let text = "vertices ((0 0 0) (1 0 0) (1 1 0) (0 1 0) (0 0 1) (1 0 1) (1 1 1) (0 1 1) \
                    (2 0 0) (2 1 0) (2 0 1) (2 1 1)); blocks (hex (0 1 2 3 4 5 6 7) (4 5 6) \
                    simpleGrading (1 1 1) hex (2 9 8 1 6 11 10 5) (3 5 6) simpleGrading (1 1 1));";
        dialects::openfoam14::OpenFoam14
            .read(text, &foam_dict::NoIncludes)
            .unwrap()
            .model
    }

    fn point(model: &BlockMeshModel, index: usize) -> VertexId {
        model.iter_vertices().nth(index).unwrap().0
    }

    #[test]
    fn a_shared_edge_is_graded_in_both_blocks_reversed_where_it_runs_the_other_way() {
        let model = two_blocks();
        let (p1, p2) = (point(&model, 1), point(&model, 2));
        let uses = blocks_on_edge(&model, p1, p2);
        assert_eq!(uses.len(), 2);
        assert_eq!(uses.iter().filter(|u| u.is_reversed).count(), 1);
        let entry = GradingEntry::Single(4.0);
        let changes = edge_changes(&model, p1, p2, &entry);
        assert_eq!(changes.len(), 2);
        let mut model = model;
        for (id, block) in changes {
            mesh_model::ModelCommand::set_block(id, block)
                .apply(&mut model)
                .unwrap();
        }
        let (seen, cells) = edge_grading(&model, p1, p2).unwrap();
        assert!(seen.is_close_to(&entry));
        assert_eq!(cells, 5);
        let (back, _) = edge_grading(&model, p2, p1).unwrap();
        assert!(back.is_close_to(&GradingEntry::Single(0.25)));
        for edge_use in blocks_on_edge(&model, p1, p2) {
            let block = model.block(edge_use.block).unwrap();
            assert!(
                matches!(block.grading, Grading::Edge(_)),
                "edge by edge now"
            );
            let entries = block.grading.edge_entries();
            let others: Vec<&GradingEntry> = (edge_use.index / 4 * 4..edge_use.index / 4 * 4 + 4)
                .filter(|i| *i != edge_use.index)
                .map(|i| &entries[i])
                .collect();
            assert!(
                others
                    .iter()
                    .all(|e| e.is_close_to(&GradingEntry::Single(1.0)))
            );
        }
        assert!(
            edge_changes(&model, p1, p2, &entry).is_empty(),
            "nothing left to change"
        );
        assert!(blocks_on_edge(&model, point(&model, 0), point(&model, 6)).is_empty());
    }
}
