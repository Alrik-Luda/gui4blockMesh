//! Where the step tree draws its steps and lines, like the commit graph of a version control
//! program: one row per step, a lane for each branch, and a line from every step to those
//! that build on it.
//!
//! A step goes on in the lane of the first step it builds on whose lane is still its own; a
//! step that builds on nothing opens a lane. A step whose lane was taken over by the first
//! step on it reaches the later ones through a lane of its own beside the others, so no line
//! runs through a step it has nothing to do with.

/// A line from a step to one that builds on it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Wire {
    /// The row it starts at.
    pub from: usize,
    /// The row it ends at.
    pub to: usize,
    /// The lane it runs down in between.
    pub lane: usize,
}

/// The lanes of all rows and the lines between them.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct StepLanes {
    /// The lane of each row's step.
    pub rows: Vec<usize>,
    /// The lines.
    pub wires: Vec<Wire>,
    /// How many lanes there are.
    pub n_lanes: usize,
}

/// The stretches of rows each lane is taken for.
#[derive(Default)]
struct Taken(Vec<Vec<(usize, usize)>>);

impl Taken {
    /// Takes the first lane free from row `from` to row `to`.
    fn take_free(&mut self, from: usize, to: usize) -> usize {
        let is_free =
            |stretches: &Vec<(usize, usize)>| stretches.iter().all(|&(a, b)| b < from || to < a);
        let lane = self.0.iter().position(is_free).unwrap_or(self.0.len());
        if lane == self.0.len() {
            self.0.push(Vec::new());
        }
        self.0[lane].push((from, to));
        lane
    }
}

/// Lays out rows that build on the earlier rows `parents` names for each.
pub fn lay_out(parents: &[Vec<usize>]) -> StepLanes {
    let n = parents.len();
    let mut last_child: Vec<usize> = (0..n).collect();
    for (row, on) in parents.iter().enumerate() {
        for parent in on {
            last_child[*parent] = last_child[*parent].max(row);
        }
    }
    let mut taken = Taken::default();
    let mut rows: Vec<usize> = Vec::with_capacity(n);
    // The step in whose lane each row's step goes on, and the lane beside for its later ones.
    let mut taken_over_at: Vec<Option<usize>> = vec![None; n];
    let mut side_lane: Vec<Option<usize>> = vec![None; n];
    for (row, on) in parents.iter().enumerate() {
        let before = on.iter().copied().find(|p| taken_over_at[*p].is_none());
        let lane = match before {
            Some(parent) => {
                let lane = rows[parent];
                taken_over_at[parent] = Some(row);
                // The rest of the parent's stretch is this row's now.
                for stretch in taken.0[lane].iter_mut() {
                    if stretch.0 == parent {
                        stretch.1 = row - 1;
                    }
                }
                taken.0[lane].push((row, last_child[row]));
                if last_child[parent] > row {
                    side_lane[parent] = Some(taken.take_free(parent, last_child[parent]));
                }
                lane
            }
            None => taken.take_free(row, last_child[row]),
        };
        rows.push(lane);
    }
    let wires = parents
        .iter()
        .enumerate()
        .flat_map(|(row, on)| on.iter().map(move |parent| (*parent, row)))
        .map(|(from, to)| {
            let is_after = taken_over_at[from].is_some_and(|taken_at| taken_at < to);
            let lane = side_lane[from].filter(|_| is_after).unwrap_or(rows[from]);
            Wire { from, to, lane }
        })
        .collect();
    StepLanes {
        rows,
        wires,
        n_lanes: taken.0.len(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn four_points_four_edges_and_a_face_lie_as_alrik_drew_them() {
        let parents = [
            vec![],
            vec![],
            vec![],
            vec![],
            vec![0, 1],
            vec![1, 2],
            vec![2, 3],
            vec![0, 3],
            vec![4, 5, 6, 7],
        ];
        let lanes = lay_out(&parents);
        assert_eq!(lanes.rows, [0, 1, 2, 3, 0, 1, 2, 3, 0]);
        let around = lanes.wires.iter().find(|w| (w.from, w.to) == (0, 7));
        assert_eq!(around.unwrap().lane, 4, "beside the others");
        assert_eq!(lanes.n_lanes, 5);
    }

    #[test]
    fn a_chain_stays_in_one_lane_and_a_lane_is_used_again() {
        let lanes = lay_out(&[vec![], vec![0], vec![1], vec![], vec![3]]);
        assert_eq!(lanes.rows, [0; 5]);
        assert_eq!(lanes.n_lanes, 1);
    }

    /// Whatever the steps, no line runs through a step it does not belong to, and lines of
    /// different steps never share a lane in the same rows.
    #[test]
    fn no_line_runs_through_a_strange_step() {
        let mut seed = 7_u64;
        let mut random = |n: usize| {
            seed = seed
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            (seed >> 33) as usize % n
        };
        for _ in 0..200 {
            let parents: Vec<Vec<usize>> = (0..30)
                .map(|row| {
                    let mut on: Vec<usize> = (0..random(5))
                        .filter(|_| row > 0)
                        .map(|_| random(row))
                        .collect();
                    on.sort_unstable();
                    on.dedup();
                    on
                })
                .collect();
            let lanes = lay_out(&parents);
            assert_eq!(
                lanes.wires.len(),
                parents.iter().map(Vec::len).sum::<usize>()
            );
            for wire in &lanes.wires {
                let passed = lanes.rows.iter().enumerate().take(wire.to);
                for (row, lane) in passed.skip(wire.from + 1) {
                    assert_ne!(*lane, wire.lane, "{wire:?} through {row}: {parents:?}");
                }
                for other in &lanes.wires {
                    let overlap = wire.from.max(other.from) + 1 < wire.to.min(other.to);
                    assert!(
                        wire.from == other.from || wire.lane != other.lane || !overlap,
                        "{wire:?} and {other:?}: {parents:?}"
                    );
                }
            }
        }
    }
}
