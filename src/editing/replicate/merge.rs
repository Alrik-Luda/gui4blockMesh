//! Merging points, picked or close together.

use super::commands_to_unpatch_internal;
use crate::editing::apply_to_scratch;
use crate::editing::merge::merge_point_into;
use glam::DVec3;
use mesh_model::{BlockMeshModel, ModelCommand, VertexId};
use std::collections::BTreeSet;
use text_src::{Message, ReportId, report};

/// The merge tool's result.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PointMerge {
    /// Each point that went, and the one it went into.
    pub pairs: Vec<(VertexId, VertexId)>,
    /// The commands, as one undo step.
    pub commands: Vec<ModelCommand>,
    /// The points kept.
    pub kept: Vec<VertexId>,
    /// How many points went into others.
    pub n_merged: usize,
}

/// Where the merge tool puts the kept point.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum MergeTarget {
    /// Where the first picked point is.
    First,
    /// In the middle of the picked points.
    Centroid,
    /// At this position.
    At(DVec3),
}

/// The commands that merge `points` (in pick order) into the first of them, placed by
/// `target`.
///
/// # Errors
/// Fewer than two points, or a block that would collapse further than a wedge.
pub fn commands_to_merge_points(
    model: &BlockMeshModel,
    points: &[VertexId],
    target: MergeTarget,
) -> Result<PointMerge, Message<ReportId>> {
    let [keep, rest @ ..] = points else {
        return Err(Message::new(report::replicate::PICK_POINTS_TO_MERGE));
    };
    if rest.is_empty() {
        return Err(Message::new(report::replicate::PICK_POINTS_TO_MERGE));
    }
    let positions: Vec<DVec3> = points
        .iter()
        .filter_map(|p| model.vertex(*p).map(|v| v.world_position))
        .collect();
    let at = match target {
        MergeTarget::First => positions[0],
        MergeTarget::Centroid => positions.iter().sum::<DVec3>() / positions.len() as f64,
        MergeTarget::At(at) => at,
    };
    let mut scratch = model.clone();
    let mut commands = Vec::new();
    let mut kept_vertex = model
        .vertex(*keep)
        .ok_or(Message::new(report::replicate::PICKED_POINT_GONE))?
        .clone();
    kept_vertex.world_position = at;
    commands.push(ModelCommand::set_vertex(*keep, kept_vertex));
    apply_to_scratch(&mut scratch, &commands)?;
    for other in rest {
        if other == keep {
            continue;
        }
        let merge = merge_point_into(&mut scratch, *other, *keep)?;
        commands.extend(merge);
    }
    let points_set: BTreeSet<VertexId> = std::iter::once(*keep).collect();
    let unpatch = commands_to_unpatch_internal(&scratch, &points_set);
    commands.extend(unpatch);
    Ok(PointMerge {
        pairs: (rest.iter().filter(|other| *other != keep))
            .map(|other| (*other, *keep))
            .collect(),
        commands,
        kept: vec![*keep],
        n_merged: rest.len(),
    })
}

/// The commands that merge every point of `scope` into a point of `scope` closer than
/// `tolerance` (metres), the lower id kept where it is.
///
/// # Errors
/// A block that would collapse further than a wedge.
pub fn commands_to_merge_within(
    model: &BlockMeshModel,
    scope: &BTreeSet<VertexId>,
    tolerance: f64,
) -> Result<PointMerge, Message<ReportId>> {
    let mut scratch = model.clone();
    let mut result = PointMerge::default();
    let mut kept: Vec<(VertexId, DVec3)> = Vec::new();
    for id in scope {
        let Some(at) = model.vertex(*id).map(|v| v.world_position) else {
            continue;
        };
        match kept.iter().find(|(_, p)| p.distance(at) <= tolerance) {
            Some(&(target, _)) => {
                result
                    .commands
                    .extend(merge_point_into(&mut scratch, *id, target)?);
                result.pairs.push((*id, target));
                result.n_merged += 1;
            }
            None => kept.push((*id, at)),
        }
    }
    let kept_set: BTreeSet<VertexId> = kept.iter().map(|(id, _)| *id).collect();
    result
        .commands
        .extend(commands_to_unpatch_internal(&scratch, &kept_set));
    result.kept = kept.into_iter().map(|(id, _)| id).collect();
    Ok(result)
}
