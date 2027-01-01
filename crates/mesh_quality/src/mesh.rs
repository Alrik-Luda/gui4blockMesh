//! The mesh blockMesh makes of a model: the points of every block, and which sides of blocks
//! are one.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use geometry::{Surface, project_point};
use glam::DVec3;
use mesh_model::{
    Block, BlockId, BlockMeshModel, Face, FaceKind, HEX_EDGE_CORNERS, HEX_FACE_CORNERS, LineShape,
    VertexId, hex_face_loops,
};

use crate::block::{CORNER_AT, Edges, Grid, SideShape, blended_points, correct_toward_sides};
use crate::division::{points_at, shares};
use crate::face::FaceShape;
use crate::foam::SMALL;
use crate::{QualityError, Surfaces};

/// How near two points on a side of a block are one, as a share of the size of the block.
const SAME_POINT_SHARE: f64 = 50.0 * SMALL;

/// For each side the edge that tells the direction it is swept in (`blockFaceAnchorEdgeis`).
const ANCHOR_EDGES: [usize; 6] = [4, 5, 0, 1, 0, 3];

/// One block with its points.
#[derive(Clone, Debug)]
pub(crate) struct MeshBlock {
    /// The block of the model.
    pub(crate) id: BlockId,
    /// Its cells.
    pub(crate) grid: Grid,
    /// Its points, by [`Grid::at`].
    pub(crate) points: Vec<DVec3>,
    /// The squared distance below which two of its points are one; `None` if all of its points
    /// are apart.
    pub(crate) same_point: Option<f64>,
}

/// A side of a block, by the place of the block in the list and the side's number in
/// `HEX_FACE_CORNERS`.
pub(crate) type Side = (usize, usize);

/// How a place `(a, b)` on one side of a pair is written on the other.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Turn {
    /// True if the directions change places.
    is_swapped: bool,
    /// Whether each direction of the other side runs the other way.
    is_reversed: [bool; 2],
}

impl Turn {
    /// The place on the other side, whose places run from 0 to `last`.
    pub(crate) fn apply(&self, [a, b]: [usize; 2], last: [usize; 2]) -> [usize; 2] {
        let place = if self.is_swapped { [b, a] } else { [a, b] };
        std::array::from_fn(|d| {
            if self.is_reversed[d] {
                last[d] - place[d]
            } else {
                place[d]
            }
        })
    }

    /// All eight ways two sides can lie on each other.
    fn all() -> impl Iterator<Item = Self> {
        (0..8).map(|bits| Self {
            is_swapped: bits & 1 != 0,
            is_reversed: [bits & 2 != 0, bits & 4 != 0],
        })
    }
}

/// Two sides that are one.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Shared {
    /// The side of the block that comes first.
    pub(crate) own: Side,
    /// The other.
    pub(crate) other: Side,
    /// From a place on `own` to that on `other`.
    pub(crate) turn: Turn,
}

/// The mesh.
#[derive(Clone, Debug, Default)]
pub(crate) struct Mesh {
    /// The blocks, in the order of the dictionary.
    pub(crate) blocks: Vec<MeshBlock>,
    /// The sides between two blocks.
    pub(crate) shared: Vec<Shared>,
    /// The sides of one block, with their corners in the model.
    pub(crate) outer: Vec<(Side, [VertexId; 4])>,
    /// The names of surfaces that something is projected onto and that are not known.
    pub(crate) unknown_surfaces: BTreeSet<String>,
}

/// What the mesh is made from.
struct Maker<'a> {
    model: &'a BlockMeshModel,
    surfaces: &'a Surfaces,
    metres_per_unit: f64,
    unknown: BTreeSet<String>,
}

impl<'a> Maker<'a> {
    /// The surfaces called `names`; none, and the names noted, if one is not known.
    fn surfaces(&mut self, names: &[String]) -> Vec<&'a Surface> {
        let known = |name: &String| self.surfaces.get(name).map(Arc::as_ref);
        let found: Option<Vec<&Surface>> = names.iter().map(known).collect();
        found.unwrap_or_else(|| {
            let missing = names.iter().filter(|name| known(name).is_none());
            self.unknown.extend(missing.cloned());
            Vec::new()
        })
    }

    /// Where blockMesh has the point `id`.
    fn corner(&mut self, id: VertexId) -> Option<DVec3> {
        let vertex = self.model.vertex(id)?;
        let surfaces = self.surfaces(&vertex.projection_geometry);
        Some(if surfaces.is_empty() {
            vertex.world_position
        } else {
            project_point(&surfaces, vertex.world_position)
        })
    }

    /// The divided edges of `block`, whose corners are at `corners`.
    fn edges(&mut self, block: &Block, corners: &[DVec3; 8]) -> Edges {
        let mut has_curves = false;
        let mut divided = Vec::with_capacity(12);
        for (e, ends) in HEX_EDGE_CORNERS.into_iter().enumerate() {
            let entry = block.grading.entry_for_edge(e);
            let n = block.cells[e / 4] as usize;
            let [a, b] = ends.map(|c| block.vertices[c]);
            let ends = ends.map(|c| corners[c]);
            let line = (a != b)
                .then(|| self.model.find_line_between(a, b))
                .flatten()
                .and_then(|id| self.model.line(id))
                .filter(|line| line.shape != LineShape::Straight);
            let Some(line) = line else {
                let shares = shares(entry, n);
                let points = points_at(ends, &LineShape::Straight, &shares, &[], 1.0);
                divided.push((points, shares));
                continue;
            };
            has_curves = true;
            let surfaces = match &line.shape {
                LineShape::Project(names) | LineShape::ProjectCurve(names) => self.surfaces(names),
                _ => Vec::new(),
            };
            let unit = self.metres_per_unit;
            if line.start == a {
                let shares = shares(entry, n);
                let points = points_at(ends, &line.shape, &shares, &surfaces, unit);
                divided.push((points, shares));
            } else {
                // Divided from its own start, and turned round.
                let mut shares = shares(&entry.reversed(), n);
                let ends = [ends[1], ends[0]];
                let mut points = points_at(ends, &line.shape, &shares, &surfaces, unit);
                points.reverse();
                shares.reverse();
                for share in &mut shares {
                    *share = 1.0 - *share;
                }
                divided.push((points, shares));
            }
        }
        let mut divided = divided.into_iter();
        let mut all: [(Vec<DVec3>, Vec<f64>); 12] =
            std::array::from_fn(|_| divided.next().unwrap_or_default());
        Edges {
            points: std::array::from_fn(|e| std::mem::take(&mut all[e].0)),
            shares: std::array::from_fn(|e| std::mem::take(&mut all[e].1)),
            has_curves,
        }
    }

    /// The points of `block`, or `None` if one of its corners is not in the model.
    fn block(&mut self, id: BlockId, block: &Block) -> Option<MeshBlock> {
        let mut corners = [DVec3::ZERO; 8];
        for (corner, vertex) in corners.iter_mut().zip(&block.vertices) {
            *corner = self.corner(*vertex)?;
        }
        let grid = Grid {
            n: block.cells.map(|n| n as usize),
        };
        let edges = self.edges(block, &corners);
        let mut points = blended_points(grid, &corners, &edges);
        let mut sides = [SideShape::Blended; 6];
        for (side, points) in hex_face_loops(&block.vertices).iter().enumerate() {
            let face = self.model.find_face_by_loop(points);
            let Some(face) = face.and_then(|id| self.model.face(id)) else {
                continue;
            };
            sides[side] = match &face.kind {
                FaceKind::Plain => SideShape::Blended,
                FaceKind::Project(name) => {
                    let surfaces = self.surfaces(std::slice::from_ref(name));
                    (surfaces.first()).map_or(SideShape::Blended, |s| SideShape::Projected(s))
                }
                FaceKind::Sweep(fraction) => SideShape::Swept {
                    fraction: *fraction,
                    is_transposed: is_swept_across(face, side, &block.vertices),
                },
            };
        }
        correct_toward_sides(grid, &mut points, &edges, &sides, self.metres_per_unit);
        let (low, high) = bounds(&corners);
        let same_point = (SAME_POINT_SHARE * (high - low)).length_squared();
        let mut made = MeshBlock {
            id,
            grid,
            points,
            same_point: Some(same_point),
        };
        if !made.has_points_in_one_place(same_point) {
            made.same_point = None;
        }
        Some(made)
    }
}

/// True if the rows that `face`, side `side` of a block with the corners `corners`, is swept
/// along run along its second direction: its order of points says so.
fn is_swept_across(face: &Face, side: usize, corners: &[VertexId; 8]) -> bool {
    let anchor = HEX_EDGE_CORNERS[ANCHOR_EDGES[side]].map(|c| corners[c]);
    let points = &face.vertices;
    let n = points.len();
    let edge = (0..n).find(|i| {
        let edge = [points[*i], points[(i + 1) % n]];
        edge == anchor || edge == [anchor[1], anchor[0]]
    });
    edge.is_some_and(|i| i % 2 == 1)
}

/// True if blockMesh finds the faces `a` and `b`, which have the same points, to be one
/// (`face::compare`). It looks for the first point of `a` in `b` and goes round from there, one
/// way and the other. In a face with a point twice that can be the wrong one of the two: such
/// blocks then lie side by side without being joined.
fn is_found_same(a: [VertexId; 4], b: [VertexId; 4]) -> bool {
    let start = b.iter().position(|id| *id == a[0]);
    start.is_some_and(|start| {
        (1..4).all(|k| a[k] == b[(start + k) % 4]) || (1..4).all(|k| a[k] == b[(start + 4 - k) % 4])
    })
}

/// The smallest box around `points`.
fn bounds(points: &[DVec3]) -> (DVec3, DVec3) {
    points.iter().fold(
        (DVec3::INFINITY, DVec3::NEG_INFINITY),
        |(low, high), point| (low.min(*point), high.max(*point)),
    )
}

impl MeshBlock {
    /// True if two neighbouring points on a side are nearer than the root of `limit`.
    fn has_points_in_one_place(&self, limit: f64) -> bool {
        (0..6).any(|side| {
            let [na, nb] = Grid::along(side).map(|d| self.grid.n[d]);
            let at = |place| self.points[self.grid.at(self.grid.on_side(side, place, false))];
            (0..=nb).any(|b| {
                (0..=na).any(|a| {
                    let here = at([a, b]);
                    (a < na && here.distance_squared(at([a + 1, b])) < limit)
                        || (b < nb && here.distance_squared(at([a, b + 1])) < limit)
                })
            })
        })
    }

    /// The four corners of a cell's face with the lowest place `place` across `axis`, in the
    /// order whose normal points along `axis`.
    pub(crate) fn face_points(&self, axis: usize, [i, j, k]: [usize; 3]) -> [DVec3; 4] {
        let at = |place| self.points[self.grid.at(place)];
        match axis {
            0 => [
                at([i, j, k]),
                at([i, j + 1, k]),
                at([i, j + 1, k + 1]),
                at([i, j, k + 1]),
            ],
            1 => [
                at([i, j, k]),
                at([i, j, k + 1]),
                at([i + 1, j, k + 1]),
                at([i + 1, j, k]),
            ],
            _ => [
                at([i, j, k]),
                at([i + 1, j, k]),
                at([i + 1, j + 1, k]),
                at([i, j + 1, k]),
            ],
        }
    }

    /// The eight corners of the cell `(i, j, k)`, in the order of a block's.
    pub(crate) fn cell_corners(&self, [i, j, k]: [usize; 3]) -> [DVec3; 8] {
        let mut corners = [DVec3::ZERO; 8];
        for (x, by_y) in CORNER_AT.iter().enumerate() {
            for (y, by_z) in by_y.iter().enumerate() {
                for (z, corner) in by_z.iter().enumerate() {
                    corners[*corner] = self.points[self.grid.at([i + x, j + y, k + z])];
                }
            }
        }
        corners
    }
}

impl Mesh {
    /// The mesh of `model`, the lengths of which are `metres_per_unit` for one unit of its
    /// dictionary.
    pub(crate) fn of(
        model: &BlockMeshModel,
        surfaces: &Surfaces,
        metres_per_unit: f64,
        is_cancelled: &AtomicBool,
    ) -> Result<Self, QualityError> {
        let mut maker = Maker {
            model,
            surfaces,
            metres_per_unit,
            unknown: BTreeSet::new(),
        };
        let mut mesh = Mesh::default();
        let mut corners = Vec::new();
        for (id, block) in model.iter_blocks() {
            if is_cancelled.load(Ordering::Relaxed) {
                return Err(QualityError::Cancelled);
            }
            let made = maker.block(id, block);
            mesh.blocks.push(made.ok_or(QualityError::Incomplete(id))?);
            corners.push(block.vertices);
        }
        mesh.unknown_surfaces = maker.unknown;
        mesh.pair_sides(&corners)?;
        mesh.make_shared_points_one();
        Ok(mesh)
    }

    /// Finds the sides that two blocks share: those with the same corners in the model.
    fn pair_sides(&mut self, corners: &[[VertexId; 8]]) -> Result<(), QualityError> {
        let mut first: BTreeMap<Vec<VertexId>, Vec<Side>> = BTreeMap::new();
        let corners_of = |(block, side): Side| -> [VertexId; 4] {
            // In the order (0 0), (1 0), (1 1), (0 1) of the side's own directions.
            let axis = side / 2;
            let [a, b] = Grid::along(side);
            [[0, 0], [1, 0], [1, 1], [0, 1]].map(|place| {
                let mut at = [side % 2; 3];
                (at[a], at[b]) = (place[0], place[1]);
                at[axis] = side % 2;
                corners[block][CORNER_AT[at[0]][at[1]][at[2]]]
            })
        };
        for (block, own) in corners.iter().enumerate() {
            for (side, points) in HEX_FACE_CORNERS.into_iter().enumerate() {
                let key: BTreeSet<VertexId> = points.iter().map(|c| own[*c]).collect();
                if key.len() > 2 {
                    let key = key.into_iter().collect();
                    first.entry(key).or_default().push((block, side));
                }
            }
        }
        for sides in first.into_values() {
            for pair in sides.chunks(2) {
                let [own, other] = pair else {
                    self.outer.push((pair[0], corners_of(pair[0])));
                    continue;
                };
                let faces = [other, own].map(|(b, s)| HEX_FACE_CORNERS[*s].map(|c| corners[*b][c]));
                if !is_found_same(faces[0], faces[1]) {
                    self.outer
                        .extend([own, other].map(|side| (*side, corners_of(*side))));
                    continue;
                }
                let turn = self.turn_between(*own, *other, [corners_of(*own), corners_of(*other)]);
                let blocks = [own, other].map(|(block, _)| self.blocks[*block].id);
                self.shared.push(Shared {
                    own: *own,
                    other: *other,
                    turn: turn.ok_or(QualityError::CellsDisagree(blocks))?,
                });
            }
        }
        Ok(())
    }

    /// How the side `other` lies on the side `own`, their corners being `corners`; `None` if
    /// they have other numbers of cells.
    fn turn_between(&self, own: Side, other: Side, corners: [[VertexId; 4]; 2]) -> Option<Turn> {
        let n = |(block, side): Side| Grid::along(side).map(|d| self.blocks[block].grid.n[d]);
        let (n_own, n_other) = (n(own), n(other));
        let unit = [[0, 0], [1, 0], [1, 1], [0, 1]];
        let distance = |turn: &Turn| {
            let ends = unit.map(|[a, b]| {
                let place = [a * n_own[0], b * n_own[1]];
                let there = turn.apply(place, n_other);
                self.point(own, place).distance(self.point(other, there))
            });
            // The middle tells sides with two corners in one place apart.
            let place = n_own.map(|n| n / 2);
            let middle = self.point(own, place);
            let there = self.point(other, turn.apply(place, n_other));
            ends.iter().sum::<f64>() + middle.distance(there)
        };
        Turn::all()
            .filter(|turn| {
                let swapped = [n_own[1], n_own[0]];
                (if turn.is_swapped { swapped } else { n_own }) == n_other
                    && unit.iter().zip(corners[0]).all(|(place, id)| {
                        let there = turn.apply(*place, [1, 1]);
                        let at = unit.iter().position(|p| *p == there);
                        at.is_some_and(|at| corners[1][at] == id)
                    })
            })
            .min_by(|a, b| distance(a).total_cmp(&distance(b)))
    }

    /// The point `place` of a side.
    pub(crate) fn point(&self, (block, side): Side, place: [usize; 2]) -> DVec3 {
        let block = &self.blocks[block];
        block.points[block.grid.at(block.grid.on_side(side, place, false))]
    }

    /// Gives points that blocks share the place that the last of the blocks has them in, as
    /// blockMesh does: they differ in the last digits, on projected sides by more.
    fn make_shared_points_one(&mut self) {
        // Which block each point of a side has its place from.
        let mut from: BTreeMap<(usize, usize), usize> = BTreeMap::new();
        let mut has_changed = true;
        while has_changed {
            has_changed = false;
            for i in 0..self.shared.len() {
                let Shared { own, other, turn } = self.shared[i];
                let grids = [own, other].map(|(block, _)| self.blocks[block].grid);
                let n_own = Grid::along(own.1).map(|d| grids[0].n[d]);
                let n_other = Grid::along(other.1).map(|d| grids[1].n[d]);
                for b in 0..=n_own[1] {
                    for a in 0..=n_own[0] {
                        let there = turn.apply([a, b], n_other);
                        let here = grids[0].at(grids[0].on_side(own.1, [a, b], false));
                        let there = grids[1].at(grids[1].on_side(other.1, there, false));
                        let (here, there) = ((own.0, here), (other.0, there));
                        let source = |at: (usize, usize)| from.get(&at).copied().unwrap_or(at.0);
                        let (own_from, other_from) = (source(here), source(there));
                        if own_from == other_from {
                            continue;
                        }
                        let (to, of) = if own_from < other_from {
                            (here, there)
                        } else {
                            (there, here)
                        };
                        self.blocks[to.0].points[to.1] = self.blocks[of.0].points[of.1];
                        from.insert(to, own_from.max(other_from));
                        has_changed = true;
                    }
                }
            }
        }
    }
}

impl Mesh {
    /// The face at `place` of a side, seen from the cell on it, and its corners.
    pub(crate) fn side_face(
        &self,
        (block, side): Side,
        place: [usize; 2],
    ) -> (FaceShape, [DVec3; 4]) {
        let block = &self.blocks[block];
        let points = block.face_points(side / 2, block.grid.on_side(side, place, false));
        let shape = FaceShape::of(&points, block.same_point);
        (if side % 2 == 1 { shape } else { shape.turned() }, points)
    }

    /// The place in its block's list of the cell at `place` of a side.
    pub(crate) fn cell_on_side(&self, (block, side): Side, place: [usize; 2]) -> usize {
        let grid = self.blocks[block].grid;
        grid.cell_at(grid.on_side(side, place, true))
    }
}
