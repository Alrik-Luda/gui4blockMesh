//! Starting points for common engineering tasks, written with [`DictBuilder`]: flow
//! meters, nozzles, a seal, a ribbed channel and a wind tunnel. The axisymmetric ones are 5°
//! wedges about the x axis.

use glam::DVec3;

use super::benchmarks::{wedge_patches, xr};
use super::builder::{DictBuilder, OuterFace, grading_to_match};

/// A point in the plane z = 0.
fn xy(x: f64, y: f64) -> DVec3 {
    DVec3::new(x, y, 0.0)
}

/// True for the two faces a 2D template is one cell thick between.
fn is_front_or_back(face: &OuterFace) -> bool {
    face.normal.z.abs() > 0.99
}

/// Wedge blocks along the axis through the sections `(x, r)` in turn: one block from each
/// section to the next, from the axis to the wall, with `cells` along each and `n_r` across,
/// graded `radial` toward the wall.
fn wedge_along(
    dict: &mut DictBuilder,
    sections: &[(f64, f64)],
    cells: &[u32],
    n_r: u32,
    radial: f64,
) {
    for (i, pair) in sections.windows(2).enumerate() {
        let ((x0, r0), (x1, r1)) = (pair[0], pair[1]);
        dict.wedge_slab(
            [xr(x0, 0.0), xr(x1, 0.0), xr(x1, r1), xr(x0, r0)],
            [cells[i], n_r],
            [1.0, radial],
        );
    }
}

/// The classical Venturi tube of ISO 5167-4 as an axisymmetric wedge: a pipe of diameter
/// `d`, a 21° cone to the throat of half the diameter (β = 0.5), the throat one throat
/// diameter long, and a 15° cone back to the pipe; 4 d of pipe before and 6 d after.
pub fn venturi(d: f64, n: u32) -> String {
    let (r, rt) = (0.5 * d, 0.25 * d);
    let convergent = (r - rt) / 10.5f64.to_radians().tan();
    let divergent = (r - rt) / 7.5f64.to_radians().tan();
    let x1 = convergent;
    let x2 = x1 + 2.0 * rt;
    let x3 = x2 + divergent;
    let (x0, x4) = (-4.0 * d, x3 + 6.0 * d);
    let sections = [(x0, r), (0.0, r), (x1, rt), (x2, rt), (x3, r), (x4, r)];
    let mut dict = DictBuilder::new(x4 - x0);
    wedge_along(
        &mut dict,
        &sections,
        &[4 * n, 2 * n, n, 2 * n, 6 * n],
        n,
        0.3,
    );
    dict.finish(wedge_patches(x0, x4, d * 1e-6))
}

/// The orifice plate of ISO 5167-2 as an axisymmetric wedge: a square-edged plate 0.02 d
/// thick with a bore of half the pipe diameter `d` (β = 0.5), 5 d of pipe before it and 10 d
/// after; the cells along the pipe shrink toward the plate to meet the bore's.
pub fn orifice_plate(d: f64, n: u32) -> String {
    let (r, rb) = (0.5 * d, 0.25 * d);
    let e = 0.02 * d;
    let (x0, x2) = (-5.0 * d, e + 10.0 * d);
    let n_plate = 2;
    let plate_cell = e / f64::from(n_plate);
    let (n_up, n_down) = (6 * n, 10 * n);
    let g_up = grading_to_match(-x0, n_up, plate_cell);
    let g_down = grading_to_match(x2 - e, n_down, plate_cell);
    let mut dict = DictBuilder::new(x2 - x0);
    for (r_low, r_high) in [(0.0, rb), (rb, r)] {
        dict.wedge_slab(
            [
                xr(x0, r_low),
                xr(0.0, r_low),
                xr(0.0, r_high),
                xr(x0, r_high),
            ],
            [n_up, n],
            [1.0 / g_up, 1.0],
        );
        dict.wedge_slab(
            [xr(e, r_low), xr(x2, r_low), xr(x2, r_high), xr(e, r_high)],
            [n_down, n],
            [g_down, 1.0],
        );
    }
    dict.wedge_slab(
        [xr(0.0, 0.0), xr(e, 0.0), xr(e, rb), xr(0.0, rb)],
        [n_plate, n],
        [1.0, 1.0],
    );
    dict.finish(wedge_patches(x0, x2, d * 1e-6))
}

/// A conical convergent-divergent (de Laval) nozzle as an axisymmetric wedge: throat
/// diameter `d`, inlet and exit both of twice the diameter (area ratio 4 each way), a 30°
/// half-angle cone in and a 15° one out, after one throat diameter of straight inlet.
pub fn laval_nozzle(d: f64, n: u32) -> String {
    let (rt, r) = (0.5 * d, d);
    let x1 = (r - rt) / 30f64.to_radians().tan();
    let x2 = x1 + (r - rt) / 15f64.to_radians().tan();
    let x0 = -d;
    let sections = [(x0, r), (0.0, r), (x1, rt), (x2, r)];
    let mut dict = DictBuilder::new(x2 - x0);
    wedge_along(&mut dict, &sections, &[2 * n, 2 * n, 4 * n], n, 1.0);
    dict.finish(wedge_patches(x0, x2, d * 1e-6))
}

/// A straight-through labyrinth seal as an axisymmetric wedge: a shaft of radius 50 c under
/// a clearance `c`, three teeth on the casing 2 c wide at a pitch of 8 c with cavities 5 c
/// deep between them, and 6 c of chamber before and after.
pub fn labyrinth_seal(c: f64, n: u32) -> String {
    let shaft = 50.0 * c;
    let (tip, top) = (shaft + c, shaft + 6.0 * c);
    let (tooth, cavity, chamber) = (2.0 * c, 6.0 * c, 6.0 * c);
    let mut xs = vec![0.0, chamber];
    let mut is_tooth = vec![false];
    for i in 0..3 {
        if i > 0 {
            xs.push(xs.last().unwrap() + cavity);
            is_tooth.push(false);
        }
        xs.push(xs.last().unwrap() + tooth);
        is_tooth.push(true);
    }
    xs.push(xs.last().unwrap() + chamber);
    is_tooth.push(false);
    let cell = c / f64::from(n);
    let n_up = 2 * n;
    let g_up = grading_to_match(top - tip, n_up, cell);
    let mut dict = DictBuilder::new(xs[xs.len() - 1] + top);
    for (i, pair) in xs.windows(2).enumerate() {
        let (x0, x1) = (pair[0], pair[1]);
        let n_x = (((x1 - x0) / cell).round() as u32).max(1);
        dict.wedge_slab(
            [xr(x0, shaft), xr(x1, shaft), xr(x1, tip), xr(x0, tip)],
            [n_x, n],
            [1.0, 1.0],
        );
        if !is_tooth[i] {
            dict.wedge_slab(
                [xr(x0, tip), xr(x1, tip), xr(x1, top), xr(x0, top)],
                [n_x, n_up],
                [1.0, g_up],
            );
        }
    }
    let end = xs[xs.len() - 1];
    let eps = c * 1e-6;
    dict.finish(move |face| {
        let r = face.centre.y.hypot(face.centre.z);
        if face.normal.z < -0.9 {
            ("front", "wedge")
        } else if face.normal.z > 0.9 {
            ("back", "wedge")
        } else if face.centre.x < eps {
            ("inlet", "patch")
        } else if face.centre.x > end - eps {
            ("outlet", "patch")
        } else if r < shaft + 0.5 * c {
            ("shaft", "wall")
        } else {
            ("casing", "wall")
        }
    })
}

/// A rib-roughened channel, one period long: ribs `e` high and e wide at a pitch of 10 e on
/// the lower wall of a channel 10 e high (e/H = 0.1), the ends a pair of cyclic patches; the
/// cells finer toward the rib. 2D, one cell thick.
pub fn finned_channel(e: f64, n: u32) -> String {
    let xs = [0.0, 4.5 * e, 5.5 * e, 10.0 * e];
    let ys = [0.0, e, 10.0 * e];
    let z = (0.0, 0.5 * e);
    let cell = e / f64::from(n);
    let n_side = 3 * n;
    let g_side = grading_to_match(4.5 * e, n_side, cell);
    let n_x = [n_side, n, n_side];
    let g_x = [1.0 / g_side, 1.0, g_side];
    let n_y = [n, 2 * n];
    let g_y = [1.0, grading_to_match(9.0 * e, 2 * n, cell)];
    let mut dict = DictBuilder::new(xs[3]);
    for i in 0..3 {
        for j in 0..2 {
            if i == 1 && j == 0 {
                continue;
            }
            dict.hex_box(
                DVec3::new(xs[i], ys[j], z.0),
                DVec3::new(xs[i + 1], ys[j + 1], z.1),
                [n_x[i], n_y[j], 1],
                [g_x[i], g_y[j], 1.0],
            );
        }
    }
    let eps = e * 1e-6;
    dict.finish(|face| {
        if is_front_or_back(&face) {
            ("frontAndBack", "empty")
        } else if face.centre.x < eps {
            ("left", "cyclic; neighbourPatch right")
        } else if face.centre.x > xs[3] - eps {
            ("right", "cyclic; neighbourPatch left")
        } else if face.centre.y > ys[2] - eps {
            ("topWall", "wall")
        } else {
            ("ribbedWall", "wall")
        }
    })
}

/// A 2D wind tunnel around a test section `h` high: a settling chamber 3 h high, a
/// contraction of 9 : 1 whose walls follow a smooth cubic, the test section 4 h long with a
/// square model 0.2 h across in its middle, and a diffuser opening to 1.6 h. The mesh runs
/// in three bands across, the middle one the model's, shaped with the walls.
pub fn wind_tunnel(h: f64, n: u32) -> String {
    let (x_settle, x_contract, x_test0, x_model0) = (-7.0 * h, -5.0 * h, -2.0 * h, -0.1 * h);
    let (x_model1, x_test1, x_end) = (0.1 * h, 2.0 * h, 6.0 * h);
    // How much wider than the test section the tunnel is at x.
    let widening = |x: f64| {
        if x <= x_contract {
            3.0
        } else if x < x_test0 {
            let t = (x - x_contract) / (x_test0 - x_contract);
            3.0 - 2.0 * t * t * (3.0 - 2.0 * t)
        } else if x <= x_test1 {
            1.0
        } else {
            1.0 + 0.6 * (x - x_test1) / (x_end - x_test1)
        }
    };
    let bands = [-0.5 * h, -0.1 * h, 0.1 * h, 0.5 * h];
    let y_at = |j: usize, x: f64| bands[j] * widening(x);
    let xs = [
        x_settle, x_contract, x_test0, x_model0, x_model1, x_test1, x_end,
    ];
    let cell = 0.2 * h / f64::from(n);
    let n_before = 4 * n;
    let g_before = grading_to_match(x_model0 - x_test0, n_before, cell);
    let n_after = 6 * n;
    let g_after = grading_to_match(x_test1 - x_model1, n_after, cell);
    let big_before = cell * g_before;
    let big_after = cell * g_after;
    let even = |length: f64, size: f64| ((length / size).round() as u32).max(1);
    let n_x = [
        even(2.0 * h, big_before),
        even(3.0 * h, big_before),
        n_before,
        n,
        n_after,
        even(4.0 * h, big_after),
    ];
    let g_x = [1.0, 1.0, 1.0 / g_before, 1.0, g_after, 1.0];
    let n_y = [2 * n, n, 2 * n];
    let z = (0.0, 0.1 * h);
    let mut dict = DictBuilder::new(x_end - x_settle);
    for i in 0..6 {
        for (j, n_band) in n_y.iter().enumerate() {
            if i == 3 && j == 1 {
                continue;
            }
            let (xa, xb) = (xs[i], xs[i + 1]);
            dict.hex_slab(
                [
                    xy(xa, y_at(j, xa)),
                    xy(xb, y_at(j, xb)),
                    xy(xb, y_at(j + 1, xb)),
                    xy(xa, y_at(j + 1, xa)),
                ],
                z,
                [n_x[i], *n_band, 1],
                [g_x[i], 1.0, 1.0],
            );
        }
    }
    // The contraction's lines along the tunnel follow the walls' cubic.
    for j in 0..4 {
        for zk in [z.0, z.1] {
            let at = |x: f64| DVec3::new(x, y_at(j, x), zk);
            let inner: Vec<DVec3> = (1..12)
                .map(|i| at(x_contract + (x_test0 - x_contract) * f64::from(i) / 12.0))
                .collect();
            dict.spline(at(x_contract), at(x_test0), &inner);
        }
    }
    let eps = h * 1e-6;
    dict.finish(|face| {
        let near_model = face.centre.x.abs() < 0.15 * h && face.centre.y.abs() < 0.15 * h;
        if is_front_or_back(&face) {
            ("frontAndBack", "empty")
        } else if face.centre.x < x_settle + eps {
            ("inlet", "patch")
        } else if face.centre.x > x_end - eps {
            ("outlet", "patch")
        } else if near_model {
            ("model", "wall")
        } else {
            ("walls", "wall")
        }
    })
}
