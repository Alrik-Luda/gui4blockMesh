//! Constructing reference planes and axes from what is picked, as SolidWorks offers them.
//!
//! The picks come in as plain geometry ([`Picks`]): points, lines (straight edges and
//! reference axes), planes (flat faces and reference planes) and arc axes (the axis of a
//! curved edge's circle). A method says how they make the plane or axis; [`plane_methods`]
//! and [`axis_methods`] list the ones the picks allow, the likeliest first. Planes:
//!
//! - Offset: parallel to a plane at a distance along its normal.
//! - Parallel through a point.
//! - At an angle: through a line, turned from a plane by an angle about that line.
//! - Through three points.
//! - Through a line and a point.
//! - Mid plane between two planes: halfway between parallel ones, else bisecting the angle.
//! - Normal to a line at a point (at the line's start without a point).
//! - A world plane (normal along X, Y or Z) through the first point, or the origin.
//!
//! Axes: along a line, through two points, where two planes meet, normal to a plane
//! through a point, an arc's axis, and a world axis through the first point or the origin.
//! The world plane and axis need no picks, so something can always be made.
//!
//! Each gives a point and a unit direction (a plane's normal); `flip` turns it round.

use std::collections::BTreeSet;

use glam::{DQuat, DVec3};
use mesh_model::{BlockMeshModel, LineShape, ModelCommand, Reference, VertexId, loop_normal};

use super::replicate::axis_of_edge;
use super::steps::Part;
use super::transform::PointMap;

/// Below this, two unit directions count as parallel (the sine of the angle between them).
const PARALLEL: f64 = 1e-9;

/// What is picked, as geometry.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Picks {
    /// Points.
    pub points: Vec<DVec3>,
    /// Lines: a point and a unit direction (straight edges, reference axes).
    pub lines: Vec<(DVec3, DVec3)>,
    /// Planes: a point and a unit normal (flat faces, reference planes).
    pub planes: Vec<(DVec3, DVec3)>,
    /// The axes of arcs: centre and unit normal of their circle.
    pub arcs: Vec<(DVec3, DVec3)>,
}

/// What an element gives a reference made from it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PickKind {
    /// A point.
    Point,
    /// A line: a straight edge, a reference axis.
    Line,
    /// A plane: a flat face, a reference plane.
    Plane,
    /// The axis of an arc.
    Arc,
}

/// What `part` gives; `None` for a block, or if it is gone.
pub fn kind_of_part(model: &BlockMeshModel, part: Part) -> Option<PickKind> {
    match part {
        Part::Point(id) => model.vertex(id).map(|_| PickKind::Point),
        Part::Line(id) => model.line(id).map(|line| match line.shape {
            LineShape::ArcThroughPoint(_) | LineShape::ArcAngleAxis { .. } => PickKind::Arc,
            _ => PickKind::Line,
        }),
        Part::Face(id) => model.face(id).map(|_| PickKind::Plane),
        Part::Block(_) => None,
    }
}

/// The reference called `name`.
pub fn reference_named<'a>(model: &'a BlockMeshModel, name: &str) -> Option<&'a Reference> {
    (model.settings().references.iter()).find(|reference| reference.name == name)
}

/// What the reference `name` gives; `None` if there is none.
pub fn kind_of_reference(model: &BlockMeshModel, name: &str) -> Option<PickKind> {
    reference_named(model, name).map(|reference| {
        if reference.is_plane() {
            PickKind::Plane
        } else {
            PickKind::Line
        }
    })
}

/// `parts` in this order, then `references`, as geometry.
pub fn picks_of(model: &BlockMeshModel, parts: &[Part], references: &[String]) -> Picks {
    let position = |id: VertexId| model.vertex(id).map(|v| v.world_position);
    let mut picks = Picks::default();
    for part in parts {
        match *part {
            Part::Point(id) => picks.points.extend(position(id)),
            Part::Line(id) => {
                let axis = model
                    .line(id)
                    .and_then(|line| axis_of_edge(model, line.start, line.end));
                match kind_of_part(model, *part) {
                    Some(PickKind::Arc) => picks.arcs.extend(axis),
                    _ => picks.lines.extend(axis),
                }
            }
            Part::Face(id) => {
                let corners: Option<Vec<DVec3>> = model
                    .face(id)
                    .map(|f| f.vertices.iter().filter_map(|v| position(*v)).collect());
                if let Some(corners) = corners
                    && let Some(normal) = loop_normal(&corners)
                {
                    let centre = corners.iter().sum::<DVec3>() / corners.len() as f64;
                    picks.planes.push((centre, normal));
                }
            }
            Part::Block(_) => {}
        }
    }
    for reference in references.iter().filter_map(|n| reference_named(model, n)) {
        let placed = (reference.origin(), reference.direction());
        if reference.is_plane() {
            picks.planes.push(placed);
        } else {
            picks.lines.push(placed);
        }
    }
    picks
}

/// How a reference plane is made.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum PlaneMethod {
    /// Parallel to the plane, this far (metres) along its normal.
    Offset(f64),
    /// Parallel to the plane, through the point.
    ParallelThroughPoint,
    /// Through the line, turned from the plane by this angle (radians) about the line.
    AtAngle(f64),
    /// Through three points.
    ThreePoints,
    /// Through the line and the point.
    LineAndPoint,
    /// Between two planes.
    MidPlane,
    /// Normal to the line, through the point (or the line's own point).
    NormalToLine,
    /// Normal to world axis 0, 1 or 2 (the YZ, ZX or XY plane), through the first point or
    /// the origin.
    World(usize),
}

/// How a reference axis is made.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AxisMethod {
    /// Along the line.
    AlongLine,
    /// Through two points.
    TwoPoints,
    /// Where two planes meet.
    TwoPlanes,
    /// Normal to the plane, through the point.
    NormalThroughPoint,
    /// The axis of an arc's circle.
    ArcAxis,
    /// World axis 0, 1 or 2 through the first point or the origin.
    World(usize),
}

/// The plane methods the picks allow, the likeliest first; `offset` and `angle` are the
/// values the Offset and At-angle methods take.
pub fn plane_methods(picks: &Picks, offset: f64, angle: f64) -> Vec<PlaneMethod> {
    let (n_points, n_lines, n_planes) = (picks.points.len(), picks.lines.len(), picks.planes.len());
    let mut methods = Vec::new();
    if n_points >= 3 {
        methods.push(PlaneMethod::ThreePoints);
    }
    if n_planes >= 2 {
        methods.push(PlaneMethod::MidPlane);
    }
    if n_planes >= 1 && n_lines >= 1 {
        methods.push(PlaneMethod::AtAngle(angle));
    }
    if n_planes >= 1 && n_points >= 1 {
        methods.push(PlaneMethod::ParallelThroughPoint);
    }
    if n_lines >= 1 && n_points >= 1 {
        methods.push(PlaneMethod::LineAndPoint);
    }
    if n_planes >= 1 {
        methods.push(PlaneMethod::Offset(offset));
    }
    if n_lines >= 1 {
        methods.push(PlaneMethod::NormalToLine);
    }
    methods.extend((0..3).map(PlaneMethod::World));
    methods
}

/// The axis methods the picks allow, the likeliest first.
pub fn axis_methods(picks: &Picks) -> Vec<AxisMethod> {
    let (n_points, n_lines, n_planes) = (picks.points.len(), picks.lines.len(), picks.planes.len());
    let mut methods = Vec::new();
    if n_planes >= 1 && n_points >= 1 {
        methods.push(AxisMethod::NormalThroughPoint);
    }
    if n_points >= 2 {
        methods.push(AxisMethod::TwoPoints);
    }
    if n_planes >= 2 {
        methods.push(AxisMethod::TwoPlanes);
    }
    if !picks.arcs.is_empty() {
        methods.push(AxisMethod::ArcAxis);
    }
    if n_lines >= 1 {
        methods.push(AxisMethod::AlongLine);
    }
    methods.extend((0..3).map(AxisMethod::World));
    methods
}

/// True if unit directions `a` and `b` are parallel (either way round).
fn are_parallel(a: DVec3, b: DVec3) -> bool {
    a.cross(b).length() < PARALLEL
}

/// The plane `method` makes from `picks`: a point and a unit normal, turned round with
/// `flip`; `None` if the picks lack what it needs or make no plane (three points on a line,
/// a point on the line).
pub fn plane_from(method: PlaneMethod, picks: &Picks, flip: bool) -> Option<(DVec3, DVec3)> {
    let point = |i: usize| picks.points.get(i).copied();
    let line = |i: usize| picks.lines.get(i).copied();
    let plane = |i: usize| picks.planes.get(i).copied();
    let (origin, normal) = match method {
        PlaneMethod::Offset(distance) => {
            let (origin, normal) = plane(0)?;
            (origin + normal * distance, normal)
        }
        PlaneMethod::ParallelThroughPoint => (point(0)?, plane(0)?.1),
        PlaneMethod::AtAngle(angle) => {
            let (through, along) = line(0)?;
            let (_, normal) = plane(0)?;
            // The plane through the line nearest to the picked plane, then turned.
            let start = (normal - along * normal.dot(along)).try_normalize()?;
            // Exact for quarter and half turns, like every other turn (`exact_linear`).
            let turn = super::replicate::exact_linear(glam::DMat3::from_quat(
                DQuat::from_axis_angle(along, angle),
            ));
            (through, turn * start)
        }
        PlaneMethod::ThreePoints => {
            let (a, b, c) = (point(0)?, point(1)?, point(2)?);
            ((a + b + c) / 3.0, (b - a).cross(c - a).try_normalize()?)
        }
        PlaneMethod::LineAndPoint => {
            let (through, along) = line(0)?;
            let normal = along.cross(point(0)? - through).try_normalize()?;
            (through, normal)
        }
        PlaneMethod::MidPlane => {
            let (a, na) = plane(0)?;
            let (b, nb) = plane(1)?;
            let nb = if na.dot(nb) < 0.0 { -nb } else { nb };
            if are_parallel(na, nb) {
                let halfway = (b - a).dot(na) / 2.0;
                (a + na * halfway, na)
            } else {
                let (on, _) = planes_meet((a, na), (b, nb))?;
                (on, (na - nb).try_normalize()?)
            }
        }
        PlaneMethod::NormalToLine => {
            let (through, along) = line(0)?;
            let at = match point(0) {
                // The point dropped onto the line: the plane cuts the line there.
                Some(p) => through + along * (p - through).dot(along),
                None => through,
            };
            (at, along)
        }
        PlaneMethod::World(axis) => (point(0).unwrap_or(DVec3::ZERO), DVec3::AXES[axis]),
    };
    let normal = normal.try_normalize()?;
    Some((origin, if flip { -normal } else { normal }))
}

/// Where planes `a` and `b` meet: a point of their line (the one nearest the midpoint of
/// their own points) and its unit direction; `None` for parallel planes.
fn planes_meet(a: (DVec3, DVec3), b: (DVec3, DVec3)) -> Option<(DVec3, DVec3)> {
    let ((pa, na), (pb, nb)) = (a, b);
    let direction = na.cross(nb);
    if direction.length() < PARALLEL {
        return None;
    }
    // The point on both planes nearest to the middle of their points.
    let middle = (pa + pb) / 2.0;
    let (da, db) = (na.dot(pa), nb.dot(pb));
    let (u, v) = (na, nb);
    // Solve for x = middle + s u + t v with u·x = da, v·x = db.
    let (uu, uv, vv) = (1.0, u.dot(v), 1.0);
    let (ru, rv) = (da - u.dot(middle), db - v.dot(middle));
    let det = uu * vv - uv * uv;
    let s = (ru * vv - rv * uv) / det;
    let t = (rv * uu - ru * uv) / det;
    Some((middle + u * s + v * t, direction.normalize()))
}

/// The axis `method` makes from `picks`: a point and a unit direction, turned round with
/// `flip`; `None` if the picks lack what it needs or make no axis.
pub fn axis_from(method: AxisMethod, picks: &Picks, flip: bool) -> Option<(DVec3, DVec3)> {
    let (origin, direction) = match method {
        AxisMethod::AlongLine => *picks.lines.first()?,
        AxisMethod::TwoPoints => {
            let (a, b) = (*picks.points.first()?, *picks.points.get(1)?);
            (a, (b - a).try_normalize()?)
        }
        AxisMethod::TwoPlanes => planes_meet(*picks.planes.first()?, *picks.planes.get(1)?)?,
        AxisMethod::NormalThroughPoint => (*picks.points.first()?, picks.planes.first()?.1),
        AxisMethod::ArcAxis => *picks.arcs.first()?,
        AxisMethod::World(axis) => (
            picks.points.first().copied().unwrap_or(DVec3::ZERO),
            DVec3::AXES[axis],
        ),
    };
    let direction = direction.try_normalize()?;
    Some((origin, if flip { -direction } else { direction }))
}

/// The settings command that takes the references `names` of `model` through `map`: a
/// move shifts them, a rotation turns their point and direction; a scale leaves them (none
/// for it). `None` when nothing changes.
pub fn command_to_transform_references(
    model: &BlockMeshModel,
    names: &BTreeSet<String>,
    map: &PointMap,
) -> Option<ModelCommand> {
    if names.is_empty() || matches!(map, PointMap::Scale { .. } | PointMap::ScaleAlong { .. }) {
        return None;
    }
    let mut settings = model.settings().clone();
    let mut is_changed = false;
    for reference in settings
        .references
        .iter_mut()
        .filter(|r| names.contains(&r.name))
    {
        let origin = reference.origin();
        let tip = map.apply(origin + reference.direction());
        let moved_origin = map.apply(origin);
        *reference = reference.placed(moved_origin, tip - moved_origin);
        is_changed = true;
    }
    is_changed.then(|| ModelCommand::set_settings(settings))
}

/// The settings command that removes the references `names` from `model`; `None` if none
/// of them is there.
pub fn command_to_remove_references(
    model: &BlockMeshModel,
    names: &BTreeSet<String>,
) -> Option<ModelCommand> {
    let mut settings = model.settings().clone();
    let before = settings.references.len();
    settings.references.retain(|r| !names.contains(&r.name));
    (settings.references.len() != before).then(|| ModelCommand::set_settings(settings))
}

/// The settings command that adds `reference` to `model`.
pub fn command_to_add_reference(model: &BlockMeshModel, reference: Reference) -> ModelCommand {
    let mut settings = model.settings().clone();
    settings.references.push(reference);
    ModelCommand::set_settings(settings)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::f64::consts::FRAC_PI_4;

    fn near(a: DVec3, b: DVec3) -> bool {
        (a - b).length() < 1e-12
    }

    /// Is `at` on the plane?
    fn on((origin, normal): (DVec3, DVec3), at: DVec3) -> bool {
        (at - origin).dot(normal).abs() < 1e-12
    }

    #[test]
    fn planes_offset_parallel_three_points_and_line_and_point() {
        let xy = (DVec3::ZERO, DVec3::Z);
        let picks = Picks {
            planes: vec![xy],
            points: vec![DVec3::new(1.0, 2.0, 3.0)],
            ..Picks::default()
        };
        let offset = plane_from(PlaneMethod::Offset(0.5), &picks, false).unwrap();
        assert!(on(offset, DVec3::new(7.0, 7.0, 0.5)) && near(offset.1, DVec3::Z));
        let parallel = plane_from(PlaneMethod::ParallelThroughPoint, &picks, false).unwrap();
        assert!(on(parallel, DVec3::new(0.0, 0.0, 3.0)));
        let three = Picks {
            points: vec![DVec3::X, DVec3::Y, DVec3::Z],
            ..Picks::default()
        };
        let plane = plane_from(PlaneMethod::ThreePoints, &three, false).unwrap();
        assert!(three.points.iter().all(|p| on(plane, *p)));
        let in_line = Picks {
            points: vec![DVec3::ZERO, DVec3::X, DVec3::X * 2.0],
            ..Picks::default()
        };
        assert!(plane_from(PlaneMethod::ThreePoints, &in_line, false).is_none());
        let line_point = Picks {
            lines: vec![(DVec3::ZERO, DVec3::X)],
            points: vec![DVec3::Y],
            ..Picks::default()
        };
        let plane = plane_from(PlaneMethod::LineAndPoint, &line_point, true).unwrap();
        assert!(on(plane, DVec3::Y) && on(plane, DVec3::X * 5.0));
        assert!(near(plane.1, -DVec3::Z), "flipped");
    }

    #[test]
    fn a_plane_at_an_angle_turns_about_its_line_and_a_mid_plane_halves() {
        let picks = Picks {
            planes: vec![(DVec3::ZERO, DVec3::Z)],
            lines: vec![(DVec3::ZERO, DVec3::X)],
            ..Picks::default()
        };
        let plane = plane_from(PlaneMethod::AtAngle(FRAC_PI_4), &picks, false).unwrap();
        assert!(on(plane, DVec3::X * 3.0), "it holds the line");
        assert!((plane.1.dot(DVec3::Z) - FRAC_PI_4.cos()).abs() < 1e-12);
        // A quarter turn is exact: no rounding dust in the normal.
        let square = plane_from(
            PlaneMethod::AtAngle(std::f64::consts::FRAC_PI_2),
            &picks,
            false,
        );
        assert_eq!(square.unwrap().1, -DVec3::Y);

        let parallel = Picks {
            planes: vec![(DVec3::ZERO, DVec3::Z), (DVec3::Z * 4.0, -DVec3::Z)],
            ..Picks::default()
        };
        let mid = plane_from(PlaneMethod::MidPlane, &parallel, false).unwrap();
        assert!(on(mid, DVec3::new(3.0, 1.0, 2.0)));
        let crossing = Picks {
            planes: vec![(DVec3::ZERO, DVec3::X), (DVec3::ZERO, DVec3::Y)],
            ..Picks::default()
        };
        let mid = plane_from(PlaneMethod::MidPlane, &crossing, false).unwrap();
        assert!(on(mid, DVec3::new(1.0, -1.0, 0.0)) || on(mid, DVec3::new(1.0, 1.0, 0.0)));
        assert!(
            on(mid, DVec3::Z * 5.0),
            "it holds the line the planes meet in"
        );
    }

    #[test]
    fn axes_two_points_two_planes_normal_and_normal_plane_at_a_point() {
        let points = Picks {
            points: vec![DVec3::ONE, DVec3::new(1.0, 1.0, 4.0)],
            ..Picks::default()
        };
        let (at, along) = axis_from(AxisMethod::TwoPoints, &points, false).unwrap();
        assert!(near(at, DVec3::ONE) && near(along, DVec3::Z));
        let planes = Picks {
            planes: vec![
                (DVec3::new(2.0, 0.0, 0.0), DVec3::X),
                (DVec3::new(0.0, 3.0, 0.0), DVec3::Y),
            ],
            ..Picks::default()
        };
        let (at, along) = axis_from(AxisMethod::TwoPlanes, &planes, false).unwrap();
        assert!((at.x - 2.0).abs() < 1e-12 && (at.y - 3.0).abs() < 1e-12);
        assert!(near(along.abs(), DVec3::Z));
        let normal = Picks {
            planes: vec![(DVec3::ZERO, DVec3::Y)],
            points: vec![DVec3::new(1.0, 5.0, 2.0)],
            ..Picks::default()
        };
        let (at, along) = axis_from(AxisMethod::NormalThroughPoint, &normal, false).unwrap();
        assert!(near(at, DVec3::new(1.0, 5.0, 2.0)) && near(along, DVec3::Y));
        let line = Picks {
            lines: vec![(DVec3::ZERO, DVec3::X)],
            points: vec![DVec3::new(2.0, 9.0, 0.0)],
            ..Picks::default()
        };
        let (at, normal) = plane_from(PlaneMethod::NormalToLine, &line, false).unwrap();
        assert!(near(at, DVec3::X * 2.0) && near(normal, DVec3::X));
    }

    #[test]
    fn the_methods_follow_the_picks() {
        let picks = Picks {
            planes: vec![(DVec3::ZERO, DVec3::Z)],
            points: vec![DVec3::ONE],
            ..Picks::default()
        };
        assert_eq!(
            plane_methods(&picks, 0.1, 0.0)[..2],
            [PlaneMethod::ParallelThroughPoint, PlaneMethod::Offset(0.1)]
        );
        assert_eq!(axis_methods(&picks)[0], AxisMethod::NormalThroughPoint);
        assert_eq!(
            plane_methods(&Picks::default(), 0.1, 0.0),
            (0..3).map(PlaneMethod::World).collect::<Vec<_>>(),
            "with nothing picked, the world planes"
        );
    }

    #[test]
    fn a_rotation_turns_a_reference_a_scale_leaves_it_and_a_delete_removes_it() {
        let mut model = BlockMeshModel::new();
        let plane = Reference::plane("Plane1", DVec3::X, DVec3::X).unwrap();
        command_to_add_reference(&model, plane)
            .apply(&mut model)
            .unwrap();
        let names = BTreeSet::from(["Plane1".to_string()]);
        let quarter = PointMap::Rotate {
            pivot: DVec3::ZERO,
            axis: DVec3::Z,
            angle: std::f64::consts::FRAC_PI_2,
        };
        command_to_transform_references(&model, &names, &quarter)
            .unwrap()
            .apply(&mut model)
            .unwrap();
        let turned = &model.settings().references[0];
        assert!(near(turned.origin(), DVec3::Y) && near(turned.direction(), DVec3::Y));
        let scale = PointMap::Scale {
            pivot: DVec3::ZERO,
            factors: DVec3::splat(2.0),
        };
        assert!(command_to_transform_references(&model, &names, &scale).is_none());
        command_to_remove_references(&model, &names)
            .unwrap()
            .apply(&mut model)
            .unwrap();
        assert!(model.settings().references.is_empty());
    }
}
