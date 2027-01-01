//! The residuals of each kind of relation.

use super::{Positions, angle_between_edges, edge_arc, edge_direction, edge_length, shared_point};
use crate::curve::{arc_geometry, end_direction, end_handle, handle_points, interior_points};
use crate::ids::{LineId, VertexId};
use crate::model::BlockMeshModel;
use crate::references::Reference;
use crate::relations::measure::faces::face_area;
use crate::relations::{Relation, RelationKind};
use glam::DVec3;

/// The rows of a relation being worked out. Its parts return `None` if the geometry cannot
/// be measured (the caller fills in rows of 1).
pub(super) struct Rows<'a, P: Positions> {
    pub(super) relation: &'a Relation,
    pub(super) at: &'a P,
    /// What lengths are divided by; areas are by its square.
    pub(super) scale: f64,
    pub(super) out: &'a mut Vec<f64>,
}

impl<P: Positions> Rows<'_, P> {
    /// Fills in the rows, by the relation's kind.
    pub(super) fn fill(&mut self) -> Option<()> {
        let relation = self.relation;
        let first = relation.edges.first().copied();
        match relation.kind {
            RelationKind::SymmetricAboutPlane(axis) => {
                let mirror = Mirror::Plane {
                    axis,
                    at: relation.value,
                };
                self.symmetry(&relation.edges, mirror)
            }
            RelationKind::SymmetricAboutEdge => {
                let mirror = Mirror::Line {
                    origin: self.at.edge(first?)?.0,
                    along: self.direction(first?)?,
                };
                self.symmetry(&relation.edges[1..], mirror)
            }
            RelationKind::Concentric | RelationKind::Coradial => self.common_centre(first?),
            RelationKind::Tangent => self.tangent(),
            RelationKind::Distance | RelationKind::DistanceAlong(_) => self.distance(),
            RelationKind::OnPlane => self.on_plane(),
            RelationKind::FixedArea | RelationKind::EqualArea | RelationKind::AreaRatio => {
                self.areas()
            }
            RelationKind::Midpoint | RelationKind::Coincident => self.point_on_edge(first?),
            RelationKind::AlongAxis(axis) => {
                let u = self.direction(first?)?;
                (self.out).extend((0..3).filter(|i| *i != axis.index()).map(|i| u[i]));
                Some(())
            }
            RelationKind::ParallelToPlane(normal) | RelationKind::InPlane(normal) => {
                self.in_plane(first?, normal)
            }
            RelationKind::Parallel | RelationKind::Collinear => self.same_direction(first?),
            RelationKind::Perpendicular => {
                let other = self.direction(*relation.edges.get(1)?)?;
                self.out.push(self.direction(first?)?.dot(other));
                Some(())
            }
            RelationKind::Angle => {
                let angle = angle_between_edges(self.at, first?, *relation.edges.get(1)?)?;
                self.out.push(angle - relation.value);
                Some(())
            }
            RelationKind::FixedLength => self.size_off(self.chord_length(first?)?, relation.value),
            RelationKind::FixedRadius => self.size_off(self.radius(first?)?, relation.value),
            RelationKind::EqualLength => {
                let reference = self.chord_length(first?)?;
                (relation.edges[1..].iter())
                    .try_for_each(|id| self.size_off(self.chord_length(*id)?, reference))
            }
            RelationKind::EqualRadius => {
                let reference = self.radius(first?)?;
                (relation.edges[1..].iter())
                    .try_for_each(|id| self.size_off(self.radius(*id)?, reference))
            }
            RelationKind::LengthRatio => {
                let reference = relation.value * edge_length(self.at, first?)?;
                (relation.edges[1..].iter())
                    .try_for_each(|id| self.size_off(edge_length(self.at, *id)?, reference))
            }
        }
    }

    fn direction(&self, id: LineId) -> Option<DVec3> {
        edge_direction(self.at, id)
    }

    fn chord_length(&self, id: LineId) -> Option<f64> {
        let (start, end, _) = self.at.edge(id)?;
        Some(start.distance(end))
    }

    fn radius(&self, id: LineId) -> Option<f64> {
        edge_arc(self.at, id).map(|arc| arc.radius)
    }

    /// The row of a length that should be `wanted`.
    fn size_off(&mut self, measured: f64, wanted: f64) -> Option<()> {
        self.out.push((measured - wanted) / self.scale);
        Some(())
    }

    /// Arcs, and a point, around the centre of the arc `first`; Coradial also with its radius
    /// and axis.
    fn common_centre(&mut self, first: LineId) -> Option<()> {
        let reference = edge_arc(self.at, first)?;
        for id in &self.relation.edges[1..] {
            let arc = edge_arc(self.at, *id)?;
            (self.out).extend(((arc.centre - reference.centre) / self.scale).to_array());
            if self.relation.kind == RelationKind::Coradial {
                self.size_off(arc.radius, reference.radius)?;
                (self.out).extend(arc.axis.cross(reference.axis).to_array());
            }
        }
        for id in &self.relation.points {
            let off = self.at.point(*id)? - reference.centre;
            self.out.extend((off / self.scale).to_array());
        }
        Some(())
    }

    /// Two edges that go on into each other where they meet.
    fn tangent(&mut self) -> Option<()> {
        let [one, other] = self.relation.edges[..] else {
            return None;
        };
        let shared = shared_point(self.at.model(), one, other)?;
        let (first, second) = (self.leaving(one, shared)?, self.leaving(other, shared)?);
        self.out.extend(first.cross(second).to_array());
        // The cross product is zero both ways round; this row is zero only the way
        // asked: leaving in opposite directions (smooth), or flipped, the same one.
        let along = first.dot(second) / first.length().max(f64::MIN_POSITIVE);
        let wrong_way = if self.relation.is_flipped {
            -along
        } else {
            along
        };
        self.out.push(wrong_way.max(0.0));
        Some(())
    }

    /// The way an edge leaves the point `shared`: a unit vector along a straight edge or an
    /// arc; for a spline the step to its pin, unscaled, so that the residual is the pin's
    /// distance off the partner's line and grows straight with it. A solve then puts a pin on
    /// the line where it is nearest (a unit vector would swing it round the shared point
    /// instead, a little further out).
    fn leaving(&self, id: LineId, shared: VertexId) -> Option<DVec3> {
        let is_start = self.at.model().line(id)?.start == shared;
        let (start, end, shape) = self.at.edge(id)?;
        match end_handle(&shape, is_start) {
            Some(pin) => {
                let from = if is_start { start } else { end };
                Some((interior_points(&shape)?[pin] - from) / self.scale)
            }
            None => end_direction(start, end, &shape, is_start),
        }
    }

    /// The distance of two points, or its part along an axis.
    fn distance(&mut self) -> Option<()> {
        let a = self.at.point(*self.relation.points.first()?)?;
        let b = self.at.point(*self.relation.points.get(1)?)?;
        let measured = match self.relation.kind {
            RelationKind::DistanceAlong(axis) => (b - a)[axis.index()],
            _ => a.distance(b),
        };
        self.size_off(measured, self.relation.value)
    }

    /// Points on a reference plane.
    fn on_plane(&mut self) -> Option<()> {
        let plane = plane_of(self.relation, self.at.model())?;
        let (origin, normal) = (plane.origin(), plane.direction());
        for id in &self.relation.points {
            let off = (self.at.point(*id)? - origin).dot(normal);
            self.out.push(off / self.scale);
        }
        Some(())
    }

    /// The area of a face, or those of several compared with the first.
    fn areas(&mut self) -> Option<()> {
        let mut faces = self.relation.points.chunks(4);
        let square = self.scale * self.scale;
        let first = face_area(self.at, faces.next()?)?;
        let wanted = match self.relation.kind {
            RelationKind::FixedArea => {
                self.out.push((first - self.relation.value) / square);
                return Some(());
            }
            RelationKind::AreaRatio => self.relation.value * first,
            _ => first,
        };
        for corners in faces {
            let area = face_area(self.at, corners)?;
            self.out.push((area - wanted) / square);
        }
        Some(())
    }

    /// A point in the middle of an edge, or anywhere on it.
    fn point_on_edge(&mut self, edge: LineId) -> Option<()> {
        let p = self.at.point(*self.relation.points.first()?)?;
        let (start, end, shape) = self.at.edge(edge)?;
        let is_middle = self.relation.kind == RelationKind::Midpoint;
        let off = match arc_geometry(start, end, &shape) {
            Some(arc) if is_middle => p - arc.point_at(start, 0.5),
            None if is_middle => p - (start + end) / 2.0,
            Some(arc) => {
                let from_centre = p - arc.centre;
                DVec3::new(
                    from_centre.length() - arc.radius,
                    from_centre.dot(arc.axis),
                    0.0,
                )
            }
            None => (p - start).cross(self.direction(edge)?),
        };
        self.out.extend((off / self.scale).to_array());
        Some(())
    }

    /// An edge parallel to a plane. A curve lies in it only if its handles (arc point, spline
    /// points) do too: each sits at the level of the edge's start.
    fn in_plane(&mut self, edge: LineId, normal: crate::Axis) -> Option<()> {
        self.out.push(self.direction(edge)?[normal.index()]);
        if self.relation.kind == RelationKind::InPlane(normal) {
            let (start, end, shape) = self.at.edge(edge)?;
            for handle in handle_points(start, end, &shape) {
                self.size_off(handle[normal.index()], start[normal.index()])?;
            }
        }
        Some(())
    }

    /// Edges in the direction of the first; Collinear also on its line.
    fn same_direction(&mut self, first: LineId) -> Option<()> {
        let reference = self.direction(first)?;
        let (origin, ..) = self.at.edge(first)?;
        for id in &self.relation.edges[1..] {
            (self.out).extend(self.direction(*id)?.cross(reference).to_array());
            if self.relation.kind == RelationKind::Collinear {
                let (start, ..) = self.at.edge(*id)?;
                let off = (start - origin).cross(reference) / self.scale;
                self.out.extend(off.to_array());
            }
        }
        Some(())
    }

    /// The rows of a symmetric relation: its two points, or the two `pair` edges (both ends,
    /// start with start or, flipped, start with end; then the middles of two arcs; two
    /// straight edges' middles follow from their ends, so their four rows are zeros).
    fn symmetry(&mut self, pair: &[LineId], mirror: Mirror) -> Option<()> {
        let (at, scale) = (self.at, self.scale);
        if let [p, q] = self.relation.points[..] {
            (self.out).extend(mirror.pair_rows(at.point(p)?, at.point(q)?, scale));
            return Some(());
        }
        let [one, other] = pair[..] else {
            return None;
        };
        let (s1, t1, shape1) = at.edge(one)?;
        let (s2, t2, shape2) = at.edge(other)?;
        let (partner_of_s1, partner_of_t1) = if self.relation.is_flipped {
            (t2, s2)
        } else {
            (s2, t2)
        };
        (self.out).extend(mirror.pair_rows(s1, partner_of_s1, scale));
        (self.out).extend(mirror.pair_rows(t1, partner_of_t1, scale));
        let middles = match (arc_geometry(s1, t1, &shape1), arc_geometry(s2, t2, &shape2)) {
            (Some(a), Some(b)) => mirror.pair_rows(a.point_at(s1, 0.5), b.point_at(s2, 0.5), scale),
            _ => [0.0; 4],
        };
        self.out.extend(middles);
        Some(())
    }
}

/// A mirror the symmetric relations measure against.
#[derive(Clone, Copy, Debug)]
pub(super) enum Mirror {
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

/// The reference plane a relation names, if there is one.
pub(super) fn plane_of<'a>(
    relation: &Relation,
    model: &'a BlockMeshModel,
) -> Option<&'a Reference> {
    (model.settings().references.iter())
        .find(|r| relation.plane.as_ref() == Some(&r.name) && r.is_plane())
}
