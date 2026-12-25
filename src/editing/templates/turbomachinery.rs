//! Benchmark rotors of NASA's transonic compressor tests, meshed as one blade passage: a
//! single-passage H-grid between the blade's two sides, with an inlet block before the
//! leading edge and an outlet block behind the trailing edge, in one layer of blocks per
//! pair of neighbouring blade sections from hub to tip. The passage's sides before and
//! behind the blade are pairs of cyclic patches, one blade pitch apart.
//!
//! The blades, hub and casing come from `data/rotor37.txt` and `data/rotor67.txt`, written
//! by `data/convert_rotors.py` from the published geometry (NASA TP-1337 and TP-2879). The
//! tip gap is left out: the casing follows the blade tip.

use glam::DVec3;

use super::builder::{DictBuilder, PatchOf, grading_to_match};

/// The data of NASA Rotor 37 (Reid & Moore, NASA TP-1337, 1978).
pub const ROTOR37: &str = include_str!("data/rotor37.txt");

/// The data of NASA Rotor 67 (Strazisar et al., NASA TP-2879, 1989).
pub const ROTOR67: &str = include_str!("data/rotor67.txt");

/// A position in cylindrical coordinates about the x axis: (x, r, θ).
type Cylindrical = DVec3;

/// A rotor's blades, hub and casing, metres.
struct RotorData {
    /// The number of blades.
    blades: u32,
    /// The hub as (x, r), along x.
    hub: Vec<(f64, f64)>,
    /// The casing as (x, r), along x.
    casing: Vec<(f64, f64)>,
    /// The blade sections from hub to tip, each as its two sides from the leading to the
    /// trailing edge.
    sections: Vec<[Vec<Cylindrical>; 2]>,
}

/// Reads a rotor data file as `convert_rotors.py` writes it.
fn read(text: &str) -> RotorData {
    let mut lines = text
        .lines()
        .filter(|line| !line.starts_with('#') && !line.trim().is_empty());
    let numbers = |line: &str| -> Vec<f64> {
        line.split_whitespace()
            .filter_map(|word| word.parse().ok())
            .collect()
    };
    let header = |name: &str, lines: &mut dyn Iterator<Item = &str>| -> Vec<f64> {
        let line = lines.next().unwrap_or_default();
        assert!(line.starts_with(name), "rotor data: `{name}` expected");
        numbers(line)
    };
    let blades = header("blades", &mut lines)[0] as u32;
    let curve = |name: &str, lines: &mut dyn Iterator<Item = &str>| {
        let n = header(name, lines)[0] as usize;
        (0..n)
            .map(|_| {
                let v = numbers(lines.next().unwrap_or_default());
                (v[0], v[1])
            })
            .collect::<Vec<_>>()
    };
    let hub = curve("hub", &mut lines);
    let casing = curve("casing", &mut lines);
    let counts = header("sections", &mut lines);
    let (n_sections, n_points) = (counts[0] as usize, counts[1] as usize);
    let side = |lines: &mut dyn Iterator<Item = &str>| {
        (0..n_points)
            .map(|_| {
                let v = numbers(lines.next().unwrap_or_default());
                DVec3::new(v[0], v[1], v[2])
            })
            .collect::<Vec<_>>()
    };
    let sections = (0..n_sections)
        .map(|_| [side(&mut lines), side(&mut lines)])
        .collect();
    RotorData {
        blades,
        hub,
        casing,
        sections,
    }
}

/// The radius of `curve` at `x`, linear between its points and constant beyond its ends.
fn radius_at(curve: &[(f64, f64)], x: f64) -> f64 {
    let i = curve.partition_point(|(cx, _)| *cx < x);
    if i == 0 {
        return curve[0].1;
    }
    if i >= curve.len() {
        return curve[curve.len() - 1].1;
    }
    let ((x0, r0), (x1, r1)) = (curve[i - 1], curve[i]);
    r0 + (r1 - r0) * (x - x0) / (x1 - x0).max(1e-30)
}

/// The position of a cylindrical point, scaled by `k`, turned by `turn` about the x axis.
fn position(p: Cylindrical, turn: f64, k: f64) -> DVec3 {
    let (x, r, theta) = (p.x, p.y, p.z + turn);
    DVec3::new(x, r * theta.cos(), r * theta.sin()) * k
}

/// One blade passage of the rotor in `text`, scaled to a leading-edge tip radius of
/// `tip_radius`, with `n` cells across the pitch.
pub fn rotor_passage(text: &str, tip_radius: f64, n: u32) -> String {
    let data = read(text);
    let last = data.sections.len() - 1;
    let k = tip_radius / data.sections[last][0][0].y;
    let pitch = std::f64::consts::TAU / f64::from(data.blades.max(1));
    // The side of each section with the larger angle faces the next blade, a pitch on: it is
    // the passage's lower side; the other side, turned by a pitch, its upper side.
    let sides: Vec<(Vec<Cylindrical>, Vec<Cylindrical>)> = data
        .sections
        .iter()
        .map(|[a, b]| {
            let mean =
                |side: &[Cylindrical]| side.iter().map(|p| p.z).sum::<f64>() / side.len() as f64;
            if mean(a) >= mean(b) {
                (a.clone(), b.clone())
            } else {
                (b.clone(), a.clone())
            }
        })
        .collect();
    let leading = |s: usize| sides[s].0[0];
    let trailing = |s: usize| *sides[s].0.last().expect("a blade side");
    let hub_chord = trailing(0).x - leading(0).x;
    let x_first = (0..=last)
        .map(|s| leading(s).x)
        .fold(f64::INFINITY, f64::min);
    let x_end = (0..=last)
        .map(|s| trailing(s).x)
        .fold(f64::NEG_INFINITY, f64::max);
    let x_in = x_first - hub_chord;
    let x_out = x_end + 1.5 * hub_chord;
    let between = |x: f64| (radius_at(&data.hub, x), radius_at(&data.casing, x));
    // The share of the span of each section, at its leading edge; hub 0 and tip 1.
    let span: Vec<f64> = (0..=last)
        .map(|s| {
            if s == 0 {
                return 0.0;
            }
            if s == last {
                return 1.0;
            }
            let p = leading(s);
            let (hub, casing) = between(p.x);
            ((p.y - hub) / (casing - hub)).clamp(0.0, 1.0)
        })
        .collect();
    // A meridional line of section s from x0 to the blade point `end`, at the angle of
    // `end`: at the section's share of the span, bent to meet the blade point.
    let meridional = |s: usize, x0: f64, end: Cylindrical| {
        let share = span[s];
        let on_span = move |x: f64| {
            let (hub, casing) = between(x);
            hub + share * (casing - hub)
        };
        let miss = end.y - on_span(end.x);
        move |x: f64| {
            let t = (x - x0) / (end.x - x0);
            DVec3::new(x, on_span(x) + miss * t, end.z)
        }
    };
    let inlet = |s: usize| meridional(s, x_in, leading(s))(x_in);
    let outlet = |s: usize| meridional(s, x_out, trailing(s))(x_out);
    let at = |p: Cylindrical, upper: bool| position(p, if upper { pitch } else { 0.0 }, k);
    let mut dict = DictBuilder::new(k * (x_out - x_in));
    // Cells: across the pitch n, along the blade 3 n, and before and after it graded to
    // meet the blade's cells.
    let n_pitch = n.max(1);
    let n_chord = 3 * n_pitch;
    let chord_cell = hub_chord / f64::from(n_chord);
    let (n_in, n_out) = (n_pitch, 2 * n_pitch);
    let g_in = grading_to_match(x_first - x_in, n_in, chord_cell);
    let g_out = grading_to_match(x_out - x_end, n_out, chord_cell);
    // Cells per layer in proportion to its share of the span, about 2 n in all, so
    // neighbouring layers of about the same height get the same count.
    let per_layer = (2.0 * f64::from(n_pitch) / last as f64).round().max(1.0);
    let mean_share = 1.0 / last as f64;
    for s in 0..last {
        let share = (span[s + 1] - span[s]) / mean_share;
        let n_layer = ((per_layer * share).round() as u32).max(1);
        let quads = [
            (
                [inlet(s), leading(s)],
                [inlet(s + 1), leading(s + 1)],
                n_in,
                1.0 / g_in,
            ),
            (
                [leading(s), trailing(s)],
                [leading(s + 1), trailing(s + 1)],
                n_chord,
                1.0,
            ),
            (
                [trailing(s), outlet(s)],
                [trailing(s + 1), outlet(s + 1)],
                n_out,
                g_out,
            ),
        ];
        for ([a0, b0], [a1, b1], n_x, grading) in quads {
            dict.hex_either_hand(
                [
                    at(a0, false),
                    at(b0, false),
                    at(b0, true),
                    at(a0, true),
                    at(a1, false),
                    at(b1, false),
                    at(b1, true),
                    at(a1, true),
                ],
                [n_x, n_pitch, n_layer],
                [grading, 1.0, 1.0],
            );
        }
        // Patches of the layer's sides.
        let side_face =
            |a: Cylindrical, b: Cylindrical, c: Cylindrical, d: Cylindrical, upper: bool| {
                [at(a, upper), at(b, upper), at(c, upper), at(d, upper)]
            };
        let pairs: [(
            Cylindrical,
            Cylindrical,
            Cylindrical,
            Cylindrical,
            PatchOf,
            PatchOf,
        ); 3] = [
            (
                inlet(s),
                leading(s),
                leading(s + 1),
                inlet(s + 1),
                ("inletPeriodic1", "cyclic; neighbourPatch inletPeriodic2"),
                ("inletPeriodic2", "cyclic; neighbourPatch inletPeriodic1"),
            ),
            (
                leading(s),
                trailing(s),
                trailing(s + 1),
                leading(s + 1),
                ("blade", "wall"),
                ("blade", "wall"),
            ),
            (
                trailing(s),
                outlet(s),
                outlet(s + 1),
                trailing(s + 1),
                ("outletPeriodic1", "cyclic; neighbourPatch outletPeriodic2"),
                ("outletPeriodic2", "cyclic; neighbourPatch outletPeriodic1"),
            ),
        ];
        for (a, b, c, d, lower, upper) in pairs {
            dict.patch(side_face(a, b, c, d, false), lower);
            dict.patch(side_face(a, b, c, d, true), upper);
        }
        dict.patch(
            [
                at(inlet(s), false),
                at(inlet(s), true),
                at(inlet(s + 1), true),
                at(inlet(s + 1), false),
            ],
            ("inlet", "patch"),
        );
        dict.patch(
            [
                at(outlet(s), false),
                at(outlet(s), true),
                at(outlet(s + 1), true),
                at(outlet(s + 1), false),
            ],
            ("outlet", "patch"),
        );
    }
    // The edges of every section: along the hub-to-casing stream surface before and behind
    // the blade, along the blade's sides, and round the pitch at constant radius.
    let samples = 12;
    for (s, (lower_side, upper_side)) in sides.iter().enumerate() {
        for upper in [false, true] {
            for (x0, end) in [(x_in, leading(s)), (x_out, trailing(s))] {
                let line = meridional(s, x0, end);
                let inner: Vec<DVec3> = (1..samples)
                    .map(|i| {
                        at(
                            line(x0 + (end.x - x0) * f64::from(i) / f64::from(samples)),
                            upper,
                        )
                    })
                    .collect();
                dict.spline(at(line(x0), upper), at(end, upper), &inner);
            }
            let side = if upper { upper_side } else { lower_side };
            let inner: Vec<DVec3> = side[1..side.len() - 1]
                .iter()
                .map(|p| at(*p, upper))
                .collect();
            dict.spline(at(leading(s), upper), at(trailing(s), upper), &inner);
        }
        for p in [inlet(s), leading(s), trailing(s), outlet(s)] {
            let mid = position(p, 0.5 * pitch, k);
            dict.arc(at(p, false), at(p, true), mid);
        }
    }
    let hub_r = |x: f64| radius_at(&data.hub, x / k) * k;
    dict.finish(move |face| {
        let r = face.centre.y.hypot(face.centre.z);
        if r < hub_r(face.centre.x) + 0.5 * (tip_radius - hub_r(face.centre.x)) {
            ("hub", "wall")
        } else {
            ("casing", "wall")
        }
    })
}
