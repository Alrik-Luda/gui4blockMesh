//! Stacks: points, lines or faces that lie exactly on top of each other.
//!
//! A shared position is a set of points with bit-identical coordinates. Snapping a point
//! onto another gives it exactly the other's coordinates, and every later transform treats
//! equal coordinates alike, so the two stay one position without drift until only one of
//! them is moved. Lines whose ends share positions and faces whose corners do form stacks
//! too: the coinciding interface patches of two blocks are the usual case. Each member keeps
//! its own vertex in the file; Mesh > Merge points joins them on purpose.

use std::collections::BTreeMap;

use glam::DVec3;
use mesh_model::VertexId;

use crate::selection::ElementKind;

/// The exact identity of a position: its coordinates' bits, with `-0` counted as `0`.
pub type PositionKey = [u64; 3];

/// The identity of `position` for grouping.
pub fn position_key(position: DVec3) -> PositionKey {
    let bits = |value: f64| (value + 0.0).to_bits();
    [bits(position.x), bits(position.y), bits(position.z)]
}

/// Elements of one kind lying exactly on top of each other.
#[derive(Clone, Debug, PartialEq)]
pub struct SceneStack {
    /// Their kind.
    pub kind: ElementKind,
    /// The members as the selection keys them (sorted points), lowest first: a click on the
    /// stack picks the first.
    pub members: Vec<Vec<VertexId>>,
    /// Where its ring is drawn: the point, the middle of the line, the centre of the face.
    pub anchor: DVec3,
}

/// One element offered for stacking: its selection key, the positions that identify it and
/// where its ring would go.
pub struct StackCandidate {
    /// The selection key (sorted points).
    pub key: Vec<VertexId>,
    /// The positions of its distinct points, in any order.
    pub positions: Vec<DVec3>,
    /// The ring position.
    pub anchor: DVec3,
}

/// The stacks among `candidates` of `kind`: groups of two or more whose point positions
/// are exactly the same set. Members and stacks come in the order of their lowest key.
pub fn find_stacks(
    kind: ElementKind,
    candidates: impl IntoIterator<Item = StackCandidate>,
) -> Vec<SceneStack> {
    let mut groups: BTreeMap<Vec<PositionKey>, (Vec<Vec<VertexId>>, DVec3)> = BTreeMap::new();
    for candidate in candidates {
        let mut identity: Vec<PositionKey> = candidate
            .positions
            .iter()
            .map(|p| position_key(*p))
            .collect();
        identity.sort_unstable();
        identity.dedup();
        groups
            .entry(identity)
            .or_insert_with(|| (Vec::new(), candidate.anchor))
            .0
            .push(candidate.key);
    }
    let mut stacks: Vec<SceneStack> = groups
        .into_values()
        .filter(|(members, _)| members.len() > 1)
        .map(|(mut members, anchor)| {
            members.sort();
            SceneStack {
                kind,
                members,
                anchor,
            }
        })
        .collect();
    stacks.sort_by(|a, b| a.members[0].cmp(&b.members[0]));
    stacks
}

#[cfg(test)]
mod tests {
    use super::*;

    fn point(id: u64, at: DVec3) -> StackCandidate {
        StackCandidate {
            key: vec![VertexId(id)],
            positions: vec![at],
            anchor: at,
        }
    }

    #[test]
    fn only_exactly_equal_positions_stack_and_the_lowest_id_comes_first() {
        let stacks = find_stacks(
            ElementKind::Point,
            [
                point(7, DVec3::X),
                point(2, DVec3::X),
                point(3, DVec3::X + DVec3::splat(1e-15)),
                point(4, DVec3::new(0.0, -0.0, 0.0)),
                point(5, DVec3::ZERO),
            ],
        );
        assert_eq!(stacks.len(), 2);
        assert_eq!(stacks[0].members, [vec![VertexId(2)], vec![VertexId(7)]]);
        assert_eq!(
            stacks[1].members,
            [vec![VertexId(4)], vec![VertexId(5)]],
            "minus zero is zero"
        );
    }

    #[test]
    fn faces_stack_when_their_corners_share_positions_in_any_order() {
        let corners = [DVec3::ZERO, DVec3::X, DVec3::Y, DVec3::ONE];
        let face = |ids: [u64; 4], order: [usize; 4]| StackCandidate {
            key: ids.iter().map(|i| VertexId(*i)).collect(),
            positions: order.iter().map(|i| corners[*i]).collect(),
            anchor: DVec3::splat(0.5),
        };
        let stacks = find_stacks(
            ElementKind::Face,
            [
                face([0, 1, 2, 3], [0, 1, 2, 3]),
                face([4, 5, 6, 7], [3, 2, 1, 0]),
            ],
        );
        assert_eq!(stacks.len(), 1);
        assert_eq!(stacks[0].members.len(), 2);
    }
}
