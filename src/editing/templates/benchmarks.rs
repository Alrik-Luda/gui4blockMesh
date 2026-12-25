//! Benchmark cases with published reference data, written with [`DictBuilder`]. Each is 2D,
//! one cell thick along z between `frontAndBack` patches of type `empty`, and keeps the
//! proportions of its publication; only the reference length (the step height, the chord,
//! …) is set by the user.

use glam::{DVec2, DVec3};

use super::builder::{DictBuilder, OuterFace, grading_to_match};

/// The patch of the two faces a 2D template is one cell thick between.
fn is_front_or_back(face: &OuterFace) -> bool {
    face.normal.z.abs() > 0.99
}

/// A point in the plane z = 0.
fn xy(x: f64, y: f64) -> DVec3 {
    DVec3::new(x, y, 0.0)
}

/// The lid-driven cavity of Ghia, Ghia & Shin (1982): a square of `side` whose top wall
/// moves; `n` cells along each side.
pub fn lid_driven_cavity(side: f64, n: u32) -> String {
    let mut dict = DictBuilder::new(side);
    dict.hex_box(
        DVec3::ZERO,
        DVec3::new(side, side, 0.1 * side),
        [n, n, 1],
        [1.0, 1.0, 1.0],
    );
    dict.finish(|face| {
        if is_front_or_back(&face) {
            ("frontAndBack", "empty")
        } else if face.faces(DVec3::Y) {
            ("movingWall", "wall")
        } else {
            ("fixedWalls", "wall")
        }
    })
}

/// The backward-facing step of Driver & Seegmiller (1985): step height `h`, a channel 8 h
/// high before the step and 9 h after it (expansion ratio 1.125), from 4 h before the step
/// to 30 h behind it; `n` cells across the step, the cells after the step finer toward it.
pub fn backward_facing_step(h: f64, n: u32) -> String {
    let (x0, x1, top) = (-4.0 * h, 30.0 * h, 9.0 * h);
    let z = (0.0, h);
    let mut dict = DictBuilder::new(x1 - x0);
    // Above the step the cells grow from the step's size toward the upper wall.
    let (n_before, n_after, n_above, above) = (n, 6 * n, 3 * n, 6.0);
    dict.hex_slab(
        [xy(x0, h), xy(0.0, h), xy(0.0, top), xy(x0, top)],
        z,
        [n_before, n_above, 1],
        [0.5, above, 1.0],
    );
    dict.hex_slab(
        [xy(0.0, 0.0), xy(x1, 0.0), xy(x1, h), xy(0.0, h)],
        z,
        [n_after, n, 1],
        [4.0, 1.0, 1.0],
    );
    dict.hex_slab(
        [xy(0.0, h), xy(x1, h), xy(x1, top), xy(0.0, top)],
        z,
        [n_after, n_above, 1],
        [4.0, above, 1.0],
    );
    let eps = h * 1e-6;
    dict.finish(|face| {
        if is_front_or_back(&face) {
            ("frontAndBack", "empty")
        } else if face.centre.x < x0 + eps {
            ("inlet", "patch")
        } else if face.centre.x > x1 - eps {
            ("outlet", "patch")
        } else if face.centre.y > top - eps {
            ("upperWall", "wall")
        } else {
            ("lowerWall", "wall")
        }
    })
}

/// The zero-pressure-gradient flat plate of the NASA Turbulence Modeling Resource: a plate
/// `length` long from x = 0, a symmetry plane before it from −length/6, and the domain
/// length/2 high; the cells finer toward the plate and its leading edge.
pub fn flat_plate(length: f64, n: u32) -> String {
    let (x0, top) = (-length / 6.0, 0.5 * length);
    let z = (0.0, 0.05 * length);
    let mut dict = DictBuilder::new(length);
    dict.hex_slab(
        [xy(x0, 0.0), xy(0.0, 0.0), xy(0.0, top), xy(x0, top)],
        z,
        [n, 2 * n, 1],
        [0.2, 100.0, 1.0],
    );
    dict.hex_slab(
        [xy(0.0, 0.0), xy(length, 0.0), xy(length, top), xy(0.0, top)],
        z,
        [3 * n, 2 * n, 1],
        [20.0, 100.0, 1.0],
    );
    let eps = length * 1e-6;
    dict.finish(|face| {
        if is_front_or_back(&face) {
            ("frontAndBack", "empty")
        } else if face.centre.x < x0 + eps {
            ("inlet", "patch")
        } else if face.centre.x > length - eps {
            ("outlet", "patch")
        } else if face.centre.y > top - eps {
            ("top", "patch")
        } else if face.centre.x < 0.0 {
            ("symmetry", "symmetryPlane")
        } else {
            ("plate", "wall")
        }
    })
}

/// The 2D cylinder in a channel of the DFG benchmark (Schäfer & Turek 1996): a cylinder of
/// diameter `d` at (2 d, 2 d) in a channel 22 d long and 4.1 d high, slightly off the
/// middle as published. An O-grid of four blocks rings the cylinder inside a square of side
/// 2 d; eight blocks fill the channel around it.
pub fn cylinder_in_channel(d: f64, n: u32) -> String {
    let (length, height) = (22.0 * d, 4.1 * d);
    let centre = DVec2::new(2.0 * d, 2.0 * d);
    let (r, a) = (0.5 * d, d);
    let z = (0.0, 0.41 * d);
    let mut dict = DictBuilder::new(length);
    // The ring: block k runs from the corner direction at -45° + 90° k to the next, x1
    // outward from the cylinder, x2 counter-clockwise.
    let corner = |k: usize| {
        let angle = (-45.0 + 90.0 * k as f64).to_radians();
        DVec2::new(angle.cos(), angle.sin())
    };
    let on_circle = |dir: DVec2| centre + dir * r;
    let on_square = |dir: DVec2| centre + dir * (a * std::f64::consts::SQRT_2);
    let to3 = |p: DVec2, z: f64| DVec3::new(p.x, p.y, z);
    for k in 0..4 {
        let (d0, d1) = (corner(k), corner(k + 1));
        dict.hex_slab(
            [
                to3(on_circle(d0), 0.0),
                to3(on_square(d0), 0.0),
                to3(on_square(d1), 0.0),
                to3(on_circle(d1), 0.0),
            ],
            z,
            [n, n, 1],
            [4.0, 1.0, 1.0],
        );
        let mid = (d0 + d1).normalize();
        for zk in [z.0, z.1] {
            dict.arc(
                to3(on_circle(d0), zk),
                to3(on_circle(d1), zk),
                to3(on_circle(mid), zk),
            );
        }
    }
    // The blocks around: three bands along x and three along y, the middle one the ring's.
    let xs = [0.0, centre.x - a, centre.x + a, length];
    let ys = [0.0, centre.y - a, centre.y + a, height];
    let n_x = [n, n, 8 * n];
    let n_y = [n, n, n];
    let grading_x = [1.0, 1.0, 4.0];
    for i in 0..3 {
        for j in 0..3 {
            if i == 1 && j == 1 {
                continue;
            }
            dict.hex_box(
                DVec3::new(xs[i], ys[j], z.0),
                DVec3::new(xs[i + 1], ys[j + 1], z.1),
                [n_x[i], n_y[j], 1],
                [grading_x[i], 1.0, 1.0],
            );
        }
    }
    let eps = d * 1e-6;
    dict.finish(|face| {
        let from_centre = DVec2::new(face.centre.x, face.centre.y).distance(centre);
        if is_front_or_back(&face) {
            ("frontAndBack", "empty")
        } else if face.centre.x < eps {
            ("inlet", "patch")
        } else if face.centre.x > length - eps {
            ("outlet", "patch")
        } else if from_centre < 0.75 * d {
            ("cylinder", "wall")
        } else {
            ("walls", "wall")
        }
    })
}

/// Half the thickness of the NACA 0012 at `x` of the chord (0 to 1), with the trailing edge
/// closed (the last coefficient −0.1036 instead of −0.1015).
fn naca0012_half_thickness(x: f64) -> f64 {
    let x = x.clamp(0.0, 1.0);
    0.6 * (0.2969 * x.sqrt() - 0.1260 * x - 0.3516 * x * x + 0.2843 * x.powi(3)
        - 0.1036 * x.powi(4))
}

/// The NACA 0012 at zero incidence in a C-grid of six blocks (Ladson 1988, the NASA
/// Turbulence Modeling Resource case): chord `chord` from the origin along x, the profile
/// as splines split at 0.3 chord on each side, a far field that is a half circle of 5
/// chords about the trailing edge, and a wake 8 chords long. Two blocks wrap the nose, two
/// run on to the trailing edge, two follow the wake; the far field is split where the
/// cells along it match those along the profile, and the cells are finer toward the
/// profile. The leading and trailing edges are corners of blocks on both sides, so each
/// side of the profile is two edges: blockMesh allows one edge between two points.
pub fn naca0012(chord: f64, n: u32) -> String {
    let c = chord;
    let (far, wake) = (5.0 * c, 8.0 * c);
    let split = 0.3 * c;
    let z = (0.0, 0.1 * c);
    let surface = |x: f64, upper: bool| {
        let y = c * naca0012_half_thickness(x / c);
        xy(x, if upper { y } else { -y })
    };
    // Profile points strictly between chord positions `from` and `to`, cosine-spaced so
    // both ends get more.
    let samples = |from: f64, to: f64, upper: bool| -> Vec<DVec3> {
        let count = 16;
        (1..count)
            .map(|i| {
                let t = f64::from(i) / f64::from(count);
                let s = 0.5 * (1.0 - (std::f64::consts::PI * t).cos());
                surface(from + (to - from) * s, upper)
            })
            .collect()
    };
    let (n_radial, n_nose, n_along, n_wake) = (2 * n, n, 2 * n, 2 * n);
    // The far field: a half circle about the trailing edge, split where the share of the
    // cells along it matches the nose's.
    let on_far = |degrees: f64| {
        let a = degrees.to_radians();
        xy(c + far * a.cos(), far * a.sin())
    };
    let nose_share = f64::from(n_nose) / f64::from(n_nose + n_along);
    let split_angle = 180.0 - 90.0 * nose_share;
    let (le, te) = (xy(0.0, 0.0), xy(c, 0.0));
    let (u, l) = (surface(split, true), surface(split, false));
    let f = on_far(180.0);
    let (t1, b1) = (on_far(split_angle), on_far(-split_angle));
    let (t2, t3) = (xy(c, far), xy(c + wake, far));
    let (b2, b3) = (xy(c, -far), xy(c + wake, -far));
    let w = xy(c + wake, 0.0);
    let out = 200.0;
    let mut dict = DictBuilder::new(far + wake);
    dict.hex_slab([le, u, t1, f], z, [n_nose, n_radial, 1], [1.0, out, 1.0]);
    dict.hex_slab(
        [f, b1, l, le],
        z,
        [n_nose, n_radial, 1],
        [1.0, 1.0 / out, 1.0],
    );
    dict.hex_slab([u, te, t2, t1], z, [n_along, n_radial, 1], [1.0, out, 1.0]);
    dict.hex_slab(
        [b1, b2, te, l],
        z,
        [n_along, n_radial, 1],
        [1.0, 1.0 / out, 1.0],
    );
    let lift = |face: [DVec3; 4]| {
        let at = |p: DVec3, zk: f64| DVec3::new(p.x, p.y, zk);
        [
            at(face[0], z.0),
            at(face[1], z.0),
            at(face[2], z.0),
            at(face[3], z.0),
            at(face[0], z.1),
            at(face[1], z.1),
            at(face[2], z.1),
            at(face[3], z.1),
        ]
    };
    // The wake: its edge along the cut fine at the trailing edge, its outer edge even.
    let (g, i) = (20.0, 1.0 / out);
    dict.hex_edge_graded(
        lift([te, w, t3, t2]),
        [n_wake, n_radial, 1],
        [g, 1.0, 1.0, g, out, out, out, out, 1.0, 1.0, 1.0, 1.0],
    );
    dict.hex_edge_graded(
        lift([b2, b3, w, te]),
        [n_wake, n_radial, 1],
        [1.0, g, g, 1.0, i, i, i, i, 1.0, 1.0, 1.0, 1.0],
    );
    for zk in [z.0, z.1] {
        let at = |p: DVec3| DVec3::new(p.x, p.y, zk);
        let on_level = |points: Vec<DVec3>| points.into_iter().map(at).collect::<Vec<_>>();
        dict.spline(at(le), at(u), &on_level(samples(0.0, split, true)));
        dict.spline(at(u), at(te), &on_level(samples(split, c, true)));
        dict.spline(at(l), at(le), &on_level(samples(split, 0.0, false)));
        dict.spline(at(l), at(te), &on_level(samples(split, c, false)));
        let mid = |a: f64, b: f64| at(on_far(0.5 * (a + b)));
        dict.arc(at(f), at(t1), mid(180.0, split_angle));
        dict.arc(at(t1), at(t2), mid(split_angle, 90.0));
        dict.arc(at(f), at(b1), mid(-180.0, -split_angle));
        dict.arc(at(b1), at(b2), mid(-split_angle, -90.0));
    }
    dict.finish(|face| {
        let near_profile =
            face.centre.x > -0.1 * c && face.centre.x < 1.1 * c && face.centre.y.abs() < 0.2 * c;
        if is_front_or_back(&face) {
            ("frontAndBack", "empty")
        } else if near_profile {
            ("aerofoil", "wall")
        } else if face.centre.x > c + wake - 1e-6 * c {
            ("outlet", "patch")
        } else {
            ("farField", "patch")
        }
    })
}

/// The Sod shock tube (Sod 1978): a tube `length` long along x, one cell across, `n` × 10
/// cells along it; the diaphragm is set in the middle by the initial fields, not the mesh.
pub fn sod_shock_tube(length: f64, n: u32) -> String {
    let side = 0.01 * length;
    let mut dict = DictBuilder::new(length);
    dict.hex_box(
        DVec3::new(-0.5 * length, -0.5 * side, -0.5 * side),
        DVec3::new(0.5 * length, 0.5 * side, 0.5 * side),
        [10 * n, 1, 1],
        [1.0, 1.0, 1.0],
    );
    dict.finish(|face| {
        if face.normal.x.abs() > 0.99 {
            ("sides", "patch")
        } else {
            ("empty", "empty")
        }
    })
}

/// The dam break of Martin & Moyce (1952): a water column `a` wide and 2 a high against the
/// left wall of a tank 5 a long and 4 a high; the mesh is split at the column's edges so
/// its fields can be set cell by cell. `n` cells across `a`.
pub fn dam_break(a: f64, n: u32) -> String {
    let (length, height) = (5.0 * a, 4.0 * a);
    let z = (0.0, 0.1 * a);
    let mut dict = DictBuilder::new(length);
    let xs = [0.0, a, length];
    let ys = [0.0, 2.0 * a, height];
    let n_x = [n, 4 * n];
    let n_y = [2 * n, 2 * n];
    for i in 0..2 {
        for j in 0..2 {
            dict.hex_box(
                DVec3::new(xs[i], ys[j], z.0),
                DVec3::new(xs[i + 1], ys[j + 1], z.1),
                [n_x[i], n_y[j], 1],
                [1.0, 1.0, 1.0],
            );
        }
    }
    let eps = a * 1e-6;
    dict.finish(|face| {
        if is_front_or_back(&face) {
            ("frontAndBack", "empty")
        } else if face.centre.x < eps {
            ("leftWall", "wall")
        } else if face.centre.x > length - eps {
            ("rightWall", "wall")
        } else if face.centre.y < eps {
            ("lowerWall", "wall")
        } else {
            ("atmosphere", "patch")
        }
    })
}

/// The Mach 3 wind tunnel with a forward-facing step of Woodward & Colella (1984): a tunnel
/// `height` high and 3 heights long, the step 0.2 heights high from 0.6 heights on. `n` × 5
/// cells across the tunnel, even everywhere.
pub fn forward_step(height: f64, n: u32) -> String {
    let h = height;
    let (step_x, step_y, length) = (0.6 * h, 0.2 * h, 3.0 * h);
    let z = (0.0, 0.05 * h);
    let c = 5 * n;
    let per = |l: f64| ((f64::from(c) * l / h).round() as u32).max(1);
    let mut dict = DictBuilder::new(length);
    dict.hex_box(
        DVec3::new(0.0, 0.0, z.0),
        DVec3::new(step_x, step_y, z.1),
        [per(step_x), per(step_y), 1],
        [1.0, 1.0, 1.0],
    );
    dict.hex_box(
        DVec3::new(0.0, step_y, z.0),
        DVec3::new(step_x, h, z.1),
        [per(step_x), per(h - step_y), 1],
        [1.0, 1.0, 1.0],
    );
    dict.hex_box(
        DVec3::new(step_x, step_y, z.0),
        DVec3::new(length, h, z.1),
        [per(length - step_x), per(h - step_y), 1],
        [1.0, 1.0, 1.0],
    );
    let eps = h * 1e-6;
    dict.finish(|face| {
        if is_front_or_back(&face) {
            ("frontAndBack", "empty")
        } else if face.centre.x < eps {
            ("inlet", "patch")
        } else if face.centre.x > length - eps {
            ("outlet", "patch")
        } else if face.centre.y > h - eps {
            ("top", "symmetryPlane")
        } else if face.centre.y < eps {
            ("bottom", "symmetryPlane")
        } else {
            ("obstacle", "wall")
        }
    })
}

/// Bands of a 2D grid around a body: three spans along one axis, the middle one the body's,
/// cut into cells that meet the body's even cells of `body_cell` without a jump. Returns the
/// cell counts and gradings (along the axis) of the three spans.
fn bands_around(edges: [f64; 4], n_body: u32, n_outer: [u32; 2]) -> ([u32; 3], [f64; 3]) {
    let body_cell = (edges[2] - edges[1]) / f64::from(n_body);
    let before = grading_to_match(edges[1] - edges[0], n_outer[0], body_cell);
    let after = grading_to_match(edges[3] - edges[2], n_outer[1], body_cell);
    ([n_outer[0], n_body, n_outer[1]], [1.0 / before, 1.0, after])
}

/// The square cylinder of Lyn et al. (1995), as set up for the comparisons that followed:
/// a cylinder of side `d` whose front face is 4 d behind the inlet, in a domain 20 d long and
/// 14 d high, centred across it; eight blocks around it, their cells growing away from it.
pub fn square_cylinder(d: f64, n: u32) -> String {
    let xs = [0.0, 4.0 * d, 5.0 * d, 20.0 * d];
    let ys = [0.0, 6.5 * d, 7.5 * d, 14.0 * d];
    let z = (0.0, 0.5 * d);
    let (n_x, g_x) = bands_around(xs, n, [2 * n, 4 * n]);
    let (n_y, g_y) = bands_around(ys, n, [2 * n, 2 * n]);
    let mut dict = DictBuilder::new(xs[3]);
    for i in 0..3 {
        for j in 0..3 {
            if i == 1 && j == 1 {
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
    let eps = d * 1e-6;
    dict.finish(|face| {
        let inside = |v: f64, low: f64, high: f64| v > low - eps && v < high + eps;
        if is_front_or_back(&face) {
            ("frontAndBack", "empty")
        } else if face.centre.x < eps {
            ("inlet", "patch")
        } else if face.centre.x > xs[3] - eps {
            ("outlet", "patch")
        } else if inside(face.centre.x, xs[1], xs[2]) && inside(face.centre.y, ys[1], ys[2]) {
            ("cylinder", "wall")
        } else if face.centre.y < 0.5 * ys[3] {
            ("bottom", "symmetryPlane")
        } else {
            ("top", "symmetryPlane")
        }
    })
}

/// The wall-mounted cube of Martinuzzi & Tropea (1993), as set up for the comparisons that
/// followed: a cube of side `h` in a channel 2 h high, its front face 3 h behind the inlet,
/// the domain 10 h long and 7 h wide with the cube in the middle; seventeen blocks around
/// it, `n` even cells per h.
pub fn wall_mounted_cube(h: f64, n: u32) -> String {
    let xs = [0.0, 3.0 * h, 4.0 * h, 10.0 * h];
    let ys = [0.0, h, 2.0 * h];
    let zs = [0.0, 3.0 * h, 4.0 * h, 7.0 * h];
    let cells = |a: f64, b: f64| ((f64::from(n) * (b - a) / h).round() as u32).max(1);
    let mut dict = DictBuilder::new(xs[3]);
    for i in 0..3 {
        for j in 0..2 {
            for k in 0..3 {
                if i == 1 && j == 0 && k == 1 {
                    continue;
                }
                dict.hex_box(
                    DVec3::new(xs[i], ys[j], zs[k]),
                    DVec3::new(xs[i + 1], ys[j + 1], zs[k + 1]),
                    [
                        cells(xs[i], xs[i + 1]),
                        cells(ys[j], ys[j + 1]),
                        cells(zs[k], zs[k + 1]),
                    ],
                    [1.0, 1.0, 1.0],
                );
            }
        }
    }
    let eps = h * 1e-6;
    dict.finish(|face| {
        let c = face.centre;
        let on_cube = c.x > xs[1] - eps
            && c.x < xs[2] + eps
            && c.y < h + eps
            && c.z > zs[1] - eps
            && c.z < zs[2] + eps
            && c.y > eps;
        if c.x < eps {
            ("inlet", "patch")
        } else if c.x > xs[3] - eps {
            ("outlet", "patch")
        } else if on_cube {
            ("cube", "wall")
        } else if c.y < eps {
            ("bottom", "wall")
        } else if c.y > ys[2] - eps {
            ("top", "wall")
        } else if c.z < 0.5 * zs[3] {
            ("side1", "symmetryPlane")
        } else {
            ("side2", "symmetryPlane")
        }
    })
}

/// The bump in a channel of the NASA Turbulence Modeling Resource: a wall `length` long
/// (1.5 in the published units) carrying the bump y = 0.05 sin⁴(π x / 0.9 − π / 3) between
/// 0.3 and 1.2, symmetry planes 25 units before and after it, the channel 5 units high; all
/// scaled by `length` / 1.5. The cells are finer toward the wall and its ends.
pub fn bump_in_channel(length: f64, n: u32) -> String {
    let k = length / 1.5;
    let bump = |x: f64| {
        let u = x / k;
        if (0.3..=1.2).contains(&u) {
            0.05 * k
                * (std::f64::consts::PI * u / 0.9 - std::f64::consts::PI / 3.0)
                    .sin()
                    .powi(4)
        } else {
            0.0
        }
    };
    let (x0, x1, top) = (-25.0 * k, length + 25.0 * k, 5.0 * k);
    let z = (0.0, 0.05 * k);
    let (n_wall, n_far, n_y) = (3 * n, 2 * n, 2 * n);
    let wall_cell = length / f64::from(n_wall);
    let g_far = grading_to_match(25.0 * k, n_far, wall_cell);
    let g_y = 100.0;
    let mut dict = DictBuilder::new(x1 - x0);
    dict.hex_slab(
        [xy(x0, 0.0), xy(0.0, 0.0), xy(0.0, top), xy(x0, top)],
        z,
        [n_far, n_y, 1],
        [1.0 / g_far, g_y, 1.0],
    );
    dict.hex_slab(
        [xy(0.0, 0.0), xy(length, 0.0), xy(length, top), xy(0.0, top)],
        z,
        [n_wall, n_y, 1],
        [1.0, g_y, 1.0],
    );
    dict.hex_slab(
        [xy(length, 0.0), xy(x1, 0.0), xy(x1, top), xy(length, top)],
        z,
        [n_far, n_y, 1],
        [g_far, g_y, 1.0],
    );
    for zk in [z.0, z.1] {
        let inner: Vec<DVec3> = (1..40)
            .map(|i| {
                let x = length * f64::from(i) / 40.0;
                DVec3::new(x, bump(x), zk)
            })
            .collect();
        dict.spline(
            DVec3::new(0.0, 0.0, zk),
            DVec3::new(length, 0.0, zk),
            &inner,
        );
    }
    let eps = k * 1e-6;
    dict.finish(|face| {
        if is_front_or_back(&face) {
            ("frontAndBack", "empty")
        } else if face.centre.x < x0 + eps {
            ("inlet", "patch")
        } else if face.centre.x > x1 - eps {
            ("outlet", "patch")
        } else if face.centre.y > top - eps {
            ("top", "symmetryPlane")
        } else if face.centre.x > 0.0 && face.centre.x < length {
            ("bump", "wall")
        } else {
            ("symmetry", "symmetryPlane")
        }
    })
}

/// The asymmetric planar diffuser of Buice & Eaton (1997): an inlet channel `h` high, then
/// one wall opening at 10° over 21 h to 4.7 h, then a straight outlet channel; the inlet
/// channel is 20 h long and the outlet one 30 h (the published diffuser's rounded corners
/// are left sharp).
pub fn planar_diffuser(h: f64, n: u32) -> String {
    let drop = 21.0 * h * 10f64.to_radians().tan();
    let (x0, x1, x2) = (-20.0 * h, 21.0 * h, 51.0 * h);
    let z = (0.0, 0.5 * h);
    let n_y = 2 * n;
    let (n_in, n_diff, n_out) = (4 * n, 4 * n, 4 * n);
    let mut dict = DictBuilder::new(x2 - x0);
    dict.hex_slab(
        [xy(x0, 0.0), xy(0.0, 0.0), xy(0.0, h), xy(x0, h)],
        z,
        [n_in, n_y, 1],
        [1.0, 1.0, 1.0],
    );
    dict.hex_slab(
        [xy(0.0, 0.0), xy(x1, -drop), xy(x1, h), xy(0.0, h)],
        z,
        [n_diff, n_y, 1],
        [1.0, 1.0, 1.0],
    );
    dict.hex_slab(
        [xy(x1, -drop), xy(x2, -drop), xy(x2, h), xy(x1, h)],
        z,
        [n_out, n_y, 1],
        [1.0, 1.0, 1.0],
    );
    let eps = h * 1e-6;
    dict.finish(|face| {
        if is_front_or_back(&face) {
            ("frontAndBack", "empty")
        } else if face.centre.x < x0 + eps {
            ("inlet", "patch")
        } else if face.centre.x > x2 - eps {
            ("outlet", "patch")
        } else if face.centre.y > h - eps {
            ("upperWall", "wall")
        } else {
            ("lowerWall", "wall")
        }
    })
}

/// A point in the (x, r) plane of an axisymmetric wedge.
pub(super) fn xr(x: f64, r: f64) -> DVec2 {
    DVec2::new(x, r)
}

/// The patches of an axisymmetric wedge from `x0` to `x1`: the two wedge sides, inlet and
/// outlet, and the wall for everything else.
pub(super) fn wedge_patches(
    x0: f64,
    x1: f64,
    eps: f64,
) -> impl Fn(OuterFace) -> super::builder::PatchOf {
    move |face: OuterFace| {
        if face.normal.z < -0.9 {
            ("front", "wedge")
        } else if face.normal.z > 0.9 {
            ("back", "wedge")
        } else if face.centre.x < x0 + eps {
            ("inlet", "patch")
        } else if face.centre.x > x1 - eps {
            ("outlet", "patch")
        } else {
            ("wall", "wall")
        }
    }
}

/// The conical diffuser of Azad (1996) as an axisymmetric 5° wedge: an inlet pipe of
/// diameter `d` and 4 d long, a cone of 8° (4° half angle) to twice the diameter (area ratio
/// 4), and an outlet pipe 4 d long; cells finer toward the wall.
pub fn conical_diffuser(d: f64, n: u32) -> String {
    let r = 0.5 * d;
    let cone = r / 4f64.to_radians().tan();
    let (x0, x1, x2) = (-4.0 * d, cone, cone + 4.0 * d);
    let n_r = n;
    let grading = 0.2;
    let mut dict = DictBuilder::new(x2 - x0);
    dict.wedge_slab(
        [xr(x0, 0.0), xr(0.0, 0.0), xr(0.0, r), xr(x0, r)],
        [4 * n, n_r],
        [1.0, grading],
    );
    dict.wedge_slab(
        [xr(0.0, 0.0), xr(x1, 0.0), xr(x1, 2.0 * r), xr(0.0, r)],
        [7 * n, n_r],
        [1.0, grading],
    );
    dict.wedge_slab(
        [xr(x1, 0.0), xr(x2, 0.0), xr(x2, 2.0 * r), xr(x1, 2.0 * r)],
        [4 * n, n_r],
        [1.0, grading],
    );
    dict.finish(wedge_patches(x0, x2, d * 1e-6))
}

/// The FDA benchmark nozzle (round robin of 2011) with the gradual cone as an axisymmetric
/// 5° wedge: a pipe of diameter `d`, a cone of 20° (10° half angle) to the throat of d / 3,
/// the throat 10/3 d long, and the sudden expansion back to d; the inlet pipe is 5 d long and
/// the outlet pipe 10 d. Cells finer toward the throat's wall.
pub fn fda_nozzle(d: f64, n: u32) -> String {
    let (r, rt) = (0.5 * d, d / 6.0);
    let cone = (r - rt) / 10f64.to_radians().tan();
    let throat = 10.0 / 3.0 * d;
    let (x0, x1, x2, x3) = (-5.0 * d, cone, cone + throat, cone + throat + 10.0 * d);
    let n_r = n;
    let mut dict = DictBuilder::new(x3 - x0);
    dict.wedge_slab(
        [xr(x0, 0.0), xr(0.0, 0.0), xr(0.0, r), xr(x0, r)],
        [3 * n, n_r],
        [1.0, 1.0],
    );
    dict.wedge_slab(
        [xr(0.0, 0.0), xr(x1, 0.0), xr(x1, rt), xr(0.0, r)],
        [2 * n, n_r],
        [1.0, 1.0],
    );
    dict.wedge_slab(
        [xr(x1, 0.0), xr(x2, 0.0), xr(x2, rt), xr(x1, rt)],
        [4 * n, n_r],
        [1.0, 1.0],
    );
    let n_jet = 8 * n;
    dict.wedge_slab(
        [xr(x2, 0.0), xr(x3, 0.0), xr(x3, rt), xr(x2, rt)],
        [n_jet, n_r],
        [4.0, 1.0],
    );
    let outer_cell = rt / f64::from(n_r);
    let g_outer = grading_to_match(r - rt, 2 * n_r, outer_cell);
    dict.wedge_slab(
        [xr(x2, rt), xr(x3, rt), xr(x3, r), xr(x2, r)],
        [n_jet, 2 * n_r],
        [4.0, g_outer],
    );
    dict.finish(wedge_patches(x0, x3, d * 1e-6))
}
