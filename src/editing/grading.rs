//! Grading layouts worked out for the Edit block window: cells refined toward
//! one wall or both, with a given first cell and a smooth step into a uniform core.

use mesh_model::{GradingEntry, GradingSegment};

/// The share of a direction's cells each refined wall gets: 30 % at each of two walls,
/// half of them at a single wall.
const BOTH_WALLS_CELL_SHARE: f64 = 0.3;
/// See [`BOTH_WALLS_CELL_SHARE`].
const ONE_WALL_CELL_SHARE: f64 = 0.5;

/// Which ends of a direction a layout refines.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Walls {
    /// The start of the direction (local coordinate 0).
    Start,
    /// The end of the direction (local coordinate 1).
    End,
    /// Both ends, symmetrically.
    Both,
}

/// The length of `cells` cells starting with `first` and growing evenly to `last`.
fn wall_length(first: f64, last: f64, cells: u32) -> f64 {
    let ratio = last / first;
    if cells <= 1 {
        return first;
    }
    if (ratio - 1.0).abs() < 1e-12 {
        return first * f64::from(cells);
    }
    let step = ratio.powf(1.0 / f64::from(cells - 1));
    first * (step.powi(cells as i32) - 1.0) / (step - 1.0)
}

/// Segments that put `n_cells` cells along `length` with a first cell of `first_cell` at
/// the chosen `walls`, growing from there to the size of the uniform core in between, so
/// the step into the core is smooth. Each wall gets 30 % of the cells (half of them for a
/// single wall); the core gets the rest.
///
/// # Errors
/// A text for the window when there are too few cells, or when `first_cell` is not smaller
/// than the cells of a uniform division (there would be nothing to refine).
pub fn wall_layout(
    length: f64,
    n_cells: u32,
    first_cell: f64,
    walls: Walls,
) -> Result<GradingEntry, String> {
    let n_walls: u32 = if walls == Walls::Both { 2 } else { 1 };
    let share = if walls == Walls::Both {
        BOTH_WALLS_CELL_SHARE
    } else {
        ONE_WALL_CELL_SHARE
    };
    let wall_cells = ((share * f64::from(n_cells)).round() as u32).max(1);
    if n_cells < n_walls * wall_cells + 1 {
        return Err(format!(
            "Refining {} needs at least {} cells in the direction.",
            if walls == Walls::Both {
                "both walls"
            } else {
                "a wall"
            },
            n_walls + 1
        ));
    }
    let core_cells = n_cells - n_walls * wall_cells;
    if first_cell.is_nan() || first_cell <= 0.0 || first_cell >= length / f64::from(n_cells) {
        return Err(
            "The first cell must be smaller than the cells of a uniform division.".to_string(),
        );
    }
    let core_left = |core_cell: f64| {
        length
            - f64::from(n_walls) * wall_length(first_cell, core_cell, wall_cells)
            - core_cell * f64::from(core_cells)
    };
    let (mut low, mut high) = (first_cell, length / f64::from(core_cells));
    for _ in 0..200 {
        let middle = 0.5 * (low + high);
        if core_left(middle) > 0.0 {
            low = middle;
        } else {
            high = middle;
        }
    }
    let core_cell = 0.5 * (low + high);
    let wall = wall_length(first_cell, core_cell, wall_cells);
    let ratio = core_cell / first_cell;
    let segment = |span: f64, cells: u32, expansion: f64| GradingSegment {
        fraction: span / length,
        cells: f64::from(cells) / f64::from(n_cells),
        expansion,
    };
    let core = segment(length - f64::from(n_walls) * wall, core_cells, 1.0);
    let segments = match walls {
        Walls::Start => vec![segment(wall, wall_cells, ratio), core],
        Walls::End => vec![core, segment(wall, wall_cells, 1.0 / ratio)],
        Walls::Both => vec![
            segment(wall, wall_cells, ratio),
            core,
            segment(wall, wall_cells, 1.0 / ratio),
        ],
    };
    Ok(GradingEntry::Multi(segments))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn steepest(sizes: &[f64]) -> f64 {
        dialects::openfoam14::steepest_step(sizes)
    }

    #[test]
    fn both_walls_start_with_the_first_cell_and_grow_smoothly_into_the_core() {
        let entry = wall_layout(1.0, 40, 0.002, Walls::Both).unwrap();
        assert_eq!(entry.section_cells(40), vec![12, 16, 12]);
        let sizes = entry.cell_sizes(1.0, 40);
        assert!((sizes.iter().sum::<f64>() - 1.0).abs() < 1e-9);
        assert!((sizes[0] - 0.002).abs() < 1e-9 && (sizes[39] - 0.002).abs() < 1e-9);
        assert!(
            (sizes[11] - sizes[12]).abs() < 1e-9,
            "the last wall cell is a core cell"
        );
        assert!(steepest(&sizes) < 1.4, "{}", steepest(&sizes));
    }

    #[test]
    fn one_wall_refines_only_its_end() {
        let start = wall_layout(2.0, 10, 0.01, Walls::Start).unwrap();
        let sizes = start.cell_sizes(2.0, 10);
        assert!((sizes[0] - 0.01).abs() < 1e-9);
        assert!((sizes.iter().sum::<f64>() - 2.0).abs() < 1e-9);
        let end = wall_layout(2.0, 10, 0.01, Walls::End).unwrap();
        let reversed: Vec<f64> = end.cell_sizes(2.0, 10).into_iter().rev().collect();
        for (a, b) in sizes.iter().zip(&reversed) {
            assert!((a - b).abs() < 1e-9);
        }
    }

    #[test]
    fn too_few_cells_or_too_big_a_first_cell_is_refused() {
        assert!(wall_layout(1.0, 2, 0.01, Walls::Both).is_err());
        assert!(wall_layout(1.0, 10, 0.1, Walls::Start).is_err());
        assert!(wall_layout(1.0, 10, 0.0, Walls::Start).is_err());
    }
}
