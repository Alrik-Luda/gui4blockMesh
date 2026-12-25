//! What a relation measures: the residuals the solver drives to zero, whether
//! a relation is met, and whether it fits the model at all.
//!
//! A residual is a number that is zero exactly when (part of) a relation holds. Every
//! residual here is dimensionless, so one tolerance serves them all: directions compare
//! unit vectors (a residual is the sine or cosine of an angle), lengths are divided by the
//! model's size ([`crate::model_scale`]). A relation gives a fixed number of rows
//! ([`row_count`]) whatever the positions, which the solver's Jacobian relies on; where the
//! geometry cannot be measured at all (an arc squashed onto a line), the rows read 1, a
//! loud "not met" that no solver step can talk its way out of.
//!
//! One trick keeps the solver's steps honest: a direction is the chord divided by a
//! *reference length* ([`Positions::reference_length`]). On the model itself that is the
//! chord's own length, so directions are plain unit vectors. A solve may first hold the
//! lengths it started with: then a direction residual is linear in the points and the
//! smallest step really is the smallest move (drag one end of an edge that runs along X
//! upward, and the other end rises straight up after it instead of swinging round on a
//! circle). Held lengths also let an edge shrink to nothing to "point every way at once",
//! which the solver notices and answers with a second try on true unit vectors.

use crate::model_scale;
use std::borrow::Cow;

use glam::DVec3;

use super::{AreaLimits, MET_TOLERANCE, Relation, RelationKind};
use crate::curve::{
    ArcGeometry, arc_geometry, end_direction, end_handle, handle_points, interior_points,
    sample_line_shape_evenly,
};
use crate::element::LineShape;
use crate::ids::{LineId, VertexId};
use crate::model::BlockMeshModel;
use crate::surface::{CoonsPatch, Polyline};
use text_src::{Message, ReportId, report};

/// Where a measurement reads positions: the model itself, or the solver's trial positions
/// laid over it.
pub trait Positions {
    /// The model the elements belong to: which line joins which points.
    fn model(&self) -> &BlockMeshModel;
    /// Where a point is.
    fn point(&self, id: VertexId) -> Option<DVec3>;
    /// An edge's start, end and shape, seen from the line's own start.
    fn edge(&self, id: LineId) -> Option<(DVec3, DVec3, Cow<'_, LineShape>)>;
    /// The length a direction from `a` to `b` is divided by (see the module text): their
    /// distance, unless a solve holds the one it started with.
    fn reference_length(&self, a: VertexId, b: VertexId) -> Option<f64> {
        Some(self.point(a)?.distance(self.point(b)?))
    }
}

/// The direction from `a` to `b` as the residuals read it: the vector between them divided
/// by their [`Positions::reference_length`] (a unit vector on the model itself); `None` for
/// two points without length between them.
pub fn direction_between(at: &impl Positions, a: VertexId, b: VertexId) -> Option<DVec3> {
    let length = at.reference_length(a, b)?;
    (length > 0.0 && length.is_finite()).then_some((at.point(b)? - at.point(a)?) / length)
}

impl Positions for BlockMeshModel {
    fn model(&self) -> &BlockMeshModel {
        self
    }

    fn point(&self, id: VertexId) -> Option<DVec3> {
        self.vertex(id).map(|v| v.world_position)
    }

    fn edge(&self, id: LineId) -> Option<(DVec3, DVec3, Cow<'_, LineShape>)> {
        let line = self.line(id)?;
        Some((
            self.point(line.start)?,
            self.point(line.end)?,
            Cow::Borrowed(&line.shape),
        ))
    }
}

/// The broad kind of an edge's curve, as relations see it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ShapeClass {
    /// A straight line: it has a length.
    Straight,
    /// A circular arc (either form): it has a radius.
    Arc,
    /// Any other curve (the spline kinds, projections).
    OtherCurve,
}

impl ShapeClass {
    /// The class of `shape`.
    pub fn of(shape: &LineShape) -> ShapeClass {
        match shape {
            LineShape::Straight => ShapeClass::Straight,
            LineShape::ArcThroughPoint(_) | LineShape::ArcAngleAxis { .. } => ShapeClass::Arc,
            _ => ShapeClass::OtherCurve,
        }
    }
}

/// How many residual rows `relation` gives on `model`: fixed by its kind, how many elements
/// it has and, for a curve in a plane, how many handles it has (a solve moves
/// handles but never adds or drops one).
pub fn row_count(relation: &Relation, model: &BlockMeshModel) -> usize {
    let more = relation.edges.len().saturating_sub(1);
    match relation.kind {
        RelationKind::AlongAxis(_) => 2,
        // The ends level (1), and for a curve in a plane every handle at the start's level.
        RelationKind::ParallelToPlane(_) => 1,
        RelationKind::InPlane(_) => 1 + curve_handle_count(relation, model),
        RelationKind::Perpendicular | RelationKind::FixedLength | RelationKind::FixedRadius => 1,
        RelationKind::Parallel => 3 * more,
        RelationKind::Collinear => 6 * more,
        RelationKind::EqualLength | RelationKind::EqualRadius => more,
        RelationKind::Concentric => 3 * more + 3 * relation.points.len(),
        RelationKind::Coradial => 7 * more,
        RelationKind::Midpoint | RelationKind::Coincident => 3,
        // On one line (3), and the way round: through the point or, flipped, back (1).
        RelationKind::Tangent => 4,
        // Each point's distance from the plane.
        RelationKind::OnPlane => relation.points.len(),
        RelationKind::Distance | RelationKind::DistanceAlong(_) | RelationKind::Angle => 1,
        RelationKind::LengthRatio => more,
        RelationKind::FixedArea | RelationKind::AreaRatio => 1,
        RelationKind::EqualArea => (relation.points.len() / 4).saturating_sub(1),
        // A pair of points: 4 rows; a pair of edges: both ends and the middles.
        RelationKind::SymmetricAboutPlane(_) | RelationKind::SymmetricAboutEdge => {
            if relation.points.is_empty() { 12 } else { 4 }
        }
    }
}

/// How many handles the curve of a relation's first edge has (none for a straight edge).
fn curve_handle_count(relation: &Relation, model: &BlockMeshModel) -> usize {
    relation
        .edges
        .first()
        .and_then(|id| model.edge(*id))
        .map_or(0, |(start, end, shape)| {
            handle_points(start, end, &shape).len()
        })
}

/// A mirror the symmetric relations measure against.
#[derive(Clone, Copy, Debug)]
enum Mirror {
    /// The plane where coordinate `axis` is `at`.
    Plane { axis: crate::vector::Axis, at: f64 },
    /// The line through `origin` along the direction `along` (as the residuals read it).
    Line { origin: DVec3, along: DVec3 },
}

impl Mirror {
    /// The four rows that vanish when `p` and `q` are mirror images: their middle on the
    /// mirror (one row for a plane, three for a line) and the line between them across it
    /// (three rows for a plane, one for a line).
    fn pair_rows(self, p: DVec3, q: DVec3, scale: f64) -> [f64; 4] {
        let middle = (p + q) / 2.0;
        match self {
            Mirror::Plane { axis, at } => {
                let across = (q - p).cross(axis.vector()) / scale;
                [
                    (middle[axis.index()] - at) / scale,
                    across.x,
                    across.y,
                    across.z,
                ]
            }
            Mirror::Line { origin, along } => {
                let off = (middle - origin).cross(along) / scale;
                [off.x, off.y, off.z, (q - p).dot(along) / scale]
            }
        }
    }
}

/// An edge's direction as the residuals read it ([`direction_between`] its ends).
fn edge_direction(at: &impl Positions, id: LineId) -> Option<DVec3> {
    let line = at.model().line(id)?;
    direction_between(at, line.start, line.end)
}

/// The circle of an edge, if it is an arc blockMesh can build.
fn edge_arc(at: &impl Positions, id: LineId) -> Option<ArcGeometry> {
    let (start, end, shape) = at.edge(id)?;
    arc_geometry(start, end, &shape)
}

/// The pieces per quarter circle or spline segment of a face's outline in the coarser of the
/// two area evaluations ([`face_area`]); the finer takes twice as many.
const OUTLINE_SAMPLES: usize = 32;
/// The cells per side of the surface grid that measures a face's bulge in the coarser
/// evaluation; the finer takes twice as many. Flat faces have none, so it can be coarse.
const BULGE_GRID: usize = 16;

/// The length of an edge along its course: the chord of a straight edge, the arc length of
/// an arc (with its rise, for a helix); `None` for other shapes, which the length ratio does
/// not take.
pub fn edge_length(at: &impl Positions, id: LineId) -> Option<f64> {
    let (start, end, shape) = at.edge(id)?;
    match shape.as_ref() {
        LineShape::Straight => Some(start.distance(end)),
        LineShape::ArcThroughPoint(_) | LineShape::ArcAngleAxis { .. } => {
            let arc = arc_geometry(start, end, &shape)?;
            Some((arc.radius * arc.angle_rad).hypot(arc.rise))
        }
        _ => None,
    }
}

/// The side of a face from corner `a` to corner `b`: its edge sampled the way blockMesh
/// evaluates it, the straight line if no edge joins them, or the corner alone for a
/// collapsed side.
fn face_side(at: &impl Positions, a: VertexId, b: VertexId, samples: usize) -> Option<Polyline> {
    let (pa, pb) = (at.point(a)?, at.point(b)?);
    if a == b {
        return Some(Polyline::new(vec![pa]));
    }
    let Some(id) = at.model().find_line_between(a, b) else {
        return Some(Polyline::new(vec![pa, pb]));
    };
    let (start, end, shape) = at.edge(id)?;
    let mut points = sample_line_shape_evenly(start, end, &shape, samples);
    if at.model().line(id)?.start != a {
        points.reverse();
    }
    Some(Polyline::new(points))
}

/// The surface blockMesh spans between the four sides of the face with `corners` (in loop
/// order; a collapsed face repeats a corner).
fn face_patch(at: &impl Positions, corners: &[VertexId], samples: usize) -> Option<CoonsPatch> {
    let [c0, c1, c2, c3] = corners[..] else {
        return None;
    };
    CoonsPatch::new(
        face_side(at, c0, c1, samples)?,
        face_side(at, c1, c2, samples)?,
        face_side(at, c3, c2, samples)?,
        face_side(at, c0, c3, samples)?,
    )
}

/// The vector area of the closed loop through `points` (half the sum of the cross products
/// of neighbours): its length is the area of a flat loop, and of the loop's shadow on its
/// best plane otherwise.
fn loop_vector_area(points: &[DVec3]) -> DVec3 {
    let n = points.len();
    0.5 * (0..n)
        .map(|i| points[i].cross(points[(i + 1) % n]))
        .sum::<DVec3>()
}

/// The outline of the face with `corners`: its sides one after the other, each corner once.
fn face_outline(at: &impl Positions, corners: &[VertexId], samples: usize) -> Option<Vec<DVec3>> {
    let mut outline = Vec::new();
    for i in 0..corners.len() {
        let side = face_side(at, corners[i], corners[(i + 1) % corners.len()], samples)?;
        let points = side.points();
        outline.extend_from_slice(&points[..points.len().saturating_sub(1).max(1)]);
    }
    outline.dedup();
    Some(outline)
}

/// How much more the surface of `patch` is than its outline's shadow, on an `n` × `n` grid
/// (each cell as two triangles): zero for a flat face, the bulge of a twisted one.
fn patch_bulge(patch: &CoonsPatch, n: usize) -> f64 {
    let step = 1.0 / n as f64;
    let rows: Vec<Vec<DVec3>> = (0..=n)
        .map(|j| {
            (0..=n)
                .map(|i| patch.point(i as f64 * step, j as f64 * step))
                .collect()
        })
        .collect();
    let mut surface = 0.0;
    for j in 0..n {
        for i in 0..n {
            let (a, b) = (rows[j][i], rows[j][i + 1]);
            let (c, d) = (rows[j + 1][i + 1], rows[j + 1][i]);
            surface += 0.5 * ((b - a).cross(c - a).length() + (c - a).cross(d - a).length());
        }
    }
    let mut border: Vec<DVec3> = rows[0].clone();
    border.extend((1..=n).map(|j| rows[j][n]));
    border.extend(rows[n][..n].iter().rev());
    border.extend((1..n).rev().map(|j| rows[j][0]));
    surface - loop_vector_area(&border).length()
}

/// The geometric area of the face with `corners` (in loop order; a collapsed face repeats a
/// corner): the surface blockMesh spans between its edges, not the cells the mesh will have.
/// It is the area inside the face's outline (its edges evaluated as blockMesh does), plus
/// the bulge of a face that is not flat (on the Coons patch between the edges). Each part is
/// worked out twice, the second time with every piece halved, and the two combined
/// (Richardson extrapolation): exact for a flat face with straight edges, within about 1e-8
/// for an arc side.
pub fn face_area(at: &impl Positions, corners: &[VertexId]) -> Option<f64> {
    let extrapolated = |coarse: f64, fine: f64| fine + (fine - coarse) / 3.0;
    let outline = |samples| -> Option<f64> {
        Some(loop_vector_area(&face_outline(at, corners, samples)?).length())
    };
    let bulge =
        |samples| -> Option<f64> { Some(patch_bulge(&face_patch(at, corners, samples)?, samples)) };
    let flat = extrapolated(outline(OUTLINE_SAMPLES)?, outline(2 * OUTLINE_SAMPLES)?);
    let extra = extrapolated(bulge(BULGE_GRID)?, bulge(2 * BULGE_GRID)?);
    Some(flat + extra)
}

/// How far the face with `corners` is from a square, as the area relations limit it: its
/// aspect ratio (the mean length of one pair of opposite sides over the other's, the larger
/// on top) and its smallest corner angle in degrees (a collapsed corner left out). Sides are
/// measured as chords.
pub fn face_shape(at: &impl Positions, corners: &[VertexId]) -> Option<(f64, f64)> {
    let [c0, c1, c2, c3] = corners[..] else {
        return None;
    };
    let p = [at.point(c0)?, at.point(c1)?, at.point(c2)?, at.point(c3)?];
    let across_u = 0.5 * (p[0].distance(p[1]) + p[3].distance(p[2]));
    let across_v = 0.5 * (p[0].distance(p[3]) + p[1].distance(p[2]));
    let (long, short) = (across_u.max(across_v), across_u.min(across_v));
    let aspect = if short > 0.0 {
        long / short
    } else {
        f64::INFINITY
    };
    let mut smallest = 180.0_f64;
    for i in 0..4 {
        let corner = p[i];
        let (before, after) = (p[(i + 3) % 4], p[(i + 1) % 4]);
        let (to_before, to_after) = (before - corner, after - corner);
        if to_before.length() == 0.0 || to_after.length() == 0.0 {
            continue;
        }
        smallest = smallest.min(to_before.angle_between(to_after).to_degrees());
    }
    Some((aspect, smallest))
}

/// Why an area relation may not hold its faces as `after` has them: a face stretched past
/// `limits.max_aspect_ratio` or pinched under `limits.min_corner_angle_deg` that is
/// worse off than in `before` (a face drawn past a limit may stay so, or get better).
/// `None` for the other kinds, and when every face is within bounds.
pub fn face_limit_problem(
    relation: &Relation,
    before: &impl Positions,
    after: &impl Positions,
    limits: AreaLimits,
) -> Option<Message<ReportId>> {
    if !relation.kind.takes_faces() {
        return None;
    }
    // A shape must get worse by more than rounding to count.
    const WORSE_BY: f64 = 1e-9;
    relation.points.chunks_exact(4).find_map(|corners| {
        let (aspect, angle) = face_shape(after, corners)?;
        let (aspect_was, angle_was) = face_shape(before, corners).unwrap_or((1.0, 90.0));
        if aspect > limits.max_aspect_ratio && aspect > aspect_was * (1.0 + WORSE_BY) {
            return Some(
                Message::new(report::relations::FACE_TOO_STRETCHED)
                    .with("face", face_text(corners))
                    .with("ratio", text_src::numbers::significant(aspect, 3))
                    .with(
                        "limit",
                        text_src::numbers::significant(limits.max_aspect_ratio, 3),
                    ),
            );
        }
        if angle < limits.min_corner_angle_deg && angle < angle_was - WORSE_BY {
            return Some(
                Message::new(report::relations::FACE_TOO_PINCHED)
                    .with("face", face_text(corners))
                    .with("angle", text_src::numbers::significant(angle, 3))
                    .with(
                        "limit",
                        text_src::numbers::significant(limits.min_corner_angle_deg, 3),
                    ),
            );
        }
        None
    })
}

/// A face's corners as the messages name it: `(1 2 3 4)`.
fn face_text(corners: &[VertexId]) -> String {
    crate::ids::point_list(corners)
}

/// Why the faces of an area relation cannot have it, if they cannot: a face with fewer
/// than three corners, a face named twice, or a side projected onto geometry.
fn face_problem(relation: &Relation, model: &BlockMeshModel) -> Option<Message<ReportId>> {
    if relation.points.len() % 4 != 0 {
        return Some(
            Message::new(report::relations::KIND_TAKES)
                .with("relation", relation.kind.label())
                .with_text("picks", relation.kind.takes()),
        );
    }
    let mut seen: Vec<Vec<VertexId>> = Vec::new();
    for corners in relation.points.chunks(4) {
        let mut distinct = corners.to_vec();
        distinct.sort();
        distinct.dedup();
        if distinct.len() < 3 {
            return Some(
                Message::new(report::relations::FACE_NOT_CLOSED).with("face", face_text(corners)),
            );
        }
        if seen.contains(&distinct) {
            return Some(Message::new(report::relations::FACE_NAMED_TWICE));
        }
        seen.push(distinct);
        for i in 0..4 {
            let (a, b) = (corners[i], corners[(i + 1) % 4]);
            let is_projected = model
                .find_line_between(a, b)
                .and_then(|id| model.line(id))
                .is_some_and(|line| {
                    matches!(
                        line.shape,
                        LineShape::Project(_) | LineShape::ProjectCurve(_)
                    )
                });
            if is_projected {
                return Some(
                    Message::new(report::relations::FACE_PROJECTED)
                        .with("face", face_text(corners)),
                );
            }
        }
    }
    None
}

/// Appends the residuals of `relation` with positions from `at` and lengths divided by
/// `scale`: [`row_count`] rows, each zero when its part of the relation holds.
pub fn push_residuals(relation: &Relation, at: &impl Positions, scale: f64, out: &mut Vec<f64>) {
    let first_row = out.len();
    if compute_residuals(relation, at, scale, out).is_none() {
        out.truncate(first_row);
    }
    let rows = row_count(relation, at.model());
    out.resize(first_row + rows, 1.0);
    debug_assert_eq!(out.len() - first_row, rows, "{:?}", relation.kind);
}

/// The residuals of `relation` as a list (see [`push_residuals`]).
pub fn residuals(relation: &Relation, at: &impl Positions, scale: f64) -> Vec<f64> {
    let mut out = Vec::with_capacity(row_count(relation, at.model()));
    push_residuals(relation, at, scale, &mut out);
    out
}

/// The worst residual of `relation`: 0 when it holds exactly.
pub fn worst_residual(relation: &Relation, at: &impl Positions, scale: f64) -> f64 {
    residuals(relation, at, scale)
        .into_iter()
        .fold(0.0, |worst, r| worst.max(r.abs()))
}

/// True if `relation` holds in `model` (within [`MET_TOLERANCE`]).
pub fn is_met(relation: &Relation, model: &BlockMeshModel, scale: f64) -> bool {
    worst_residual(relation, model, scale) <= MET_TOLERANCE
}

/// The angle between edges `one` and `other` (radians, 0 to π): seen from the point they
/// share, along each edge away from it, as the eye reads it at that corner; between their
/// own directions if they share none. `None` for an edge without length.
pub fn angle_between_edges(at: &impl Positions, one: LineId, other: LineId) -> Option<f64> {
    let model = at.model();
    let leaving = |id: LineId, from: Option<VertexId>| -> Option<DVec3> {
        let line = model.line(id)?;
        let (start, end) = (at.point(line.start)?, at.point(line.end)?);
        let along = if from == Some(line.end) {
            start - end
        } else {
            end - start
        };
        along.try_normalize()
    };
    let shared = {
        let (a, b) = (model.line(one)?, model.line(other)?);
        [a.start, a.end]
            .into_iter()
            .find(|p| *p == b.start || *p == b.end)
    };
    let (a, b) = (leaving(one, shared)?, leaving(other, shared)?);
    Some(a.cross(b).length().atan2(a.dot(b)))
}

/// The rows of each kind; `None` if the geometry cannot be measured (the caller fills in
/// rows of 1).
fn compute_residuals(
    relation: &Relation,
    at: &impl Positions,
    scale: f64,
    out: &mut Vec<f64>,
) -> Option<()> {
    let chord = |id: LineId| -> Option<(DVec3, DVec3)> {
        let (start, end, _) = at.edge(id)?;
        Some((start, end))
    };
    let direction = |id: LineId| edge_direction(at, id);
    let length = |id: LineId| -> Option<f64> {
        let (start, end) = chord(id)?;
        Some(start.distance(end))
    };
    let radius = |id: LineId| edge_arc(at, id).map(|arc| arc.radius);
    let point = |id: VertexId| at.point(id);
    match relation.kind {
        RelationKind::SymmetricAboutPlane(axis) => {
            let mirror = Mirror::Plane {
                axis,
                at: relation.value,
            };
            return symmetric_rows(relation, &relation.edges, mirror, at, scale, out);
        }
        RelationKind::SymmetricAboutEdge => {
            let mirror_edge = *relation.edges.first()?;
            let (origin, _) = chord(mirror_edge)?;
            let mirror = Mirror::Line {
                origin,
                along: direction(mirror_edge)?,
            };
            return symmetric_rows(relation, &relation.edges[1..], mirror, at, scale, out);
        }
        RelationKind::Concentric | RelationKind::Coradial => {
            let reference = edge_arc(at, *relation.edges.first()?)?;
            for id in &relation.edges[1..] {
                let arc = edge_arc(at, *id)?;
                out.extend(((arc.centre - reference.centre) / scale).to_array());
                if relation.kind == RelationKind::Coradial {
                    out.push((arc.radius - reference.radius) / scale);
                    out.extend(arc.axis.cross(reference.axis).to_array());
                }
            }
            for id in &relation.points {
                out.extend(((point(*id)? - reference.centre) / scale).to_array());
            }
            return Some(());
        }
        RelationKind::Tangent => {
            let [one, other] = relation.edges[..] else {
                return None;
            };
            let shared = shared_point(at.model(), one, other)?;
            // The way each edge leaves the shared point: a unit vector along a straight
            // edge or an arc; for a spline the step to its pin, unscaled, so that the
            // residual is the pin's distance off the partner's line and grows straight with
            // it. A solve then puts a pin on the line where it is nearest (a unit vector
            // would swing it round the shared point instead, a little further out).
            let leaving = |id: LineId| -> Option<DVec3> {
                let is_start = at.model().line(id)?.start == shared;
                let (start, end, shape) = at.edge(id)?;
                match end_handle(&shape, is_start) {
                    Some(pin) => {
                        let from = if is_start { start } else { end };
                        Some((interior_points(&shape)?[pin] - from) / scale)
                    }
                    None => end_direction(start, end, &shape, is_start),
                }
            };
            let (first, second) = (leaving(one)?, leaving(other)?);
            out.extend(first.cross(second).to_array());
            // The cross product is zero both ways round; this row is zero only the way
            // asked: leaving in opposite directions (smooth), or flipped, the same one.
            let along = first.dot(second) / first.length().max(f64::MIN_POSITIVE);
            out.push(if relation.is_flipped { -along } else { along }.max(0.0));
            return Some(());
        }
        RelationKind::Distance | RelationKind::DistanceAlong(_) => {
            let a = point(*relation.points.first()?)?;
            let b = point(*relation.points.get(1)?)?;
            let measured = match relation.kind {
                RelationKind::DistanceAlong(axis) => (b - a)[axis.index()],
                _ => a.distance(b),
            };
            out.push((measured - relation.value) / scale);
            return Some(());
        }
        RelationKind::OnPlane => {
            let plane = at
                .model()
                .settings()
                .references
                .iter()
                .find(|r| relation.plane.as_ref() == Some(&r.name) && r.is_plane())?;
            let (origin, normal) = (plane.origin(), plane.direction());
            for id in &relation.points {
                out.push((point(*id)? - origin).dot(normal) / scale);
            }
            return Some(());
        }
        RelationKind::FixedArea | RelationKind::EqualArea | RelationKind::AreaRatio => {
            // Areas are divided by the model's size squared, like lengths by its size.
            let faces: Vec<&[VertexId]> = relation.points.chunks(4).collect();
            let area = |corners: &[VertexId]| face_area(at, corners);
            let square = scale * scale;
            match relation.kind {
                RelationKind::FixedArea => {
                    out.push((area(faces.first()?)? - relation.value) / square)
                }
                RelationKind::AreaRatio => {
                    let (reference, follower) = (area(faces.first()?)?, area(faces.get(1)?)?);
                    out.push((follower - relation.value * reference) / square);
                }
                _ => {
                    let reference = area(faces.first()?)?;
                    for corners in &faces[1..] {
                        out.push((area(corners)? - reference) / square);
                    }
                }
            }
            return Some(());
        }
        RelationKind::Midpoint | RelationKind::Coincident => {
            let p = point(*relation.points.first()?)?;
            let edge = *relation.edges.first()?;
            let (start, end, shape) = at.edge(edge)?;
            let rows = match (relation.kind, arc_geometry(start, end, &shape)) {
                (RelationKind::Midpoint, Some(arc)) => (p - arc.point_at(start, 0.5)) / scale,
                (RelationKind::Midpoint, None) => (p - (start + end) / 2.0) / scale,
                (_, Some(arc)) => DVec3::new(
                    ((p - arc.centre).length() - arc.radius) / scale,
                    (p - arc.centre).dot(arc.axis) / scale,
                    0.0,
                ),
                (_, None) => (p - start).cross(direction(edge)?) / scale,
            };
            out.extend(rows.to_array());
            return Some(());
        }
        _ => {}
    }
    let first = *relation.edges.first()?;
    let others = &relation.edges[1..];
    match relation.kind {
        RelationKind::AlongAxis(axis) => {
            let u = direction(first)?;
            out.extend((0..3).filter(|i| *i != axis.index()).map(|i| u[i]));
        }
        RelationKind::ParallelToPlane(normal) => out.push(direction(first)?[normal.index()]),
        RelationKind::InPlane(normal) => {
            out.push(direction(first)?[normal.index()]);
            // A curve lies in the plane only if its handles (arc point, spline points) do
            // too: each sits at the level of the edge's start.
            let (start, end, shape) = at.edge(first)?;
            let level = start[normal.index()];
            for handle in handle_points(start, end, &shape) {
                out.push((handle[normal.index()] - level) / scale);
            }
        }
        RelationKind::Parallel => {
            let reference = direction(first)?;
            for id in others {
                out.extend(direction(*id)?.cross(reference).to_array());
            }
        }
        RelationKind::Perpendicular => {
            let other = direction(*others.first()?)?;
            out.push(direction(first)?.dot(other));
        }
        RelationKind::Collinear => {
            let reference = direction(first)?;
            let (origin, _) = chord(first)?;
            for id in others {
                out.extend(direction(*id)?.cross(reference).to_array());
                let (start, _) = chord(*id)?;
                out.extend(((start - origin).cross(reference) / scale).to_array());
            }
        }
        RelationKind::EqualLength => {
            let reference = length(first)?;
            for id in others {
                out.push((length(*id)? - reference) / scale);
            }
        }
        RelationKind::EqualRadius => {
            let reference = radius(first)?;
            for id in others {
                out.push((radius(*id)? - reference) / scale);
            }
        }
        RelationKind::FixedLength => out.push((length(first)? - relation.value) / scale),
        RelationKind::Angle => {
            out.push(angle_between_edges(at, first, *relation.edges.get(1)?)? - relation.value);
        }
        RelationKind::FixedRadius => out.push((radius(first)? - relation.value) / scale),
        RelationKind::LengthRatio => {
            let reference = edge_length(at, first)?;
            for id in others {
                out.push((edge_length(at, *id)? - relation.value * reference) / scale);
            }
        }
        RelationKind::FixedArea
        | RelationKind::EqualArea
        | RelationKind::AreaRatio
        | RelationKind::Concentric
        | RelationKind::Coradial
        | RelationKind::Midpoint
        | RelationKind::Coincident
        | RelationKind::SymmetricAboutPlane(_)
        | RelationKind::SymmetricAboutEdge
        | RelationKind::Tangent
        | RelationKind::OnPlane
        | RelationKind::Distance
        | RelationKind::DistanceAlong(_) => unreachable!("answered above"),
    }
    Some(())
}

/// The rows of a symmetric relation: its two points, or the two `pair` edges (both ends,
/// start with start or, flipped, start with end; then the middles of two arcs; two
/// straight edges' middles follow from their ends, so their four rows are zeros).
fn symmetric_rows(
    relation: &Relation,
    pair: &[LineId],
    mirror: Mirror,
    at: &impl Positions,
    scale: f64,
    out: &mut Vec<f64>,
) -> Option<()> {
    if let [p, q] = relation.points[..] {
        out.extend(mirror.pair_rows(at.point(p)?, at.point(q)?, scale));
        return Some(());
    }
    let [one, other] = pair[..] else {
        return None;
    };
    let (s1, t1, shape1) = at.edge(one)?;
    let (s2, t2, shape2) = at.edge(other)?;
    let (partner_of_s1, partner_of_t1) = if relation.is_flipped {
        (t2, s2)
    } else {
        (s2, t2)
    };
    out.extend(mirror.pair_rows(s1, partner_of_s1, scale));
    out.extend(mirror.pair_rows(t1, partner_of_t1, scale));
    match (arc_geometry(s1, t1, &shape1), arc_geometry(s2, t2, &shape2)) {
        (Some(a), Some(b)) => {
            out.extend(mirror.pair_rows(a.point_at(s1, 0.5), b.point_at(s2, 0.5), scale))
        }
        _ => out.extend([0.0; 4]),
    }
    Some(())
}

/// `relation` held the way that is nearer to `model` as it is (of the two a flippable kind
/// has), so adding it moves as little as it can; other kinds come back unchanged.
pub fn with_nearer_way(relation: Relation, model: &BlockMeshModel) -> Relation {
    let Some(flipped) = relation.flipped() else {
        return relation;
    };
    let scale = model_scale(model);
    let off = |r: &Relation| {
        residuals(r, model, scale)
            .iter()
            .map(|v| v * v)
            .sum::<f64>()
    };
    if off(&flipped) < off(&relation) {
        flipped
    } else {
        relation
    }
}

/// The one point two lines share; `None` if they share none, or both (a line twice).
pub fn shared_point(model: &BlockMeshModel, one: LineId, other: LineId) -> Option<VertexId> {
    let (a, b) = (model.line(one)?, model.line(other)?);
    let shared: Vec<VertexId> = [a.start, a.end]
        .into_iter()
        .filter(|p| *p == b.start || *p == b.end)
        .collect();
    match shared[..] {
        [point] => Some(point),
        _ => None,
    }
}

/// Why `relation` makes no sense for `model` as it is, in words; `None` if it fits.
///
/// It must name existing, distinct elements, as many as its kind takes, of the shapes it
/// takes (lengths for straight edges, radii for arcs; the direction relations take any edge
/// and look at its chord), with a sensible value.
pub fn fit_problem(relation: &Relation, model: &BlockMeshModel) -> Option<Message<ReportId>> {
    if let Some(id) = relation.edges.iter().find(|id| model.line(**id).is_none()) {
        return Some(Message::new(report::relations::EDGE_MISSING).with("edge", id));
    }
    if let Some(id) = relation
        .points
        .iter()
        .find(|id| model.vertex(**id).is_none())
    {
        return Some(Message::new(report::edit::POINT_MISSING).with("point", id));
    }
    let mut edges = relation.edges.clone();
    edges.sort();
    edges.dedup();
    let mut points = relation.points.clone();
    points.sort();
    points.dedup();
    // Faces share corners and a collapsed face repeats one; they are checked as faces.
    let are_points_twice = points.len() != relation.points.len() && !relation.kind.takes_faces();
    if edges.len() != relation.edges.len() || are_points_twice {
        return Some(Message::new(report::relations::NAMED_TWICE));
    }
    if relation.kind.takes_faces()
        && let Some(problem) = face_problem(relation, model)
    {
        return Some(problem);
    }
    let (n_edges, n_points) = (relation.edges.len(), relation.points.len());
    let wanted = match relation.kind {
        RelationKind::AlongAxis(_)
        | RelationKind::ParallelToPlane(_)
        | RelationKind::InPlane(_)
        | RelationKind::FixedLength
        | RelationKind::FixedRadius => (n_edges == 1 && n_points == 0).then_some(()),
        RelationKind::Perpendicular | RelationKind::Tangent => {
            (n_edges == 2 && n_points == 0).then_some(())
        }
        RelationKind::Parallel
        | RelationKind::Collinear
        | RelationKind::EqualLength
        | RelationKind::EqualRadius
        | RelationKind::Coradial => (n_edges >= 2 && n_points == 0).then_some(()),
        RelationKind::Concentric => {
            (n_edges >= 1 && n_points <= 1 && n_edges + n_points >= 2).then_some(())
        }
        RelationKind::Midpoint | RelationKind::Coincident => {
            (n_edges == 1 && n_points == 1).then_some(())
        }
        RelationKind::SymmetricAboutPlane(_) => {
            matches!((n_edges, n_points), (0, 2) | (2, 0)).then_some(())
        }
        RelationKind::SymmetricAboutEdge => {
            matches!((n_edges, n_points), (1, 2) | (3, 0)).then_some(())
        }
        RelationKind::OnPlane => (n_edges == 0 && n_points >= 1).then_some(()),
        RelationKind::Distance | RelationKind::DistanceAlong(_) => {
            (n_edges == 0 && n_points == 2).then_some(())
        }
        RelationKind::Angle => (n_edges == 2 && n_points == 0).then_some(()),
        RelationKind::LengthRatio => (n_edges >= 2 && n_points == 0).then_some(()),
        RelationKind::FixedArea => (n_edges == 0 && n_points == 4).then_some(()),
        RelationKind::AreaRatio => (n_edges == 0 && n_points == 8).then_some(()),
        RelationKind::EqualArea => {
            (n_edges == 0 && n_points >= 8 && n_points % 4 == 0).then_some(())
        }
    };
    if relation.kind == RelationKind::OnPlane {
        let has_plane = model
            .settings()
            .references
            .iter()
            .any(|r| relation.plane.as_ref() == Some(&r.name) && r.is_plane());
        if !has_plane {
            return Some(
                Message::new(report::relations::PLANE_MISSING)
                    .with("plane", relation.plane.clone().unwrap_or_default()),
            );
        }
    }
    if wanted.is_none() {
        return Some(
            Message::new(report::relations::KIND_TAKES)
                .with("relation", relation.kind.label())
                .with_text("picks", relation.kind.takes()),
        );
    }
    let class_of = |id: &LineId| model.line(*id).map(|line| ShapeClass::of(&line.shape));
    let needed = match relation.kind {
        RelationKind::EqualLength | RelationKind::FixedLength => Some(ShapeClass::Straight),
        RelationKind::EqualRadius
        | RelationKind::FixedRadius
        | RelationKind::Concentric
        | RelationKind::Coradial => Some(ShapeClass::Arc),
        _ => None,
    };
    if let Some(needed) = needed
        && relation.edges.iter().any(|id| class_of(id) != Some(needed))
    {
        return Some(match needed {
            ShapeClass::Arc => Message::new(report::relations::FOR_ARCS),
            _ => Message::new(report::relations::FOR_STRAIGHT),
        });
    }
    if matches!(relation.kind, RelationKind::InPlane(_)) {
        let is_curve = |id: &LineId| {
            model.line(*id).is_some_and(|line| {
                ShapeClass::of(&line.shape) != ShapeClass::Straight
                    && !matches!(
                        line.shape,
                        LineShape::Project(_) | LineShape::ProjectCurve(_)
                    )
            })
        };
        if !relation.edges.iter().all(is_curve) {
            return Some(Message::new(report::relations::FOR_CURVES));
        }
    }
    let on_curves = match relation.kind {
        RelationKind::Midpoint | RelationKind::Coincident | RelationKind::LengthRatio => {
            &relation.edges[..]
        }
        RelationKind::SymmetricAboutPlane(_) => &relation.edges[..],
        RelationKind::SymmetricAboutEdge => &relation.edges[1..],
        _ => &[],
    };
    if on_curves
        .iter()
        .any(|id| class_of(id) == Some(ShapeClass::OtherCurve))
    {
        return Some(Message::new(report::relations::FOR_STRAIGHT_AND_ARCS));
    }
    if let [one, other] = on_curves
        && class_of(one) != class_of(other)
    {
        return Some(Message::new(report::relations::CANNOT_MIRROR_ARC));
    }
    if matches!(
        relation.kind,
        RelationKind::Midpoint | RelationKind::Coincident
    ) && relation
        .points
        .iter()
        .any(|p| relation.touches_point_through_edges(model, *p))
    {
        return Some(Message::new(report::relations::POINT_IS_EDGE_END));
    }
    if relation.kind == RelationKind::Tangent {
        let [one, other] = relation.edges[..] else {
            return Some(Message::new(report::relations::TANGENT_TWO_EDGES));
        };
        if shared_point(model, one, other).is_none() {
            return Some(Message::new(report::relations::EDGES_SHARE_NO_POINT));
        }
        let shape = |id: LineId| model.line(id).map(|line| &line.shape);
        let is_projected = |id: LineId| {
            matches!(
                shape(id),
                Some(LineShape::Project(_) | LineShape::ProjectCurve(_))
            )
        };
        if is_projected(one) || is_projected(other) {
            return Some(Message::new(report::relations::PROJECTED_EDGE));
        }
        if class_of(&one) == Some(ShapeClass::Straight)
            && class_of(&other) == Some(ShapeClass::Straight)
        {
            return Some(Message::new(report::relations::STRAIGHT_TANGENT_COLLINEAR));
        }
    }
    let is_value_sensible = match relation.kind {
        RelationKind::SymmetricAboutPlane(_) | RelationKind::DistanceAlong(_) => {
            relation.value.is_finite()
        }
        RelationKind::Angle => {
            relation.value.is_finite()
                && relation.value > 0.0
                && relation.value <= std::f64::consts::PI
        }
        kind if kind.has_value() => relation.value.is_finite() && relation.value > 0.0,
        _ => true,
    };
    if !is_value_sensible {
        return Some(Message::new(report::relations::VALUE_NOT_POSITIVE));
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Line, ModelCommand, Vertex};

    /// Points at `positions` and edges between them as `lines` gives them (start, end,
    /// shape); the point ids in order.
    fn model_with_edges(
        positions: &[DVec3],
        lines: &[(usize, usize, LineShape)],
    ) -> (BlockMeshModel, Vec<VertexId>) {
        let mut model = BlockMeshModel::new();
        let mut commands = Vec::new();
        let mut points = Vec::new();
        for position in positions {
            let id = model.allocate_vertex_id();
            points.push(id);
            commands.push(ModelCommand::add_vertex(id, Vertex::at(*position)));
        }
        for (start, end, shape) in lines {
            let id = model.allocate_line_id();
            commands.push(ModelCommand::add_line(
                id,
                Line {
                    start: points[*start],
                    end: points[*end],
                    shape: shape.clone(),
                },
            ));
        }
        crate::History::new()
            .execute(&mut model, "test", commands)
            .unwrap();
        (model, points)
    }

    #[test]
    fn flat_faces_with_straight_edges_have_their_exact_area() {
        let (model, p) = model_with_edges(
            &[
                DVec3::ZERO,
                DVec3::new(2.0, 0.0, 0.0),
                DVec3::new(2.0, 3.0, 0.0),
                DVec3::new(0.0, 3.0, 0.0),
            ],
            &[],
        );
        let area = face_area(&model, &[p[0], p[1], p[2], p[3]]).unwrap();
        assert!((area - 6.0).abs() < 1e-12, "{area}");
        // A trapezium, sides 4 and 2 apart by 3: 9; the corner order around either way.
        let (model, p) = model_with_edges(
            &[
                DVec3::ZERO,
                DVec3::new(4.0, 0.0, 0.0),
                DVec3::new(3.0, 3.0, 0.0),
                DVec3::new(1.0, 3.0, 0.0),
            ],
            &[],
        );
        assert!((face_area(&model, &[p[0], p[1], p[2], p[3]]).unwrap() - 9.0).abs() < 1e-12);
        assert!((face_area(&model, &[p[3], p[2], p[1], p[0]]).unwrap() - 9.0).abs() < 1e-12);
    }

    #[test]
    fn a_quarter_disc_with_an_arc_side_is_within_a_hundred_millionth() {
        // Corners O, A, B and O again (collapsed): two straight radii and the arc A to B.
        let middle = DVec3::new(0.5_f64.sqrt(), 0.5_f64.sqrt(), 0.0);
        let (model, p) = model_with_edges(
            &[DVec3::ZERO, DVec3::X, DVec3::Y],
            &[(1, 2, LineShape::ArcThroughPoint(middle))],
        );
        let area = face_area(&model, &[p[0], p[1], p[2], p[0]]).unwrap();
        let exact = std::f64::consts::FRAC_PI_4;
        assert!(
            ((area - exact) / exact).abs() < 3e-8,
            "{area} against {exact}"
        );
        // The arc the other way round (its line from B to A) gives the same.
        let (model, p) = model_with_edges(
            &[DVec3::ZERO, DVec3::X, DVec3::Y],
            &[(2, 1, LineShape::ArcThroughPoint(middle))],
        );
        let area = face_area(&model, &[p[0], p[1], p[2], p[0]]).unwrap();
        assert!(((area - exact) / exact).abs() < 3e-8, "{area}");
    }

    #[test]
    fn a_twisted_face_is_measured_on_its_curved_surface() {
        // The bilinear surface z = u v over the unit square: area 1.2807892718...
        let (model, p) = model_with_edges(
            &[DVec3::ZERO, DVec3::X, DVec3::new(1.0, 1.0, 1.0), DVec3::Y],
            &[],
        );
        let area = face_area(&model, &[p[0], p[1], p[2], p[3]]).unwrap();
        assert!((area - 1.280_789_271_8).abs() < 1e-6, "{area}");
    }

    #[test]
    fn edge_lengths_follow_the_course_and_shapes_measure_distortion() {
        let middle = DVec3::new(0.5_f64.sqrt(), 0.5_f64.sqrt(), 0.0);
        let (model, _) = model_with_edges(
            &[DVec3::X, DVec3::Y, DVec3::ZERO],
            &[
                (0, 1, LineShape::ArcThroughPoint(middle)),
                (2, 0, LineShape::Straight),
                (2, 1, LineShape::Spline(vec![DVec3::new(0.0, 0.5, 0.1)])),
            ],
        );
        let lines: Vec<LineId> = model.iter_lines().map(|(id, _)| id).collect();
        let arc = edge_length(&model, lines[0]).unwrap();
        assert!((arc - std::f64::consts::FRAC_PI_2).abs() < 1e-12, "{arc}");
        assert_eq!(edge_length(&model, lines[1]), Some(1.0));
        assert_eq!(
            edge_length(&model, lines[2]),
            None,
            "a spline is not measured"
        );

        let (model, p) = model_with_edges(
            &[
                DVec3::ZERO,
                DVec3::new(1000.0, 0.0, 0.0),
                DVec3::new(1000.0, 0.001, 0.0),
                DVec3::new(0.0, 0.001, 0.0),
            ],
            &[],
        );
        let (aspect, angle) = face_shape(&model, &[p[0], p[1], p[2], p[3]]).unwrap();
        assert!((aspect - 1.0e6).abs() < 1e-3, "{aspect}");
        assert!((angle - 90.0).abs() < 1e-9);
        let (model, p) = model_with_edges(
            &[
                DVec3::ZERO,
                DVec3::X,
                DVec3::new(1.1, 0.1, 0.0),
                DVec3::new(0.1, 0.1, 0.0),
            ],
            &[],
        );
        let (_, angle) = face_shape(&model, &[p[0], p[1], p[2], p[3]]).unwrap();
        assert!((angle - 45.0).abs() < 1e-9, "{angle}");
    }

    /// Points at `positions` and straight lines between consecutive pairs.
    fn model_with_lines(positions: &[DVec3]) -> (BlockMeshModel, Vec<LineId>) {
        let mut model = BlockMeshModel::new();
        let mut commands = Vec::new();
        let mut points = Vec::new();
        for position in positions {
            let id = model.allocate_vertex_id();
            points.push(id);
            commands.push(ModelCommand::add_vertex(id, Vertex::at(*position)));
        }
        let mut lines = Vec::new();
        for pair in points.chunks(2) {
            let id = model.allocate_line_id();
            lines.push(id);
            commands.push(ModelCommand::add_line(
                id,
                Line {
                    start: pair[0],
                    end: pair[1],
                    shape: LineShape::Straight,
                },
            ));
        }
        crate::History::new()
            .execute(&mut model, "test", commands)
            .unwrap();
        (model, lines)
    }

    #[test]
    fn direction_relations_read_the_chord() {
        let (model, lines) = model_with_lines(&[
            DVec3::ZERO,
            DVec3::X,
            DVec3::Y,
            DVec3::new(2.0, 1.0, 0.0),
            DVec3::Z,
            DVec3::new(0.0, 1.0, 1.0),
        ]);
        let scale = model_scale(&model);
        let along_x = Relation::new(
            RelationKind::AlongAxis(crate::Axis::X),
            vec![lines[0]],
            vec![],
        );
        assert!(is_met(&along_x, &model, scale));
        let parallel = Relation::new(RelationKind::Parallel, vec![lines[0], lines[1]], vec![]);
        assert!(is_met(&parallel, &model, scale));
        let perpendicular = Relation::new(
            RelationKind::Perpendicular,
            vec![lines[0], lines[2]],
            vec![],
        );
        assert!(is_met(&perpendicular, &model, scale));
        let collinear = Relation::new(RelationKind::Collinear, vec![lines[0], lines[1]], vec![]);
        assert!(
            !is_met(&collinear, &model, scale),
            "parallel, but a step apart"
        );
        assert_eq!(row_count(&collinear, &model), 6);
        let equal = Relation::new(RelationKind::EqualLength, vec![lines[0], lines[1]], vec![]);
        assert!((worst_residual(&equal, &model, scale) - 1.0 / scale).abs() < 1e-12);
    }

    #[test]
    fn points_on_and_off_arcs_and_symmetric_pairs() {
        // A half circle of radius 1 about the origin, from +X to -X through +Y, and two
        // loose points.
        let (mut model, lines) = model_with_lines(&[DVec3::X, -DVec3::X]);
        let mut arc = model.line(lines[0]).unwrap().clone();
        arc.shape = LineShape::ArcThroughPoint(DVec3::Y);
        let (on, off) = (model.allocate_vertex_id(), model.allocate_vertex_id());
        crate::History::new()
            .execute(
                &mut model,
                "test",
                vec![
                    ModelCommand::set_line(lines[0], arc),
                    ModelCommand::add_vertex(on, Vertex::at(DVec3::new(0.6, -0.8, 0.0))),
                    ModelCommand::add_vertex(off, Vertex::at(DVec3::new(-0.6, 0.0, 0.0))),
                ],
            )
            .unwrap();
        let scale = model_scale(&model);
        let coincident = |p| Relation::new(RelationKind::Coincident, vec![lines[0]], vec![p]);
        assert!(
            is_met(&coincident(on), &model, scale),
            "on the circle, not the arc"
        );
        assert!(!is_met(&coincident(off), &model, scale));
        let midpoint = Relation::new(RelationKind::Midpoint, vec![lines[0]], vec![on]);
        assert!(!is_met(&midpoint, &model, scale), "the arc's middle is +Y");
        let mirrored = Relation::new(
            RelationKind::SymmetricAboutPlane(crate::Axis::X),
            vec![],
            vec![on, off],
        );
        assert!(!is_met(&mirrored, &model, scale));
        assert!(
            !is_met(&mirrored.with_value(0.0), &model, scale),
            "y differs"
        );
        let centred = Relation::new(RelationKind::Concentric, vec![lines[0]], vec![on]);
        assert_eq!(row_count(&centred, &model), 3);
        assert_eq!(fit_problem(&centred, &model), None);
    }

    #[test]
    fn relations_that_do_not_fit_say_why() {
        let (model, lines) = model_with_lines(&[DVec3::ZERO, DVec3::X, DVec3::Y, DVec3::Z]);
        let radius = Relation::new(RelationKind::EqualRadius, lines.clone(), vec![]);
        assert!(
            fit_problem(&radius, &model)
                .unwrap()
                .to_string()
                .contains("arcs")
        );
        let lonely = Relation::new(RelationKind::Parallel, vec![lines[0]], vec![]);
        assert!(fit_problem(&lonely, &model).is_some());
        let fixed = Relation::new(RelationKind::FixedLength, vec![lines[0]], vec![]);
        assert!(
            fit_problem(&fixed, &model)
                .unwrap()
                .to_string()
                .contains("above 0")
        );
        assert_eq!(fit_problem(&fixed.with_value(1.0), &model), None);
        let twice = Relation::new(RelationKind::Parallel, vec![lines[0], lines[0]], vec![]);
        assert!(
            fit_problem(&twice, &model)
                .unwrap()
                .to_string()
                .contains("twice")
        );
        let apart = Relation::new(RelationKind::Tangent, vec![lines[0], lines[1]], vec![]);
        assert!(
            fit_problem(&apart, &model)
                .unwrap()
                .to_string()
                .contains("share")
        );
    }

    #[test]
    fn tangent_reads_the_way_both_edges_leave_their_shared_point() {
        // A half circle from +X to -X through +Y leaves +X going up; a straight edge from +X
        // straight down leaves it going down: the same line, so tangent (a smooth corner).
        let mut model = BlockMeshModel::new();
        let ids: Vec<VertexId> = (0..3).map(|_| model.allocate_vertex_id()).collect();
        let (arc, tail) = (model.allocate_line_id(), model.allocate_line_id());
        let at = [DVec3::X, -DVec3::X, DVec3::new(1.0, -1.0, 0.0)];
        let mut commands: Vec<ModelCommand> = ids
            .iter()
            .zip(at)
            .map(|(id, p)| ModelCommand::add_vertex(*id, Vertex::at(p)))
            .collect();
        let straight = |start, end| Line {
            start,
            end,
            shape: LineShape::Straight,
        };
        commands.push(ModelCommand::add_line(arc, straight(ids[0], ids[1])));
        commands.push(ModelCommand::add_line(tail, straight(ids[2], ids[0])));
        crate::History::new()
            .execute(&mut model, "test", commands)
            .unwrap();
        let tangent = Relation::new(RelationKind::Tangent, vec![arc, tail], vec![]);
        assert_eq!(shared_point(&model, arc, tail), Some(ids[0]));
        assert!(
            fit_problem(&tangent, &model)
                .unwrap()
                .to_string()
                .contains("straight"),
            "two straight edges have nothing to be tangent to"
        );
        let mut curved = model.line(arc).unwrap().clone();
        curved.shape = LineShape::ArcThroughPoint(DVec3::Y);
        crate::History::new()
            .execute(
                &mut model,
                "test",
                vec![ModelCommand::set_line(arc, curved.clone())],
            )
            .unwrap();
        let scale = model_scale(&model);
        assert_eq!(fit_problem(&tangent, &model), None);
        assert_eq!(row_count(&tangent, &model), 4);
        assert!(is_met(&tangent, &model, scale), "a smooth corner");
        let cusp = tangent.flipped().unwrap();
        assert!(
            !is_met(&cusp, &model, scale),
            "flipped it wants both edges leaving the same way"
        );
        assert_eq!(
            with_nearer_way(cusp, &model),
            tangent,
            "added, it takes the way the model already has"
        );
        // A spline that leaves +X sideways is not; one whose first point is above it is.
        curved.shape = LineShape::Spline(vec![DVec3::new(1.5, 0.5, 0.0), DVec3::Y]);
        crate::History::new()
            .execute(
                &mut model,
                "test",
                vec![ModelCommand::set_line(arc, curved.clone())],
            )
            .unwrap();
        assert!(!is_met(&tangent, &model, scale));
        curved.shape = LineShape::Spline(vec![DVec3::new(1.0, 0.5, 0.0), DVec3::Y]);
        crate::History::new()
            .execute(
                &mut model,
                "test",
                vec![ModelCommand::set_line(arc, curved.clone())],
            )
            .unwrap();
        assert!(is_met(&tangent, &model, scale), "the pin is on the line");
        // The pin below the point instead: the spline folds back along the tail.
        curved.shape = LineShape::Spline(vec![DVec3::new(1.0, -0.5, 0.0), DVec3::Y]);
        crate::History::new()
            .execute(
                &mut model,
                "test",
                vec![ModelCommand::set_line(arc, curved)],
            )
            .unwrap();
        assert!(!is_met(&tangent, &model, scale), "on the line, but a cusp");
        assert!(is_met(&tangent.flipped().unwrap(), &model, scale));
    }
}
