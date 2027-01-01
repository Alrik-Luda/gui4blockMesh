//! The surfaces of the open dictionary's `geometry` entries, read from its case.
//!
//! Each entry becomes a [`GeometryItem`]: a [`Surface`] the viewport can show, or the reason
//! there is none. Shapes come straight from the entry; a `triSurface` entry names a file,
//! which is looked up as OpenFOAM 14 looks it up (`constant/geometry`, else
//! `constant/triSurface`) and read (STL in ASCII or binary, OBJ). Reading never changes the
//! model, and nothing here is written back: the dictionary keeps its entries as they were.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use diagnostics::{Report, ReportSource, Severity};
use dialects::openfoam14::surface_spec;
use foam_io::{GeometryFileLocation, find_geometry_file};
use geometry::{
    GeometryEntry, GeometryShape, SpecProblem, Surface, SurfaceFormat, SurfaceSpec,
    read_surface_bytes, readable_extension,
};

use super::short_path;
use text_src::{Message, ReportId, report};

/// The surface file extensions a geometry entry can name and the viewport can read.
pub const SURFACE_FILE_EXTENSIONS: [&str; 2] = ["stl", "obj"];

/// The extensions of STEP files, which are converted when they are imported.
pub const STEP_FILE_EXTENSIONS: [&str; 2] = ["step", "stp"];

/// The extension of `path` in small letters, empty if it has none.
pub fn extension_of(path: &Path) -> String {
    path.extension()
        .map(|e| e.to_string_lossy().to_lowercase())
        .unwrap_or_default()
}

/// How a surface file the user picked becomes a geometry entry of the case.
#[derive(Clone, Debug, PartialEq)]
pub struct AddedSurface {
    /// The new entry: `type triSurface; file "<name>";`.
    pub entry: GeometryEntry,
    /// The copy to make first, from the picked file into the case's geometry folder; `None`
    /// if the file is there already.
    pub copy: Option<(PathBuf, PathBuf)>,
}

/// Plans adding the surface file `picked` to the case at `case_folder` as a new geometry
/// entry, named after the file and unlike every name in `taken`; `metres_per_unit` is the
/// dictionary's scale. blockMesh finds surface files only in the case's geometry folder
/// ([`foam_io::geometry_folder_of`]), so a file from anywhere else is copied there; a
/// different file of the same name there is never overwritten.
///
/// # Errors
/// Not an STL or OBJ file, or a different file of that name in the geometry folder, in words.
pub fn plan_added_surface(
    case_folder: &Path,
    picked: &Path,
    taken: &[String],
    metres_per_unit: f64,
) -> Result<AddedSurface, Message<ReportId>> {
    if !SURFACE_FILE_EXTENSIONS.contains(&extension_of(picked).as_str()) {
        return Err(
            Message::new(report::geometry::NOT_SURFACE_FILE).with("file", short_path(picked))
        );
    }
    let file_name = picked
        .file_name()
        .ok_or(Message::new(report::geometry::NO_FILE_CHOSEN))?
        .to_string_lossy()
        .into_owned();
    let folder = foam_io::geometry_folder_of(case_folder);
    let target = folder.join(&file_name);
    let is_target =
        |path: &Path| std::fs::canonicalize(path).ok() == std::fs::canonicalize(&target).ok();
    let copy = if target.is_file() {
        let is_same =
            is_target(picked) || std::fs::read(picked).ok() == std::fs::read(&target).ok();
        if !is_same {
            return Err(Message::new(report::geometry::FILE_NAME_TAKEN)
                .with("file_name", file_name)
                .with("folder", short_path(&folder)));
        }
        None
    } else {
        Some((picked.to_path_buf(), target))
    };
    let name = free_name(&file_name, taken);
    Ok(AddedSurface {
        entry: surface_file_entry(name, &file_name, metres_per_unit, metres_per_unit),
        copy,
    })
}

/// The entry `name` for the surface file `file_name`, whose numbers are in units of
/// `metres_per_file_unit` metres, in a dictionary of `metres_per_unit`: `type triSurface;
/// file "<name>";` and, if the units differ, `scale`, which blockMesh applies to the file
/// before it scales everything as the dictionary says.
pub fn surface_file_entry(
    name: String,
    file_name: &str,
    metres_per_file_unit: f64,
    metres_per_unit: f64,
) -> GeometryEntry {
    let mut entries = vec![("file".to_string(), format!("\"{file_name}\""))];
    let scale = metres_per_file_unit / metres_per_unit;
    if (scale - 1.0).abs() > 1e-9 {
        // 0.001 / 0.0254 and the like end in rounding errors: twelve digits are enough.
        let digits: f64 = format!("{scale:.11e}").parse().unwrap_or(scale);
        entries.push(("scale".to_string(), digits.to_string()));
    }
    GeometryEntry {
        name,
        shape: GeometryShape::External {
            type_name: "triSurface".to_string(),
            entries,
            sub_dicts: Vec::new(),
            authored_scale: metres_per_unit,
        },
    }
}

/// A name for the geometry of `file_name`: its stem as one word, unlike every one in `taken`.
pub fn free_name(file_name: &str, taken: &[String]) -> String {
    let stem: String = Path::new(file_name)
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_default()
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '_' {
                c
            } else {
                '_'
            }
        })
        .collect();
    let stem = if stem.chars().next().is_none_or(|c| c.is_ascii_digit()) {
        format!("surface_{stem}")
    } else {
        stem
    };
    std::iter::once(stem.clone())
        .chain((2..).map(|n| format!("{stem}_{n}")))
        .find(|candidate| !taken.contains(candidate))
        .unwrap_or(stem)
}

/// The file a surface was read from.
#[derive(Clone, Debug, PartialEq)]
pub struct SourceFile {
    /// The file.
    pub path: PathBuf,
    /// How it was written.
    pub format: SurfaceFormat,
    /// How many triangles it holds.
    pub n_triangles: usize,
    /// How many distinct points it holds.
    pub n_points: usize,
}

/// What became of one geometry entry.
#[derive(Clone, Debug, PartialEq)]
pub enum GeometryState {
    /// It has a surface.
    Ready {
        /// The surface, in metres.
        surface: Arc<Surface>,
        /// The file it was read from; `None` for a shape the entry describes completely.
        source: Option<SourceFile>,
    },
    /// Its type is kept as written and not shown (`plate`, `extrudedCircle`, ...).
    NotShown,
    /// It should have a surface but has none; why, as a sentence.
    Failed(Message<ReportId>),
}

/// One entry of the dictionary's geometry as the viewport has it.
#[derive(Clone, Debug, PartialEq)]
pub struct GeometryItem {
    /// The entry's name, which projections refer to.
    pub name: String,
    /// The entry's `type` word as the dictionary has it.
    pub type_word: String,
    /// Its surface, or why it has none.
    pub state: GeometryState,
}

impl GeometryItem {
    /// The surface, if the entry has one.
    pub fn surface(&self) -> Option<&Arc<Surface>> {
        match &self.state {
            GeometryState::Ready { surface, .. } => Some(surface),
            _ => None,
        }
    }
}

/// The surfaces of a dictionary's geometry entries, with what they were read from.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct CaseGeometry {
    case_folder: PathBuf,
    entries: Vec<GeometryEntry>,
    items: Vec<GeometryItem>,
}

impl CaseGeometry {
    /// Reads the surfaces of `entries` from the case at `case_folder`. Returns them with a
    /// report for every file read and everything that went wrong; never fails as a whole.
    pub fn load(case_folder: &Path, entries: &[GeometryEntry]) -> (Self, Vec<Report>) {
        let mut reports = Vec::new();
        let items = entries
            .iter()
            .map(|entry| GeometryItem {
                name: entry.name.clone(),
                type_word: type_word_of(entry).to_string(),
                state: load_entry(case_folder, entry, &mut reports),
            })
            .collect();
        let geometry = Self {
            case_folder: case_folder.to_path_buf(),
            entries: entries.to_vec(),
            items,
        };
        (geometry, reports)
    }

    /// True if this is what [`Self::load`] gives for `case_folder` and `entries` (as long as
    /// the files stay as they are), so nothing needs reading again.
    pub fn is_for(&self, case_folder: &Path, entries: &[GeometryEntry]) -> bool {
        self.case_folder == case_folder && self.entries == entries
    }

    /// The entries, in dictionary order.
    pub fn items(&self) -> &[GeometryItem] {
        &self.items
    }

    /// The surface of the entry called `name`, if it has one.
    pub fn surface(&self, name: &str) -> Option<&Arc<Surface>> {
        self.items
            .iter()
            .find(|item| item.name == name)
            .and_then(GeometryItem::surface)
    }

    /// True if there is no entry at all.
    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }

    /// How many triangles the surface files hold together.
    pub fn n_file_triangles(&self) -> usize {
        self.items
            .iter()
            .filter_map(|item| match &item.state {
                GeometryState::Ready {
                    source: Some(source),
                    ..
                } => Some(source.n_triangles),
                _ => None,
            })
            .sum()
    }
}

/// The `type` word of an entry as the dictionary has it (as the writer writes it for the
/// shapes the model holds as numbers).
fn type_word_of(entry: &GeometryEntry) -> &str {
    match &entry.shape {
        GeometryShape::Box { .. } => "box",
        GeometryShape::Sphere { .. } => "sphere",
        GeometryShape::Cylinder { .. } => "cylinder",
        GeometryShape::External { type_name, .. } => type_name,
    }
}

/// The surface of one entry, or why it has none; reports go to `reports`.
fn load_entry(
    case_folder: &Path,
    entry: &GeometryEntry,
    reports: &mut Vec<Report>,
) -> GeometryState {
    let name = &entry.name;
    let mut report = |severity: Severity, message: Message<ReportId>| {
        reports.push(Report::new(severity, ReportSource::Geometry, message));
    };
    let (file_name, metres_per_file_unit) = match surface_spec(entry) {
        Ok(SurfaceSpec::Shape(surface)) => {
            return GeometryState::Ready {
                surface: Arc::new(surface),
                source: None,
            };
        }
        Ok(SurfaceSpec::File {
            file_name,
            metres_per_file_unit,
        }) => (file_name, metres_per_file_unit),
        Err(SpecProblem::TypeNotShown(_)) => return GeometryState::NotShown,
        Err(SpecProblem::Invalid(problem)) => {
            report(
                Severity::Warning,
                Message::new(report::geometry::NOT_SHOWN)
                    .with("name", name)
                    .with_text("problem", problem.clone()),
            );
            return GeometryState::Failed(problem);
        }
    };
    let path = match find_geometry_file(case_folder, &file_name) {
        GeometryFileLocation::Found(path) => path,
        GeometryFileLocation::FoundElsewhere { found, expected } => {
            report(
                Severity::Warning,
                Message::new(report::geometry::FOUND_ELSEWHERE)
                    .with("name", name)
                    .with("file", &file_name)
                    .with("folder", folder_text(&found))
                    .with("expected", short_path(&expected)),
            );
            found
        }
        GeometryFileLocation::Missing(expected) => {
            let is_in_a_case = case_folder.join("constant").is_dir();
            let (severity, problem) = if is_in_a_case {
                (
                    Severity::Error,
                    Message::new(report::geometry::FILE_MISSING).with("path", expected.display()),
                )
            } else {
                (
                    Severity::Warning,
                    Message::new(report::geometry::NOT_IN_CASE).with("file", &file_name),
                )
            };
            report(
                severity,
                Message::new(report::geometry::NOT_SHOWN)
                    .with("name", name)
                    .with_text("problem", problem.clone()),
            );
            return GeometryState::Failed(problem);
        }
    };
    // The file is read here; `geometry` only turns bytes into a surface.
    let read = readable_extension(&path).and_then(|extension| {
        let bytes =
            std::fs::read(&path).map_err(|e| geometry::SurfaceFileError::Io(e.to_string()))?;
        read_surface_bytes(&extension, &bytes)
    });
    let file = match read {
        Ok(file) => file,
        Err(error) => {
            let problem = Message::new(report::geometry::FILE_UNREADABLE)
                .with("file", &file_name)
                .with_text("error", error.message());
            let severity = match error {
                geometry::SurfaceFileError::UnsupportedFormat(_) => Severity::Warning,
                _ => Severity::Error,
            };
            report(
                severity,
                Message::new(report::geometry::NOT_SHOWN)
                    .with("name", name)
                    .with_text("problem", problem.clone()),
            );
            return GeometryState::Failed(problem);
        }
    };
    for note in &file.notes {
        report(
            Severity::Warning,
            Message::new(report::geometry::FILE_NOTE)
                .with("name", name)
                .with("file", &file_name)
                .with_text("note", note.clone()),
        );
    }
    let source = SourceFile {
        path: path.clone(),
        format: file.format,
        n_triangles: file.surface.n_triangles(),
        n_points: file.surface.points().len(),
    };
    report(
        Severity::Note,
        Message::new(report::geometry::FILE_READ)
            .with("name", name)
            .with("file", &file_name)
            .with("format", file.format.label())
            .with_text(
                "triangles",
                Message::new(report::count::TRIANGLES).with("n", source.n_triangles),
            )
            .with("folder", folder_text(&path)),
    );
    GeometryState::Ready {
        surface: Arc::new(Surface::from_triangles(
            file.surface.scaled(metres_per_file_unit),
        )),
        source: Some(source),
    }
}

/// The last two folders of a file's path, enough to tell `constant/geometry` from
/// `constant/triSurface`.
fn folder_text(file: &Path) -> String {
    (file.parent()).map_or_else(String::new, |folder| super::last_parts(folder, 2))
}

#[cfg(test)]
mod tests {
    use glam::DVec3;

    use super::*;

    /// A case folder with a `constant` folder, for one test.
    fn scratch_case(name: &str) -> PathBuf {
        let case = std::env::temp_dir()
            .join("gui4blockmesh_case_geometry_tests")
            .join(format!("{}_{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&case);
        std::fs::create_dir_all(case.join("constant")).unwrap();
        case
    }

    fn put(case: &Path, file: &str, content: &[u8]) {
        let path = case.join(file);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, content).unwrap();
    }

    fn file_entry(name: &str, pairs: &[(&str, &str)]) -> GeometryEntry {
        GeometryEntry {
            name: name.to_string(),
            shape: GeometryShape::External {
                type_name: "triSurface".to_string(),
                entries: pairs
                    .iter()
                    .map(|(k, v)| (k.to_string(), v.to_string()))
                    .collect(),
                authored_scale: 0.001,
                sub_dicts: Vec::new(),
            },
        }
    }

    const TRIANGLE_OBJ: &[u8] = b"v 0 0 0\nv 1000 0 0\nv 0 1000 0\nf 1 2 3\n";

    #[test]
    fn a_file_is_read_from_the_geometry_folder_and_scaled_to_metres() {
        let case = scratch_case("read");
        put(&case, "constant/geometry/plate.obj", TRIANGLE_OBJ);
        let entries = [file_entry("plate", &[("file", "\"plate.obj\"")])];
        let (geometry, reports) = CaseGeometry::load(&case, &entries);
        let Some(Surface::Triangles(surface)) = geometry.surface("plate").map(Arc::as_ref) else {
            panic!("no surface: {reports:?}");
        };
        assert_eq!(
            surface.surface().points()[1],
            DVec3::X,
            "1000 file units at scale 0.001"
        );
        assert_eq!(geometry.n_file_triangles(), 1);
        assert_eq!(reports.len(), 1);
        assert_eq!(reports[0].severity, Severity::Note);
        assert_eq!(
            reports[0].message.to_string(),
            "Geometry `plate`: read plate.obj (OBJ, 1 triangle) from constant/geometry."
        );
        assert!(geometry.is_for(&case, &entries));
        assert!(!geometry.is_for(&case, &[]));
        let _ = std::fs::remove_dir_all(&case);
    }

    #[test]
    fn tri_surface_is_the_fallback_folder_and_a_mixed_case_is_warned_about() {
        let case = scratch_case("fallback");
        let stl = geometry::binary_stl_bytes(
            "wing",
            &[
                [DVec3::ZERO, DVec3::X, DVec3::Y],
                [DVec3::X, DVec3::ONE, DVec3::Y],
            ],
        );
        put(&case, "constant/triSurface/wing.stl", &stl);
        let entries = [file_entry("wing", &[("file", "\"wing.stl\"")])];
        let (geometry, reports) = CaseGeometry::load(&case, &entries);
        assert!(geometry.surface("wing").is_some());
        assert_eq!(
            reports[0].message.to_string(),
            "Geometry `wing`: read wing.stl (binary STL, 2 triangles) from constant/triSurface."
        );

        put(&case, "constant/geometry/other.obj", TRIANGLE_OBJ);
        let (geometry, reports) = CaseGeometry::load(&case, &entries);
        assert!(geometry.surface("wing").is_some(), "shown anyway");
        assert_eq!(reports[0].severity, Severity::Warning);
        assert!(
            reports[0]
                .message
                .to_string()
                .contains("is in constant/triSurface, but OpenFOAM 14 looks for"),
            "{}",
            reports[0].message
        );
        let _ = std::fs::remove_dir_all(&case);
    }

    #[test]
    fn a_missing_file_is_an_error_in_a_case_and_a_warning_outside_one() {
        let case = scratch_case("missing");
        let entries = [file_entry("gone", &[])];
        let (geometry, reports) = CaseGeometry::load(&case, &entries);
        assert!(geometry.surface("gone").is_none());
        assert_eq!(reports[0].severity, Severity::Error);
        assert!(reports[0].message.to_string().contains("blockMesh stops"));
        assert!(
            // The message shows the path with the system's own separators.
            matches!(&geometry.items()[0].state, GeometryState::Failed(why)
                if why.to_string().replace('\\', "/").contains("constant/geometry/gone"))
        );
        let loose = case.join("loose");
        std::fs::create_dir_all(&loose).unwrap();
        let (_, reports) = CaseGeometry::load(&loose, &entries);
        assert_eq!(reports[0].severity, Severity::Warning);
        assert!(
            reports[0]
                .message
                .to_string()
                .contains("not in a case folder")
        );
        let _ = std::fs::remove_dir_all(&case);
    }

    #[test]
    fn a_broken_file_another_format_and_another_type_each_say_so() {
        let case = scratch_case("broken");
        put(
            &case,
            "constant/geometry/bad.stl",
            b"solid bad\nvertex 0 0\n",
        );
        put(
            &case,
            "constant/geometry/curve.vtk",
            b"# vtk DataFile Version 2.0\n",
        );
        let entries = [
            file_entry("bad", &[("file", "\"bad.stl\"")]),
            file_entry("curve", &[("file", "\"curve.vtk\"")]),
            GeometryEntry {
                name: "inlet".to_string(),
                shape: GeometryShape::External {
                    type_name: "plate".to_string(),
                    entries: vec![],
                    authored_scale: 1.0,
                    sub_dicts: Vec::new(),
                },
            },
            GeometryEntry {
                name: "ball".to_string(),
                shape: GeometryShape::Sphere {
                    centre: DVec3::ZERO,
                    radius: 0.0,
                },
            },
        ];
        let (geometry, reports) = CaseGeometry::load(&case, &entries);
        let messages: Vec<String> = reports.iter().map(|r| r.message.to_string()).collect();
        assert_eq!(
            messages,
            [
                "Geometry `bad` is not shown: bad.stl could not be read: line 2: a vertex \
                 needs three coordinates.",
                "Geometry `curve` is not shown: curve.vtk could not be read: `.vtk` files are \
                 not read yet (STL and OBJ are).",
                "Geometry `ball` is not shown: its radius 0 is not a positive number.",
            ]
        );
        assert_eq!(reports[0].severity, Severity::Error);
        assert_eq!(reports[1].severity, Severity::Warning);
        assert_eq!(geometry.items()[2].state, GeometryState::NotShown);
        assert_eq!(geometry.items()[2].type_word, "plate");
        let _ = std::fs::remove_dir_all(&case);
    }

    #[test]
    fn a_picked_surface_from_outside_the_case_is_copied_into_its_geometry_folder() {
        let case = scratch_case("added_outside");
        let outside = scratch_case("added_outside_source");
        put(&outside, "my part.obj", b"v 0 0 0\n");
        let picked = outside.join("my part.obj");
        let plan = plan_added_surface(&case, &picked, &["my_part".to_string()], 0.001).unwrap();
        assert_eq!(plan.entry.name, "my_part_2", "a word, and not a name taken");
        assert_eq!(
            plan.copy,
            Some((picked.clone(), case.join("constant/geometry/my part.obj"))),
            "constant/geometry, as OpenFOAM 14 looks there without either folder"
        );
        let GeometryShape::External {
            type_name,
            entries,
            authored_scale,
            ..
        } = &plan.entry.shape
        else {
            panic!("a triSurface entry");
        };
        assert_eq!(type_name, "triSurface");
        assert_eq!(
            entries,
            &vec![("file".to_string(), "\"my part.obj\"".to_string())]
        );
        assert_eq!(*authored_scale, 0.001);
    }

    #[test]
    fn a_surface_already_in_the_case_is_used_where_it_is_and_nothing_is_overwritten() {
        let case = scratch_case("added_inside");
        put(
            &case,
            "constant/triSurface/3d.stl",
            b"solid a\nendsolid a\n",
        );
        let inside = case.join("constant/triSurface/3d.stl");
        let plan = plan_added_surface(&case, &inside, &[], 1.0).unwrap();
        assert_eq!(
            plan.copy, None,
            "triSurface is the folder in use without geometry/"
        );
        assert_eq!(
            plan.entry.name, "surface_3d",
            "a keyword cannot start with a digit"
        );
        let outside = scratch_case("added_clash");
        put(&outside, "3d.stl", b"solid other\nendsolid other\n");
        let problem = plan_added_surface(&case, &outside.join("3d.stl"), &[], 1.0).unwrap_err();
        assert!(
            problem.to_string().contains("a different 3d.stl"),
            "{problem}"
        );
        put(&outside, "same/3d.stl", b"solid a\nendsolid a\n");
        assert_eq!(
            plan_added_surface(&case, &outside.join("same/3d.stl"), &[], 1.0)
                .unwrap()
                .copy,
            None,
            "the same file is there already"
        );
        assert!(
            plan_added_surface(&case, &outside.join("notes.txt"), &[], 1.0)
                .unwrap_err()
                .to_string()
                .contains("not a STEP, STL or OBJ")
        );
    }
}
