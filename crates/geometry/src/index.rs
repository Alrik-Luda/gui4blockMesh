//! `SurfaceIndex`: a triangulated surface with what makes it quick to ask about.
//!
//! - A tree of boxes around its triangles, so the triangle a ray meets first, the triangles
//!   near a ray and the point of the surface nearest to a position are found without looking
//!   at every triangle (a surface file may have a million).
//! - Its feature edges (an open rim, an edge more than two triangles meet at, or a crease
//!   sharper than [`FEATURE_ANGLE_DEG`]) and its corners, which is what snapping to "edges"
//!   and "vertices" means on a finely triangulated surface, where plain triangle edges and
//!   points carry no meaning.

use std::sync::Arc;

use glam::DVec3;

use crate::surface::Surface;
use crate::tri_surface::TriSurface;

/// Two triangles whose normals differ by more than this make a feature edge, and a feature
/// line that turns by more than this at a point makes that point a corner. OpenFOAM's
/// `surfaceFeatures` uses the same angle by default (`includedAngle 150`).
pub const FEATURE_ANGLE_DEG: f64 = 30.0;
/// The most triangles in a leaf of the tree.
const LEAF_TRIANGLES: usize = 6;

/// A box of the tree: either two child boxes or a run of triangles.
#[derive(Clone, Copy, Debug)]
struct Node {
    min: DVec3,
    max: DVec3,
    /// For a leaf, the position of its first triangle in `order`; else its first child (the
    /// second child follows it).
    first: u32,
    /// How many triangles a leaf holds; zero for a box with children.
    n_triangles: u32,
}

/// Where a ray meets a surface first.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RayHit {
    /// How far along the ray, in units of its direction's length.
    pub distance: f64,
    /// The point.
    pub point: DVec3,
    /// The triangle that was met.
    pub triangle: usize,
}

/// The point of a surface nearest to a position.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct NearestHit {
    /// The point on the surface.
    pub point: DVec3,
    /// The triangle it lies on.
    pub triangle: usize,
    /// Its squared distance from the position asked about.
    pub distance_squared: f64,
}

/// A triangulated surface with its search tree and its features.
#[derive(Clone, Debug)]
pub struct SurfaceIndex {
    surface: Arc<TriSurface>,
    nodes: Vec<Node>,
    /// The triangles in tree order.
    order: Vec<u32>,
    /// Per triangle, bit `k` set if the edge from corner `k` to corner `k + 1` is a feature.
    feature_edges: Vec<u8>,
    /// Per point, true if it is a corner.
    is_corner: Vec<bool>,
    /// Per point, the length of the shortest triangle edge at it.
    reach: Vec<f32>,
    /// False if the points of the triangulation mean nothing by themselves (the facets of a
    /// sphere), so that only corners are offered for snapping.
    offers_plain_points: bool,
}

impl PartialEq for SurfaceIndex {
    /// Two indices are equal if their surfaces are: everything else follows from the surface.
    fn eq(&self, other: &Self) -> bool {
        self.surface == other.surface
    }
}

impl SurfaceIndex {
    /// Builds the tree and finds the features of `surface`.
    pub fn new(surface: Arc<TriSurface>) -> Self {
        let n = surface.n_triangles();
        let boxes: Vec<(DVec3, DVec3)> = (0..n)
            .map(|i| {
                let [a, b, c] = surface.corners(i);
                (a.min(b).min(c), a.max(b).max(c))
            })
            .collect();
        let mut order: Vec<u32> = (0..n as u32).collect();
        let mut nodes = Vec::with_capacity(n / 2 + 1);
        if n > 0 {
            nodes.push(Node {
                min: DVec3::ZERO,
                max: DVec3::ZERO,
                first: 0,
                n_triangles: 0,
            });
            build_node(&mut nodes, 0, &mut order, 0, &boxes);
        }
        let (feature_edges, is_corner, reach) = find_features(&surface);
        Self {
            surface,
            nodes,
            order,
            feature_edges,
            is_corner,
            reach,
            offers_plain_points: true,
        }
    }

    /// The index of `triangles` that stand in for `shape` ([`Surface::triangulated`]). The
    /// points between its facets are not points of the shape, so they are not offered for
    /// snapping; a plane, which is cut out of something endless, has no rim and no corners
    /// either. A triangulated surface has its own index already, which is returned.
    pub fn of_shape(shape: &Surface, triangles: Arc<TriSurface>) -> Arc<Self> {
        if let Surface::Triangles(index) = shape {
            return Arc::clone(index);
        }
        let mut index = Self::new(triangles);
        index.offers_plain_points = false;
        if matches!(shape, Surface::Plane { .. }) {
            index.feature_edges.fill(0);
            index.is_corner.fill(false);
        }
        Arc::new(index)
    }

    /// True if the points of the triangulation may be snapped to where they are far enough
    /// apart on screen; false for the facets of a shape.
    pub fn offers_plain_points(&self) -> bool {
        self.offers_plain_points
    }

    /// The surface.
    pub fn surface(&self) -> &Arc<TriSurface> {
        &self.surface
    }

    /// True if the edge from corner `edge` to the next corner of `triangle` is a feature
    /// edge.
    pub fn is_feature_edge(&self, triangle: usize, edge: usize) -> bool {
        self.feature_edges[triangle] & (1 << edge) != 0
    }

    /// True if point `point` is a corner: an end, a junction or a sharp turn of feature
    /// edges, or a tip (like a cone's) with no feature edge at all.
    pub fn is_corner(&self, point: usize) -> bool {
        self.is_corner[point]
    }

    /// The length of the shortest triangle edge at point `point`.
    pub fn reach(&self, point: usize) -> f64 {
        f64::from(self.reach[point])
    }

    /// How many feature edges the surface has (each counted once per triangle on it).
    pub fn n_feature_edge_sides(&self) -> usize {
        self.feature_edges
            .iter()
            .map(|flags| flags.count_ones() as usize)
            .sum()
    }

    /// Where the ray from `origin` along `direction` meets the surface first, from either
    /// side, between `min_distance` and `max_distance` along it (in units of the direction's
    /// length).
    pub fn ray_cast(
        &self,
        origin: DVec3,
        direction: DVec3,
        min_distance: f64,
        max_distance: f64,
    ) -> Option<RayHit> {
        let inverse = direction.recip();
        let mut best: Option<RayHit> = None;
        let mut limit = max_distance;
        let mut stack: Vec<u32> = Vec::with_capacity(64);
        if !self.nodes.is_empty() {
            stack.push(0);
        }
        while let Some(at) = stack.pop() {
            let node = &self.nodes[at as usize];
            if !ray_meets_box(origin, inverse, node.min, node.max, min_distance, limit) {
                continue;
            }
            if node.n_triangles == 0 {
                stack.push(node.first);
                stack.push(node.first + 1);
                continue;
            }
            let run = node.first as usize..(node.first + node.n_triangles) as usize;
            for triangle in &self.order[run] {
                let corners = self.surface.corners(*triangle as usize);
                if let Some(distance) = ray_meets_triangle(origin, direction, &corners)
                    && distance >= min_distance
                    && distance <= limit
                {
                    limit = distance;
                    best = Some(RayHit {
                        distance,
                        point: origin + direction * distance,
                        triangle: *triangle as usize,
                    });
                }
            }
        }
        best
    }

    /// Calls `visit` with every triangle that may come within a widening tube around a ray:
    /// within `radius_at_origin + radius_growth * t` of the point `t` along the unit
    /// `direction` from `origin`, for `t` from zero. Triangles are offered generously (by
    /// the ball around their box), never missed.
    pub fn visit_near_ray(
        &self,
        origin: DVec3,
        direction: DVec3,
        radius_at_origin: f64,
        radius_growth: f64,
        mut visit: impl FnMut(usize),
    ) {
        let is_near = |min: DVec3, max: DVec3| {
            let centre = (min + max) / 2.0;
            let half_diagonal = (max - min).length() / 2.0;
            let along = (centre - origin).dot(direction).max(0.0);
            let off_axis = (origin + direction * along - centre).length();
            off_axis <= half_diagonal + radius_at_origin + radius_growth * (along + half_diagonal)
        };
        let mut stack: Vec<u32> = Vec::with_capacity(64);
        if !self.nodes.is_empty() {
            stack.push(0);
        }
        while let Some(at) = stack.pop() {
            let node = &self.nodes[at as usize];
            if !is_near(node.min, node.max) {
                continue;
            }
            if node.n_triangles == 0 {
                stack.push(node.first);
                stack.push(node.first + 1);
                continue;
            }
            let run = node.first as usize..(node.first + node.n_triangles) as usize;
            for triangle in &self.order[run] {
                visit(*triangle as usize);
            }
        }
    }

    /// The point of the surface nearest to `sample`, if one lies within the squared distance
    /// `max_distance_squared`.
    pub fn nearest(&self, sample: DVec3, max_distance_squared: f64) -> Option<NearestHit> {
        let mut best: Option<NearestHit> = None;
        let mut limit = max_distance_squared;
        let mut stack: Vec<(u32, f64)> = Vec::with_capacity(64);
        if !self.nodes.is_empty() {
            let root = &self.nodes[0];
            stack.push((0, box_distance_squared(sample, root.min, root.max)));
        }
        while let Some((at, distance)) = stack.pop() {
            if distance > limit {
                continue;
            }
            let node = &self.nodes[at as usize];
            if node.n_triangles == 0 {
                let children = [node.first, node.first + 1].map(|child| {
                    let c = &self.nodes[child as usize];
                    (child, box_distance_squared(sample, c.min, c.max))
                });
                // The nearer child is looked at first, so the limit shrinks early.
                let (near, far) = if children[0].1 <= children[1].1 {
                    (children[0], children[1])
                } else {
                    (children[1], children[0])
                };
                stack.push(far);
                stack.push(near);
                continue;
            }
            let run = node.first as usize..(node.first + node.n_triangles) as usize;
            for triangle in &self.order[run] {
                let point = nearest_on_triangle(sample, &self.surface.corners(*triangle as usize));
                let distance_squared = point.distance_squared(sample);
                if distance_squared <= limit {
                    limit = distance_squared;
                    best = Some(NearestHit {
                        point,
                        triangle: *triangle as usize,
                        distance_squared,
                    });
                }
            }
        }
        best
    }
}

/// Fills in node `at` for the triangles `order[..]` (which start at position `start` of the
/// whole order), splitting them at the median along the longest side of their box.
fn build_node(
    nodes: &mut Vec<Node>,
    at: usize,
    order: &mut [u32],
    start: usize,
    boxes: &[(DVec3, DVec3)],
) {
    let (mut min, mut max) = (DVec3::splat(f64::INFINITY), DVec3::splat(f64::NEG_INFINITY));
    let (mut centre_min, mut centre_max) = (min, max);
    for triangle in order.iter() {
        let (low, high) = boxes[*triangle as usize];
        min = min.min(low);
        max = max.max(high);
        let centre = (low + high) / 2.0;
        centre_min = centre_min.min(centre);
        centre_max = centre_max.max(centre);
    }
    nodes[at].min = min;
    nodes[at].max = max;
    let spread = centre_max - centre_min;
    if order.len() <= LEAF_TRIANGLES || spread.max_element() <= 0.0 {
        nodes[at].first = start as u32;
        nodes[at].n_triangles = order.len() as u32;
        return;
    }
    let axis = if spread.x >= spread.y && spread.x >= spread.z {
        0
    } else if spread.y >= spread.z {
        1
    } else {
        2
    };
    let centre_of = |triangle: &u32| {
        let (low, high) = boxes[*triangle as usize];
        low[axis] + high[axis]
    };
    let middle = order.len() / 2;
    order.select_nth_unstable_by(middle, |a, b| centre_of(a).total_cmp(&centre_of(b)));
    let first_child = nodes.len();
    let empty = Node {
        min: DVec3::ZERO,
        max: DVec3::ZERO,
        first: 0,
        n_triangles: 0,
    };
    nodes.push(empty);
    nodes.push(empty);
    nodes[at].first = first_child as u32;
    let (left, right) = order.split_at_mut(middle);
    build_node(nodes, first_child, left, start, boxes);
    build_node(nodes, first_child + 1, right, start + middle, boxes);
}

/// True if the ray meets the box between the two distances (the slab test).
fn ray_meets_box(
    origin: DVec3,
    inverse_direction: DVec3,
    min: DVec3,
    max: DVec3,
    min_distance: f64,
    max_distance: f64,
) -> bool {
    let (mut enter, mut leave) = (min_distance, max_distance);
    for axis in 0..3 {
        let (mut near, mut far) = (
            (min[axis] - origin[axis]) * inverse_direction[axis],
            (max[axis] - origin[axis]) * inverse_direction[axis],
        );
        if near.is_nan() || far.is_nan() {
            // The ray runs inside the slab's plane: it is in the slab or never.
            if origin[axis] < min[axis] || origin[axis] > max[axis] {
                return false;
            }
            continue;
        }
        if near > far {
            std::mem::swap(&mut near, &mut far);
        }
        enter = enter.max(near);
        leave = leave.min(far);
        if enter > leave {
            return false;
        }
    }
    true
}

/// How far along the ray it meets the triangle, from either side (Möller and Trumbore).
fn ray_meets_triangle(origin: DVec3, direction: DVec3, corners: &[DVec3; 3]) -> Option<f64> {
    let [a, b, c] = *corners;
    let (edge1, edge2) = (b - a, c - a);
    let p = direction.cross(edge2);
    let determinant = edge1.dot(p);
    let scale = edge1.length_squared() * edge2.length_squared() * direction.length_squared();
    if determinant * determinant <= 1e-24 * scale {
        return None;
    }
    let inverse = 1.0 / determinant;
    let from_a = origin - a;
    let u = from_a.dot(p) * inverse;
    if !(-1e-12..=1.0 + 1e-12).contains(&u) {
        return None;
    }
    let q = from_a.cross(edge1);
    let v = direction.dot(q) * inverse;
    if v < -1e-12 || u + v > 1.0 + 1e-12 {
        return None;
    }
    Some(edge2.dot(q) * inverse)
}

/// The squared distance from `point` to a box (zero inside it).
fn box_distance_squared(point: DVec3, min: DVec3, max: DVec3) -> f64 {
    (min - point)
        .max(point - max)
        .max(DVec3::ZERO)
        .length_squared()
}

/// The point of a triangle nearest to `point` (Ericson, Real-Time Collision Detection).
pub fn nearest_on_triangle(point: DVec3, corners: &[DVec3; 3]) -> DVec3 {
    let [a, b, c] = *corners;
    let (ab, ac, ap) = (b - a, c - a, point - a);
    let (d1, d2) = (ab.dot(ap), ac.dot(ap));
    if d1 <= 0.0 && d2 <= 0.0 {
        return a;
    }
    let bp = point - b;
    let (d3, d4) = (ab.dot(bp), ac.dot(bp));
    if d3 >= 0.0 && d4 <= d3 {
        return b;
    }
    let vc = d1 * d4 - d3 * d2;
    if vc <= 0.0 && d1 >= 0.0 && d3 <= 0.0 {
        return a + ab * (d1 / (d1 - d3));
    }
    let cp = point - c;
    let (d5, d6) = (ab.dot(cp), ac.dot(cp));
    if d6 >= 0.0 && d5 <= d6 {
        return c;
    }
    let vb = d5 * d2 - d1 * d6;
    if vb <= 0.0 && d2 >= 0.0 && d6 <= 0.0 {
        return a + ac * (d2 / (d2 - d6));
    }
    let va = d3 * d6 - d5 * d4;
    if va <= 0.0 && (d4 - d3) >= 0.0 && (d5 - d6) >= 0.0 {
        return b + (c - b) * ((d4 - d3) / ((d4 - d3) + (d5 - d6)));
    }
    let sum = va + vb + vc;
    if sum == 0.0 {
        return a;
    }
    a + ab * (vb / sum) + ac * (vc / sum)
}

/// The feature edges (as flags per triangle), the corners and the reach of every point.
fn find_features(surface: &TriSurface) -> (Vec<u8>, Vec<bool>, Vec<f32>) {
    let n_triangles = surface.n_triangles();
    let n_points = surface.points().len();
    let sharp_cosine = FEATURE_ANGLE_DEG.to_radians().cos();
    let normals: Vec<DVec3> = (0..n_triangles).map(|i| surface.unit_normal(i)).collect();

    // Every side of every triangle, keyed by its two points; sides of one edge end up next
    // to each other after sorting.
    let mut sides: Vec<(u64, u32)> = Vec::with_capacity(n_triangles * 3);
    let mut reach = vec![f32::INFINITY; n_points];
    for (index, triangle) in surface.triangles().iter().enumerate() {
        for k in 0..3 {
            let (from, to) = (triangle[k], triangle[(k + 1) % 3]);
            if from == to {
                continue;
            }
            let key = (u64::from(from.min(to)) << 32) | u64::from(from.max(to));
            sides.push((key, (index * 3 + k) as u32));
            let length =
                surface.points()[from as usize].distance(surface.points()[to as usize]) as f32;
            if length > 0.0 {
                reach[from as usize] = reach[from as usize].min(length);
                reach[to as usize] = reach[to as usize].min(length);
            }
        }
    }
    sides.sort_unstable();

    let mut feature_edges = vec![0u8; n_triangles];
    // Per point: how many feature edges end there, and the directions of the first two.
    let mut n_features_at = vec![0u8; n_points];
    let mut feature_directions = vec![[DVec3::ZERO; 2]; n_points];
    let mut start = 0;
    while start < sides.len() {
        let key = sides[start].0;
        let end = start + sides[start..].iter().take_while(|(k, _)| *k == key).count();
        let run = &sides[start..end];
        let is_feature = match run {
            [(_, one), (_, other)] => {
                let (n1, n2) = (normals[*one as usize / 3], normals[*other as usize / 3]);
                // Two triangles that run along the edge the same way are folded onto each
                // other back to back; their normals are compared the other way round.
                let flips = side_direction(surface, *one) == side_direction(surface, *other);
                let cosine = if flips { -n1.dot(n2) } else { n1.dot(n2) };
                n1 != DVec3::ZERO && n2 != DVec3::ZERO && cosine < sharp_cosine
            }
            _ => true,
        };
        if is_feature {
            for (_, side) in run {
                feature_edges[*side as usize / 3] |= 1 << (*side % 3);
            }
            let (low, high) = ((key >> 32) as usize, (key & 0xffff_ffff) as usize);
            let along = (surface.points()[high] - surface.points()[low]).normalize_or_zero();
            for (point, outward) in [(low, along), (high, -along)] {
                let n = n_features_at[point];
                if n < 2 {
                    feature_directions[point][n as usize] = outward;
                }
                n_features_at[point] = n.saturating_add(1);
            }
        }
        start = end;
    }

    // A tip without feature edges: the normals of the triangles around a point fan out.
    let mut first_normal = vec![DVec3::ZERO; n_points];
    let mut is_tip = vec![false; n_points];
    for (index, triangle) in surface.triangles().iter().enumerate() {
        let normal = normals[index];
        if normal == DVec3::ZERO {
            continue;
        }
        for point in triangle {
            let first = &mut first_normal[*point as usize];
            if *first == DVec3::ZERO {
                *first = normal;
            } else if first.dot(normal) < sharp_cosine {
                is_tip[*point as usize] = true;
            }
        }
    }
    let is_corner = (0..n_points)
        .map(|point| match n_features_at[point] {
            0 => is_tip[point],
            2 => {
                let [one, other] = feature_directions[point];
                // Straight on means the two directions are opposite.
                -one.dot(other) < sharp_cosine
            }
            _ => true,
        })
        .collect();
    for length in &mut reach {
        if !length.is_finite() {
            *length = 0.0;
        }
    }
    (feature_edges, is_corner, reach)
}

/// The two points of a triangle side, in the order the triangle runs along it.
fn side_direction(surface: &TriSurface, side: u32) -> (u32, u32) {
    let triangle = surface.triangles()[side as usize / 3];
    let k = side as usize % 3;
    (triangle[k], triangle[(k + 1) % 3])
}

#[cfg(test)]
mod tests {
    use super::*;

    fn unit_box() -> SurfaceIndex {
        SurfaceIndex::new(
            Surface::Box {
                min: DVec3::ZERO,
                max: DVec3::ONE,
            }
            .triangulated(DVec3::ZERO, 1.0),
        )
    }

    fn sheet(n: usize) -> SurfaceIndex {
        SurfaceIndex::new(Arc::new(TriSurface::from_grid(n, n, |u, v| {
            DVec3::new(u, v, 0.1 * (6.0 * u).sin() * (5.0 * v).cos())
        })))
    }

    #[test]
    fn a_ray_meets_the_nearest_side_from_outside_and_from_inside() {
        let index = unit_box();
        let from_outside = index
            .ray_cast(DVec3::new(0.3, 0.4, 5.0), -DVec3::Z, 0.0, f64::INFINITY)
            .unwrap();
        assert!((from_outside.point - DVec3::new(0.3, 0.4, 1.0)).length() < 1e-12);
        assert!((from_outside.distance - 4.0).abs() < 1e-12);
        let from_inside = index
            .ray_cast(DVec3::splat(0.5), DVec3::X, 0.0, f64::INFINITY)
            .unwrap();
        assert!((from_inside.point.x - 1.0).abs() < 1e-12);
        assert!(
            index
                .ray_cast(DVec3::new(2.0, 2.0, 5.0), -DVec3::Z, 0.0, f64::INFINITY)
                .is_none()
        );
        assert!(
            index
                .ray_cast(DVec3::new(0.3, 0.4, 5.0), -DVec3::Z, 0.0, 3.0)
                .is_none(),
            "nothing within three units"
        );
        let behind = index
            .ray_cast(DVec3::new(0.3, 0.4, 5.0), -DVec3::Z, 4.5, f64::INFINITY)
            .unwrap();
        assert!(
            (behind.point.z).abs() < 1e-12,
            "past the top, the bottom is met"
        );
    }

    #[test]
    fn the_tree_gives_the_same_answers_as_looking_at_every_triangle() {
        let index = sheet(40);
        let surface = Arc::clone(index.surface());
        for k in 0..60 {
            let t = f64::from(k) / 60.0;
            let origin = DVec3::new(0.05 + 0.9 * t, 0.95 - 0.9 * (t * 7.0).fract(), 2.0);
            let direction = DVec3::new(0.1 * (t - 0.5), 0.05, -1.0);
            let slow = (0..surface.n_triangles())
                .filter_map(|i| ray_meets_triangle(origin, direction, &surface.corners(i)))
                .filter(|d| *d >= 0.0)
                .min_by(f64::total_cmp);
            let fast = index.ray_cast(origin, direction, 0.0, f64::INFINITY);
            assert_eq!(fast.map(|h| h.distance), slow, "ray {k}");

            let sample = DVec3::new(1.2 * t - 0.1, (t * 3.0).fract(), 0.4 * (t - 0.5));
            let slow_nearest = (0..surface.n_triangles())
                .map(|i| nearest_on_triangle(sample, &surface.corners(i)).distance_squared(sample))
                .min_by(f64::total_cmp)
                .unwrap();
            let fast_nearest = index.nearest(sample, f64::INFINITY).unwrap();
            assert!(
                (fast_nearest.distance_squared - slow_nearest).abs() < 1e-15,
                "sample {k}"
            );
        }
    }

    #[test]
    fn the_nearest_point_respects_the_search_distance() {
        let index = unit_box();
        let sample = DVec3::new(0.5, 0.5, 3.0);
        let hit = index.nearest(sample, 5.0).unwrap();
        assert!((hit.point - DVec3::new(0.5, 0.5, 1.0)).length() < 1e-12);
        assert!((hit.distance_squared - 4.0).abs() < 1e-12);
        assert!(index.nearest(sample, 3.9).is_none());
        let corner = index.nearest(DVec3::splat(2.0), f64::INFINITY).unwrap();
        assert!((corner.point - DVec3::ONE).length() < 1e-12);
    }

    #[test]
    fn nearest_on_a_triangle_covers_its_face_edges_and_corners() {
        let corners = [DVec3::ZERO, DVec3::X, DVec3::Y];
        let near = |p: DVec3| nearest_on_triangle(p, &corners);
        assert!((near(DVec3::new(0.2, 0.3, 4.0)) - DVec3::new(0.2, 0.3, 0.0)).length() < 1e-12);
        assert!((near(DVec3::new(0.5, -2.0, 1.0)) - DVec3::new(0.5, 0.0, 0.0)).length() < 1e-12);
        assert_eq!(near(DVec3::new(-1.0, -1.0, 0.0)), DVec3::ZERO);
        assert_eq!(near(DVec3::new(3.0, -1.0, 0.0)), DVec3::X);
        assert!((near(DVec3::new(1.0, 1.0, 0.0)) - DVec3::new(0.5, 0.5, 0.0)).length() < 1e-12);
    }

    #[test]
    fn a_box_has_its_twelve_edges_and_eight_corners_as_features() {
        let index = unit_box();
        assert_eq!(
            index.n_feature_edge_sides(),
            24,
            "twelve edges, each a side of two triangles; the face diagonals are none"
        );
        assert!((0..8).all(|p| index.is_corner(p)));
        assert!((index.reach(0) - 1.0).abs() < 1e-6);
    }

    #[test]
    fn a_cylinder_has_two_rims_and_no_corners_and_a_sphere_has_neither() {
        let cylinder = SurfaceIndex::new(
            Surface::Cylinder {
                point1: DVec3::ZERO,
                point2: DVec3::Z,
                radius: 1.0,
            }
            .triangulated(DVec3::ZERO, 1.0),
        );
        assert_eq!(
            cylinder.n_feature_edge_sides(),
            2 * 2 * crate::FACETS_AROUND
        );
        let n_points = cylinder.surface().points().len();
        assert!((0..n_points).all(|p| !cylinder.is_corner(p)));
        let sphere = SurfaceIndex::new(
            Surface::Sphere {
                centre: DVec3::ZERO,
                radius: 1.0,
            }
            .triangulated(DVec3::ZERO, 1.0),
        );
        assert_eq!(sphere.n_feature_edge_sides(), 0);
        assert!((0..sphere.surface().points().len()).all(|p| !sphere.is_corner(p)));
    }

    #[test]
    fn an_open_sheet_has_its_rim_as_feature_and_its_four_ends_as_corners() {
        let flat = SurfaceIndex::new(Arc::new(TriSurface::from_grid(4, 3, |u, v| {
            DVec3::new(u, v, 0.0)
        })));
        assert_eq!(flat.n_feature_edge_sides(), 2 * (4 + 3));
        let corners: Vec<usize> = (0..flat.surface().points().len())
            .filter(|p| flat.is_corner(*p))
            .collect();
        assert_eq!(corners, [0, 4, 15, 19]);
    }

    #[test]
    fn the_tip_of_a_cone_is_a_corner_without_any_feature_edge() {
        let n = 48u32;
        let mut points = vec![DVec3::new(0.0, 0.0, 2.0)];
        for k in 0..n {
            let angle = std::f64::consts::TAU * f64::from(k) / f64::from(n);
            points.push(DVec3::new(angle.cos(), angle.sin(), 0.0));
        }
        let triangles = (0..n).map(|k| [0, 1 + k, 1 + (k + 1) % n]).collect();
        let cone = SurfaceIndex::new(Arc::new(TriSurface::new(points, triangles).unwrap()));
        assert!(cone.is_corner(0), "the tip");
        assert!(
            !cone.is_corner(1),
            "a point of the open rim is on a line, not a corner"
        );
        assert_eq!(cone.n_feature_edge_sides(), n as usize, "the open rim");
    }

    #[test]
    fn triangles_near_a_ray_are_never_missed() {
        let index = sheet(30);
        let surface = Arc::clone(index.surface());
        let origin = DVec3::new(0.52, 0.47, 3.0);
        let direction = -DVec3::Z;
        let (radius, growth) = (0.02, 0.01);
        let mut offered = vec![false; surface.n_triangles()];
        index.visit_near_ray(origin, direction, radius, growth, |t| offered[t] = true);
        let n_offered = offered.iter().filter(|o| **o).count();
        assert!(n_offered > 0 && n_offered < surface.n_triangles() / 4);
        for (triangle, was_offered) in offered.iter().enumerate() {
            let is_inside = surface.corners(triangle).iter().any(|p| {
                let along = (*p - origin).dot(direction);
                let off_axis = (origin + direction * along - *p).length();
                off_axis <= radius + growth * along
            });
            assert!(!is_inside || *was_offered, "triangle {triangle} was missed");
        }
    }

    #[test]
    fn an_empty_surface_answers_nothing() {
        let index = SurfaceIndex::new(Arc::new(TriSurface::default()));
        assert!(
            index
                .ray_cast(DVec3::ZERO, DVec3::X, 0.0, f64::INFINITY)
                .is_none()
        );
        assert!(index.nearest(DVec3::ZERO, f64::INFINITY).is_none());
        index.visit_near_ray(DVec3::ZERO, DVec3::X, 1.0, 0.0, |_| panic!("no triangle"));
    }
}
