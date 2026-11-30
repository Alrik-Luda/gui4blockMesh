//! `TriSurface`: a triangulated surface as its points and the triangles between them.
//!
//! This is what an STL or OBJ file becomes, and what the analytic shapes are turned into for
//! drawing. Points are shared between triangles (file formats that repeat them are stitched
//! with [`PointMerger`]), so vertices and edges can be found and counted.

use std::collections::HashMap;
use std::hash::{BuildHasherDefault, Hasher};

use glam::DVec3;

/// A triangulated surface. Coordinates are in the unit of whoever made it: file units for a
/// surface just read, metres once [`TriSurface::scaled`] has applied the scales.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct TriSurface {
    points: Vec<DVec3>,
    triangles: Vec<[u32; 3]>,
}

impl TriSurface {
    /// A surface from its points and triangles (three point indices each).
    ///
    /// # Errors
    /// The index of the first triangle that names a point that does not exist.
    pub fn new(points: Vec<DVec3>, triangles: Vec<[u32; 3]>) -> Result<Self, usize> {
        let n_points = points.len();
        let first_bad = triangles
            .iter()
            .position(|t| t.iter().any(|i| *i as usize >= n_points));
        match first_bad {
            Some(index) => Err(index),
            None => Ok(Self { points, triangles }),
        }
    }

    /// The points.
    pub fn points(&self) -> &[DVec3] {
        &self.points
    }

    /// The triangles, as three indices into [`Self::points`].
    pub fn triangles(&self) -> &[[u32; 3]] {
        &self.triangles
    }

    /// How many triangles there are.
    pub fn n_triangles(&self) -> usize {
        self.triangles.len()
    }

    /// True if there is no triangle.
    pub fn is_empty(&self) -> bool {
        self.triangles.is_empty()
    }

    /// The three corners of triangle `index`.
    pub fn corners(&self, index: usize) -> [DVec3; 3] {
        let [a, b, c] = self.triangles[index];
        [
            self.points[a as usize],
            self.points[b as usize],
            self.points[c as usize],
        ]
    }

    /// The unit normal of triangle `index` by the right-hand rule, or zero for a triangle
    /// without area.
    pub fn unit_normal(&self, index: usize) -> DVec3 {
        let [a, b, c] = self.corners(index);
        (b - a).cross(c - a).normalize_or_zero()
    }

    /// The smallest and largest corner of the box around the points; `None` without points.
    pub fn bounds(&self) -> Option<(DVec3, DVec3)> {
        let first = *self.points.first()?;
        Some(
            self.points
                .iter()
                .fold((first, first), |(min, max), p| (min.min(*p), max.max(*p))),
        )
    }

    /// The same surface with every coordinate multiplied by `factor`.
    #[must_use]
    pub fn scaled(mut self, factor: f64) -> Self {
        if factor != 1.0 {
            for point in &mut self.points {
                *point *= factor;
            }
        }
        self
    }
}

/// Gives every distinct position one index, so triangles read corner by corner (STL) share
/// their points afterwards. Positions are the same only if their coordinates are equal bit
/// for bit (`-0.0` counts as `0.0`), which is how OpenFOAM 14 stitches an STL in effect: its
/// merge distance is ten times the smallest number it tells from zero.
#[derive(Debug, Default)]
pub struct PointMerger {
    points: Vec<DVec3>,
    index_of: HashMap<[u64; 3], u32, BuildHasherDefault<BitsHasher>>,
}

impl PointMerger {
    /// A merger expecting about `n_corners` corners.
    pub fn with_capacity(n_corners: usize) -> Self {
        Self {
            points: Vec::with_capacity(n_corners / 4),
            index_of: HashMap::with_capacity_and_hasher(
                n_corners / 4,
                BuildHasherDefault::default(),
            ),
        }
    }

    /// The index of `point`, new or met before.
    pub fn index_of(&mut self, point: DVec3) -> u32 {
        let bits = |v: f64| (v + 0.0).to_bits();
        let key = [bits(point.x), bits(point.y), bits(point.z)];
        let next = self.points.len() as u32;
        let index = *self.index_of.entry(key).or_insert(next);
        if index == next {
            self.points.push(point);
        }
        index
    }

    /// How many distinct points were met.
    pub fn len(&self) -> usize {
        self.points.len()
    }

    /// True if no point was met.
    pub fn is_empty(&self) -> bool {
        self.points.is_empty()
    }

    /// The distinct points, in the order they were first met.
    pub fn into_points(self) -> Vec<DVec3> {
        self.points
    }
}

/// A quick hasher for coordinate bit patterns. The standard hasher guards against chosen
/// keys, which costs most of the time of stitching a large STL; coordinates need no such
/// guard. The finishing mix matters: coordinates read from 32-bit floats have their low bits
/// all zero.
#[derive(Clone, Copy, Debug, Default)]
struct BitsHasher(u64);

impl Hasher for BitsHasher {
    fn write(&mut self, bytes: &[u8]) {
        for chunk in bytes.chunks(8) {
            let mut word = [0u8; 8];
            word[..chunk.len()].copy_from_slice(chunk);
            self.write_u64(u64::from_le_bytes(word));
        }
    }

    fn write_u64(&mut self, value: u64) {
        self.0 = (self.0.rotate_left(5) ^ value).wrapping_mul(0x517c_c1b7_2722_0a95);
    }

    fn write_usize(&mut self, value: usize) {
        self.write_u64(value as u64);
    }

    fn finish(&self) -> u64 {
        let mut mixed = self.0;
        mixed ^= mixed >> 30;
        mixed = mixed.wrapping_mul(0xbf58_476d_1ce4_e5b9);
        mixed ^= mixed >> 27;
        mixed = mixed.wrapping_mul(0x94d0_49bb_1331_11eb);
        mixed ^ (mixed >> 31)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_triangle_naming_a_missing_point_is_refused_with_its_index() {
        let points = vec![DVec3::ZERO, DVec3::X, DVec3::Y];
        assert!(TriSurface::new(points.clone(), vec![[0, 1, 2]]).is_ok());
        assert_eq!(TriSurface::new(points, vec![[0, 1, 2], [0, 1, 3]]), Err(1));
    }

    #[test]
    fn corners_normal_bounds_and_scale_follow_the_points() {
        let surface = TriSurface::new(
            vec![
                DVec3::ZERO,
                DVec3::new(2.0, 0.0, 0.0),
                DVec3::new(0.0, 3.0, 0.0),
            ],
            vec![[0, 1, 2]],
        )
        .unwrap();
        assert_eq!(surface.corners(0)[1], DVec3::new(2.0, 0.0, 0.0));
        assert_eq!(surface.unit_normal(0), DVec3::Z);
        assert_eq!(
            surface.bounds(),
            Some((DVec3::ZERO, DVec3::new(2.0, 3.0, 0.0)))
        );
        let in_metres = surface.scaled(0.001);
        assert_eq!(in_metres.points()[2], DVec3::new(0.0, 0.003, 0.0));
        assert_eq!(TriSurface::default().bounds(), None);
    }

    #[test]
    fn equal_positions_share_one_index_and_signed_zero_is_zero() {
        let mut merger = PointMerger::with_capacity(8);
        let a = merger.index_of(DVec3::new(0.0, 1.0, 2.0));
        let b = merger.index_of(DVec3::new(1.0, 1.0, 2.0));
        let again = merger.index_of(DVec3::new(-0.0, 1.0, 2.0));
        assert_eq!((a, b, again), (0, 1, 0));
        assert_eq!(merger.len(), 2);
        assert_eq!(merger.into_points().len(), 2);
    }

    #[test]
    fn coordinates_from_single_precision_do_not_pile_up_in_the_hash() {
        let mut seen = std::collections::HashSet::new();
        for i in 0..4096u32 {
            let mut hasher = BitsHasher::default();
            hasher.write_u64(f64::from(i as f32 * 0.37).to_bits());
            seen.insert(hasher.finish() & 0xfff);
        }
        assert!(seen.len() > 2000, "only {} of 4096 slots used", seen.len());
    }
}
