//! The element data stored in the model: points, lines, faces, blocks, patches and settings.

use std::collections::BTreeMap;

use geometry::GeometryEntry;
use glam::DVec3;
use serde::{Deserialize, Serialize};

use crate::ids::{FaceId, VertexId};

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
    /// adds none).
    pub fn cell_sizes(&self, length: f64, n_cells: u32) -> Vec<f64> {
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

/// The type of a boundary patch.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum PatchType {
    /// Generic patch.
    Patch,
    /// Wall.
    Wall,
    /// Empty (2D).
    Empty,
    /// Symmetry plane.
    SymmetryPlane,
    /// Symmetry.
    Symmetry,
    /// Wedge.
    Wedge,
    /// `cyclic`: the faces are coupled one to one with the faces of the neighbour patch,
    /// through `transform`.
    Cyclic {
        /// Name of the paired patch (`neighbourPatch`).
        neighbour_patch: String,
        /// How this side maps onto the neighbour.
        #[serde(default)]
        transform: CoupleTransform,
    },
    /// `cyclicSlip`: a cyclic whose points slide along the interface on mesh motion.
    CyclicSlip {
        /// Name of the paired patch (`neighbourPatch`).
        neighbour_patch: String,
        /// How this side maps onto the neighbour.
        transform: CoupleTransform,
    },
    /// `mapped`: takes values from another patch (patch to patch); its transform is
    /// worked out from the geometry unless given.
    Mapped(MappedCoupling),
    /// `mappedWall`: a wall taking values from another patch, as for a coupled wall between
    /// two regions; no transform unless given.
    MappedWall(MappedCoupling),
    /// `mappedInternal`: takes values from the cells at an offset from its faces, as for a
    /// developed inlet.
    MappedInternal {
        /// The region sampled (`neighbourRegion`); `None` is this mesh.
        neighbour_region: Option<String>,
        /// Where the cells are sampled.
        offset: MappedOffset,
    },
    /// `mappedExtrudedWall`: a wall coupled with a region extruded from it (films,
    /// thermal baffles); it has no transform.
    MappedExtrudedWall {
        /// The coupled region (`neighbourRegion`); `None` is this mesh.
        neighbour_region: Option<String>,
        /// The coupled patch of that region (`neighbourPatch`).
        neighbour_patch: String,
        /// `isExtrudedRegion`: true on the side of the extruded region.
        is_extruded_region: bool,
    },
    /// Any other type word, kept verbatim.
    Other(String),
}

/// How one side of a coupled patch maps onto the other: OpenFOAM 14's `cyclicTransform`
/// (`transformType` with `rotationAxis`, `rotationCentre` and `rotationAngle`, or with
/// `separation`).
///
/// Lengths are metres in the model; the dictionary has them in its own units, scaled like
/// the vertices (blockMesh sets the length unit to its scale before it reads the patches).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub enum CoupleTransform {
    /// No `transformType` entry. For `cyclic`, `cyclicSlip` and `mapped` OpenFOAM works the
    /// transform out from the geometry of the two patches; for `mappedWall` it means none.
    #[default]
    Automatic,
    /// `transformType none`: the two sides coincide.
    None,
    /// `transformType rotational`.
    Rotational {
        /// `rotationAxis` (any length; OpenFOAM normalises it).
        axis: DVec3,
        /// `rotationCentre`, a point on the axis, in metres.
        centre: DVec3,
        /// `rotationAngle` in degrees; `None` lets OpenFOAM work it out from the geometry.
        angle_degrees: Option<f64>,
    },
    /// `transformType translational`.
    Translational {
        /// `separation` in metres: the shift that carries the neighbour onto this patch;
        /// `None` lets OpenFOAM work it out from the geometry.
        separation: Option<DVec3>,
    },
}

impl CoupleTransform {
    /// The transform the neighbour side must have to agree with this one: the same axis and
    /// centre with the opposite angle, or the opposite separation.
    pub fn inverse(&self) -> CoupleTransform {
        match self {
            CoupleTransform::Rotational {
                axis,
                centre,
                angle_degrees,
            } => CoupleTransform::Rotational {
                axis: *axis,
                centre: *centre,
                angle_degrees: angle_degrees.map(|a| -a),
            },
            CoupleTransform::Translational { separation } => CoupleTransform::Translational {
                separation: separation.map(|s| -s),
            },
            other => other.clone(),
        }
    }

    /// The `transformType` word, or `None` for [`CoupleTransform::Automatic`].
    pub fn type_word(&self) -> Option<&'static str> {
        match self {
            CoupleTransform::Automatic => None,
            CoupleTransform::None => Some("none"),
            CoupleTransform::Rotational { .. } => Some("rotational"),
            CoupleTransform::Translational { .. } => Some("translational"),
        }
    }
}

/// The partner of a `mapped` or `mappedWall` patch.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct MappedCoupling {
    /// The region of the partner (`neighbourRegion`); `None` is this mesh.
    pub neighbour_region: Option<String>,
    /// The partner patch (`neighbourPatch`).
    pub neighbour_patch: String,
    /// How this side maps onto the partner.
    pub transform: CoupleTransform,
}

/// Where a `mappedInternal` patch samples the cells.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum MappedOffset {
    /// `distance`: along the face normals, in metres. The normals point out of the mesh, so
    /// sampling inside needs a negative distance.
    Normal {
        /// The distance in metres.
        distance: f64,
    },
    /// `offset`: the same vector for every face, in metres.
    Direction {
        /// The offset vector in metres.
        offset: DVec3,
    },
}

impl PatchType {
    /// The type word as a blockMeshDict writes it, for example `symmetryPlane`.
    pub fn type_word(&self) -> &str {
        match self {
            PatchType::Patch => "patch",
            PatchType::Wall => "wall",
            PatchType::Empty => "empty",
            PatchType::SymmetryPlane => "symmetryPlane",
            PatchType::Symmetry => "symmetry",
            PatchType::Wedge => "wedge",
            PatchType::Cyclic { .. } => "cyclic",
            PatchType::CyclicSlip { .. } => "cyclicSlip",
            PatchType::Mapped(_) => "mapped",
            PatchType::MappedWall(_) => "mappedWall",
            PatchType::MappedInternal { .. } => "mappedInternal",
            PatchType::MappedExtrudedWall { .. } => "mappedExtrudedWall",
            PatchType::Other(word) => word,
        }
    }

    /// The partner patch this type names (`neighbourPatch`), if it names one.
    pub fn neighbour_patch(&self) -> Option<&str> {
        match self {
            PatchType::Cyclic {
                neighbour_patch, ..
            }
            | PatchType::CyclicSlip {
                neighbour_patch, ..
            }
            | PatchType::MappedExtrudedWall {
                neighbour_patch, ..
            } => Some(neighbour_patch),
            PatchType::Mapped(coupling) | PatchType::MappedWall(coupling) => {
                Some(&coupling.neighbour_patch)
            }
            _ => None,
        }
    }

    /// The region of the partner (`neighbourRegion`); `None` for this mesh or a type without
    /// a partner region.
    pub fn neighbour_region(&self) -> Option<&str> {
        match self {
            PatchType::Mapped(coupling) | PatchType::MappedWall(coupling) => {
                coupling.neighbour_region.as_deref()
            }
            PatchType::MappedInternal {
                neighbour_region, ..
            }
            | PatchType::MappedExtrudedWall {
                neighbour_region, ..
            } => neighbour_region.as_deref(),
            _ => None,
        }
    }

    /// The same type naming `name` as its partner patch (a type without one is unchanged).
    pub fn with_neighbour_patch(&self, name: &str) -> PatchType {
        let mut changed = self.clone();
        match &mut changed {
            PatchType::Cyclic {
                neighbour_patch, ..
            }
            | PatchType::CyclicSlip {
                neighbour_patch, ..
            }
            | PatchType::MappedExtrudedWall {
                neighbour_patch, ..
            } => *neighbour_patch = name.to_string(),
            PatchType::Mapped(coupling) | PatchType::MappedWall(coupling) => {
                coupling.neighbour_patch = name.to_string();
            }
            _ => {}
        }
        changed
    }

    /// The transform of a coupled type, if it has one.
    pub fn transform(&self) -> Option<&CoupleTransform> {
        match self {
            PatchType::Cyclic { transform, .. } | PatchType::CyclicSlip { transform, .. } => {
                Some(transform)
            }
            PatchType::Mapped(coupling) | PatchType::MappedWall(coupling) => {
                Some(&coupling.transform)
            }
            _ => None,
        }
    }

    /// True for `cyclic` and `cyclicSlip`, whose faces must match the neighbour's one to one.
    pub fn is_cyclic(&self) -> bool {
        matches!(
            self,
            PatchType::Cyclic { .. } | PatchType::CyclicSlip { .. }
        )
    }

    /// True for the coupled and mapped types (they name a partner or sample another place).
    pub fn is_coupled(&self) -> bool {
        self.is_cyclic()
            || matches!(
                self,
                PatchType::Mapped(_)
                    | PatchType::MappedWall(_)
                    | PatchType::MappedInternal { .. }
                    | PatchType::MappedExtrudedWall { .. }
            )
    }

    /// The type the partner patch needs so the pair agrees: the same type naming `own_name`,
    /// with the inverse transform (and, for `mappedExtrudedWall`, the other side of the
    /// extrusion). `None` for types without a partner in this mesh.
    pub fn partner_type(&self, own_name: &str) -> Option<PatchType> {
        if self.neighbour_region().is_some() {
            return None;
        }
        Some(match self {
            PatchType::Cyclic { transform, .. } => PatchType::Cyclic {
                neighbour_patch: own_name.to_string(),
                transform: transform.inverse(),
            },
            PatchType::CyclicSlip { transform, .. } => PatchType::CyclicSlip {
                neighbour_patch: own_name.to_string(),
                transform: transform.inverse(),
            },
            PatchType::Mapped(coupling) => PatchType::Mapped(MappedCoupling {
                neighbour_region: None,
                neighbour_patch: own_name.to_string(),
                transform: coupling.transform.inverse(),
            }),
            PatchType::MappedWall(coupling) => PatchType::MappedWall(MappedCoupling {
                neighbour_region: None,
                neighbour_patch: own_name.to_string(),
                transform: coupling.transform.inverse(),
            }),
            PatchType::MappedExtrudedWall {
                is_extruded_region, ..
            } => PatchType::MappedExtrudedWall {
                neighbour_region: None,
                neighbour_patch: own_name.to_string(),
                is_extruded_region: !is_extruded_region,
            },
            _ => return None,
        })
    }
}

/// A boundary patch.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Patch {
    /// Unique patch name.
    pub name: String,
    /// Patch type.
    pub patch_type: PatchType,
    /// Block faces assigned to the patch.
    pub faces: Vec<FaceId>,
    /// The patch groups it belongs to (`inGroups`), in the order written; a patch may be in
    /// several.
    #[serde(default)]
    pub groups: Vec<String>,
}

/// How the mesh is scaled (the keywords are mutually exclusive).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Scaling {
    /// No scaling keyword.
    None,
    /// `units [mm]`: the unit name.
    Units(String),
    /// `scale 0.001`.
    Scale(f64),
    /// `convertToMeters 0.001`.
    ConvertToMeters(f64),
}

/// The default patch for faces not assigned to any patch.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct DefaultPatch {
    /// Patch name.
    pub name: String,
    /// Patch type.
    pub patch_type: PatchType,
}

/// Global dictionary settings.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Settings {
    /// Scaling keyword.
    pub scaling: Scaling,
    /// `verbose`.
    pub is_verbose: bool,
    /// `checkBlockFaceOrientation`.
    pub does_check_block_face_orientation: bool,
    /// `defaultPatch`, if set.
    pub default_patch: Option<DefaultPatch>,
    /// `mergePatchPairs` as (master, slave) names.
    pub merge_patch_pairs: Vec<(String, String)>,
    /// The `geometry` dictionary entries that `project` refers to.
    pub geometry: Vec<GeometryEntry>,
    /// Top-level entries gui4blockMesh does not model (for example `mergeTolerance`), as
    /// complete dictionary text, written back unchanged on export.
    #[serde(default)]
    pub passthrough_entries: Vec<String>,
    /// Entries of a patch that gui4blockMesh does not model (for example `transform`), by patch
    /// name, as dictionary text written back unchanged inside that patch.
    #[serde(default)]
    pub patch_passthrough: BTreeMap<String, Vec<String>>,
    /// Patch names in the order they are written; patches not listed follow alphabetically.
    #[serde(default)]
    pub patch_order: Vec<String>,
    /// Patch faces collapsed to a line or point (for example the faces on a wedge axis), by
    /// patch name, as the four corners written in the file. They are not faces of the model
    /// but are written back so blockMesh still creates the patch.
    #[serde(default)]
    pub patch_degenerate_faces: BTreeMap<String, Vec<Vec<crate::ids::VertexId>>>,
    /// The non-conformal couples OpenFOAM 14's createNonConformalCouples makes after
    /// blockMesh, kept in `createNonConformalCouplesDict` beside the blockMeshDict.
    #[serde(default)]
    pub non_conformal: NonConformalSetup,
    /// The relations between edges and points. blockMesh never sees them; the
    /// export keeps them as marked comments.
    #[serde(default)]
    pub relations: Vec<crate::relations::Relation>,
    /// The locked elements and what each keeps, kept like the relations.
    #[serde(default)]
    pub locks: BTreeMap<crate::relations::LockedElement, crate::relations::LockAxes>,
    /// The reference planes and axes. blockMesh never sees them; the export keeps them as
    /// marked comments.
    #[serde(default)]
    pub references: Vec<crate::references::Reference>,
    /// The variables, in the order they are listed: written at the top of the dictionary.
    #[serde(default)]
    pub variables: Vec<Variable>,
    /// Point coordinates given by an expression, by point and axis (x, y, z).
    #[serde(default)]
    pub point_expressions: BTreeMap<crate::ids::VertexId, [Option<Bound>; 3]>,
    /// Cell counts given by an expression, by block and direction (x1, x2, x3).
    #[serde(default)]
    pub cell_expressions: BTreeMap<crate::ids::BlockId, [Option<Bound>; 3]>,
}

/// A named value: a number or an expression over the variables before it
/// (`foam_dict::expressions`), in dictionary units.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Variable {
    /// Its name, a dictionary word.
    pub name: String,
    /// Its expression: a number, or `#calc` syntax with plain variable names.
    pub expression: String,
}

/// Something given by an expression, with the value it gave last (metres for a coordinate,
/// the count for cells): an edit that leaves it at another value ends the binding.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Bound {
    /// The expression, in dictionary units.
    pub expression: String,
    /// What it gave when last applied.
    pub value: f64,
}

/// A non-conformal couple: createNonConformalCouples adds a `nonConformalCyclic` pair
/// `<name>_on_<patch>` over the two original patches, which stay as they are (type `patch`
/// or `wall`) and need not match face for face.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct NonConformalCouple {
    /// The couple's name (the dictionary keyword); the coupled patches are named after it.
    pub name: String,
    /// The original patch of the owner side.
    pub owner_patch: String,
    /// The original patch of the neighbour side.
    pub neighbour_patch: String,
    /// The transform from the neighbour to the owner; its lengths are metres, which is also
    /// what the dictionary has (createNonConformalCouples runs on the mesh in metres).
    pub transform: CoupleTransform,
}

/// The contents of `createNonConformalCouplesDict`: the couples modelled and what is kept
/// as written.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct NonConformalSetup {
    /// The couples, in file order.
    pub couples: Vec<NonConformalCouple>,
    /// Couple entries gui4blockMesh does not model (between regions, with `owner` and
    /// `neighbour` dictionaries or patch fields), as dictionary text written back unchanged.
    pub kept_couples: Vec<String>,
    /// Top-level entries other than `nonConformalCouples` (such as `fields yes;`), as
    /// dictionary text written back unchanged.
    pub kept_entries: Vec<String>,
    /// True if the file existed when the dictionary was read, so the export writes it back
    /// even when every couple was removed.
    pub was_read: bool,
}

impl NonConformalSetup {
    /// True if there is nothing to write: no couple, nothing kept and no file read.
    pub fn is_empty(&self) -> bool {
        self.couples.is_empty()
            && self.kept_couples.is_empty()
            && self.kept_entries.is_empty()
            && !self.was_read
    }

    /// The couples a patch is an original patch of, with the other side's name.
    pub fn partners_of<'a>(&'a self, patch: &'a str) -> impl Iterator<Item = &'a str> + 'a {
        self.couples.iter().filter_map(move |c| {
            if c.owner_patch == patch {
                Some(c.neighbour_patch.as_str())
            } else if c.neighbour_patch == patch {
                Some(c.owner_patch.as_str())
            } else {
                None
            }
        })
    }
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            scaling: Scaling::None,
            is_verbose: false,
            does_check_block_face_orientation: true,
            default_patch: None,
            merge_patch_pairs: Vec::new(),
            geometry: Vec::new(),
            passthrough_entries: Vec::new(),
            patch_passthrough: BTreeMap::new(),
            patch_order: Vec::new(),
            patch_degenerate_faces: BTreeMap::new(),
            non_conformal: NonConformalSetup::default(),
            relations: Vec::new(),
            locks: BTreeMap::new(),
            references: Vec::new(),
            variables: Vec::new(),
            point_expressions: BTreeMap::new(),
            cell_expressions: BTreeMap::new(),
        }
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

/// Whether an element differs from the last export.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ChangeState {
    /// Same as at the last export (or load).
    Unchanged,
    /// Created since the last export.
    Added,
    /// Modified since the last export.
    Edited,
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
