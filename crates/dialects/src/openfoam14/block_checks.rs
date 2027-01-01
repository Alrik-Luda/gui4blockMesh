//! Checks on block shape, points, sweep faces and 2D meshes.
//!
//! All of them work on the straight-edged corner positions, before projection and curved
//! edges, which is what blockMesh's own orientation check looks at too.

use std::collections::{BTreeMap, BTreeSet, HashMap};

use glam::DVec3;
use mesh_model::{
    BlockId, BlockMeshModel, ElementKey, FaceKind, HEX_FACE_CORNERS, PatchType, VertexId,
    is_same_loop,
};

use super::ExportPlan;
use crate::{Issue, IssueKind, Severity};
use text_src::{Message, ReportId, report};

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

/// OpenFOAM's `small`: a face with less area counts as none.
const OPENFOAM_SMALL: f64 = 1e-15;

/// Relative size below which a corner's edge vectors count as collapsed.
const COLLAPSE_TOLERANCE: f64 = 1e-12;

fn issue(
    severity: Severity,
    kind: IssueKind,
    subject: Option<ElementKey>,
    message: Message<ReportId>,
) -> Issue {
    Issue {
        severity,
        kind,
        subject,
        message,
    }
}

/// Faces that belong to three blocks or more: blockMesh joins two of them and stops at the rest.
pub(super) fn check_shared_faces(plan: &ExportPlan, issues: &mut Vec<Issue>) {
    let mut blocks_of: BTreeMap<Vec<VertexId>, Vec<BlockId>> = BTreeMap::new();
    for block in &plan.blocks {
        for face in block.face_loops.iter().filter(|face| face.len() >= 3) {
            let mut key = face.clone();
            key.sort();
            blocks_of.entry(key).or_default().push(block.id);
        }
    }
    for (corners, blocks) in blocks_of.iter().filter(|(_, blocks)| blocks.len() > 2) {
        let list = |ids: Vec<String>| ids.join(", ");
        issues.push(issue(
            Severity::Error,
            IssueKind::FaceOfManyBlocks,
            Some(ElementKey::Block(blocks[2])),
            Message::new(report::check::FACE_OF_MANY_BLOCKS)
                .with(
                    "points",
                    list(corners.iter().map(|p| p.to_string()).collect()),
                )
                .with(
                    "blocks",
                    list(blocks.iter().map(|b| b.to_string()).collect()),
                ),
        ));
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

/// The area vector of a face with straight sides and its centre, as OpenFOAM works them out
/// (`face::areaAndCentre`): of the triangles between its sides and the mean of its corners.
fn area_and_centre(corners: [DVec3; 4]) -> (DVec3, DVec3) {
    let mean = corners.iter().sum::<DVec3>() / 4.0;
    let triangles: [(DVec3, DVec3); 4] = std::array::from_fn(|i| {
        let (p, next) = (corners[i], corners[(i + 1) % 4]);
        ((next - p).cross(mean - p), p + next + mean)
    });
    let area: DVec3 = triangles.iter().map(|(a, _)| *a).sum();
    let normal = area.normalize_or_zero();
    let weight: f64 = triangles.iter().map(|(a, _)| a.dot(normal)).sum();
    let centre = if weight > f64::MIN_POSITIVE {
        triangles
            .iter()
            .map(|(a, c)| *c * a.dot(normal))
            .sum::<DVec3>()
            / weight
            / 3.0
    } else {
        mean
    };
    (area / 2.0, centre)
}

/// How many faces of the block blockMesh takes to point inwards: those that lie in front of
/// none of the others (`blockDescriptor::check`, which stops it). Faces without an area do
/// not count.
fn count_inward_faces(corners: &[DVec3; 8]) -> usize {
    let faces = HEX_FACE_CORNERS.map(|face| area_and_centre(face.map(|corner| corners[corner])));
    let is_inward = |i: usize| {
        let (area, centre) = faces[i];
        area.length() > OPENFOAM_SMALL
            && (faces.iter().enumerate())
                .all(|(j, (_, other))| i == j || (centre - *other).dot(area) <= 0.0)
    };
    (0..faces.len()).filter(|i| is_inward(*i)).count()
}

/// Inside-out and twisted blocks.
///
/// A block whose every measurable corner is left-handed, or whose every face points inwards,
/// is inside out (an error). blockMesh stops at a single face that points inwards too, unless
/// `checkBlockFaceOrientation` is off, which users do on purpose for very distorted blocks.
/// A block whose corners disagree is twisted: a warning, as its cells may turn over.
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
        let n_inward = if is_orientation_checked {
            count_inward_faces(&corners)
        } else {
            0
        };
        let is_inside_out = !measured.is_empty() && n_negative == measured.len();
        if is_inside_out || n_inward == HEX_FACE_CORNERS.len() {
            issues.push(issue(
                Severity::Error,
                IssueKind::InsideOutBlock,
                subject,
                Message::new(report::check::INSIDE_OUT_BLOCK).with("block", written.id),
            ));
        } else if n_inward > 0 {
            issues.push(issue(
                Severity::Error,
                IssueKind::TwistedBlock,
                subject,
                Message::new(report::check::TWISTED_BLOCK_REPORTED)
                    .with("block", written.id)
                    .with("n", n_inward),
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
                Message::new(report::check::TWISTED_BLOCK)
                    .with("block", written.id)
                    .with("n_negative", n_negative)
                    .with("n_measured", measured.len()),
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
                Message::new(report::check::UNUSED_POINT).with("point", plan.label(*id)),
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
    // The same place as everywhere else in the program.
    let cell = mesh_model::same_position_tolerance(model).max(f64::MIN_POSITIVE);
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
                    Message::new(report::check::DUPLICATE_POINT_ON_PATCH)
                        .with("first_point", plan.label(*first))
                        .with("second_point", plan.label(id)),
                ));
            }
            Some(first) => issues.push(issue(
                Severity::Warning,
                IssueKind::DuplicatePoint,
                Some(ElementKey::Vertex(id)),
                Message::new(report::check::DUPLICATE_POINT)
                    .with("first_point", plan.label(*first))
                    .with("second_point", plan.label(id)),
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
            Some(Message::new(report::check::SWEEP_FRACTION_OUTSIDE).with("fraction", fraction))
        } else if face.vertices.len() != 4 {
            Some(Message::new(report::check::SWEEP_FACE_COLLAPSED))
        } else {
            None
        };
        if let Some(message) = problem {
            issues.push(issue(
                Severity::Error,
                IssueKind::SweepFraction,
                Some(ElementKey::Face(id)),
                message.with("face", id),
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
                    Message::new(report::check::TWO_DIMENSIONAL_CELLS)
                        .with("block", written.id)
                        .with("n_cells", block.cells[direction]),
                ));
            }
        }
    }
}

/// The largest number OpenFOAM's 32-bit labels can hold.
const LARGEST_LABEL: u64 = i32::MAX as u64;

/// An error if the blocks have more points than OpenFOAM can number. Points that blocks share
/// are counted for each: what blockMesh numbers before it merges them.
pub(super) fn check_cell_total(model: &BlockMeshModel, plan: &ExportPlan, issues: &mut Vec<Issue>) {
    let blocks = || (plan.blocks.iter()).filter_map(|w| Some((w.id, model.block(w.id)?)));
    let n_points = |cells: [u32; 3]| {
        (cells.iter()).fold(1_u64, |n, cells| n.saturating_mul(u64::from(*cells) + 1))
    };
    let total = blocks().fold(0_u64, |n, (_, b)| n.saturating_add(n_points(b.cells)));
    if total <= LARGEST_LABEL {
        return;
    }
    let largest = blocks().max_by_key(|(_, block)| n_points(block.cells));
    let n_cells = blocks().fold(0_u64, |n, (_, block)| n.saturating_add(block.n_cells()));
    issues.push(issue(
        Severity::Error,
        IssueKind::TooManyCells,
        largest.map(|(id, _)| ElementKey::Block(id)),
        Message::new(report::check::TOO_MANY_CELLS).with("n_cells", n_cells),
    ));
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
    fn a_face_pushed_through_the_block_points_inwards() {
        assert_eq!(count_inward_faces(&unit_cube()), 0);
        let c = unit_cube();
        let flipped = [c[4], c[5], c[6], c[7], c[0], c[1], c[2], c[3]];
        assert_eq!(count_inward_faces(&flipped), 6);
        // One corner far through the block: blockMesh of OpenFOAM 14 stops at it.
        let mut pushed = unit_cube();
        for corner in [0, 1, 4, 5] {
            pushed[corner].y = 2.0;
        }
        assert!(count_inward_faces(&pushed) > 0);
        // A prism has a face without an area, which does not count.
        let mut prism = unit_cube();
        prism[6] = prism[5];
        prism[7] = prism[4];
        assert_eq!(count_inward_faces(&prism), 0);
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
