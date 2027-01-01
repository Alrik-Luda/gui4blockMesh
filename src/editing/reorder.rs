//! Reorder vertices: a block's corners taken in another order, so
//! a chosen world direction becomes its x1 (and another its x2), or an inside-out block turns
//! right side out, without moving anything. The 24 turns of a cube keep a block's
//! handedness; the 24 mirror images change it. Cell counts and grading follow their
//! directions ([`reordered_block`]).

use glam::DVec3;
use mesh_model::{Block, BlockMeshModel};

use super::replicate::reordered_block;

/// Scores closer than this are the same.
const SAME_SCORE: f64 = 1e-9;

/// The place of corner `i` of a hex on the unit cube, in blockMesh's corner order.
const CORNER_PLACES: [[i8; 3]; 8] = [
    [0, 0, 0],
    [1, 0, 0],
    [1, 1, 0],
    [0, 1, 0],
    [0, 0, 1],
    [1, 0, 1],
    [1, 1, 1],
    [0, 1, 1],
];

/// A symmetry of the cube as a signed permutation: new axis `k` is old axis `axes[k]`,
/// reversed where `signs[k]` is negative.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CubeSymmetry {
    /// The old axis each new axis runs along.
    pub axes: [usize; 3],
    /// +1 or -1 for each new axis.
    pub signs: [i8; 3],
}

impl CubeSymmetry {
    /// All 48: the 24 turns, then the 24 mirror images.
    pub fn all() -> Vec<CubeSymmetry> {
        let perms = [
            [0, 1, 2],
            [1, 2, 0],
            [2, 0, 1],
            [0, 2, 1],
            [2, 1, 0],
            [1, 0, 2],
        ];
        let mut all: Vec<CubeSymmetry> = Vec::new();
        for axes in perms {
            for bits in 0..8u8 {
                let signs = [0, 1, 2].map(|k| if bits >> k & 1 == 1 { -1 } else { 1 });
                all.push(CubeSymmetry { axes, signs });
            }
        }
        all.sort_by_key(|s| s.is_mirror());
        all
    }

    /// True if it turns a block inside out.
    pub fn is_mirror(&self) -> bool {
        let parity = match self.axes {
            [0, 1, 2] | [1, 2, 0] | [2, 0, 1] => 1,
            _ => -1,
        };
        parity * self.signs.iter().map(|s| i32::from(*s)).product::<i32>() < 0
    }

    /// The corner order it gives: new corner `i` is old corner `order[i]`.
    pub fn corner_order(&self) -> [usize; 8] {
        std::array::from_fn(|i| {
            let new = CORNER_PLACES[i];
            let mut old = [0i8; 3];
            for k in 0..3 {
                let coordinate = if self.signs[k] < 0 {
                    1 - new[k]
                } else {
                    new[k]
                };
                old[self.axes[k]] = coordinate;
            }
            CORNER_PLACES
                .iter()
                .position(|p| *p == old)
                .expect("a symmetry maps corners onto corners")
        })
    }
}

/// The mean direction of each block direction of `block` (the sum of its four edges).
pub fn block_axes(model: &BlockMeshModel, block: &Block) -> [DVec3; 3] {
    let p = |i: usize| {
        model
            .vertex(block.vertices[i])
            .map_or(DVec3::ZERO, |v| v.world_position)
    };
    std::array::from_fn(|d| {
        mesh_model::HEX_EDGE_CORNERS[d * 4..d * 4 + 4]
            .iter()
            .map(|[a, b]| p(*b) - p(*a))
            .sum::<DVec3>()
    })
}

/// True if `block` is inside out (its directions form a left-handed set).
pub fn is_inside_out(model: &BlockMeshModel, block: &Block) -> bool {
    let [x1, x2, x3] = block_axes(model, block);
    x1.cross(x2).dot(x3) < 0.0
}

/// `block` reordered so x1 runs as near `x1_target` and x2 as near `x2_target` as the cube's
/// turns allow (perpendicular world axes, say); an inside-out block is also turned right side
/// out. `None` if nothing would change.
pub fn reoriented(
    model: &BlockMeshModel,
    block: &Block,
    x1_target: DVec3,
    x2_target: DVec3,
) -> Option<Block> {
    let axes = block_axes(model, block);
    let units = axes.map(|a| a.normalize_or_zero());
    let wants_mirror = is_inside_out(model, block);
    let score = |symmetry: &CubeSymmetry| {
        let along = |k: usize| units[symmetry.axes[k]] * f64::from(symmetry.signs[k]);
        2.0 * along(0).dot(x1_target.normalize_or_zero())
            + along(1).dot(x2_target.normalize_or_zero())
    };
    // Halfway between two ways round the first counts, whatever the last digits say.
    let mut fitting = (CubeSymmetry::all().into_iter())
        .filter(|s| s.is_mirror() == wants_mirror)
        .map(|s| (score(&s), s));
    let first = fitting.next()?;
    let is_better = |score: f64, best: f64| score > best + SAME_SCORE;
    let (_, best) = fitting.fold(first, |best, next| {
        if is_better(next.0, best.0) {
            next
        } else {
            best
        }
    });
    let order = best.corner_order();
    (order != [0, 1, 2, 3, 4, 5, 6, 7]).then(|| reordered_block(block, order))
}

/// `block` turned right side out (its corners swapped across x1); `None` if it is not inside
/// out.
pub fn right_side_out(model: &BlockMeshModel, block: &Block) -> Option<Block> {
    is_inside_out(model, block).then(|| reordered_block(block, [1, 0, 3, 2, 5, 4, 7, 6]))
}

#[cfg(test)]
mod tests {
    use super::*;

    use crate::test_support::model_of;

    #[test]
    fn there_are_24_turns_and_24_mirror_images() {
        let all = CubeSymmetry::all();
        assert_eq!(all.len(), 48);
        assert_eq!(all.iter().filter(|s| !s.is_mirror()).count(), 24);
        let orders: std::collections::BTreeSet<[usize; 8]> =
            all.iter().map(CubeSymmetry::corner_order).collect();
        assert_eq!(orders.len(), 48, "all different");
    }

    #[test]
    fn a_block_turns_so_x1_runs_along_the_chosen_axis_with_its_cells() {
        let model = model_of(
            "vertices ((0 0 0) (1 0 0) (1 2 0) (0 2 0) (0 0 3) (1 0 3) (1 2 3) (0 2 3));
             blocks (hex (0 1 2 3 4 5 6 7) (4 5 6) simpleGrading (2 1 1));",
        );
        let (_, block) = model.iter_blocks().next().unwrap();
        let turned = reoriented(&model, block, DVec3::Z, DVec3::X).unwrap();
        let axes = block_axes(&model, &turned);
        assert!(axes[0].normalize().dot(DVec3::Z) > 0.999, "{axes:?}");
        assert!(axes[1].normalize().dot(DVec3::X) > 0.999);
        assert_eq!(
            turned.cells,
            [6, 4, 5],
            "the counts go with their directions"
        );
        assert!(
            turned
                .grading
                .entry_for_edge(4)
                .is_close_to(&mesh_model::GradingEntry::Single(2.0)),
            "x2 is the old x1 and keeps its grading: {:?}",
            turned.grading
        );
        assert!(!is_inside_out(&model, &turned));
        assert!(
            reoriented(&model, block, DVec3::X, DVec3::Y).is_none(),
            "already so"
        );

        let inside_out = model_of(
            "vertices ((0 0 0) (1 0 0) (1 1 0) (0 1 0) (0 0 1) (1 0 1) (1 1 1) (0 1 1));
             blocks (hex (1 0 3 2 5 4 7 6) (1 1 1) simpleGrading (1 1 1));",
        );
        let (_, block) = inside_out.iter_blocks().next().unwrap();
        assert!(is_inside_out(&inside_out, block));
        let fixed = right_side_out(&inside_out, block).unwrap();
        assert!(!is_inside_out(&inside_out, &fixed));
    }
}
