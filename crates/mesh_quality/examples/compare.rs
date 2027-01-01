//! Compares what the crate works out with what OpenFOAM 14 made: for each case folder given,
//! the points of `constant/polyMesh/points` (written in ascii with 17 digits) and the values
//! in `log.checkMesh`.
//!
//! ```text
//! cargo run --release -p mesh_quality --example compare -- case1 case2 …
//! ```
//!
//! With `FULL=1` every value is printed, else those that differ by more than one part in a
//! hundred million, and a line per case.

use std::collections::HashMap;
use std::path::Path;
use std::sync::atomic::AtomicBool;
use std::time::Instant;

use dialects::Dialect;
use dialects::openfoam14::OpenFoam14;
use foam_io::CaseIncludes;
use glam::DVec3;
use mesh_quality::{Limits, Summary, block_points, mesh_quality};

#[path = "../tests/common/mod.rs"]
mod common;

use common::surfaces_of;

/// How far two values may be apart, as a share.
const SAME: f64 = 1.0e-8;

fn main() {
    let is_full = std::env::var_os("FULL").is_some();
    let (mut n_same, mut n_cases) = (0, 0);
    for case in std::env::args().skip(1) {
        let name = case.trim_end_matches('/').rsplit('/').next().unwrap_or("");
        n_cases += 1;
        match compare(Path::new(&case), is_full) {
            Ok((is_same, line)) => {
                n_same += usize::from(is_same);
                println!("{} {name}: {line}", if is_same { "same " } else { "OTHER" });
            }
            Err(problem) => println!("-     {name}: {problem}"),
        }
    }
    println!("{n_same} of {n_cases} the same");
}

/// Compares one case: whether all is the same, and a line about it.
fn compare(case: &Path, is_full: bool) -> Result<(bool, String), String> {
    let dictionary = case.join("system/blockMeshDict");
    let text = std::fs::read_to_string(&dictionary).map_err(|e| format!("no dictionary: {e}"))?;
    let read = OpenFoam14.read(&text, &CaseIncludes::new(&dictionary, case));
    let model = read.map_err(|e| format!("cannot be read: {e:?}"))?.model;
    let surfaces = surfaces_of(&model, case);
    let limits = Limits {
        max_cells: u64::MAX,
        ..Limits::default()
    };
    let go = AtomicBool::new(false);
    let start = Instant::now();
    let found = mesh_quality(&model, &surfaces, &limits, &go).map_err(|e| format!("{e:?}"))?;
    let time = start.elapsed();
    let log = std::fs::read_to_string(case.join("log.checkMesh")).unwrap_or_default();
    if !log.contains("Mesh stats") {
        return Err("OpenFOAM made no mesh".to_string());
    }
    let blocks = block_points(&model, &surfaces, &limits, &go).map_err(|e| format!("{e:?}"))?;
    let own: Vec<DVec3> = blocks.into_iter().flat_map(|block| block.points).collect();
    let theirs = read_points(&case.join("constant/polyMesh/points"))?;
    let size = theirs.iter().fold(0.0, |most, p| p.length().max(most));
    let apart = furthest(&own, &theirs).max(furthest(&theirs, &own)) / size;
    let mut line = format!("{} cells, points {apart:.1e}", found.summary.n_cells);
    let mut is_same = apart < SAME;
    for (name, own, theirs) in values(&found.summary, &log) {
        let scale = own.abs().max(theirs.abs());
        // Angles come from their cosines, near one for small ones.
        let cosines = [own, theirs].map(|angle: f64| angle.to_radians().cos());
        let is_near = (own - theirs).abs() <= SAME * scale
            || (name.ends_with("orthogonality") && (cosines[0] - cosines[1]).abs() < 1.0e-13)
            || (name == "skewness" && own.max(theirs) < 1.0e-9);
        is_same &= is_near;
        if is_full || !is_near {
            line += &format!("\n        {name}: {own} here, {theirs} there");
        }
    }
    if !found.unknown_surfaces.is_empty() {
        line += &format!(", unknown {:?}", found.unknown_surfaces);
    }
    if found.has_unmerged_patches {
        line += ", merges patches";
    }
    Ok((
        is_same,
        format!("{line}, {:.0} ms", time.as_secs_f64() * 1000.0),
    ))
}

/// The points of an ascii file.
fn read_points(path: &Path) -> Result<Vec<DVec3>, String> {
    let text = std::fs::read_to_string(path).map_err(|e| format!("no points: {e}"))?;
    let point = |line: &str| {
        let inner = line.trim().strip_prefix('(')?.strip_suffix(')')?;
        let mut numbers = inner.split_whitespace().map(|n| n.parse::<f64>().ok());
        Some(DVec3::new(
            numbers.next()??,
            numbers.next()??,
            numbers.next()??,
        ))
    };
    Ok(text.lines().filter_map(point).collect())
}

/// The largest distance from a point of `from` to the nearest of `to`.
fn furthest(from: &[DVec3], to: &[DVec3]) -> f64 {
    let (low, high) = to
        .iter()
        .fold((DVec3::INFINITY, DVec3::NEG_INFINITY), |(low, high), p| {
            (low.min(*p), high.max(*p))
        });
    let h = (high - low).max_element() / (to.len() as f64).cbrt().max(1.0);
    let place = |p: DVec3| ((p - low) / h).floor().as_i64vec3().to_array();
    let mut grid: HashMap<[i64; 3], Vec<DVec3>> = HashMap::new();
    for p in to {
        grid.entry(place(*p)).or_default().push(*p);
    }
    let nearest = |p: &DVec3| {
        let [x, y, z] = place(*p);
        let mut least = f64::INFINITY;
        for i in -1..=1 {
            for j in -1..=1 {
                for k in -1..=1 {
                    for q in grid.get(&[x + i, y + j, z + k]).into_iter().flatten() {
                        least = least.min(p.distance(*q));
                    }
                }
            }
        }
        least
    };
    from.iter().map(nearest).fold(0.0, f64::max)
}

/// The number after `label` in `log`.
fn number_after(log: &str, label: &str) -> Option<f64> {
    let rest = log.split_once(label)?.1.trim_start();
    let end = rest.find(|c: char| !(c.is_ascii_digit() || "+-.eE".contains(c)));
    let word = &rest[..end.unwrap_or(rest.len())];
    word.trim_end_matches('.').parse().ok()
}

/// The values both have: what they are, here and there.
fn values(own: &Summary, log: &str) -> Vec<(&'static str, f64, f64)> {
    let mut values = Vec::new();
    let mut add = |name, own: f64, labels: &[&str], usual: Option<f64>| {
        let found = labels.iter().find_map(|label| number_after(log, label));
        // checkMesh prints -1 for a case without a direction to solve in.
        let found = found.filter(|theirs| *theirs != -1.0);
        if let Some(theirs) = found.or(usual) {
            values.push((name, own, theirs));
        }
    };
    add("cells", own.n_cells as f64, &["\n    cells:"], None);
    let n = own.n_inner_faces as f64;
    add("inner faces", n, &["internal faces:"], None);
    let max = own.max_non_orthogonality;
    add(
        "max non-orthogonality",
        max,
        &["non-orthogonality Max:"],
        None,
    );
    let average = own.average_non_orthogonality;
    add("average non-orthogonality", average, &[" average:"], None);
    let n = own.n_severely_non_orthogonal as f64;
    add(
        "severe",
        n,
        &["(> 70 degrees) faces:", "degrees) faces:"],
        Some(0.0),
    );
    let n = own.n_non_orthogonality_errors as f64;
    add(
        "errors",
        n,
        &["Number of non-orthogonality errors:"],
        Some(0.0),
    );
    add("skewness", own.max_skewness, &["Max skewness ="], None);
    let aspect = ["Max aspect ratio =", "Max aspect ratio:"];
    add("aspect ratio", own.max_aspect_ratio, &aspect, None);
    let least = ["Min volume =", "Minimum negative volume:"];
    add("min volume", own.min_volume, &least, None);
    add("max volume", own.max_volume, &["Max volume ="], None);
    add("total volume", own.total_volume, &["Total volume ="], None);
    let n = own.n_negative_volumes as f64;
    add(
        "negative",
        n,
        &["Number of negative volume cells:"],
        Some(0.0),
    );
    add(
        "min area",
        own.min_face_area,
        &["Minimum face area ="],
        None,
    );
    add(
        "max area",
        own.max_face_area,
        &["Maximum face area ="],
        None,
    );
    let n = own.n_wrongly_oriented as f64;
    add(
        "wrongly oriented",
        n,
        &["Error in face pyramids:"],
        Some(0.0),
    );
    values
}
