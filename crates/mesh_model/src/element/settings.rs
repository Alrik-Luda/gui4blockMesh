//! What belongs to the whole mesh, besides its elements.

use crate::element::patch::{CoupleTransform, PatchType};
use geometry::GeometryEntry;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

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
