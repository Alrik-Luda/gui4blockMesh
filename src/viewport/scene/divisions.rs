//! The cell divisions of the blocks, drawn as a grid on every block face.
//!
//! blockMesh places the points along each block edge from the block's cell count and grading
//! (`lineDivide` in OpenFOAM 14), then fills in the points inside from the twelve edges. This
//! module does the same for the faces only: each edge gets blockMesh's points, and the grid
//! lines across a face join matching points on opposite sides, following the face's surface
//! (the same [`CoonsPatch`] the faces are filled with). The cells inside a block are not
//! drawn; its faces show the counts and the grading in every direction.

use std::collections::HashSet;
use std::sync::{Arc, OnceLock};

use glam::DVec3;
use mesh_model::{
    Block, BlockMeshModel, GradingEntry, HEX_EDGE_CORNERS, HEX_FACE_CORNERS, MOST_CELLS_ALONG,
    VertexId,
};

use super::surface::{blocks_by_face, face_key};
use mesh_model::{CoonsPatch, Polyline};

/// Most points along one grid line within one cell, to follow curved faces.
const MAX_STEPS_PER_CELL: usize = 8;
/// Points along a whole grid line at least, when the face has a curved side.
const MIN_STEPS_ON_CURVED_FACE: usize = 16;
/// Most mesh points on the block faces the grids are drawn through: with more, faces with
/// very many cells get only every second, third or further line, as far as needed.
const MOST_POINTS: usize = 5_000_000;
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
/// last cell is `expansion` times the first. More than [`MOST_CELLS_ALONG`] are taken for that
/// many.
pub fn edge_fractions(n_cells: u32, entry: &GradingEntry) -> Vec<f64> {
    let n = n_cells.clamp(1, MOST_CELLS_ALONG) as usize;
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

/// Every `step`th of `fractions`, and the last.
fn every(fractions: &[f64], step: usize) -> Vec<f64> {
    let last = fractions.len() - 1;
    (0..last)
        .step_by(step)
        .chain([last])
        .map(|i| fractions[i])
        .collect()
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
#[derive(Clone, Debug)]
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
/// given the face (its sorted distinct corners) and what works out its grid of points (`n.0` by `n.1`,
/// point `(i, j)` at `i + j * n.0`) and returns the projected points, or `None` for a face
/// that is not projected or has no surface to project onto.
pub type FaceProjection<'a> =
    dyn Fn(&[VertexId], &dyn Fn() -> Vec<DVec3>, (usize, usize)) -> Option<Arc<Vec<DVec3>>> + 'a;

/// A [`FaceProjection`] of one face.
type PointProjection<'a> =
    dyn Fn(&dyn Fn() -> Vec<DVec3>, (usize, usize)) -> Option<Arc<Vec<DVec3>>> + 'a;

/// The grid of a block face and what its lines need to know of it.
#[derive(Clone, Debug)]
struct GridOnFace {
    grid: FaceGrid,
    /// The mesh points of a projected face on its geometry, point `(i, j)` at
    /// `i + j * (n_u + 1)`.
    projected: Option<Arc<Vec<DVec3>>>,
    is_internal: bool,
    face: Vec<VertexId>,
}

/// The grids across every block face of a model, each face once. The lines are worked out
/// when they are first asked for: most of the time nobody looks at them.
#[derive(Clone, Debug, Default)]
pub struct Divisions {
    grids: Vec<GridOnFace>,
    lines: OnceLock<Vec<DivisionLine>>,
}

impl Divisions {
    /// Those of `model`. `side_between` gives the sampled line between two points, from the
    /// first to the second; `projection` puts the mesh points of projected faces onto their
    /// geometry.
    pub fn of(
        model: &BlockMeshModel,
        side_between: impl Fn(VertexId, VertexId) -> Vec<DVec3>,
        projection: &FaceProjection,
    ) -> Self {
        let users = blocks_by_face(model);
        let mut seen: HashSet<Vec<VertexId>> = HashSet::new();
        let mut grids = Vec::new();
        for (_, block) in model.iter_blocks() {
            for corners in HEX_FACE_CORNERS {
                let key = face_key(corners.iter().map(|c| block.vertices[*c]));
                if key.len() < 3 || !seen.insert(key.clone()) {
                    continue;
                }
                if let Some(grid) = FaceGrid::of(block, corners, &side_between) {
                    grids.push(GridOnFace {
                        grid,
                        projected: None,
                        is_internal: users.get(&key).is_some_and(|blocks| blocks.len() >= 2),
                        face: key,
                    });
                }
            }
        }
        let sizes: Vec<usize> = grids
            .iter()
            .map(|on_face| on_face.grid.n_points())
            .collect();
        let most = most_on_a_face(&sizes, MOST_POINTS);
        for on_face in &mut grids {
            on_face.grid.thin_to(most);
            on_face.projected = on_face
                .grid
                .projected(&|points, n| projection(&on_face.face, points, n));
        }
        Self {
            grids,
            lines: OnceLock::new(),
        }
    }

    /// Their lines.
    pub fn lines(&self) -> &[DivisionLine] {
        self.lines.get_or_init(|| {
            (self.grids.iter())
                .flat_map(|on_face| {
                    let lines = on_face
                        .grid
                        .lines(on_face.projected.as_ref().map(|p| &p[..]));
                    lines.into_iter().map(|points| DivisionLine {
                        points,
                        is_internal: on_face.is_internal,
                        face: on_face.face.clone(),
                    })
                })
                .collect()
        })
    }
}

/// The most points a face may have, halved until faces of `sizes` points have at most `most`
/// together: small faces keep theirs as long as large ones have more.
fn most_on_a_face(sizes: &[usize], most: usize) -> usize {
    let mut on_a_face = most;
    while on_a_face > 4 && (sizes.iter()).map(|n| (*n).min(on_a_face)).sum::<usize>() > most {
        on_a_face /= 2;
    }
    on_a_face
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

impl FaceGrid {
    /// The grid of the face `corners` (block corner numbers) of `block`, with every line.
    fn of(
        block: &Block,
        corners: [usize; 4],
        side_between: &impl Fn(VertexId, VertexId) -> Vec<DVec3>,
    ) -> Option<Self> {
        let [c0, c1, c2, c3] = corners;
        let bottom = block_side(block, c0, c1, side_between)?;
        let right = block_side(block, c1, c2, side_between)?;
        let top = block_side(block, c2, c3, side_between)?.reversed();
        let left = block_side(block, c3, c0, side_between)?.reversed();
        Some(Self {
            surface: CoonsPatch::new(bottom.shape, right.shape, top.shape, left.shape)?,
            bottom: bottom.fractions,
            right: right.fractions,
            top: top.fractions,
            left: left.fractions,
        })
    }

    /// How many cells the grid has across `u` and across `v`.
    fn n_cells(&self) -> (usize, usize) {
        (self.bottom.len() - 1, self.left.len() - 1)
    }

    /// How many mesh points the face has.
    fn n_points(&self) -> usize {
        self.bottom.len() * self.left.len()
    }

    /// Leaves out as many lines, evenly, as it takes for `most` points or fewer.
    fn thin_to(&mut self, most: usize) {
        let (n_u, n_v) = (self.bottom.len(), self.left.len());
        let is_enough = |step: &usize| n_u.div_ceil(*step) * n_v.div_ceil(*step) <= most;
        let step = (1..n_u.max(n_v)).find(is_enough).unwrap_or(1);
        if step > 1 {
            for side in [
                &mut self.bottom,
                &mut self.right,
                &mut self.top,
                &mut self.left,
            ] {
                *side = every(side, step);
            }
        }
    }

    /// The mesh points where `project` puts them, if it does.
    fn projected(&self, project: &PointProjection) -> Option<Arc<Vec<DVec3>>> {
        let (n_u, n_v) = self.n_cells();
        let points = || {
            (0..=n_v)
                .flat_map(|j| (0..=n_u).map(move |i| (i, j)))
                .map(|(i, j)| self.point(i as f64, j as f64))
                .collect::<Vec<_>>()
        };
        let projected = project(&points, (n_u + 1, n_v + 1))?;
        (projected.len() == self.n_points()).then_some(projected)
    }

    /// The grid lines inside the face (its outline is drawn as the block's lines). With its
    /// mesh points `projected` onto geometry the lines run through those points, straight
    /// from one to the next as the mesh's own edges will.
    fn lines(&self, projected: Option<&[DVec3]>) -> Vec<Vec<DVec3>> {
        let (n_u, n_v) = self.n_cells();
        if let Some(projected) = projected {
            let at = |i: usize, j: usize| projected[i + j * (n_u + 1)];
            let across_u = (1..n_u).map(|i| (0..=n_v).map(|j| at(i, j)).collect());
            let across_v = (1..n_v).map(|j| (0..=n_u).map(|i| at(i, j)).collect());
            return across_u.chain(across_v).collect();
        }
        let is_curved = self.surface.is_curved();
        let steps_per_cell = |n_cells: usize| {
            if is_curved {
                MIN_STEPS_ON_CURVED_FACE
                    .div_ceil(n_cells.max(1))
                    .clamp(1, MAX_STEPS_PER_CELL)
            } else {
                1
            }
        };
        // Where the points divide opposite sides alike, a face with straight sides has
        // straight lines: their ends are enough.
        let is_straight = !is_curved
            && is_same_division(&self.bottom, &self.top)
            && is_same_division(&self.left, &self.right);
        let places = |n_cells: usize| -> Vec<f64> {
            if is_straight {
                return vec![0.0, n_cells as f64];
            }
            let steps = steps_per_cell(n_cells);
            (0..=n_cells * steps)
                .map(|k| k as f64 / steps as f64)
                .collect()
        };
        let (along_u, along_v) = (places(n_u), places(n_v));
        let across_u = (1..n_u).map(|i| along_v.iter().map(|j| self.point(i as f64, *j)).collect());
        let across_v = (1..n_v).map(|j| along_u.iter().map(|i| self.point(*i, j as f64)).collect());
        across_u.chain(across_v).collect()
    }
}

/// True if two sides have their points at the same shares of their length.
fn is_same_division(a: &[f64], b: &[f64]) -> bool {
    a.len() == b.len() && a.iter().zip(b).all(|(a, b)| (a - b).abs() < 1e-9)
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
        let z_minus = FaceGrid::of(&block, HEX_FACE_CORNERS[4], &side).unwrap();
        let n = z_minus.n_cells();
        let grid = z_minus.clone();
        let z_minus = z_minus.lines(None);
        assert_eq!(z_minus.len(), 2 + 1, "2 lines across x1, 1 across x2");
        // Projected, the same lines run through the mesh points where the projection put
        // them: here each lifted by its distance from the face's first corner.
        let lift = |points: &dyn Fn() -> Vec<DVec3>, n_points: (usize, usize)| {
            let points = points();
            assert_eq!((n.0 + 1, n.1 + 1), n_points);
            assert_eq!(points.len(), n_points.0 * n_points.1);
            let lifted: Vec<DVec3> = points.iter().map(|p| *p + DVec3::Z * p.length()).collect();
            Some(Arc::new(lifted))
        };
        let lifted = grid.lines(grid.projected(&lift).as_ref().map(|p| &p[..]));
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
        let x_minus = FaceGrid::of(&block, HEX_FACE_CORNERS[0], &side)
            .unwrap()
            .lines(None);
        assert_eq!(x_minus.len(), 1, "2 cells along x2 and 1 along x3");
    }

    #[test]
    fn only_faces_with_very_many_cells_get_fewer_lines() {
        assert_eq!(most_on_a_face(&[100, 100], 1000), 1000);
        let on_a_face = most_on_a_face(&[100, 5000, 100], 1000);
        assert!((100..=800).contains(&on_a_face), "{on_a_face}");
        let shares = every(&edge_fractions(10, &GradingEntry::Single(1.0)), 4);
        assert_eq!(shares.len(), 4, "the first, two between and the last");
        assert!(close(shares[1], 0.4) && close(shares[3], 1.0));
    }
}
