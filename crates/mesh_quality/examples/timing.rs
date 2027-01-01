//! How long the work takes for the dictionaries given: `cargo run --release -p mesh_quality
//! --example timing -- blockMeshDict…`.

use std::sync::atomic::AtomicBool;
use std::time::Instant;

use dialects::Dialect;
use dialects::openfoam14::OpenFoam14;
use foam_dict::NoIncludes;
use mesh_quality::{Limits, Surfaces, block_points, mesh_quality};

fn main() {
    let (limits, go) = (Limits::default(), AtomicBool::new(false));
    for path in std::env::args().skip(1) {
        let text = std::fs::read_to_string(&path).expect("a dictionary");
        let model = OpenFoam14.read(&text, &NoIncludes).expect("a model").model;
        let milliseconds = |work: &dyn Fn()| {
            let times = (0..5).map(|_| {
                let start = Instant::now();
                work();
                start.elapsed().as_secs_f64() * 1000.0
            });
            times.fold(f64::INFINITY, f64::min)
        };
        let points = milliseconds(&|| {
            block_points(&model, &Surfaces::new(), &limits, &go).expect("points");
        });
        let all = milliseconds(&|| {
            mesh_quality(&model, &Surfaces::new(), &limits, &go).expect("a result");
        });
        println!("{path}: points {points:.0} ms, all {all:.0} ms");
    }
}
