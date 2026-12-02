//! Small geometry helpers that the model, the dialect and the app all lean on: the three
//! world axes and the normal of a loop of points.

use glam::DVec3;
use serde::{Deserialize, Serialize};
use text_src::labels;

/// A coordinate axis of the world.
///
/// The transform locks, the relations along an axis and the locks of single coordinates
/// all speak this one language, so `Axis::X` means the same thing everywhere.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum Axis {
    /// The x axis.
    X,
    /// The y axis.
    Y,
    /// The z axis.
    Z,
}

impl Axis {
    /// All three, in order.
    pub const ALL: [Axis; 3] = [Axis::X, Axis::Y, Axis::Z];

    /// The unit vector along the axis.
    pub fn vector(self) -> DVec3 {
        match self {
            Axis::X => DVec3::X,
            Axis::Y => DVec3::Y,
            Axis::Z => DVec3::Z,
        }
    }

    /// The axis name in capitals.
    pub fn label(self) -> &'static str {
        match self {
            Axis::X => "X",
            Axis::Y => "Y",
            Axis::Z => "Z",
        }
    }

    /// The plane perpendicular to the axis, named by the two axes in it.
    pub fn plane_label(self) -> &'static str {
        match self {
            Axis::X => text_src::label(labels::axes::YZ_PLANE),
            Axis::Y => text_src::label(labels::axes::XZ_PLANE),
            Axis::Z => text_src::label(labels::axes::XY_PLANE),
        }
    }

    /// The axis's position in a vector (0, 1, 2).
    pub fn index(self) -> usize {
        match self {
            Axis::X => 0,
            Axis::Y => 1,
            Axis::Z => 2,
        }
    }

    /// The axis at position `index` (0, 1, 2) of a vector; `None` beyond.
    pub fn from_index(index: usize) -> Option<Axis> {
        Axis::ALL.get(index).copied()
    }
}

/// The unit normal of the loop through `positions` (Newell's method, which works for any
/// order of 3 points and for 4 points in loop order, flat or a little warped); `None` if
/// they lie on a line.
///
/// Newell adds up the projected areas of the loop on the three coordinate planes, so a
/// slightly twisted quad still gets the normal it "mostly" has instead of the whim of
/// whichever three corners were picked.
pub fn loop_normal(positions: &[DVec3]) -> Option<DVec3> {
    let n = positions.len();
    let mut normal = DVec3::ZERO;
    for i in 0..n {
        let (p, q) = (positions[i], positions[(i + 1) % n]);
        normal += DVec3::new(
            (p.y - q.y) * (p.z + q.z),
            (p.z - q.z) * (p.x + q.x),
            (p.x - q.x) * (p.y + q.y),
        );
    }
    let length = normal.length();
    (length
        > 1e-12
            * positions
                .iter()
                .map(|p| p.length())
                .sum::<f64>()
                .max(1e-300))
    .then(|| normal / length)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn axes_know_their_place_and_their_vector() {
        for (index, axis) in Axis::ALL.into_iter().enumerate() {
            assert_eq!(axis.index(), index);
            assert_eq!(Axis::from_index(index), Some(axis));
            assert_eq!(axis.vector()[index], 1.0);
        }
        assert_eq!(Axis::from_index(3), None);
        assert_eq!(Axis::Z.plane_label(), "XY plane");
    }

    #[test]
    fn the_loop_normal_follows_the_right_hand_and_skips_lines() {
        let square = [DVec3::ZERO, DVec3::X, DVec3::new(1.0, 1.0, 0.0), DVec3::Y];
        assert_eq!(loop_normal(&square), Some(DVec3::Z));
        let reversed: Vec<DVec3> = square.iter().rev().copied().collect();
        assert_eq!(loop_normal(&reversed), Some(-DVec3::Z));
        assert_eq!(loop_normal(&[DVec3::ZERO, DVec3::X, DVec3::X * 2.0]), None);
    }
}
