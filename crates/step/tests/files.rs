//! Reads STEP files a CAD kernel wrote (`tests/fixtures/generate_step.py`) and compares what
//! comes out with what the kernel says: volume, area and size.

use std::collections::HashMap;
use std::path::PathBuf;

use glam::DVec3;
use step::{BodyMesh, Fineness, StepFile, Triangles};

fn fixtures() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures")
}

fn open(name: &str) -> StepFile {
    let bytes = std::fs::read(fixtures().join(format!("{name}.step"))).expect("the file");
    StepFile::read(bytes).unwrap_or_else(|e| panic!("{name}: {:?}", e.0.resolve()))
}

/// What the kernel says of a file, in millimetres.
struct Reference {
    name: String,
    volume: f64,
    area: f64,
    corners: [DVec3; 2],
}

fn references() -> Vec<Reference> {
    let text = std::fs::read_to_string(fixtures().join("reference.txt")).expect("the list");
    (text.lines())
        .map(|line| {
            let mut words = line.split(' ');
            let name = words.next().expect("a name").to_string();
            let n: Vec<f64> = words.map(|w| w.parse().expect("a number")).collect();
            Reference {
                name,
                volume: n[0],
                area: n[1],
                corners: [DVec3::new(n[3], n[4], n[5]), DVec3::new(n[6], n[7], n[8])],
            }
        })
        .collect()
}

/// Volume, area and the corners of the box round all bodies.
fn measured(triangles: &Triangles) -> (f64, f64, [DVec3; 2]) {
    let (mut volume, mut area) = (0.0, 0.0);
    let mut corners = [DVec3::INFINITY, DVec3::NEG_INFINITY];
    for body in &triangles.bodies {
        for t in &body.triangles {
            let [a, b, c] = t.map(|i| body.points[i as usize]);
            volume += a.dot(b.cross(c)) / 6.0;
            area += (b - a).cross(c - a).length() / 2.0;
        }
        for p in &body.points {
            corners = [corners[0].min(*p), corners[1].max(*p)];
        }
    }
    (volume, area, corners)
}

/// How many edges do not have one triangle on each side.
fn n_open_edges(body: &BodyMesh) -> usize {
    let mut passed: HashMap<[u32; 2], i32> = HashMap::new();
    for t in &body.triangles {
        for (a, b) in [(t[0], t[1]), (t[1], t[2]), (t[2], t[0])] {
            let along = if a < b { 1 } else { -1 };
            *passed.entry([a.min(b), a.max(b)]).or_default() += along;
        }
    }
    passed.values().filter(|n| **n != 0).count()
}

#[test]
fn the_files_of_a_cad_kernel_give_its_volumes_and_closed_surfaces() {
    let mut wrong = Vec::new();
    let only = std::env::var("STEP_ONLY").ok();
    for reference in references() {
        if only.as_ref().is_some_and(|name| *name != reference.name) {
            continue;
        }
        let file = open(&reference.name);
        let mm = file.metres_per_unit() * 1000.0;
        let size = file.size();
        let fineness = Fineness {
            deviation: size / 4000.0,
            angle: 10f64.to_radians(),
        };
        let start = std::time::Instant::now();
        let triangles = file.triangles(&fineness);
        let took = start.elapsed();
        let (volume, area, corners) = measured(&triangles);
        let (volume, area) = (volume * mm.powi(3), area * mm * mm);
        let n: usize = triangles.bodies.iter().map(|b| b.triangles.len()).sum();
        let n_open: usize = triangles.bodies.iter().map(n_open_edges).sum();
        let off = |a: f64, b: f64| (a - b).abs() / b;
        let box_off = (0..2)
            .map(|i| (corners[i] * mm - reference.corners[i]).abs().max_element())
            .fold(0.0, f64::max);
        println!(
            "{:15} volume {:+.3}% area {:+.3}% box {box_off:.4} open {n_open} missing {} triangles {n} {took:?}",
            reference.name,
            100.0 * (volume / reference.volume - 1.0),
            100.0 * (area / reference.area - 1.0),
            triangles.n_missing,
        );
        let is_right = off(volume, reference.volume) < 0.01
            && off(area, reference.area) < 0.01
            && box_off < 0.01 * size * mm
            && n_open == 0
            && triangles.n_missing == 0;
        if !is_right {
            wrong.push(reference.name);
        }
    }
    assert!(wrong.is_empty(), "{wrong:?}");
}

/// Reads the files named in `STEP_FILES` and says what comes out: for files that are not ours
/// to keep. `STEP_FILES="a.stp b.stp" cargo test --release -p step -- --ignored --nocapture`
#[test]
#[ignore = "for files from outside"]
fn files_from_outside() {
    for path in std::env::var("STEP_FILES").unwrap_or_default().split(' ') {
        let start = std::time::Instant::now();
        let bytes = std::fs::read(path).expect("the file");
        let file = match StepFile::read(bytes) {
            Ok(file) => file,
            Err(e) => {
                println!("{path}: {}", e.0.resolve());
                continue;
            }
        };
        let read = start.elapsed();
        let size = file.size();
        let fineness = Fineness {
            deviation: size / 2000.0,
            angle: 15f64.to_radians(),
        };
        let triangles = file.triangles(&fineness);
        let (volume, area, corners) = measured(&triangles);
        let n: usize = triangles.bodies.iter().map(|b| b.triangles.len()).sum();
        let n_open = (triangles.bodies.iter())
            .filter(|b| n_open_edges(b) > 0)
            .count();
        println!(
            "{path}\n  unit {} bodies {} faces {} missing {} open bodies {n_open} triangles {n}\n  \
             volume {volume:.6e} area {area:.6e} box {:.3} {:.3}\n  read {read:?} all {:?}",
            file.metres_per_unit(),
            file.n_bodies(),
            file.n_faces(),
            triangles.n_missing,
            corners[0],
            corners[1],
            start.elapsed(),
        );
    }
}
