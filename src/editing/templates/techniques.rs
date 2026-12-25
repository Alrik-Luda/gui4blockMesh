//! Templates that each show one blockMesh feature, written with [`DictBuilder`]: grading in
//! several parts, the curved edge types, and a pair of cyclic patches.

use glam::DVec3;

use super::builder::DictBuilder;

/// A point in the plane z = 0.
fn xy(x: f64, y: f64) -> DVec3 {
    DVec3::new(x, y, 0.0)
}

/// True for the two faces a 2D template is one cell thick between.
fn is_front_or_back(normal: DVec3) -> bool {
    normal.z.abs() > 0.99
}

/// Cells along `length` at the size of `n` cells across `across`.
fn cells_along(length: f64, across: f64, n: u32) -> u32 {
    ((f64::from(n) * length / across).round() as u32).clamp(1, 50 * n.max(1))
}

/// The boundary-layer channel: a 2D channel `length` by `height` whose cells across are
/// graded in two parts by multi-grading, each half 20 times finer at its wall than in the
/// middle: `simpleGrading (1 ((0.5 0.5 20) (0.5 0.5 0.05)) 1)`.
pub fn boundary_layer_channel(length: f64, height: f64, n: u32) -> String {
    let mut dict = DictBuilder::new(length);
    let corners = DictBuilder::box_corners(DVec3::ZERO, DVec3::new(length, height, 0.1 * height));
    dict.hex_grading_text(
        corners,
        [cells_along(length, height, n), 2 * n, 1],
        "simpleGrading (1 ((0.5 0.5 20) (0.5 0.5 0.05)) 1)",
    );
    let eps = length * 1e-6;
    dict.finish(|face| {
        if is_front_or_back(face.normal) {
            ("frontAndBack", "empty")
        } else if face.centre.x < eps {
            ("inlet", "patch")
        } else if face.centre.x > length - eps {
            ("outlet", "patch")
        } else {
            ("walls", "wall")
        }
    })
}

/// The curved edges side by side on one 2D block `2 size` by `size`: an arc along the
/// bottom, a spline along the top, a polyLine down the right side, the left side straight;
/// each side is its own patch, named after its edge.
pub fn curved_edges(size: f64, n: u32) -> String {
    let (w, h) = (2.0 * size, size);
    let z = (0.0, 0.2 * size);
    let mut dict = DictBuilder::new(w);
    dict.hex_slab(
        [xy(0.0, 0.0), xy(w, 0.0), xy(w, h), xy(0.0, h)],
        z,
        [2 * n, n, 1],
        [1.0, 1.0, 1.0],
    );
    for zk in [z.0, z.1] {
        let at = |x: f64, y: f64| DVec3::new(x, y, zk);
        dict.arc(at(0.0, 0.0), at(w, 0.0), at(0.5 * w, -0.25 * h));
        let wave: Vec<DVec3> = (1..8)
            .map(|i| {
                let t = f64::from(i) / 8.0;
                at(
                    w * (1.0 - t),
                    h + 0.12 * h * (std::f64::consts::TAU * 2.0 * t).sin(),
                )
            })
            .collect();
        dict.spline(at(w, h), at(0.0, h), &wave);
        let zigzag = [
            at(w + 0.15 * h, 0.75 * h),
            at(w, 0.5 * h),
            at(w + 0.15 * h, 0.25 * h),
        ];
        dict.poly_line(at(w, h), at(w, 0.0), &zigzag);
    }
    let eps = size * 1e-6;
    dict.finish(|face| {
        if is_front_or_back(face.normal) {
            ("frontAndBack", "empty")
        } else if face.centre.x < eps {
            ("straightEdge", "wall")
        } else if face.centre.x > w - eps {
            ("polyLineEdge", "wall")
        } else if face.centre.y < 0.5 * h {
            ("arcEdge", "wall")
        } else {
            ("splineEdge", "wall")
        }
    })
}

/// The periodic channel: a 2D channel `length` by `height` whose inlet and outlet are a
/// pair of cyclic patches, so what leaves on the right comes back on the left.
pub fn cyclic_channel(length: f64, height: f64, n: u32) -> String {
    let mut dict = DictBuilder::new(length);
    dict.hex_box(
        DVec3::ZERO,
        DVec3::new(length, height, 0.1 * height),
        [cells_along(length, height, n), n, 1],
        [1.0, 1.0, 1.0],
    );
    let eps = length * 1e-6;
    dict.finish(|face| {
        if is_front_or_back(face.normal) {
            ("frontAndBack", "empty")
        } else if face.centre.x < eps {
            ("left", "cyclic; neighbourPatch right")
        } else if face.centre.x > length - eps {
            ("right", "cyclic; neighbourPatch left")
        } else {
            ("walls", "wall")
        }
    })
}
