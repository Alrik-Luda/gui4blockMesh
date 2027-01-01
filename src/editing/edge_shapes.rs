//! Edge shapes: turning edges into arcs, splines, poly-lines, B-splines and
//! projections, and shaping them by their interior points.
//!
//! A shape is stored on the line, seen from the line's start; the GUI sees an edge from
//! whichever end it likes, so shapes are turned round with [`oriented`] when needed. Arcs
//! are made through a point by default: a quarter circle bulging away from the blocks that
//! use the edge (or to the side given), which the interior handle then drags into place.
//! A spline takes over a curve by points spread evenly along it, so the shape does not jump.
//! Shapes are copied to the matching edges of a block (the other edges of its direction)
//! through the faces they share, scaled with the chord, so concentric arcs stay concentric.

use std::collections::BTreeSet;

use glam::{DMat3, DVec3};

use super::transform::{PointMap, commands_to_transform};
use crate::selection::ControlPoint;
use mesh_model::{
    BlockMeshModel, HEX_EDGE_CORNERS, HEX_FACE_CORNERS, LineShape, ModelCommand, VertexId,
    arc_geometry, hex_face_loops, loop_normal, points_along, with_interior_points,
};
pub use mesh_model::{handle_points, interior_points, with_handle_moved};
use text_src::{Message, ReportId, labels, report};

/// `tan(22.5°)`: the sagitta of a quarter circle is half the chord times this.
const QUARTER_ARC_SAGITTA_SHARE: f64 = 0.414_213_562_373_095;

/// The kinds of shape offered, as the menus and the edge editor name them.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ShapeKind {
    /// `line` (no entry).
    #[default]
    Straight,
    /// `arc`, through a point or by angle and axis.
    Arc,
    /// `spline`: a smooth curve through the points.
    Spline,
    /// `polyLine`: straight pieces through the points.
    PolyLine,
    /// `BSpline`: a smooth curve near the points.
    BSpline,
    /// `project`: onto a surface, or the intersection of two.
    Project,
    /// `projectCurve`: onto a curve geometry.
    ProjectCurve,
}

impl ShapeKind {
    /// All kinds, in the order of the dropdown.
    pub const ALL: [ShapeKind; 7] = [
        ShapeKind::Straight,
        ShapeKind::Arc,
        ShapeKind::Spline,
        ShapeKind::PolyLine,
        ShapeKind::BSpline,
        ShapeKind::Project,
        ShapeKind::ProjectCurve,
    ];

    /// The kind of `shape`.
    pub fn of(shape: &LineShape) -> Self {
        match shape {
            LineShape::Straight => ShapeKind::Straight,
            LineShape::ArcThroughPoint(_) | LineShape::ArcAngleAxis { .. } => ShapeKind::Arc,
            LineShape::Spline(_) => ShapeKind::Spline,
            LineShape::PolyLine(_) => ShapeKind::PolyLine,
            LineShape::BSpline(_) => ShapeKind::BSpline,
            LineShape::Project(_) => ShapeKind::Project,
            LineShape::ProjectCurve(_) => ShapeKind::ProjectCurve,
        }
    }

    /// The name shown.
    pub fn label(self) -> &'static str {
        match self {
            ShapeKind::Straight => text_src::label(labels::shapes::STRAIGHT),
            ShapeKind::Arc => text_src::label(labels::shapes::ARC),
            ShapeKind::Spline => text_src::label(labels::shapes::SPLINE),
            ShapeKind::PolyLine => text_src::label(labels::shapes::POLY_LINE),
            ShapeKind::BSpline => text_src::label(labels::shapes::B_SPLINE),
            ShapeKind::Project => text_src::label(labels::shapes::PROJECTED_ONTO_SURFACE),
            ShapeKind::ProjectCurve => text_src::label(labels::shapes::PROJECTED_ONTO_CURVE),
        }
    }

    /// True for the kinds made of interior points.
    pub fn has_points(self) -> bool {
        matches!(
            self,
            ShapeKind::Spline | ShapeKind::PolyLine | ShapeKind::BSpline
        )
    }
}

/// A shape of `kind` (one of the point kinds) through `points`; straight when there are none
/// (blockMesh needs at least one interior point).
pub fn with_points(kind: ShapeKind, points: Vec<DVec3>) -> LineShape {
    if points.is_empty() {
        return LineShape::Straight;
    }
    match kind {
        ShapeKind::PolyLine => LineShape::PolyLine(points),
        ShapeKind::BSpline => LineShape::BSpline(points),
        _ => LineShape::Spline(points),
    }
}

/// `shape` seen from the other end when `is_reversed`: the interior points in reverse, an
/// angle-and-axis arc about the opposite axis.
pub fn oriented(shape: &LineShape, is_reversed: bool) -> LineShape {
    if !is_reversed {
        return shape.clone();
    }
    match shape {
        LineShape::ArcAngleAxis { angle_deg, axis } => LineShape::ArcAngleAxis {
            angle_deg: *angle_deg,
            axis: -*axis,
        },
        LineShape::Spline(points) => LineShape::Spline(points.iter().rev().copied().collect()),
        LineShape::PolyLine(points) => LineShape::PolyLine(points.iter().rev().copied().collect()),
        LineShape::BSpline(points) => LineShape::BSpline(points.iter().rev().copied().collect()),
        other => other.clone(),
    }
}

/// `shape` (a point kind) with a new point before interior point `at` (`at` = the count
/// puts it before the end), halfway between its neighbours on the curve.
pub fn with_point_inserted(start: DVec3, end: DVec3, shape: &LineShape, at: usize) -> LineShape {
    let Some(points) = interior_points(shape) else {
        return shape.clone();
    };
    let at = at.min(points.len());
    let mut knots = Vec::with_capacity(points.len() + 2);
    knots.push(start);
    knots.extend_from_slice(points);
    knots.push(end);
    // The curve between knot `at` and knot `at + 1`, sampled finely: its middle by length.
    let samples = mesh_model::sample_line_shape(start, end, shape, 32);
    let (from, to) = (knots[at], knots[at + 1]);
    let nearest = |p: DVec3| {
        samples
            .iter()
            .enumerate()
            .min_by(|a, b| a.1.distance(p).total_cmp(&b.1.distance(p)))
            .map_or(0, |(i, _)| i)
    };
    let (i, j) = (nearest(from), nearest(to));
    let middle = if j > i + 1 {
        samples[(i + j) / 2]
    } else {
        from.lerp(to, 0.5)
    };
    let mut points = points.to_vec();
    points.insert(at, middle);
    with_interior_points(shape, points)
}

/// `shape` without interior point `index`; straight when none is left.
pub fn with_point_removed(shape: &LineShape, index: usize) -> LineShape {
    match interior_points(shape) {
        Some(points) if index < points.len() => {
            let mut points = points.to_vec();
            points.remove(index);
            with_interior_points(shape, points)
        }
        _ => shape.clone(),
    }
}

/// The unit direction across the edge from `start` to `end` that points away from the
/// blocks using it (from the middle of their corners), if any block uses it and that
/// direction is not along the edge.
pub fn outward_direction(model: &BlockMeshModel, a: VertexId, b: VertexId) -> Option<DVec3> {
    let position = |id: VertexId| model.vertex(id).map(|v| v.world_position);
    let (start, end) = (position(a)?, position(b)?);
    let chord = (end - start).try_normalize()?;
    let mut corners = BTreeSet::new();
    let blocks = model.blocks_at(a).into_iter();
    for block in blocks.filter_map(|id| model.block(id)) {
        let uses = HEX_EDGE_CORNERS.iter().any(|[i, j]| {
            let (x, y) = (block.vertices[*i], block.vertices[*j]);
            (x, y) == (a, b) || (x, y) == (b, a)
        });
        if uses {
            corners.extend(block.vertices);
        }
    }
    if corners.is_empty() {
        return None;
    }
    let middle_of_blocks =
        corners.iter().filter_map(|id| position(*id)).sum::<DVec3>() / corners.len() as f64;
    let away = (start + end) / 2.0 - middle_of_blocks;
    (away - chord * away.dot(chord)).try_normalize()
}

/// A unit direction across the chord from `start` to `end`, from `hint` (made
/// perpendicular), or any perpendicular when the hint runs along the chord.
pub fn across(start: DVec3, end: DVec3, hint: DVec3) -> DVec3 {
    let chord = (end - start).normalize_or_zero();
    (hint - chord * hint.dot(chord))
        .try_normalize()
        .unwrap_or_else(|| chord.any_orthonormal_vector())
}

/// The point of a quarter-circle arc from `start` to `end` bulging along `side` (a unit
/// direction across the chord): the arc "Arc" makes on a straight edge.
pub fn default_arc_point(start: DVec3, end: DVec3, side: DVec3) -> DVec3 {
    let half_chord = start.distance(end) / 2.0;
    (start + end) / 2.0 + side * (half_chord * QUARTER_ARC_SAGITTA_SHARE)
}

/// The point of the arc of `radius` from `start` to `end` bulging along `side`, the short
/// way round or, with `is_long`, the long way.
///
/// # Errors
/// A radius shorter than half the chord.
pub fn arc_point_for_radius(
    start: DVec3,
    end: DVec3,
    radius: f64,
    side: DVec3,
    is_long: bool,
) -> Result<DVec3, Message<ReportId>> {
    let half_chord = start.distance(end) / 2.0;
    if radius.is_nan() || radius < half_chord {
        return Err(Message::new(report::edges::RADIUS_TOO_SMALL)
            .with("half_chord", text_src::numbers::decimals(half_chord, 6)));
    }
    let rest = (radius * radius - half_chord * half_chord).max(0.0).sqrt();
    let sagitta = if is_long {
        radius + rest
    } else {
        radius - rest
    };
    Ok((start + end) / 2.0 + side * sagitta)
}

/// The arc mirrored across its chord: it bulges to the other side.
pub fn flipped_arc(start: DVec3, end: DVec3, shape: &LineShape) -> LineShape {
    match shape {
        LineShape::ArcThroughPoint(point) => {
            let chord = (end - start).normalize_or_zero();
            let foot = start + chord * (*point - start).dot(chord);
            LineShape::ArcThroughPoint(2.0 * foot - *point)
        }
        LineShape::ArcAngleAxis { angle_deg, axis } => LineShape::ArcAngleAxis {
            angle_deg: *angle_deg,
            axis: -*axis,
        },
        other => other.clone(),
    }
}

/// The arc as an angle-and-axis arc (the same curve), if it is a buildable arc.
pub fn arc_by_angle(start: DVec3, end: DVec3, shape: &LineShape) -> Option<LineShape> {
    let arc = arc_geometry(start, end, shape)?;
    Some(LineShape::ArcAngleAxis {
        angle_deg: arc.angle_rad.to_degrees(),
        axis: arc.axis,
    })
}

/// The arc as an arc through its middle point (the same curve, without a rise along the
/// axis), if it is a buildable arc.
pub fn arc_by_point(start: DVec3, end: DVec3, shape: &LineShape) -> Option<LineShape> {
    let arc = arc_geometry(start, end, shape)?;
    Some(LineShape::ArcThroughPoint(arc.point_at(start, 0.5)))
}

/// What an edge's shape is turned into ([`converted`]).
#[derive(Clone, Copy, Debug)]
pub struct Conversion<'a> {
    /// The kind it gets.
    pub kind: ShapeKind,
    /// How many points a spline kind gets if the edge had none.
    pub n_points: usize,
    /// What a projection goes onto; empty to keep what it is on.
    pub geometry: &'a [String],
}

/// `current` turned into another kind, as the menu does it: an arc through a point (keeping an
/// arc, or through the middle of a curve, or a quarter circle along `side`); the points of a
/// spline kind kept or spread along the curve; straight. Projections keep or take their
/// geometry.
pub fn converted(
    start: DVec3,
    end: DVec3,
    current: &LineShape,
    side: DVec3,
    to: Conversion,
) -> LineShape {
    let Conversion {
        kind,
        n_points,
        geometry,
    } = to;
    match kind {
        ShapeKind::Straight => LineShape::Straight,
        ShapeKind::Arc => match current {
            LineShape::ArcThroughPoint(_) | LineShape::ArcAngleAxis { .. } => current.clone(),
            _ => {
                let middle = points_along(start, end, current, 1)[0];
                let candidate = LineShape::ArcThroughPoint(middle);
                if arc_geometry(start, end, &candidate).is_some() {
                    candidate
                } else {
                    LineShape::ArcThroughPoint(default_arc_point(start, end, side))
                }
            }
        },
        ShapeKind::Spline | ShapeKind::PolyLine | ShapeKind::BSpline => {
            let points = match interior_points(current) {
                Some(points) => points.to_vec(),
                None => points_along(start, end, current, n_points.max(1)),
            };
            with_points(kind, points)
        }
        ShapeKind::Project => match current {
            LineShape::Project(names) if geometry.is_empty() => LineShape::Project(names.clone()),
            _ => LineShape::Project(geometry.to_vec()),
        },
        ShapeKind::ProjectCurve => match current {
            LineShape::ProjectCurve(names) if geometry.is_empty() => {
                LineShape::ProjectCurve(names.clone())
            }
            _ => LineShape::ProjectCurve(geometry.to_vec()),
        },
    }
}

/// The shape of the edge from `a` to `b` seen from `a`, with its end positions; `None` if
/// there is no line between them.
pub fn edge_shape(
    model: &BlockMeshModel,
    a: VertexId,
    b: VertexId,
) -> Option<(DVec3, DVec3, LineShape)> {
    let id = model.find_line_between(a, b)?;
    let line = model.line(id)?;
    let start = model.vertex(a)?.world_position;
    let end = model.vertex(b)?.world_position;
    Some((start, end, oriented(&line.shape, line.start != a)))
}

/// The command that gives the edge from `a` to `b` the shape `shape` (seen from `a`), or
/// `None` if it has it already or there is no such line.
pub fn command_to_set_shape(
    model: &BlockMeshModel,
    a: VertexId,
    b: VertexId,
    shape: &LineShape,
) -> Option<ModelCommand> {
    let id = model.find_line_between(a, b)?;
    let line = model.line(id)?;
    let stored = oriented(shape, line.start != a);
    if stored == line.shape {
        return None;
    }
    let mut changed = line.clone();
    changed.shape = stored;
    Some(ModelCommand::set_line(id, changed))
}

/// The commands that give every edge of `edges` the shape `shape_for` makes from its end
/// positions, its current shape (both seen from the edge's first point) and its outward
/// direction, as one step.
pub fn commands_to_shape_edges(
    model: &BlockMeshModel,
    edges: &[(VertexId, VertexId)],
    shape_for: impl Fn(DVec3, DVec3, &LineShape, DVec3) -> LineShape,
    fallback_side: DVec3,
) -> Vec<ModelCommand> {
    edges
        .iter()
        .filter_map(|(a, b)| {
            let (start, end, current) = edge_shape(model, *a, *b)?;
            let side = outward_direction(model, *a, *b)
                .unwrap_or_else(|| across(start, end, fallback_side));
            let shape = shape_for(start, end, &current, side);
            command_to_set_shape(model, *a, *b, &shape)
        })
        .collect()
}

/// The other edges of the direction of the edge from `a` to `b` in every block that uses
/// it, each from the corner that matches `a` (so they run the same way), without repeats.
pub fn matching_edges(
    model: &BlockMeshModel,
    a: VertexId,
    b: VertexId,
) -> Vec<(VertexId, VertexId)> {
    let mut found: Vec<(VertexId, VertexId)> = Vec::new();
    for (_, block) in model.iter_blocks() {
        let Some((index, is_reversed)) =
            HEX_EDGE_CORNERS.iter().enumerate().find_map(|(e, [i, j])| {
                let (x, y) = (block.vertices[*i], block.vertices[*j]);
                if x == y {
                    None
                } else if (x, y) == (a, b) {
                    Some((e, false))
                } else if (x, y) == (b, a) {
                    Some((e, true))
                } else {
                    None
                }
            })
        else {
            continue;
        };
        let direction = index / 4;
        for (e, [i, j]) in HEX_EDGE_CORNERS
            .iter()
            .copied()
            .enumerate()
            .skip(direction * 4)
            .take(4)
        {
            let (x, y) = (block.vertices[i], block.vertices[j]);
            let edge = if is_reversed { (y, x) } else { (x, y) };
            let is_known =
                |(p, q): (VertexId, VertexId)| found.contains(&(p, q)) || found.contains(&(q, p));
            if e != index && x != y && edge != (a, b) && edge != (b, a) && !is_known(edge) {
                found.push(edge);
            }
        }
    }
    found
}

/// The unit normal of a block side containing all of `corners`, if one does.
fn shared_side_normal(model: &BlockMeshModel, corners: [VertexId; 4]) -> Option<DVec3> {
    for (_, block) in model.iter_blocks() {
        for (index, side) in hex_face_loops(&block.vertices).iter().enumerate() {
            if corners.iter().all(|c| side.contains(c)) {
                let points: Vec<DVec3> = HEX_FACE_CORNERS[index]
                    .iter()
                    .filter_map(|c| model.vertex(block.vertices[*c]).map(|v| v.world_position))
                    .collect();
                return loop_normal(&points);
            }
        }
    }
    None
}

/// The frame of an edge in a side with unit normal `normal`: the chord, the chord turned a
/// quarter about the normal, and the normal at the chord's length.
fn edge_frame(start: DVec3, end: DVec3, normal: DVec3) -> DMat3 {
    let chord = end - start;
    DMat3::from_cols(chord, normal.cross(chord), normal * chord.length())
}

/// The shape of the edge `from` (seen from its first point) carried to the edge `to` of a
/// side they share: the points keep their place relative to the chord, scaled with it.
fn carried_through_side(
    model: &BlockMeshModel,
    from: (VertexId, VertexId),
    to: (VertexId, VertexId),
    shape: &LineShape,
) -> Option<LineShape> {
    let normal = shared_side_normal(model, [from.0, from.1, to.0, to.1])?;
    let position = |id: VertexId| model.vertex(id).map(|v| v.world_position);
    let (a0, a1, b0, b1) = (
        position(from.0)?,
        position(from.1)?,
        position(to.0)?,
        position(to.1)?,
    );
    let source = edge_frame(a0, a1, normal);
    if source.determinant().abs() < f64::MIN_POSITIVE {
        return None;
    }
    let linear = edge_frame(b0, b1, normal) * source.inverse();
    let carry = |p: DVec3| b0 + linear * (p - a0);
    Some(match shape {
        LineShape::ArcThroughPoint(point) => LineShape::ArcThroughPoint(carry(*point)),
        LineShape::ArcAngleAxis { angle_deg, axis } => LineShape::ArcAngleAxis {
            angle_deg: *angle_deg,
            axis: (linear * *axis).try_normalize()?,
        },
        LineShape::Spline(points) => LineShape::Spline(points.iter().map(|p| carry(*p)).collect()),
        LineShape::PolyLine(points) => {
            LineShape::PolyLine(points.iter().map(|p| carry(*p)).collect())
        }
        LineShape::BSpline(points) => {
            LineShape::BSpline(points.iter().map(|p| carry(*p)).collect())
        }
        other => other.clone(),
    })
}

/// The commands that give the matching edges of the edge from `a` to `b` its shape, carried
/// over through the block sides they share (an edge diagonally across a block goes through
/// one beside it), as one step; and how many edges change.
pub fn commands_to_copy_to_matching(
    model: &BlockMeshModel,
    a: VertexId,
    b: VertexId,
) -> (Vec<ModelCommand>, usize) {
    let Some((_, _, shape)) = edge_shape(model, a, b) else {
        return (Vec::new(), 0);
    };
    let targets = matching_edges(model, a, b);
    let mut shaped: Vec<((VertexId, VertexId), LineShape)> = Vec::new();
    // Those sharing a side with the source first, then those sharing one with a done one.
    let mut pending = targets;
    let mut sources = vec![((a, b), shape)];
    while !pending.is_empty() {
        let before = pending.len();
        pending.retain(|target| {
            for (from, from_shape) in &sources {
                if let Some(carried) = carried_through_side(model, *from, *target, from_shape) {
                    shaped.push((*target, carried));
                    return false;
                }
            }
            true
        });
        if pending.len() == before {
            break;
        }
        sources = shaped.clone();
    }
    let commands: Vec<ModelCommand> = shaped
        .iter()
        .filter_map(|((p, q), shape)| command_to_set_shape(model, *p, *q, shape))
        .collect();
    let n = commands.len();
    (commands, n)
}

/// Where control point `point` is, if its edge has that handle.
pub fn control_point_position(model: &BlockMeshModel, point: &ControlPoint) -> Option<DVec3> {
    let (start, end, shape) = edge_shape(model, point.edge[0], point.edge[1])?;
    handle_points(start, end, &shape).get(point.index).copied()
}

/// The commands of a transform of the selection: the points by `map`, as
/// [`commands_to_transform`] has them (their edges' shapes follow), then the picked control
/// points of edges not carried along whole, each where `map` takes it from where it was.
/// One step.
pub fn commands_to_transform_selection(
    model: &BlockMeshModel,
    points: &BTreeSet<VertexId>,
    control_points: &BTreeSet<ControlPoint>,
    map: &PointMap,
) -> Vec<ModelCommand> {
    let mut commands = commands_to_transform(model, points, map);
    if control_points.is_empty() {
        return commands;
    }
    let mut after = model.clone();
    for command in &commands {
        let _ = command.apply(&mut after);
    }
    let mut edges: Vec<[VertexId; 2]> = control_points.iter().map(|p| p.edge).collect();
    edges.dedup();
    for edge in edges {
        if points.contains(&edge[0]) && points.contains(&edge[1]) {
            continue;
        }
        let Some((start, end, shape_before)) = edge_shape(model, edge[0], edge[1]) else {
            continue;
        };
        let handles_before = handle_points(start, end, &shape_before);
        let Some((_, _, mut shape)) = edge_shape(&after, edge[0], edge[1]) else {
            continue;
        };
        for point in control_points.iter().filter(|p| p.edge == edge) {
            if let Some(at) = handles_before.get(point.index) {
                shape = with_handle_moved(&shape, point.index, map.apply(*at));
            }
        }
        if let Some(command) = command_to_set_shape(&after, edge[0], edge[1], &shape) {
            let _ = command.apply(&mut after);
            commands.push(command);
        }
    }
    commands
}

#[cfg(test)]
mod tests {
    use super::*;
    use dialects::Dialect;

    /// A unit cube, points 0 to 7 as in the blockMesh hex.
    fn cube() -> BlockMeshModel {
        dialects::openfoam14::OpenFoam14
            .read(
                "vertices ((0 0 0) (1 0 0) (1 1 0) (0 1 0) (0 0 1) (1 0 1) (1 1 1) (0 1 1)); \
                 blocks (hex (0 1 2 3 4 5 6 7) (2 2 2) simpleGrading (1 1 1));",
                &foam_dict::NoIncludes,
            )
            .unwrap()
            .model
    }

    fn point(model: &BlockMeshModel, index: usize) -> VertexId {
        model.iter_vertices().nth(index).unwrap().0
    }

    fn apply(model: &mut BlockMeshModel, commands: Vec<ModelCommand>) {
        mesh_model::History::new()
            .execute(model, "test", commands)
            .unwrap();
    }

    #[test]
    fn an_arc_bulges_away_from_the_block_as_a_quarter_circle() {
        let mut model = cube();
        let (p0, p1) = (point(&model, 0), point(&model, 1));
        let commands = commands_to_shape_edges(
            &model,
            &[(p0, p1)],
            |start, end, current, side| {
                converted(
                    start,
                    end,
                    current,
                    side,
                    Conversion {
                        kind: ShapeKind::Arc,
                        n_points: 3,
                        geometry: &[],
                    },
                )
            },
            DVec3::Z,
        );
        apply(&mut model, commands);
        let (start, end, shape) = edge_shape(&model, p0, p1).unwrap();
        let LineShape::ArcThroughPoint(through) = shape else {
            panic!("{shape:?}");
        };
        assert!(
            through.y < 0.0 && through.z < 0.0,
            "away from the cube: {through}"
        );
        let arc = arc_geometry(start, end, &LineShape::ArcThroughPoint(through)).unwrap();
        assert!((arc.angle_rad.to_degrees() - 90.0).abs() < 1e-9);
        // Seen from the other end, the same line.
        let (_, _, back) = edge_shape(&model, p1, p0).unwrap();
        assert_eq!(back, LineShape::ArcThroughPoint(through));
    }

    #[test]
    fn a_spline_takes_over_an_arc_and_points_come_and_go() {
        let start = DVec3::X;
        let end = -DVec3::X;
        let arc = LineShape::ArcThroughPoint(DVec3::Y);
        let spline = converted(
            start,
            end,
            &arc,
            DVec3::Y,
            Conversion {
                kind: ShapeKind::Spline,
                n_points: 3,
                geometry: &[],
            },
        );
        let points = interior_points(&spline).unwrap();
        assert_eq!(points.len(), 3);
        assert!(
            points.iter().all(|p| (p.length() - 1.0).abs() < 1e-3),
            "on the circle"
        );
        let poly = converted(
            start,
            end,
            &spline,
            DVec3::Y,
            Conversion {
                kind: ShapeKind::PolyLine,
                n_points: 9,
                geometry: &[],
            },
        );
        assert_eq!(
            interior_points(&poly).unwrap(),
            points,
            "the points are kept"
        );
        let more = with_point_inserted(start, end, &spline, 0);
        assert_eq!(interior_points(&more).unwrap().len(), 4);
        let mut fewer = spline.clone();
        for _ in 0..3 {
            fewer = with_point_removed(&fewer, 0);
        }
        assert_eq!(fewer, LineShape::Straight);
        let reversed = oriented(&spline, true);
        assert_eq!(interior_points(&reversed).unwrap()[0], points[2]);
    }

    #[test]
    fn radius_flip_and_the_two_arc_forms_agree() {
        let (start, end) = (DVec3::ZERO, DVec3::X * 2.0);
        let short = arc_point_for_radius(start, end, 1.0, DVec3::Y, false).unwrap();
        assert!(
            short.distance(DVec3::new(1.0, 1.0, 0.0)) < 1e-12,
            "a half circle"
        );
        assert!(arc_point_for_radius(start, end, 0.5, DVec3::Y, false).is_err());
        let long = arc_point_for_radius(start, end, 2.0, DVec3::Y, true).unwrap();
        assert!(long.y > 2.0);
        let arc = LineShape::ArcThroughPoint(DVec3::new(1.0, 0.5, 0.0));
        let flipped = flipped_arc(start, end, &arc);
        assert_eq!(
            flipped,
            LineShape::ArcThroughPoint(DVec3::new(1.0, -0.5, 0.0))
        );
        let by_angle = arc_by_angle(start, end, &arc).unwrap();
        let back = arc_by_point(start, end, &by_angle).unwrap();
        let LineShape::ArcThroughPoint(p) = back else {
            panic!()
        };
        assert!(p.distance(DVec3::new(1.0, 0.5, 0.0)) < 1e-12);
        let flipped_angle = flipped_arc(start, end, &by_angle);
        let flipped_back = arc_by_point(start, end, &flipped_angle).unwrap();
        let LineShape::ArcThroughPoint(q) = flipped_back else {
            panic!()
        };
        assert!(q.distance(DVec3::new(1.0, -0.5, 0.0)) < 1e-12);
    }

    #[test]
    fn a_transform_moves_picked_control_points_and_their_edges_follow_their_ends() {
        let mut model = cube();
        let (p0, p1) = (point(&model, 0), point(&model, 1));
        let spline = LineShape::Spline(vec![
            DVec3::new(0.25, -0.1, 0.0),
            DVec3::new(0.5, -0.2, 0.0),
            DVec3::new(0.75, -0.1, 0.0),
        ]);
        let set = command_to_set_shape(&model, p0, p1, &spline).unwrap();
        apply(&mut model, vec![set]);
        let picked: BTreeSet<ControlPoint> = [ControlPoint::new(p1, p0, 1)].into_iter().collect();
        assert_eq!(
            control_point_position(&model, picked.first().unwrap()),
            Some(DVec3::new(0.5, -0.2, 0.0))
        );
        let shift = PointMap::Translate(DVec3::new(0.0, -0.3, 0.0));
        let commands = commands_to_transform_selection(&model, &BTreeSet::new(), &picked, &shift);
        apply(&mut model, commands);
        let (_, _, shape) = edge_shape(&model, p0, p1).unwrap();
        assert_eq!(
            interior_points(&shape).unwrap()[1],
            DVec3::new(0.5, -0.5, 0.0)
        );
        assert_eq!(
            interior_points(&shape).unwrap()[0],
            DVec3::new(0.25, -0.1, 0.0)
        );
        // With both ends moving too, the whole shape moves once (not twice).
        let both: BTreeSet<VertexId> = [p0, p1].into_iter().collect();
        let commands = commands_to_transform_selection(&model, &both, &picked, &shift);
        apply(&mut model, commands);
        let (_, _, shape) = edge_shape(&model, p0, p1).unwrap();
        assert!(
            (interior_points(&shape).unwrap()[1] - DVec3::new(0.5, -0.8, 0.0)).length() < 1e-12
        );
    }

    #[test]
    fn handles_move_arcs_and_points() {
        let arc = LineShape::ArcAngleAxis {
            angle_deg: 180.0,
            axis: DVec3::Z,
        };
        let handles = handle_points(DVec3::X, -DVec3::X, &arc);
        assert!(handles[0].distance(DVec3::Y) < 1e-12);
        assert_eq!(
            with_handle_moved(&arc, 0, DVec3::new(0.0, 2.0, 0.0)),
            LineShape::ArcThroughPoint(DVec3::new(0.0, 2.0, 0.0))
        );
        let spline = LineShape::Spline(vec![DVec3::Y, DVec3::Z]);
        assert_eq!(
            with_handle_moved(&spline, 1, DVec3::X),
            LineShape::Spline(vec![DVec3::Y, DVec3::X])
        );
    }

    #[test]
    fn an_arc_is_copied_to_the_matching_edges_of_the_block() {
        let mut model = cube();
        let (p0, p1) = (point(&model, 0), point(&model, 1));
        let middle = DVec3::new(0.5, -0.2, 0.0);
        let set =
            command_to_set_shape(&model, p0, p1, &LineShape::ArcThroughPoint(middle)).unwrap();
        apply(&mut model, vec![set]);
        let matching = matching_edges(&model, p0, p1);
        assert_eq!(matching.len(), 3, "3 → 2, 7 → 6, 4 → 5");
        let (commands, n) = commands_to_copy_to_matching(&model, p0, p1);
        assert_eq!(n, 3);
        apply(&mut model, commands);
        // 4 → 5 is the edge above (shares the side y = 0): the same bulge, one up.
        let (p4, p5) = (point(&model, 4), point(&model, 5));
        let (_, _, shape) = edge_shape(&model, p4, p5).unwrap();
        let LineShape::ArcThroughPoint(through) = shape else {
            panic!("{shape:?}");
        };
        assert!(
            through.distance(DVec3::new(0.5, -0.2, 1.0)) < 1e-12,
            "{through}"
        );
        // 3 → 2 shares the side z = 0 and runs the same way: the same bulge, as concentric
        // arcs have it.
        let (p3, p2) = (point(&model, 3), point(&model, 2));
        let (_, _, shape) = edge_shape(&model, p3, p2).unwrap();
        assert_eq!(shape, LineShape::ArcThroughPoint(DVec3::new(0.5, 0.8, 0.0)));
        let (p7, p6) = (point(&model, 7), point(&model, 6));
        let (_, _, shape) = edge_shape(&model, p7, p6).unwrap();
        let LineShape::ArcThroughPoint(diagonal) = shape else {
            panic!("{shape:?}");
        };
        assert!(
            diagonal.distance(DVec3::new(0.5, 0.8, 1.0)) < 1e-12,
            "{diagonal}"
        );
    }
}
