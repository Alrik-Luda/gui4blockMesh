//! The `Dialect` abstraction: how a model is checked and written for one OpenFOAM flavour.
//!
//! A dialect owns the writer and the pre-export checks. OpenFOAM 14 (Foundation) is the only
//! implementation: [`openfoam14::OpenFoam14`]. gui4blockMesh only writes dictionary syntax; it
//! never runs OpenFOAM.
#![warn(missing_docs)]

pub mod openfoam14;

use diagnostics::{Report, ReportSource};
use mesh_model::{BlockMeshModel, ElementKey, Scaling};
use text_src::{Message, ReportId, report};

/// How serious a finding is; shared with the rest of the program through `diagnostics`.
pub use diagnostics::Severity;

/// What a finding is about.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IssueKind {
    /// A block lost a part (line, face or point) and was not redrawn.
    BrokenBlock,
    /// A face lost a part and was not redrawn.
    BrokenFace,
    /// A block refers to a deleted point and was left out of the file.
    BlockNotWritable,
    /// A projected or swept face is used by no block and was left out.
    FaceNotUsedByBlock,
    /// A name is empty, duplicated or not a valid dictionary word.
    InvalidName,
    /// `project` refers to a geometry name that is not defined.
    UnknownGeometry,
    /// A patch face is not part of any writable block and was left out.
    PatchFaceNotWritable,
    /// A face is listed in more than one patch.
    FaceInTwoPatches,
    /// An internal face (shared by two blocks) is assigned to a patch.
    InternalFaceInPatch,
    /// A coupled or mapped patch names a neighbour that does not exist in this mesh.
    CyclicNeighbourMissing,
    /// A coupled pair does not fit together: a neighbour of another type, one naming itself
    /// or a third patch, or a mapped patch that cannot sample as set.
    CouplingMismatch,
    /// The two sides of a cyclic pair have different numbers of mesh faces.
    CyclicFaceCountMismatch,
    /// The transforms of the two sides of a coupled pair disagree, or one is unusable.
    IncompatibleTransforms,
    /// The transform does not carry one side of a cyclic pair onto the other.
    CyclicGeometryMismatch,
    /// The cells on the two sides of a cyclic pair do not lie opposite each other.
    CyclicCellMismatch,
    /// A `wedge` patch that is not a plane at a small angle to a coordinate plane.
    WedgePatch,
    /// A face belongs to more than two blocks.
    FaceOfManyBlocks,
    /// The patches of a pair of `mergePatchPairs` do not lie on each other.
    MergePairApart,
    /// An edge's shape blockMesh cannot build (an arc point on the edge's line, an angle
    /// that is not above zero) or that is likely a mistake (a spline turning back).
    EdgeShape,
    /// `mergePatchPairs` names a patch that does not exist.
    MergePairUnknownPatch,
    /// Outer faces have no patch and fall into the default patch.
    UnassignedFaces,
    /// External geometry keeps its original units, which differ from the export units.
    ExternalGeometryUnits,
    /// There is no block that can be written.
    NoBlocks,
    /// A block collapses a corner onto the diagonally opposite corner of a face
    /// (for example `0 1 0 3`); only collapses onto a neighbour are valid.
    DiagonalCollapse,
    /// Blocks that share an edge give it different cell counts or different grading;
    /// blockMesh fails with "inconsistent point locations".
    SharedEdgeMismatch,
    /// A block's corners are ordered left-handed, so its cells would be inside out.
    InsideOutBlock,
    /// A block is so distorted that its corners disagree on orientation.
    TwistedBlock,
    /// Two points sit at the same position, so blocks using one do not connect to the other.
    DuplicatePoint,
    /// A point is used by no block.
    UnusedPoint,
    /// A sweep face has a rotation fraction outside 0 to 1, or fewer than four points.
    SweepFraction,
    /// A block between two `empty` or `wedge` faces has more than one cell across them.
    TwoDimensionalCells,
    /// The mesh has more points than OpenFOAM can number.
    TooManyCells,
    /// An expansion ratio, or a length or cell share of a multi-grading, is not a positive
    /// number.
    InvalidGrading,
    /// Neighbouring cells inside a block differ in size by more than a factor of 1.5.
    SteepGrading,
    /// The cells on the two sides of a face shared by two blocks differ in size by more
    /// than a factor of 2.
    CellSizeJump,
    /// A `symmetryPlane` patch whose faces do not lie in one plane.
    SymmetryPlaneNotPlanar,
    /// Cells longer than wide by more than checkMesh accepts (1000).
    HighAspectRatio,
}

/// One finding of the pre-export check.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Issue {
    /// Seriousness.
    pub severity: Severity,
    /// Category.
    pub kind: IssueKind,
    /// The element concerned, if one.
    pub subject: Option<ElementKey>,
    /// Message for the validation prompt.
    pub message: Message<ReportId>,
}

impl Issue {
    /// The finding as a report, from `source` (the check before an export, or the export).
    pub fn to_report(&self, source: ReportSource) -> Report {
        Report {
            severity: self.severity,
            source,
            message: self.message.clone(),
            subject: self.subject.clone(),
        }
    }
}

/// A problem that stops writing altogether.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ExportError {
    /// The unit name is not one of the supported ones.
    UnsupportedUnit(String),
    /// The scale factor is zero, negative or not finite.
    InvalidScale(String),
    /// There is no block that can be written; `blocks` is a required entry.
    NoBlocks,
}

impl ExportError {
    /// What went wrong, as a message.
    pub fn message(&self) -> Message<ReportId> {
        match self {
            Self::UnsupportedUnit(u) => {
                Message::new(report::export::UNSUPPORTED_UNIT).with("unit", u)
            }
            Self::InvalidScale(s) => Message::new(report::export::INVALID_SCALE).with("scale", s),
            Self::NoBlocks => Message::new(report::export::NO_COMPLETE_BLOCK),
        }
    }
}

impl std::fmt::Display for ExportError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.message().resolve())
    }
}

impl std::error::Error for ExportError {}

/// Choices made in the export dialog.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ExportOptions {
    /// Units or scale keyword to write. `None` uses the one stored in the model's settings.
    ///
    /// Model coordinates are metres; they are divided by the scale factor on export.
    pub scaling: Option<Scaling>,
    /// True to keep loose edges and faces (which no written block uses) as marked comments,
    /// `// gui4blockMesh loose-edge (3 7)` and `// gui4blockMesh loose-face (3 7 8 9)`,
    /// which blockMesh ignores and the reader reads back; false to leave them out.
    pub keeps_loose_geometry: bool,
    /// Significant digits of written coordinates; `None` for the default (12).
    pub significant_digits: Option<u32>,
    /// True to work every expression out and write numbers only, with no variables at the
    /// top; false (the default) to write the variables and use them through `$` and `#calc`.
    pub evaluates_expressions: bool,
    /// True to leave out every comment gui4blockMesh writes for itself (loose geometry,
    /// relations, locks, anchors, references and the list of the variables), for a file that
    /// is handed on; false (the default) to keep them.
    pub leaves_comments_out: bool,
}

/// The result of an export.
#[derive(Clone, Debug, PartialEq)]
pub struct ExportOutput {
    /// The dictionary text.
    pub text: String,
    /// Everything the check found, including what had to be left out.
    pub issues: Vec<Issue>,
    /// Loose edges in the model: straight lines that are no edge of a written block and no
    /// side of a loose face. Written as comments or left out, as the options say.
    pub n_loose_edges: usize,
    /// Loose faces in the model: plain faces that no written block uses.
    pub n_loose_faces: usize,
    /// Dictionaries written beside the blockMeshDict, such as
    /// `createNonConformalCouplesDict`.
    pub companion_files: Vec<CompanionFile>,
}

/// A dictionary written beside the blockMeshDict, in the same folder.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CompanionFile {
    /// Its file name, for example `createNonConformalCouplesDict`.
    pub file_name: String,
    /// Its text.
    pub text: String,
}

/// A finding made while reading a dictionary. None of them stops the import.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ImportIssue {
    /// `Error`: an element was skipped because it refers to something missing. `Warning`:
    /// something was converted, lost or unreadable. `Note`: information.
    pub severity: Severity,
    /// Message for the import report.
    pub message: Message<ReportId>,
}

impl ImportIssue {
    /// The finding as an import report.
    pub fn to_report(&self) -> Report {
        Report::new(self.severity, ReportSource::Import, self.message.clone())
    }
}

/// A problem that stops reading altogether.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ImportError {
    /// The text is not a valid dictionary.
    Parse {
        /// What is wrong.
        message: Message<ReportId>,
        /// Line, starting at 1.
        line: usize,
        /// Column, starting at 1.
        column: usize,
    },
    /// The `units` entry names a unit that is not supported.
    UnsupportedUnit(String),
    /// The scale factor is zero, negative or not a number.
    InvalidScale(String),
}

impl ImportError {
    /// What went wrong, as a message.
    pub fn message(&self) -> Message<ReportId> {
        match self {
            Self::Parse {
                message,
                line,
                column,
            } => Message::new(report::import::syntax::AT_POSITION)
                .with("line", line)
                .with("column", column)
                .with_text("problem", message.clone()),
            Self::UnsupportedUnit(u) => {
                Message::new(report::export::UNSUPPORTED_UNIT).with("unit", u)
            }
            Self::InvalidScale(s) => Message::new(report::export::INVALID_SCALE).with("scale", s),
        }
    }
}

impl std::fmt::Display for ImportError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.message().resolve())
    }
}

impl std::error::Error for ImportError {}

/// The result of reading a dictionary.
#[derive(Clone, Debug, PartialEq)]
pub struct ImportOutput {
    /// The model. Everything in it counts as already exported (no change flags).
    pub model: BlockMeshModel,
    /// Everything that was skipped, converted or not understood.
    pub issues: Vec<ImportIssue>,
    /// Comments with content in the file; they are not kept and do not come back on export.
    /// The OpenFOAM banner lines are not counted, since the writer writes its own.
    pub n_comments_dropped: usize,
    /// True if the dictionary used macros (`$variables`, `#calc`, `#include`, ...). They are
    /// evaluated on import; an export writes plain numbers and leaves the variables out.
    pub has_parametric_expressions: bool,
}

/// A target OpenFOAM flavour.
pub trait Dialect {
    /// Human-readable name, for example "OpenFOAM 14 (Foundation)".
    fn name(&self) -> &'static str;

    /// Checks the model without writing anything.
    ///
    /// # Errors
    /// [`ExportError`] for options that make the check meaningless (bad units).
    fn check(
        &self,
        model: &BlockMeshModel,
        options: &ExportOptions,
    ) -> Result<Vec<Issue>, ExportError>;

    /// Writes the model as a blockMeshDict, together with the check results.
    ///
    /// # Errors
    /// [`ExportError`] if nothing can be written.
    fn write(
        &self,
        model: &BlockMeshModel,
        options: &ExportOptions,
    ) -> Result<ExportOutput, ExportError>;

    /// Reads a dictionary into a model. Macros are resolved first; `includes` supplies the
    /// files behind `#include`. The model comes back with no change flags: it counts as
    /// exported.
    ///
    /// # Errors
    /// [`ImportError`] if the text cannot be parsed or its scaling is unusable.
    fn read(
        &self,
        text: &str,
        includes: &dyn foam_dict::IncludeResolver,
    ) -> Result<ImportOutput, ImportError>;
}
