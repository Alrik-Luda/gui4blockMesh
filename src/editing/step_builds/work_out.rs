//! Working out what a building tool makes.

use super::{MergeInto, PatternKind, count};
use crate::editing::replicate::commands_to_replicate_joining;
use crate::editing::replicate::{
    JoinChoice, MergeTarget, ReplicaSource, Replication, commands_to_merge_points,
    commands_to_merge_within, commands_to_remove_original, extent_along, full_circle_angle,
};
use crate::editing::revolve::{RevolveSource, Revolved};
use crate::editing::steps::{Part, StepOutcome, points_of_part};
use crate::editing::subdivide::{commands_to_subdivide, commands_to_subdivide_evenly};
use crate::editing::templates::{TemplateKind, TemplateSize, commands_to_insert, template_model};
use crate::editing::{NewPoint, apply_to_scratch};
use crate::selection::{ElementKind, element_key};
use glam::DVec3;
use mesh_model::{BlockMeshModel, LineId, ModelCommand, VertexId, same_position_tolerance};
use std::collections::{BTreeMap, BTreeSet};
use text_src::{Message, ReportId, report};

/// What a build comes to on a model, with new ids.
#[derive(Clone, Debug)]
pub struct Built {
    /// The commands.
    pub commands: Vec<ModelCommand>,
    /// Where the new points come from.
    pub origins: Vec<NewPoint>,
    /// What is picked afterwards, by kind.
    pub picks: Vec<(ElementKind, Vec<Vec<VertexId>>)>,
    /// How what it takes away lives on.
    pub stand_ins: StandIns,
    /// How many of its targets make nothing here.
    pub n_left_out: usize,
}

/// How what a build takes away lives on, for the later steps that were given it.
#[derive(Clone, Debug, PartialEq)]
pub enum StandIns {
    /// Not at all.
    Nothing,
    /// Cut up: the pieces stand in.
    Cut,
    /// Joined: what became of both stands in.
    Joined,
    /// Merged: each point's target stands in.
    Merged(Vec<(VertexId, VertexId)>),
}

/// The points of `picked`, in their order.
pub(super) fn points_in_order(model: &BlockMeshModel, picked: &[Part]) -> Vec<VertexId> {
    (picked.iter())
        .flat_map(|part| points_of_part(model, *part))
        .collect()
}

/// The edge `edge` cut from its end `from` at `fraction`, or into even parts with several cuts.
pub(super) fn subdivide(
    model: &BlockMeshModel,
    edge: LineId,
    from: VertexId,
    cuts: u32,
    fraction: f64,
) -> Result<Built, Message<ReportId>> {
    let line = model.line(edge).expect("its parts are there");
    let to = if line.start == from {
        line.end
    } else {
        line.start
    };
    let subdivision = if cuts == 1 {
        commands_to_subdivide(model, from, to, fraction)
    } else {
        commands_to_subdivide_evenly(model, from, to, cuts)
    }?;
    let points = subdivision.new_points.iter().map(|p| vec![*p]).collect();
    Ok(Built {
        commands: subdivision.commands,
        origins: subdivision.origins,
        picks: vec![(ElementKind::Point, points)],
        stand_ins: StandIns::Cut,
        n_left_out: 0,
    })
}

/// The template `kind` of the given size, put in at `at`.
pub(super) fn insert_template(
    model: &BlockMeshModel,
    kind: TemplateKind,
    size: &TemplateSize,
    at: DVec3,
    tolerance: f64,
) -> Result<Built, Message<ReportId>> {
    let template = template_model(kind, size)?;
    let inserted = commands_to_insert(model, &template, at, tolerance)?;
    // A point is known by its number in the template.
    let numbers: BTreeMap<VertexId, u32> = (template.iter_vertices().zip(0..))
        .map(|((id, _), number)| (id, number))
        .collect();
    let origins = (inserted.origins.into_iter())
        .map(|point| NewPoint {
            id: point.id,
            index: (point.from.first()).map_or(0, |from| numbers[from]),
            from: Vec::new(),
        })
        .collect();
    let blocks = inserted.blocks.iter().map(|b| element_key(b)).collect();
    Ok(Built {
        commands: inserted.commands,
        origins,
        picks: vec![(ElementKind::Block, blocks)],
        stand_ins: StandIns::Nothing,
        n_left_out: 0,
    })
}

/// `points` merged into one, or those closer than a distance into each other.
pub(super) fn merge(
    model: &BlockMeshModel,
    mut points: Vec<VertexId>,
    into: &mut MergeInto,
    unit: f64,
) -> Result<Built, StepOutcome> {
    let settings = model.settings();
    let merge = match into {
        MergeInto::Closer(distance) => {
            let distance = distance.follow(settings, unit)?;
            commands_to_merge_within(model, &points.into_iter().collect(), distance)
        }
        MergeInto::Point(kept) => {
            points.sort_by_key(|id| id != kept);
            commands_to_merge_points(model, &points, MergeTarget::First)
        }
        MergeInto::At(at) => {
            at.follow(settings, unit)?;
            commands_to_merge_points(model, &points, MergeTarget::At(at.position))
        }
        MergeInto::Middle => commands_to_merge_points(model, &points, MergeTarget::Centroid),
    }
    .map_err(StepOutcome::Refused)?;
    if merge.n_merged == 0 {
        return Err(StepOutcome::Refused(Message::new(
            report::replicate::NOTHING_TO_MERGE,
        )));
    }
    let kept = merge.kept.iter().map(|p| vec![*p]).collect();
    Ok(Built {
        commands: merge.commands,
        origins: Vec::new(),
        picks: vec![(ElementKind::Point, kept)],
        stand_ins: StandIns::Merged(merge.pairs),
        n_left_out: 0,
    })
}

/// `picked` as Revolve takes it.
pub(super) fn source_of_revolve(model: &BlockMeshModel, picked: &[Part]) -> RevolveSource {
    let mut source = RevolveSource::default();
    for part in picked {
        match part {
            Part::Point(id) => source.points.push(*id),
            Part::Line(id) => {
                if let Some(line) = model.line(*id) {
                    source.edges.push((line.start, line.end));
                }
            }
            Part::Face(id) => source.faces.push(*id),
            Part::Block(_) => {}
        }
    }
    source
}

/// What is picked after a revolve, by kind, the highest first: the ends of a partial turn, or
/// what a full one made.
pub fn picks_after_revolve(revolved: &Revolved) -> Vec<(ElementKind, Vec<Vec<VertexId>>)> {
    let edges = |edges: &[(VertexId, VertexId)]| -> Vec<Vec<VertexId>> {
        edges.iter().map(|(a, b)| element_key(&[*a, *b])).collect()
    };
    let faces = |loops: &[Vec<VertexId>]| loops.iter().map(|l| element_key(l)).collect();
    let is_full = revolved.end_faces.is_empty()
        && revolved.end_edges.is_empty()
        && revolved.end_points.is_empty();
    let mut picks = if is_full {
        vec![
            (
                ElementKind::Block,
                revolved.blocks.iter().map(|b| element_key(b)).collect(),
            ),
            (ElementKind::Face, faces(&revolved.faces)),
            (ElementKind::Line, edges(&revolved.arcs)),
        ]
    } else {
        vec![
            (ElementKind::Face, faces(&revolved.end_faces)),
            (ElementKind::Line, edges(&revolved.end_edges)),
            (
                ElementKind::Point,
                revolved.end_points.iter().map(|p| vec![*p]).collect(),
            ),
        ]
    };
    picks.retain(|(_, elements)| !elements.is_empty());
    picks
}

/// The pattern `kind` of what lies between `points`. Copies that join blocks with other cell
/// counts are treated by `join`; if that was never asked, they take the counts they meet.
pub(super) fn pattern(
    model: &BlockMeshModel,
    points: &BTreeSet<VertexId>,
    kind: &mut PatternKind,
    join: Option<JoinChoice>,
    unit: f64,
) -> Result<Built, StepOutcome> {
    let settings = model.settings();
    let _refused = StepOutcome::Refused;
    let source = ReplicaSource::of(model, points);
    let mut removes = false;
    let replication = match kind {
        PatternKind::Mirror {
            plane,
            removes_original,
        } => {
            let (point, normal) = plane.follow(model, unit)?;
            removes = *removes_original;
            Replication::Mirror { point, normal }
        }
        PatternKind::Linear {
            direction,
            copies,
            spacing,
        } => Replication::Linear {
            direction: *direction,
            spacing: match spacing {
                Some(spacing) => spacing.follow(settings, unit)?,
                None => extent_along(model, &source.points, *direction),
            },
            copies: count(copies.follow(settings, 1.0)?),
        },
        PatternKind::Polar {
            axis,
            copies,
            angle,
        } => {
            let (point, direction) = axis.follow(model, unit)?;
            let copies = count(copies.follow(settings, 1.0)?);
            Replication::Polar {
                point,
                direction,
                angle: match angle {
                    Some(angle) => angle.follow(settings, 1.0)?.to_radians(),
                    None => full_circle_angle(copies),
                },
                copies,
            }
        }
    };
    let tolerance = same_position_tolerance(model);
    let choice = Some(join.unwrap_or(JoinChoice::AdaptCopy));
    let (mut replica, _) =
        commands_to_replicate_joining(model, &source, &replication, tolerance, choice)
            .map_err(StepOutcome::Refused)?;
    if removes {
        let mut after = model.clone();
        apply_to_scratch(&mut after, &replica.commands).map_err(StepOutcome::Refused)?;
        let removal = commands_to_remove_original(&after, &source, &replica);
        replica.commands.extend(removal);
    }
    let picks = if replica.blocks.is_empty() {
        let points = replica.points.iter().map(|p| vec![*p]).collect();
        (ElementKind::Point, points)
    } else {
        let blocks = replica.blocks.iter().map(|b| element_key(b)).collect();
        (ElementKind::Block, blocks)
    };
    Ok(Built {
        commands: replica.commands,
        origins: replica.origins,
        picks: vec![picks],
        stand_ins: StandIns::Nothing,
        n_left_out: 0,
    })
}
