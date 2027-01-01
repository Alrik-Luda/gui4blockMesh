//! The basic shapes: boxes, channels, O-grids and the wedge.

use super::{TemplateSize, point};
use std::fmt::Write as _;

/// The box: one block from the origin.
pub(super) fn box_dictionary(size: &TemplateSize, n: u32) -> String {
    let (l, h, d) = (size.length, size.height, size.depth);
    format!(
        "vertices ((0 0 0) ({l} 0 0) ({l} {h} 0) (0 {h} 0) (0 0 {d}) ({l} 0 {d}) ({l} {h} {d}) \
         (0 {h} {d}));
blocks (hex (0 1 2 3 4 5 6 7) ({n} {n} {n}) simpleGrading (1 1 1));
boundary (
    inlet {{ type patch; faces ((0 4 7 3)); }}
    outlet {{ type patch; faces ((1 2 6 5)); }}
    walls {{ type wall; faces ((0 1 5 4) (3 7 6 2) (0 3 2 1) (4 5 6 7)); }}
);"
    )
}

/// The channel: three blocks along x.
pub(super) fn channel_dictionary(size: &TemplateSize, n: u32) -> String {
    let (h, d) = (size.height, size.depth);
    let step = size.length / 3.0;
    let mut text = String::from("vertices (");
    for k in 0..4 {
        let x = step * f64::from(k);
        for (y, z) in [(0.0, 0.0), (h, 0.0), (0.0, d), (h, d)] {
            text.push_str(&point([x, y, z]));
            text.push(' ');
        }
    }
    text.push_str(");\nblocks (");
    // Points of slice k: 4k (y0 z0), 4k+1 (y1 z0), 4k+2 (y0 z1), 4k+3 (y1 z1).
    for k in 0..3 {
        let (a, b) = (4 * k, 4 * (k + 1));
        let _ = write!(
            text,
            "hex ({a} {b} {} {} {} {} {} {}) ({n} {n} {n}) simpleGrading (1 1 1) ",
            b + 1,
            a + 1,
            a + 2,
            b + 2,
            b + 3,
            a + 3
        );
    }
    text.push_str(");\nboundary (\n    inlet { type patch; faces ((0 2 3 1)); }\n");
    text.push_str(
        "    outlet { type patch; faces ((12 13 15 14)); }\n    walls { type wall; faces (",
    );
    for k in 0..3 {
        let (a, b) = (4 * k, 4 * (k + 1));
        let _ = write!(text, "({a} {b} {} {}) ", b + 2, a + 2);
        let _ = write!(text, "({} {} {} {}) ", a + 1, a + 3, b + 3, b + 1);
    }
    text.push_str("); }\n    sides { type patch; faces (");
    for k in 0..3 {
        let (a, b) = (4 * k, 4 * (k + 1));
        let _ = write!(text, "({a} {} {} {b}) ", a + 1, b + 1);
        let _ = write!(text, "({} {} {} {}) ", a + 2, b + 2, b + 3, a + 3);
    }
    text.push_str("); }\n);");
    text
}

/// The standard O-grid of `depth` along z with `n` cells per direction: a square core of
/// half side 0.4 R and four blocks reaching the circle with arc edges. The ends
/// are inlet and outlet, the circle is the wall.
pub(super) fn o_grid_dictionary(radius: f64, depth: f64, n: u32) -> String {
    let s = 0.4 * radius;
    let c = radius * std::f64::consts::FRAC_1_SQRT_2;
    // Ring points in turn: core corner k, circle point k (k = 0..4, counter-clockwise from
    // the lower right).
    let core = [[s, -s], [s, s], [-s, s], [-s, -s]];
    let circle = [[c, -c], [c, c], [-c, c], [-c, -c]];
    let mut text = String::from("vertices (");
    for z in [0.0, depth] {
        for [x, y] in core.iter().chain(&circle) {
            text.push_str(&point([*x, *y, z]));
            text.push(' ');
        }
    }
    // Index of core corner k at level j: 8j + k; circle point k: 8j + 4 + k.
    let core_at = |j: usize, k: usize| 8 * j + (k % 4);
    let ring_at = |j: usize, k: usize| 8 * j + 4 + (k % 4);
    text.push_str(");\nedges (");
    let mids = [[radius, 0.0], [0.0, radius], [-radius, 0.0], [0.0, -radius]];
    for j in 0..2 {
        let z = if j == 0 { 0.0 } else { depth };
        for (k, [x, y]) in mids.iter().enumerate() {
            let _ = write!(
                text,
                "arc {} {} {} ",
                ring_at(j, k),
                ring_at(j, k + 1),
                point([*x, *y, z])
            );
        }
    }
    text.push_str(");\nblocks (");
    let _ = write!(
        text,
        "hex ({} {} {} {} {} {} {} {}) ({n} {n} {n}) simpleGrading (1 1 1) ",
        core_at(0, 3),
        core_at(0, 0),
        core_at(0, 1),
        core_at(0, 2),
        core_at(1, 3),
        core_at(1, 0),
        core_at(1, 1),
        core_at(1, 2)
    );
    for k in 0..4 {
        let _ = write!(
            text,
            "hex ({} {} {} {} {} {} {} {}) ({n} {n} {n}) simpleGrading (1 1 1) ",
            core_at(0, k),
            ring_at(0, k),
            ring_at(0, k + 1),
            core_at(0, k + 1),
            core_at(1, k),
            ring_at(1, k),
            ring_at(1, k + 1),
            core_at(1, k + 1)
        );
    }
    text.push_str(");\nboundary (\n");
    let end_faces = |j: usize| {
        let mut faces = format!(
            "({} {} {} {}) ",
            core_at(j, 0),
            core_at(j, 1),
            core_at(j, 2),
            core_at(j, 3)
        );
        for k in 0..4 {
            let _ = write!(
                faces,
                "({} {} {} {}) ",
                core_at(j, k),
                ring_at(j, k),
                ring_at(j, k + 1),
                core_at(j, k + 1)
            );
        }
        faces
    };
    let mut wall = String::new();
    for k in 0..4 {
        let _ = write!(
            wall,
            "({} {} {} {}) ",
            ring_at(0, k),
            ring_at(0, k + 1),
            ring_at(1, k + 1),
            ring_at(1, k)
        );
    }
    let _ = write!(
        text,
        "    inlet {{ type patch; faces ({}); }}\n    outlet {{ type patch; faces ({}); }}\n    \
         wall {{ type wall; faces ({wall}); }}\n);",
        end_faces(0),
        end_faces(1)
    );
    text
}

/// The improved O-grid: four core blocks around the middle (a diamond of half diagonal
/// 0.5 R inside core corners at 0.4 R) and eight blocks to the circle.
pub(super) fn improved_o_grid_dictionary(size: &TemplateSize, n: u32) -> String {
    let (radius, depth) = (size.radius, size.depth);
    let (a, b) = (0.5 * radius, 0.4 * radius);
    // The core's outline, counter-clockwise from +x: diamond tips and core corners in turn.
    let outline = [
        [a, 0.0],
        [b, b],
        [0.0, a],
        [-b, b],
        [-a, 0.0],
        [-b, -b],
        [0.0, -a],
        [b, -b],
    ];
    let circle: Vec<[f64; 2]> = (0..8)
        .map(|k| {
            let angle = std::f64::consts::FRAC_PI_4 * f64::from(k);
            [radius * angle.cos(), radius * angle.sin()]
        })
        .collect();
    // Level j: middle 17j, outline k: 17j + 1 + k, circle k: 17j + 9 + k.
    let middle_at = |j: usize| 17 * j;
    let outline_at = |j: usize, k: usize| 17 * j + 1 + (k % 8);
    let circle_at = |j: usize, k: usize| 17 * j + 9 + (k % 8);
    let mut text = String::from("vertices (");
    for z in [0.0, depth] {
        text.push_str(&point([0.0, 0.0, z]));
        for p in &outline {
            text.push(' ');
            text.push_str(&point([p[0], p[1], z]));
        }
        for p in &circle {
            text.push(' ');
            text.push_str(&point([p[0], p[1], z]));
        }
        text.push(' ');
    }
    text.push_str(");\nedges (");
    for j in 0..2 {
        let z = if j == 0 { 0.0 } else { depth };
        for k in 0..8 {
            let angle = std::f64::consts::FRAC_PI_4 * (k as f64 + 0.5);
            let _ = write!(
                text,
                "arc {} {} {} ",
                circle_at(j, k),
                circle_at(j, k + 1),
                point([radius * angle.cos(), radius * angle.sin(), z])
            );
        }
    }
    text.push_str(");\nblocks (");
    for q in 0..4 {
        let k = 2 * q;
        let _ = write!(
            text,
            "hex ({} {} {} {} {} {} {} {}) ({n} {n} {n}) simpleGrading (1 1 1) ",
            middle_at(0),
            outline_at(0, k),
            outline_at(0, k + 1),
            outline_at(0, k + 2),
            middle_at(1),
            outline_at(1, k),
            outline_at(1, k + 1),
            outline_at(1, k + 2)
        );
    }
    for k in 0..8 {
        let _ = write!(
            text,
            "hex ({} {} {} {} {} {} {} {}) ({n} {n} {n}) simpleGrading (1 1 1) ",
            outline_at(0, k),
            circle_at(0, k),
            circle_at(0, k + 1),
            outline_at(0, k + 1),
            outline_at(1, k),
            circle_at(1, k),
            circle_at(1, k + 1),
            outline_at(1, k + 1)
        );
    }
    text.push_str(");\nboundary (\n");
    for (j, name) in ["inlet", "outlet"].into_iter().enumerate() {
        let _ = write!(text, "    {name} {{ type patch; faces (");
        for q in 0..4 {
            let k = 2 * q;
            let _ = write!(
                text,
                "({} {} {} {}) ",
                middle_at(j),
                outline_at(j, k),
                outline_at(j, k + 1),
                outline_at(j, k + 2)
            );
        }
        for k in 0..8 {
            let _ = write!(
                text,
                "({} {} {} {}) ",
                outline_at(j, k),
                circle_at(j, k),
                circle_at(j, k + 1),
                outline_at(j, k + 1)
            );
        }
        text.push_str("); }\n");
    }
    text.push_str("    wall { type wall; faces (");
    for k in 0..8 {
        let _ = write!(
            text,
            "({} {} {} {}) ",
            circle_at(0, k),
            circle_at(0, k + 1),
            circle_at(1, k + 1),
            circle_at(1, k)
        );
    }
    text.push_str("); }\n);");
    text
}

/// The axisymmetric wedge: a 5° slice about the x axis, one cell thick, collapsed on the
/// axis.
pub(super) fn wedge_dictionary(size: &TemplateSize, n: u32) -> String {
    let (l, r) = (size.length, size.radius);
    let half = 2.5_f64.to_radians();
    let (y, z) = (r * half.cos(), r * half.sin());
    format!(
        "vertices ((0 0 0) ({l} 0 0) ({l} {y} -{z}) (0 {y} -{z}) ({l} {y} {z}) (0 {y} {z}));
blocks (hex (0 1 2 3 0 1 4 5) ({n} {n} 1) simpleGrading (1 1 1));
boundary (
    front {{ type wedge; faces ((0 1 2 3)); }}
    back {{ type wedge; faces ((0 5 4 1)); }}
    inlet {{ type patch; faces ((0 3 5 0)); }}
    outlet {{ type patch; faces ((1 4 2 1)); }}
    wall {{ type wall; faces ((3 2 4 5)); }}
);"
    )
}
