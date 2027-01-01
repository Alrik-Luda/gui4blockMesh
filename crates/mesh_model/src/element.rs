//! The element data stored in the model: points, lines, faces, blocks, patches and settings.

mod patch;
mod settings;

use glam::DVec3;
use serde::{Deserialize, Serialize};

pub use self::patch::{CoupleTransform, MappedCoupling, MappedOffset, Patch, PatchType};
pub use self::settings::{
    Bound, DefaultPatch, NonConformalCouple, NonConformalSetup, Scaling, Settings, Variable,
};
use crate::ids::VertexId;

/// A point in model space (metres).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Vertex {
    /// Position in metres.
    pub world_position: DVec3,
    /// Optional name usable in the dictionary (`name v0 ...`).
    pub name: Option<String>,
    /// Geometry names the point is projected onto (`project (...) (geometry)`); empty if none.
    pub projection_geometry: Vec<String>,
    /// True if the point was placed on purpose (typed or snapped) or pinned by the user:
    /// relations never move it, only the user does.
    #[serde(default)]
    pub is_anchored: bool,
}

impl Vertex {
    /// A plain, unnamed, unprojected, unanchored point.
    pub fn at(world_position: DVec3) -> Self {
        Self {
            world_position,
            name: None,
            projection_geometry: Vec::new(),
            is_anchored: false,
        }
    }
}

/// The curve a line follows between its end points.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum LineShape {
    /// Straight line (the blockMesh default).
    Straight,
    /// Circular arc through a third point.
    ArcThroughPoint(DVec3),
    /// Circular arc from a sector angle (degrees) and the circle axis.
    ArcAngleAxis {
        /// Sector angle in degrees.
        angle_deg: f64,
        /// Axis of the circle.
        axis: DVec3,
    },
    /// Catmull-Rom spline through interior points.
    Spline(Vec<DVec3>),
    /// Poly-line through interior points.
    PolyLine(Vec<DVec3>),
    /// B-spline through interior points.
    BSpline(Vec<DVec3>),
    /// Projection onto one surface, or the intersection of two.
    Project(Vec<String>),
    /// Curve projection (`projectCurve`).
    ProjectCurve(Vec<String>),
}

/// A line between two points.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Line {
    /// Start point.
    pub start: VertexId,
    /// End point.
    pub end: VertexId,
    /// Curve between them.
    pub shape: LineShape,
}

/// How a face is shaped beyond being planar.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum FaceKind {
    /// Ordinary face.
    Plain,
    /// Projected onto a geometry (`project (...) geometry`).
    Project(String),
    /// Swept (`sweep (...) rotationFraction`).
    Sweep(f64),
}

/// A face: an ordered loop of 3 or 4 points (3 means a collapsed quad).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Face {
    /// The loop, in order; the closing side runs from the last point back to the first.
    pub vertices: Vec<VertexId>,
    /// Shape of the face.
    pub kind: FaceKind,
}

/// One grading specification for a block direction or edge.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum GradingEntry {
    /// Single expansion ratio.
    Single(f64),
    /// Multi-grading segments.
    Multi(Vec<GradingSegment>),
}

impl GradingEntry {
    /// The same grading seen from the other end of the edge: segments in reverse order,
    /// each ratio inverted.
    pub fn reversed(&self) -> GradingEntry {
        match self {
            GradingEntry::Single(ratio) => GradingEntry::Single(1.0 / ratio),
            GradingEntry::Multi(segments) => GradingEntry::Multi(
                segments
                    .iter()
                    .rev()
                    .map(|s| GradingSegment {
                        fraction: s.fraction,
                        cells: s.cells,
                        expansion: 1.0 / s.expansion,
                    })
                    .collect(),
            ),
        }
    }

    /// True if both describe the same grading to a relative 1e-9 (so a ratio inverted twice
    /// still counts as the same).
    pub fn is_close_to(&self, other: &GradingEntry) -> bool {
        let close = |a: f64, b: f64| (a - b).abs() <= 1e-9 * a.abs().max(b.abs()).max(1.0);
        match (self, other) {
            (GradingEntry::Single(a), GradingEntry::Single(b)) => close(*a, *b),
            (GradingEntry::Multi(a), GradingEntry::Multi(b)) => {
                a.len() == b.len()
                    && a.iter().zip(b).all(|(x, y)| {
                        close(x.fraction, y.fraction)
                            && close(x.cells, y.cells)
                            && close(x.expansion, y.expansion)
                    })
            }
            _ => false,
        }
    }

    /// The entry as segments whose length and cell shares each add up to 1 (a single ratio
    /// is one segment). A multi-grading whose shares add up to nothing counts as uniform.
    pub fn normalised_segments(&self) -> Vec<GradingSegment> {
        let uniform = || {
            vec![GradingSegment {
                fraction: 1.0,
                cells: 1.0,
                expansion: 1.0,
            }]
        };
        match self {
            GradingEntry::Single(ratio) => vec![GradingSegment {
                fraction: 1.0,
                cells: 1.0,
                expansion: *ratio,
            }],
            GradingEntry::Multi(segments) => {
                let total_fraction: f64 = segments.iter().map(|s| s.fraction).sum();
                let total_cells: f64 = segments.iter().map(|s| s.cells).sum();
                if total_fraction <= 0.0 || total_cells <= 0.0 {
                    return uniform();
                }
                segments
                    .iter()
                    .map(|s| GradingSegment {
                        fraction: s.fraction / total_fraction,
                        cells: s.cells / total_cells,
                        expansion: s.expansion,
                    })
                    .collect()
            }
        }
    }

    /// How many of `n_cells` cells each segment gets, as blockMesh divides them: its share
    /// rounded half up, and whatever rounding leaves over or takes too many goes to the
    /// first segment with the largest share. A segment can get no cells at all.
    pub fn section_cells(&self, n_cells: u32) -> Vec<u32> {
        let segments = self.normalised_segments();
        let mut counts: Vec<i64> = segments
            .iter()
            .map(|s| (s.cells * f64::from(n_cells) + 0.5).floor() as i64)
            .collect();
        let total: i64 = counts.iter().sum();
        if total != i64::from(n_cells) {
            let largest = segments.iter().enumerate().fold(0, |best, (i, s)| {
                if s.cells > segments[best].cells {
                    i
                } else {
                    best
                }
            });
            counts[largest] += i64::from(n_cells) - total;
        }
        counts.into_iter().map(|c| c.max(0) as u32).collect()
    }

    /// The sizes of the `n_cells` cells along an edge of `length`, from its start, placed
    /// as blockMesh places them: each segment fills its share of the length with its cells,
    /// growing by its expansion ratio from the first to the last (a segment without cells
    /// adds none). More than [`MOST_CELLS_ALONG`] are taken for that many.
    pub fn cell_sizes(&self, length: f64, n_cells: u32) -> Vec<f64> {
        let n_cells = n_cells.min(MOST_CELLS_ALONG);
        let segments = self.normalised_segments();
        let mut sizes = Vec::with_capacity(n_cells as usize);
        for (segment, cells) in segments.iter().zip(self.section_cells(n_cells)) {
            if cells == 0 {
                continue;
            }
            let span = segment.fraction * length;
            let ratio = segment.expansion;
            if cells == 1 || ratio.is_nan() || ratio <= 0.0 || (ratio - 1.0).abs() < 1e-12 {
                sizes.extend(std::iter::repeat_n(span / f64::from(cells), cells as usize));
                continue;
            }
            let step = ratio.powf(1.0 / f64::from(cells - 1));
            let first = span * (step - 1.0) / (step.powi(cells as i32) - 1.0);
            sizes.extend((0..cells).map(|i| first * step.powi(i as i32)));
        }
        sizes
    }
}

/// The most cells along one direction of a block that the program works with: more in a file
/// are kept, and drawn and checked as if they were this many.
pub const MOST_CELLS_ALONG: u32 = 100_000;

/// One segment of a multi-grading: `(fraction cells expansion)`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct GradingSegment {
    /// Share of the block length.
    pub fraction: f64,
    /// Share of the cells.
    pub cells: f64,
    /// Expansion ratio.
    pub expansion: f64,
}

/// Block grading.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Grading {
    /// `simpleGrading`: one entry per block direction.
    Simple([GradingEntry; 3]),
    /// `edgeGrading`: one entry per block edge.
    Edge(Box<[GradingEntry; 12]>),
}

impl Grading {
    /// Uniform cells in all three directions.
    pub fn uniform() -> Self {
        Grading::Simple([
            GradingEntry::Single(1.0),
            GradingEntry::Single(1.0),
            GradingEntry::Single(1.0),
        ])
    }

    /// The entry of every block edge, in [`HEX_EDGE_CORNERS`](crate::HEX_EDGE_CORNERS) order.
    pub fn edge_entries(&self) -> [GradingEntry; 12] {
        std::array::from_fn(|edge| self.entry_for_edge(edge).clone())
    }

    /// The grading with these edge entries: `simpleGrading` when the four edges of each
    /// direction agree ([`GradingEntry::is_close_to`]), else `edgeGrading`.
    pub fn from_edge_entries(entries: [GradingEntry; 12]) -> Grading {
        let is_simple = (0..3).all(|d| {
            entries[d * 4 + 1..d * 4 + 4]
                .iter()
                .all(|e| e.is_close_to(&entries[d * 4]))
        });
        if is_simple {
            Grading::Simple(std::array::from_fn(|d| entries[d * 4].clone()))
        } else {
            Grading::Edge(Box::new(entries))
        }
    }

    /// The entry that applies to block edge `edge_index` (numbered as in
    /// [`HEX_EDGE_CORNERS`](crate::HEX_EDGE_CORNERS)): the direction's entry for
    /// `simpleGrading`, the edge's own for `edgeGrading`.
    pub fn entry_for_edge(&self, edge_index: usize) -> &GradingEntry {
        match self {
            Grading::Simple(entries) => &entries[edge_index / 4],
            Grading::Edge(entries) => &entries[edge_index],
        }
    }
}

/// A hexahedral block (volume), possibly collapsed.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Block {
    /// The eight corner points in blockMesh order; repeats mean a collapsed block.
    pub vertices: [VertexId; 8],
    /// Cell counts in the three block directions.
    pub cells: [u32; 3],
    /// Cell grading.
    pub grading: Grading,
    /// Optional cell-zone name.
    pub zone: Option<String>,
    /// Optional block name.
    pub name: Option<String>,
}

impl Block {
    /// How many cells it has.
    pub fn n_cells(&self) -> u64 {
        (self.cells.iter()).fold(1, |n, cells| n.saturating_mul(u64::from(*cells)))
    }
}

/// State of a face or block. An element exists only once it was closed, so there is no
/// "open" state; it is `Broken` when part of it was removed and not redrawn.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ElementState {
    /// All parts are present.
    Closed,
    /// A part is missing; the geometry is in an illegal intermediate state.
    Broken,
}

#[cfg(test)]
mod tests {
    use super::*;

    fn segments(list: &[(f64, f64, f64)]) -> GradingEntry {
        GradingEntry::Multi(
            list.iter()
                .map(|&(fraction, cells, expansion)| GradingSegment {
                    fraction,
                    cells,
                    expansion,
                })
                .collect(),
        )
    }

    #[test]
    fn sections_take_their_rounded_share_and_the_largest_takes_the_rest() {
        let three = segments(&[(0.2, 0.3, 4.0), (0.6, 0.4, 1.0), (0.2, 0.3, 0.25)]);
        assert_eq!(three.section_cells(10), vec![3, 4, 3]);
        // 0.3 × 11 = 3.3 → 3, 0.4 × 11 = 4.4 → 4: one left over, for the middle.
        assert_eq!(three.section_cells(11), vec![3, 5, 3]);
        // 1/3 each of 2 cells rounds to 1 each: one too many, taken from the first.
        let thirds = segments(&[(1.0, 1.0, 1.0), (1.0, 1.0, 1.0), (1.0, 1.0, 1.0)]);
        assert_eq!(thirds.section_cells(2), vec![0, 1, 1]);
        assert_eq!(GradingEntry::Single(5.0).section_cells(7), vec![7]);
    }

    #[test]
    fn cells_fill_the_edge_and_grow_by_the_ratio_in_each_segment() {
        let sizes = GradingEntry::Single(3.0).cell_sizes(10.0, 10);
        assert_eq!(sizes.len(), 10);
        assert!((sizes.iter().sum::<f64>() - 10.0).abs() < 1e-12);
        assert!((sizes[9] / sizes[0] - 3.0).abs() < 1e-12);

        let walls = segments(&[(0.2, 0.3, 4.0), (0.6, 0.4, 1.0), (0.2, 0.3, 0.25)]);
        let sizes = walls.cell_sizes(1.0, 10);
        assert_eq!(sizes.len(), 10);
        assert!((sizes.iter().sum::<f64>() - 1.0).abs() < 1e-12);
        assert!((sizes[2] / sizes[0] - 4.0).abs() < 1e-12);
        assert!((sizes[3] - 0.15).abs() < 1e-12 && (sizes[6] - 0.15).abs() < 1e-12);
        assert!((sizes[9] - sizes[0]).abs() < 1e-12, "symmetric");
    }
}
