//! The points of the cells of one block, as blockMesh's `block::createPoints` makes them:
//! blended from the twelve edges, then corrected toward projected faces.

use geometry::{Surface, project_face};
use glam::DVec3;

use crate::swept::sweep;

/// The corner of a hex at the low (0) or high (1) end of each direction, by `[i][j][k]`.
pub(crate) const CORNER_AT: [[[usize; 2]; 2]; 2] = [[[0, 4], [3, 7]], [[1, 5], [2, 6]]];

/// The cells of a block, and where its points lie in one list: first along `i`, then `j`,
/// then `k`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Grid {
    /// The cells along each direction.
    pub(crate) n: [usize; 3],
}

impl Grid {
    /// The place of point `(i, j, k)`.
    pub(crate) fn at(&self, [i, j, k]: [usize; 3]) -> usize {
        let [nx, ny, _] = self.n;
        i + (nx + 1) * (j + (ny + 1) * k)
    }

    /// The place of cell `(i, j, k)`.
    pub(crate) fn cell_at(&self, [i, j, k]: [usize; 3]) -> usize {
        let [nx, ny, _] = self.n;
        i + nx * (j + ny * k)
    }

    /// How many points it has.
    pub(crate) fn n_points(&self) -> usize {
        self.n.iter().map(|n| n + 1).product()
    }

    /// How many cells it has.
    pub(crate) fn n_cells(&self) -> usize {
        self.n.iter().product()
    }

    /// The two directions along side `side` (its axis is `side / 2`), the first of which is
    /// `i` in blockMesh's numbering of a face's points.
    pub(crate) fn along(side: usize) -> [usize; 2] {
        match side / 2 {
            0 => [1, 2],
            1 => [0, 2],
            _ => [0, 1],
        }
    }

    /// The place `(a, b)` on side `side`, `is_cell` for the cells next to it and else for the
    /// points on it.
    pub(crate) fn on_side(&self, side: usize, [a, b]: [usize; 2], is_cell: bool) -> [usize; 3] {
        let axis = side / 2;
        let last = self.n[axis] - usize::from(is_cell);
        let [first, second] = Self::along(side);
        let mut place = [0; 3];
        place[axis] = if side % 2 == 1 { last } else { 0 };
        place[first] = a;
        place[second] = b;
        place
    }
}

/// The twelve edges of a block, in the order of `HEX_EDGE_CORNERS`.
pub(crate) struct Edges {
    /// The points on each.
    pub(crate) points: [Vec<DVec3>; 12],
    /// The share of the length at each point.
    pub(crate) shares: [Vec<f64>; 12],
    /// True if one of them is not straight.
    pub(crate) has_curves: bool,
}

/// The shares of the twelve edges at one point of the block.
type Shares = [f64; 12];

/// `weights` made to add up to 1.
fn normalised<const N: usize>(weights: [f64; N]) -> [f64; N] {
    let sum: f64 = weights.iter().sum();
    weights.map(|w| w / sum)
}

/// How much each edge counts at a point.
fn edge_weights(w: &Shares) -> Shares {
    let x = normalised([
        (1.0 - w[0]) * (1.0 - w[4]) * (1.0 - w[8]) + w[0] * (1.0 - w[5]) * (1.0 - w[9]),
        (1.0 - w[1]) * w[4] * (1.0 - w[11]) + w[1] * w[5] * (1.0 - w[10]),
        (1.0 - w[2]) * w[7] * w[11] + w[2] * w[6] * w[10],
        (1.0 - w[3]) * (1.0 - w[7]) * w[8] + w[3] * (1.0 - w[6]) * w[9],
    ]);
    let y = normalised([
        (1.0 - w[4]) * (1.0 - w[0]) * (1.0 - w[8]) + w[4] * (1.0 - w[1]) * (1.0 - w[11]),
        (1.0 - w[5]) * w[0] * (1.0 - w[9]) + w[5] * w[1] * (1.0 - w[10]),
        (1.0 - w[6]) * w[3] * w[9] + w[6] * w[2] * w[10],
        (1.0 - w[7]) * (1.0 - w[3]) * w[8] + w[7] * (1.0 - w[2]) * w[11],
    ]);
    let z = normalised([
        (1.0 - w[8]) * (1.0 - w[0]) * (1.0 - w[4]) + w[8] * (1.0 - w[3]) * (1.0 - w[7]),
        (1.0 - w[9]) * w[0] * (1.0 - w[5]) + w[9] * w[3] * (1.0 - w[6]),
        (1.0 - w[10]) * w[1] * w[5] + w[10] * w[2] * w[6],
        (1.0 - w[11]) * (1.0 - w[1]) * w[4] + w[11] * (1.0 - w[2]) * w[7],
    ]);
    [
        x[0], x[1], x[2], x[3], y[0], y[1], y[2], y[3], z[0], z[1], z[2], z[3],
    ]
}

/// How much the low and the high side of direction `axis` count at a point. One factor of
/// blockMesh's own (`w[5]` for the high `x` side, `w[1]` for the low `y` side) is not the one
/// its other sums have; it is kept, since the points are to be blockMesh's.
fn side_weights(axis: usize, w: &Shares) -> [f64; 2] {
    normalised(match axis {
        0 => [
            (1.0 - w[0]) * (1.0 - w[4]) * (1.0 - w[8])
                + (1.0 - w[1]) * w[4] * (1.0 - w[11])
                + (1.0 - w[2]) * w[7] * w[11]
                + (1.0 - w[3]) * (1.0 - w[7]) * w[8],
            w[0] * (1.0 - w[5]) * (1.0 - w[9])
                + w[1] * w[5] * (1.0 - w[10])
                + w[2] * w[5] * w[10]
                + w[3] * (1.0 - w[6]) * w[9],
        ],
        1 => [
            (1.0 - w[4]) * (1.0 - w[1]) * (1.0 - w[8])
                + (1.0 - w[5]) * w[0] * (1.0 - w[9])
                + (1.0 - w[6]) * w[3] * w[9]
                + (1.0 - w[7]) * (1.0 - w[3]) * w[8],
            w[4] * (1.0 - w[1]) * (1.0 - w[11])
                + w[5] * w[1] * (1.0 - w[10])
                + w[6] * w[2] * w[10]
                + w[7] * (1.0 - w[2]) * w[11],
        ],
        _ => [
            (1.0 - w[8]) * (1.0 - w[0]) * (1.0 - w[4])
                + (1.0 - w[9]) * w[0] * (1.0 - w[5])
                + (1.0 - w[10]) * w[1] * w[5]
                + (1.0 - w[11]) * (1.0 - w[1]) * w[4],
            w[8] * (1.0 - w[3]) * (1.0 - w[7])
                + w[9] * w[3] * (1.0 - w[6])
                + w[10] * w[2] * w[6]
                + w[11] * (1.0 - w[2]) * w[7],
        ],
    })
}

/// The points of a block with the corners `corners` and the edges `edges`.
pub(crate) fn blended_points(grid: Grid, corners: &[DVec3; 8], edges: &Edges) -> Vec<DVec3> {
    let [nx, ny, nz] = grid.n;
    let mut points = Vec::with_capacity(grid.n_points());
    // The points on the straight edges, and how far the real ones are from them.
    let straight: [Vec<DVec3>; 12] = std::array::from_fn(|e| {
        let [a, b] = mesh_model::HEX_EDGE_CORNERS[e].map(|c| corners[c]);
        (edges.shares[e].iter())
            .map(|share| a + (b - a) * *share)
            .collect()
    });
    let bends: [Vec<DVec3>; 12] = std::array::from_fn(|e| {
        let pairs = edges.points[e].iter().zip(&straight[e]);
        pairs.map(|(point, straight)| *point - *straight).collect()
    });
    for k in 0..=nz {
        for j in 0..=ny {
            for i in 0..=nx {
                let is_end = [i == 0 || i == nx, j == 0 || j == ny, k == 0 || k == nz];
                if is_end == [true; 3] {
                    let [x, y, z] = [i, j, k].map(|c| usize::from(c > 0));
                    points.push(corners[CORNER_AT[x][y][z]]);
                    continue;
                }
                let place = [i, j, k];
                let weights = edge_weights(&shares_at(edges, place));
                let sum = |parts: &[Vec<DVec3>; 12]| {
                    let mut sum = DVec3::ZERO;
                    for (e, weight) in weights.iter().enumerate() {
                        sum += parts[e][place[e / 4]] * *weight;
                    }
                    sum
                };
                let mut point = sum(&straight) / 3.0;
                if edges.has_curves {
                    point += sum(&bends);
                }
                points.push(point);
            }
        }
    }
    points
}

/// The shares of the edges at the point `place`.
fn shares_at(edges: &Edges, place: [usize; 3]) -> Shares {
    std::array::from_fn(|e| edges.shares[e][place[e / 4]])
}

/// What a side of a block is.
#[derive(Clone, Copy, Debug)]
pub(crate) enum SideShape<'a> {
    /// What its edges make of it.
    Blended,
    /// Projected onto a surface.
    Projected(&'a Surface),
    /// Swept from one edge to the opposite one.
    Swept {
        /// How much of its bend the rows follow.
        fraction: f64,
        /// True if it is swept along its first direction.
        is_transposed: bool,
    },
}

impl SideShape<'_> {
    fn is_blended(&self) -> bool {
        matches!(self, SideShape::Blended)
    }
}

/// Moves the points of a block toward its projected and swept sides.
pub(crate) fn correct_toward_sides(
    grid: Grid,
    points: &mut [DVec3],
    edges: &Edges,
    shapes: &[SideShape; 6],
    metres_per_unit: f64,
) {
    if shapes.iter().all(SideShape::is_blended) {
        return;
    }
    let n_on = |side: usize| Grid::along(side).map(|d| grid.n[d] + 1);
    let sides: [Vec<DVec3>; 6] = std::array::from_fn(|side| {
        let [na, nb] = n_on(side);
        let mut own = Vec::with_capacity(na * nb);
        for b in 0..nb {
            for a in 0..na {
                own.push(points[grid.at(grid.on_side(side, [a, b], false))]);
            }
        }
        match shapes[side] {
            SideShape::Blended => {}
            SideShape::Projected(surface) => {
                project_face(surface, &mut own, (na, nb), metres_per_unit);
            }
            SideShape::Swept {
                fraction,
                is_transposed,
            } => sweep(&mut own, [na, nb], is_transposed, fraction),
        }
        own
    });
    for axis in 0..3 {
        let [first, second] = Grid::along(2 * axis);
        let [na, nb] = n_on(2 * axis);
        // The points on the sides themselves come last: those inside need them as they were.
        for along in (1..=grid.n[axis]).chain([0]) {
            for b in 0..nb {
                for a in 0..na {
                    let mut place = [0; 3];
                    (place[axis], place[first], place[second]) = (along, a, b);
                    if is_on_flat_side_or_edge(grid, place, shapes) {
                        continue;
                    }
                    let weights = side_weights(axis, &shares_at(edges, place));
                    let mut correction = DVec3::ZERO;
                    for (end, weight) in weights.into_iter().enumerate() {
                        let side = 2 * axis + end;
                        let now = points[grid.at(grid.on_side(side, [a, b], false))];
                        correction += weight * (sides[side][a + b * na] - now);
                    }
                    points[grid.at(place)] += correction;
                }
            }
        }
    }
}

/// `blockDescriptor::flatFaceOrEdge`: the points that stay where the edges put them.
fn is_on_flat_side_or_edge(grid: Grid, place: [usize; 3], shapes: &[SideShape; 6]) -> bool {
    let mut n_ends = 0;
    for axis in 0..3 {
        let is_low = place[axis] == 0;
        let is_high = place[axis] == grid.n[axis];
        if (is_low && shapes[2 * axis].is_blended())
            || (is_high && shapes[2 * axis + 1].is_blended())
        {
            return true;
        }
        n_ends += usize::from(is_low || is_high);
    }
    n_ends > 1
}
