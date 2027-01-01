//! The dictionary the user has open: reading it from its case, checking it and writing it
//! back, (in [`geometry`]) the surfaces of its geometry entries, and (in [`session`]) what is
//! remembered between runs, with the autosave of unexported work and its recovery. Saving a
//! GUI project is planned; its storage lives in the `project_storage` crate.

pub mod geometry;
pub mod geometry_import;
pub mod session;
pub mod step_comments;

use std::path::{Path, PathBuf};

use diagnostics::{Report, ReportSource, Severity};
use dialects::openfoam14::OpenFoam14;
use dialects::{Dialect, ExportError, ExportOptions, ImportError};
use foam_io::{BACKUP_SUFFIX, CaseIncludes, WrittenDictionary, case_folder_of};
use mesh_model::BlockMeshModel;

use mesh_model::model_scale;
use mesh_model::relations::measure::is_met;

use crate::compatibility::translation::plain_path;
use crate::editing::relations::describe;
use crate::editing::steps::StepTree;
use text_src::{Message, ReportId, report};

/// The last three parts of a path, enough to tell dictionaries apart:
/// `pitzDaily/system/blockMeshDict`.
pub fn short_path(path: &Path) -> String {
    last_parts(path, 3)
}

/// The last `n` parts of a path, with `/` between them.
fn last_parts(path: &Path, n: usize) -> String {
    let parts: Vec<_> = path.components().map(|c| c.as_os_str()).collect();
    let texts = parts.iter().map(|part| part.to_string_lossy());
    let kept: Vec<_> = texts.skip(parts.len().saturating_sub(n)).collect();
    kept.join("/")
}

/// The absolute form of a path with links resolved, as the recent list, the project records
/// and the file dialog use it; the path as given if it cannot be resolved (for example
/// because the file is gone). Two paths name the same file if their resolved forms are equal.
pub fn resolved_path(path: &Path) -> PathBuf {
    std::fs::canonicalize(path)
        .map(plain_path)
        .unwrap_or_else(|_| path.to_path_buf())
}

/// A dictionary read into a model.
#[derive(Clone, Debug)]
pub struct OpenDictionary {
    /// The file that was opened.
    pub path: PathBuf,
    /// The case it belongs to (where `#include <case>/...` and `$FOAM_CASE` point).
    pub case_folder: PathBuf,
    /// The model read from it.
    pub model: BlockMeshModel,
    /// Comments in the file; they are not kept, so an export leaves them out.
    pub n_comments_dropped: usize,
    /// True if the file used macros (`$variables`, `#calc`, `#include`); an export writes
    /// their results as plain numbers.
    pub has_parametric_expressions: bool,
    /// Where the last export went; the next export suggests the same file.
    pub export_path: PathBuf,
    /// Fingerprint of the file as gui4blockMesh last read or wrote it, to notice changes made
    /// outside the program.
    pub fingerprint: String,
}

/// A dictionary opened, with everything the import and the check found.
#[derive(Clone, Debug)]
pub struct OpenedDictionary {
    /// The document.
    pub document: OpenDictionary,
    /// The steps it was made with, if the file holds them.
    pub steps: StepTree,
    /// Import findings first, then the check results.
    pub reports: Vec<Report>,
}

/// Why a dictionary could not be opened.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum OpenError {
    /// The file could not be read.
    Read {
        /// The file.
        path: PathBuf,
        /// What the system said.
        message: String,
    },
    /// The text is not a dictionary gui4blockMesh can read.
    Import {
        /// The file.
        path: PathBuf,
        /// What is wrong.
        error: ImportError,
    },
}

impl OpenError {
    /// What went wrong, as a message.
    pub fn message(&self) -> Message<ReportId> {
        match self {
            Self::Read { path, message } => Message::new(report::program::FILE_UNREADABLE)
                .with("path", path.display())
                .with("reason", message),
            Self::Import { path, error } => Message::new(report::program::FILE_NOT_OPENED)
                .with("path", path.display())
                .with_text("error", error.message()),
        }
    }
}

impl std::fmt::Display for OpenError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.message().resolve())
    }
}

impl OpenError {
    /// The problem as a report.
    pub fn to_report(&self) -> Report {
        let source = match self {
            Self::Read { .. } => ReportSource::Program,
            Self::Import { .. } => ReportSource::Import,
        };
        Report::new(Severity::Error, source, self.message())
    }
}

/// Reads the dictionary at `path` with the OpenFOAM 14 dialect and checks the model.
///
/// `#include` files are looked up next to the dictionary and in its case.
///
/// # Errors
/// [`OpenError`] if the file cannot be read or is not a usable dictionary.
pub fn open_dictionary(path: &Path) -> Result<OpenedDictionary, OpenError> {
    let text = std::fs::read_to_string(path).map_err(|e| OpenError::Read {
        path: path.to_path_buf(),
        message: e.to_string(),
    })?;
    let case_folder = case_folder_of(path);
    let includes = CaseIncludes::new(path, &case_folder);
    let imported = OpenFoam14
        .read(&text, &includes)
        .map_err(|error| OpenError::Import {
            path: path.to_path_buf(),
            error,
        })?;
    let mut reports: Vec<Report> = imported.issues.iter().map(|i| i.to_report()).collect();
    let (mut model, mut steps) = (imported.model, StepTree::default());
    if let Some(read) = step_comments::read(&text, &model, &includes) {
        let (severity, message) = read.note;
        reports.push(Report::new(severity, ReportSource::Import, message));
        (model, steps) = (read.model, read.tree);
    }
    reports.extend(check_reports(&model));
    Ok(OpenedDictionary {
        document: OpenDictionary {
            path: path.to_path_buf(),
            case_folder,
            model,
            n_comments_dropped: imported.n_comments_dropped,
            has_parametric_expressions: imported.has_parametric_expressions,
            export_path: path.to_path_buf(),
            fingerprint: project_storage::fingerprint_bytes(text.as_bytes()),
        },
        steps,
        reports,
    })
}

/// The checks blockMesh would otherwise fail on, as reports, and the relations that do
/// not hold.
pub fn check_reports(model: &BlockMeshModel) -> Vec<Report> {
    let mut reports = match OpenFoam14.check(model, &ExportOptions::default()) {
        Ok(issues) => issues
            .iter()
            .map(|i| i.to_report(ReportSource::Check))
            .collect(),
        Err(error) => vec![Report::new(
            Severity::Error,
            ReportSource::Check,
            Message::new(report::program::MODEL_UNCHECKED).with("error", error),
        )],
    };
    reports.extend(relation_reports(model));
    reports
}

/// The relations that do not hold, as warnings about their first edge. A relation read from
/// a file whose points were changed elsewhere can be like that; the next edit near it, or
/// Solve in the Relations window, makes it hold.
fn relation_reports(model: &BlockMeshModel) -> Vec<Report> {
    let relations = &model.settings().relations;
    if relations.is_empty() {
        return Vec::new();
    }
    let scale = model_scale(model);
    relations
        .iter()
        .filter(|relation| !is_met(relation, model, scale))
        .map(|relation| {
            let report = Report::new(
                Severity::Warning,
                ReportSource::Check,
                Message::new(report::program::RELATION_NOT_HELD)
                    .with("relation", describe(relation, model)),
            );
            match relation.edges.first() {
                Some(id) => report.about(mesh_model::ElementKey::Line(*id)),
                None => report,
            }
        })
        .collect()
}

/// An export that is ready to be written, shown to the user first.
#[derive(Clone, Debug)]
pub struct ExportPreview {
    /// Where it goes.
    pub target: PathBuf,
    /// The dictionary text.
    pub text: String,
    /// The check results for this export.
    pub reports: Vec<Report>,
    /// Comments of the original that the export leaves out.
    pub n_comments_dropped: usize,
    /// True if the original used macros, which the export writes as plain numbers.
    pub has_parametric_expressions: bool,
    /// True if `target` exists and will be replaced (a backup is kept).
    pub does_replace_file: bool,
    /// True if the text keeps the loose edges and faces as marked comments.
    pub keeps_loose_geometry: bool,
    /// The model's variables, written at the top unless `evaluates_expressions`.
    pub n_variables: usize,
    /// True if every expression is worked out and written as a number, without variables.
    pub evaluates_expressions: bool,
    /// The steps the model was made with, kept as comments unless `leaves_comments_out`.
    pub n_steps: usize,
    /// True if the text has none of the program's own comments.
    pub leaves_comments_out: bool,
    /// Loose edges in the model (no block uses them), kept or left out as chosen.
    pub n_loose_edges: usize,
    /// Loose faces in the model, kept or left out as chosen.
    pub n_loose_faces: usize,
    /// Dictionaries written beside the target, such as `createNonConformalCouplesDict`.
    pub companions: Vec<CompanionPreview>,
}

/// A dictionary written beside the exported blockMeshDict.
#[derive(Clone, Debug)]
pub struct CompanionPreview {
    /// Where it goes (the target's folder).
    pub target: PathBuf,
    /// Its text.
    pub text: String,
    /// True if it exists and will be replaced (a backup is kept).
    pub does_replace_file: bool,
}

impl ExportPreview {
    /// Where the replaced file's previous version goes.
    pub fn backup_path(&self) -> PathBuf {
        let mut name = self
            .target
            .file_name()
            .map(|n| n.to_os_string())
            .unwrap_or_default();
        name.push(BACKUP_SUFFIX);
        self.target.with_file_name(name)
    }
}

/// Writes the document's model as text for `target`, without touching the disk yet, as
/// `options` say: loose edges and faces as marked comments or not, the write-back unit and
/// the significant digits. `steps`, the steps the model was made with, go into the text as
/// comments, unless the options leave those out.
///
/// # Errors
/// [`ExportError`] if nothing can be written (for example no complete block).
pub fn prepare_export(
    document: &OpenDictionary,
    target: &Path,
    options: &ExportOptions,
    steps: &StepTree,
) -> Result<ExportPreview, ExportError> {
    let output = OpenFoam14.write(&document.model, options)?;
    let step_lines = step_comments::write(steps, &document.model, options, &output.text);
    let text = if step_lines.is_empty() {
        output.text
    } else {
        OpenFoam14.with_comment_lines(&output.text, &step_lines)
    };
    let companions = output
        .companion_files
        .iter()
        .map(|file| {
            let path = target.with_file_name(&file.file_name);
            CompanionPreview {
                does_replace_file: path.exists(),
                target: path,
                text: file.text.clone(),
            }
        })
        .collect();
    Ok(ExportPreview {
        target: target.to_path_buf(),
        text,
        n_steps: steps.steps().len() - steps.n_opened(),
        leaves_comments_out: options.leaves_comments_out,
        reports: output
            .issues
            .iter()
            .map(|i| i.to_report(ReportSource::Check))
            .collect(),
        n_comments_dropped: document.n_comments_dropped,
        has_parametric_expressions: document.has_parametric_expressions,
        does_replace_file: target.exists(),
        keeps_loose_geometry: options.keeps_loose_geometry,
        n_variables: document.model.settings().variables.len(),
        evaluates_expressions: options.evaluates_expressions,
        n_loose_edges: output.n_loose_edges,
        n_loose_faces: output.n_loose_faces,
        companions,
    })
}

/// Writes a prepared export to disk, keeping a backup of a replaced file.
///
/// # Errors
/// Any I/O error; the target is then left as it was.
pub fn write_export(preview: &ExportPreview) -> std::io::Result<WrittenDictionary> {
    foam_io::write_dictionary_file(&preview.target, &preview.text)
}

/// Writes the dictionaries beside the export (after the export itself), each keeping a
/// backup of a replaced file.
///
/// # Errors
/// The first I/O error; the companions before it are written.
pub fn write_companions(preview: &ExportPreview) -> std::io::Result<Vec<WrittenDictionary>> {
    preview
        .companions
        .iter()
        .map(|companion| foam_io::write_dictionary_file(&companion.target, &companion.text))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The default export options, keeping loose geometry.
    fn keeping_loose() -> ExportOptions {
        ExportOptions {
            keeps_loose_geometry: true,
            ..ExportOptions::default()
        }
    }

    #[test]
    fn the_export_writes_back_in_the_unit_and_digits_asked() {
        let folder = scratch_folder("write_back");
        let original = folder.join("blockMeshDict");
        std::fs::write(
            &original,
            "convertToMeters 1; vertices ((0 0 0) (0.123456789 0 0) (0.123456789 1 0) (0 1 0) \
             (0 0 1) (0.123456789 0 1) (0.123456789 1 1) (0 1 1)); \
             blocks (hex (0 1 2 3 4 5 6 7) (1 1 1) simpleGrading (1 1 1));",
        )
        .unwrap();
        let opened = open_dictionary(&original).unwrap();
        let options = ExportOptions {
            scaling: Some(mesh_model::Scaling::Units("mm".to_string())),
            significant_digits: Some(4),
            ..keeping_loose()
        };
        let preview =
            prepare_export(&opened.document, &original, &options, &StepTree::default()).unwrap();
        assert!(preview.text.contains("mm"), "{}", preview.text);
        assert!(preview.text.contains("123.5"), "{}", preview.text);
        assert!(!preview.text.contains("123.45"), "{}", preview.text);
    }

    const FIXTURES: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/blockMeshDict");

    /// A fresh, empty folder for one test.
    fn scratch_folder(name: &str) -> PathBuf {
        let folder = std::env::temp_dir()
            .join("gui4blockmesh_project_tests")
            .join(format!("{name}_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        std::fs::create_dir_all(&folder).unwrap();
        folder
    }

    #[test]
    fn non_conformal_couples_are_read_and_written_beside_the_dictionary() {
        let folder = scratch_folder("couples");
        let dict = folder.join("blockMeshDict");
        std::fs::write(
            &dict,
            "vertices ((0 0 0) (1 0 0) (1 1 0) (0 1 0) (0 0 1) (1 0 1) (1 1 1) (0 1 1)); \
             blocks (hex (0 1 2 3 4 5 6 7) (1 1 1) simpleGrading (1 1 1)); \
             boundary ( a { type patch; faces ((0 4 7 3)); } b { type patch; faces ((1 2 6 5)); } );",
        )
        .unwrap();
        let companion = folder.join(dialects::openfoam14::NON_CONFORMAL_DICT);
        std::fs::write(
            &companion,
            "fields yes; nonConformalCouples { ab { patches (a b); } }",
        )
        .unwrap();
        let opened = open_dictionary(&dict).unwrap();
        assert_eq!(
            opened.document.model.settings().non_conformal.couples.len(),
            1
        );
        let preview = prepare_export(
            &opened.document,
            &dict,
            &ExportOptions::default(),
            &StepTree::default(),
        )
        .unwrap();
        let [written] = &preview.companions[..] else {
            panic!("one companion");
        };
        assert!(written.does_replace_file);
        assert!(written.text.contains("fields yes;"), "kept as written");
        write_export(&preview).unwrap();
        let companions = write_companions(&preview).unwrap();
        assert!(companions[0].backup.is_some(), "the old file is kept");
        let text = std::fs::read_to_string(&companion).unwrap();
        assert!(text.contains("patches         (a b);"), "{text}");
    }

    #[test]
    fn the_master_fixture_opens_with_its_reports() {
        let path = Path::new(FIXTURES).join("master.blockMeshDict");
        let opened = open_dictionary(&path).unwrap();
        assert!(opened.document.model.iter_blocks().count() > 10);
        assert!(opened.document.n_comments_dropped > 0);
        assert!(
            opened
                .reports
                .iter()
                .any(|r| r.source == ReportSource::Check),
            "the check runs on open"
        );
    }

    #[test]
    fn includes_are_found_next_to_the_dictionary() {
        let path = Path::new(FIXTURES).join("variant_macros.blockMeshDict");
        let opened = open_dictionary(&path).unwrap();
        let errors: Vec<_> = opened
            .reports
            .iter()
            .filter(|r| r.severity == Severity::Error)
            .collect();
        assert!(errors.is_empty(), "{errors:?}");
    }

    #[test]
    fn a_parametric_dictionary_keeps_its_variables_unless_expressions_are_evaluated() {
        let path = Path::new(FIXTURES).join("tutorials/pipeCyclic.blockMeshDict");
        let opened = open_dictionary(&path).unwrap();
        assert!(opened.document.has_parametric_expressions);
        assert!(
            !opened.document.model.settings().variables.is_empty(),
            "the tutorial's variables are read"
        );
        let preview = prepare_export(
            &opened.document,
            &path,
            &keeping_loose(),
            &StepTree::default(),
        )
        .unwrap();
        assert!(preview.n_variables > 0);
        assert!(preview.text.contains("halfAngle"), "{}", preview.text);
        assert!(preview.text.contains('$'), "{}", preview.text);
        let evaluating = ExportOptions {
            evaluates_expressions: true,
            ..keeping_loose()
        };
        let preview =
            prepare_export(&opened.document, &path, &evaluating, &StepTree::default()).unwrap();
        assert!(preview.evaluates_expressions);
        assert!(!preview.text.contains("halfAngle"), "{}", preview.text);
        assert!(!preview.text.contains('$'), "{}", preview.text);
    }

    #[test]
    fn a_missing_file_and_a_broken_file_give_errors_not_panics() {
        let folder = scratch_folder("broken");
        let missing = folder.join("nothing_here");
        assert!(matches!(
            open_dictionary(&missing),
            Err(OpenError::Read { .. })
        ));
        let broken = folder.join("blockMeshDict");
        std::fs::write(&broken, "vertices ((0 0 0)").unwrap();
        let error = open_dictionary(&broken).unwrap_err();
        assert!(matches!(error, OpenError::Import { .. }));
        assert!(
            error
                .to_report()
                .message
                .to_string()
                .contains("could not be opened")
        );
    }

    #[test]
    fn an_export_round_trips_and_keeps_the_replaced_file() {
        let folder = scratch_folder("export");
        let original = folder.join("blockMeshDict");
        std::fs::copy(
            Path::new(FIXTURES).join("variant_units.blockMeshDict"),
            &original,
        )
        .unwrap();
        let opened = open_dictionary(&original).unwrap();

        let preview = prepare_export(
            &opened.document,
            &original,
            &keeping_loose(),
            &StepTree::default(),
        )
        .unwrap();
        assert!(preview.does_replace_file);
        let written = write_export(&preview).unwrap();
        assert_eq!(written.backup, Some(preview.backup_path()));

        let reopened = open_dictionary(&original).unwrap();
        assert_eq!(
            reopened.document.model.iter_blocks().count(),
            opened.document.model.iter_blocks().count()
        );
        assert_eq!(
            reopened.document.n_comments_dropped, 0,
            "the export has no comments"
        );
    }
}
