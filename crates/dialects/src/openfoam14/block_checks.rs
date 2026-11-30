//! Checks on block shape, points, sweep faces and 2D meshes.
//!
//! All of them work on the straight-edged corner positions, before projection and curved
//! edges, which is what blockMesh's own orientation check looks at too.

use std::collections::{BTreeSet, HashMap};

use glam::DVec3;
use mesh_model::{BlockMeshModel, ElementKey, FaceKind, PatchType, VertexId, is_same_loop};

use super::ExportPlan;
use crate::{Issue, IssueKind, Severity};

/// Position of each hex corner in local coordinates (x1, x2, x3), as 0 or 1.
const HEX_CORNER_LOCAL: [[usize; 3]; 8] = [
    [0, 0, 0],
    [1, 0, 0],
    [1, 1, 0],
    [0, 1, 0],
    [0, 0, 1],
    [1, 0, 1],
    [1, 1, 1],
    [0, 1, 1],
];

/// Relative size below which a corner's edge vectors count as collapsed.
const COLLAPSE_TOLERANCE: f64 = 1e-12;

/// Relative distance below which two points count as coincident.
const COINCIDENCE_TOLERANCE: f64 = 1e-9;

fn issue(
    severity: Severity,
    kind: IssueKind,
    subject: Option<ElementKey>,
    message: String,
) -> Issue {
    Issue {
        severity,
        kind,
        subject,
        message,
    }
}

/// The corner index whose local coordinates are `local`.
fn corner_at(local: [usize; 3]) -> usize {
    HEX_CORNER_LOCAL
        .iter()
        .position(|c| *c == local)
        .expect("every 0/1 triple is a hex corner")
}

/// Orientation of a block at each corner: the triple product of the three edges leaving the
/// corner in the +x1, +x2 and +x3 directions. Positive means right-handed. Corners where an
/// edge collapses give `None`.
fn corner_orientations(corners: &[DVec3; 8]) -> Vec<Option<f64>> {
    let size = corners
        .iter()
        .flat_map(|a| corners.iter().map(move |b| a.distance(*b)))
        .fold(0.0, f64::max);
    let threshold = COLLAPSE_TOLERANCE * size.powi(3).max(f64::MIN_POSITIVE);
    HEX_CORNER_LOCAL
        .iter()
        .enumerate()
        .map(|(index, local)| {
            let edge = |axis: usize| {
                let mut other = *local;
                other[axis] = 1 - other[axis];
                let sign = if local[axis] == 0 { 1.0 } else { -1.0 };
                (corners[corner_at(other)] - corners[index]) * sign
            };
            let volume = edge(0).dot(edge(1).cross(edge(2)));
            (volume.abs() > threshold).then_some(volume)
        })
        .collect()
}

/// Inside-out and twisted blocks.
///
/// A block whose every measurable corner is left-handed is inside out (an error). A block
/// whose corners disagree is twisted: blockMesh flags it unless `checkBlockFaceOrientation`
/// is off, which users do on purpose for very distorted blocks, so it is then only a note.
pub(super) fn check_block_shapes(
    model: &BlockMeshModel,
    plan: &ExportPlan,
    issues: &mut Vec<Issue>,
) {
    let is_orientation_checked = model.settings().does_check_block_face_orientation;
    for written in &plan.blocks {
        let Some(block) = model.block(written.id) else {
            continue;
        };
        let positions: Option<Vec<DVec3>> = block
            .vertices
            .iter()
            .map(|v| model.vertex(*v).map(|p| p.world_position))
            .collect();
        let Some(Ok(corners)) = positions.map(<[DVec3; 8]>::try_from) else {
            continue;
        };
        let measured: Vec<f64> = corner_orientations(&corners)
            .into_iter()
            .flatten()
            .collect();
        let n_negative = measured.iter().filter(|v| **v < 0.0).count();
        let subject = Some(ElementKey::Block(written.id));
        if !measured.is_empty() && n_negative == measured.len() {
            issues.push(issue(
                Severity::Error,
                IssueKind::InsideOutBlock,
                subject,
                format!(
                    "Block {} is inside out: its corners are ordered left-handed. Swap the first four corners with the last four, or reverse both loops.",
                    written.id
                ),
            ));
        } else if n_negative > 0 {
            let severity = if is_orientation_checked {
                Severity::Warning
            } else {
                Severity::Note
            };
            issues.push(issue(
                severity,
                IssueKind::TwistedBlock,
                subject,
                format!(
                    "Block {} is twisted: {n_negative} of its {} corners are left-handed.{}",
                    written.id,
                    measured.len(),
                    if is_orientation_checked {
                        " blockMesh will report it unless checkBlockFaceOrientation is off."
                    } else {
                        ""
                    }
                ),
            ));
        }
    }
}

/// Points used by no block, and points at the same position.
///
/// Coincident points on the two sides of a `mergePatchPairs` pair are deliberate and not
/// reported. Coincident points that both lie on patch faces are usually deliberate too (the
/// two sides of a non-conformal interface, coupled after blockMesh), so they are only a note.
pub(super) fn check_points(model: &BlockMeshModel, plan: &ExportPlan, issues: &mut Vec<Issue>) {
    let used: BTreeSet<VertexId> = plan
        .blocks
        .iter()
        .filter_map(|b| model.block(b.id))
        .flat_map(|b| b.vertices)
        .collect();
    for id in &plan.vertex_order {
        if !used.contains(id) {
            issues.push(issue(
                Severity::Note,
                IssueKind::UnusedPoint,
                Some(ElementKey::Vertex(*id)),
                format!(
                    "Point {} is used by no block; blockMesh ignores it.",
                    plan.label(*id)
                ),
            ));
        }
    }

    let merge_names: BTreeSet<&str> = model
        .settings()
        .merge_patch_pairs
        .iter()
        .flat_map(|(a, b)| [a.as_str(), b.as_str()])
        .collect();
    let on_merge_patch: BTreeSet<VertexId> = model
        .iter_patches()
        .filter(|p| merge_names.contains(p.name.as_str()))
        .flat_map(|p| p.faces.iter().filter_map(|f| model.face(*f)))
        .flat_map(|f| f.vertices.iter().copied())
        .collect();

    let on_patch: BTreeSet<VertexId> = model
        .iter_patches()
        .flat_map(|p| p.faces.iter().filter_map(|f| model.face(*f)))
        .flat_map(|f| f.vertices.iter().copied())
        .collect();

    let positions: Vec<(VertexId, DVec3)> = plan
        .vertex_order
        .iter()
        .filter_map(|id| model.vertex(*id).map(|v| (*id, v.world_position)))
        .collect();
    let extent = positions
        .iter()
        .map(|(_, p)| p.abs().max_element())
        .fold(0.0, f64::max)
        .max(f64::MIN_POSITIVE);
    let cell = COINCIDENCE_TOLERANCE * extent;
    let mut seen: HashMap<[i64; 3], VertexId> = HashMap::new();
    for (id, position) in positions {
        let key = (position / cell).round().as_i64vec3().to_array();
        match seen.get(&key) {
            Some(first) if on_merge_patch.contains(first) && on_merge_patch.contains(&id) => {}
            Some(first) if on_patch.contains(first) && on_patch.contains(&id) => {
                issues.push(issue(
                    Severity::Note,
                    IssueKind::DuplicatePoint,
                    Some(ElementKey::Vertex(id)),
                    format!(
                        "Points {} and {} are at the same position on patch faces; they stay separate, as on a non-conformal interface.",
                        plan.label(*first),
                        plan.label(id)
                    ),
                ));
            }
            Some(first) => issues.push(issue(
                Severity::Warning,
                IssueKind::DuplicatePoint,
                Some(ElementKey::Vertex(id)),
                format!(
                    "Points {} and {} are at the same position; blocks using one are not connected to blocks using the other.",
                    plan.label(*first),
                    plan.label(id)
                ),
            )),
            None => {
                seen.insert(key, id);
            }
        }
    }
}

/// Sweep faces need four points and a rotation fraction from 0 to 1.
pub(super) fn check_sweep_faces(model: &BlockMeshModel, issues: &mut Vec<Issue>) {
    for (id, face) in model.iter_faces() {
        let FaceKind::Sweep(fraction) = face.kind else {
            continue;
        };
        let problem = if !(0.0..=1.0).contains(&fraction) {
            Some(format!(
                "its rotation fraction {fraction} is outside 0 to 1"
            ))
        } else if face.vertices.len() != 4 {
            Some("it is collapsed; sweep needs a face with four points".to_string())
        } else {
            None
        };
        if let Some(problem) = problem {
            issues.push(issue(
                Severity::Error,
                IssueKind::SweepFraction,
                Some(ElementKey::Face(id)),
                format!("Sweep face {id} cannot be meshed: {problem}."),
            ));
        }
    }
}

/// A block lying between two `empty` (or `wedge`) faces must have one cell across them.
pub(super) fn check_two_dimensional(
    model: &BlockMeshModel,
    plan: &ExportPlan,
    issues: &mut Vec<Issue>,
) {
    let flat_loops: Vec<&[VertexId]> = model
        .iter_patches()
        .filter(|p| matches!(p.patch_type, PatchType::Empty | PatchType::Wedge))
        .flat_map(|p| p.faces.iter().filter_map(|f| model.face(*f)))
        .map(|f| f.vertices.as_slice())
        .collect();
    if flat_loops.is_empty() {
        return;
    }
    let is_flat = |loop_ids: &[VertexId]| flat_loops.iter().any(|l| is_same_loop(l, loop_ids));
    for written in &plan.blocks {
        let Some(block) = model.block(written.id) else {
            continue;
        };
        for direction in 0..3 {
            let (low, high) = (
                &written.face_loops[2 * direction],
                &written.face_loops[2 * direction + 1],
            );
            if is_flat(low) && is_flat(high) && block.cells[direction] != 1 {
                issues.push(issue(
                    Severity::Error,
                    IssueKind::TwoDimensionalCells,
                    Some(ElementKey::Block(written.id)),
                    format!(
                        "Block {} lies between two empty or wedge faces but has {} cells across them; a 2D mesh needs exactly 1.",
                        written.id, block.cells[direction]
                    ),
                ));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn unit_cube() -> [DVec3; 8] {
        HEX_CORNER_LOCAL.map(|[x, y, z]| DVec3::new(x as f64, y as f64, z as f64))
    }

    #[test]
    fn a_unit_cube_is_right_handed_at_every_corner() {
        let orientations = corner_orientations(&unit_cube());
        assert!(
            orientations
                .iter()
                .all(|v| v.is_some_and(|v| (v - 1.0).abs() < 1e-12))
        );
    }

    #[test]
    fn swapping_bottom_and_top_turns_it_inside_out() {
        let c = unit_cube();
        let flipped = [c[4], c[5], c[6], c[7], c[0], c[1], c[2], c[3]];
        assert!(
            corner_orientations(&flipped)
                .iter()
                .all(|v| v.is_some_and(|v| v < 0.0))
        );
    }

    #[test]
    fn collapsed_corners_are_not_measured() {
        let mut prism = unit_cube();
        prism[6] = prism[5];
        prism[7] = prism[4];
        let orientations = corner_orientations(&prism);
        assert!(orientations.iter().any(Option::is_none));
        assert!(orientations.iter().flatten().all(|v| *v > 0.0));
    }
}
