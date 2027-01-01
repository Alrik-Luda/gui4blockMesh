//! Checks found missing when templates and random meshes went through OpenFOAM 14's blockMesh
//! and checkMesh: `symmetryPlane` and `wedge` patches that do not lie as they have to
//! (blockMesh stops), pairs of `mergePatchPairs` that do not touch, and cells longer than they
//! are wide by more than checkMesh accepts. Another finding, two curved edges between the same
//! two points, cannot be in a model (it keeps one line per pair of
//! points); the reader reports it instead.

use glam::DVec3;
use mesh_model::{BlockMeshModel, ElementKey, HEX_EDGE_CORNERS, Patch, PatchType, VertexId};

use super::ExportPlan;
use crate::{Issue, IssueKind, Severity};
use text_src::{Message, report};

/// How far a face's unit normal may lie from the patch's mean normal before the patch is
/// not one plane; blockMesh refuses far smaller differences than the ones meant here.
const PLANE_TOLERANCE: f64 = 1e-3;

/// The aspect ratio above which checkMesh fails a mesh.
pub const ASPECT_RATIO_LIMIT: f64 = 1000.0;

/// The unit normal of the polygon through `points` (Newell's method), or zero if it has no
/// area.
fn normal_of(points: &[DVec3]) -> DVec3 {
    let mut sum = DVec3::ZERO;
    for (i, p) in points.iter().enumerate() {
        let q = points[(i + 1) % points.len()];
        sum += p.cross(q);
    }
    sum.normalize_or_zero()
}

/// The unit normals of the faces of a patch, pointing out of the blocks as far as their loops
/// do; faces without an area are left out.
fn normals_of(model: &BlockMeshModel, patch: &Patch) -> Vec<DVec3> {
    (patch.faces.iter())
        .filter_map(|id| model.face(*id))
        .map(|face| normal_of(&points_of(model, &face.vertices)))
        .filter(|n| *n != DVec3::ZERO)
        .collect()
}

/// Where these points are.
fn points_of(model: &BlockMeshModel, ids: &[VertexId]) -> Vec<DVec3> {
    (ids.iter())
        .filter_map(|id| model.vertex(*id).map(|vertex| vertex.world_position))
        .collect()
}

/// `wedge` patches as OpenFOAM 14's `wedgePolyPatch` wants them: each one plane, which makes a
/// small angle with a coordinate plane. blockMesh stops at one that lies in a coordinate plane
/// or is not close to any; one that is not a plane gets a warning there.
pub(super) fn check_wedges(model: &BlockMeshModel, issues: &mut Vec<Issue>) {
    let wedges = (model.iter_patches()).filter(|p| p.patch_type == PatchType::Wedge);
    for patch in wedges {
        // The faces of a patch need not be listed the same way round.
        let mut normals = normals_of(model, patch);
        let Some(first) = normals.first().copied() else {
            continue;
        };
        for normal in &mut normals {
            *normal *= normal.dot(first).signum();
        }
        let mean = normals.iter().copied().sum::<DVec3>() / normals.len() as f64;
        let is_flat = normals.iter().all(|n| n.distance(mean) <= PLANE_TOLERANCE);
        // The coordinate planes it is within 60° of, as OpenFOAM counts them.
        let n_near = (mean.to_array().iter()).filter(|x| x.abs() > 0.5).count();
        let is_aligned = mean.normalize_or_zero().abs().max_element() > 1.0 - 1e-14;
        let (severity, message) = if n_near != 1 {
            (Severity::Error, report::check::WEDGE_OBLIQUE)
        } else if is_aligned {
            (Severity::Error, report::check::WEDGE_IN_COORDINATE_PLANE)
        } else if !is_flat {
            (Severity::Warning, report::check::WEDGE_NOT_FLAT)
        } else {
            continue;
        };
        issues.push(Issue {
            severity,
            kind: IssueKind::WedgePatch,
            subject: Some(ElementKey::Patch(patch.name.clone())),
            message: Message::new(message).with("patch", &patch.name),
        });
    }
}

/// How far apart the patches of a pair may lie, as a share of their size, to be merged;
/// OpenFOAM 14 still merges across a tenth of it, and no longer across a half.
const MERGE_REACH: f64 = 0.25;

/// A warning for every pair of `mergePatchPairs` whose patches do not lie on each other:
/// blockMesh merges nothing then, or stops with a floating point error.
pub(super) fn check_merge_pairs(model: &BlockMeshModel, issues: &mut Vec<Issue>) {
    let bounds_of = |name: &String| -> Option<(DVec3, DVec3)> {
        let faces = model.patch(name)?.faces.iter();
        let points = faces.filter_map(|id| model.face(*id));
        (points.flat_map(|face| points_of(model, &face.vertices)))
            .map(|p| (p, p))
            .reduce(|(low, high), (p, q)| (low.min(p), high.max(q)))
    };
    for (first, second) in &model.settings().merge_patch_pairs {
        let (Some((a, b)), Some((c, d))) = (bounds_of(first), bounds_of(second)) else {
            continue;
        };
        // How far the two boxes overlap along each axis; less than nothing is a gap.
        let mut overlaps = (b.min(d) - a.max(c)).to_array();
        overlaps.sort_by(f64::total_cmp);
        let size = (b - a).length().min((d - c).length());
        let do_meet = overlaps[0] > -MERGE_REACH * size && overlaps[1] > size * 1e-6;
        if !do_meet {
            issues.push(Issue {
                severity: Severity::Warning,
                kind: IssueKind::MergePairApart,
                subject: Some(ElementKey::Patch(first.clone())),
                message: Message::new(report::check::MERGE_PAIR_APART)
                    .with("first_patch", first)
                    .with("second_patch", second),
            });
        }
    }
}

/// An error for every `symmetryPlane` patch whose faces do not all lie in one plane:
/// blockMesh stops there; such a patch is split into planar parts, or made `symmetry`.
pub(super) fn check_symmetry_planes(model: &BlockMeshModel, issues: &mut Vec<Issue>) {
    for patch in model.iter_patches() {
        if patch.patch_type != PatchType::SymmetryPlane {
            continue;
        }
        let normals = normals_of(model, patch);
        let mean = normals.iter().copied().sum::<DVec3>().normalize_or_zero();
        let worst = normals
            .iter()
            .map(|n| n.distance(mean))
            .fold(0.0_f64, f64::max);
        if normals.len() > 1 && worst > PLANE_TOLERANCE {
            issues.push(Issue {
                severity: Severity::Error,
                kind: IssueKind::SymmetryPlaneNotPlanar,
                subject: Some(ElementKey::Patch(patch.name.clone())),
                message: Message::new(report::check::SYMMETRY_PLANE_NOT_PLANAR)
                    .with("patch", &patch.name),
            });
        }
    }
}

/// A warning for every block whose cells are longer than they are wide by more than
/// [`ASPECT_RATIO_LIMIT`] at one of its corners, where checkMesh fails the mesh. A direction
/// with a single cell is left out: in a 2D or 1D mesh it is the one-cell thickness, which
/// checkMesh does not count either.
pub(super) fn check_aspect_ratio(
    model: &BlockMeshModel,
    plan: &ExportPlan,
    issues: &mut Vec<Issue>,
) {
    for written in &plan.blocks {
        let Some(block) = model.block(written.id) else {
            continue;
        };
        let position = |id: VertexId| model.vertex(id).map(|v| v.world_position);
        let entries = block.grading.edge_entries();
        // The size of the cell at each corner along each direction.
        let mut at_corner = [[None::<f64>; 3]; 8];
        for (direction, &n_cells) in block.cells.iter().enumerate() {
            if n_cells < 2 {
                continue;
            }
            for edge in direction * 4..direction * 4 + 4 {
                let [a, b] = HEX_EDGE_CORNERS[edge];
                let (Some(p), Some(q)) = (position(block.vertices[a]), position(block.vertices[b]))
                else {
                    continue;
                };
                let length = p.distance(q);
                if length <= 0.0 {
                    continue;
                }
                let sizes = entries[edge].cell_sizes(length, n_cells);
                at_corner[a][direction] = sizes.first().copied();
                at_corner[b][direction] = sizes.last().copied();
            }
        }
        let worst = at_corner
            .iter()
            .filter_map(|sizes| {
                let known: Vec<f64> = sizes
                    .iter()
                    .flatten()
                    .copied()
                    .filter(|s| *s > 0.0)
                    .collect();
                let (low, high) = known
                    .iter()
                    .fold((f64::INFINITY, 0.0_f64), |(l, h), s| (l.min(*s), h.max(*s)));
                (known.len() >= 2).then(|| high / low)
            })
            .fold(0.0_f64, f64::max);
        if worst > ASPECT_RATIO_LIMIT {
            issues.push(Issue {
                severity: Severity::Warning,
                kind: IssueKind::HighAspectRatio,
                subject: Some(ElementKey::Block(written.id)),
                message: Message::new(report::check::HIGH_ASPECT_RATIO)
                    .with("block", written.id)
                    .with("ratio", text_src::numbers::decimals(worst, 0))
                    .with("limit", ASPECT_RATIO_LIMIT),
            });
        }
    }
}
