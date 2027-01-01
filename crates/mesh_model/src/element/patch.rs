//! Patches: their types, and how two are coupled.

use crate::ids::FaceId;
use glam::DVec3;
use serde::{Deserialize, Serialize};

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
