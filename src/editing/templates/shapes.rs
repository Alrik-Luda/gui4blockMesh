//! Building-block templates written with [`DictBuilder`]: the pipe bend and the T-junction.

use glam::{DQuat, DVec3};

use super::builder::{DictBuilder, OuterFace};

/// The pipe bend: the standard O-grid (square core of half side 0.4 R, four blocks to the
/// circle) swept by `angle_deg` about a bend centre `bend_radius` from the pipe's axis. The
/// pipe starts at the origin running along +z and bends toward +x; every edge along the
/// pipe is an arc about the bend centre, split into segments of at most 45°.
pub fn pipe_bend(radius: f64, bend_radius: f64, angle_deg: f64, n: u32) -> String {
    let angle = angle_deg.clamp(1.0, 180.0).to_radians();
    let (dict, at) = swept_o_grid(radius, bend_radius, angle, n);
    let start = DVec3::NEG_Z;
    let end = DQuat::from_rotation_y(angle) * DVec3::Z;
    let end_point = at(0.0, 0.0, angle);
    dict.finish(|face: OuterFace| {
        if face.faces(start) && face.centre.z.abs() < radius {
            ("inlet", "patch")
        } else if face.faces(end) && face.centre.distance(end_point) < radius {
            ("outlet", "patch")
        } else {
            ("wall", "wall")
        }
    })
}

/// The torus: the pipe bend closed into a full ring of `ring_radius` about its centre, so it
/// has no ends and its one patch is the wall.
pub fn torus(radius: f64, ring_radius: f64, n: u32) -> String {
    let ring_radius = ring_radius.max(1.5 * radius);
    let (dict, _) = swept_o_grid(radius, ring_radius, std::f64::consts::TAU, n);
    dict.finish(|_| ("wall", "wall"))
}

/// The O-grid of [`pipe_bend`] swept by `angle` (radians, up to a full turn) about a centre
/// `bend_radius` from its axis, and the map from a section's (u, v) at a sweep angle to a
/// position.
fn swept_o_grid(
    radius: f64,
    bend_radius: f64,
    angle: f64,
    n: u32,
) -> (DictBuilder, impl Fn(f64, f64, f64) -> DVec3) {
    let n_segments = (angle / 45f64.to_radians()).ceil().max(1.0) as usize;
    let centre = DVec3::new(bend_radius, 0.0, 0.0);
    // The section at sweep angle phi: (u, v) in the cross-section to a position. At phi = 0
    // the section is the plane z = 0 with u along x and v along y.
    let at = move |u: f64, v: f64, phi: f64| {
        centre + DQuat::from_rotation_y(phi) * DVec3::new(u - bend_radius, v, 0.0)
    };
    let s = 0.4 * radius;
    let c = radius * std::f64::consts::FRAC_1_SQRT_2;
    let core = [[s, -s], [s, s], [-s, s], [-s, -s]];
    let circle = [[c, -c], [c, c], [-c, c], [-c, -c]];
    let mids = [[radius, 0.0], [0.0, radius], [-radius, 0.0], [0.0, -radius]];
    let mut dict = DictBuilder::new(bend_radius + radius);
    let step = angle / n_segments as f64;
    for i in 0..n_segments {
        let (p0, p1) = (step * i as f64, step * (i + 1) as f64);
        let pm = 0.5 * (p0 + p1);
        let core_at = |k: usize, phi: f64| at(core[k % 4][0], core[k % 4][1], phi);
        let ring_at = |k: usize, phi: f64| at(circle[k % 4][0], circle[k % 4][1], phi);
        dict.hex(
            [
                core_at(3, p0),
                core_at(0, p0),
                core_at(1, p0),
                core_at(2, p0),
                core_at(3, p1),
                core_at(0, p1),
                core_at(1, p1),
                core_at(2, p1),
            ],
            [n, n, n],
            [1.0, 1.0, 1.0],
        );
        for k in 0..4 {
            dict.hex(
                [
                    core_at(k, p0),
                    ring_at(k, p0),
                    ring_at(k + 1, p0),
                    core_at(k + 1, p0),
                    core_at(k, p1),
                    ring_at(k, p1),
                    ring_at(k + 1, p1),
                    core_at(k + 1, p1),
                ],
                [n, n, n],
                [1.0, 1.0, 1.0],
            );
        }
        for (k, mid) in mids.iter().enumerate() {
            for phi in [p0, p1] {
                dict.arc(
                    ring_at(k, phi),
                    ring_at(k + 1, phi),
                    at(mid[0], mid[1], phi),
                );
            }
            dict.arc(core_at(k, p0), core_at(k, p1), core_at(k, pm));
            dict.arc(ring_at(k, p0), ring_at(k, p1), ring_at(k, pm));
        }
    }
    (dict, at)
}

/// The T-junction of square ducts `width` across: a main duct along x through a junction
/// cube at the origin, with arms `arm` long to both sides and a branch of the same length
/// up along +y. Fluid enters on the left and leaves to the right and up.
pub fn t_junction(width: f64, arm: f64, n: u32) -> String {
    let h = 0.5 * width;
    let n_arm = ((f64::from(n) * arm / width).round() as u32).max(1);
    let mut dict = DictBuilder::new(arm + width);
    let low = DVec3::new(-h, -h, -h);
    let high = DVec3::new(h, h, h);
    dict.hex_box(low, high, [n, n, n], [1.0, 1.0, 1.0]);
    dict.hex_box(
        low - DVec3::X * arm,
        DVec3::new(-h, h, h),
        [n_arm, n, n],
        [1.0, 1.0, 1.0],
    );
    dict.hex_box(
        DVec3::new(h, -h, -h),
        high + DVec3::X * arm,
        [n_arm, n, n],
        [1.0, 1.0, 1.0],
    );
    dict.hex_box(
        DVec3::new(-h, h, -h),
        high + DVec3::Y * arm,
        [n, n_arm, n],
        [1.0, 1.0, 1.0],
    );
    let far = h + arm - width * 1e-6;
    dict.finish(|face: OuterFace| {
        if face.centre.x < -far {
            ("inlet", "patch")
        } else if face.centre.x > far {
            ("outletRight", "patch")
        } else if face.centre.y > far {
            ("outletUp", "patch")
        } else {
            ("walls", "wall")
        }
    })
}

/// The four corner directions of an O-grid section, counter-clockwise from the lower right:
/// at −45°, 45°, 135° and 225°.
fn corner_direction(k: usize) -> glam::DVec2 {
    let angle = (-45.0 + 90.0 * (k % 4) as f64).to_radians();
    glam::DVec2::new(angle.cos(), angle.sin())
}

/// The annulus: the ring between `inner` and `outer` radius run `length` along z, four
/// blocks with arc edges on both circles.
pub fn annulus(outer: f64, inner: f64, length: f64, n: u32) -> String {
    let inner = inner.clamp(0.05 * outer, 0.95 * outer);
    let at = |dir: glam::DVec2, r: f64, z: f64| DVec3::new(dir.x * r, dir.y * r, z);
    let n_along = ((f64::from(n) * length / (outer - inner)).round() as u32).clamp(1, 20 * n);
    let mut dict = DictBuilder::new(length + outer);
    for k in 0..4 {
        let (d0, d1) = (corner_direction(k), corner_direction(k + 1));
        let mid = (d0 + d1).normalize();
        dict.hex(
            [
                at(d0, inner, 0.0),
                at(d0, outer, 0.0),
                at(d1, outer, 0.0),
                at(d1, inner, 0.0),
                at(d0, inner, length),
                at(d0, outer, length),
                at(d1, outer, length),
                at(d1, inner, length),
            ],
            [n, n, n_along],
            [1.0, 1.0, 1.0],
        );
        for z in [0.0, length] {
            for r in [inner, outer] {
                dict.arc(at(d0, r, z), at(d1, r, z), at(mid, r, z));
            }
        }
    }
    let middle = 0.5 * (inner + outer);
    dict.finish(|face| {
        let r = face.centre.truncate().length();
        if face.faces(DVec3::NEG_Z) {
            ("inlet", "patch")
        } else if face.faces(DVec3::Z) {
            ("outlet", "patch")
        } else if r < middle {
            ("innerWall", "wall")
        } else {
            ("outerWall", "wall")
        }
    })
}

/// The reducer: the standard O-grid whose radius changes from `inlet` at z = 0 to `outlet`
/// at z = `length`, a cone with straight sides.
pub fn reducer(inlet: f64, outlet: f64, length: f64, n: u32) -> String {
    let at = |dir: glam::DVec2, r: f64, z: f64| DVec3::new(dir.x * r, dir.y * r, z);
    let n_along = ((f64::from(n) * length / inlet.max(outlet)).round() as u32).clamp(1, 20 * n);
    let mut dict = DictBuilder::new(length + inlet.max(outlet));
    let ends = [(0.0, inlet), (length, outlet)];
    let core = |k: usize, end: usize| {
        let (z, r) = ends[end];
        at(corner_direction(k), 0.4 * r * std::f64::consts::SQRT_2, z)
    };
    let ring = |k: usize, end: usize| {
        let (z, r) = ends[end];
        at(corner_direction(k), r, z)
    };
    dict.hex(
        [
            core(3, 0),
            core(0, 0),
            core(1, 0),
            core(2, 0),
            core(3, 1),
            core(0, 1),
            core(1, 1),
            core(2, 1),
        ],
        [n, n, n_along],
        [1.0, 1.0, 1.0],
    );
    for k in 0..4 {
        dict.hex(
            [
                core(k, 0),
                ring(k, 0),
                ring(k + 1, 0),
                core(k + 1, 0),
                core(k, 1),
                ring(k, 1),
                ring(k + 1, 1),
                core(k + 1, 1),
            ],
            [n, n, n_along],
            [1.0, 1.0, 1.0],
        );
        let mid = (corner_direction(k) + corner_direction(k + 1)).normalize();
        for (end, (z, r)) in ends.iter().enumerate() {
            dict.arc(ring(k, end), ring(k + 1, end), at(mid, *r, *z));
        }
    }
    dict.finish(|face| {
        if face.faces(DVec3::NEG_Z) && face.centre.z < 0.5 * length {
            ("inlet", "patch")
        } else if face.faces(DVec3::Z) && face.centre.z > 0.5 * length {
            ("outlet", "patch")
        } else {
            ("wall", "wall")
        }
    })
}

/// The duct with rounded corners: a cross-section `height` (y) by `width` (z) with corners
/// of radius `corner`, run `length` along x. A core block and four around it; each outer
/// edge is a polyLine that runs over half a corner, along a side and over half the next
/// corner.
pub fn rounded_duct(length: f64, height: f64, width: f64, corner: f64, n: u32) -> String {
    let (hy, hz) = (0.5 * height, 0.5 * width);
    let corner = corner.clamp(0.02 * hy.min(hz), 0.98 * hy.min(hz));
    // A point of the section (y, z) at x.
    let at = |y: f64, z: f64, x: f64| DVec3::new(x, y, z);
    let corner_centre = |k: usize| {
        let d = corner_direction(k);
        glam::DVec2::new((hy - corner) * d.x.signum(), (hz - corner) * d.y.signum())
    };
    let on_corner =
        |k: usize, phi: f64| corner_centre(k) + glam::DVec2::new(phi.cos(), phi.sin()) * corner;
    let theta = |k: usize| (-45.0 + 90.0 * k as f64).to_radians();
    let outer = |k: usize| on_corner(k % 4, theta(k));
    let core = |k: usize| {
        let d = corner_direction(k);
        glam::DVec2::new(0.5 * hy * d.x.signum(), 0.5 * hz * d.y.signum())
    };
    let n_along = ((f64::from(n) * length / height.max(width)).round() as u32).clamp(1, 20 * n);
    let mut dict = DictBuilder::new(length + height + width);
    let x = [0.0, length];
    let lift = |p: glam::DVec2, x: f64| at(p.x, p.y, x);
    dict.hex(
        [
            lift(core(3), x[0]),
            lift(core(0), x[0]),
            lift(core(1), x[0]),
            lift(core(2), x[0]),
            lift(core(3), x[1]),
            lift(core(0), x[1]),
            lift(core(1), x[1]),
            lift(core(2), x[1]),
        ],
        [n, n, n_along],
        [1.0, 1.0, 1.0],
    );
    let quarter = std::f64::consts::FRAC_PI_4;
    let steps = 6;
    for k in 0..4 {
        dict.hex(
            [
                lift(core(k), x[0]),
                lift(outer(k), x[0]),
                lift(outer(k + 1), x[0]),
                lift(core(k + 1), x[0]),
                lift(core(k), x[1]),
                lift(outer(k), x[1]),
                lift(outer(k + 1), x[1]),
                lift(core(k + 1), x[1]),
            ],
            [n, n, n_along],
            [1.0, 1.0, 1.0],
        );
        // Over the rest of corner k, then the first half of corner k + 1.
        let mut inner: Vec<glam::DVec2> = (1..=steps)
            .map(|i| on_corner(k % 4, theta(k) + quarter * f64::from(i) / f64::from(steps)))
            .collect();
        inner.extend((0..steps).map(|i| {
            on_corner(
                (k + 1) % 4,
                theta(k) + quarter * (1.0 + f64::from(i) / f64::from(steps)),
            )
        }));
        for xk in x {
            let points: Vec<DVec3> = inner.iter().map(|p| lift(*p, xk)).collect();
            dict.poly_line(lift(outer(k), xk), lift(outer(k + 1), xk), &points);
        }
    }
    dict.finish(|face| {
        if face.faces(DVec3::NEG_X) {
            ("inlet", "patch")
        } else if face.faces(DVec3::X) {
            ("outlet", "patch")
        } else {
            ("walls", "wall")
        }
    })
}

/// The sphere of `radius`: a core cube of half side 0.35 R and six blocks from its faces to
/// the sphere, each outer edge an arc on a great circle; half as many cells outward as
/// across, so the cells meet the cube's at its corners.
pub fn sphere(radius: f64, n: u32) -> String {
    let a = 0.35 * radius;
    let n_out = (n / 2).max(1);
    let cube = DictBuilder::box_corners(DVec3::splat(-a), DVec3::splat(a));
    let on_sphere = |p: DVec3| p.normalize() * radius;
    let mut dict = DictBuilder::new(2.0 * radius);
    dict.hex(cube, [n, n, n], [1.0, 1.0, 1.0]);
    for face in mesh_model::HEX_FACE_CORNERS {
        let f = face.map(|c| cube[c]);
        dict.hex(
            [
                f[0],
                f[1],
                f[2],
                f[3],
                on_sphere(f[0]),
                on_sphere(f[1]),
                on_sphere(f[2]),
                on_sphere(f[3]),
            ],
            [n, n, n_out],
            [1.0, 1.0, 1.0],
        );
        for i in 0..4 {
            let (p, q) = (on_sphere(f[i]), on_sphere(f[(i + 1) % 4]));
            dict.arc(p, q, on_sphere(p + q));
        }
    }
    dict.finish(|_| ("wall", "wall"))
}
