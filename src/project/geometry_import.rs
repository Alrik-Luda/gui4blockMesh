//! Reads a surface file or a STEP file that is to be imported, before anything of the case
//! changes: how large it is, what it holds, and for a STEP file the triangles it becomes.

use std::path::Path;
use std::sync::Arc;

use geometry::{Surface, SurfaceFileError, TriSurface, obj_text, read_surface_bytes};
use glam::DVec3;
use step::{Fineness, StepFile, Triangles};
use text_src::{Message, ReportId, report};

use super::geometry::{STEP_FILE_EXTENSIONS, SURFACE_FILE_EXTENSIONS, extension_of};
use super::short_path;

/// The deviation a STEP file is converted with at first, as a part of its size.
const FIRST_DEVIATION: f64 = 1.0 / 2000.0;
/// The largest turn between two triangles of a converted face, in degrees.
const LARGEST_TURN_DEG: f64 = 15.0;
/// Most edges drawn as a preview.
const MOST_PREVIEW_EDGES: usize = 4000;

/// A STEP file with what it became.
#[derive(Clone)]
pub struct Converted {
    /// The file.
    pub file: Arc<StepFile>,
    /// The largest distance of the triangles from its faces, in its unit.
    pub deviation: f64,
    /// How many faces could not be converted.
    pub n_missing: usize,
    /// The OBJ file to write.
    pub obj: String,
}

/// A file read for importing. Lengths are in the file's unit.
#[derive(Clone)]
pub struct ReadFile {
    /// Its format, as it is shown.
    pub format: &'static str,
    /// The smallest and the largest corner of the box round it.
    pub bounds: [DVec3; 2],
    /// How many triangles it has, or a STEP file became.
    pub n_triangles: usize,
    /// What there is to say about how it is written.
    pub notes: Vec<Message<ReportId>>,
    /// Its sharp edges, for a preview.
    pub edges: Vec<[DVec3; 2]>,
    /// For a STEP file, what it became.
    pub converted: Option<Converted>,
}

/// Reads the file at `path`; a STEP file is converted with a deviation that fits its size.
///
/// # Errors
/// A file of another format, or one that cannot be read, in words.
pub fn read_for_import(path: &Path) -> Result<ReadFile, Message<ReportId>> {
    let extension = extension_of(path);
    let is_step = STEP_FILE_EXTENSIONS.contains(&extension.as_str());
    if !is_step && !SURFACE_FILE_EXTENSIONS.contains(&extension.as_str()) {
        return Err(Message::new(report::geometry::NOT_SURFACE_FILE).with("file", short_path(path)));
    }
    let unreadable = |problem: Message<ReportId>| {
        Message::new(report::geometry::FILE_UNREADABLE)
            .with("file", short_path(path))
            .with_text("error", problem)
    };
    let bytes = std::fs::read(path)
        .map_err(|e| unreadable(SurfaceFileError::Io(e.to_string()).message()))?;
    if is_step {
        let file = StepFile::read(bytes).map_err(|e| unreadable(e.0))?;
        let deviation = rounded(file.size() * FIRST_DEVIATION);
        return convert(&Arc::new(file), deviation, path);
    }
    let file = read_surface_bytes(&extension, &bytes).map_err(|e| unreadable(e.message()))?;
    Ok(ReadFile {
        format: file.format.label(),
        bounds: bounds_of(&file.surface),
        n_triangles: file.surface.n_triangles(),
        notes: file.notes,
        edges: sharp_edges(file.surface),
        converted: None,
    })
}

/// The triangles of the STEP file `file`, read from `path`, no farther than `deviation` from
/// its faces.
///
/// # Errors
/// None of its faces could be converted.
pub fn convert(
    file: &Arc<StepFile>,
    deviation: f64,
    path: &Path,
) -> Result<ReadFile, Message<ReportId>> {
    let triangles = file.triangles(&Fineness {
        deviation,
        angle: LARGEST_TURN_DEG.to_radians(),
    });
    let whole = joined(&triangles);
    if whole.is_empty() {
        return Err(
            Message::new(report::geometry::STEP_NOTHING_CONVERTED).with("file", short_path(path))
        );
    }
    let name = path.file_name().map(|n| n.to_string_lossy().into_owned());
    let comments = [
        format!(
            "Converted by gui4blockMesh from {}",
            name.unwrap_or_default()
        ),
        format!(
            "1 unit = {} m, at most {deviation} units from the original faces",
            file.metres_per_unit()
        ),
    ];
    let names = group_names(&triangles);
    let parts: Vec<_> = (triangles.bodies.iter().zip(names))
        .map(|(body, name)| (name, body.points.as_slice(), body.triangles.as_slice()))
        .collect();
    let obj = obj_text(&comments, &parts);
    Ok(ReadFile {
        format: "STEP",
        bounds: bounds_of(&whole),
        n_triangles: whole.n_triangles(),
        notes: Vec::new(),
        edges: sharp_edges(whole),
        converted: Some(Converted {
            file: Arc::clone(file),
            deviation,
            n_missing: triangles.n_missing,
            obj,
        }),
    })
}

/// All bodies as one surface.
fn joined(triangles: &Triangles) -> TriSurface {
    let (mut points, mut all) = (Vec::new(), Vec::new());
    for body in &triangles.bodies {
        let n = points.len() as u32;
        points.extend_from_slice(&body.points);
        all.extend(body.triangles.iter().map(|t| t.map(|i| i + n)));
    }
    TriSurface::new(points, all).unwrap_or_default()
}

/// A word for each body, all different: its name in the file, else `body`.
fn group_names(triangles: &Triangles) -> Vec<String> {
    let mut taken: Vec<String> = Vec::new();
    for body in &triangles.bodies {
        let name = if body.name.is_empty() {
            "body"
        } else {
            // A dot starts an extension for `free_name`; here it is part of the name.
            &body.name.replace('.', "_")
        };
        let name = super::geometry::free_name(name, &taken);
        taken.push(name);
    }
    taken
}

fn bounds_of(surface: &TriSurface) -> [DVec3; 2] {
    let (low, high) = surface.bounds().unwrap_or_default();
    [low, high]
}

/// The edges of `surface` where it turns sharply or ends, or the outline of the box round it
/// if there are none or too many.
fn sharp_edges(surface: TriSurface) -> Vec<[DVec3; 2]> {
    let [low, high] = bounds_of(&surface);
    let Surface::Triangles(index) = Surface::from_triangles(surface) else {
        return Vec::new();
    };
    let n = index.n_feature_edge_sides();
    if n == 0 || n > 2 * MOST_PREVIEW_EDGES {
        return box_edges([low, high]);
    }
    let surface = index.surface();
    let mut edges: Vec<[u32; 2]> = (surface.triangles().iter().enumerate())
        .flat_map(|(t, corners)| (0..3).map(move |i| (t, i, corners)))
        .filter(|(t, i, _)| index.is_feature_edge(*t, *i))
        .map(|(_, i, corners)| {
            let (a, b) = (corners[i], corners[(i + 1) % 3]);
            [a.min(b), a.max(b)]
        })
        .collect();
    edges.sort_unstable();
    edges.dedup();
    (edges.into_iter())
        .map(|ends| ends.map(|i| surface.points()[i as usize]))
        .collect()
}

/// The twelve edges of a box.
fn box_edges([low, high]: [DVec3; 2]) -> Vec<[DVec3; 2]> {
    let corner = |i: usize| {
        let pick = |axis: usize| {
            if i >> axis & 1 == 0 {
                low[axis]
            } else {
                high[axis]
            }
        };
        DVec3::new(pick(0), pick(1), pick(2))
    };
    (0..8usize)
        .flat_map(|i| (0..3).map(move |axis| (i, i | 1 << axis)))
        .filter(|(a, b)| a != b)
        .map(|(a, b)| [corner(a), corner(b)])
        .collect()
}

/// `length` with one digit that counts: 0.0437 becomes 0.04.
fn rounded(length: f64) -> f64 {
    format!("{length:.0e}").parse().unwrap_or(length)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn step_fixture(name: &str) -> std::path::PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("crates/step/tests/fixtures")
            .join(name)
    }

    #[test]
    fn a_step_file_becomes_an_obj_with_a_group_for_each_body() {
        let read = read_for_import(&step_fixture("assembly.step")).expect("read");
        let converted = read.converted.expect("converted");
        assert_eq!(converted.n_missing, 0);
        assert_eq!(converted.deviation, 0.04, "80 mm / 2000");
        let back = read_surface_bytes("obj", converted.obj.as_bytes()).expect("an OBJ file");
        assert_eq!(back.surface.n_triangles(), read.n_triangles);
        assert_eq!(back.region_names.len(), 5, "{:?}", back.region_names);
        assert!(back.notes.is_empty(), "{:?}", back.notes);
        let finer = convert(&converted.file, 0.001, Path::new("assembly.step")).expect("finer");
        assert!(finer.n_triangles > 2 * read.n_triangles);
    }

    #[test]
    fn a_box_is_previewed_by_its_twelve_edges() {
        let read = read_for_import(&step_fixture("box.step")).expect("read");
        assert_eq!(read.edges.len(), 12);
        assert_eq!(read.bounds[1], DVec3::new(5.0, 10.0, 15.0));
        assert_eq!(box_edges(read.bounds).len(), 12);
    }

    #[test]
    fn other_files_are_refused_in_words() {
        let problem = |path: &Path| read_for_import(path).err().expect("refused").to_string();
        assert!(problem(Path::new("a.txt")).contains("STEP"));
        assert!(problem(Path::new("gone.step")).contains("gone.step"));
    }
}
