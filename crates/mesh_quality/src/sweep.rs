//! Goes through every cell and every face of a mesh once, layer by layer, so that only the
//! faces of a layer are kept.

use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

use glam::DVec3;

use crate::block::Grid;
use crate::couples::{Boundary, Couple, carry};
use crate::face::FaceShape;
use crate::foam::{ROOT_V_SMALL, V_GREAT, V_SMALL};
use crate::mesh::{Mesh, MeshBlock, Shared, Side};
use crate::tally::Tally;
use crate::{Limits, QualityError};

/// The cells a thread takes at a time, as whole layers of a block.
const CELLS_AT_ONCE: usize = 1 << 16;

/// Some layers of a block, from the first to the one before `end`.
#[derive(Clone, Copy, Debug)]
struct Slice {
    /// The place of the block in the mesh.
    block: usize,
    start: usize,
    end: usize,
}

/// The layers of all blocks of `mesh`, in order.
fn slices_of(mesh: &Mesh) -> Vec<Slice> {
    let mut slices = Vec::new();
    for (at, block) in mesh.blocks.iter().enumerate() {
        let [nx, ny, nz] = block.grid.n;
        let layers = (CELLS_AT_ONCE / (nx * ny)).max(1);
        slices.extend((0..nz).step_by(layers).map(|start| Slice {
            block: at,
            start,
            end: (start + layers).min(nz),
        }));
    }
    slices
}

/// Goes through all cells of `mesh`, on every core of the processor.
pub(crate) fn all_cells(
    mesh: &Mesh,
    boundary: &Boundary,
    limits: &Limits,
    is_cancelled: &AtomicBool,
) -> Result<Tally, QualityError> {
    let slices = slices_of(mesh);
    let n_threads = std::thread::available_parallelism()
        .map_or(1, usize::from)
        .min(slices.len().max(1));
    let next = AtomicUsize::new(0);
    let work = || {
        let mut tally = Tally::new(mesh.blocks.len(), limits);
        let mut centres = Vec::new();
        loop {
            let at = next.fetch_add(1, Ordering::Relaxed);
            let Some(slice) = slices.get(at) else {
                return Some((tally, centres));
            };
            let mut sweep = Sweep::new(mesh, *slice, boundary.is_solved);
            for k in slice.start..slice.end {
                if is_cancelled.load(Ordering::Relaxed) {
                    return None;
                }
                sweep.layer(k, &mut tally);
            }
            centres.push((at, sweep.centres));
        }
    };
    let parts: Vec<Option<Part>> = std::thread::scope(|scope| {
        let others: Vec<_> = (1..n_threads).map(|_| scope.spawn(work)).collect();
        let own = work();
        // A thread that fails gives nothing, as one that was told to stop.
        (others.into_iter())
            .map(|thread| thread.join().ok().flatten())
            .chain([own])
            .collect()
    });
    let mut tally = Tally::new(mesh.blocks.len(), limits);
    let mut by_slice = vec![Vec::new(); slices.len()];
    for part in parts {
        let (more, own) = part.ok_or(QualityError::Cancelled)?;
        tally.add(more);
        for (slice, own) in own {
            by_slice[slice] = own;
        }
    }
    let mut centres = vec![Vec::new(); mesh.blocks.len()];
    for (slice, own) in slices.iter().zip(by_slice) {
        centres[slice.block].extend(own);
    }
    let between = Between {
        mesh,
        centres: &centres,
    };
    for slice in slices.iter().filter(|slice| slice.start > 0) {
        between.layers(slice.block, slice.start, &mut tally);
    }
    between.shared_sides(&mesh.shared, &mut tally);
    between.boundary(&boundary.plain, &mut tally);
    between.couples(&boundary.couples, &mut tally);
    Ok(tally)
}

/// What a thread finds: its tally, and the centres of the cells of each slice it took.
type Part = (Tally, Vec<(usize, Vec<DVec3>)>);

/// The way through the cells of a slice.
struct Sweep<'a> {
    block: &'a MeshBlock,
    /// The place of the block in the mesh.
    at: usize,
    is_solved: [bool; 3],
    /// The first layer of the slice.
    start: usize,
    /// The centres of the cells gone through.
    centres: Vec<DVec3>,
    /// The faces across the first direction in the layer, with those at both ends.
    across_i: Vec<FaceShape>,
    /// Those across the second.
    across_j: Vec<FaceShape>,
    /// Those below the layer.
    below: Vec<FaceShape>,
    /// Those above it.
    above: Vec<FaceShape>,
}

impl<'a> Sweep<'a> {
    fn new(mesh: &'a Mesh, slice: Slice, is_solved: [bool; 3]) -> Self {
        let block = &mesh.blocks[slice.block];
        let [nx, ny, _] = block.grid.n;
        let mut sweep = Self {
            block,
            at: slice.block,
            is_solved,
            start: slice.start,
            centres: Vec::with_capacity(nx * ny * (slice.end - slice.start)),
            across_i: Vec::new(),
            across_j: Vec::new(),
            below: Vec::new(),
            above: Vec::new(),
        };
        sweep.above = sweep.faces(2, slice.start);
        sweep
    }

    /// The faces across `axis` of layer `k`.
    fn faces(&self, axis: usize, k: usize) -> Vec<FaceShape> {
        let [nx, ny, _] = self.block.grid.n;
        let (n_i, n_j) = match axis {
            0 => (nx + 1, ny),
            1 => (nx, ny + 1),
            _ => (nx, ny),
        };
        let mut faces = Vec::with_capacity(n_i * n_j);
        for j in 0..n_j {
            for i in 0..n_i {
                let points = self.block.face_points(axis, [i, j, k]);
                faces.push(FaceShape::of(&points, self.block.same_point));
            }
        }
        faces
    }

    /// Goes through layer `k`, the one after the last.
    fn layer(&mut self, k: usize, tally: &mut Tally) {
        let [nx, ny, _] = self.block.grid.n;
        self.across_i = self.faces(0, k);
        self.across_j = self.faces(1, k);
        self.below = std::mem::take(&mut self.above);
        self.above = self.faces(2, k + 1);
        for j in 0..ny {
            for i in 0..nx {
                let faces = [
                    self.across_i[i + (nx + 1) * j],
                    self.across_i[i + 1 + (nx + 1) * j],
                    self.across_j[i + nx * j],
                    self.across_j[i + nx * (j + 1)],
                    self.below[i + nx * j],
                    self.above[i + nx * j],
                ];
                let cell = CellShape::of(&faces);
                let at = (self.at, self.block.grid.cell_at([i, j, k]));
                tally.take_cell(at, cell.volume, cell.aspect_ratio(self.is_solved));
                self.centres.push(cell.centre);
            }
        }
        for j in 0..ny {
            for i in 0..nx {
                if i > 0 {
                    self.inner_face(0, [i, j, k], &self.across_i[i + (nx + 1) * j], tally);
                }
                if j > 0 {
                    self.inner_face(1, [i, j, k], &self.across_j[i + nx * j], tally);
                }
                if k > self.start {
                    self.inner_face(2, [i, j, k], &self.below[i + nx * j], tally);
                }
            }
        }
    }

    /// The face across `axis` below the cell `place`, between it and the one before.
    fn inner_face(&self, axis: usize, place: [usize; 3], face: &FaceShape, tally: &mut Tally) {
        if !face.exists {
            return;
        }
        let mut before = place;
        before[axis] -= 1;
        let cells = [before, place].map(|p| self.block.grid.cell_at(p));
        let first = self.block.grid.cell_at([0, 0, self.start]);
        let centres = cells.map(|cell| self.centres[cell - first]);
        let points = self.block.face_points(axis, place);
        let cells = cells.map(|cell| (self.at, cell));
        between_cells(face, &points, cells, centres, tally);
    }
}

/// Takes the values of `face` between two `cells` with these centres.
fn between_cells(
    face: &FaceShape,
    points: &[DVec3; 4],
    cells: [(usize, usize); 2],
    [own, other]: [DVec3; 2],
    tally: &mut Tally,
) {
    tally.take_cosine(&cells, face.orthogonality(own, other), true);
    tally.take_skewness(&cells, face.skewness(points, own, other), true);
    let pyramids = [face.pyramid(own), face.turned().pyramid(other)];
    tally.take_face(face.area.length(), &pyramids);
}

/// What checkMesh works out for a cell.
struct CellShape {
    centre: DVec3,
    volume: f64,
    /// The areas of its faces as seen along each direction, added up.
    areas: DVec3,
}

impl CellShape {
    /// The cell with these faces: the low and the high one of each direction, their normals
    /// along it (`primitiveMesh::makeCellCentresAndVols`).
    fn of(faces: &[FaceShape; 6]) -> Self {
        let (mut middle, mut n) = (DVec3::ZERO, 0.0);
        let mut areas = DVec3::ZERO;
        for face in faces.iter().filter(|face| face.exists) {
            middle += face.centre;
            n += 1.0;
            areas += face.area.abs();
        }
        middle /= n;
        let (mut volume, mut centre) = (0.0, DVec3::ZERO);
        for (side, face) in faces.iter().enumerate().filter(|(_, face)| face.exists) {
            let towards = face.area.dot(face.centre - middle);
            let own = if side % 2 == 1 { towards } else { -towards };
            volume += own;
            centre += own * (0.75 * face.centre + 0.25 * middle);
        }
        Self {
            centre: if volume.abs() > V_SMALL {
                centre / volume
            } else {
                middle
            },
            volume: volume / 3.0,
            areas,
        }
    }

    /// `meshCheck::cellClosedness`: the largest by the smallest of the areas in the solved
    /// directions, and in 3D at least the area of a cube of its volume by its own.
    fn aspect_ratio(&self, is_solved: [bool; 3]) -> f64 {
        let (mut least, mut most) = (V_GREAT, -V_GREAT);
        for (d, _) in is_solved.iter().enumerate().filter(|(_, is)| **is) {
            least = least.min(self.areas[d]);
            most = most.max(self.areas[d]);
        }
        let ratio = most / (least + ROOT_V_SMALL);
        if is_solved != [true; 3] {
            return ratio;
        }
        let side = self.volume.max(ROOT_V_SMALL).cbrt();
        ratio.max(self.areas.element_sum() / (6.0 * side * side))
    }
}

/// The faces between blocks and at the boundary, once the centres of all cells are known.
struct Between<'a> {
    mesh: &'a Mesh,
    centres: &'a [Vec<DVec3>],
}

impl Between<'_> {
    /// The cell on a side and its centre.
    fn cell(&self, side: Side, place: [usize; 2]) -> ((usize, usize), DVec3) {
        let cell = self.mesh.cell_on_side(side, place);
        ((side.0, cell), self.centres[side.0][cell])
    }

    /// The places of the faces on a side, and the number of them along both directions.
    fn places(&self, (block, side): Side) -> (impl Iterator<Item = [usize; 2]>, [usize; 2]) {
        let n = Grid::along(side).map(|d| self.mesh.blocks[block].grid.n[d]);
        let places = (0..n[1]).flat_map(move |b| (0..n[0]).map(move |a| [a, b]));
        (places, n)
    }

    /// The faces below layer `k` of a block, between two slices.
    fn layers(&self, block: usize, k: usize, tally: &mut Tally) {
        let own = &self.mesh.blocks[block];
        let [nx, ny, _] = own.grid.n;
        for (j, i) in (0..ny).flat_map(|j| (0..nx).map(move |i| (j, i))) {
            let points = own.face_points(2, [i, j, k]);
            let face = FaceShape::of(&points, own.same_point);
            if face.exists {
                let cells = [k - 1, k].map(|k| own.grid.cell_at([i, j, k]));
                let centres = cells.map(|cell| self.centres[block][cell]);
                let cells = cells.map(|cell| (block, cell));
                between_cells(&face, &points, cells, centres, tally);
            }
        }
    }

    fn shared_sides(&self, shared: &[Shared], tally: &mut Tally) {
        for Shared { own, other, turn } in shared {
            let (_, n_other) = self.places(*other);
            for place in self.places(*own).0 {
                let (face, points) = self.mesh.side_face(*own, place);
                if !face.exists {
                    continue;
                }
                let there = turn.apply(place, n_other.map(|n| n - 1));
                let (own, own_centre) = self.cell(*own, place);
                let (other, other_centre) = self.cell(*other, there);
                let centres = [own_centre, other_centre];
                between_cells(&face, &points, [own, other], centres, tally);
            }
        }
    }

    fn boundary(&self, sides: &[Side], tally: &mut Tally) {
        for side in sides {
            for place in self.places(*side).0 {
                let (face, points) = self.mesh.side_face(*side, place);
                if !face.exists {
                    continue;
                }
                let (cell, centre) = self.cell(*side, place);
                tally.take_skewness(&[cell], face.boundary_skewness(&points, centre), true);
                tally.take_face(face.area.length(), &[face.pyramid(centre)]);
            }
        }
    }

    fn couples(&self, couples: &[Couple], tally: &mut Tally) {
        for couple in couples {
            let back = couple.transform.inverse();
            for [first, second] in &couple.faces {
                let sides = [(first, second, &couple.transform), (second, first, &back)];
                for (i, (own, other, transform)) in sides.into_iter().enumerate() {
                    let (face, points) = self.mesh.side_face(own.side, own.place);
                    let (cell, centre) = self.cell(own.side, own.place);
                    let (_, other) = self.cell(other.side, other.place);
                    let other = carry(transform, other);
                    let is_first = i == 0;
                    tally.take_cosine(&[cell], face.orthogonality(centre, other), is_first);
                    let skewness = face.skewness(&points, centre, other);
                    tally.take_skewness(&[cell], skewness, is_first);
                    tally.take_face(face.area.length(), &[face.pyramid(centre)]);
                }
            }
        }
    }
}
