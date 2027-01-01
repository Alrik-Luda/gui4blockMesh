//! Making, flipping and anchoring: the relations and locks a pick can have.

use super::{ConflictPolicy, settle};
use crate::editing::edge_shapes::arc_by_angle;
use crate::editing::relations::keepers::element_points;
use crate::editing::transform::commands_to_move;
use glam::DVec3;
use mesh_model::model_scale;
use mesh_model::relations::measure::{fit_problem, shared_point, with_nearer_way, worst_residual};
use mesh_model::relations::{element_text, pinned_coordinates};
use mesh_model::{
    BlockMeshModel, LineId, LineShape, LockAxes, LockedElement, ModelCommand, RelatedElement,
    Relation, RelationKind, VertexId, arc_geometry, end_handle, interior_points, with_handle_moved,
};
use std::collections::{BTreeMap, BTreeSet};
use text_src::{Message, ReportId, report};

/// `relation` the way round it can be added to `model`: as picked if it can be met; swapped
/// once ([`Relation::swapped`]) if it cannot, or if a follower is anchored or locked, and
/// the swapped one can, with a note naming who stays; as picked otherwise (adding it then
/// says why not, or meets it as picked).
pub fn oriented_for_adding(
    model: &BlockMeshModel,
    relation: Relation,
) -> (Relation, Option<Message<ReportId>>) {
    let can_add = |relation: &Relation| {
        let add =
            command_to_change_relations(model, |relations, _| relations.push(relation.clone()));
        settle(model, vec![add], ConflictPolicy::Refuse).is_ok()
    };
    // A follower that cannot move at all (anchored or locked) makes the better reference:
    // swap first then, though the reference could turn to meet it.
    let pinned = pinned_coordinates(model, &model.settings().locks);
    let is_follower_pinned = relation.followers().into_iter().any(|element| {
        let points = element_points(element, model);
        !points.is_empty()
            && points
                .iter()
                .all(|p| pinned.get(p).is_some_and(|axes| axes.iter().all(|a| *a)))
    });
    if !is_follower_pinned && can_add(&relation) {
        return (relation, None);
    }
    let Some(swapped) = relation.swapped().filter(|swapped| can_add(swapped)) else {
        return (relation, None);
    };
    let first = |elements: Vec<RelatedElement>| {
        elements
            .last()
            .map_or_else(String::new, |element| element_text(*element, model))
    };
    let note = Message::new(report::relations::SWAPPED_ROLES)
        .with("reference", first(swapped.references()))
        .with("follower", first(relation.references()));
    (swapped, Some(note))
}

/// The relation of `kind` between the picked `points` and `edges` (each in pick order,
/// `points_first` if a point was picked before any edge) as it would be added: the first
/// pick is the reference, the rest follow. A fixed length or radius takes the
/// edge's current one, a mirror plane goes through the middle of what it mirrors, and of
/// three picked edges the one the other two are most nearly mirrored about becomes the
/// mirror (the other two keep their order). `None` if it does not fit them.
pub fn relation_for(
    model: &BlockMeshModel,
    kind: RelationKind,
    points: &[VertexId],
    edges: &[LineId],
    points_first: bool,
) -> Option<Relation> {
    if kind == RelationKind::SymmetricAboutEdge && edges.len() == 3 {
        let scale = model_scale(model);
        return (0..3)
            .filter_map(|m| {
                let mut ordered = edges.to_vec();
                let mirror = ordered.remove(m);
                ordered.insert(0, mirror);
                let relation = with_nearer_way(Relation::new(kind, ordered, Vec::new()), model);
                fit_problem(&relation, model).is_none().then_some(relation)
            })
            .min_by(|a, b| {
                worst_residual(a, model, scale).total_cmp(&worst_residual(b, model, scale))
            });
    }
    let mut relation =
        Relation::new(kind, edges.to_vec(), points.to_vec()).with_points_first(points_first);
    let edge = edges.first().and_then(|id| model.line(*id));
    let position = |id: VertexId| model.vertex(id).map(|v| v.world_position);
    relation.value = match (kind, edge) {
        (RelationKind::FixedLength, Some(line)) => {
            position(line.start)?.distance(position(line.end)?)
        }
        (RelationKind::FixedRadius, Some(line)) => {
            arc_geometry(position(line.start)?, position(line.end)?, &line.shape)?.radius
        }
        // Dimensions start at what the model measures now.
        (RelationKind::Distance, _) => {
            position(*points.first()?)?.distance(position(*points.get(1)?)?)
        }
        (RelationKind::DistanceAlong(axis), _) => {
            (position(*points.get(1)?)? - position(*points.first()?)?)[axis.index()]
        }
        (RelationKind::Angle, _) => mesh_model::relations::measure::angle_between_edges(
            model,
            *edges.first()?,
            *edges.get(1)?,
        )?,
        // Ratios and areas, like dimensions, start at what the model measures now.
        (RelationKind::LengthRatio, _) => {
            let length = |id: &LineId| mesh_model::relations::measure::edge_length(model, *id);
            length(edges.get(1)?)? / length(edges.first()?)?
        }
        (RelationKind::FixedArea, _) => {
            mesh_model::relations::measure::face_area(model, points.get(..4)?)?
        }
        (RelationKind::AreaRatio, _) => {
            let area =
                |corners: &[VertexId]| mesh_model::relations::measure::face_area(model, corners);
            area(points.get(4..8)?)? / area(points.get(..4)?)?
        }
        (RelationKind::SymmetricAboutPlane(axis), _) => {
            let mirrored: Vec<VertexId> = if points.is_empty() {
                edges
                    .iter()
                    .filter_map(|id| model.line(*id))
                    .flat_map(|line| [line.start, line.end])
                    .collect()
            } else {
                points.to_vec()
            };
            let coordinates: Vec<f64> = mirrored
                .iter()
                .filter_map(|id| position(*id).map(|p| p[axis.index()]))
                .collect();
            coordinates.iter().sum::<f64>() / coordinates.len().max(1) as f64
        }
        _ => 0.0,
    };
    let relation = with_nearer_way(relation, model);
    fit_problem(&relation, model).is_none().then_some(relation)
}

/// The kinds of relation the picked `points` and `edges` can have, in menu order (the area
/// kinds take faces, [`applicable_face_kinds`]).
pub fn applicable_kinds(
    model: &BlockMeshModel,
    points: &[VertexId],
    edges: &[LineId],
) -> Vec<RelationKind> {
    RelationKind::ALL
        .into_iter()
        .filter(|kind| !kind.takes_faces())
        .filter(|kind| relation_for(model, *kind, points, edges, false).is_some())
        .collect()
}

/// The area kinds the picked faces can have (each face its four corners in loop order, in
/// pick order), in menu order.
pub fn applicable_face_kinds(model: &BlockMeshModel, faces: &[[VertexId; 4]]) -> Vec<RelationKind> {
    let corners: Vec<VertexId> = faces.iter().flatten().copied().collect();
    RelationKind::ALL
        .into_iter()
        .filter(|kind| kind.takes_faces())
        .filter(|kind| relation_for(model, *kind, &corners, &[], false).is_some())
        .collect()
}

/// The commands that hold the relation at `index` the other of its two ways ([`Relation::flipped`]),
/// `None` if it has only one. A tangent's follower edge is first put on the other
/// side of the shared point, where no solve would take it (the nearest place not behind the
/// point is the point itself): a spline's pin, or a straight edge's far end, mirrored
/// through the point; an arc swapped for the rest of its circle. The edit then settles the
/// flipped relation as usual.
pub fn commands_to_flip(model: &BlockMeshModel, index: usize) -> Option<Vec<ModelCommand>> {
    let relation = model.settings().relations.get(index)?;
    let flipped = relation.flipped()?;
    let mut commands = Vec::new();
    if let (RelationKind::Tangent, [one, follower]) = (relation.kind, &relation.edges[..]) {
        let shared = shared_point(model, *one, *follower)?;
        let line = model.line(*follower)?.clone();
        let at = |id: VertexId| model.vertex(id).map(|v| v.world_position);
        let (start, end, pivot) = (at(line.start)?, at(line.end)?, at(shared)?);
        let mirror = |p: DVec3| 2.0 * pivot - p;
        let is_start = line.start == shared;
        let shape = match (&line.shape, end_handle(&line.shape, is_start)) {
            (shape, Some(pin)) => Some(with_handle_moved(
                shape,
                pin,
                mirror(interior_points(shape)?[pin]),
            )),
            (LineShape::Straight, None) => {
                let far = if is_start { line.end } else { line.start };
                let far_at = at(far)?;
                commands.extend(commands_to_move(
                    model,
                    &BTreeSet::from([far]),
                    mirror(far_at) - far_at,
                ));
                None
            }
            (shape, None) => {
                let arc = arc_geometry(start, end, shape)?;
                let through =
                    LineShape::ArcThroughPoint(2.0 * arc.centre - arc.point_at(start, 0.5));
                Some(match shape {
                    LineShape::ArcAngleAxis { .. } => {
                        arc_by_angle(start, end, &through).unwrap_or(through)
                    }
                    _ => through,
                })
            }
        };
        if let Some(shape) = shape {
            commands.push(ModelCommand::set_line(
                *follower,
                mesh_model::Line { shape, ..line },
            ));
        }
    }
    commands.push(command_to_change_relations(model, |relations, _| {
        relations[index] = flipped;
    }));
    Some(commands)
}

/// Marks the points among `points` that `commands` set as anchored, in those same commands
/// (so one undo step covers the move and the anchor).
pub fn mark_anchored(commands: &mut [ModelCommand], points: &BTreeSet<VertexId>) {
    for command in commands {
        if let ModelCommand::SetVertex { id, vertex, .. } = command
            && points.contains(id)
        {
            vertex.is_anchored = true;
        }
    }
}

/// The commands that anchor (`is_anchored`) or release `points`, those whose state differs.
pub fn commands_to_set_anchored(
    model: &BlockMeshModel,
    points: &BTreeSet<VertexId>,
    is_anchored: bool,
) -> Vec<ModelCommand> {
    points
        .iter()
        .filter_map(|id| {
            let vertex = model.vertex(*id).filter(|v| v.is_anchored != is_anchored)?;
            Some(ModelCommand::set_vertex(
                *id,
                mesh_model::Vertex {
                    is_anchored,
                    ..vertex.clone()
                },
            ))
        })
        .collect()
}

/// The command that gives `model` the relations and locks `change` makes of its own.
pub fn command_to_change_relations(
    model: &BlockMeshModel,
    change: impl FnOnce(&mut Vec<Relation>, &mut BTreeMap<LockedElement, LockAxes>),
) -> ModelCommand {
    let mut settings = model.settings().clone();
    change(&mut settings.relations, &mut settings.locks);
    ModelCommand::set_settings(settings)
}
