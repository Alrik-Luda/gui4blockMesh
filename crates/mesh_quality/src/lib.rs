//! The cells blockMesh would make of a model, and how good they are.
//!
//! [`mesh_quality`] works out every point of the mesh as OpenFOAM 14's `blockMesh` does
//! (gradings, curved and projected edges, projected faces, collapsed blocks) and from them the
//! values OpenFOAM 14's `checkMesh` reports: non-orthogonality, skewness, aspect ratio,
//! volumes and wrongly oriented faces, across the faces between blocks and across cyclic
//! patches too. It shows a mesh to be poor before it is made.
//!
//! Cyclic faces are taken as opposite each other where the transform of the patches brings
//! them together. Where it does not, since the two sides do not match, checkMesh compares other
//! faces, and its values differ; such a pair is an error of its own.
//!
//! What it does not know is what happens to a mesh after blockMesh has made its blocks:
//! patches named in `mergePatchPairs` count as the boundary they are before they are merged
//! ([`MeshQuality::has_unmerged_patches`]), and non-conformal couples are not made.
//!
//! # Examples
//!
//! ```
//! use std::sync::atomic::AtomicBool;
//! use mesh_model::BlockMeshModel;
//! use mesh_quality::{Limits, Surfaces, mesh_quality};
//!
//! let model = BlockMeshModel::new();
//! let found = mesh_quality(&model, &Surfaces::new(), &Limits::default(), &AtomicBool::new(false));
//! assert_eq!(found.unwrap().summary.n_cells, 0);
//! ```
#![warn(missing_docs)]

mod block;
mod couples;
mod division;
mod face;
mod foam;
mod mesh;
mod sweep;
mod swept;
mod tally;

use std::collections::BTreeMap;
use std::sync::Arc;
use std::sync::atomic::AtomicBool;

use dialects::openfoam14::metres_per_dictionary_unit;
use geometry::Surface;
use glam::DVec3;
use mesh_model::{BlockId, BlockMeshModel};

use crate::mesh::Mesh;

/// The surfaces of the case, in metres, by the names projections call them.
pub type Surfaces = BTreeMap<String, Arc<Surface>>;

/// What is worked out, and what is found to be poor.
#[derive(Clone, Debug, PartialEq)]
pub struct Limits {
    /// The most cells that are looked at; more give [`QualityError::TooManyCells`].
    pub max_cells: u64,
    /// Above this angle in degrees a face is severely non-orthogonal (checkMesh: 70).
    pub non_orthogonality: f64,
    /// Above this skewness a face is too skew (checkMesh: 4).
    pub skewness: f64,
    /// Above this aspect ratio a cell is too long (checkMesh: 1000).
    pub aspect_ratio: f64,
    /// The most cells listed for each measure, the worst first.
    pub max_worst: usize,
}

impl Default for Limits {
    /// checkMesh's limits, 5 million cells and the 100 worst.
    fn default() -> Self {
        Self {
            max_cells: 5_000_000,
            non_orthogonality: 70.0,
            skewness: 4.0,
            aspect_ratio: 1000.0,
            max_worst: 100,
        }
    }
}

/// Why there is no result.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum QualityError {
    /// The mesh has more cells than [`Limits::max_cells`]; how many.
    TooManyCells(u64),
    /// The two blocks have other numbers of cells on the face they share: blockMesh stops.
    CellsDisagree([BlockId; 2]),
    /// The block has a corner the model does not have, or a direction without cells.
    Incomplete(BlockId),
    /// It was told to stop.
    Cancelled,
}

/// The values of the whole mesh, as checkMesh reports them.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Summary {
    /// The number of cells.
    pub n_cells: u64,
    /// The number of faces between two cells, coupled ones not counted.
    pub n_inner_faces: u64,
    /// The largest angle, in degrees, between a face's normal and the line between the centres
    /// of its two cells; 0 if no face lies between two cells.
    pub max_non_orthogonality: f64,
    /// Its average, taken as checkMesh takes it (from the mean of the cosines).
    pub average_non_orthogonality: f64,
    /// Faces above the limit, those above 90 degrees not counted.
    pub n_severely_non_orthogonal: u64,
    /// Faces above 90 degrees, which checkMesh counts as errors.
    pub n_non_orthogonality_errors: u64,
    /// The largest skewness of a face.
    pub max_skewness: f64,
    /// Faces above the limit.
    pub n_skew: u64,
    /// The largest aspect ratio of a cell.
    pub max_aspect_ratio: f64,
    /// Cells above the limit.
    pub n_long: u64,
    /// The smallest volume of a cell, in cubic metres.
    pub min_volume: f64,
    /// The largest.
    pub max_volume: f64,
    /// The volume of the mesh.
    pub total_volume: f64,
    /// Cells without volume, or turned inside out.
    pub n_negative_volumes: u64,
    /// The smallest area of a face, in square metres.
    pub min_face_area: f64,
    /// The largest.
    pub max_face_area: f64,
    /// Faces that point the wrong way as seen from one of their cells ("face pyramids").
    pub n_wrongly_oriented: u64,
}

/// The worst values of one block: of its cells and all their faces.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BlockQuality {
    /// The block.
    pub block: BlockId,
    /// Its cells.
    pub n_cells: u64,
    /// As [`Summary::max_non_orthogonality`].
    pub max_non_orthogonality: f64,
    /// As [`Summary::max_skewness`].
    pub max_skewness: f64,
    /// As [`Summary::max_aspect_ratio`].
    pub max_aspect_ratio: f64,
    /// As [`Summary::min_volume`].
    pub min_volume: f64,
}

/// What a cell is found poor for.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Measure {
    /// The angle at its worst face, in degrees.
    NonOrthogonality,
    /// The skewness of its worst face.
    Skewness,
    /// Its aspect ratio.
    AspectRatio,
    /// Its volume, which is not above zero, in cubic metres.
    Volume,
}

/// A cell that is worse than a limit.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WorstCell {
    /// What for.
    pub measure: Measure,
    /// The value.
    pub value: f64,
    /// Its block.
    pub block: BlockId,
    /// Its place along the block's three directions, from 0.
    pub cell: [u32; 3],
    /// Its centre.
    pub centre: DVec3,
    /// Its corners, in the order of a block's.
    pub corners: [DVec3; 8],
}

/// What [`mesh_quality`] finds.
#[derive(Clone, Debug, PartialEq)]
pub struct MeshQuality {
    /// The values of the whole mesh.
    pub summary: Summary,
    /// Those of each block, in the order of the dictionary.
    pub blocks: Vec<BlockQuality>,
    /// The cells beyond a limit: for each measure the worst, the very worst first.
    pub worst: Vec<WorstCell>,
    /// Geometry that something is projected onto and that is not among the surfaces given: the
    /// points are taken where they are written, so the values are those of another mesh.
    pub unknown_surfaces: Vec<String>,
    /// True if the dictionary merges patches afterwards, which is not taken into account.
    pub has_unmerged_patches: bool,
}

/// The number of cells `model` has.
pub fn number_of_cells(model: &BlockMeshModel) -> u64 {
    (model.iter_blocks())
        .map(|(_, block)| block.n_cells())
        .fold(0, u64::saturating_add)
}

/// The quality of the mesh blockMesh would make of `model`, whose projections lead onto
/// `surfaces`. Setting `is_cancelled` ends it early.
///
/// It takes the longer the more cells there are, about 0.7 seconds of one core for a million,
/// and shares the work among the cores. It needs nothing but its arguments, so it can run
/// on a thread of its own.
///
/// # Errors
/// [`QualityError`] if there is no such mesh, or it is too large.
pub fn mesh_quality(
    model: &BlockMeshModel,
    surfaces: &Surfaces,
    limits: &Limits,
    is_cancelled: &AtomicBool,
) -> Result<MeshQuality, QualityError> {
    let mesh = checked_mesh(model, surfaces, limits, is_cancelled)?;
    let boundary = couples::Boundary::of(model, &mesh);
    let mut tally = sweep::all_cells(&mesh, &boundary, limits, is_cancelled)?;
    Ok(MeshQuality {
        summary: tally.summary(),
        worst: tally.worst_cells(&mesh),
        blocks: tally.blocks(&mesh),
        unknown_surfaces: mesh.unknown_surfaces.into_iter().collect(),
        has_unmerged_patches: !model.settings().merge_patch_pairs.is_empty(),
    })
}

/// The points of the cells of one block.
#[derive(Clone, Debug, PartialEq)]
pub struct BlockPoints {
    /// The block.
    pub block: BlockId,
    /// Its cells along the three directions, one point fewer than there are along each.
    pub n_cells: [usize; 3],
    /// The points in metres, first along the first direction, then the second, then the third.
    pub points: Vec<DVec3>,
}

/// The points of every block of `model` as blockMesh would make them.
///
/// # Errors
/// As [`mesh_quality`].
pub fn block_points(
    model: &BlockMeshModel,
    surfaces: &Surfaces,
    limits: &Limits,
    is_cancelled: &AtomicBool,
) -> Result<Vec<BlockPoints>, QualityError> {
    let mesh = checked_mesh(model, surfaces, limits, is_cancelled)?;
    Ok((mesh.blocks.into_iter())
        .map(|block| BlockPoints {
            block: block.id,
            n_cells: block.grid.n,
            points: block.points,
        })
        .collect())
}

/// The mesh, if it is not too large.
fn checked_mesh(
    model: &BlockMeshModel,
    surfaces: &Surfaces,
    limits: &Limits,
    is_cancelled: &AtomicBool,
) -> Result<Mesh, QualityError> {
    let n_cells = number_of_cells(model);
    if n_cells > limits.max_cells {
        return Err(QualityError::TooManyCells(n_cells));
    }
    let empty = (model.iter_blocks()).find(|(_, block)| block.cells.contains(&0));
    if let Some((id, _)) = empty {
        return Err(QualityError::Incomplete(id));
    }
    let metres_per_unit = metres_per_dictionary_unit(&model.settings().scaling);
    Mesh::of(model, surfaces, metres_per_unit, is_cancelled)
}
