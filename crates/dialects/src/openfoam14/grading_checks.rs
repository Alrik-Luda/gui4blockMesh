//! Checks on grading: ratios blockMesh cannot use, cells that grow too fast inside a block,
//! and cells that jump in size from one block to the next.
//!
//! Sizes come from the straight-edged corner positions, like the shape checks: curved edges
//! change them a little, not the verdict. The cells of a multi-grading are divided among its
//! segments as blockMesh does (`GradingEntry::section_cells`).

use std::collections::BTreeMap;

use mesh_model::{BlockId, BlockMeshModel, ElementKey, GradingEntry, HEX_EDGE_CORNERS, VertexId};

use super::ExportPlan;
use super::format::number;
use crate::{Issue, IssueKind, Severity};

/// Neighbouring cells inside a block that differ in size by more than this get a note.
pub const STEEP_GRADING_FACTOR: f64 = 1.5;

/// Cells on the two sides of a face shared by two blocks that differ in size by more than
/// this get a warning.
pub const CELL_SIZE_JUMP_FACTOR: f64 = 2.0;

/// The largest growth from one cell to the next of `sizes`, as a factor of at least 1,
/// shrinking counted like growing.
pub fn steepest_step(sizes: &[f64]) -> f64 {
    sizes
        .windows(2)
        .filter(|pair| pair[0] > 0.0 && pair[1] > 0.0)
        .map(|pair| (pair[1] / pair[0]).max(pair[0] / pair[1]))
        .fold(1.0, f64::max)
}

/// An error for every block with an expansion ratio, length share or cell share that is not
/// a positive number, or a segment that gets no cells: blockMesh cannot place its points.
pub(super) fn check_grading_values(
    model: &BlockMeshModel,
    plan: &ExportPlan,
    issues: &mut Vec<Issue>,
) {
    for written in &plan.blocks {
        let Some(block) = model.block(written.id) else {
            continue;
        };
        let is_usable = |value: f64| value.is_finite() && value > 0.0;
        let entries = block.grading.edge_entries();
        let bad = entries.iter().find_map(|entry| match entry {
            GradingEntry::Single(ratio) => (!is_usable(*ratio)).then(|| {
                format!(
                    "the grading {}; expansion ratios must be positive numbers",
                    number(*ratio)
                )
            }),
            GradingEntry::Multi(segments) => segments
                .iter()
                .find(|s| !(is_usable(s.fraction) && is_usable(s.cells) && is_usable(s.expansion)))
                .map(|s| {
                    format!(
                        "the grading segment ({} {} {}); its shares and expansion ratio must be positive numbers",
                        number(s.fraction),
                        number(s.cells),
                        number(s.expansion)
                    )
                }),
        });
        let empty = || {
            entries.iter().enumerate().find_map(|(edge, entry)| {
                let direction = edge / 4;
                let counts = entry.section_cells(block.cells[direction]);
                (counts.len() > 1 && counts.contains(&0)).then(|| {
                    format!(
                        "a grading segment along x{} that gets none of its {} cells; more cells or a larger cell share give it at least one",
                        direction + 1,
                        block.cells[direction]
                    )
                })
            })
        };
        if let Some(what) = bad.or_else(empty) {
            issues.push(Issue {
                severity: Severity::Error,
                kind: IssueKind::InvalidGrading,
                subject: Some(ElementKey::Block(written.id)),
                message: format!("Block {} has {what}.", written.id),
            });
        }
    }
}

/// A note for every block direction whose neighbouring cells differ in size by more than
/// [`STEEP_GRADING_FACTOR`], which spoils the accuracy of most solvers.
pub(super) fn check_steep_grading(
    model: &BlockMeshModel,
    plan: &ExportPlan,
    issues: &mut Vec<Issue>,
) {
    for written in &plan.blocks {
        let Some(block) = model.block(written.id) else {
            continue;
        };
        let entries = block.grading.edge_entries();
        for direction in 0..3 {
            let steepest = entries[direction * 4..direction * 4 + 4]
                .iter()
                .map(|entry| steepest_step(&entry.cell_sizes(1.0, block.cells[direction])))
                .fold(1.0, f64::max);
            if steepest > STEEP_GRADING_FACTOR * (1.0 + 1e-9) {
                issues.push(Issue {
                    severity: Severity::Note,
                    kind: IssueKind::SteepGrading,
                    subject: Some(ElementKey::Block(written.id)),
                    message: format!(
                        "In block {} neighbouring cells along x{} differ in size by a factor of {:.2}; more cells or a smaller ratio keep it under {STEEP_GRADING_FACTOR}.",
                        written.id,
                        direction + 1,
                        steepest
                    ),
                });
            }
        }
    }
}

/// How one block meets one of its faces: the size of its cells there at each corner.
struct FaceSide {
    block: BlockId,
    sizes: BTreeMap<VertexId, f64>,
}

/// A warning for every face shared by two blocks whose cells on either side differ in size
/// by more than [`CELL_SIZE_JUMP_FACTOR`] at a corner of the face.
pub(super) fn check_cell_size_jumps(
    model: &BlockMeshModel,
    plan: &ExportPlan,
    issues: &mut Vec<Issue>,
) {
    let mut sides: BTreeMap<Vec<VertexId>, Vec<FaceSide>> = BTreeMap::new();
    for written in &plan.blocks {
        let Some(block) = model.block(written.id) else {
            continue;
        };
        let position = |id: VertexId| model.vertex(id).map(|v| v.world_position);
        let entries = block.grading.edge_entries();
        for direction in 0..3 {
            for is_high in [false, true] {
                let mut key = written.face_loops[2 * direction + usize::from(is_high)].clone();
                key.sort();
                key.dedup();
                if key.len() < 3 {
                    continue;
                }
                let mut sizes = BTreeMap::new();
                for edge in direction * 4..direction * 4 + 4 {
                    let [a, b] = HEX_EDGE_CORNERS[edge];
                    let (start, end) = (block.vertices[a], block.vertices[b]);
                    let (Some(p), Some(q)) = (position(start), position(end)) else {
                        continue;
                    };
                    let length = p.distance(q);
                    if length <= 0.0 {
                        continue;
                    }
                    let cells = entries[edge].cell_sizes(length, block.cells[direction]);
                    let size = if is_high { cells.last() } else { cells.first() };
                    if let Some(size) = size {
                        sizes.insert(if is_high { end } else { start }, *size);
                    }
                }
                sides.entry(key).or_default().push(FaceSide {
                    block: written.id,
                    sizes,
                });
            }
        }
    }
    for face_sides in sides.values() {
        let [one, other] = face_sides.as_slice() else {
            continue;
        };
        if one.block == other.block {
            continue;
        }
        let worst = one
            .sizes
            .iter()
            .filter_map(|(corner, size)| {
                let size_there = *other.sizes.get(corner)?;
                (*size > 0.0 && size_there > 0.0).then(|| (size / size_there, *corner))
            })
            .max_by(|a, b| a.0.max(1.0 / a.0).total_cmp(&b.0.max(1.0 / b.0)));
        let Some((ratio, corner)) = worst else {
            continue;
        };
        let factor = ratio.max(1.0 / ratio);
        if factor <= CELL_SIZE_JUMP_FACTOR * (1.0 + 1e-9) {
            continue;
        }
        let (larger, smaller) = if ratio > 1.0 {
            (one.block, other.block)
        } else {
            (other.block, one.block)
        };
        issues.push(Issue {
            severity: Severity::Warning,
            kind: IssueKind::CellSizeJump,
            subject: Some(ElementKey::Block(larger)),
            message: format!(
                "Cells jump in size by a factor of {factor:.2} from block {smaller} to block {larger} at point {}; grading toward the shared face, or more cells in block {larger}, smooths it.",
                plan.label(corner)
            ),
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_steepest_step_counts_shrinking_like_growing() {
        let growing = GradingEntry::Single(16.0).cell_sizes(1.0, 5);
        assert!((steepest_step(&growing) - 2.0).abs() < 1e-12);
        let shrinking = GradingEntry::Single(1.0 / 16.0).cell_sizes(1.0, 5);
        assert!((steepest_step(&shrinking) - 2.0).abs() < 1e-12);
        assert_eq!(steepest_step(&[1.0]), 1.0);
    }
}
