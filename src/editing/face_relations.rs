//! Relations between two faces: Tangent and Collinear across the edge they share.
//!
//! Face 0, picked first, is the reference and stays. Face 1 follows. At each end of their
//! shared edge, each face has one *side edge* leaving that corner. Face 1's side edge is
//! made to continue face 0's across the seam, so the two faces run on smoothly:
//!
//! - a pair of straight side edges is held by a Collinear relation (face 1's edge goes on
//!   along the line of face 0's);
//! - any other pair (an arc or spline on either side, or both) by a Tangent relation, the
//!   smooth way round (the edges leave the corner in opposite directions).
//!
//! The face relation is a shortcut: it adds those two edge relations in one step, and they
//! stay in the list as two ordinary edge relations. It is offered only when both pairs ask
//! for the same kind and face 1's two side edges are alike (both straight or both curved);
//! otherwise the edge relations are the way. blockMesh fills a face from its four edges, so
//! the faces are tangent exactly at the two corners of the seam and close to it between.

use mesh_model::relations::measure::{ShapeClass, fit_problem};
use mesh_model::{BlockMeshModel, LineId, LineShape, Relation, RelationKind, VertexId};

use super::relations::relation_for;

/// A relation between two faces, made of two edge relations.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum FaceRelationKind {
    /// Face 1 runs on smoothly from face 0: its side edges are tangent to face 0's.
    Tangent,
    /// Face 1 runs on flat from face 0: its straight side edges are collinear with face 0's.
    Collinear,
}

impl FaceRelationKind {
    /// Every kind, in the order the buttons show them.
    pub const ALL: [FaceRelationKind; 2] = [FaceRelationKind::Tangent, FaceRelationKind::Collinear];

    /// The edge relation each pair of side edges gets.
    fn edge_kind(self) -> RelationKind {
        match self {
            FaceRelationKind::Tangent => RelationKind::Tangent,
            FaceRelationKind::Collinear => RelationKind::Collinear,
        }
    }
}

/// How a side edge is shaped, as the face relations sort it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum SideShape {
    /// Straight.
    Straight,
    /// An arc or a spline kind.
    Curved,
}

/// The two pairs of side edges of faces `face_0` and `face_1` (point loops, as in
/// [`mesh_model::Face::vertices`]): for each end of the edge they share, face 0's side edge
/// and then face 1's. `None` unless the faces share exactly one edge and every side edge is
/// a line of the model.
fn side_pairs(
    model: &BlockMeshModel,
    face_0: &[VertexId],
    face_1: &[VertexId],
) -> Option<[(LineId, LineId); 2]> {
    let shared: Vec<VertexId> = face_0
        .iter()
        .copied()
        .filter(|v| face_1.contains(v))
        .collect();
    let [a, b] = shared[..] else {
        return None;
    };
    let neighbours = |face: &[VertexId], v: VertexId| -> Option<(VertexId, VertexId)> {
        let n = face.len();
        let i = face.iter().position(|p| *p == v)?;
        Some((face[(i + n - 1) % n], face[(i + 1) % n]))
    };
    // The side neighbour of corner `v`: the one of its two neighbours that is not the
    // other shared corner `other`; `None` if neither is (the corners are not adjacent).
    let side = |face: &[VertexId], v: VertexId, other: VertexId| -> Option<VertexId> {
        let (before, after) = neighbours(face, v)?;
        match (before == other, after == other) {
            (true, false) => Some(after),
            (false, true) => Some(before),
            _ => None,
        }
    };
    let pair = |v: VertexId, other: VertexId| -> Option<(LineId, LineId)> {
        Some((
            model.find_line_between(v, side(face_0, v, other)?)?,
            model.find_line_between(v, side(face_1, v, other)?)?,
        ))
    };
    Some([pair(a, b)?, pair(b, a)?])
}

/// The shape of edge `id`; `None` for a projected edge (the face relations leave those to
/// the edge relations) or a missing one.
fn side_shape(model: &BlockMeshModel, id: LineId) -> Option<SideShape> {
    let line = model.line(id)?;
    match (&line.shape, ShapeClass::of(&line.shape)) {
        (LineShape::Project(_) | LineShape::ProjectCurve(_), _) => None,
        (_, ShapeClass::Straight) => Some(SideShape::Straight),
        _ => Some(SideShape::Curved),
    }
}

/// The face relation faces `face_0` (the reference) and `face_1` can have, with its two edge
/// relations; `None` if they can have neither (see the module text).
pub fn face_relation_for(
    model: &BlockMeshModel,
    face_0: &[VertexId],
    face_1: &[VertexId],
) -> Option<(FaceRelationKind, [Relation; 2])> {
    let pairs = side_pairs(model, face_0, face_1)?;
    let shapes: Vec<(SideShape, SideShape)> = pairs
        .iter()
        .map(|(on_0, on_1)| Some((side_shape(model, *on_0)?, side_shape(model, *on_1)?)))
        .collect::<Option<_>>()?;
    // Face 1's side edges must be alike: one straight and one curved is left to the edge
    // relations.
    if shapes[0].1 != shapes[1].1 {
        return None;
    }
    let kind_of = |(on_0, on_1): (SideShape, SideShape)| match (on_0, on_1) {
        (SideShape::Straight, SideShape::Straight) => FaceRelationKind::Collinear,
        _ => FaceRelationKind::Tangent,
    };
    let kind = kind_of(shapes[0]);
    if kind_of(shapes[1]) != kind {
        return None;
    }
    let relation = |(on_0, on_1): (LineId, LineId)| -> Option<Relation> {
        let mut relation = relation_for(model, kind.edge_kind(), &[], &[on_0, on_1], false)?;
        // Across the seam, the smooth way round, whichever way the edges lie now.
        relation.is_flipped = false;
        fit_problem(&relation, model).is_none().then_some(relation)
    };
    Some((kind, [relation(pairs[0])?, relation(pairs[1])?]))
}

#[cfg(test)]
mod tests {
    use super::*;
    use dialects::Dialect;
    use glam::DVec3;
    use mesh_model::ModelCommand;
    use mesh_model::model_scale;
    use mesh_model::relations::measure::is_met;

    use crate::editing::relations::{ConflictPolicy, command_to_change_relations, settle};

    /// Two blocks side by side, x 0..1 and 1..2 (y 0..1, z 0..1). Their bottom faces at
    /// z = 0 share the edge from (1, 0) to (1, 1): face 0 is x 0..1, face 1 is x 1..2.
    /// Returns the model, the two loops and the side edges of face 0 then of face 1 (at
    /// y = 0, then at y = 1).
    fn two_squares() -> (BlockMeshModel, [Vec<VertexId>; 2], [LineId; 4]) {
        let model = dialects::openfoam14::OpenFoam14
            .read(
                "vertices ((0 0 0) (1 0 0) (2 0 0) (0 1 0) (1 1 0) (2 1 0) \
                 (0 0 1) (1 0 1) (2 0 1) (0 1 1) (1 1 1) (2 1 1)); \
                 blocks (hex (0 1 4 3 6 7 10 9) (2 2 2) simpleGrading (1 1 1) \
                 hex (1 2 5 4 7 8 11 10) (2 2 2) simpleGrading (1 1 1));",
                &foam_dict::NoIncludes,
            )
            .unwrap()
            .model;
        let p: Vec<VertexId> = model.iter_vertices().map(|(id, _)| id).collect();
        let line = |a: usize, b: usize| model.find_line_between(p[a], p[b]).unwrap();
        let sides = [line(1, 0), line(4, 3), line(1, 2), line(4, 5)];
        let faces = [vec![p[0], p[1], p[4], p[3]], vec![p[1], p[2], p[5], p[4]]];
        (model, faces, sides)
    }

    /// Bends edge `id` into the arc through `through`.
    fn bend(model: &mut BlockMeshModel, id: LineId, through: DVec3) {
        let mut line = model.line(id).unwrap().clone();
        line.shape = LineShape::ArcThroughPoint(through);
        mesh_model::History::new()
            .execute(model, "test", vec![ModelCommand::set_line(id, line)])
            .unwrap();
    }

    #[test]
    fn straight_sides_on_both_faces_make_a_face_collinear() {
        let (model, [face_0, face_1], [s0, t0, s1, t1]) = two_squares();
        let (kind, relations) = face_relation_for(&model, &face_0, &face_1).unwrap();
        assert_eq!(kind, FaceRelationKind::Collinear);
        let mut pairs: Vec<Vec<LineId>> = relations.iter().map(|r| r.edges.clone()).collect();
        pairs.sort();
        let mut wanted = vec![vec![s0, s1], vec![t0, t1]];
        wanted.sort();
        assert_eq!(
            pairs, wanted,
            "face 0's side edge first: it is the reference"
        );
        assert!(relations.iter().all(|r| r.kind == RelationKind::Collinear));
    }

    #[test]
    fn curved_sides_on_either_face_make_a_face_tangent() {
        // Face 1's sides bent: tangent to face 0's straight ones.
        let (mut model, [face_0, face_1], [s0, t0, s1, t1]) = two_squares();
        bend(&mut model, s1, DVec3::new(1.5, -0.1, 0.0));
        bend(&mut model, t1, DVec3::new(1.5, 0.9, 0.0));
        let (kind, relations) = face_relation_for(&model, &face_0, &face_1).unwrap();
        assert_eq!(kind, FaceRelationKind::Tangent);
        assert!(relations.iter().all(|r| !r.is_flipped));
        // The other way round: face 0 curved, face 1 straight.
        let (mut model, [face_0, face_1], _) = two_squares();
        bend(&mut model, s0, DVec3::new(0.5, -0.1, 0.0));
        bend(&mut model, t0, DVec3::new(0.5, 0.9, 0.0));
        let (kind, _) = face_relation_for(&model, &face_0, &face_1).unwrap();
        assert_eq!(kind, FaceRelationKind::Tangent);
    }

    #[test]
    fn a_face_tangent_settles_face_1_to_run_on_from_face_0() {
        // Face 0's sides bend down toward the seam; face 1's straight sides must follow
        // the arcs' way at the corners, so face 1's far corners move.
        let (mut model, [face_0, face_1], [s0, t0, s1, t1]) = two_squares();
        bend(&mut model, s0, DVec3::new(0.5, -0.1, 0.0));
        bend(&mut model, t0, DVec3::new(0.5, 0.9, 0.0));
        let (kind, relations) = face_relation_for(&model, &face_0, &face_1).unwrap();
        assert_eq!(kind, FaceRelationKind::Tangent);
        let add = command_to_change_relations(&model, |all, _| all.extend(relations));
        let settled = settle(&model, vec![add], ConflictPolicy::Refuse).unwrap();
        mesh_model::History::new()
            .execute(&mut model, "test", settled.commands)
            .unwrap();
        let scale = model_scale(&model);
        assert_eq!(model.settings().relations.len(), 2);
        assert!(
            model
                .settings()
                .relations
                .iter()
                .all(|r| is_met(r, &model, scale))
        );
        // Face 0 stayed: its sides are the arcs they were.
        for (id, through) in [
            (s0, DVec3::new(0.5, -0.1, 0.0)),
            (t0, DVec3::new(0.5, 0.9, 0.0)),
        ] {
            assert_eq!(
                model.line(id).unwrap().shape,
                LineShape::ArcThroughPoint(through)
            );
        }
        // Face 1's straight sides now leave the seam upward-right, away from face 0's arcs.
        let point = |id| model.vertex(id).unwrap().world_position;
        for id in [s1, t1] {
            let line = model.line(id).unwrap();
            // From the seam corner (at x = 1, where face 0 ends) to face 1's far corner.
            let (seam, far) = if (point(line.start).x - 1.0).abs() < 1e-9 {
                (point(line.start), point(line.end))
            } else {
                (point(line.end), point(line.start))
            };
            let way = far - seam;
            assert!(way.x > 0.0 && way.y > 0.0, "{way}");
        }
    }

    #[test]
    fn mixed_sides_leave_it_to_the_edge_relations() {
        // Face 1 with one curved and one straight side.
        let (mut model, [face_0, face_1], [_, _, s1, _]) = two_squares();
        bend(&mut model, s1, DVec3::new(1.5, -0.1, 0.0));
        assert!(face_relation_for(&model, &face_0, &face_1).is_none());
        // Face 1 straight, face 0 with one curved side: one pair would be a tangent, the
        // other collinear.
        let (mut model, [face_0, face_1], [s0, _, _, _]) = two_squares();
        bend(&mut model, s0, DVec3::new(0.5, -0.1, 0.0));
        assert!(face_relation_for(&model, &face_0, &face_1).is_none());
    }

    #[test]
    fn faces_without_one_shared_edge_have_no_face_relation() {
        let (model, [face_0, _], _) = two_squares();
        assert!(face_relation_for(&model, &face_0, &face_0).is_none());
    }
}
