//! Snapping for the move tool: the grid's step, rounding to it, and making
//! points that land on others share their position exactly.
//!
//! The grid follows the zoom in steps of 1, ½ and ⅒ of a decade (… 10, 5, 1, 0.5, 0.1,
//! 0.05 …) in the dictionary's units. Every step divides the one before it, so zooming in
//! only adds grid lines and snap marks; none moves and no irrational value appears.

use std::collections::{BTreeSet, HashMap};

use glam::DVec3;
use mesh_model::{BlockMeshModel, ModelCommand, VertexId};

use super::transform::commands_to_move;

/// The grid step, in dictionary units, for a view that shows one unit as `px_per_unit`
/// pixels: the finest step of the sequence 1, ½, ⅒ (times a power of ten) whose marks are
/// at least `min_spacing_px` apart.
pub fn grid_step(px_per_unit: f64, min_spacing_px: f64) -> f64 {
    if !(px_per_unit.is_finite() && px_per_unit > 0.0) {
        return 1.0;
    }
    let needed = min_spacing_px / px_per_unit;
    let decade = 10f64.powf(needed.log10().floor());
    [decade, 5.0 * decade, 10.0 * decade]
        .into_iter()
        .find(|step| *step >= needed * (1.0 - 1e-12))
        .unwrap_or(10.0 * decade)
}

/// The next coarser step of the grid sequence after `step` (½ after ⅒, 1 after ½): its
/// lines are drawn stronger.
pub fn coarser_step(step: f64) -> f64 {
    let decade = 10f64.powf(step.log10().floor());
    if (step / decade - 1.0).abs() < 1e-9 {
        step * 5.0
    } else {
        step * 2.0
    }
}

/// `value` rounded to the nearest multiple of `step`.
pub fn round_to_step(value: f64, step: f64) -> f64 {
    if step > 0.0 {
        (value / step).round() * step
    } else {
        value
    }
}

/// True if `value` is a multiple of `step` (within rounding).
pub fn is_multiple_of(value: f64, step: f64) -> bool {
    let ratio = value / step;
    (ratio - ratio.round()).abs() < 1e-6
}

/// The commands that move `points` by `delta` like [`commands_to_move`], then give every
/// moved point that lands within `tolerance` of a point that stays exactly that point's
/// coordinates, so the two share one position from then on (a snap onto a point; the sum
/// of position and move is otherwise off by rounding).
pub fn commands_to_move_onto_points(
    model: &BlockMeshModel,
    points: &BTreeSet<VertexId>,
    delta: DVec3,
    tolerance: f64,
) -> Vec<ModelCommand> {
    let mut commands = commands_to_move(model, points, delta);
    if tolerance <= 0.0 {
        return commands;
    }
    let cell = |p: DVec3| {
        let c = p / (tolerance * 4.0);
        (c.x.floor() as i64, c.y.floor() as i64, c.z.floor() as i64)
    };
    let mut staying: HashMap<(i64, i64, i64), Vec<DVec3>> = HashMap::new();
    for (id, vertex) in model.iter_vertices() {
        if !points.contains(&id) {
            staying
                .entry(cell(vertex.world_position))
                .or_default()
                .push(vertex.world_position);
        }
    }
    let nearest_staying = |p: DVec3| -> Option<DVec3> {
        let (x, y, z) = cell(p);
        let mut best: Option<(f64, DVec3)> = None;
        for dx in -1..=1 {
            for dy in -1..=1 {
                for dz in -1..=1 {
                    for q in staying.get(&(x + dx, y + dy, z + dz)).into_iter().flatten() {
                        let d = p.distance(*q);
                        if d <= tolerance && best.is_none_or(|(bd, _)| d < bd) {
                            best = Some((d, *q));
                        }
                    }
                }
            }
        }
        best.map(|(_, q)| q)
    };
    for command in &mut commands {
        if let ModelCommand::SetVertex { vertex, .. } = command
            && let Some(exact) = nearest_staying(vertex.world_position)
        {
            vertex.world_position = exact;
        }
    }
    commands
}

#[cfg(test)]
mod tests {
    use mesh_model::{History, Vertex};

    use super::*;

    #[test]
    fn the_grid_step_goes_one_half_tenth_and_never_moves_a_mark() {
        assert_eq!(grid_step(20.0, 12.0), 1.0);
        assert_eq!(grid_step(30.0, 12.0), 0.5);
        assert_eq!(grid_step(100.0, 12.0), 0.5);
        assert_eq!(grid_step(130.0, 12.0), 0.1);
        assert_eq!(grid_step(2.0, 12.0), 10.0);
        let mut previous = grid_step(1.0, 12.0);
        for k in 1..60 {
            let step = grid_step(1.25f64.powi(k), 12.0);
            assert!(step <= previous);
            assert!(is_multiple_of(previous, step), "{previous} / {step}");
            previous = step;
        }
        assert_eq!(coarser_step(0.1), 0.5);
        assert_eq!(coarser_step(0.5), 1.0);
        assert_eq!(round_to_step(0.74, 0.5), 0.5);
    }

    #[test]
    fn a_point_moved_onto_another_takes_its_exact_coordinates() {
        let mut model = BlockMeshModel::new();
        let (a, b) = (model.allocate_vertex_id(), model.allocate_vertex_id());
        let target = DVec3::new(0.1, 0.7, 0.3);
        let start = DVec3::new(0.2, 0.3, 0.9);
        History::new()
            .execute(
                &mut model,
                "setup",
                vec![
                    ModelCommand::add_vertex(a, Vertex::at(target)),
                    ModelCommand::add_vertex(b, Vertex::at(start)),
                ],
            )
            .unwrap();
        let moved: BTreeSet<VertexId> = [b].into();
        let commands = commands_to_move_onto_points(&model, &moved, target - start, 1e-9);
        let ModelCommand::SetVertex { vertex, .. } = &commands[0] else {
            panic!("a point move");
        };
        assert_eq!(vertex.world_position, target, "bit for bit");
        let far = commands_to_move_onto_points(&model, &moved, DVec3::X, 1e-9);
        let ModelCommand::SetVertex { vertex, .. } = &far[0] else {
            panic!("a point move");
        };
        assert_eq!(vertex.world_position, start + DVec3::X);
    }
}
