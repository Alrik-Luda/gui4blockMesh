//! The model's size, and when two positions count as one place.
//!
//! One size for every job that needs one: the relation solver's residuals, the checks that
//! find coincident points, Pattern and Merge joining points, and variable bindings telling
//! whether an edit moved a bound coordinate. Two positions closer than
//! [`same_position_tolerance`] are the same place everywhere, so no two parts of the
//! program can disagree about it.

use crate::BlockMeshModel;

/// The share of the model's size below which two positions are the same place.
pub const SAME_POSITION_SHARE: f64 = 1e-9;

/// The size of the model: the diagonal of the box around its points (1 for a model of one
/// point or none). Lengths in residuals are shares of it, so a millimetre model and a
/// kilometre model are solved to the same relative precision.
pub fn model_scale(model: &BlockMeshModel) -> f64 {
    let mut points = model.iter_vertices().map(|(_, v)| v.world_position);
    let Some(first) = points.next() else {
        return 1.0;
    };
    let (min, max) = points.fold((first, first), |(min, max), p| (min.min(p), max.max(p)));
    let diagonal = (max - min).length();
    if diagonal > 0.0 && diagonal.is_finite() {
        diagonal
    } else {
        1.0
    }
}

/// The distance below which two positions in `model` are the same place: its size times
/// [`SAME_POSITION_SHARE`].
pub fn same_position_tolerance(model: &BlockMeshModel) -> f64 {
    SAME_POSITION_SHARE * model_scale(model)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{ModelCommand, Vertex};
    use glam::DVec3;

    fn model_at(positions: &[DVec3]) -> BlockMeshModel {
        let mut model = BlockMeshModel::new();
        let commands = positions
            .iter()
            .map(|p| ModelCommand::add_vertex(model.allocate_vertex_id(), Vertex::at(*p)))
            .collect();
        crate::History::new()
            .execute(&mut model, "test", commands)
            .unwrap();
        model
    }

    #[test]
    fn the_tolerance_follows_the_model_size_not_its_distance_from_the_origin() {
        let near = model_at(&[DVec3::ZERO, DVec3::new(3.0, 4.0, 0.0)]);
        let far = model_at(&[
            DVec3::splat(1.0e4),
            DVec3::splat(1.0e4) + DVec3::new(3.0, 4.0, 0.0),
        ]);
        assert_eq!(model_scale(&near), 5.0);
        assert_eq!(same_position_tolerance(&near), 5.0 * SAME_POSITION_SHARE);
        assert!((same_position_tolerance(&far) - same_position_tolerance(&near)).abs() < 1e-18);
        // An empty model has size 1.
        assert_eq!(model_scale(&BlockMeshModel::new()), 1.0);
    }
}
