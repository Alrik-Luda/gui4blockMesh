//! The cell divisions of the blocks, drawn as a grid on every block face.
//!
//! blockMesh places the points along each block edge from the block's cell count and grading
//! (`lineDivide` in OpenFOAM 14), then fills in the points inside from the twelve edges. This
//! module does the same for the faces only: each edge gets blockMesh's points, and the grid
//! lines across a face join matching points on opposite sides, following the face's surface
//! (the same [`CoonsPatch`] the faces are filled with). The cells inside a block are not
//! drawn; its faces show the counts and the grading in every direction.

use std::collections::HashSet;

use glam::DVec3;
use mesh_model::{
    Block, BlockMeshModel, GradingEntry, HEX_EDGE_CORNERS, HEX_FACE_CORNERS, VertexId,
};

use super::surface::{blocks_by_face, face_key};
use mesh_model::{CoonsPatch, Polyline};

/// Most points along one grid line within one cell, to follow curved faces.
const MAX_STEPS_PER_CELL: usize = 8;
/// Points along a whole grid line at least, when the face has a curved side.
const MIN_STEPS_ON_CURVED_FACE: usize = 16;
/// Fixed-point steps that find where two grid lines of a face cross.
const CROSSING_ITERATIONS: usize = 4;

/// One grid line across a block face.
#[derive(Clone, Debug)]
pub struct DivisionLine {
    /// Points along it, in metres.
    pub points: Vec<DVec3>,
    /// True if it lies on a face shared by two blocks (inside the mesh).
    pub is_internal: bool,
    /// The face it lies on, by its sorted distinct corners. In Surface it is never hidden
    /// by that face itself, whose tessellation may run slightly off the grid on a curved
    /// face, only by faces in front of it.
    pub face: Vec<VertexId>,
}

/// Where blockMesh puts the `n_cells + 1` points along an edge, as shares of its length from
/// its start, following `lineDivide` in OpenFOAM 14: each section gets its share of the cells
/// (rounded, the largest section taking the remainder) and spaces them geometrically so the
/// last cell is `expansion` times the first.
pub fn edge_fractions(n_cells: u32, entry: &GradingEntry) -> Vec<f64> {
    let n = n_cells.max(1) as usize;
    let sections = entry.normalised_segments();
    let mut fractions = vec![0.0; n + 1];
    fractions[n] = 1.0;
    if n < sections.len() {
        for (i, fraction) in fractions.iter_mut().enumerate().take(n).skip(1) {
            *fraction = i as f64 / n as f64;
        }
        return fractions;
    }
    let mut section_cells: Vec<usize> = sections
        .iter()
        .map(|s| (s.cells * n as f64 + 0.5) as usize)
        .collect();
    let largest = (0..sections.len()).fold(0, |best, i| {
        if sections[i].cells > sections[best].cells {
            i
        } else {
            best
        }
    });
    let assigned: usize = section_cells.iter().sum();
    section_cells[largest] = (section_cells[largest] + n).saturating_sub(assigned);
    let mut start_fraction = 0.0;
    let mut first_point = 1;
    for (section, &n_section) in sections.iter().zip(&section_cells) {
        let end_point = first_point + n_section;
        let last_point = end_point.min(n + 1);
        for (i, fraction) in fractions
            .iter_mut()
            .enumerate()
            .take(last_point)
            .skip(first_point)
        {
            let k = (i - first_point + 1) as f64;
            let share = if (section.expansion - 1.0).abs() < 1e-12 || n_section <= 1 {
                k / n_section as f64
            } else {
                let factor = section.expansion.powf(1.0 / (n_section as f64 - 1.0));
                (1.0 - factor.powf(k)) / (1.0 - factor.powf(n_section as f64))
            };
            *fraction = start_fraction + section.fraction * share;
        }
        if n_section > 0 {
            start_fraction = fractions[(end_point - 1).min(n)];
        }
        first_point = end_point;
    }
    fractions[n] = 1.0;
    fractions
}

/// The share of a side's length at grid position `index` (which may be fractional), from the
/// side's point shares.
fn fraction_at(fractions: &[f64], index: f64) -> f64 {
    let last = fractions.len() - 1;
    let lower = (index.floor().max(0.0) as usize).min(last);
    let upper = (lower + 1).min(last);
    let t = index - lower as f64;
    fractions[lower] + (fractions[upper] - fractions[lower]) * t
}

/// One side of a face: its shape and blockMesh's point shares along it, both running the
/// same way round the face.
struct FaceSide {
    shape: Polyline,
    fractions: Vec<f64>,
}

impl FaceSide {
    /// The same side seen from its other end.
    fn reversed(&self) -> FaceSide {
        FaceSide {
            shape: self.shape.reversed(),
            fractions: self.fractions.iter().rev().map(|f| 1.0 - f).collect(),
        }
    }
}

/// A block face with the point shares of its four sides: `u` runs from corner 0 to corner 1
/// (bottom and top), `v` from corner 0 to corner 3 (left and right).
struct FaceGrid {
    surface: CoonsPatch,
    bottom: Vec<f64>,
    right: Vec<f64>,
    top: Vec<f64>,
    left: Vec<f64>,
}

impl FaceGrid {
    /// The shares `(u, v)` where grid line `i` (across `u`) meets grid line `j` (across
    /// `v`): each line runs between the matching points of opposite sides, so where they
    /// meet depends on both.
    fn crossing(&self, i: f64, j: f64) -> (f64, f64) {
        let (u_bottom, u_top) = (fraction_at(&self.bottom, i), fraction_at(&self.top, i));
        let (v_left, v_right) = (fraction_at(&self.left, j), fraction_at(&self.right, j));
        let (mut u, mut v) = (u_bottom, v_left);
        for _ in 0..CROSSING_ITERATIONS {
            u = (1.0 - v) * u_bottom + v * u_top;
            v = (1.0 - u) * v_left + u * v_right;
        }
        (u, v)
    }

    /// The surface point where grid positions `i` and `j` cross.
    fn point(&self, i: f64, j: f64) -> DVec3 {
        let (u, v) = self.crossing(i, j);
        self.surface.point(u, v)
    }
}

/// Puts the mesh points of a block face onto the geometry the face is projected onto. It is
/// given the face (its sorted distinct corners) and its grid of points (`n.0` by `n.1`,
/// point `(i, j)` at `i + j * n.0`) and returns the projected points, or `None` for a face
/// that is not projected or has no surface to project onto.
pub type FaceProjection<'a> =
    dyn Fn(&[VertexId], &[DVec3], (usize, usize)) -> Option<std::sync::Arc<Vec<DVec3>>> + 'a;

/// The grid lines across every block face of `model`, each face once. `side_between` gives
/// the sampled line between two points, from the first to the second; `projection` puts the
/// mesh points of projected faces onto their geometry.
pub fn division_lines(
    model: &BlockMeshModel,
    side_between: impl Fn(VertexId, VertexId) -> Vec<DVec3>,
    projection: &FaceProjection,
) -> Vec<DivisionLine> {
    let users = blocks_by_face(model);
    let mut drawn: HashSet<Vec<VertexId>> = HashSet::new();
    let mut lines = Vec::new();
    for (_, block) in model.iter_blocks() {
        for corners in HEX_FACE_CORNERS {
            let key = face_key(corners.iter().map(|c| block.vertices[*c]));
            if key.len() < 3 || !drawn.insert(key.clone()) {
                continue;
            }
            let is_internal = users.get(&key).is_some_and(|blocks| blocks.len() >= 2);
            let project =
                |points: &[DVec3], n: (usize, usize)| projection(key.as_slice(), points, n);
            for points in face_grid(block, corners, &side_between, &project) {
                lines.push(DivisionLine {
                    points,
                    is_internal,
                    face: key.clone(),
                });
            }
        }
    }
    lines
}

/// The side of `block` from corner `from` to corner `to` (block corner numbers, 0 to 7).
fn block_side(
    block: &Block,
    from: usize,
    to: usize,
    side_between: &impl Fn(VertexId, VertexId) -> Vec<DVec3>,
) -> Option<FaceSide> {
    let (edge_index, is_forward) =
        HEX_EDGE_CORNERS
            .iter()
            .enumerate()
            .find_map(
                |(e, [a, b])| match (*a == from && *b == to, *a == to && *b == from) {
                    (true, _) => Some((e, true)),
                    (_, true) => Some((e, false)),
                    _ => None,
                },
            )?;
    let [start, end] = HEX_EDGE_CORNERS[edge_index];
    let shape = side_between(block.vertices[start], block.vertices[end]);
    if shape.is_empty() {
        return None;
    }
    let along_edge = FaceSide {
        shape: Polyline::new(shape),
        fractions: edge_fractions(
            block.cells[edge_index / 4],
            block.grading.entry_for_edge(edge_index),
        ),
    };
    Some(if is_forward {
        along_edge
    } else {
        along_edge.reversed()
    })
}

/// The grid lines inside one block face (its outline is drawn as the block's lines). If
/// `project` puts the face's mesh points onto geometry, the lines run through those points,
/// straight from one to the next as the mesh's own edges will.
fn face_grid(
    block: &Block,
    corners: [usize; 4],
    side_between: &impl Fn(VertexId, VertexId) -> Vec<DVec3>,
    project: &super::faces::GridProjection,
) -> Vec<Vec<DVec3>> {
    let [c0, c1, c2, c3] = corners;
    let (Some(bottom), Some(right), Some(top_backwards), Some(left_backwards)) = (
        block_side(block, c0, c1, side_between),
        block_side(block, c1, c2, side_between),
        block_side(block, c2, c3, side_between),
        block_side(block, c3, c0, side_between),
    ) else {
        return Vec::new();
    };
    let (top, left) = (top_backwards.reversed(), left_backwards.reversed());
    let Some(surface) = CoonsPatch::new(bottom.shape, right.shape, top.shape, left.shape) else {
        return Vec::new();
    };
    let grid = FaceGrid {
        surface,
        bottom: bottom.fractions,
        right: right.fractions,
        top: top.fractions,
        left: left.fractions,
    };
    let n_u = grid.bottom.len() - 1;
    let n_v = grid.left.len() - 1;
    let at = |i: usize, j: usize| i + j * (n_u + 1);
    let mut mesh_points = Vec::with_capacity((n_u + 1) * (n_v + 1));
    for j in 0..=n_v {
        for i in 0..=n_u {
            mesh_points.push(grid.point(i as f64, j as f64));
        }
    }
    if let Some(projected) = project(&mesh_points, (n_u + 1, n_v + 1))
        && projected.len() == mesh_points.len()
    {
        let across_u = (1..n_u).map(|i| (0..=n_v).map(|j| projected[at(i, j)]).collect());
        let across_v = (1..n_v).map(|j| (0..=n_u).map(|i| projected[at(i, j)]).collect());
        return across_u.chain(across_v).collect();
    }
    let is_curved = grid.surface.is_curved();
    let steps_per_cell = |n_cells: usize| {
        if is_curved {
            MIN_STEPS_ON_CURVED_FACE
                .div_ceil(n_cells.max(1))
                .clamp(1, MAX_STEPS_PER_CELL)
        } else {
            1
        }
    };
    let (steps_u, steps_v) = (steps_per_cell(n_u), steps_per_cell(n_v));
    let mut lines = Vec::new();
    for i in 1..n_u {
        lines.push(
            (0..=n_v * steps_v)
                .map(|k| grid.point(i as f64, k as f64 / steps_v as f64))
                .collect(),
        );
    }
    for j in 1..n_v {
        lines.push(
            (0..=n_u * steps_u)
                .map(|k| grid.point(k as f64 / steps_u as f64, j as f64))
                .collect(),
        );
    }
    lines
}

#[cfg(test)]
mod tests {
    use mesh_model::{Grading, GradingSegment};

    use super::*;

    fn close(a: f64, b: f64) -> bool {
        (a - b).abs() < 1e-12
    }

    #[test]
    fn uniform_and_graded_edges_place_points_as_blockmesh_does() {
        let uniform = edge_fractions(4, &GradingEntry::Single(1.0));
        assert_eq!(uniform, [0.0, 0.25, 0.5, 0.75, 1.0]);
        let graded = edge_fractions(3, &GradingEntry::Single(4.0));
        let sizes: Vec<f64> = graded.windows(2).map(|w| w[1] - w[0]).collect();
        assert!(close(sizes[2] / sizes[0], 4.0), "last cell 4 × the first");
        assert!(close(sizes[1] / sizes[0], 2.0), "geometric in between");
        assert!(close(graded[3], 1.0));
    }

    #[test]
    fn multi_grading_splits_cells_and_length_by_section() {
        let entry = GradingEntry::Multi(vec![
            GradingSegment {
                fraction: 0.2,
                cells: 0.3,
                expansion: 1.0,
            },
            GradingSegment {
                fraction: 0.8,
                cells: 0.7,
                expansion: 1.0,
            },
        ]);
        let fractions = edge_fractions(10, &entry);
        assert!(close(fractions[3], 0.2), "3 cells in the first 20 %");
        assert!(close(fractions[10], 1.0));
        assert!(fractions.windows(2).all(|w| w[1] > w[0]));
    }

    #[test]
    fn a_graded_face_has_its_grid_lines_where_the_edge_points_are() {
        let corners = [
            DVec3::new(0.0, 0.0, 0.0),
            DVec3::new(1.0, 0.0, 0.0),
            DVec3::new(1.0, 1.0, 0.0),
            DVec3::new(0.0, 1.0, 0.0),
            DVec3::new(0.0, 0.0, 1.0),
            DVec3::new(1.0, 0.0, 1.0),
            DVec3::new(1.0, 1.0, 1.0),
            DVec3::new(0.0, 1.0, 1.0),
        ];
        let block = Block {
            vertices: std::array::from_fn(|i| VertexId(i as u64)),
            cells: [3, 2, 1],
            grading: Grading::Simple([
                GradingEntry::Single(4.0),
                GradingEntry::Single(1.0),
                GradingEntry::Single(1.0),
            ]),
            zone: None,
            name: None,
        };
        let side = |a: VertexId, b: VertexId| vec![corners[a.0 as usize], corners[b.0 as usize]];
        let z_minus = face_grid(&block, HEX_FACE_CORNERS[4], &side, &|_, _| None);
        assert_eq!(z_minus.len(), 2 + 1, "2 lines across x1, 1 across x2");
        // Projected, the same lines run through the mesh points where the projection put
        // them: here each lifted by its distance from the face's first corner.
        let lift = |points: &[DVec3], n: (usize, usize)| {
            assert_eq!(points.len(), n.0 * n.1);
            let lifted: Vec<DVec3> = points.iter().map(|p| *p + DVec3::Z * p.length()).collect();
            Some(std::sync::Arc::new(lifted))
        };
        let lifted = face_grid(&block, HEX_FACE_CORNERS[4], &side, &lift);
        assert_eq!(lifted.len(), z_minus.len());
        assert!(
            lifted
                .iter()
                .all(|line| line.iter().all(|p| close(p.z, p.truncate().length())))
        );
        let mut lengths: Vec<usize> = lifted.iter().map(Vec::len).collect();
        lengths.sort_unstable();
        assert_eq!(
            lengths,
            [3, 3, 4],
            "mesh points only: 3 along x2 on each line across x1, 4 along x1 on the other"
        );
        let fractions = edge_fractions(3, &GradingEntry::Single(4.0));
        let xs: Vec<f64> = z_minus
            .iter()
            .filter(|l| (l[0].x - l[l.len() - 1].x).abs() < 1e-12)
            .map(|l| l[0].x)
            .collect();
        assert_eq!(xs.len(), 2);
        for x in xs {
            assert!(
                fractions.iter().any(|f| close(*f, x)),
                "{x} is one of {fractions:?}"
            );
        }
        let x_minus = face_grid(&block, HEX_FACE_CORNERS[0], &side, &|_, _| None);
        assert_eq!(x_minus.len(), 1, "2 cells along x2 and 1 along x3");
    }
}
