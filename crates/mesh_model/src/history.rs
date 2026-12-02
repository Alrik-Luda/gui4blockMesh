//! Undo/redo history. One interaction becomes one step made of one or more commands.

use serde::{Deserialize, Serialize};

use crate::command::{CommandError, ModelCommand};
use crate::model::BlockMeshModel;
use text_src::{Message, ReportId};

/// One undoable step: the commands that were applied and the commands that undo them.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct HistoryStep {
    /// Short description for the Edit menu ("Draw face", "Move point").
    pub label: String,
    /// Commands in the order they were applied (the replayable log).
    pub forward: Vec<ModelCommand>,
    /// Inverse commands, already in the order needed to undo (reverse of `forward`).
    pub inverse: Vec<ModelCommand>,
}

/// A step failed; the model was rolled back to how it was before the step.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StepError {
    /// Index of the failing command inside the step.
    pub command_index: usize,
    /// The reason.
    pub error: CommandError,
}

impl StepError {
    /// What went wrong, as a message.
    pub fn message(&self) -> Message<ReportId> {
        Message::new(text_src::report::edit::COMMAND_FAILED)
            .with("index", self.command_index + 1)
            .with_text("reason", self.error.message())
    }
}

impl std::fmt::Display for StepError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.message().resolve())
    }
}

impl std::error::Error for StepError {}

/// Undo and redo stacks.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct History {
    undo_steps: Vec<HistoryStep>,
    redo_steps: Vec<HistoryStep>,
}

impl History {
    /// An empty history.
    pub fn new() -> Self {
        Self::default()
    }

    /// Applies `commands` as one undoable step. All or nothing: if one fails, the ones already
    /// applied are undone, the model is as before, and nothing is recorded.
    ///
    /// Clears the redo stack on success.
    ///
    /// # Errors
    /// [`StepError`] naming the failing command.
    pub fn execute(
        &mut self,
        model: &mut BlockMeshModel,
        label: &str,
        commands: Vec<ModelCommand>,
    ) -> Result<(), StepError> {
        let mut inverse = Vec::with_capacity(commands.len());
        for (index, command) in commands.iter().enumerate() {
            match command.apply(model) {
                Ok(undo) => inverse.push(undo),
                Err(error) => {
                    for undo in inverse.iter().rev() {
                        undo.apply(model)
                            .expect("an inverse of an applied command always applies");
                    }
                    return Err(StepError {
                        command_index: index,
                        error,
                    });
                }
            }
        }
        inverse.reverse();
        self.redo_steps.clear();
        self.undo_steps.push(HistoryStep {
            label: label.to_string(),
            forward: commands,
            inverse,
        });
        Ok(())
    }

    /// Undoes the latest step; returns its label, or `None` if there is nothing to undo.
    pub fn undo(&mut self, model: &mut BlockMeshModel) -> Option<String> {
        let step = self.undo_steps.pop()?;
        for command in &step.inverse {
            command
                .apply(model)
                .expect("an inverse of an applied command always applies");
        }
        let label = step.label.clone();
        self.redo_steps.push(step);
        Some(label)
    }

    /// Redoes the latest undone step; returns its label, or `None` if there is nothing to redo.
    pub fn redo(&mut self, model: &mut BlockMeshModel) -> Option<String> {
        let step = self.redo_steps.pop()?;
        for command in &step.forward {
            command
                .apply(model)
                .expect("a command that applied once applies again after undo");
        }
        let label = step.label.clone();
        self.undo_steps.push(step);
        Some(label)
    }

    /// Label of the step `undo` would undo.
    pub fn undo_label(&self) -> Option<&str> {
        self.undo_steps.last().map(|s| s.label.as_str())
    }

    /// Label of the step `redo` would redo.
    pub fn redo_label(&self) -> Option<&str> {
        self.redo_steps.last().map(|s| s.label.as_str())
    }

    /// Number of undoable steps.
    pub fn n_undo_steps(&self) -> usize {
        self.undo_steps.len()
    }

    /// The replayable log: every applied step, oldest first.
    pub fn iter_log(&self) -> impl Iterator<Item = &HistoryStep> {
        self.undo_steps.iter()
    }

    /// Forgets the undone steps, so they can no longer be redone. For a caller that keeps
    /// its own undo order around this history (the app's selection steps): once something
    /// else is done after an undo, the undone model steps are gone there too.
    pub fn forget_redo(&mut self) {
        self.redo_steps.clear();
    }

    /// Forgets the oldest undoable step, which can then no longer be undone (a history kept
    /// to a limited length).
    pub fn forget_oldest(&mut self) {
        if !self.undo_steps.is_empty() {
            self.undo_steps.remove(0);
        }
    }

    /// Forgets all steps (after an export or when the sidecar is discarded).
    pub fn clear(&mut self) {
        self.undo_steps.clear();
        self.redo_steps.clear();
    }
}
