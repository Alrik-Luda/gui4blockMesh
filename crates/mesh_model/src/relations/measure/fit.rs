//! Whether a relation makes sense for a model.

use super::{ShapeClass, plane_of, shared_point};
use crate::element::LineShape;
use crate::ids::LineId;
use crate::model::BlockMeshModel;
use crate::relations::measure::faces::face_problem;
use crate::relations::{Relation, RelationKind};
use std::collections::BTreeSet;
use text_src::{Message, ReportId, report};

/// Why `relation` makes no sense for `model` as it is, in words; `None` if it fits.
///
/// It must name existing, distinct elements, as many as its kind takes, of the shapes it
/// takes (lengths for straight edges, radii for arcs; the direction relations take any edge
/// and look at its chord), with a sensible value.
pub fn fit_problem(relation: &Relation, model: &BlockMeshModel) -> Option<Message<ReportId>> {
    naming_problem(relation, model)
        .or_else(|| shape_problem(relation, model))
        .or_else(|| meeting_problem(relation, model))
        .or_else(|| {
            let is_wrong = !is_value_sensible(relation);
            is_wrong.then(|| Message::new(report::relations::VALUE_NOT_POSITIVE))
        })
}

/// Missing elements, one named twice, or not as many as the kind takes.
pub(super) fn naming_problem(
    relation: &Relation,
    model: &BlockMeshModel,
) -> Option<Message<ReportId>> {
    let (edges, points) = (&relation.edges, &relation.points);
    if let Some(id) = edges.iter().find(|id| model.line(**id).is_none()) {
        return Some(Message::new(report::relations::EDGE_MISSING).with("edge", id));
    }
    if let Some(id) = points.iter().find(|id| model.vertex(**id).is_none()) {
        return Some(Message::new(report::edit::POINT_MISSING).with("point", id));
    }
    let n_different_edges = edges.iter().collect::<BTreeSet<_>>().len();
    let n_different_points = points.iter().collect::<BTreeSet<_>>().len();
    // Faces share corners and a collapsed face repeats one; they are checked as faces.
    let are_points_twice = n_different_points != points.len() && !relation.kind.takes_faces();
    if n_different_edges != edges.len() || are_points_twice {
        return Some(Message::new(report::relations::NAMED_TWICE));
    }
    if relation.kind.takes_faces()
        && let Some(problem) = face_problem(relation, model)
    {
        return Some(problem);
    }
    if relation.kind == RelationKind::OnPlane && plane_of(relation, model).is_none() {
        let plane = relation.plane.clone().unwrap_or_default();
        return Some(Message::new(report::relations::PLANE_MISSING).with("plane", plane));
    }
    (!takes_counts(relation.kind, edges.len(), points.len())).then(|| {
        Message::new(report::relations::KIND_TAKES)
            .with("relation", relation.kind.label())
            .with_text("picks", relation.kind.takes())
    })
}

/// True if a relation of `kind` can have this many edges and points.
pub(super) fn takes_counts(kind: RelationKind, n_edges: usize, n_points: usize) -> bool {
    match kind {
        RelationKind::AlongAxis(_)
        | RelationKind::ParallelToPlane(_)
        | RelationKind::InPlane(_)
        | RelationKind::FixedLength
        | RelationKind::FixedRadius => (n_edges, n_points) == (1, 0),
        RelationKind::Perpendicular | RelationKind::Tangent | RelationKind::Angle => {
            (n_edges, n_points) == (2, 0)
        }
        RelationKind::Parallel
        | RelationKind::Collinear
        | RelationKind::EqualLength
        | RelationKind::EqualRadius
        | RelationKind::LengthRatio
        | RelationKind::Coradial => n_edges >= 2 && n_points == 0,
        RelationKind::Concentric => n_edges >= 1 && n_points <= 1 && n_edges + n_points >= 2,
        RelationKind::Midpoint | RelationKind::Coincident => (n_edges, n_points) == (1, 1),
        RelationKind::SymmetricAboutPlane(_) => matches!((n_edges, n_points), (0, 2) | (2, 0)),
        RelationKind::SymmetricAboutEdge => matches!((n_edges, n_points), (1, 2) | (3, 0)),
        RelationKind::OnPlane => n_edges == 0 && n_points >= 1,
        RelationKind::Distance | RelationKind::DistanceAlong(_) => (n_edges, n_points) == (0, 2),
        RelationKind::FixedArea => (n_edges, n_points) == (0, 4),
        RelationKind::AreaRatio => (n_edges, n_points) == (0, 8),
        RelationKind::EqualArea => n_edges == 0 && n_points >= 8 && n_points % 4 == 0,
    }
}

/// Edges of a shape the kind cannot measure.
pub(super) fn shape_problem(
    relation: &Relation,
    model: &BlockMeshModel,
) -> Option<Message<ReportId>> {
    let class_of = |id: &LineId| model.line(*id).map(|line| ShapeClass::of(&line.shape));
    let are_all = |class: ShapeClass| (relation.edges.iter()).all(|id| class_of(id) == Some(class));
    // The edges that may be straight or arcs, but no other curves.
    let on_curves = match relation.kind {
        RelationKind::EqualLength | RelationKind::FixedLength => {
            return (!are_all(ShapeClass::Straight))
                .then(|| Message::new(report::relations::FOR_STRAIGHT));
        }
        RelationKind::EqualRadius
        | RelationKind::FixedRadius
        | RelationKind::Concentric
        | RelationKind::Coradial => {
            return (!are_all(ShapeClass::Arc)).then(|| Message::new(report::relations::FOR_ARCS));
        }
        RelationKind::InPlane(_) => {
            let is_curve = |id: &LineId| {
                class_of(id) != Some(ShapeClass::Straight) && !is_projected(model, *id)
            };
            return (!relation.edges.iter().all(is_curve))
                .then(|| Message::new(report::relations::FOR_CURVES));
        }
        RelationKind::Midpoint
        | RelationKind::Coincident
        | RelationKind::LengthRatio
        | RelationKind::SymmetricAboutPlane(_) => &relation.edges[..],
        RelationKind::SymmetricAboutEdge => &relation.edges[1..],
        _ => return None,
    };
    if (on_curves.iter()).any(|id| class_of(id) == Some(ShapeClass::OtherCurve)) {
        return Some(Message::new(report::relations::FOR_STRAIGHT_AND_ARCS));
    }
    match on_curves {
        [one, other] if class_of(one) != class_of(other) => {
            Some(Message::new(report::relations::CANNOT_MIRROR_ARC))
        }
        _ => None,
    }
}

/// True if a line lies on geometry.
pub(super) fn is_projected(model: &BlockMeshModel, id: LineId) -> bool {
    model.line(id).is_some_and(|line| {
        matches!(
            line.shape,
            LineShape::Project(_) | LineShape::ProjectCurve(_)
        )
    })
}

/// A point put on an edge it is an end of, or tangent edges that cannot be.
pub(super) fn meeting_problem(
    relation: &Relation,
    model: &BlockMeshModel,
) -> Option<Message<ReportId>> {
    match relation.kind {
        RelationKind::Midpoint | RelationKind::Coincident => (relation.points.iter())
            .any(|p| relation.touches_point_through_edges(model, *p))
            .then(|| Message::new(report::relations::POINT_IS_EDGE_END)),
        RelationKind::Tangent => {
            let [one, other] = relation.edges[..] else {
                return Some(Message::new(report::relations::TANGENT_TWO_EDGES));
            };
            if shared_point(model, one, other).is_none() {
                return Some(Message::new(report::relations::EDGES_SHARE_NO_POINT));
            }
            if is_projected(model, one) || is_projected(model, other) {
                return Some(Message::new(report::relations::PROJECTED_EDGE));
            }
            let is_straight = |id: LineId| {
                (model.line(id))
                    .is_some_and(|line| ShapeClass::of(&line.shape) == ShapeClass::Straight)
            };
            (is_straight(one) && is_straight(other))
                .then(|| Message::new(report::relations::STRAIGHT_TANGENT_COLLINEAR))
        }
        _ => None,
    }
}

/// True if the kind can be held at the relation's value.
pub(super) fn is_value_sensible(relation: &Relation) -> bool {
    let value = relation.value;
    match relation.kind {
        RelationKind::SymmetricAboutPlane(_) | RelationKind::DistanceAlong(_) => value.is_finite(),
        RelationKind::Angle => value > 0.0 && value <= std::f64::consts::PI,
        kind if kind.has_value() => value.is_finite() && value > 0.0,
        _ => true,
    }
}
