//! The geometry of the create commands: what the picked vertices and edges
//! become, where new vertices go and how big new geometry is.
//!
//! A create command works in a [`CreateFrame`]: the camera's directions, the ray under the
//! cursor, the placement point and the default size. It plans the corners of the new element
//! ([`plan_edge`], [`plan_face`]), each an existing vertex or a new one at a position
//! ([`Corner`]); the app turns them into model commands.
//!
//! Faces are 3 or 4 points in loop order. Points picked in any order are put in order around
//! their centre, in the plane that fits them best. Picked edges are read as a graph: a closed
//! loop of 3 or 4 points is that face; an open chain of 2 or 3 edges is closed by one more
//! edge (a triangle, a quad); two separate edges are joined into a quad, each end paired with
//! the nearer end of the other edge so the sides do not cross; a single edge becomes one side
//! of a new square, on the cursor's side.

use std::collections::BTreeMap;

use glam::DVec3;
use mesh_model::{VertexId, loop_normal};

use super::transform::{TransformConstraint, drag_point};
use text_src::{Message, ReportId, report};

/// The share of the default size the cursor must be away from a picked vertex to set where
/// an edge from it ends; nearer, the edge goes the default size to the right.
const MIN_CURSOR_SHARE: f64 = 0.1;

/// The view a create command works in.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CreateFrame {
    /// Right on screen, a unit vector.
    pub right: DVec3,
    /// Up on screen, a unit vector.
    pub up: DVec3,
    /// Into the screen, a unit vector: the normal of the edit plane.
    pub forward: DVec3,
    /// The ray under the cursor (origin and unit direction), if the cursor is over the pane.
    pub cursor_ray: Option<(DVec3, DVec3)>,
    /// Where new geometry goes: the selection's centre, the cursor on the edit plane, or the
    /// 3D camera's focus point.
    pub point: DVec3,
    /// The length of new edges and sides, in metres.
    pub size: f64,
    /// The work plane's right, up and toward-the-viewer directions, when one is set: new
    /// squares, boxes and free edges line up with it instead of the world axes.
    pub plane_axes: Option<[DVec3; 3]>,
}

impl CreateFrame {
    /// Where the cursor points on the plane facing the camera through `through`; `None`
    /// without a cursor.
    pub fn cursor_on_plane(&self, through: DVec3) -> Option<DVec3> {
        let (origin, direction) = self.cursor_ray?;
        drag_point(
            origin,
            direction,
            through,
            self.forward,
            TransformConstraint::Free,
        )
    }

    /// The world axes nearest to the screen's right and up, with their signs, and the third
    /// one, toward the viewer: what new squares, boxes and free edges line up with, so they
    /// come out axis-aligned (in a 2D view exactly along the view's axes).
    pub fn world_axes(&self) -> [DVec3; 3] {
        if let Some(axes) = self.plane_axes {
            return axes;
        }
        let nearest = |direction: DVec3, taken: Option<usize>| -> (usize, DVec3) {
            [DVec3::X, DVec3::Y, DVec3::Z]
                .into_iter()
                .enumerate()
                .filter(|(i, _)| Some(*i) != taken)
                .map(|(i, axis)| (i, axis * direction.dot(axis).signum()))
                .max_by(|a, b| a.1.dot(direction).total_cmp(&b.1.dot(direction)))
                .expect("two or three axes to choose from")
        };
        let (taken, right) = nearest(self.right, None);
        let (_, up) = nearest(self.up, Some(taken));
        [right, up, right.cross(up)]
    }
}

/// A corner of a new element: a vertex that exists, or a new one.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Corner {
    /// This vertex.
    Existing(VertexId),
    /// A new vertex at this position.
    New(DVec3),
}

/// The 1, 2 or 5 times a power of ten nearest to `length` (by ratio), so new geometry has
/// tidy sizes; `length` itself if it is not a positive number.
pub fn tidy_length(length: f64) -> f64 {
    if !(length.is_finite() && length > 0.0) {
        return length;
    }
    let decade = 10f64.powf(length.log10().floor());
    [1.0, 2.0, 5.0, 10.0]
        .into_iter()
        .map(|factor| factor * decade)
        .min_by(|a, b| (a / length).ln().abs().total_cmp(&(b / length).ln().abs()))
        .unwrap_or(length)
}

/// The ends of a new edge (Create edge, `Alt+E`) from the selected `points`: nothing
/// selected, two new vertices the default size apart around the placement point, along the
/// world axis nearest to the screen's right; one vertex, a new one where the cursor points on
/// the plane through it facing the camera (the default size along that axis without a
/// cursor, or with the cursor on the vertex); two vertices, the edge between them unless
/// `is_joined` says they are joined already. Otherwise the note to show.
pub fn plan_edge(
    points: &[(VertexId, DVec3)],
    is_joined: impl Fn(VertexId, VertexId) -> bool,
    frame: &CreateFrame,
) -> Result<[Corner; 2], Message<ReportId>> {
    let [along, _, _] = frame.world_axes();
    match points {
        [] => {
            let half = along * frame.size / 2.0;
            Ok([
                Corner::New(frame.point - half),
                Corner::New(frame.point + half),
            ])
        }
        [(from, at)] => {
            let to = frame
                .cursor_on_plane(*at)
                .filter(|cursor| cursor.distance(*at) >= frame.size * MIN_CURSOR_SHARE)
                .unwrap_or(*at + along * frame.size);
            Ok([Corner::Existing(*from), Corner::New(to)])
        }
        [(a, _), (b, _)] if is_joined(*a, *b) => {
            Err(Message::new(report::create::POINTS_JOINED_ALREADY))
        }
        [(a, _), (b, _)] => Ok([Corner::Existing(*a), Corner::Existing(*b)]),
        _ => Err(Message::new(report::create::EDGE_NEEDS_POINTS).with_text(
            "vertices",
            Message::new(report::count::VERTICES).with("n", points.len()),
        )),
    }
}

/// The corners of a new face (Create face, `Alt+F`) in loop order, from the selected `points`
/// (with their positions) and the picked `edges` (their ends are among `points`).
///
/// Without edges: nothing selected, a square of the default size around the placement point
/// in the world plane nearest to the screen's ([`CreateFrame::world_axes`]); three or four
/// vertices, the triangle or quad through them; two vertices joined by an edge, as that edge.
/// With edges: a closed loop of three or four; an open chain of two or three edges, closed by
/// one more side; two separate edges, a quad between them; one edge, a square on it, on the
/// cursor's side (above it on screen without a cursor). Otherwise the note to show.
pub fn plan_face(
    points: &[(VertexId, DVec3)],
    edges: &[(VertexId, VertexId)],
    is_joined: impl Fn(VertexId, VertexId) -> bool,
    frame: &CreateFrame,
) -> Result<Vec<Corner>, Message<ReportId>> {
    let position = |id: VertexId| points.iter().find(|(p, _)| *p == id).map(|(_, at)| *at);
    if edges.is_empty() {
        let [right, up, _] = frame.world_axes();
        return match points {
            [] => Ok(square_corners(frame.point, right, up, frame.size)
                .map(Corner::New)
                .to_vec()),
            [a, b] if is_joined(a.0, b.0) => square_on_edge(*a, *b, frame),
            [_, _, _] | [_, _, _, _] => loop_around_centre(points)
                .map(|ids| ids.into_iter().map(Corner::Existing).collect())
                .ok_or_else(|| Message::new(report::create::ON_A_LINE)),
            _ => Err(Message::new(report::create::FACE_NEEDS_POINTS).with_text(
                "points",
                Message::new(report::count::VERTICES_ARE).with("n", points.len()),
            )),
        };
    }
    let corners: Vec<VertexId> = match edge_shape(edges) {
        EdgeShape::Loop(ids) | EdgeShape::Chain(ids) if (3..=4).contains(&ids.len()) => ids,
        EdgeShape::Chain(ids) if ids.len() == 2 => {
            let (Some(a), Some(b)) = (position(ids[0]), position(ids[1])) else {
                return Err(Message::new(report::create::ON_A_LINE));
            };
            return square_on_edge((ids[0], a), (ids[1], b), frame);
        }
        EdgeShape::Apart(a, b) => {
            let with_positions = |ends: [VertexId; 2]| -> Option<[(VertexId, DVec3); 2]> {
                Some([(ends[0], position(ends[0])?), (ends[1], position(ends[1])?)])
            };
            let (Some(a), Some(b)) = (with_positions(a), with_positions(b)) else {
                return Err(Message::new(report::create::ON_A_LINE));
            };
            quad_from_two_edges(a, b)
        }
        EdgeShape::Loop(ids) | EdgeShape::Chain(ids) => {
            return Err(
                Message::new(report::create::FACE_CORNER_COUNT).with("n_corners", ids.len())
            );
        }
        EdgeShape::Other => {
            return Err(Message::new(report::create::EDGES_NOT_ONE_FACE));
        }
    };
    let positions: Option<Vec<DVec3>> = corners.iter().map(|id| position(*id)).collect();
    match positions.as_deref().and_then(loop_normal) {
        Some(_) => Ok(corners.into_iter().map(Corner::Existing).collect()),
        None => Err(Message::new(report::create::ON_A_LINE)),
    }
}

/// A square on the edge from `a` to `b`, on the side the cursor is on (on the plane through
/// the edge's middle facing the camera), or above it on screen without a cursor. Its new
/// sides run across the edge as seen on screen; along a world axis if the edge lies along
/// another one, so an axis-aligned edge gets an axis-aligned square.
fn square_on_edge(
    a: (VertexId, DVec3),
    b: (VertexId, DVec3),
    frame: &CreateFrame,
) -> Result<Vec<Corner>, Message<ReportId>> {
    let along = b.1 - a.1;
    let length = along.length();
    if length <= 0.0 {
        return Err(Message::new(report::create::EDGE_WITHOUT_LENGTH));
    }
    let Some(across) = frame
        .forward
        .cross(along)
        .try_normalize()
        .or_else(|| frame.up.reject_from(along).try_normalize())
    else {
        return Err(Message::new(report::create::ON_A_LINE));
    };
    let axes = [DVec3::X, DVec3::Y, DVec3::Z];
    let is_along_an_axis = axes
        .iter()
        .any(|axis| axis.dot(along).abs() >= length * (1.0 - 1e-9));
    let side = axes
        .into_iter()
        .filter(|axis| is_along_an_axis && axis.dot(along).abs() <= length * 1e-9)
        .max_by(|p, q| p.dot(across).abs().total_cmp(&q.dot(across).abs()))
        .unwrap_or(across);
    let middle = (a.1 + b.1) / 2.0;
    let wanted = frame
        .cursor_on_plane(middle)
        .map(|cursor| cursor - middle)
        .filter(|towards| towards.reject_from(along).length() > length * 1e-6)
        .unwrap_or(frame.up);
    let offset = if side.dot(wanted) < 0.0 { -side } else { side } * length;
    Ok(vec![
        Corner::Existing(a.0),
        Corner::Existing(b.0),
        Corner::New(b.1 + offset),
        Corner::New(a.1 + offset),
    ])
}

/// What a set of picked edges forms.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum EdgeShape {
    /// A closed loop through these points, in order.
    Loop(Vec<VertexId>),
    /// An open chain through these points, in order.
    Chain(Vec<VertexId>),
    /// Two edges that share no point.
    Apart([VertexId; 2], [VertexId; 2]),
    /// Anything else (branches, several pieces).
    Other,
}

/// The shape of `edges` (each as its two end points).
pub fn edge_shape(edges: &[(VertexId, VertexId)]) -> EdgeShape {
    let mut neighbours: BTreeMap<VertexId, Vec<VertexId>> = BTreeMap::new();
    for (a, b) in edges {
        if a == b {
            return EdgeShape::Other;
        }
        neighbours.entry(*a).or_default().push(*b);
        neighbours.entry(*b).or_default().push(*a);
    }
    if neighbours.values().any(|n| n.len() > 2) || edges.is_empty() {
        return EdgeShape::Other;
    }
    let walk = |start: VertexId| -> Vec<VertexId> {
        let mut path = vec![start];
        let mut previous: Option<VertexId> = None;
        let mut current = start;
        while let Some(next) = neighbours[&current]
            .iter()
            .copied()
            .find(|n| Some(*n) != previous)
        {
            if path.contains(&next) {
                break;
            }
            path.push(next);
            previous = Some(current);
            current = next;
        }
        path
    };
    let ends: Vec<VertexId> = neighbours
        .iter()
        .filter(|(_, n)| n.len() == 1)
        .map(|(v, _)| *v)
        .collect();
    if edges.len() == 2 && ends.len() == 4 {
        return EdgeShape::Apart([edges[0].0, edges[0].1], [edges[1].0, edges[1].1]);
    }
    match ends.as_slice() {
        [] => {
            let start = *neighbours.keys().next().expect("edges are not empty");
            let path = walk(start);
            if path.len() >= 3 && path.len() == neighbours.len() && path.len() == edges.len() {
                EdgeShape::Loop(path)
            } else {
                EdgeShape::Other
            }
        }
        [start, _] => {
            let path = walk(*start);
            if path.len() == neighbours.len() && path.len() == edges.len() + 1 {
                EdgeShape::Chain(path)
            } else {
                EdgeShape::Other
            }
        }
        _ => EdgeShape::Other,
    }
}

/// The loop of a quad through two separate edges `a` and `b`: each end of `a` is paired with
/// the nearer end of `b` (the pairing with the shorter new sides), so the sides do not cross.
pub fn quad_from_two_edges(a: [(VertexId, DVec3); 2], b: [(VertexId, DVec3); 2]) -> Vec<VertexId> {
    let straight = a[0].1.distance(b[0].1) + a[1].1.distance(b[1].1);
    let crossed = a[0].1.distance(b[1].1) + a[1].1.distance(b[0].1);
    if straight <= crossed {
        vec![a[0].0, a[1].0, b[1].0, b[0].0]
    } else {
        vec![a[0].0, a[1].0, b[0].0, b[1].0]
    }
}

/// The points of `points` (3 or 4) in loop order around their centre, in the plane that fits
/// them best; `None` for points on a line.
pub fn loop_around_centre(points: &[(VertexId, DVec3)]) -> Option<Vec<VertexId>> {
    if !(3..=4).contains(&points.len()) {
        return None;
    }
    let centre = points.iter().map(|(_, p)| *p).sum::<DVec3>() / points.len() as f64;
    // The plane through the centre spanned by the two longest independent offsets.
    let offsets: Vec<DVec3> = points.iter().map(|(_, p)| *p - centre).collect();
    let mut normal = DVec3::ZERO;
    for i in 0..offsets.len() {
        for j in i + 1..offsets.len() {
            let candidate = offsets[i].cross(offsets[j]);
            if candidate.length() > normal.length() {
                normal = if candidate.dot(normal) < 0.0 {
                    -candidate
                } else {
                    candidate
                };
            }
        }
    }
    let normal = normal.try_normalize()?;
    let u = offsets
        .iter()
        .copied()
        .max_by(|a, b| a.length().total_cmp(&b.length()))?
        .reject_from_normalized(normal)
        .try_normalize()?;
    let v = normal.cross(u);
    let mut ordered: Vec<(f64, VertexId)> = points
        .iter()
        .map(|(id, p)| {
            let offset = *p - centre;
            (offset.dot(v).atan2(offset.dot(u)), *id)
        })
        .collect();
    ordered.sort_by(|a, b| a.0.total_cmp(&b.0));
    let ids: Vec<VertexId> = ordered.into_iter().map(|(_, id)| id).collect();
    let positions: Vec<DVec3> = ids
        .iter()
        .map(|id| points.iter().find(|(p, _)| p == id).expect("from points").1)
        .collect();
    loop_normal(&positions).map(|_| ids)
}

/// The corners of a square of side `size` around `centre` in the plane of the unit vectors
/// `right` and `up`, counter-clockwise as seen from where `right × up` points.
pub fn square_corners(centre: DVec3, right: DVec3, up: DVec3, size: f64) -> [DVec3; 4] {
    let (r, u) = (right * size / 2.0, up * size / 2.0);
    [
        centre - r - u,
        centre + r - u,
        centre + r + u,
        centre - r + u,
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn v(id: u64) -> VertexId {
        VertexId(id)
    }

    #[test]
    fn edges_are_read_as_loops_chains_or_two_apart() {
        assert_eq!(
            edge_shape(&[(v(1), v(2)), (v(2), v(3)), (v(3), v(1))]),
            EdgeShape::Loop(vec![v(1), v(2), v(3)])
        );
        assert_eq!(
            edge_shape(&[(v(2), v(3)), (v(1), v(2))]),
            EdgeShape::Chain(vec![v(1), v(2), v(3)])
        );
        assert_eq!(
            edge_shape(&[(v(1), v(2)), (v(3), v(4)), (v(4), v(5)), (v(5), v(1))]),
            EdgeShape::Chain(vec![v(2), v(1), v(5), v(4), v(3)])
        );
        assert_eq!(
            edge_shape(&[(v(1), v(2)), (v(3), v(4))]),
            EdgeShape::Apart([v(1), v(2)], [v(3), v(4)])
        );
        assert_eq!(
            edge_shape(&[(v(1), v(2)), (v(1), v(3)), (v(1), v(4))]),
            EdgeShape::Other,
            "a branch"
        );
        assert_eq!(
            edge_shape(&[(v(1), v(2))]),
            EdgeShape::Chain(vec![v(1), v(2)])
        );
    }

    #[test]
    fn two_edges_pair_their_nearer_ends_so_the_sides_do_not_cross() {
        let bottom = [(v(0), DVec3::ZERO), (v(1), DVec3::X)];
        let top_same_way = [(v(2), DVec3::Y), (v(3), DVec3::X + DVec3::Y)];
        assert_eq!(
            quad_from_two_edges(bottom, top_same_way),
            [v(0), v(1), v(3), v(2)]
        );
        let top_other_way = [(v(3), DVec3::X + DVec3::Y), (v(2), DVec3::Y)];
        assert_eq!(
            quad_from_two_edges(bottom, top_other_way),
            [v(0), v(1), v(3), v(2)]
        );
    }

    #[test]
    fn four_points_in_any_order_go_around_their_centre() {
        let corners = [
            (v(0), DVec3::ZERO),
            (v(1), DVec3::new(1.0, 1.0, 0.0)),
            (v(2), DVec3::X),
            (v(3), DVec3::Y),
        ];
        let ordered = loop_around_centre(&corners).unwrap();
        let position = |id: VertexId| corners.iter().find(|(c, _)| *c == id).unwrap().1;
        for i in 0..4 {
            let (a, b) = (position(ordered[i]), position(ordered[(i + 1) % 4]));
            assert!(
                (a.distance(b) - 1.0).abs() < 1e-12,
                "a side, not a diagonal"
            );
        }
        let on_a_line = [
            (v(0), DVec3::ZERO),
            (v(1), DVec3::X),
            (v(2), DVec3::X * 2.0),
        ];
        assert!(loop_around_centre(&on_a_line).is_none());
    }

    /// A frame looking down -z (right x, up y), placing at the origin with size 1, with the
    /// cursor over `cursor` (x, y) if given.
    fn frame_with_cursor(cursor: Option<(f64, f64)>) -> CreateFrame {
        CreateFrame {
            right: DVec3::X,
            up: DVec3::Y,
            forward: -DVec3::Z,
            cursor_ray: cursor.map(|(x, y)| (DVec3::new(x, y, 10.0), -DVec3::Z)),
            point: DVec3::ZERO,
            size: 1.0,
            plane_axes: None,
        }
    }

    fn new_position(corner: Corner) -> DVec3 {
        match corner {
            Corner::New(at) => at,
            Corner::Existing(id) => panic!("expected a new vertex, got {id:?}"),
        }
    }

    #[test]
    fn new_geometry_lines_up_with_the_world_axes_nearest_to_the_screen() {
        let skewed = CreateFrame {
            right: DVec3::new(-1.0, 0.2, -0.1).normalize(),
            up: DVec3::new(-0.3, 0.1, 1.0).normalize(),
            ..frame_with_cursor(None)
        };
        assert_eq!(skewed.world_axes(), [-DVec3::X, DVec3::Z, DVec3::Y]);
        let square = plan_face(&[], &[], |_, _| false, &skewed).unwrap();
        let corners: Vec<DVec3> = square.into_iter().map(new_position).collect();
        assert!(corners.iter().all(|c| c.y == 0.0), "in the XZ plane");
        let slanted_edge = [(v(0), DVec3::ZERO), (v(1), DVec3::new(1.0, 1.0, 0.0))];
        let on_slant = plan_face(
            &slanted_edge,
            &[(v(0), v(1))],
            |_, _| false,
            &frame_with_cursor(None),
        )
        .unwrap();
        let offset = new_position(on_slant[3]) - DVec3::ZERO;
        assert!(
            offset.dot(DVec3::new(1.0, 1.0, 0.0)).abs() < 1e-12 && offset.z == 0.0,
            "a slanted edge gets a square across it on screen: {offset}"
        );
    }

    #[test]
    fn sizes_are_tidy_numbers_near_the_wanted_length() {
        let close = |a: f64, b: f64| (a - b).abs() <= 1e-12 * b.abs();
        assert!(close(tidy_length(0.0873), 0.1));
        assert!(close(tidy_length(1.4), 1.0));
        assert!(close(tidy_length(1.5), 2.0));
        assert!(close(tidy_length(3.1), 2.0));
        assert!(close(tidy_length(3.3), 5.0));
        assert!(close(tidy_length(7.5), 10.0));
        assert!(close(tidy_length(2.0e-4), 2.0e-4));
        assert_eq!(tidy_length(0.0), 0.0);
    }

    #[test]
    fn an_edge_starts_new_from_one_vertex_or_joins_two() {
        let never_joined = |_: VertexId, _: VertexId| false;
        let frame = frame_with_cursor(None);
        let [a, b] = plan_edge(&[], never_joined, &frame).unwrap();
        assert_eq!(new_position(a), DVec3::new(-0.5, 0.0, 0.0));
        assert_eq!(new_position(b), DVec3::new(0.5, 0.0, 0.0));

        let from = [(v(7), DVec3::new(1.0, 1.0, 2.0))];
        let [start, end] = plan_edge(&from, never_joined, &frame).unwrap();
        assert_eq!(start, Corner::Existing(v(7)));
        assert_eq!(new_position(end), DVec3::new(2.0, 1.0, 2.0), "to the right");
        let towards_cursor = frame_with_cursor(Some((1.0, 4.0)));
        let [_, end] = plan_edge(&from, never_joined, &towards_cursor).unwrap();
        assert_eq!(
            new_position(end),
            DVec3::new(1.0, 4.0, 2.0),
            "on the plane through the vertex"
        );
        let cursor_on_the_vertex = frame_with_cursor(Some((1.0, 1.01)));
        let [_, end] = plan_edge(&from, never_joined, &cursor_on_the_vertex).unwrap();
        assert_eq!(new_position(end), DVec3::new(2.0, 1.0, 2.0));

        let two = [(v(1), DVec3::ZERO), (v(2), DVec3::X)];
        assert_eq!(
            plan_edge(&two, never_joined, &frame).unwrap(),
            [Corner::Existing(v(1)), Corner::Existing(v(2))]
        );
        assert!(
            plan_edge(&two, |_, _| true, &frame).is_err(),
            "joined already"
        );
        let three = [two[0], two[1], (v(3), DVec3::Y)];
        assert!(plan_edge(&three, never_joined, &frame).is_err());
    }

    #[test]
    fn faces_come_from_nothing_points_or_edges_by_the_rules() {
        let frame = frame_with_cursor(None);
        let never_joined = |_: VertexId, _: VertexId| false;
        let square = plan_face(&[], &[], never_joined, &frame).unwrap();
        assert_eq!(square.len(), 4);
        assert_eq!(new_position(square[0]), DVec3::new(-0.5, -0.5, 0.0));

        let corners = [
            (v(0), DVec3::ZERO),
            (v(1), DVec3::new(1.0, 1.0, 0.0)),
            (v(2), DVec3::X),
            (v(3), DVec3::Y),
        ];
        let quad = plan_face(&corners, &[], never_joined, &frame).unwrap();
        assert_eq!(quad.len(), 4, "four vertices");
        assert!(plan_face(&corners[..2], &[], never_joined, &frame).is_err());

        let triangle_loop = [(v(0), v(2)), (v(2), v(1)), (v(1), v(0))];
        assert_eq!(
            plan_face(&corners, &triangle_loop, never_joined, &frame)
                .unwrap()
                .len(),
            3,
            "three edges in a loop"
        );
        let two_connected = [(v(0), v(2)), (v(2), v(1))];
        assert_eq!(
            plan_face(&corners, &two_connected, never_joined, &frame).unwrap(),
            [
                Corner::Existing(v(0)),
                Corner::Existing(v(2)),
                Corner::Existing(v(1))
            ],
            "closed by one more side"
        );
        let two_apart = [(v(0), v(2)), (v(3), v(1))];
        assert_eq!(
            plan_face(&corners, &two_apart, never_joined, &frame).unwrap(),
            [
                Corner::Existing(v(0)),
                Corner::Existing(v(2)),
                Corner::Existing(v(1)),
                Corner::Existing(v(3))
            ],
            "right end with right end"
        );

        let below = frame_with_cursor(Some((0.5, -3.0)));
        let on_edge = plan_face(&corners, &[(v(0), v(2))], never_joined, &below).unwrap();
        assert_eq!(
            on_edge[..2],
            [Corner::Existing(v(0)), Corner::Existing(v(2))]
        );
        assert_eq!(new_position(on_edge[2]), DVec3::new(1.0, -1.0, 0.0));
        assert_eq!(new_position(on_edge[3]), DVec3::new(0.0, -1.0, 0.0));
        let above = plan_face(&corners, &[(v(0), v(2))], never_joined, &frame).unwrap();
        assert_eq!(
            new_position(above[2]),
            DVec3::new(1.0, 1.0, 0.0),
            "above without a cursor"
        );

        let on_a_line = [
            (v(0), DVec3::ZERO),
            (v(1), DVec3::X),
            (v(2), DVec3::X * 2.0),
        ];
        assert!(
            plan_face(
                &on_a_line,
                &[(v(0), v(1)), (v(1), v(2))],
                never_joined,
                &frame
            )
            .is_err()
        );
        let pentagon: Vec<(VertexId, VertexId)> = (0..5).map(|i| (v(i), v((i + 1) % 5))).collect();
        assert!(
            plan_face(&[], &pentagon, never_joined, &frame).is_err(),
            "more than four"
        );
    }

    #[test]
    fn a_square_turns_counter_clockwise_around_right_cross_up() {
        let corners = square_corners(DVec3::ZERO, DVec3::X, DVec3::Y, 2.0);
        assert_eq!(corners[0], DVec3::new(-1.0, -1.0, 0.0));
        assert_eq!(corners[2], DVec3::new(1.0, 1.0, 0.0));
        let normal = (corners[1] - corners[0]).cross(corners[3] - corners[0]);
        assert!(normal.dot(DVec3::Z) > 0.0);
    }
}
