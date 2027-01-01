//! Whether the cells on the two sides of a cyclic pair lie opposite each other. The points
//! blockMesh puts on the edges of the patches' faces decide it: the ones inside follow from
//! them.

use glam::DVec3;
use mesh_model::{
    BlockMeshModel, HEX_EDGE_CORNERS, LineShape, Patch, Polyline, sample_line_shape_evenly,
};

use super::block_side_of;

/// How far a point may lie from its counterpart, as a share of the shorter cell beside it.
const CELL_SHARE: f64 = 0.05;

/// Pieces per segment of a curve when its length is measured.
const PIECES: usize = 32;

/// A point of the mesh on an edge of a patch.
#[derive(Clone, Copy, Debug)]
pub(super) struct EdgePoint {
    at: DVec3,
    /// The length of the shorter cell beside it on the edge.
    cell: f64,
}

/// The mesh points on the edges of the faces of `patch`. Those inside projected edges are left
/// out: where they come to lie depends on the geometry.
pub(super) fn edge_points(model: &BlockMeshModel, patch: &Patch) -> Vec<EdgePoint> {
    let faces = (patch.faces.iter()).filter_map(|id| model.face(*id));
    let sides = faces.filter_map(|face| block_side_of(model, &face.vertices));
    let mut points = Vec::new();
    for side in sides {
        let Some(block) = model.block(side.block) else {
            continue;
        };
        for (edge, corners) in HEX_EDGE_CORNERS.into_iter().enumerate() {
            let [a, b] = corners.map(|c| block.vertices[c]);
            if a == b || !corners.iter().all(|c| side.corners.contains(c)) {
                continue;
            }
            let (Some(start), Some(end)) = (model.vertex(a), model.vertex(b)) else {
                continue;
            };
            let (start, end) = (start.world_position, end.world_position);
            let line = model.find_line_between(a, b).and_then(|id| model.line(id));
            let curve = match line.map(|line| (&line.shape, line.start == a)) {
                Some((LineShape::Project(_) | LineShape::ProjectCurve(_), _)) => continue,
                Some((shape, true)) => sample_line_shape_evenly(start, end, shape, PIECES),
                Some((shape, false)) => {
                    let mut points = sample_line_shape_evenly(end, start, shape, PIECES);
                    points.reverse();
                    points
                }
                None => vec![start, end],
            };
            let curve = Polyline::new(curve);
            let entry = block.grading.entry_for_edge(edge);
            let sizes = entry.cell_sizes(1.0, block.cells[edge / 4]);
            let mut share = 0.0;
            for (i, size) in sizes.iter().enumerate() {
                let before = if i == 0 { *size } else { sizes[i - 1] };
                points.push(EdgePoint {
                    at: curve.at(share),
                    cell: size.min(before) * curve.length(),
                });
                share += size;
            }
        }
    }
    points
}

/// How many points of `own` have none of `other` where they are; `carry` puts a point of
/// `other` on the side of `own`.
pub(super) fn count_unmatched(
    own: &[EdgePoint],
    other: &[EdgePoint],
    carry: &dyn Fn(DVec3) -> DVec3,
) -> usize {
    let mut carried: Vec<DVec3> = other.iter().map(|point| carry(point.at)).collect();
    carried.sort_by(|a, b| a.x.total_cmp(&b.x));
    let is_matched = |point: &&EdgePoint| {
        let reach = point.cell * CELL_SHARE;
        let first = carried.partition_point(|p| p.x < point.at.x - reach);
        (carried[first..].iter())
            .take_while(|p| p.x <= point.at.x + reach)
            .any(|p| p.distance(point.at) <= reach)
    };
    own.iter().filter(|point| !is_matched(point)).count()
}
