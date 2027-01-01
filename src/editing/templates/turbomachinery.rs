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

/// One blade passage, ready to be meshed: positions are cylindrical and in the units of the
/// rotor's data until [`Passage::at`] scales and turns them.
struct Passage {
    /// The radii of the hub and the casing along the axis.
    walls: [Vec<(f64, f64)>; 2],
    /// For each section, hub to tip, the blade side facing the passage from below and, a
    /// pitch on, from above.
    sides: Vec<[Vec<Cylindrical>; 2]>,
    /// The share of the span of each section, at its leading edge; hub 0 and tip 1.
    span: Vec<f64>,
    /// The inlet and the outlet along the axis.
    ends: [f64; 2],
    /// The angle of one passage.
    pitch: f64,
    scale: f64,
}

impl Passage {
    /// The passage of the rotor in `data`, scaled to a leading-edge tip radius of
    /// `tip_radius`; it begins one hub chord before the blade and ends one and a half behind.
    fn of(data: RotorData, tip_radius: f64) -> Self {
        let last = data.sections.len() - 1;
        let scale = tip_radius / data.sections[last][0][0].y;
        // The side of each section with the larger angle faces the next blade, a pitch on: it
        // is the passage's lower side; the other side, turned by a pitch, its upper side.
        let mean = |side: &[Cylindrical]| side.iter().map(|p| p.z).sum::<f64>() / side.len() as f64;
        let sides = (data.sections.into_iter())
            .map(|[a, b]| if mean(&a) >= mean(&b) { [a, b] } else { [b, a] })
            .collect();
        let mut passage = Self {
            walls: [data.hub, data.casing],
            sides,
            span: Vec::new(),
            ends: [0.0; 2],
            pitch: std::f64::consts::TAU / f64::from(data.blades.max(1)),
            scale,
        };
        passage.span = (0..=last)
            .map(|s| {
                let p = passage.leading(s);
                let [hub, casing] = passage.radii(p.x);
                match s {
                    0 => 0.0,
                    s if s == last => 1.0,
                    _ => ((p.y - hub) / (casing - hub)).clamp(0.0, 1.0),
                }
            })
            .collect();
        let [first, end] = passage.blade_ends();
        let chord = passage.hub_chord();
        passage.ends = [first - chord, end + 1.5 * chord];
        passage
    }

    fn leading(&self, s: usize) -> Cylindrical {
        self.sides[s][0][0]
    }

    fn trailing(&self, s: usize) -> Cylindrical {
        *self.sides[s][0].last().expect("a blade side")
    }

    fn hub_chord(&self) -> f64 {
        self.trailing(0).x - self.leading(0).x
    }

    /// Where along the axis the blade begins and ends, over all sections.
    fn blade_ends(&self) -> [f64; 2] {
        let sections = 0..self.sides.len();
        let first = sections.clone().map(|s| self.leading(s).x);
        let end = sections.map(|s| self.trailing(s).x);
        [
            first.fold(f64::INFINITY, f64::min),
            end.fold(f64::NEG_INFINITY, f64::max),
        ]
    }

    /// The radii of the hub and the casing at `x`.
    fn radii(&self, x: f64) -> [f64; 2] {
        [0, 1].map(|wall| radius_at(&self.walls[wall], x))
    }

    /// The point at `x` on the meridional line of section `s` from `x0` to the blade point
    /// `end`, at the angle of `end`: at the section's share of the span, bent to meet the
    /// blade point.
    fn meridional(&self, s: usize, x0: f64, end: Cylindrical, x: f64) -> Cylindrical {
        let on_span = |x: f64| {
            let [hub, casing] = self.radii(x);
            hub + self.span[s] * (casing - hub)
        };
        let miss = end.y - on_span(end.x);
        let t = (x - x0) / (end.x - x0);
        DVec3::new(x, on_span(x) + miss * t, end.z)
    }

    fn inlet(&self, s: usize) -> Cylindrical {
        self.meridional(s, self.ends[0], self.leading(s), self.ends[0])
    }

    fn outlet(&self, s: usize) -> Cylindrical {
        self.meridional(s, self.ends[1], self.trailing(s), self.ends[1])
    }

    /// A point's place in the mesh, on the lower side of the passage or, turned by the pitch,
    /// on the upper one.
    fn at(&self, p: Cylindrical, upper: bool) -> DVec3 {
        position(p, if upper { self.pitch } else { 0.0 }, self.scale)
    }

    /// The blocks of the layer between sections `s` and `s` + 1, before, along and behind the
    /// blade, with the patches of their outer faces. `cells` and `gradings` are those of the
    /// three blocks along the axis.
    fn add_layer(
        &self,
        dict: &mut DictBuilder,
        s: usize,
        cells: [u32; 3],
        gradings: [f64; 3],
        [n_pitch, n_layer]: [u32; 2],
    ) {
        let stations = |s: usize| {
            [
                self.inlet(s),
                self.leading(s),
                self.trailing(s),
                self.outlet(s),
            ]
        };
        let (below, above) = (stations(s), stations(s + 1));
        let sides: [[PatchOf; 2]; 3] = [
            [
                ("inletPeriodic1", "cyclic; neighbourPatch inletPeriodic2"),
                ("inletPeriodic2", "cyclic; neighbourPatch inletPeriodic1"),
            ],
            [("blade", "wall"), ("blade", "wall")],
            [
                ("outletPeriodic1", "cyclic; neighbourPatch outletPeriodic2"),
                ("outletPeriodic2", "cyclic; neighbourPatch outletPeriodic1"),
            ],
        ];
        for (i, patches) in sides.into_iter().enumerate() {
            let [a0, b0, a1, b1] = [below[i], below[i + 1], above[i], above[i + 1]];
            dict.hex_either_hand(
                [
                    self.at(a0, false),
                    self.at(b0, false),
                    self.at(b0, true),
                    self.at(a0, true),
                    self.at(a1, false),
                    self.at(b1, false),
                    self.at(b1, true),
                    self.at(a1, true),
                ],
                [cells[i], n_pitch, n_layer],
                [gradings[i], 1.0, 1.0],
            );
            for (upper, patch) in [false, true].into_iter().zip(patches) {
                dict.patch([a0, b0, b1, a1].map(|p| self.at(p, upper)), patch);
            }
        }
        for (i, name) in [(0, "inlet"), (3, "outlet")] {
            let corners = [
                self.at(below[i], false),
                self.at(below[i], true),
                self.at(above[i], true),
                self.at(above[i], false),
            ];
            dict.patch(corners, (name, "patch"));
        }
    }

    /// The edges of section `s`: along the hub-to-casing stream surface before and behind the
    /// blade, along the blade's sides, and round the pitch at constant radius.
    fn add_edges(&self, dict: &mut DictBuilder, s: usize) {
        const SAMPLES: u32 = 12;
        let (leading, trailing) = (self.leading(s), self.trailing(s));
        for upper in [false, true] {
            for (x0, end) in [(self.ends[0], leading), (self.ends[1], trailing)] {
                let along = |i: u32| {
                    let x = x0 + (end.x - x0) * f64::from(i) / f64::from(SAMPLES);
                    self.at(self.meridional(s, x0, end, x), upper)
                };
                let inner: Vec<DVec3> = (1..SAMPLES).map(along).collect();
                dict.spline(along(0), self.at(end, upper), &inner);
            }
            let side = &self.sides[s][usize::from(upper)];
            let inner: Vec<DVec3> = (side[1..side.len() - 1].iter())
                .map(|p| self.at(*p, upper))
                .collect();
            dict.spline(self.at(leading, upper), self.at(trailing, upper), &inner);
        }
        for p in [self.inlet(s), leading, trailing, self.outlet(s)] {
            let mid = position(p, 0.5 * self.pitch, self.scale);
            dict.arc(self.at(p, false), self.at(p, true), mid);
        }
    }
}

/// One blade passage of the rotor in `text`, scaled to a leading-edge tip radius of
/// `tip_radius`, with `n` cells across the pitch.
pub fn rotor_passage(text: &str, tip_radius: f64, n: u32) -> String {
    let passage = Passage::of(read(text), tip_radius);
    let [x_in, x_out] = passage.ends;
    let [x_first, x_end] = passage.blade_ends();
    let mut dict = DictBuilder::new(passage.scale * (x_out - x_in));
    // Cells: across the pitch n, along the blade 3 n, and before and after it graded to
    // meet the blade's cells.
    let n_pitch = n.max(1);
    let cells = [n_pitch, 3 * n_pitch, 2 * n_pitch];
    let chord_cell = passage.hub_chord() / f64::from(cells[1]);
    let gradings = [
        1.0 / grading_to_match(x_first - x_in, cells[0], chord_cell),
        1.0,
        grading_to_match(x_out - x_end, cells[2], chord_cell),
    ];
    // Cells per layer in proportion to its share of the span, about 2 n in all, so
    // neighbouring layers of about the same height get the same count.
    let n_layers = passage.span.len() - 1;
    let per_layer = (2.0 * f64::from(n_pitch) / n_layers as f64)
        .round()
        .max(1.0);
    for (s, span) in passage.span.windows(2).enumerate() {
        let share = (span[1] - span[0]) * n_layers as f64;
        let n_layer = ((per_layer * share).round() as u32).max(1);
        passage.add_layer(&mut dict, s, cells, gradings, [n_pitch, n_layer]);
    }
    for s in 0..=n_layers {
        passage.add_edges(&mut dict, s);
    }
    dict.finish(move |face| {
        let r = face.centre.y.hypot(face.centre.z);
        let hub = passage.radii(face.centre.x / passage.scale)[0] * passage.scale;
        if r < hub + 0.5 * (tip_radius - hub) {
            ("hub", "wall")
        } else {
            ("casing", "wall")
        }
    })
}
