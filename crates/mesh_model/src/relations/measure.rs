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

mod faces;
mod fit;
mod rows;

use std::borrow::Cow;

use glam::DVec3;

pub use self::faces::{face_area, face_limit_problem, face_shape};
pub use self::fit::fit_problem;
use self::rows::{Rows, plane_of};
use super::{MET_TOLERANCE, Relation, RelationKind};
use crate::curve::{ArcGeometry, arc_geometry, handle_points};
use crate::element::LineShape;
use crate::ids::{LineId, VertexId};
use crate::model::BlockMeshModel;
use crate::model_scale;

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

/// Appends the residuals of `relation` with positions from `at` and lengths divided by
/// `scale`: [`row_count`] rows, each zero when its part of the relation holds.
pub fn push_residuals(relation: &Relation, at: &impl Positions, scale: f64, out: &mut Vec<f64>) {
    let first_row = out.len();
    let mut rows = Rows {
        relation,
        at,
        scale,
        out,
    };
    if rows.fill().is_none() {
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::relations::measure::faces::has_no_bulge;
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
    fn the_area_has_no_jump_where_a_face_starts_to_bulge() {
        let area = |lift: f64| {
            let corners = [
                DVec3::ZERO,
                DVec3::X * 2.0,
                DVec3::new(2.0, 1.0, 0.0),
                DVec3::new(0.0, 1.0, lift),
            ];
            let (model, points) = model_with_edges(&corners, &[]);
            let has_bulge = !has_no_bulge(&model, &points);
            (face_area(&model, &points).unwrap(), has_bulge)
        };
        assert_eq!(area(0.0), (2.0, false));
        let (just_flat, just_bent) = (area(3.0e-7), area(3.0e-6));
        assert!(!just_flat.1 && just_bent.1);
        assert!((just_flat.0 - 2.0).abs() < 1e-12 && (just_bent.0 - 2.0).abs() < 1e-10);
        assert!(area(0.5).0 > 2.05);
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
