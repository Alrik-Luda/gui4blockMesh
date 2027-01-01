//! Carrying out one step on a model.

use super::{Part, Step, StepOutcome, Told, keys_of_parts, points_of_part};
use crate::editing::blocks::{block_changes, commands_to_add_block, right_handed};
use crate::editing::delete::commands_to_delete;
use crate::editing::extrude::commands_to_extrude_onto;
use crate::editing::references::{command_to_remove_references, reference_named};
use crate::editing::relations::ConflictPolicy;
use crate::editing::step_pieces::{Replaced, pieces, taken_away};
use crate::editing::steps::action::StepAction;
use crate::editing::steps::action::count_by;
use crate::editing::variables::{
    cell_links, command_to_drop_bindings_of, command_to_link_cells, commands_to_bind_coordinates,
};
use crate::selection::{ElementKind, element_key};
use glam::DVec3;
use mesh_model::compose::commands_to_add_closed_face;
use mesh_model::{
    Block, BlockId, BlockMeshModel, FaceKind, HEX_EDGE_CORNERS, Line, LineShape, ModelCommand,
    Vertex, VertexId, loop_normal,
};
use std::collections::{BTreeMap, BTreeSet};
use text_src::{Message, ReportId, report};

/// Commands run on a model one after the other, taken back together if one fails.
pub(in crate::editing) struct Run<'a> {
    pub(in crate::editing) model: &'a mut BlockMeshModel,
    /// What happens to relations that are in the way.
    pub(in crate::editing) policy: ConflictPolicy,
    pub(in crate::editing) told: Told,
    pub(in crate::editing) commands: Vec<ModelCommand>,
    pub(in crate::editing) inverses: Vec<ModelCommand>,
}

impl Run<'_> {
    pub(in crate::editing) fn run(
        &mut self,
        commands: Vec<ModelCommand>,
    ) -> Result<(), StepOutcome> {
        for command in commands {
            let inverse = command
                .apply(self.model)
                .map_err(|error| StepOutcome::Refused(error.message()))?;
            self.inverses.push(inverse);
            self.commands.push(command);
        }
        Ok(())
    }

    /// Sets each block to what is given with it.
    fn set_blocks(&mut self, changes: Vec<(BlockId, Block)>) -> Result<(), StepOutcome> {
        let set = (changes.into_iter()).map(|(id, block)| ModelCommand::set_block(id, block));
        self.run(set.collect())
    }

    fn take_back(&mut self) {
        for inverse in self.inverses.drain(..).rev() {
            inverse
                .apply(self.model)
                .expect("an inverse of an applied command always applies");
        }
    }
}

/// A step refused for the reason `id` says.
pub(super) fn refused(id: ReportId) -> StepOutcome {
    StepOutcome::Refused(Message::new(id))
}

/// Deletes the picked elements and references, with the relations on what goes and the
/// variables that gave its values.
pub(super) fn delete(
    run: &mut Run,
    picked: &[Part],
    references: &[String],
) -> Result<(), StepOutcome> {
    let is_there = |name: &String| reference_named(run.model, name).is_some();
    if let (true, Some(name)) = (picked.is_empty(), references.first())
        && !references.iter().any(is_there)
    {
        return Err(StepOutcome::Refused(
            Message::new(report::steps::NO_REFERENCE_NAMED).with("name", name),
        ));
    }
    let keys = |kind: ElementKind| -> Vec<Vec<VertexId>> {
        let all = keys_of_parts(run.model, picked).into_iter();
        all.filter(|(k, _)| *k == kind)
            .flat_map(|(_, keys)| keys)
            .collect()
    };
    let deletion = commands_to_delete(
        run.model,
        &keys(ElementKind::Point),
        &keys(ElementKind::Line),
        &keys(ElementKind::Face),
        &keys(ElementKind::Block),
    );
    run.settle(deletion.commands)?;
    let references = references.iter().cloned().collect();
    let removal = command_to_remove_references(run.model, &references);
    // The relations that hold points on a plane that goes, go with it.
    run.settle(removal.into_iter().collect())
}

/// The direction of a block with `corners` that runs from points to their `copies`: the one
/// it was extruded along.
pub fn direction_along(
    corners: &[VertexId; 8],
    copies: &BTreeMap<VertexId, VertexId>,
) -> Option<usize> {
    let is_copy = |a: VertexId, b: VertexId| copies.get(&a) == Some(&b);
    (HEX_EDGE_CORNERS.iter())
        .position(|[i, j]| {
            let (a, b) = (corners[*i], corners[*j]);
            is_copy(a, b) || is_copy(b, a)
        })
        .map(|edge| edge / 4)
}

/// The blocks that change when block `id` gets `count` cells along its extrusion.
pub(super) fn changes_along(
    model: &BlockMeshModel,
    id: BlockId,
    copies: &BTreeMap<VertexId, VertexId>,
    count: u32,
) -> Result<Vec<(BlockId, Block)>, Message<ReportId>> {
    let Some(block) = model.block(id) else {
        return Ok(Vec::new());
    };
    let Some(direction) = direction_along(&block.vertices, copies) else {
        return Ok(Vec::new());
    };
    let mut cells = block.cells;
    cells[direction] = count;
    block_changes(model, id, cells, &[None, None, None])
}

impl Step {
    /// Carries the step out on `model` and notes what came of it, `replaced` saying what
    /// stands in for elements earlier steps took away; what this one replaces is added.
    /// Returns the commands that did it; none, with `model` as it was, if the step could not
    /// be carried out.
    pub fn carry_out(
        &mut self,
        model: &mut BlockMeshModel,
        replaced: &mut Replaced,
    ) -> Vec<ModelCommand> {
        self.carry_out_with(model, replaced, ConflictPolicy::Refuse)
    }

    /// [`Self::carry_out`] with relations that are in the way treated by `policy`.
    pub(super) fn carry_out_with(
        &mut self,
        model: &mut BlockMeshModel,
        replaced: &mut Replaced,
        policy: ConflictPolicy,
    ) -> Vec<ModelCommand> {
        self.told = Told::default();
        self.n_left_out = 0;
        self.made.pivot = None;
        self.made.removed.clear();
        self.made.pieces.clear();
        self.made.patches.clear();
        if self.is_suppressed {
            self.outcome = StepOutcome::Suppressed;
            return Vec::new();
        }
        let is_missing = |part: &Part| points_of_part(model, *part).is_empty();
        let needs = self.action.uses();
        // What was cut up or joined is worked on as what it is by now; the step itself keeps
        // what it was given.
        let mut given = None;
        if needs.iter().any(is_missing) {
            let one = |part: Part| match replaced.of(model, part).as_slice() {
                [only] => *only,
                _ => part,
            };
            let all = |parts: &[Part]| -> Vec<Part> {
                let by_now = parts.iter().flat_map(|part| {
                    let by_now = replaced.of(model, *part);
                    if by_now.is_empty() {
                        vec![*part]
                    } else {
                        by_now
                    }
                });
                by_now.collect::<BTreeSet<Part>>().into_iter().collect()
            };
            let action = self.action.with_stand_ins(&one, &all);
            given = Some(std::mem::replace(&mut self.action, action));
        }
        let targets = self.action.targets();
        let n_targets = targets.len();
        let gone: Vec<Part> = targets.into_iter().filter(is_missing).collect();
        self.n_left_out = gone.len();
        let mut lacking: Vec<Part> = (self.action.parts().into_iter())
            .filter(is_missing)
            .collect();
        if n_targets > 0 && gone.len() == n_targets {
            lacking.extend(gone);
        }
        let commands = if lacking.is_empty() {
            let mut run = Run {
                model,
                policy,
                told: Told::default(),
                commands: Vec::new(),
                inverses: Vec::new(),
            };
            match self.make(&mut run) {
                Ok(()) => {
                    self.told = std::mem::take(&mut run.told);
                    self.outcome = StepOutcome::Active;
                    self.made.patches = (run.commands.iter())
                        .filter_map(|command| match command {
                            ModelCommand::AddPatch { patch, .. } => Some(patch.name.clone()),
                            _ => None,
                        })
                        .collect();
                    run.commands
                }
                Err(problem) => {
                    run.take_back();
                    self.outcome = problem;
                    Vec::new()
                }
            }
        } else {
            self.outcome = StepOutcome::Missing(lacking);
            Vec::new()
        };
        if let Some(given) = given {
            let mut done = std::mem::replace(&mut self.action, given);
            for (own, done) in self.action.values_mut().into_iter().zip(done.values_mut()) {
                *own = done.clone();
            }
            if let (StepAction::Relate(own), StepAction::Relate(done)) = (&mut self.action, &done) {
                own.take_values(done);
            }
        }
        replaced.extend(&self.made.pieces);
        commands
    }

    /// Makes the new points, then the element.
    pub(super) fn make(&mut self, run: &mut Run) -> Result<(), StepOutcome> {
        let factor =
            dialects::openfoam14::metres_per_dictionary_unit(&run.model.settings().scaling);
        self.place_points(run, factor)?;
        if self.bring(run)? {
            return Ok(());
        }
        match &mut self.action {
            StepAction::Vertex { .. } | StepAction::Outside { .. } => {}
            StepAction::Edge { .. } => self.make_edge(run)?,
            StepAction::Face { .. } => self.make_face(run)?,
            StepAction::Block { .. } => self.make_block(run)?,
            StepAction::Extrude { .. } => self.extrude(run, factor)?,
            StepAction::Transform(transform) => {
                self.made.pivot = Some(transform.carry_out(run, factor)?);
            }
            StepAction::Adjust(adjustment) => adjustment.carry_out(run, factor)?,
            StepAction::Mark(mark) => self.n_left_out += mark.carry_out(run, factor)?,
            StepAction::Relate(relate) => relate.carry_out(run, factor)?,
            StepAction::Delete { picked, references } => {
                delete(run, picked, references)?;
                self.made.removed = taken_away(run.model, &run.commands, &run.inverses);
            }
            StepAction::Build(_) => self.build(run, factor)?,
        }
        // A value set by hand ends the expression that gave it.
        let ended = command_to_drop_bindings_of(run.model, &run.commands);
        run.run(ended.into_iter().collect())
    }

    /// Adds the points the step places, or, for points moved outside the program, moves them.
    pub(super) fn place_points(&self, run: &mut Run, factor: f64) -> Result<(), StepOutcome> {
        for corner in self.action.corners() {
            let Some(placed) = &corner.placed else {
                continue;
            };
            let id = corner.point;
            if let StepAction::Outside { .. } = self.action {
                let Some(vertex) = run.model.vertex(id).cloned() else {
                    continue;
                };
                let mut settings = run.model.settings().clone();
                if settings.point_expressions.remove(&id).is_some() {
                    run.run(vec![ModelCommand::set_settings(settings)])?;
                }
                let vertex = Vertex {
                    world_position: placed.position,
                    is_anchored: vertex.is_anchored || placed.is_anchored,
                    ..vertex
                };
                run.run(vec![ModelCommand::set_vertex(id, vertex)])?;
            } else {
                let vertex = self.vertex_of_file(placed);
                run.run(vec![ModelCommand::add_vertex(id, vertex)])?;
            }
            let expressions: Vec<(usize, String)> = (placed.expressions.iter().enumerate())
                .filter_map(|(axis, e)| Some((axis, e.clone()?)))
                .collect();
            if !expressions.is_empty() {
                let bind = commands_to_bind_coordinates(run.model, id, &expressions, factor)
                    .map_err(StepOutcome::Refused)?;
                run.run(bind)?;
            }
        }
        Ok(())
    }

    /// The points of the step's corners.
    pub(super) fn corner_points(&self) -> Vec<VertexId> {
        self.action.corners().iter().map(|c| c.point).collect()
    }

    pub(super) fn make_edge(&mut self, run: &mut Run) -> Result<(), StepOutcome> {
        let points = self.corner_points();
        if run.model.find_line_between(points[0], points[1]).is_some() {
            return Err(refused(report::create::POINTS_JOINED_ALREADY));
        }
        let id = run.model.allocate_line_id();
        let line = Line {
            start: points[0],
            end: points[1],
            shape: LineShape::Straight,
        };
        let commands = vec![ModelCommand::add_line(id, line)];
        run.run(self.made.with_known_ids(commands))
    }

    pub(super) fn make_face(&mut self, run: &mut Run) -> Result<(), StepOutcome> {
        let points = self.corner_points();
        if run.model.find_face_by_loop(&points).is_some() {
            return Err(refused(report::create::FACE_EXISTS));
        }
        let position = |id: &VertexId| run.model.vertex(*id).map(|v| v.world_position);
        let at: Option<Vec<DVec3>> = points.iter().map(position).collect();
        if at.as_deref().and_then(loop_normal).is_none() {
            return Err(refused(report::create::ON_A_LINE));
        }
        let commands = commands_to_add_closed_face(run.model, &points, FaceKind::Plain);
        run.run(self.made.with_known_ids(commands))
    }

    pub(super) fn make_block(&mut self, run: &mut Run) -> Result<(), StepOutcome> {
        let StepAction::Block { corners, cells, .. } = &mut self.action else {
            return Ok(());
        };
        let vertices: [VertexId; 8] = std::array::from_fn(|i| corners[i].point);
        if run.model.find_block_by_corners(&vertices).is_some() {
            return Err(refused(report::create::BLOCK_EXISTS));
        }
        right_handed(vertices, |id| {
            run.model.vertex(id).map(|v| v.world_position)
        })
        .map_err(StepOutcome::Refused)?;
        let commands = commands_to_add_block(run.model, vertices, cells.fallback);
        run.run(self.made.with_known_ids(commands))?;
        let id = self.made.blocks[&element_key(&vertices)];
        let Some(typed) = &mut cells.typed else {
            return Ok(());
        };
        for (count, link) in typed.iter_mut().zip(&cells.links) {
            *count = count_by(run.model.settings(), *count, link.as_deref())?;
        }
        let changes = block_changes(run.model, id, *typed, &[None, None, None])
            .map_err(StepOutcome::Refused)?;
        run.set_blocks(changes)?;
        let link = command_to_link_cells(run.model, id, &cells.links, *typed);
        run.run(link.into_iter().collect())
    }

    pub(super) fn extrude(&mut self, run: &mut Run, factor: f64) -> Result<(), StepOutcome> {
        let StepAction::Extrude {
            faces,
            depth,
            toward,
            along,
        } = &mut self.action
        else {
            return Ok(());
        };
        depth.follow(run.model.settings(), factor)?;
        if depth.value.is_nan() || depth.value <= 0.0 {
            return Err(refused(report::extrude::DEPTH_NOT_POSITIVE));
        }
        let (depth, known) = (depth.value, &self.made.copies);
        let extruded =
            commands_to_extrude_onto(run.model, faces, depth, *toward, along.fallback, known)
                .map_err(StepOutcome::Refused)?;
        self.n_left_out = faces.len() - extruded.blocks.len();
        for copy in &extruded.copies {
            self.made.copies.insert(copy.corner, copy.copy);
        }
        self.made.outer = extruded.outer_faces;
        run.run(self.made.with_known_ids(extruded.commands))?;
        let Some(typed) = &mut along.typed else {
            return Ok(());
        };
        *typed = count_by(run.model.settings(), *typed, along.link.as_deref())?;
        for corners in extruded.blocks {
            let id = self.made.blocks[&element_key(&corners)];
            let changes = changes_along(run.model, id, &self.made.copies, *typed)
                .map_err(StepOutcome::Refused)?;
            run.set_blocks(changes)?;
            let Some(block) = run.model.block(id).cloned() else {
                continue;
            };
            let mut links = cell_links(run.model, id);
            if let Some(direction) = direction_along(&block.vertices, &self.made.copies) {
                links[direction].clone_from(&along.link);
            }
            let link = command_to_link_cells(run.model, id, &links, block.cells);
            run.run(link.into_iter().collect())?;
        }
        Ok(())
    }

    /// Does what a building tool did; notes what became of the elements it took away.
    pub(super) fn build(&mut self, run: &mut Run, factor: f64) -> Result<(), StepOutcome> {
        let StepAction::Build(build) = &mut self.action else {
            return Ok(());
        };
        let built = build.work_out(run.model, factor)?;
        let (origins, ids) = self.made.with_known_points(built.origins);
        let mut commands = built.commands;
        for command in &mut commands {
            command.rename_points(&ids);
        }
        let commands = self.made.with_known_ids(commands);
        run.settle(commands)?;
        let known = |id: &VertexId| ids.get(id).copied().unwrap_or(*id);
        let known_key =
            |key: &Vec<VertexId>| element_key(&key.iter().map(known).collect::<Vec<VertexId>>());
        self.made.picks = (built.picks.iter())
            .map(|(kind, keys)| (*kind, keys.iter().map(known_key).collect()))
            .collect();
        self.n_left_out += built.n_left_out;
        let gone = taken_away(run.model, &run.commands, &run.inverses);
        self.made.pieces = pieces(run.model, &run.commands, &gone, &origins, &built.stand_ins);
        self.made.removed = gone;
        Ok(())
    }
}
