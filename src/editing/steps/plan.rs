//! The steps that an edit in the view comes to.

use super::{Step, StepOutcome, Told};
use crate::editing::blocks::{block_from_shell, right_handed, shell_around};
use crate::editing::joins::loops_closed_by_edge;
use crate::editing::relations::ConflictPolicy;
use crate::editing::step_pieces::Replaced;
use crate::editing::step_relations::{Relate, relations_lost};
use crate::editing::steps::action::{StepAction, StepCells, StepCorner};
use mesh_model::{BlockMeshModel, ModelCommand, VertexId};

/// New steps carried out one after the other: the steps and the commands that did them.
#[derive(Clone, Debug, Default)]
pub struct NewSteps {
    /// The steps.
    pub steps: Vec<Step>,
    /// The place of the step asked for; one that removes relations can stand before it.
    pub main: usize,
    /// What the relations did.
    pub told: Told,
    /// Their commands together, for one undo step.
    pub commands: Vec<ModelCommand>,
}

impl NewSteps {
    /// Adds the step of a preference if it can be done on `scratch`; true if so.
    fn add_automatic(&mut self, action: StepAction, scratch: &mut BlockMeshModel) -> bool {
        let mut step = Step::automatic(action);
        let commands = step.carry_out(scratch, &mut Replaced::default());
        if step.outcome != StepOutcome::Active {
            return false;
        }
        self.commands.extend(commands);
        self.steps.push(step);
        true
    }
}

/// Works `action` out on `model` and, with `closes_automatically`, the faces and blocks that
/// close with it (new blocks taking `default_cells` where no neighbour decides), each as a
/// step of its own. A relation the action ends, because it does not fit any more or because
/// `policy` breaks those in the way, is removed by a step before it.
///
/// # Errors
/// Why the action itself cannot be done. A closing that cannot be done is left out.
pub fn plan_steps(
    model: &BlockMeshModel,
    action: StepAction,
    closes_automatically: bool,
    default_cells: u32,
    policy: ConflictPolicy,
) -> Result<NewSteps, StepOutcome> {
    let mut scratch = model.clone();
    let mut new = NewSteps::default();
    let mut first = Step::new(action.clone());
    let mut commands = first.carry_out_with(&mut scratch, &mut Replaced::default(), policy);
    if first.outcome != StepOutcome::Active {
        return Err(first.outcome);
    }
    new.told = first.told.clone();
    let is_removal =
        matches!(&action, StepAction::Relate(relate) if matches!(**relate, Relate::Remove(_)));
    let lost = if is_removal {
        Vec::new()
    } else {
        relations_lost(model, &scratch)
    };
    if !lost.is_empty() {
        scratch = model.clone();
        let removal = StepAction::Relate(Box::new(Relate::Remove(lost)));
        new.add_automatic(removal, &mut scratch);
        new.main = new.steps.len();
        first = Step::new(action);
        commands = first.carry_out(&mut scratch, &mut Replaced::default());
        if first.outcome != StepOutcome::Active {
            return Err(first.outcome);
        }
    }
    new.commands.extend(commands);
    let action = first.action.clone();
    new.steps.push(first);
    if !closes_automatically {
        return Ok(new);
    }
    let points: Vec<VertexId> = action.corners().iter().map(|c| c.point).collect();
    let mut faces = Vec::new();
    match &action {
        StepAction::Edge { .. } => {
            for loop_ids in loops_closed_by_edge(&scratch, points[0], points[1]) {
                let n = loop_ids.len();
                let edges = (0..n)
                    .filter_map(|i| scratch.find_line_between(loop_ids[i], loop_ids[(i + 1) % n]))
                    .collect();
                let action = StepAction::Face {
                    corners: loop_ids.iter().copied().map(StepCorner::picked).collect(),
                    edges,
                };
                if new.add_automatic(action, &mut scratch) {
                    faces.push(loop_ids);
                }
            }
        }
        StepAction::Face { .. } => faces.push(points),
        StepAction::Vertex { .. }
        | StepAction::Block { .. }
        | StepAction::Extrude { .. }
        | StepAction::Transform(_)
        | StepAction::Build(_)
        | StepAction::Adjust(_)
        | StepAction::Mark(_)
        | StepAction::Relate(_)
        | StepAction::Delete { .. }
        | StepAction::Outside { .. } => {}
    }
    for loop_ids in faces {
        let shell = scratch
            .find_face_by_loop(&loop_ids)
            .and_then(|face| shell_around(&scratch, face));
        let hex = shell.as_ref().and_then(|shell| {
            let position = |id: VertexId| scratch.vertex(id).map(|v| v.world_position);
            block_from_shell(shell)
                .and_then(|hex| right_handed(hex, position))
                .ok()
        });
        let (Some(shell), Some(hex)) = (shell, hex) else {
            continue;
        };
        let action = StepAction::Block {
            corners: Box::new(hex.map(StepCorner::picked)),
            faces: shell
                .iter()
                .filter_map(|loop_ids| scratch.find_face_by_loop(loop_ids))
                .collect(),
            cells: StepCells {
                fallback: default_cells,
                typed: None,
                links: Default::default(),
            },
        };
        new.add_automatic(action, &mut scratch);
    }
    Ok(new)
}
