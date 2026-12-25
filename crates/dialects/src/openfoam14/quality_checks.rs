//! Checks found missing when the templates went through OpenFOAM 14's blockMesh and
//! checkMesh: a `symmetryPlane` patch that is not one plane (blockMesh stops), and cells
//! longer than they are wide by more than checkMesh accepts. The third finding, two curved
//! edges between the same two points, cannot be in a model (it keeps one line per pair of
//! points); the reader reports it instead.

use glam::DVec3;
use mesh_model::{BlockMeshModel, ElementKey, HEX_EDGE_CORNERS, PatchType, VertexId};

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

/// An error for every `symmetryPlane` patch whose faces do not all lie in one plane:
/// blockMesh stops there; such a patch is split into planar parts, or made `symmetry`.
pub(super) fn check_symmetry_planes(model: &BlockMeshModel, issues: &mut Vec<Issue>) {
    for patch in model.iter_patches() {
        if patch.patch_type != PatchType::SymmetryPlane {
            continue;
        }
        let normals: Vec<DVec3> = patch
            .faces
            .iter()
            .filter_map(|id| model.face(*id))
            .map(|face| {
                let points: Vec<DVec3> = face
                    .vertices
                    .iter()
                    .filter_map(|v| model.vertex(*v).map(|vertex| vertex.world_position))
                    .collect();
                normal_of(&points)
            })
            .filter(|n| *n != DVec3::ZERO)
            .collect();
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
