//! What stands in for an element a step took away: the pieces of one that was cut, what two
//! became that were joined, the point another one was merged into.
//!
//! Every element keeps one link only, to what replaced it ([`super::steps::Made::pieces`]);
//! longer lines are followed one link at a time ([`Replaced::of`]). Only elements of the same
//! kind stand in for each other.

use std::collections::{BTreeMap, BTreeSet};

use mesh_model::{BlockMeshModel, ModelCommand, VertexId};

use super::NewPoint;
use super::step_builds::StandIns;
use super::steps::{Part, points_of_part};

/// What replaced the elements that are gone, over all steps done so far.
#[derive(Clone, Debug, Default)]
pub struct Replaced(BTreeMap<Part, Vec<Part>>);

impl Replaced {
    /// Takes in what one more step replaced.
    pub fn extend(&mut self, pieces: &BTreeMap<Part, Vec<Part>>) {
        self.0
            .extend(pieces.iter().map(|(part, by)| (*part, by.clone())));
    }

    /// What `part` is by now in `model`: itself, or all that stands in for it; nothing if it
    /// is gone.
    pub fn of(&self, model: &BlockMeshModel, part: Part) -> Vec<Part> {
        let mut found = BTreeSet::new();
        let mut seen = BTreeSet::new();
        let mut open = vec![part];
        while let Some(part) = open.pop() {
            if !seen.insert(part) {
                continue;
            }
            if points_of_part(model, part).is_empty() {
                open.extend(self.0.get(&part).into_iter().flatten().copied());
            } else {
                found.insert(part);
            }
        }
        found.into_iter().collect()
    }
}

/// True if both are of the same kind.
fn is_same_kind(a: Part, b: Part) -> bool {
    std::mem::discriminant(&a) == std::mem::discriminant(&b)
}

/// The elements `commands` add, with their points.
fn added(commands: &[ModelCommand]) -> impl Iterator<Item = (Part, Vec<VertexId>)> {
    commands.iter().filter_map(|command| match command {
        ModelCommand::AddVertex { id, .. } => Some((Part::Point(*id), vec![*id])),
        ModelCommand::AddLine { id, line, .. } => {
            Some((Part::Line(*id), vec![line.start, line.end]))
        }
        ModelCommand::AddFace { id, face, .. } => Some((Part::Face(*id), face.vertices.clone())),
        ModelCommand::AddBlock { id, block, .. } => {
            Some((Part::Block(*id), block.vertices.to_vec()))
        }
        _ => None,
    })
}

/// What a step took away: the elements that were in the model before it and are not in `model`
/// after it, with their points. `commands` did it and `inverses` undo it.
pub fn taken_away(
    model: &BlockMeshModel,
    commands: &[ModelCommand],
    inverses: &[ModelCommand],
) -> BTreeMap<Part, Vec<VertexId>> {
    // An element that was taken out first was there before; one that was added first was not.
    let new: BTreeSet<Part> = added(commands).map(|(part, _)| part).collect();
    let mut gone: BTreeMap<Part, Vec<VertexId>> = BTreeMap::new();
    for (part, points) in added(inverses) {
        if points_of_part(model, part).is_empty() && !new.contains(&part) {
            gone.entry(part).or_insert(points);
        }
    }
    gone
}

/// What stands in for each element of `gone` in `model`, `stand_ins` saying how the step that
/// ran `commands` treats what it takes away and `origins` where its new points come from.
pub fn pieces(
    model: &BlockMeshModel,
    commands: &[ModelCommand],
    gone: &BTreeMap<Part, Vec<VertexId>>,
    origins: &[NewPoint],
    stand_ins: &StandIns,
) -> BTreeMap<Part, Vec<Part>> {
    let mut found: BTreeMap<Part, Vec<Part>> = BTreeMap::new();
    let mut gone_at: BTreeMap<VertexId, Vec<Part>> = BTreeMap::new();
    for (part, points) in gone {
        for point in points.iter().collect::<BTreeSet<_>>() {
            gone_at.entry(*point).or_default().push(*part);
        }
    }
    let new = || added(commands).filter(|(part, _)| !points_of_part(model, *part).is_empty());
    match stand_ins {
        StandIns::Nothing => {}
        StandIns::Cut => {
            // A new point lies on what it was made of; a piece on one element alone.
            let mut on: BTreeMap<VertexId, BTreeSet<VertexId>> = BTreeMap::new();
            for origin in origins {
                let of: BTreeSet<VertexId> = (origin.from.iter())
                    .flat_map(|id| on.get(id).cloned().unwrap_or_else(|| [*id].into()))
                    .collect();
                on.insert(origin.id, of);
            }
            for (part, _) in new() {
                let lies_on: BTreeSet<VertexId> = (points_of_part(model, part).iter())
                    .flat_map(|id| on.get(id).cloned().unwrap_or_else(|| [*id].into()))
                    .collect();
                let first = lies_on.first().and_then(|first| gone_at.get(first));
                for whole in first.into_iter().flatten() {
                    let is_piece = is_same_kind(*whole, part)
                        && lies_on.iter().all(|id| gone[whole].contains(id));
                    if is_piece {
                        found.entry(*whole).or_default().push(part);
                    }
                }
            }
        }
        StandIns::Joined => {
            let is_left = |id: &VertexId| model.vertex(*id).is_some();
            for (part, _) in new() {
                let points = points_of_part(model, part);
                let halves: BTreeSet<Part> = (points.iter())
                    .flat_map(|id| gone_at.get(id).into_iter().flatten().copied())
                    .collect();
                for half in halves {
                    let mut left = gone[&half].iter().filter(|id| is_left(id));
                    if is_same_kind(half, part) && left.all(|id| points.contains(id)) {
                        found.entry(half).or_default().push(part);
                    }
                }
            }
        }
        StandIns::Merged(pairs) => {
            let into: BTreeMap<VertexId, VertexId> = pairs.iter().copied().collect();
            for (part, points) in gone {
                let mut points: Vec<VertexId> = (points.iter())
                    .map(|id| into.get(id).copied().unwrap_or(*id))
                    .collect();
                points.dedup();
                while points.len() > 1 && points.first() == points.last() {
                    points.pop();
                }
                let stands_in = match (part, points.as_slice()) {
                    (Part::Point(_), [id]) => Some(Part::Point(*id)),
                    (Part::Line(_), [a, b]) => model.find_line_between(*a, *b).map(Part::Line),
                    (Part::Face(_), points) => model.find_face_by_loop(points).map(Part::Face),
                    (Part::Block(_), points) => {
                        model.find_block_by_corners(points).map(Part::Block)
                    }
                    _ => None,
                };
                found.extend(stands_in.map(|by| (*part, vec![by])));
            }
        }
    }
    found
}
