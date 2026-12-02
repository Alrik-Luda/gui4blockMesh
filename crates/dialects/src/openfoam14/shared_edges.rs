//! Check that blocks sharing an edge agree on its cell count and grading.
//!
//! Blocks share points, not faces, and each block's corner order sets its local directions.
//! Where two blocks meet, the points blockMesh places along the common edges must coincide,
//! so every block that uses an edge must give it the same number of cells and the same
//! grading, seen in the same direction. A block with `(5 7 10)` cells exposes a 5 × 7 face at
//! its z+ side; a neighbour there must also have 5 and 7 cells along those edges, while its
//! own count across the face is free. Matching every shared edge is enough: the points inside
//! a shared face are interpolated from its edges.

use std::collections::BTreeMap;

use mesh_model::{BlockId, BlockMeshModel, ElementKey, GradingSegment, HEX_EDGE_CORNERS, VertexId};

use super::ExportPlan;
use crate::{Issue, IssueKind, Severity};
use text_src::{Message, report};

/// Relative tolerance for comparing expansion ratios and fractions.
const GRADING_TOLERANCE: f64 = 1e-9;

/// How one block sees one of its edges, oriented from the lower to the higher point id.
#[derive(Clone, Debug)]
struct EdgeUse {
    block: BlockId,
    n_cells: u32,
    grading: Vec<GradingSegment>,
}

/// The same grading seen from the other end: segments in reverse order, ratios inverted.
fn reversed(segments: &[GradingSegment]) -> Vec<GradingSegment> {
    segments
        .iter()
        .rev()
        .map(|s| GradingSegment {
            fraction: s.fraction,
            cells: s.cells,
            expansion: 1.0 / s.expansion,
        })
        .collect()
}

/// True if two numbers agree within the relative tolerance.
fn is_close(a: f64, b: f64) -> bool {
    (a - b).abs() <= GRADING_TOLERANCE * a.abs().max(b.abs()).max(1.0)
}

/// True if two normalised gradings describe the same point distribution.
fn is_same_grading(a: &[GradingSegment], b: &[GradingSegment]) -> bool {
    a.len() == b.len()
        && a.iter().zip(b).all(|(x, y)| {
            is_close(x.fraction, y.fraction)
                && is_close(x.cells, y.cells)
                && is_close(x.expansion, y.expansion)
        })
}

/// Collects how every written block uses every non-collapsed edge.
fn collect_edge_uses(
    model: &BlockMeshModel,
    plan: &ExportPlan,
) -> BTreeMap<(VertexId, VertexId), Vec<EdgeUse>> {
    let mut uses: BTreeMap<(VertexId, VertexId), Vec<EdgeUse>> = BTreeMap::new();
    for written in &plan.blocks {
        let Some(block) = model.block(written.id) else {
            continue;
        };
        for (edge_index, [a, b]) in HEX_EDGE_CORNERS.iter().enumerate() {
            let (start, end) = (block.vertices[*a], block.vertices[*b]);
            if start == end {
                continue;
            }
            let segments = block
                .grading
                .entry_for_edge(edge_index)
                .normalised_segments();
            let (key, grading) = if start < end {
                ((start, end), segments)
            } else {
                ((end, start), reversed(&segments))
            };
            uses.entry(key).or_default().push(EdgeUse {
                block: written.id,
                n_cells: block.cells[edge_index / 4],
                grading,
            });
        }
    }
    uses
}

/// Reports every shared edge whose blocks disagree; one issue per edge and pair of blocks.
pub(super) fn check_shared_edges(
    model: &BlockMeshModel,
    plan: &ExportPlan,
    issues: &mut Vec<Issue>,
) {
    for ((low, high), edge_uses) in collect_edge_uses(model, plan) {
        let Some((first, others)) = edge_uses.split_first() else {
            continue;
        };
        for other in others.iter().filter(|u| u.block != first.block) {
            let message = if first.n_cells != other.n_cells {
                Message::new(report::check::SHARED_EDGE_CELLS)
                    .with("first_cells", first.n_cells)
                    .with("other_cells", other.n_cells)
            } else if !is_same_grading(&first.grading, &other.grading) {
                Message::new(report::check::SHARED_EDGE_GRADING)
            } else {
                continue;
            };
            issues.push(Issue {
                severity: Severity::Error,
                kind: IssueKind::SharedEdgeMismatch,
                subject: Some(ElementKey::Block(other.block)),
                message: message
                    .with("first_block", first.block)
                    .with("other_block", other.block)
                    .with("low_point", plan.label(low))
                    .with("high_point", plan.label(high)),
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mesh_model::GradingEntry;

    fn single(ratio: f64) -> Vec<GradingSegment> {
        GradingEntry::Single(ratio).normalised_segments()
    }

    #[test]
    fn a_ratio_seen_from_the_other_end_is_inverted() {
        assert!(is_same_grading(&reversed(&single(4.0)), &single(0.25)));
        assert!(!is_same_grading(&single(4.0), &single(0.25)));
    }

    #[test]
    fn multi_grading_is_normalised_and_reversed_segment_by_segment() {
        let entry = GradingEntry::Multi(vec![
            GradingSegment {
                fraction: 2.0,
                cells: 3.0,
                expansion: 4.0,
            },
            GradingSegment {
                fraction: 8.0,
                cells: 7.0,
                expansion: 1.0,
            },
        ]);
        let forward = entry.normalised_segments();
        assert!(is_close(forward[0].fraction, 0.2) && is_close(forward[1].cells, 0.7));
        let back = reversed(&forward);
        assert!(is_close(back[0].fraction, 0.8) && is_close(back[1].expansion, 0.25));
        assert!(is_same_grading(&reversed(&back), &forward));
    }
}
