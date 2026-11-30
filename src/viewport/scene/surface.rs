//! Geometry shared by the face fill ([`super::faces`]) and the cell divisions
//! ([`super::divisions`]): polylines sampled by length, the Coons patch that spans a face
//! between its four sides, and the order-free key that names a block face.

use std::collections::HashMap;

use glam::DVec3;
use mesh_model::{BlockId, BlockMeshModel, HEX_FACE_CORNERS, VertexId};

/// A polyline with its length up to each point, for picking points by share of its length.
#[derive(Clone, Debug)]
pub struct Polyline {
    points: Vec<DVec3>,
    /// Length from the start to each point; the last entry is the whole length.
    lengths: Vec<f64>,
}

impl Polyline {
    /// A polyline through `points` (one point for a side collapsed onto a corner).
    pub fn new(points: Vec<DVec3>) -> Self {
        let mut lengths = Vec::with_capacity(points.len());
        let mut total = 0.0;
        for (i, point) in points.iter().enumerate() {
            if i > 0 {
                total += points[i - 1].distance(*point);
            }
            lengths.push(total);
        }
        Self { points, lengths }
    }

    /// The same polyline from its other end.
    pub fn reversed(&self) -> Self {
        Self::new(self.points.iter().rev().copied().collect())
    }

    /// True if it has bends (more than one straight piece).
    pub fn is_curved(&self) -> bool {
        self.points.len() > 2
    }

    /// Number of straight pieces.
    pub fn n_pieces(&self) -> usize {
        self.points.len().saturating_sub(1)
    }

    /// The first and the last point; `None` for an empty polyline.
    pub fn ends(&self) -> Option<(DVec3, DVec3)> {
        Some((*self.points.first()?, *self.points.last()?))
    }

    /// The point at `share` of the length from the start (0 = start, 1 = end, exactly).
    pub fn at(&self, share: f64) -> DVec3 {
        let Some((first, last)) = self.ends() else {
            return DVec3::ZERO;
        };
        let total = self.lengths.last().copied().unwrap_or(0.0);
        if share <= 0.0 || total <= 0.0 {
            return first;
        }
        if share >= 1.0 {
            return last;
        }
        let target = share * total;
        let end = self
            .lengths
            .partition_point(|length| *length < target)
            .clamp(1, self.points.len() - 1);
        let (from, to) = (self.lengths[end - 1], self.lengths[end]);
        let t = if to > from {
            (target - from) / (to - from)
        } else {
            0.0
        };
        self.points[end - 1].lerp(self.points[end], t)
    }
}

/// The surface spanned by four sides, filled in as a Coons patch: the blend blockMesh also
/// uses between the edges of a block, so a face with curved sides is curved in between.
/// `u` runs from corner 0 to corner 1, `v` from corner 0 to corner 3.
#[derive(Clone, Debug)]
pub struct CoonsPatch {
    bottom: Polyline,
    right: Polyline,
    top: Polyline,
    left: Polyline,
    corners: [DVec3; 4],
}

impl CoonsPatch {
    /// The patch between `bottom` (corner 0 to 1), `right` (1 to 2), `top` (3 to 2) and `left`
    /// (0 to 3). `None` if a side is empty.
    pub fn new(bottom: Polyline, right: Polyline, top: Polyline, left: Polyline) -> Option<Self> {
        let (p00, p10) = bottom.ends()?;
        let (p01, p11) = top.ends()?;
        right.ends()?;
        left.ends()?;
        Some(Self {
            bottom,
            right,
            top,
            left,
            corners: [p00, p10, p11, p01],
        })
    }

    /// True if any side has bends.
    pub fn is_curved(&self) -> bool {
        [&self.bottom, &self.right, &self.top, &self.left]
            .iter()
            .any(|side| side.is_curved())
    }

    /// The cross-hatch of the patch in its own coordinates, as world polylines of `steps`
    /// pieces: with `s = u * n_u` and `t = v * n_v`, the lines `s + t = k` and `s - t = k`
    /// for every whole `k` strictly inside. The hatch belongs to the face: it turns, bends
    /// and stretches with it, and two neighbouring faces each have their own. Doubling `n_u`
    /// and `n_v` keeps every line and adds one between each pair.
    pub fn hatch_lines(&self, n_u: usize, n_v: usize, steps: usize) -> Vec<Vec<DVec3>> {
        let (n_u_f, n_v_f) = (n_u as f64, n_v as f64);
        let steps = steps.max(1);
        let mut lines = Vec::new();
        let mut push_line = |from: (f64, f64), to: (f64, f64)| {
            lines.push(
                (0..=steps)
                    .map(|i| {
                        let share = i as f64 / steps as f64;
                        let s = from.0 + (to.0 - from.0) * share;
                        let t = from.1 + (to.1 - from.1) * share;
                        self.point(s / n_u_f, t / n_v_f)
                    })
                    .collect(),
            );
        };
        for k in 1..(n_u + n_v) {
            let k = k as f64;
            let (s_low, s_high) = ((k - n_v_f).max(0.0), k.min(n_u_f));
            push_line((s_low, k - s_low), (s_high, k - s_high));
        }
        for k in (1 - n_v as isize)..(n_u as isize) {
            let k = k as f64;
            let (s_low, s_high) = (k.max(0.0), (k + n_v_f).min(n_u_f));
            push_line((s_low, s_low - k), (s_high, s_high - k));
        }
        lines
    }

    /// The surface point at the shares `(u, v)`; the corners and sides are met exactly.
    pub fn point(&self, u: f64, v: f64) -> DVec3 {
        let [p00, p10, p11, p01] = self.corners;
        (1.0 - v) * self.bottom.at(u)
            + v * self.top.at(u)
            + (1.0 - u) * self.left.at(v)
            + u * self.right.at(v)
            - ((1.0 - u) * (1.0 - v) * p00
                + u * (1.0 - v) * p10
                + (1.0 - u) * v * p01
                + u * v * p11)
    }
}

/// A face's distinct corner points, sorted: the same for every block that uses the face,
/// whatever order or collapsed corners each block lists.
pub fn face_key(corners: impl IntoIterator<Item = VertexId>) -> Vec<VertexId> {
    let mut key: Vec<VertexId> = corners.into_iter().collect();
    key.sort();
    key.dedup();
    key
}

/// The blocks that use each block face, by [`face_key`], in model order. Faces collapsed to
/// a line or a point are left out. A face with two blocks lies inside the mesh.
pub fn blocks_by_face(model: &BlockMeshModel) -> HashMap<Vec<VertexId>, Vec<BlockId>> {
    let mut users: HashMap<Vec<VertexId>, Vec<BlockId>> = HashMap::new();
    for (id, block) in model.iter_blocks() {
        for corners in HEX_FACE_CORNERS {
            let key = face_key(corners.iter().map(|c| block.vertices[*c]));
            if key.len() >= 3 {
                users.entry(key).or_default().push(id);
            }
        }
    }
    users
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn points_along_a_polyline_go_by_length_and_meet_the_ends_exactly() {
        let line = Polyline::new(vec![
            DVec3::ZERO,
            DVec3::new(1.0, 0.0, 0.0),
            DVec3::new(1.0, 3.0, 0.0),
        ]);
        assert_eq!(
            line.at(0.25),
            DVec3::new(1.0, 0.0, 0.0),
            "1 of 4 length units"
        );
        assert_eq!(line.at(0.625), DVec3::new(1.0, 1.5, 0.0));
        assert_eq!(line.at(1.0), DVec3::new(1.0, 3.0, 0.0));
        assert_eq!(line.reversed().at(0.0), DVec3::new(1.0, 3.0, 0.0));
        let point = Polyline::new(vec![DVec3::ONE]);
        assert_eq!(point.at(0.5), DVec3::ONE, "a collapsed side is its corner");
    }

    #[test]
    fn a_coons_patch_meets_its_corners_and_sides() {
        let straight = |a: DVec3, b: DVec3| Polyline::new(vec![a, b]);
        let [a, b, c, d] = [DVec3::ZERO, DVec3::X, DVec3::X + DVec3::Y, DVec3::Y];
        let bulge = Polyline::new(vec![a, DVec3::new(0.5, 0.0, 0.5), b]);
        let patch = CoonsPatch::new(bulge, straight(b, c), straight(d, c), straight(a, d)).unwrap();
        assert!(patch.is_curved());
        assert_eq!(patch.point(0.0, 0.0), a);
        assert_eq!(patch.point(1.0, 1.0), c);
        assert!((patch.point(0.5, 0.0) - DVec3::new(0.5, 0.0, 0.5)).length() < 1e-12);
        assert!((patch.point(0.5, 1.0) - DVec3::new(0.5, 1.0, 0.0)).length() < 1e-12);
    }

    #[test]
    fn the_hatch_of_a_unit_square_runs_corner_to_corner_and_nests_when_doubled() {
        let side = |a: DVec3, b: DVec3| Polyline::new(vec![a, b]);
        let (p00, p10, p11, p01) = (DVec3::ZERO, DVec3::X, DVec3::X + DVec3::Y, DVec3::Y);
        let patch = CoonsPatch::new(
            side(p00, p10),
            side(p10, p11),
            side(p01, p11),
            side(p00, p01),
        )
        .unwrap();
        let coarse = patch.hatch_lines(2, 2, 1);
        assert_eq!(coarse.len(), 6, "three lines each way");
        let main_diagonal = &coarse[1];
        assert!(main_diagonal[0].distance(p01) < 1e-12 && main_diagonal[1].distance(p10) < 1e-12);
        let fine = patch.hatch_lines(4, 4, 1);
        for line in &coarse {
            assert!(
                fine.iter()
                    .any(|f| f[0].distance(line[0]) < 1e-12 && f[1].distance(line[1]) < 1e-12)
            );
        }
    }

    #[test]
    fn a_face_has_the_same_key_whatever_order_its_corners_come_in() {
        let ids = |v: [u64; 4]| v.map(VertexId);
        assert_eq!(face_key(ids([4, 1, 2, 3])), face_key(ids([1, 2, 3, 4])));
        assert_eq!(
            face_key(ids([1, 1, 2, 3])).len(),
            3,
            "a collapsed corner counts once"
        );
    }
}
