//! Timings on a surface of half a million triangles and more. Not part of the
//! ordinary test run:
//! `cargo test --release -p geometry --test timing -- --ignored --nocapture`.

use std::f64::consts::TAU;
use std::fmt::Write as _;
use std::time::Instant;

use geometry::{TriSurface, binary_stl_bytes, read_stl};
use glam::DVec3;

/// A bumpy torus of `2 * n * n` triangles.
fn bumpy_torus(n: usize) -> TriSurface {
    TriSurface::from_grid(n, n, |u, v| {
        let (around, across) = (TAU * u, TAU * v);
        let tube = 0.35 + 0.03 * (9.0 * around).sin() * (7.0 * across).cos();
        let ring = 1.0 + tube * across.cos();
        DVec3::new(
            ring * around.cos(),
            ring * around.sin(),
            tube * across.sin(),
        )
    })
}

fn corners_of(surface: &TriSurface) -> Vec<[DVec3; 3]> {
    (0..surface.n_triangles())
        .map(|i| surface.corners(i))
        .collect()
}

fn ascii_stl_text(triangles: &[[DVec3; 3]]) -> String {
    let mut text = String::from("solid torus\n");
    for [a, b, c] in triangles {
        let n = (*b - *a).cross(*c - *a).normalize_or_zero();
        let _ = writeln!(text, "facet normal {} {} {}\n outer loop", n.x, n.y, n.z);
        for p in [a, b, c] {
            let _ = writeln!(
                text,
                "  vertex {:e} {:e} {:e}",
                p.x as f32, p.y as f32, p.z as f32
            );
        }
        text.push_str(" endloop\nendfacet\n");
    }
    text.push_str("endsolid torus\n");
    text
}

#[test]
#[ignore = "a timing, not a check; run it in release with --ignored --nocapture"]
fn timing_of_reading_large_stl_files() {
    for n in [500, 1000] {
        let triangles = corners_of(&bumpy_torus(n));
        let binary = binary_stl_bytes("torus", &triangles);
        let started = Instant::now();
        let read = read_stl(&binary).unwrap();
        let binary_ms = started.elapsed().as_secs_f64() * 1000.0;
        assert_eq!(read.surface.n_triangles(), triangles.len());
        let ascii = ascii_stl_text(&triangles);
        let started = Instant::now();
        let read_ascii = read_stl(ascii.as_bytes()).unwrap();
        let ascii_ms = started.elapsed().as_secs_f64() * 1000.0;
        assert_eq!(read_ascii.surface.n_triangles(), triangles.len());
        println!(
            "{:>9} triangles ({} points): binary STL {:.0} MB in {binary_ms:.0} ms, ASCII STL \
             {:.0} MB in {ascii_ms:.0} ms",
            triangles.len(),
            read.surface.points().len(),
            binary.len() as f64 / 1e6,
            ascii.len() as f64 / 1e6,
        );
    }
}

#[test]
#[ignore = "a timing, not a check; run it in release with --ignored --nocapture"]
fn timing_of_searching_large_surfaces() {
    use geometry::{SightRay, Surface, SurfaceIndex, snap_to_surfaces};
    use std::sync::Arc;

    for n in [500, 1000] {
        let torus = Arc::new(bumpy_torus(n));
        let n_triangles = torus.n_triangles();
        let started = Instant::now();
        let index = SurfaceIndex::new(Arc::clone(&torus));
        let build_ms = started.elapsed().as_secs_f64() * 1000.0;

        // Cursor rays from a viewer five units away, a snap circle of 12 pixels of 1000.
        let eye = DVec3::new(0.0, -5.0, 2.0);
        let n_rays = 2_000;
        let started = Instant::now();
        let mut n_snaps = 0;
        for k in 0..n_rays {
            let t = f64::from(k) / f64::from(n_rays);
            let aim = DVec3::new(1.3 * (TAU * t).cos(), 1.3 * (TAU * 7.0 * t).sin(), 0.0);
            let direction = (aim - eye).normalize();
            let ray = SightRay {
                origin: eye,
                direction,
                eye: Some(eye),
                radius_at_origin: 0.0,
                radius_growth: 0.012,
            };
            n_snaps += usize::from(snap_to_surfaces(&[&index], &ray, false).is_some());
        }
        let snap_us = started.elapsed().as_secs_f64() * 1e6 / f64::from(n_rays);
        assert!(n_snaps > n_rays as usize / 2);

        let surface = Surface::Triangles(Arc::new(index));
        let n_samples = 20_000;
        let started = Instant::now();
        for k in 0..n_samples {
            let t = f64::from(k) / f64::from(n_samples);
            let sample = DVec3::new(
                1.6 * (TAU * 3.0 * t).cos(),
                1.6 * (TAU * 5.0 * t).sin(),
                0.6 * (TAU * 11.0 * t).cos(),
            );
            assert!(surface.nearest(sample, f64::INFINITY).is_some());
        }
        let nearest_us = started.elapsed().as_secs_f64() * 1e6 / f64::from(n_samples);
        println!(
            "{n_triangles:>9} triangles: search tree and features {build_ms:.0} ms, one snap \
             {snap_us:.0} µs, one nearest point {nearest_us:.1} µs"
        );
    }
}
