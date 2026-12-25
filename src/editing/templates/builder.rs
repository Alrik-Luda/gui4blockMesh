//! A small writer of template dictionaries by positions instead of point numbers: blocks
//! are given by their eight corners, edges by their end positions, and the patches are found
//! afterwards from where each outer face lies ([`DictBuilder::finish`]). Points at the same
//! position are one point, so blocks that touch share their corners and faces.

use std::fmt::Write as _;

use glam::DVec3;
use mesh_model::HEX_FACE_CORNERS;

/// Half the opening angle of an axisymmetric wedge (degrees), as OpenFOAM advises (5° in all).
pub const WEDGE_HALF_ANGLE_DEG: f64 = 2.5;

/// A patch an outer face goes to: its name and its type word.
pub type PatchOf = (&'static str, &'static str);

/// An outer face as [`DictBuilder::finish`] shows it to the patch rule.
#[derive(Clone, Copy, Debug)]
pub struct OuterFace {
    /// The mean of its corners.
    pub centre: DVec3,
    /// Its unit normal, pointing out of the mesh.
    pub normal: DVec3,
}

impl OuterFace {
    /// True if the normal points along `direction` (a unit vector), within a few degrees.
    pub fn faces(&self, direction: DVec3) -> bool {
        self.normal.dot(direction) > 0.99
    }
}

/// A template dictionary being written.
#[derive(Debug, Default)]
pub struct DictBuilder {
    /// The points, in order.
    points: Vec<DVec3>,
    /// Two positions closer than this are one point.
    tolerance: f64,
    /// The `edges` entries, written.
    edges: Vec<String>,
    /// The end points of the edges written, smaller first, so an edge two blocks share is
    /// written once.
    edge_ends: std::collections::HashSet<(usize, usize)>,
    /// The blocks: corner numbers, cells, grading as written.
    blocks: Vec<([usize; 8], [u32; 3], String)>,
    /// Outer faces given their patch by hand ([`Self::patch`]), by sorted point numbers;
    /// they go there before the rule of [`Self::finish`] is asked.
    named_faces: std::collections::HashMap<Vec<usize>, PatchOf>,
}

impl DictBuilder {
    /// An empty dictionary for a template about `size` across (metres), which sets how close
    /// two positions must be to count as one point.
    pub fn new(size: f64) -> Self {
        Self {
            tolerance: size.abs().max(1e-12) * 1e-9,
            ..Self::default()
        }
    }

    /// The number of the point at `p`, added if new.
    pub fn point(&mut self, p: DVec3) -> usize {
        if let Some(i) = self
            .points
            .iter()
            .position(|q| q.distance(p) <= self.tolerance)
        {
            return i;
        }
        self.points.push(p);
        self.points.len() - 1
    }

    /// A block with `corners` in blockMesh's order (right-handed), `cells` per direction and
    /// a `simpleGrading` of `grading`.
    pub fn hex(&mut self, corners: [DVec3; 8], cells: [u32; 3], grading: [f64; 3]) {
        let numbers = corners.map(|p| self.point(p));
        let cells = cells.map(|n| n.max(1));
        let grading = format!(
            "simpleGrading ({} {} {})",
            grading[0], grading[1], grading[2]
        );
        self.blocks.push((numbers, cells, grading));
    }

    /// A block with `corners` and `cells` like [`Self::hex`] and its grading written out as
    /// it goes into the dictionary, such as a multi-grading
    /// `simpleGrading (1 ((0.5 0.5 10) (0.5 0.5 0.1)) 1)`.
    pub fn hex_grading_text(&mut self, corners: [DVec3; 8], cells: [u32; 3], grading: &str) {
        let numbers = corners.map(|p| self.point(p));
        let cells = cells.map(|n| n.max(1));
        self.blocks.push((numbers, cells, grading.to_string()));
    }

    /// The eight corners of the axis-aligned box from `low` to `high`, in blockMesh's order.
    pub fn box_corners(low: DVec3, high: DVec3) -> [DVec3; 8] {
        let (a, b) = (low, high);
        [
            DVec3::new(a.x, a.y, a.z),
            DVec3::new(b.x, a.y, a.z),
            DVec3::new(b.x, b.y, a.z),
            DVec3::new(a.x, b.y, a.z),
            DVec3::new(a.x, a.y, b.z),
            DVec3::new(b.x, a.y, b.z),
            DVec3::new(b.x, b.y, b.z),
            DVec3::new(a.x, b.y, b.z),
        ]
    }

    /// A block with `corners` and `cells` like [`Self::hex`], graded per edge: the twelve
    /// ratios of blockMesh's `edgeGrading`, the four x1 edges (0-1, 3-2, 7-6, 4-5) first, then
    /// the x2 edges (0-3, 1-2, 5-6, 4-7) and the x3 edges (0-4, 1-5, 2-6, 3-7).
    pub fn hex_edge_graded(&mut self, corners: [DVec3; 8], cells: [u32; 3], grading: [f64; 12]) {
        let numbers = corners.map(|p| self.point(p));
        let cells = cells.map(|n| n.max(1));
        let ratios: Vec<String> = grading.iter().map(f64::to_string).collect();
        self.blocks.push((
            numbers,
            cells,
            format!("edgeGrading ({})", ratios.join(" ")),
        ));
    }

    /// A block like [`Self::hex`] whose corners may run left-handed: then its bottom and top
    /// faces are swapped, which makes it right-handed without moving anything.
    pub fn hex_either_hand(&mut self, corners: [DVec3; 8], cells: [u32; 3], grading: [f64; 3]) {
        let p = corners;
        let x1 = p[1] - p[0] + p[2] - p[3];
        let x2 = p[3] - p[0] + p[2] - p[1];
        let x3 = p[4] - p[0] + p[6] - p[2];
        if x1.cross(x2).dot(x3) >= 0.0 {
            self.hex(corners, cells, grading);
        } else {
            let swapped = [p[4], p[5], p[6], p[7], p[0], p[1], p[2], p[3]];
            let flipped = [grading[0], grading[1], 1.0 / grading[2]];
            self.hex(swapped, cells, flipped);
        }
    }

    /// Gives the outer face with `corners` (in any order) to the patch `target`, whatever
    /// the rule of [`Self::finish`] would say.
    pub fn patch(&mut self, corners: [DVec3; 4], target: PatchOf) {
        let key = sorted(corners.map(|p| self.point(p)));
        self.named_faces.insert(key, target);
    }

    /// An axis-aligned block from `low` to `high`, x1 along x, x2 along y and x3 along z.
    pub fn hex_box(&mut self, low: DVec3, high: DVec3, cells: [u32; 3], grading: [f64; 3]) {
        self.hex(Self::box_corners(low, high), cells, grading);
    }

    /// A block with the four corners of `face` (counter-clockwise seen from +z) at `z0` and
    /// again at `z1`: the slab of a 2D outline.
    pub fn hex_slab(
        &mut self,
        face: [DVec3; 4],
        z: (f64, f64),
        cells: [u32; 3],
        grading: [f64; 3],
    ) {
        let at = |p: DVec3, z: f64| DVec3::new(p.x, p.y, z);
        self.hex(
            [
                at(face[0], z.0),
                at(face[1], z.0),
                at(face[2], z.0),
                at(face[3], z.0),
                at(face[0], z.1),
                at(face[1], z.1),
                at(face[2], z.1),
                at(face[3], z.1),
            ],
            cells,
            grading,
        );
    }

    /// A block of an axisymmetric wedge: `face` is a quadrilateral counter-clockwise in the
    /// (x, r) plane, x along the axis and r away from it, turned by −2.5° and +2.5° about the
    /// x axis to the two wedge sides (y up, z toward the viewer). A corner on the axis
    /// (r = 0) is one point on both sides, so the block collapses there as blockMesh wants.
    pub fn wedge_slab(&mut self, face: [glam::DVec2; 4], cells: [u32; 2], grading: [f64; 2]) {
        let half = WEDGE_HALF_ANGLE_DEG.to_radians();
        let side =
            |p: glam::DVec2, sign: f64| DVec3::new(p.x, p.y * half.cos(), sign * p.y * half.sin());
        self.hex(
            [
                side(face[0], -1.0),
                side(face[1], -1.0),
                side(face[2], -1.0),
                side(face[3], -1.0),
                side(face[0], 1.0),
                side(face[1], 1.0),
                side(face[2], 1.0),
                side(face[3], 1.0),
            ],
            [cells[0], cells[1], 1],
            [grading[0], grading[1], 1.0],
        );
    }

    /// The point numbers of `a` and `b`, or `None` if an edge between them is written
    /// already.
    fn new_edge(&mut self, a: DVec3, b: DVec3) -> Option<(usize, usize)> {
        let (i, j) = (self.point(a), self.point(b));
        self.edge_ends
            .insert((i.min(j), i.max(j)))
            .then_some((i, j))
    }

    /// An arc edge from `a` through `mid` to `b`.
    pub fn arc(&mut self, a: DVec3, b: DVec3, mid: DVec3) {
        if let Some((i, j)) = self.new_edge(a, b) {
            self.edges.push(format!("arc {i} {j} {}", point(mid)));
        }
    }

    /// A spline edge from `a` through `inner` to `b`.
    pub fn spline(&mut self, a: DVec3, b: DVec3, inner: &[DVec3]) {
        self.curve("spline", a, b, inner);
    }

    /// A polyLine edge from `a` through `inner` to `b`.
    pub fn poly_line(&mut self, a: DVec3, b: DVec3, inner: &[DVec3]) {
        self.curve("polyLine", a, b, inner);
    }

    /// An edge of `kind` (`spline`, `polyLine`) from `a` through `inner` to `b`.
    fn curve(&mut self, kind: &str, a: DVec3, b: DVec3, inner: &[DVec3]) {
        let Some((i, j)) = self.new_edge(a, b) else {
            return;
        };
        let mut text = format!("{kind} {i} {j} (");
        for p in inner {
            text.push_str(&point(*p));
            text.push(' ');
        }
        text.push(')');
        self.edges.push(text);
    }

    /// The dictionary: every face that only one block has goes to the patch `patch_of`
    /// names for it, patches in the order they first come.
    pub fn finish(self, patch_of: impl Fn(OuterFace) -> PatchOf) -> String {
        let mut users: std::collections::HashMap<Vec<usize>, usize> = Default::default();
        let faces_of = |corners: &[usize; 8]| HEX_FACE_CORNERS.map(|f| f.map(|c| corners[c]));
        for (corners, _, _) in &self.blocks {
            for face in faces_of(corners) {
                *users.entry(sorted(face)).or_default() += 1;
            }
        }
        let mut patches: Vec<(PatchOf, String)> = Vec::new();
        for (corners, _, _) in &self.blocks {
            for face in faces_of(corners) {
                let key = sorted(face);
                if users.get(&key) != Some(&1) || distinct(&key) < 3 {
                    continue;
                }
                let p = face.map(|i| self.points[i]);
                let outer = OuterFace {
                    centre: (p[0] + p[1] + p[2] + p[3]) / 4.0,
                    normal: (p[2] - p[0]).cross(p[3] - p[1]).normalize_or_zero(),
                };
                let target = self
                    .named_faces
                    .get(&key)
                    .copied()
                    .unwrap_or_else(|| patch_of(outer));
                let written = format!("({} {} {} {}) ", face[0], face[1], face[2], face[3]);
                match patches.iter_mut().find(|(name, _)| *name == target) {
                    Some((_, faces)) => faces.push_str(&written),
                    None => patches.push((target, written)),
                }
            }
        }
        let mut text = String::from("vertices (");
        for p in &self.points {
            text.push_str(&point(*p));
            text.push(' ');
        }
        text.push_str(");\nedges (");
        for edge in &self.edges {
            text.push_str(edge);
            text.push(' ');
        }
        text.push_str(");\nblocks (");
        for (corners, cells, grading) in &self.blocks {
            let c = corners;
            let _ = write!(
                text,
                "hex ({} {} {} {} {} {} {} {}) ({} {} {}) {grading} ",
                c[0], c[1], c[2], c[3], c[4], c[5], c[6], c[7], cells[0], cells[1], cells[2]
            );
        }
        text.push_str(");\nboundary (\n");
        for ((name, kind), faces) in patches {
            let _ = writeln!(text, "    {name} {{ type {kind}; faces ({faces}); }}");
        }
        text.push_str(");");
        text
    }
}

/// The face's point numbers sorted, as a key that does not depend on the order.
fn sorted(face: [usize; 4]) -> Vec<usize> {
    let mut key = face.to_vec();
    key.sort_unstable();
    key
}

/// How many different points a sorted face key has: fewer than three for the face a wedge
/// block collapses onto the axis, which belongs to no patch.
fn distinct(key: &[usize]) -> usize {
    1 + key.windows(2).filter(|pair| pair[0] != pair[1]).count()
}

/// The ratio of the largest to the smallest of `n` cells that grow evenly from `smallest`
/// to fill `length`: the grading that makes a block's cells meet a neighbour's cells of size
/// `smallest` without a jump. 1 when even cells are already that small or smaller.
pub fn grading_to_match(length: f64, n: u32, smallest: f64) -> f64 {
    let n = n.max(1);
    let target = length / smallest;
    if target <= f64::from(n) {
        return 1.0;
    }
    // The sum of n cells growing by r each, the first of size 1: (r^n - 1) / (r - 1).
    let sum = |r: f64| (r.powi(n as i32) - 1.0) / (r - 1.0);
    let (mut low, mut high) = (1.0 + 1e-9, 2.0);
    while sum(high) < target {
        high *= 2.0;
    }
    for _ in 0..100 {
        let mid = 0.5 * (low + high);
        if sum(mid) < target {
            low = mid;
        } else {
            high = mid;
        }
    }
    low.powi(n as i32 - 1)
}

/// A position as the dictionary writes it.
fn point(p: DVec3) -> String {
    format!("({} {} {})", p.x, p.y, p.z)
}
