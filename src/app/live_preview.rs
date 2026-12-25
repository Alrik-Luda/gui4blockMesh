//! An edit shown in the model while a drag runs, before it becomes an undo step,
//! kept to the relations and locks on every frame.
//!
//! The transform drags and the handle drags both show their edit by applying it straight to
//! the model and keeping its inverse, taking it back before each new frame and for good when
//! the drag ends (the commit then runs through [`ViewportApp::apply_edit`] like any edit).
//! Each frame's try passes [`settle`] first: what the relations allow is shown; a try they
//! refuse leaves the last allowed one on screen, so the dragged points stop where the
//! relations stop them instead of jumping back, and the refusal is kept for the notice.
//!
//! [`ViewportApp::apply_edit`]: super::ViewportApp::apply_edit

use mesh_model::{AreaLimits, BlockMeshModel, ModelCommand};

use crate::editing::relations::{ConflictPolicy, Refusal, settle_within};

/// What a drag shows in the model now.
#[derive(Clone, Debug, Default)]
pub(super) struct LivePreview {
    /// The settled commands of the last allowed try, to show again after a refused one.
    shown: Vec<ModelCommand>,
    /// The commands that take them back out of the model, in the order to apply them.
    inverse: Vec<ModelCommand>,
    /// The policy the last allowed try was settled with: the commit uses it too, so letting
    /// go of `Alt` a moment before the button does not undo a break the drag showed.
    pub(super) policy: ConflictPolicy,
    /// Why the latest try was refused, while it is.
    pub(super) refusal: Option<Refusal>,
}

impl LivePreview {
    /// True if something is shown in the model now.
    pub(super) fn is_shown(&self) -> bool {
        !self.inverse.is_empty()
    }

    /// Takes what is shown back out of `model` (it can be shown again by a refused try).
    pub(super) fn take_back(&mut self, model: &mut BlockMeshModel) {
        for undo in std::mem::take(&mut self.inverse) {
            undo.apply(model)
                .expect("an inverse of an applied command always applies");
        }
    }

    /// Tries `commands` on `model` (with nothing shown in it): shows them as the relations
    /// settle them and returns true, or, refused, shows the last allowed try again, keeps
    /// the refusal and returns false.
    pub(super) fn show(
        &mut self,
        model: &mut BlockMeshModel,
        commands: Vec<ModelCommand>,
        policy: ConflictPolicy,
        limits: AreaLimits,
    ) -> bool {
        let is_allowed = match settle_within(model, commands, policy, limits) {
            Ok(settled) => {
                self.shown = settled.commands;
                self.policy = policy;
                self.refusal = None;
                true
            }
            Err(refusal) => {
                self.refusal = Some(refusal);
                false
            }
        };
        let mut inverse = Vec::with_capacity(self.shown.len());
        for command in &self.shown {
            if let Ok(undo) = command.apply(model) {
                inverse.push(undo);
            }
        }
        inverse.reverse();
        self.inverse = inverse;
        is_allowed
    }
}
