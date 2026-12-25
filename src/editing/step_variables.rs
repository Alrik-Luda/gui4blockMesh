//! The variables of the model in the step tree: which steps use one, its new name in all of
//! them, and what a new value changes before the steps are done again.
//!
//! The variables themselves are no steps: there is one table for the whole model, and it is
//! the same before the first step as after the last.

use mesh_model::{BlockId, BlockMeshModel};

use super::step_adjustments::Adjustment;
use super::steps::{Placed, Step, StepAction, StepTree, direction_along};

impl StepAction {
    /// Shows `visit` every expression of variables that gives one of its values.
    fn visit_expressions(&mut self, visit: &mut dyn FnMut(&mut String)) {
        for value in self.values_mut() {
            value.expression.iter_mut().for_each(&mut *visit);
        }
        let mut in_place = |placed: &mut Placed| {
            (placed.expressions.iter_mut().flatten()).for_each(&mut *visit);
        };
        for corner in self.corners_mut() {
            corner.placed.iter_mut().for_each(&mut in_place);
        }
        match self {
            StepAction::Block { cells, .. } => cells.links.iter_mut().flatten().for_each(visit),
            StepAction::Extrude { along, .. } => along.link.iter_mut().for_each(visit),
            StepAction::Build(build) => build.place_mut().into_iter().for_each(in_place),
            StepAction::Adjust(adjustment) => {
                if let Adjustment::Snap { plane, .. } = &mut **adjustment {
                    in_place(&mut plane.at);
                }
            }
            StepAction::Relate(relate) => (relate.relations_mut().iter_mut())
                .filter_map(|relation| relation.expression.as_mut())
                .for_each(visit),
            _ => {}
        }
    }
}

impl Step {
    /// Gives its counts for block `id`, now `cells`, that are plain numbers.
    fn set_plain_counts(&mut self, id: BlockId, cells: [u32; 3], model: &BlockMeshModel) {
        let copies = &self.made.copies;
        match &mut self.action {
            StepAction::Block { cells: own, .. } => {
                if let Some(typed) = &mut own.typed {
                    for d in (0..3).filter(|d| own.links[*d].is_none()) {
                        typed[d] = cells[d];
                    }
                }
            }
            StepAction::Extrude { along, .. } if along.link.is_none() && along.typed.is_some() => {
                let block = model.block(id);
                if let Some(d) = block.and_then(|b| direction_along(&b.vertices, copies)) {
                    along.typed = Some(cells[d]);
                }
            }
            StepAction::Adjust(adjustment) => {
                if let Adjustment::Cells { settings, .. } = &mut **adjustment {
                    for (d, count) in settings.counts.iter_mut().enumerate() {
                        if let Some(count) = count.as_mut().filter(|c| c.expression.is_none()) {
                            count.value = f64::from(cells[d]);
                        }
                    }
                }
            }
            _ => {}
        }
    }
}

impl StepTree {
    /// The first step that uses the variable `name`, suppressed ones too.
    pub fn first_use_of_variable(&self, name: &str) -> Option<usize> {
        self.steps().iter().position(|step| {
            let mut is_used = false;
            step.action.clone().visit_expressions(&mut |expression| {
                let names = foam_dict::expressions::names_in(expression);
                is_used |= names.iter().any(|own| own == name);
            });
            is_used
        })
    }

    /// The tree with the variable `old` called `new` in every step.
    pub fn with_variable_renamed(&self, old: &str, new: &str) -> Self {
        self.with_each_changed(|step| {
            step.action.visit_expressions(&mut |expression| {
                *expression = foam_dict::expressions::renamed(expression, old, new);
            });
        })
    }

    /// The tree for new values of variables that turn `before` into `after`. Blocks share
    /// their counts: a plain count a later step gave one of them goes along, or that step
    /// would win over the variable.
    pub fn with_counts_of(&self, before: &BlockMeshModel, after: &BlockMeshModel) -> Self {
        let changed: Vec<(BlockId, [u32; 3])> = (after.iter_blocks())
            .filter(|(id, block)| before.block(*id).is_some_and(|b| b.cells != block.cells))
            .map(|(id, block)| (id, block.cells))
            .collect();
        if changed.is_empty() {
            return self.clone();
        }
        self.with_each_changed(|step| {
            for (id, cells) in &changed {
                if step.sets_cells_of(*id) {
                    step.set_plain_counts(*id, *cells, before);
                }
            }
        })
    }
}
