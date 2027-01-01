//! Locks: elements held in place, along axes or against turning.

use crate::ids::{BlockId, FaceId, LineId, VertexId};
use crate::model::BlockMeshModel;
use crate::vector::Axis;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// What a lock keeps: coordinates of the element's points, and directions of its edges.
///
/// Translation along an axis is locked point by point: every point of the element keeps
/// that coordinate (a 2D mesh's points stay on their planes, a locked block stays where it
/// is). Rotation about an axis (edges, faces and blocks) keeps the directions of the
/// element's edges as seen along that axis: the element may still move and stretch, but it
/// does not turn about it. A lock with every box ticked is "locked in place".
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct LockAxes {
    /// The coordinates its points keep, per axis (x, y, z).
    pub translation: [bool; 3],
    /// The axes it does not turn about (x, y, z); points cannot turn, so theirs are off.
    pub rotation: [bool; 3],
}

impl LockAxes {
    /// Locked in place: nothing moves and nothing turns.
    pub const IN_PLACE: LockAxes = LockAxes {
        translation: [true; 3],
        rotation: [true; 3],
    };

    /// The lock as `element` can have it: a point keeps coordinates only, since it has no
    /// direction to turn.
    pub fn fitted_to(mut self, element: LockedElement) -> LockAxes {
        if !element.can_turn() {
            self.rotation = [false; 3];
        }
        self
    }

    /// True if nothing is locked (such a lock is not kept).
    pub fn is_free(&self) -> bool {
        !self.translation.iter().chain(&self.rotation).any(|b| *b)
    }

    /// True if every coordinate is locked (then the rotation boxes do not matter: points
    /// that cannot move cannot turn either).
    pub fn is_in_place(&self) -> bool {
        self.translation.iter().all(|b| *b)
    }

    /// The axes as a short text for the window's list, such as `x y` or `x y z, no turns z`
    /// (it keeps x, y and z and does not turn about z).
    pub fn text(&self) -> String {
        let named = |flags: &[bool; 3]| -> Vec<&'static str> {
            Axis::ALL
                .iter()
                .filter(|axis| flags[axis.index()])
                .map(|axis| match axis {
                    Axis::X => "x",
                    Axis::Y => "y",
                    Axis::Z => "z",
                })
                .collect()
        };
        let moves = named(&self.translation);
        let turns = named(&self.rotation);
        match (moves.is_empty(), turns.is_empty()) {
            (_, true) => moves.join(" "),
            (true, false) => format!("no turns {}", turns.join(" ")),
            (false, false) => format!("{}, no turns {}", moves.join(" "), turns.join(" ")),
        }
    }
}

/// An element a lock pins down.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum LockedElement {
    /// A point.
    Point(VertexId),
    /// An edge.
    Edge(LineId),
    /// A face.
    Face(FaceId),
    /// A block.
    Block(BlockId),
}

impl LockedElement {
    /// True for the elements that can turn (all but points).
    pub fn can_turn(self) -> bool {
        !matches!(self, LockedElement::Point(_))
    }

    /// The element's points, each once.
    pub fn points(self, model: &BlockMeshModel) -> Vec<VertexId> {
        let mut points: Vec<VertexId> = match self {
            LockedElement::Point(id) => vec![id],
            LockedElement::Edge(id) => model
                .line(id)
                .map(|line| vec![line.start, line.end])
                .unwrap_or_default(),
            LockedElement::Face(id) => model
                .face(id)
                .map(|face| face.vertices.clone())
                .unwrap_or_default(),
            LockedElement::Block(id) => model
                .block(id)
                .map(|block| block.vertices.to_vec())
                .unwrap_or_default(),
        };
        points.sort();
        points.dedup();
        points
    }

    /// The edges whose directions a rotation lock keeps, as pairs of points: the edge
    /// itself, a face's sides, a block's twelve edges (collapsed ones left out).
    pub fn edge_ends(self, model: &BlockMeshModel) -> Vec<(VertexId, VertexId)> {
        let mut ends = match self {
            LockedElement::Point(_) => Vec::new(),
            LockedElement::Edge(id) => model
                .line(id)
                .map(|line| vec![(line.start, line.end)])
                .unwrap_or_default(),
            LockedElement::Face(id) => model
                .face(id)
                .map(|face| {
                    let n = face.vertices.len();
                    (0..n)
                        .map(|i| (face.vertices[i], face.vertices[(i + 1) % n]))
                        .collect()
                })
                .unwrap_or_default(),
            LockedElement::Block(id) => model
                .block(id)
                .map(|block| {
                    crate::HEX_EDGE_CORNERS
                        .iter()
                        .map(|[i, j]| (block.vertices[*i], block.vertices[*j]))
                        .collect()
                })
                .unwrap_or_default(),
        };
        ends.retain(|(a, b)| a != b);
        ends.sort();
        ends.dedup();
        ends
    }

    /// True if the element exists in `model`.
    pub fn exists(self, model: &BlockMeshModel) -> bool {
        match self {
            LockedElement::Point(id) => model.vertex(id).is_some(),
            LockedElement::Edge(id) => model.line(id).is_some(),
            LockedElement::Face(id) => model.face(id).is_some(),
            LockedElement::Block(id) => model.block(id).is_some(),
        }
    }
}

/// Every locked coordinate of the model: per point, which of x, y, z it keeps (all its
/// elements' translation locks together).
pub fn locked_coordinates(
    model: &BlockMeshModel,
    locks: &BTreeMap<LockedElement, LockAxes>,
) -> BTreeMap<VertexId, [bool; 3]> {
    let mut locked: BTreeMap<VertexId, [bool; 3]> = BTreeMap::new();
    for (element, axes) in locks {
        if !axes.translation.iter().any(|b| *b) {
            continue;
        }
        for point in element.points(model) {
            let flags = locked.entry(point).or_default();
            for (flag, is_locked) in flags.iter_mut().zip(axes.translation) {
                *flag |= is_locked;
            }
        }
    }
    locked
}

/// What no relation may move: the locked coordinates of [`locked_coordinates`] and every
/// coordinate of each anchored point.
pub fn pinned_coordinates(
    model: &BlockMeshModel,
    locks: &BTreeMap<LockedElement, LockAxes>,
) -> BTreeMap<VertexId, [bool; 3]> {
    let mut pinned = locked_coordinates(model, locks);
    for (id, _) in model.iter_anchored() {
        pinned.insert(id, [true; 3]);
    }
    pinned
}
