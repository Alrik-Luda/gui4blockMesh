//! Variables and what they give: point coordinates, cell counts and dimension values.
//!
//! The model keeps the variables (name and expression, in dictionary units) and, for each
//! value given by an expression, the expression with the value it gave last
//! ([`mesh_model::Bound`]). Applying the variables works every expression out again and
//! sets what it gives: a coordinate moves its point (the curves at it follow), a cell count
//! goes through [`block_changes`] (so neighbours sharing that direction follow), a
//! dimension takes its value and the relations move the model to it. An edit that leaves a
//! bound coordinate or count at another value ends that binding
//! ([`command_to_drop_broken_bindings`]): it was changed by hand.

use std::collections::BTreeSet;

use foam_dict::expressions::{Values, evaluate, evaluate_variables};
use mesh_model::{BlockId, BlockMeshModel, Bound, ModelCommand, Variable, VertexId};
use text_src::{Message, ReportId};

use super::apply_to_scratch;
use super::blocks::block_changes;
use super::transform::commands_to_move;

/// The variables of `model` as (name, expression) pairs.
pub fn variable_pairs(variables: &[Variable]) -> Vec<(String, String)> {
    variables
        .iter()
        .map(|v| (v.name.clone(), v.expression.clone()))
        .collect()
}

/// The values of `variables`.
///
/// # Errors
/// The first variable that fails, and why.
pub fn variable_values(variables: &[Variable]) -> Result<Values, (String, Message<ReportId>)> {
    evaluate_variables(&variable_pairs(variables))
}

/// A dimension's value from its expression's result `value`: degrees to radians for an
/// angle, dictionary units to metres (`factor` metres each) for a length, squared for an
/// area, a ratio as it is.
pub fn relation_value(kind: mesh_model::RelationKind, value: f64, factor: f64) -> f64 {
    kind.value_unit().from_shown(value, factor)
}

/// The commands that make `variables` the model's and set everything given by an
/// expression to what it gives now (`factor` metres per dictionary unit).
///
/// # Errors
/// The first variable or expression that fails: its name (a variable's, or `point v3 x`
/// and the like) and why.
pub fn commands_to_apply_variables(
    model: &BlockMeshModel,
    variables: Vec<Variable>,
    factor: f64,
) -> Result<Vec<ModelCommand>, (String, Message<ReportId>)> {
    let values = variable_values(&variables)?;
    let mut settings = model.settings().clone();
    settings.variables = variables;
    for relation in settings.relations.iter_mut() {
        if let Some(expression) = &relation.expression {
            let value = evaluate(expression, &values)
                .map_err(|e| (relation.kind.label(), e))?
                .value();
            relation.value = relation_value(relation.kind, value, factor);
        }
    }
    let mut moves: Vec<(VertexId, usize, f64)> = Vec::new();
    for (point, bounds) in settings.point_expressions.iter_mut() {
        for (axis, bound) in bounds.iter_mut().enumerate() {
            if let Some(bound) = bound {
                let value = evaluate(&bound.expression, &values)
                    .map_err(|e| (format!("{point} {}", ["x", "y", "z"][axis]), e))?
                    .value();
                bound.value = value * factor;
                moves.push((*point, axis, bound.value));
            }
        }
    }
    let mut counts: Vec<(BlockId, usize, u32)> = Vec::new();
    for (block, bounds) in settings.cell_expressions.iter_mut() {
        for (direction, bound) in bounds.iter_mut().enumerate() {
            if let Some(bound) = bound {
                let value = evaluate(&bound.expression, &values)
                    .map_err(|e| (format!("{block} x{}", direction + 1), e))?
                    .value();
                let cells = value.round().max(1.0);
                bound.value = cells;
                counts.push((*block, direction, cells as u32));
            }
        }
    }
    let mut scratch = model.clone();
    let mut commands = vec![ModelCommand::set_settings(settings)];
    apply_to_scratch(&mut scratch, &commands).map_err(|e| (String::new(), e))?;
    for (block, direction, cells) in counts {
        let Some(current) = scratch.block(block).map(|b| b.cells) else {
            continue;
        };
        if current[direction] == cells {
            continue;
        }
        let mut wanted = current;
        wanted[direction] = cells;
        let changes = block_changes(&scratch, block, wanted, &[None, None, None])
            .map_err(|e| (block.to_string(), e))?;
        let step: Vec<ModelCommand> = changes
            .into_iter()
            .map(|(id, block)| ModelCommand::set_block(id, block))
            .collect();
        apply_to_scratch(&mut scratch, &step).map_err(|e| (block.to_string(), e))?;
        commands.extend(step);
    }
    for (point, axis, value) in moves {
        let Some(at) = scratch.vertex(point).map(|v| v.world_position) else {
            continue;
        };
        if at[axis] == value {
            continue;
        }
        let mut delta = glam::DVec3::ZERO;
        delta[axis] = value - at[axis];
        let step = commands_to_move(&scratch, &BTreeSet::from([point]), delta);
        apply_to_scratch(&mut scratch, &step).map_err(|e| (point.to_string(), e))?;
        commands.extend(step);
    }
    Ok(commands)
}

/// The commands that give coordinate `axis` of `point` by `expression` (dictionary units,
/// `factor` metres each) and move the point there; a plain number ends the binding and
/// just moves it.
///
/// # Errors
/// What the expression's evaluation says.
pub fn commands_to_bind_coordinate(
    model: &BlockMeshModel,
    point: VertexId,
    axis: usize,
    expression: &str,
    factor: f64,
) -> Result<Vec<ModelCommand>, Message<ReportId>> {
    let values = variable_values(&model.settings().variables).map_err(|(_, e)| e)?;
    let value = evaluate(expression, &values)?.value() * factor;
    let mut settings = model.settings().clone();
    let is_bound = !foam_dict::expressions::names_in(expression).is_empty();
    let entry = settings.point_expressions.entry(point).or_default();
    entry[axis] = is_bound.then(|| Bound {
        expression: expression.trim().to_string(),
        value,
    });
    if entry.iter().all(Option::is_none) {
        settings.point_expressions.remove(&point);
    }
    let mut commands = vec![ModelCommand::set_settings(settings)];
    if let Some(at) = model.vertex(point).map(|v| v.world_position) {
        let mut delta = glam::DVec3::ZERO;
        delta[axis] = value - at[axis];
        if delta != glam::DVec3::ZERO {
            commands.extend(commands_to_move(model, &BTreeSet::from([point]), delta));
        }
    }
    Ok(commands)
}

/// [`commands_to_bind_coordinate`] for several `coordinates` (axis and expression) of one
/// point.
///
/// # Errors
/// What the evaluation of the first expression that fails says.
pub fn commands_to_bind_coordinates(
    model: &BlockMeshModel,
    point: VertexId,
    coordinates: &[(usize, String)],
    factor: f64,
) -> Result<Vec<ModelCommand>, Message<ReportId>> {
    let mut scratch = model.clone();
    let mut commands = Vec::new();
    for (axis, expression) in coordinates {
        let step = commands_to_bind_coordinate(&scratch, point, *axis, expression, factor)?;
        apply_to_scratch(&mut scratch, &step)?;
        commands.extend(step);
    }
    Ok(commands)
}

/// The expressions that give the cells of `block`, per direction.
pub fn cell_links(model: &BlockMeshModel, block: BlockId) -> [Option<String>; 3] {
    let bounds = model.settings().cell_expressions.get(&block);
    std::array::from_fn(|d| Some(bounds?[d].as_ref()?.expression.clone()))
}

/// The settings command that keeps `links` as the expressions giving the cells of `block`,
/// which are `cells`; `None` if they are its expressions already.
pub fn command_to_link_cells(
    model: &BlockMeshModel,
    block: BlockId,
    links: &[Option<String>; 3],
    cells: [u32; 3],
) -> Option<ModelCommand> {
    if *links == cell_links(model, block) {
        return None;
    }
    let mut settings = model.settings().clone();
    if links.iter().all(Option::is_none) {
        settings.cell_expressions.remove(&block);
    } else {
        let bounds = std::array::from_fn(|d| {
            links[d].as_ref().map(|expression| Bound {
                expression: expression.clone(),
                value: f64::from(cells[d]),
            })
        });
        settings.cell_expressions.insert(block, bounds);
    }
    Some(ModelCommand::set_settings(settings))
}

/// `variables` of `model` with the one at `index` called `name`, and the model's settings
/// with every expression that uses it saying so.
pub fn rename_variable(
    model: &BlockMeshModel,
    index: usize,
    name: &str,
) -> (BlockMeshModel, Vec<Variable>) {
    let mut settings = model.settings().clone();
    let old = settings.variables[index].name.clone();
    let rename = |expression: &mut String| {
        *expression = foam_dict::expressions::renamed(expression, &old, name);
    };
    settings.variables[index].name = name.to_string();
    for variable in &mut settings.variables {
        rename(&mut variable.expression);
    }
    for relation in &mut settings.relations {
        relation.expression.iter_mut().for_each(rename);
    }
    for bounds in settings.point_expressions.values_mut() {
        for bound in bounds.iter_mut().flatten() {
            rename(&mut bound.expression);
        }
    }
    for bounds in settings.cell_expressions.values_mut() {
        for bound in bounds.iter_mut().flatten() {
            rename(&mut bound.expression);
        }
    }
    let variables = settings.variables.clone();
    let mut renamed = model.clone();
    // Settings alone always apply: nothing in the mesh changes with them.
    let _ = apply_to_scratch(&mut renamed, &[ModelCommand::set_settings(settings)]);
    (renamed, variables)
}

/// [`command_to_drop_broken_bindings`] for what `commands`, run on `model` already, can have
/// changed: the bindings of the points and blocks they set or took away.
pub fn command_to_drop_bindings_of(
    model: &BlockMeshModel,
    commands: &[ModelCommand],
) -> Option<ModelCommand> {
    let settings = model.settings();
    let is_touched = commands.iter().any(|command| match command {
        ModelCommand::SetVertex { id, .. } | ModelCommand::RemoveVertex { id } => {
            settings.point_expressions.contains_key(id)
        }
        ModelCommand::SetBlock { id, .. } | ModelCommand::RemoveBlock { id } => {
            settings.cell_expressions.contains_key(id)
        }
        _ => false,
    });
    is_touched
        .then(|| command_to_drop_broken_bindings(model))
        .flatten()
}

/// The settings command that ends every binding `model` no longer keeps: a coordinate or
/// count an edit left at another value, or of a point or block that is gone. `None` if
/// every binding still holds.
pub fn command_to_drop_broken_bindings(model: &BlockMeshModel) -> Option<ModelCommand> {
    let settings = model.settings();
    if settings.point_expressions.is_empty() && settings.cell_expressions.is_empty() {
        return None;
    }
    let tolerance = mesh_model::same_position_tolerance(model);
    let mut new = settings.clone();
    let mut is_changed = false;
    new.point_expressions.retain(|point, bounds| {
        let Some(at) = model.vertex(*point).map(|v| v.world_position) else {
            is_changed = true;
            return false;
        };
        for (axis, bound) in bounds.iter_mut().enumerate() {
            if bound
                .as_ref()
                .is_some_and(|b| (b.value - at[axis]).abs() > tolerance)
            {
                *bound = None;
                is_changed = true;
            }
        }
        bounds.iter().any(Option::is_some)
    });
    new.cell_expressions.retain(|block, bounds| {
        let Some(cells) = model.block(*block).map(|b| b.cells) else {
            is_changed = true;
            return false;
        };
        for (direction, bound) in bounds.iter_mut().enumerate() {
            if bound
                .as_ref()
                .is_some_and(|b| b.value != f64::from(cells[direction]))
            {
                *bound = None;
                is_changed = true;
            }
        }
        bounds.iter().any(Option::is_some)
    });
    is_changed.then(|| ModelCommand::set_settings(new))
}

#[cfg(test)]
mod tests {
    use super::*;
    use dialects::Dialect;

    fn unit_cube() -> BlockMeshModel {
        dialects::openfoam14::OpenFoam14
            .read(
                "vertices ((0 0 0) (1 0 0) (1 1 0) (0 1 0) (0 0 1) (1 0 1) (1 1 1) (0 1 1)); \
                 blocks (hex (0 1 2 3 4 5 6 7) (2 3 4) simpleGrading (1 1 1));",
                &foam_dict::NoIncludes,
            )
            .unwrap()
            .model
    }

    fn variable(name: &str, expression: &str) -> Variable {
        Variable {
            name: name.to_string(),
            expression: expression.to_string(),
        }
    }

    #[test]
    fn a_bound_coordinate_and_count_follow_their_variable_and_a_move_ends_the_binding() {
        let mut model = unit_cube();
        let set = commands_to_apply_variables(&model, vec![variable("L", "1")], 1.0).unwrap();
        apply_to_scratch(&mut model, &set).unwrap();
        let point = model.iter_vertices().nth(1).unwrap().0;
        let block = model.iter_blocks().next().unwrap().0;
        let bind = commands_to_bind_coordinate(&model, point, 0, "2*L", 1.0).unwrap();
        apply_to_scratch(&mut model, &bind).unwrap();
        assert_eq!(model.vertex(point).unwrap().world_position.x, 2.0);
        let links = [Some("10*L".to_string()), None, None];
        let mut wanted = model.block(block).unwrap().clone();
        wanted.cells[0] = 10;
        let cells = [
            command_to_link_cells(&model, block, &links, wanted.cells).unwrap(),
            ModelCommand::set_block(block, wanted),
        ];
        apply_to_scratch(&mut model, &cells).unwrap();
        assert_eq!(cell_links(&model, block), links);
        assert_eq!(model.block(block).unwrap().cells[0], 10);

        let again = commands_to_apply_variables(&model, vec![variable("L", "1.5")], 1.0).unwrap();
        apply_to_scratch(&mut model, &again).unwrap();
        assert_eq!(
            model.vertex(point).unwrap().world_position.x,
            3.0,
            "x = 2 L"
        );
        assert_eq!(model.block(block).unwrap().cells[0], 15, "cells = 10 L");
        assert!(
            command_to_drop_broken_bindings(&model).is_none(),
            "all still hold"
        );

        let by_hand = commands_to_move(&model, &BTreeSet::from([point]), glam::DVec3::X);
        apply_to_scratch(&mut model, &by_hand).unwrap();
        let drop = command_to_drop_broken_bindings(&model).expect("the move broke one");
        apply_to_scratch(&mut model, &[drop]).unwrap();
        assert!(!model.settings().point_expressions.contains_key(&point));
        assert!(
            model.settings().cell_expressions.contains_key(&block),
            "the count stays"
        );
    }

    #[test]
    fn a_variable_that_does_not_evaluate_is_named() {
        let model = unit_cube();
        let (name, _) =
            commands_to_apply_variables(&model, vec![variable("H", "2*W")], 1.0).unwrap_err();
        assert_eq!(name, "H");
    }
}
