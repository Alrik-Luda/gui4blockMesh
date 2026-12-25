//! The local blockMesh harness (developer-only, never shipped).
//!
//! Every fixture in `tests/fixtures/blockMeshDict` is meshed twice with OpenFOAM 14: once as
//! written ("original") and once after a round trip through gui4blockMesh, i.e. imported into
//! the model and exported again ("exported"). Both runs go through `blockMesh` and
//! `checkMesh`, and the two meshes are compared: points, cell count, internal faces, and every
//! patch with its type and faces.
//!
//! # Running it
//!
//! ```text
//! source /opt/openfoam14/etc/bashrc          # or wherever OpenFOAM 14 lives
//! cargo test -p dialects --test blockmesh_harness -- --nocapture
//! ```
//!
//! Without `blockMesh` on the `PATH` the test prints a notice and passes, so ordinary
//! `cargo test` runs (and GitHub CI) are unaffected. Set `GUI4BLOCKMESH_REQUIRE_OPENFOAM=1` to
//! turn the skip into a failure.
//!
//! The cases, the logs of both tools and `report.md` are kept under
//! `target/tmp/blockmesh_harness/` for inspection. Fixtures that need geometry files
//! (`curve2.vtk`, `cone.obj`) take them from `tests/fixtures/blockMeshDict/geometry/` and are
//! skipped when a file is missing there.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::fmt::Write as _;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use dialects::openfoam14::OpenFoam14;
use dialects::{Dialect, ExportOptions};
use foam_dict::{MemoryIncludes, Value};

/// Folder of the syntax fixtures.
const FIXTURE_FOLDER: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../tests/fixtures/blockMeshDict"
);

/// Environment variable that turns a missing OpenFOAM into a failure.
const REQUIRE_OPENFOAM_VARIABLE: &str = "GUI4BLOCKMESH_REQUIRE_OPENFOAM";

/// Minimal `system/controlDict`; blockMesh and checkMesh only need the time settings.
const CONTROL_DICT_TEXT: &str = r#"FoamFile
{
    format      ascii;
    class       dictionary;
    location    "system";
    object      controlDict;
}

startFrom       startTime;
startTime       0;
stopAt          endTime;
endTime         1;
deltaT          1;
writeControl    timeStep;
writeInterval   1;
writeFormat     ascii;
writePrecision  12;
writeCompression off;
"#;

/// One fixture and what it needs.
struct FixtureCase {
    /// File name in the fixture folder.
    dict_file_name: &'static str,
    /// Files included with `#include`, copied next to the dictionary.
    included_file_names: &'static [&'static str],
    /// Geometry files the dictionary refers to, looked up in `geometry/`.
    geometry_file_names: &'static [&'static str],
    /// The original uses syntax OpenFOAM 14 may reject (deprecated entries).
    may_original_fail: bool,
}

/// All fixtures, in report order.
const FIXTURE_CASES: &[FixtureCase] = &[
    FixtureCase {
        dict_file_name: "master.blockMeshDict",
        included_file_names: &[],
        geometry_file_names: &[],
        may_original_fail: false,
    },
    FixtureCase {
        dict_file_name: "variant_units.blockMeshDict",
        included_file_names: &[],
        geometry_file_names: &[],
        may_original_fail: false,
    },
    FixtureCase {
        dict_file_name: "variant_scale.blockMeshDict",
        included_file_names: &[],
        geometry_file_names: &[],
        may_original_fail: false,
    },
    FixtureCase {
        dict_file_name: "variant_convertToMeters.blockMeshDict",
        included_file_names: &[],
        geometry_file_names: &[],
        may_original_fail: false,
    },
    FixtureCase {
        dict_file_name: "variant_legacy_patches.blockMeshDict",
        included_file_names: &[],
        geometry_file_names: &[],
        may_original_fail: true,
    },
    FixtureCase {
        dict_file_name: "variant_macros.blockMeshDict",
        included_file_names: &["macros_include.dict"],
        geometry_file_names: &[],
        may_original_fail: false,
    },
    FixtureCase {
        dict_file_name: "variant_external_geometry.blockMeshDict",
        included_file_names: &[],
        geometry_file_names: &["curve2.vtk"],
        may_original_fail: false,
    },
    FixtureCase {
        dict_file_name: "variant_external_sweep_cone.blockMeshDict",
        included_file_names: &[],
        geometry_file_names: &["cone.obj"],
        may_original_fail: false,
    },
];

/// What one mesh run produced.
#[derive(Debug, Default)]
struct RunOutcome {
    /// blockMesh exited cleanly without a fatal error.
    did_block_mesh_succeed: bool,
    /// checkMesh said "Mesh OK."; `None` if it did not run.
    did_check_mesh_pass: Option<bool>,
    /// The lines around a fatal error or the failed checks, for the report.
    problem_excerpt: Option<String>,
    /// The mesh read back from `constant/polyMesh`.
    mesh: Option<MeshSummary>,
}

/// The parts of a polyMesh that must agree between the original and the exported run.
#[derive(Debug, PartialEq)]
struct MeshSummary {
    points: Vec<[f64; 3]>,
    n_cells: usize,
    n_internal_faces: usize,
    /// Patch name → (type, faces as sorted point labels).
    patches: BTreeMap<String, (String, BTreeSet<Vec<usize>>)>,
}

/// Result of one fixture.
struct FixtureReport {
    name: &'static str,
    skip_reason: Option<String>,
    original: RunOutcome,
    exported: RunOutcome,
    differences: Vec<String>,
    failures: Vec<String>,
}

/// Finds an executable on the `PATH`.
fn find_on_path(program: &str) -> Option<PathBuf> {
    std::env::var_os("PATH").and_then(|paths| {
        std::env::split_paths(&paths)
            .map(|folder| folder.join(program))
            .find(|candidate| candidate.is_file())
    })
}

/// Creates `case/system`, writes the dictionary and the controlDict, and copies extra files.
fn write_case(case_folder: &Path, dict_text: &str, fixture: &FixtureCase, geometry_folder: &Path) {
    let _ = fs::remove_dir_all(case_folder);
    let system_folder = case_folder.join("system");
    fs::create_dir_all(&system_folder).unwrap();
    fs::write(system_folder.join("controlDict"), CONTROL_DICT_TEXT).unwrap();
    fs::write(system_folder.join("blockMeshDict"), dict_text).unwrap();
    for name in fixture.included_file_names {
        fs::copy(
            Path::new(FIXTURE_FOLDER).join(name),
            system_folder.join(name),
        )
        .unwrap();
    }
    if !fixture.geometry_file_names.is_empty() {
        let target = case_folder.join("constant").join("geometry");
        fs::create_dir_all(&target).unwrap();
        for name in fixture.geometry_file_names {
            fs::copy(geometry_folder.join(name), target.join(name)).unwrap();
        }
    }
}

/// Runs one OpenFOAM tool on a case, keeps its log as `log.<tool>`, and returns the output.
fn run_tool(tool: &Path, case_folder: &Path, region: Option<&str>) -> (bool, String) {
    let tool_name = tool.file_name().unwrap().to_string_lossy().into_owned();
    let mut command = Command::new(tool);
    command.arg("-case").arg(case_folder);
    if let Some(region) = region {
        command.arg("-region").arg(region);
    }
    let output = command
        .output()
        .unwrap_or_else(|e| panic!("could not start {tool_name}: {e}"));
    let mut text = String::from_utf8_lossy(&output.stdout).into_owned();
    text.push_str(&String::from_utf8_lossy(&output.stderr));
    fs::write(case_folder.join(format!("log.{tool_name}")), &text).unwrap();
    (output.status.success(), text)
}

/// The lines from the first match of `marker` on, at most 14.
fn excerpt_from(text: &str, marker: &str) -> Option<String> {
    let start = text.find(marker)?;
    Some(
        text[start..]
            .lines()
            .take(14)
            .collect::<Vec<_>>()
            .join("\n"),
    )
}

/// Meshes a case with blockMesh and checkMesh and reads the result.
fn mesh_case(block_mesh: &Path, check_mesh: &Path, case_folder: &Path) -> RunOutcome {
    mesh_case_with(block_mesh, Some(check_mesh), case_folder, None)
}

/// Meshes a case; `check_mesh` is skipped when `None` (the tutorial corpus, for speed).
fn mesh_case_with(
    block_mesh: &Path,
    check_mesh: Option<&Path>,
    case_folder: &Path,
    region: Option<&str>,
) -> RunOutcome {
    let (did_exit_cleanly, block_mesh_log) = run_tool(block_mesh, case_folder, region);
    let mut outcome = RunOutcome {
        did_block_mesh_succeed: did_exit_cleanly && !block_mesh_log.contains("FOAM FATAL"),
        ..RunOutcome::default()
    };
    if !outcome.did_block_mesh_succeed {
        outcome.problem_excerpt = excerpt_from(&block_mesh_log, "FOAM FATAL").or_else(|| {
            Some(
                block_mesh_log
                    .lines()
                    .rev()
                    .take(14)
                    .collect::<Vec<_>>()
                    .join("\n"),
            )
        });
        return outcome;
    }
    if let Some(check_mesh) = check_mesh {
        let (_, check_mesh_log) = run_tool(check_mesh, case_folder, region);
        let did_pass = check_mesh_log.contains("Mesh OK.");
        outcome.did_check_mesh_pass = Some(did_pass);
        if !did_pass {
            outcome.problem_excerpt = excerpt_from(&check_mesh_log, "***");
        }
    }
    let constant = case_folder.join("constant");
    let constant = region.map_or(constant.clone(), |r| constant.join(r));
    outcome.mesh = read_mesh_summary(&constant.join("polyMesh"));
    outcome
}

/// Reads a polyMesh file and returns the values of its bare top-level list.
///
/// polyMesh files are a `FoamFile` header followed by `N ( ... )` with no keyword, so the body
/// is wrapped as `body <text>;` and parsed with `foam_dict`.
fn read_poly_mesh_list(path: &Path) -> Option<Vec<Value>> {
    let text = fs::read_to_string(path).ok()?;
    let header_start = text.find("FoamFile")?;
    let header_end = header_start + text[header_start..].find('}')? + 1;
    let wrapped = format!("body {};", &text[header_end..]);
    let dict = foam_dict::parse(&wrapped).ok()?.dict;
    dict.find_values("body").map(<[Value]>::to_vec)
}

/// The items of the list that follows the count.
fn list_items(values: &[Value]) -> Option<&[Value]> {
    values.iter().find_map(Value::as_list)
}

/// The faces of a `faces` file, written either as a `faceList` (`4(0 1 2 3)` per face) or,
/// as OpenFOAM 14 does, as a `faceCompactList`: a list of offsets, then one list of labels.
fn faces_of(values: &[Value]) -> Option<Vec<Vec<usize>>> {
    let lists: Vec<&[Value]> = values.iter().filter_map(Value::as_list).collect();
    let first = lists.first()?;
    if first.iter().all(|v| v.as_list().is_none()) && lists.len() == 2 {
        let offsets: Vec<usize> = first.iter().filter_map(Value::as_usize).collect();
        let labels: Vec<usize> = lists[1].iter().filter_map(Value::as_usize).collect();
        return offsets
            .windows(2)
            .map(|w| labels.get(w[0]..w[1]).map(<[usize]>::to_vec))
            .collect::<Option<Vec<_>>>();
    }
    Some(
        first
            .iter()
            .filter_map(Value::as_list)
            .map(|labels| labels.iter().filter_map(Value::as_usize).collect())
            .collect(),
    )
}

/// Reads points, faces, owner, neighbour and boundary into a summary.
fn read_mesh_summary(poly_mesh_folder: &Path) -> Option<MeshSummary> {
    let point_values = read_poly_mesh_list(&poly_mesh_folder.join("points"))?;
    let points = list_items(&point_values)?
        .iter()
        .map(|p| {
            let c = p.as_list()?;
            Some([
                c.first()?.as_f64()?,
                c.get(1)?.as_f64()?,
                c.get(2)?.as_f64()?,
            ])
        })
        .collect::<Option<Vec<_>>>()?;

    let face_values = read_poly_mesh_list(&poly_mesh_folder.join("faces"))?;
    let faces = faces_of(&face_values)?;

    let owner_values = read_poly_mesh_list(&poly_mesh_folder.join("owner"))?;
    let n_cells = list_items(&owner_values)?
        .iter()
        .filter_map(Value::as_usize)
        .max()?
        + 1;
    let neighbour_values = read_poly_mesh_list(&poly_mesh_folder.join("neighbour"))?;
    let n_internal_faces = list_items(&neighbour_values)?.len();

    let boundary_values = read_poly_mesh_list(&poly_mesh_folder.join("boundary"))?;
    let mut patches = BTreeMap::new();
    for pair in list_items(&boundary_values)?.chunks(2) {
        let (Some(name), Some(Value::Dict(body))) = (pair[0].as_word(), pair.get(1)) else {
            continue;
        };
        let number = |key: &str| body.find_values(key)?.first()?.as_usize();
        let patch_type = body
            .find_values("type")
            .and_then(|v| v.first())
            .and_then(Value::as_word)
            .unwrap_or("?")
            .to_string();
        let (n_faces, start_face) = (number("nFaces")?, number("startFace")?);
        let patch_faces = faces
            .get(start_face..start_face + n_faces)?
            .iter()
            .map(|face| {
                let mut sorted = face.clone();
                sorted.sort_unstable();
                sorted
            })
            .collect();
        patches.insert(name.to_string(), (patch_type, patch_faces));
    }
    Some(MeshSummary {
        points,
        n_cells,
        n_internal_faces,
        patches,
    })
}

/// Relative distance below which two points count as the same (OpenFOAM writes at least
/// 6 significant digits; the harness controlDict asks for 12).
const POINT_MATCH_TOLERANCE: f64 = 1e-8;

/// Finds, for every point of `from`, the point of `to` at the same position (within the
/// tolerance, relative to the mesh size), using a hash grid with neighbour search.
fn match_points(from: &[[f64; 3]], to: &[[f64; 3]]) -> Vec<Option<usize>> {
    match_points_all(from, to)
        .into_iter()
        .map(|candidates| candidates.first().copied())
        .collect()
}

/// For every point, the lowest index of a point at the same position (itself if none).
///
/// Unmerged interfaces (non-conformal couples, separate block groups that touch) have two
/// points at one position. Which of the two a position match picks is arbitrary, so faces
/// are compared through these classes rather than through single points.
fn coincidence_classes(points: &[[f64; 3]]) -> Vec<usize> {
    let matches = match_points_all(points, points);
    matches
        .iter()
        .enumerate()
        .map(|(index, candidates)| candidates.iter().copied().min().unwrap_or(index))
        .collect()
}

/// Every point of `to` within the tolerance of each point of `from`.
fn match_points_all(from: &[[f64; 3]], to: &[[f64; 3]]) -> Vec<Vec<usize>> {
    let size = from
        .iter()
        .chain(to)
        .flat_map(|p| p.iter().map(|c| c.abs()))
        .fold(0.0, f64::max);
    let tolerance = (POINT_MATCH_TOLERANCE * size).max(1e-300);
    let cell_of = |p: &[f64; 3]| p.map(|c| (c / tolerance).floor() as i64);
    let mut grid: HashMap<[i64; 3], Vec<usize>> = HashMap::new();
    for (index, point) in to.iter().enumerate() {
        grid.entry(cell_of(point)).or_default().push(index);
    }
    from.iter()
        .map(|point| {
            let [cx, cy, cz] = cell_of(point);
            (-1..=1)
                .flat_map(|dx| {
                    (-1..=1).flat_map(move |dy| (-1..=1).map(move |dz| [cx + dx, cy + dy, cz + dz]))
                })
                .filter_map(|cell| grid.get(&cell))
                .flatten()
                .copied()
                .filter(|&candidate| {
                    to[candidate]
                        .iter()
                        .zip(point)
                        .all(|(a, b)| (a - b).abs() <= tolerance)
                })
                .collect()
        })
        .collect()
}

/// Lists how two meshes differ; empty when they agree.
///
/// Point numbering is ignored: points are matched by position, and patch faces are compared
/// through that matching, because blockMesh may number an equivalent mesh differently.
fn compare_meshes(original: &MeshSummary, exported: &MeshSummary) -> Vec<String> {
    let mut differences = Vec::new();
    let matching = match_points(&original.points, &exported.points);
    if original.points.len() != exported.points.len() {
        differences.push(format!(
            "point count {} vs {}",
            original.points.len(),
            exported.points.len()
        ));
    } else {
        let unmatched: Vec<usize> = matching
            .iter()
            .enumerate()
            .filter(|(_, m)| m.is_none())
            .map(|(i, _)| i)
            .collect();
        if let Some(first) = unmatched.first() {
            let [x, y, z] = original.points[*first];
            differences.push(format!(
                "{} points at different positions (for example ({x} {y} {z}))",
                unmatched.len()
            ));
        } else if matching.iter().enumerate().any(|(i, m)| *m != Some(i)) {
            differences.push("same points, numbered differently (not an error)".to_string());
        }
    }
    if original.n_cells != exported.n_cells {
        differences.push(format!(
            "cells {} vs {}",
            original.n_cells, exported.n_cells
        ));
    }
    if original.n_internal_faces != exported.n_internal_faces {
        differences.push(format!(
            "internal faces {} vs {}",
            original.n_internal_faces, exported.n_internal_faces
        ));
    }
    // Faces are compared as sorted lists of coincidence classes of the exported mesh, so a
    // face on either side of an unmerged interface compares equal whichever point matched.
    let classes = coincidence_classes(&exported.points);
    let as_classes = |face: &Vec<usize>, label_of: &dyn Fn(usize) -> Option<usize>| {
        let mut labels = face
            .iter()
            .map(|label| label_of(*label).and_then(|l| classes.get(l).copied()))
            .collect::<Option<Vec<usize>>>()?;
        labels.sort_unstable();
        Some(labels)
    };
    let translated = |faces: &BTreeSet<Vec<usize>>| -> Option<Vec<Vec<usize>>> {
        let mut list = faces
            .iter()
            .map(|face| as_classes(face, &|l| matching.get(l).copied().flatten()))
            .collect::<Option<Vec<Vec<usize>>>>()?;
        list.sort_unstable();
        Some(list)
    };
    let in_classes = |faces: &BTreeSet<Vec<usize>>| -> Option<Vec<Vec<usize>>> {
        let mut list = faces
            .iter()
            .map(|face| as_classes(face, &|l| Some(l)))
            .collect::<Option<Vec<Vec<usize>>>>()?;
        list.sort_unstable();
        Some(list)
    };
    let names: BTreeSet<&String> = original
        .patches
        .keys()
        .chain(exported.patches.keys())
        .collect();
    for name in names {
        match (original.patches.get(name), exported.patches.get(name)) {
            (Some((type_a, faces_a)), Some((type_b, faces_b))) => {
                if type_a != type_b {
                    differences.push(format!("patch {name}: type {type_a} vs {type_b}"));
                }
                if translated(faces_a).is_none() || translated(faces_a) != in_classes(faces_b) {
                    differences.push(format!(
                        "patch {name}: {} vs {} faces, not at the same places",
                        faces_a.len(),
                        faces_b.len()
                    ));
                }
            }
            (Some(_), None) => differences.push(format!("patch {name} missing after export")),
            (None, Some(_)) => differences.push(format!("patch {name} only after export")),
            (None, None) => {}
        }
    }
    differences
}

/// Runs one fixture through both paths.
fn run_fixture(
    fixture: &FixtureCase,
    block_mesh: &Path,
    check_mesh: &Path,
    work_folder: &Path,
) -> FixtureReport {
    let mut report = FixtureReport {
        name: fixture.dict_file_name,
        skip_reason: None,
        original: RunOutcome::default(),
        exported: RunOutcome::default(),
        differences: Vec::new(),
        failures: Vec::new(),
    };
    let geometry_folder = Path::new(FIXTURE_FOLDER).join("geometry");
    let missing: Vec<&str> = fixture
        .geometry_file_names
        .iter()
        .copied()
        .filter(|name| !geometry_folder.join(name).is_file())
        .collect();
    if !missing.is_empty() {
        report.skip_reason = Some(format!(
            "needs {} in tests/fixtures/blockMeshDict/geometry/",
            missing.join(", ")
        ));
        return report;
    }

    let original_text = fs::read_to_string(Path::new(FIXTURE_FOLDER).join(fixture.dict_file_name))
        .expect("fixture is readable");
    let mut includes = MemoryIncludes::new();
    for name in fixture.included_file_names {
        let text = fs::read_to_string(Path::new(FIXTURE_FOLDER).join(name)).unwrap();
        includes = includes.with_file(name, &text);
    }
    let exported_text = match OpenFoam14.read(&original_text, &includes) {
        Ok(imported) => match OpenFoam14.write(&imported.model, &ExportOptions::default()) {
            Ok(output) => output.text,
            Err(e) => {
                report.failures.push(format!("export failed: {e}"));
                return report;
            }
        },
        Err(e) => {
            report.failures.push(format!("import failed: {e}"));
            return report;
        }
    };

    let case_root = work_folder.join(fixture.dict_file_name.trim_end_matches(".blockMeshDict"));
    let original_case = case_root.join("original");
    let exported_case = case_root.join("exported");
    write_case(&original_case, &original_text, fixture, &geometry_folder);
    write_case(&exported_case, &exported_text, fixture, &geometry_folder);
    report.original = mesh_case(block_mesh, check_mesh, &original_case);
    report.exported = mesh_case(block_mesh, check_mesh, &exported_case);

    if !report.original.did_block_mesh_succeed && !fixture.may_original_fail {
        report
            .failures
            .push("the original fixture does not mesh (fixture bug)".to_string());
    }
    if !report.exported.did_block_mesh_succeed {
        report
            .failures
            .push("the exported dictionary does not mesh".to_string());
    }
    if let (Some(original), Some(exported)) = (&report.original.mesh, &report.exported.mesh) {
        report.differences = compare_meshes(original, exported);
        if report
            .differences
            .iter()
            .any(|d| !d.contains("(not an error)"))
        {
            report
                .failures
                .push("the exported mesh differs from the original".to_string());
        }
        if report.original.did_check_mesh_pass != report.exported.did_check_mesh_pass {
            report
                .failures
                .push("checkMesh judges the two meshes differently".to_string());
        }
    }
    report
}

/// Formats one run for the report table.
fn describe_run(outcome: &RunOutcome) -> &'static str {
    match (outcome.did_block_mesh_succeed, outcome.did_check_mesh_pass) {
        (false, _) => "blockMesh failed",
        (true, Some(true)) => "meshed, Mesh OK",
        (true, Some(false)) => "meshed, checkMesh failed",
        (true, None) => "meshed",
    }
}

/// Writes the report as Markdown and returns it.
fn build_report(reports: &[FixtureReport]) -> String {
    let mut text = String::from(
        "# blockMesh harness report\n\n| Fixture | Original | Exported | Result |\n| --- | --- | --- | --- |\n",
    );
    for report in reports {
        let result = if let Some(reason) = &report.skip_reason {
            format!("skipped: {reason}")
        } else if report.failures.is_empty() {
            "pass".to_string()
        } else {
            format!("FAIL: {}", report.failures.join("; "))
        };
        let (original, exported) = if report.skip_reason.is_some() {
            ("—", "—")
        } else {
            (
                describe_run(&report.original),
                describe_run(&report.exported),
            )
        };
        let _ = writeln!(
            text,
            "| {} | {original} | {exported} | {result} |",
            report.name
        );
    }
    for report in reports {
        let excerpts = [
            ("original", &report.original),
            ("exported", &report.exported),
        ];
        let has_details = !report.differences.is_empty()
            || excerpts.iter().any(|(_, o)| o.problem_excerpt.is_some());
        if !has_details {
            continue;
        }
        let _ = writeln!(text, "\n## {}\n", report.name);
        for difference in &report.differences {
            let _ = writeln!(text, "- {difference}");
        }
        for (label, outcome) in excerpts {
            if let Some(excerpt) = &outcome.problem_excerpt {
                let _ = writeln!(text, "\n{label}:\n\n```text\n{excerpt}\n```");
            }
        }
    }
    text
}

#[test]
fn every_fixture_meshes_the_same_before_and_after_a_round_trip() {
    let (Some(block_mesh), Some(check_mesh)) =
        (find_on_path("blockMesh"), find_on_path("checkMesh"))
    else {
        let message = "blockMesh/checkMesh not on PATH: source OpenFOAM 14 to run the harness";
        if std::env::var_os(REQUIRE_OPENFOAM_VARIABLE).is_some() {
            panic!("{message}");
        }
        println!("skipped: {message}");
        return;
    };
    let work_folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join("blockmesh_harness");
    fs::create_dir_all(&work_folder).unwrap();

    let reports: Vec<FixtureReport> = FIXTURE_CASES
        .iter()
        .map(|fixture| run_fixture(fixture, &block_mesh, &check_mesh, &work_folder))
        .collect();
    let report_text = build_report(&reports);
    fs::write(work_folder.join("report.md"), &report_text).unwrap();
    println!("{report_text}\nCases and logs: {}", work_folder.display());

    let failed: Vec<&str> = reports
        .iter()
        .filter(|r| !r.failures.is_empty())
        .map(|r| r.name)
        .collect();
    assert!(
        failed.is_empty(),
        "harness failures in {failed:?}; see {}",
        work_folder.join("report.md").display()
    );
}

#[test]
fn poly_mesh_files_are_read_and_compared() {
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join("poly_mesh_reader_test");
    fs::create_dir_all(&folder).unwrap();
    let header =
        "FoamFile\n{\n    format ascii;\n    class vectorField;\n    note \"nPoints:4\";\n}\n";
    let files = [
        ("points", "4\n(\n(0 0 0)\n(1 0 0)\n(1 1 0)\n(0 1 0)\n)\n"),
        ("faces", "2\n(\n4(0 1 2 3)\n3(0 1 2)\n)\n"),
        ("owner", "2\n(\n0\n0\n)\n"),
        ("neighbour", "0\n(\n)\n"),
        (
            "boundary",
            "1\n(\n    walls\n    {\n        type wall;\n        inGroups List<word> 1(wall);\n        nFaces 2;\n        startFace 0;\n    }\n)\n",
        ),
    ];
    for (name, body) in files {
        fs::write(folder.join(name), format!("{header}{body}// end\n")).unwrap();
    }
    let summary = read_mesh_summary(&folder).expect("readable");
    assert_eq!(summary.points.len(), 4);
    assert_eq!(summary.n_cells, 1);
    assert_eq!(summary.n_internal_faces, 0);
    let (patch_type, faces) = &summary.patches["walls"];
    assert_eq!(patch_type, "wall");
    assert!(faces.contains(&vec![0, 1, 2]));
    assert!(compare_meshes(&summary, &summary).is_empty());

    let mut moved = read_mesh_summary(&folder).unwrap();
    moved.points[1][0] = 1.5;
    moved.patches.clear();
    let differences = compare_meshes(&summary, &moved);
    assert!(
        differences
            .iter()
            .any(|d| d.contains("1 points at different positions"))
    );
    let mut renumbered = read_mesh_summary(&folder).unwrap();
    renumbered.points.swap(0, 1);
    for (_, faces) in renumbered.patches.values_mut() {
        *faces = faces
            .iter()
            .map(|face| {
                let mut swapped: Vec<usize> = face
                    .iter()
                    .map(|&l| match l {
                        0 => 1,
                        1 => 0,
                        other => other,
                    })
                    .collect();
                swapped.sort_unstable();
                swapped
            })
            .collect();
    }
    assert_eq!(
        compare_meshes(&summary, &renumbered),
        vec!["same points, numbered differently (not an error)".to_string()]
    );
    assert!(differences.iter().any(|d| d.contains("walls missing")));
}

// ---------------------------------------------------------------------------------------------
// Tutorial corpus (every OpenFOAM 14 tutorial dictionary parses or is flagged)
// ---------------------------------------------------------------------------------------------

/// Folder searched for tutorial dictionaries; `FOAM_TUTORIALS` is used when this is unset.
const TUTORIALS_VARIABLE: &str = "GUI4BLOCKMESH_TUTORIALS";

/// Only dictionaries whose path contains this text are run (for re-running one case).
const TUTORIAL_FILTER_VARIABLE: &str = "GUI4BLOCKMESH_TUTORIAL_FILTER";

/// Larger meshes are skipped: reading their polyMesh back would take too long.
const MAX_CORPUS_CELLS: u64 = 500_000;

/// How one tutorial dictionary fared.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum CorpusVerdict {
    /// Meshes the same before and after the round trip.
    Pass,
    /// gui4blockMesh reports something it cannot read (unsupported macro, block shape, ...).
    Flagged,
    /// The tutorial as written does not mesh in this standalone copy (needs earlier steps,
    /// such as a surface or an `#include` file its run script puts in place).
    OriginalFails,
    /// Not run: unusual location or too large.
    Skipped,
    /// A gui4blockMesh bug: parse error, export error, or a different mesh.
    Fail,
}

/// One row of the corpus report.
struct CorpusRow {
    path: String,
    verdict: CorpusVerdict,
    detail: String,
}

/// All files named `blockMeshDict` below `folder`, sorted.
fn find_block_mesh_dicts(folder: &Path) -> Vec<PathBuf> {
    let mut found = Vec::new();
    let mut stack = vec![folder.to_path_buf()];
    while let Some(dir) = stack.pop() {
        let Ok(entries) = fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                stack.push(path);
            } else if path.file_name().is_some_and(|n| n == "blockMeshDict") {
                found.push(path);
            }
        }
    }
    found.sort();
    found
}

/// Copies a folder recursively, leaving out `constant/polyMesh`.
fn copy_folder(from: &Path, to: &Path) {
    let Ok(entries) = fs::read_dir(from) else {
        return;
    };
    fs::create_dir_all(to).unwrap();
    for entry in entries.flatten() {
        let path = entry.path();
        let target = to.join(entry.file_name());
        if path.is_dir() {
            if entry.file_name() != "polyMesh" {
                copy_folder(&path, &target);
            }
        } else {
            let _ = fs::copy(&path, &target);
        }
    }
}

/// A standalone copy of a tutorial case with only `system/` and `constant/`.
fn copy_case(case_folder: &Path, target: &Path) {
    let _ = fs::remove_dir_all(target);
    copy_folder(&case_folder.join("system"), &target.join("system"));
    copy_folder(&case_folder.join("constant"), &target.join("constant"));
    // The harness's own controlDict: tutorials may ask for binary or compressed output,
    // which the polyMesh reader here cannot read.
    fs::write(target.join("system").join("controlDict"), CONTROL_DICT_TEXT).unwrap();
}

/// Runs one tutorial dictionary through import, export and both meshes.
fn run_tutorial(dict_path: &Path, root: &Path, block_mesh: &Path, work_folder: &Path) -> CorpusRow {
    let relative = dict_path
        .strip_prefix(root)
        .unwrap_or(dict_path)
        .display()
        .to_string();
    let row = |verdict, detail: String| CorpusRow {
        path: relative.clone(),
        verdict,
        detail: detail
            .lines()
            .next()
            .unwrap_or("")
            .chars()
            .take(160)
            .collect(),
    };
    // `<case>/system/blockMeshDict`, or `<case>/system/<region>/blockMeshDict` for a region.
    let Some(dict_folder) = dict_path.parent() else {
        return row(CorpusVerdict::Skipped, "no folder".into());
    };
    let (case_folder, region) = if dict_folder.ends_with("system") {
        (dict_folder.parent().unwrap_or(dict_folder), None)
    } else if dict_folder.parent().is_some_and(|p| p.ends_with("system")) {
        let region = dict_folder
            .file_name()
            .map(|n| n.to_string_lossy().into_owned());
        (
            dict_folder
                .parent()
                .and_then(Path::parent)
                .unwrap_or(dict_folder),
            region,
        )
    } else {
        return row(
            CorpusVerdict::Skipped,
            "not at <case>/system/[<region>/]blockMeshDict".into(),
        );
    };
    let Ok(text) = fs::read_to_string(dict_path) else {
        return row(CorpusVerdict::Skipped, "not readable".into());
    };
    let includes = foam_io::CaseIncludes::new(dict_path, case_folder);

    match foam_dict::parse_resolved(&text, &includes) {
        Err(e) => return row(CorpusVerdict::Fail, format!("parse error: {e}")),
        Ok(resolved) => {
            // A missing `#include` file is one the tutorial's run script creates (for example
            // by copying one of several variants); blockMesh cannot mesh the case as shipped.
            if let Some(d) = resolved
                .diagnostics
                .iter()
                .find(|d| d.kind == foam_dict::DiagnosticKind::IncludeNotFound)
            {
                return row(
                    CorpusVerdict::OriginalFails,
                    format!("needs a file the run script creates: {}", d.message),
                );
            }
            if let Some(d) = resolved.diagnostics.first() {
                return row(CorpusVerdict::Flagged, format!("macro: {}", d.message));
            }
        }
    }
    let imported = match OpenFoam14.read(&text, &includes) {
        Ok(imported) => imported,
        Err(e) => return row(CorpusVerdict::Fail, format!("import error: {e}")),
    };
    if let Some(issue) = imported
        .issues
        .iter()
        .find(|i| i.severity == dialects::Severity::Error)
    {
        return row(CorpusVerdict::Flagged, format!("import: {}", issue.message));
    }
    let n_cells: u64 = imported
        .model
        .iter_blocks()
        .map(|(_, b)| b.cells.iter().map(|n| u64::from(*n)).product::<u64>())
        .sum();
    if n_cells > MAX_CORPUS_CELLS {
        return row(
            CorpusVerdict::Skipped,
            format!("{n_cells} cells, above the harness limit"),
        );
    }
    let exported_text = match OpenFoam14.write(&imported.model, &ExportOptions::default()) {
        Ok(output) => output.text,
        Err(e) => return row(CorpusVerdict::Fail, format!("export error: {e}")),
    };

    let case_root = work_folder.join(relative.replace(['/', '\\'], "__"));
    let original_case = case_root.join("original");
    let exported_case = case_root.join("exported");
    copy_case(case_folder, &original_case);
    copy_case(case_folder, &exported_case);
    fs::write(
        exported_case.join("system").join("blockMeshDict"),
        &exported_text,
    )
    .unwrap();

    let original = mesh_case_with(block_mesh, None, &original_case, region.as_deref());
    if !original.did_block_mesh_succeed {
        let detail = original
            .problem_excerpt
            .unwrap_or_default()
            .replace('\n', " ");
        return row(CorpusVerdict::OriginalFails, detail);
    }
    let exported = mesh_case_with(block_mesh, None, &exported_case, region.as_deref());
    if !exported.did_block_mesh_succeed {
        let detail = exported
            .problem_excerpt
            .unwrap_or_default()
            .replace('\n', " ");
        return row(
            CorpusVerdict::Fail,
            format!("export does not mesh: {detail}"),
        );
    }
    let differences = match (&original.mesh, &exported.mesh) {
        (Some(a), Some(b)) => compare_meshes(a, b),
        _ => vec!["polyMesh could not be read back".to_string()],
    };
    let real: Vec<&String> = differences
        .iter()
        .filter(|d| !d.contains("(not an error)"))
        .collect();
    if !real.is_empty() {
        return row(
            CorpusVerdict::Fail,
            format!(
                "mesh differs: {}",
                real.iter()
                    .map(|d| d.as_str())
                    .collect::<Vec<_>>()
                    .join("; ")
            ),
        );
    }
    let _ = fs::remove_dir_all(&case_root);
    row(CorpusVerdict::Pass, String::new())
}

/// Writes the corpus report: counts per verdict, then every row that did not pass.
fn build_corpus_report(rows: &[CorpusRow]) -> String {
    let count = |v| rows.iter().filter(|r| r.verdict == v).count();
    let mut text = format!(
        "# Tutorial corpus report\n\n{} dictionaries: {} pass, {} flagged, {} do not mesh as written, {} skipped, {} FAIL\n\n| Verdict | Dictionary | Detail |\n| --- | --- | --- |\n",
        rows.len(),
        count(CorpusVerdict::Pass),
        count(CorpusVerdict::Flagged),
        count(CorpusVerdict::OriginalFails),
        count(CorpusVerdict::Skipped),
        count(CorpusVerdict::Fail),
    );
    let mut sorted: Vec<&CorpusRow> = rows
        .iter()
        .filter(|r| r.verdict != CorpusVerdict::Pass)
        .collect();
    sorted.sort_by(|a, b| b.verdict.cmp(&a.verdict).then(a.path.cmp(&b.path)));
    for row in sorted {
        let _ = writeln!(
            text,
            "| {:?} | {} | {} |",
            row.verdict,
            row.path,
            row.detail.replace('|', "/")
        );
    }
    text
}

/// Runs every OpenFOAM 14 tutorial blockMeshDict through the round trip.
///
/// Slow (minutes), so it only runs when asked for:
///
/// ```text
/// source /opt/openfoam14/etc/bashrc
/// cargo test -p dialects --test blockmesh_harness tutorial -- --ignored --nocapture
/// ```
///
/// Set `GUI4BLOCKMESH_TUTORIAL_FILTER=pitzDaily` to run only matching paths. Fails only on
/// gui4blockMesh bugs; flagged, unmeshable-as-written and skipped dictionaries are listed in
/// `target/tmp/blockmesh_harness/corpus/corpus_report.md`.
#[test]
#[ignore = "slow; needs OpenFOAM 14 and its tutorials"]
fn tutorial_corpus_parses_or_is_flagged_and_round_trips() {
    let Some(block_mesh) = find_on_path("blockMesh") else {
        panic!("blockMesh not on PATH: source OpenFOAM 14 first");
    };
    let root = std::env::var_os(TUTORIALS_VARIABLE)
        .or_else(|| std::env::var_os("FOAM_TUTORIALS"))
        .map(PathBuf::from)
        .expect("set FOAM_TUTORIALS (source OpenFOAM 14) or GUI4BLOCKMESH_TUTORIALS");
    let filter = std::env::var(TUTORIAL_FILTER_VARIABLE).unwrap_or_default();
    let work_folder = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join("blockmesh_harness")
        .join("corpus");
    fs::create_dir_all(&work_folder).unwrap();

    let dicts: Vec<PathBuf> = find_block_mesh_dicts(&root)
        .into_iter()
        .filter(|p| p.to_string_lossy().contains(&filter))
        .collect();
    assert!(
        !dicts.is_empty(),
        "no blockMeshDict found below {}",
        root.display()
    );
    let mut rows = Vec::new();
    for (n, dict) in dicts.iter().enumerate() {
        let row = run_tutorial(dict, &root, &block_mesh, &work_folder);
        println!("[{}/{}] {:?} {}", n + 1, dicts.len(), row.verdict, row.path);
        rows.push(row);
    }
    let report = build_corpus_report(&rows);
    fs::write(work_folder.join("corpus_report.md"), &report).unwrap();
    println!(
        "\n{report}\nCases of non-passing dictionaries: {}",
        work_folder.display()
    );
    let failed = rows
        .iter()
        .filter(|r| r.verdict == CorpusVerdict::Fail)
        .count();
    assert_eq!(
        failed, 0,
        "{failed} gui4blockMesh failures; see corpus_report.md"
    );
}

#[test]
fn compact_face_lists_and_tiny_rounding_differences_are_handled() {
    let compact = foam_dict::parse("body 3 (0 4 7) 7 (0 1 2 3 0 1 2);")
        .unwrap()
        .dict;
    let faces = faces_of(compact.find_values("body").unwrap()).unwrap();
    assert_eq!(faces, vec![vec![0, 1, 2, 3], vec![0, 1, 2]]);

    let a = [[0.027319073549999, 0.1, 0.0], [1.0, 0.0, 0.0]];
    let b = [[0.027319073550001, 0.1, 0.0], [1.0, 0.0, 0.0]];
    assert_eq!(match_points(&a, &b), vec![Some(0), Some(1)]);
    let c = [[0.0274, 0.1, 0.0], [1.0, 0.0, 0.0]];
    assert_eq!(match_points(&a, &c), vec![None, Some(1)]);
}

#[test]
fn faces_on_both_sides_of_an_unmerged_interface_compare_equal() {
    // Points 1 and 2 coincide (two sides of an interface); the second mesh swaps them.
    let points = vec![
        [0.0, 0.0, 0.0],
        [1.0, 0.0, 0.0],
        [1.0, 0.0, 0.0],
        [2.0, 0.0, 0.0],
    ];
    assert_eq!(coincidence_classes(&points), vec![0, 1, 1, 3]);
    let summary = |left: Vec<usize>, right: Vec<usize>| MeshSummary {
        points: points.clone(),
        n_cells: 2,
        n_internal_faces: 0,
        patches: BTreeMap::from([
            (
                "left".to_string(),
                ("wall".to_string(), BTreeSet::from([left])),
            ),
            (
                "right".to_string(),
                ("wall".to_string(), BTreeSet::from([right])),
            ),
        ]),
    };
    let original = summary(vec![0, 1], vec![2, 3]);
    let exported = summary(vec![0, 2], vec![1, 3]);
    let differences = compare_meshes(&original, &exported);
    assert!(
        differences.iter().all(|d| d.contains("(not an error)")),
        "{differences:?}"
    );
}

/// A box whose `L` and `H` drive points and cells through expressions that plain C++ gets
/// wrong or refuses: whole numbers divided, `abs`, `pi`, `degToRad()`.
fn box_by_expressions() -> mesh_model::BlockMeshModel {
    use mesh_model::{Bound, ModelCommand, Variable};
    let text = "vertices ((0 0 0) (1 0 0) (1 1 0) (0 1 0) (0 0 1) (1 0 1) (1 1 1) (0 1 1));
        blocks (hex (0 1 2 3 4 5 6 7) (2 2 2) simpleGrading (1 1 1));";
    let mut model = OpenFoam14
        .read(text, &foam_dict::NoIncludes)
        .expect("the box")
        .model;
    let variables = [
        ("L", "2"),
        // A whole number and a decimal one, and what is made of them.
        ("n", "5"),
        ("H", "L/4.0 + 1/3 + n/2"),
        ("W", "mag(-0.75)*L + pi/10 + sin(30*degToRad()) + sqrt(n)"),
        ("N", "int(L*2.4)/2 + n%3"),
    ];
    let pairs: Vec<(String, String)> = variables
        .iter()
        .map(|(n, e)| (n.to_string(), e.to_string()))
        .collect();
    let values = foam_dict::expressions::evaluate_variables(&pairs).expect("values");
    let bound = |expression: &str| {
        Some(Bound {
            expression: expression.to_string(),
            value: foam_dict::expressions::evaluate(expression, &values)
                .expect("a value")
                .value(),
        })
    };
    let mut settings = model.settings().clone();
    settings.variables = pairs
        .iter()
        .map(|(name, expression)| Variable {
            name: name.clone(),
            expression: expression.clone(),
        })
        .collect();
    let points: Vec<_> = model.iter_vertices().map(|(id, _)| id).collect();
    for (index, x, y, z) in [
        (1, Some("L"), None, None),
        (2, Some("L"), Some("H"), None),
        (3, None, Some("H"), None),
        (4, None, None, Some("W")),
        (5, Some("L"), None, Some("W")),
        (6, Some("L"), Some("H"), Some("W/2 + pow(L, 2)/3")),
        (7, None, Some("H"), Some("W")),
    ] {
        settings
            .point_expressions
            .insert(points[index], [x, y, z].map(|e| e.and_then(bound)));
    }
    let block = model.iter_blocks().next().expect("the block").0;
    settings
        .cell_expressions
        .insert(block, [bound("N*2"), bound("L + 0.5"), None]);
    mesh_model::History::new()
        .execute(
            &mut model,
            "expressions",
            vec![ModelCommand::set_settings(settings)],
        )
        .expect("the settings fit");
    model
}

/// What the export writes for variables means the same to OpenFOAM as to the GUI, also
/// after a variable is changed in the file. OpenFOAM refuses to compile `#calc` for root, so
/// the test skips there.
#[test]
fn written_expressions_mesh_as_the_gui_evaluates_them() {
    let (Some(block_mesh), Some(check_mesh)) =
        (find_on_path("blockMesh"), find_on_path("checkMesh"))
    else {
        eprintln!("skipped: no blockMesh on the PATH");
        return;
    };
    let work = Path::new(env!("CARGO_TARGET_TMPDIR")).join("blockmesh_harness/expressions");
    let _ = fs::remove_dir_all(&work);
    let written = OpenFoam14
        .write(&box_by_expressions(), &ExportOptions::default())
        .expect("the export")
        .text;
    assert!(written.contains("\nL 2;\n"), "{written}");
    for (name, value) in [("as-exported", "2"), ("changed", "3")] {
        let text = written.replace("\nL 2;\n", &format!("\nL {value};\n"));
        let case = work.join(name);
        fs::create_dir_all(case.join("system")).unwrap();
        fs::write(case.join("system/blockMeshDict"), &text).unwrap();
        fs::write(case.join("system/controlDict"), CONTROL_DICT_TEXT).unwrap();
        let run = mesh_case(&block_mesh, &check_mesh, &case);
        let log = fs::read_to_string(case.join("log.blockMesh")).unwrap_or_default();
        if log.contains("administrator rights") {
            eprintln!("skipped: OpenFOAM does not compile #calc for root");
            return;
        }
        let Some(mesh) = run.mesh else {
            panic!("blockMesh failed for L = {value}:\n{log}");
        };
        // The GUI's own reading of the same file.
        let read = OpenFoam14
            .read(&text, &foam_dict::NoIncludes)
            .expect("the file")
            .model;
        for (_, vertex) in read.iter_vertices() {
            let p = vertex.world_position;
            let nearest = mesh
                .points
                .iter()
                .map(|q| glam::DVec3::from_array(*q).distance(p))
                .fold(f64::INFINITY, f64::min);
            assert!(
                nearest < 1e-6,
                "L = {value}: no mesh point at {p} ({nearest})"
            );
        }
        let cells: u32 = read
            .iter_blocks()
            .map(|(_, block)| block.cells.iter().product::<u32>())
            .sum();
        assert_eq!(mesh.n_cells, cells as usize, "L = {value}");
    }
}

/// A hand-written dictionary full of whole-number arithmetic: the GUI reads what blockMesh
/// makes of it, and its export of it gives the same mesh again.
#[test]
fn whole_number_arithmetic_of_a_hand_written_file_is_read_as_openfoam_does() {
    let (Some(block_mesh), Some(check_mesh)) =
        (find_on_path("blockMesh"), find_on_path("checkMesh"))
    else {
        eprintln!("skipped: no blockMesh on the PATH");
        return;
    };
    let text = "FoamFile { format ascii; class dictionary; object blockMeshDict; }
n 7;
nf 7.0;
half #calc \"$n / 2\";
halff #calc \"$nf / 2\";
quarter #calc \"$halff / 2\";
cast #calc \"$<scalar>{n}/2\";
cells #calc \"$n % 4 + $n / 3\";
vertices ((0 0 0) ($half 0 0) ($half $halff 0) (0 $halff 0)
    (0 0 $quarter) ($cast 0 $quarter) ($cast #calc \"$n / 4 * 2.0\" $quarter) (0 1 $quarter));
blocks (hex (0 1 2 3 4 5 6 7) ($cells #calc \"$n / 2\" 2) simpleGrading (1 1 1));
boundary ();
";
    let read = |text: &str| {
        OpenFoam14
            .read(text, &foam_dict::NoIncludes)
            .expect("the file")
            .model
    };
    let model = read(text);
    let cells = model.iter_blocks().next().expect("the block").1.cells;
    assert_eq!(cells, [5, 3, 2]);
    let at = |i: usize| model.iter_vertices().nth(i).unwrap().1.world_position;
    assert_eq!(at(2), glam::DVec3::new(3.0, 3.5, 0.0));
    assert_eq!(at(6), glam::DVec3::new(3.5, 2.0, 1.75));
    let exported = OpenFoam14
        .write(&model, &ExportOptions::default())
        .expect("the export")
        .text;
    let work = Path::new(env!("CARGO_TARGET_TMPDIR")).join("blockmesh_harness/whole-numbers");
    let _ = fs::remove_dir_all(&work);
    for (name, text) in [("original", text), ("exported", exported.as_str())] {
        let case = work.join(name);
        fs::create_dir_all(case.join("system")).unwrap();
        fs::write(case.join("system/blockMeshDict"), text).unwrap();
        fs::write(case.join("system/controlDict"), CONTROL_DICT_TEXT).unwrap();
        let run = mesh_case(&block_mesh, &check_mesh, &case);
        let log = fs::read_to_string(case.join("log.blockMesh")).unwrap_or_default();
        if log.contains("administrator rights") {
            eprintln!("skipped: OpenFOAM does not compile #calc for root");
            return;
        }
        let mesh = run
            .mesh
            .unwrap_or_else(|| panic!("blockMesh failed on the {name}:\n{log}\n{text}"));
        assert_eq!(mesh.n_cells, 30, "{name}");
        for i in 0..8 {
            let nearest = mesh
                .points
                .iter()
                .map(|q| glam::DVec3::from_array(*q).distance(at(i)))
                .fold(f64::INFINITY, f64::min);
            assert!(nearest < 1e-6, "{name}: no mesh point at {} ", at(i));
        }
    }
}
