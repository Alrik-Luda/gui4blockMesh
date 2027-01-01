//! The transform tools while the step tree is on: their dialog shows the step they go on with,
//! so its fields hold the total of all moves (turns, scales) so far, not the next one.
//!
//! Which step that is follows from the picks ([`ViewportApp::sync_tool_step`]): the one that
//! is open, if it is of the tool's kind and on these picks; else the last one another move
//! would go into. Without one, the fields stand at "nothing done yet", and the first value
//! makes the step.

use glam::{DMat3, DVec3};
use mesh_model::VertexId;

use super::ViewportApp;
use super::step_moves::{TypedChange, change_transform, turn};
use super::step_tree::Typed;
use super::transform::Placement;
use crate::editing::TransformConstraint;
use crate::editing::step_changes::{Change, MoveAlong, StepPivot, Transform};
use crate::editing::steps::{Part, StepAction, StepOutcome, StepTree, StepValue};
use crate::selection::Selection;
use crate::viewport::gizmos::transform::GizmoKind;

/// The picks as the tool's steps keep them, and what they were worked out from.
#[derive(Clone, Debug)]
pub(super) struct ToolPicks {
    selection: Selection,
    tree: StepTree,
    operation: GizmoKind,
    pivot_at: Option<DVec3>,
    axes: DMat3,
    /// The picked elements.
    picked: Vec<Part>,
    /// The picked references.
    references: Vec<String>,
    /// The pivot.
    pivot: StepPivot,
    /// The step another transform of these picks goes into.
    extends: Option<usize>,
}

/// What the tool's dialog shows.
#[derive(Clone, Debug)]
pub(super) struct ToolTotal {
    /// The step, if there is one yet.
    pub(super) index: Option<usize>,
    /// The step's transform with what a running drag adds; one that does nothing without a
    /// step.
    pub(super) transform: Transform,
    /// Where the pivot was before and is after it.
    pub(super) pivot: (DVec3, DVec3),
    /// The axes of the tool, as columns.
    pub(super) axes: DMat3,
}

/// The transform of `operation` along `axes` that does nothing.
fn nothing(operation: GizmoKind, axes: DMat3) -> Change {
    let zero = || MoveAlong::By(StepValue::number(0.0));
    match operation {
        GizmoKind::Move => Change::Move {
            frame: axes,
            along: [zero(), zero(), zero()],
        },
        GizmoKind::Rotate => Change::Rotate {
            axis: axes.z_axis,
            angle: StepValue::number(0.0),
        },
        GizmoKind::Scale => Change::Scale {
            axes,
            factors: [1.0; 3].map(StepValue::number),
        },
    }
}

/// True if `change` is of the kind `operation` makes.
fn is_of(change: &Change, operation: GizmoKind) -> bool {
    matches!(
        (change, operation),
        (Change::Move { .. }, GizmoKind::Move)
            | (Change::Rotate { .. }, GizmoKind::Rotate)
            | (Change::Scale { .. }, GizmoKind::Scale)
    )
}

impl ViewportApp {
    /// True while the dialog of the transform tools shows a step's total.
    pub(super) fn has_tool_total(&self) -> bool {
        self.is_transform_tool_active() && !self.transform.is_pivot_editing
    }

    /// The transform of step `index`, if it is one that is carried out.
    pub(super) fn active_transform(&self, index: usize) -> Option<&Transform> {
        let step = self.history.edits.steps().steps().get(index)?;
        match &step.action {
            StepAction::Transform(transform) if step.outcome == StepOutcome::Active => {
                Some(transform)
            }
            _ => None,
        }
    }

    /// Opens the step the transform tool goes on with (see the module), or closes one it has
    /// nothing to do with any more. Call before the tool's dialog and the tree are drawn.
    pub(super) fn sync_tool_step(&mut self) {
        if !self.has_tool_total() || self.transform.drag.is_some() {
            return;
        }
        let operation = self.transform_operation();
        let (pivot_at, axes) = (self.resting_pivot(), self.transform_axes());
        let is_known = self.step_tree.tool.as_ref().is_some_and(|known| {
            known.operation == operation
                && known.pivot_at == pivot_at
                && known.axes == axes
                && known.tree.is_same(self.history.edits.steps())
                && known.selection == self.pick.selection
        });
        if !is_known {
            self.step_tree.tool = self.tool_picks(operation, pivot_at, axes);
        }
        let Some(tool) = &self.step_tree.tool else {
            self.close_transform_step();
            return;
        };
        let is_own = |index: usize| {
            (self.active_transform(index)).is_some_and(|transform| {
                is_of(&transform.change, operation)
                    && transform.picked == tool.picked
                    && transform.references == tool.references
            })
        };
        let open = self.step_tree.open;
        if open.is_some_and(is_own) {
            return;
        }
        match tool.extends {
            Some(index) => self.step_tree.open = Some(index),
            None => self.close_transform_step(),
        }
    }

    /// Closes the open step if it is a transform.
    pub(super) fn close_transform_step(&mut self) {
        let steps = self.history.edits.steps().steps();
        let is_transform = self.step_tree.open.is_some_and(|index| {
            (steps.get(index)).is_some_and(|step| matches!(step.action, StepAction::Transform(_)))
        });
        if is_transform {
            self.step_tree.open = None;
        }
    }

    /// The picks as steps of `operation` keep them; `None` without any they can take.
    fn tool_picks(
        &self,
        operation: GizmoKind,
        pivot_at: Option<DVec3>,
        axes: DMat3,
    ) -> Option<ToolPicks> {
        let model = &self.document.as_ref()?.model;
        let picked = self.parts_of_selection()?;
        let references = self.picked_references();
        let pivot = self.step_pivot()?;
        let tree = self.history.edits.steps();
        let changes = match operation {
            // A turn about any of the tool's axes may go on.
            GizmoKind::Rotate => (0..3)
                .map(|i| Change::Rotate {
                    axis: axes.col(i),
                    angle: StepValue::number(0.0),
                })
                .collect(),
            operation => vec![nothing(operation, axes)],
        };
        let extends = changes.into_iter().find_map(|change| {
            let next = Transform {
                picked: picked.clone(),
                references: references.clone(),
                pivot: pivot.clone(),
                change,
                is_anchored: false,
            };
            let (index, _) = tree.step_to_extend(model, &next, self.expression_factor())?;
            Some(index)
        });
        Some(ToolPicks {
            selection: self.pick.selection.clone(),
            tree: tree.clone(),
            operation,
            pivot_at,
            axes,
            picked,
            references,
            pivot,
            extends,
        })
    }

    /// What the tool's dialog shows; `None` without picks it can take.
    pub(super) fn tool_total(&self) -> Option<ToolTotal> {
        let tool = self
            .step_tree
            .tool
            .as_ref()
            .filter(|_| self.has_tool_total())?;
        let steps = self.history.edits.steps().steps();
        let own = self.step_tree.open.and_then(|index| {
            let transform = self.active_transform(index)?;
            (is_of(&transform.change, tool.operation)
                && transform.picked == tool.picked
                && transform.references == tool.references)
                .then_some((index, transform))
        });
        let at = tool.pivot_at.unwrap_or_default();
        let mut transform = own.map_or_else(
            || Transform {
                picked: tool.picked.clone(),
                references: tool.references.clone(),
                pivot: tool.pivot.clone(),
                change: nothing(tool.operation, tool.axes),
                is_anchored: false,
            },
            |(_, transform)| transform.clone(),
        );
        let mut pivot = (own.and_then(|(index, _)| steps[index].made.pivot)).unwrap_or((at, at));
        if let Some(drag) = &self.transform.drag {
            let free = TransformConstraint::Free;
            let (change, _) = self.change_of_map(drag.map, None, free, Placement::Dragged);
            let next = Transform {
                change,
                ..transform.clone()
            };
            transform = (transform.extended_by(&next, self.expression_factor())).unwrap_or(next);
            pivot.1 = self.transform_pivot().unwrap_or(pivot.1);
        }
        // An axis nothing goes along yet shows a distance or a place, as chosen last.
        if let Change::Move { frame, along } = &mut transform.change
            && *frame == DMat3::IDENTITY
        {
            for (i, along) in along.iter_mut().enumerate() {
                if along.is_nothing() && self.transform.dialog.goes_to_place[i] {
                    *along = MoveAlong::To(StepValue::number(pivot.1[i]));
                }
            }
        }
        Some(ToolTotal {
            index: own.map(|(index, _)| index),
            transform,
            pivot,
            axes: tool.axes,
        })
    }

    /// Takes over what was typed in the tool's dialog while it showed `total`: into its step,
    /// or as a new one.
    pub(super) fn take_typed_total(&mut self, total: &ToolTotal, typed: TypedChange) {
        let anchors = self.anchors_placed_points();
        if let TypedChange::IsToPlace(axis, is_to_place) = typed {
            self.transform.dialog.goes_to_place[axis] = is_to_place;
            let kept = total.index.and_then(|index| self.active_transform(index));
            let is_new = kept.is_none_or(|kept| match &kept.change {
                Change::Move { along, .. } => along[axis].is_nothing(),
                _ => true,
            });
            if is_new {
                return;
            }
        }
        let own_axis = match &total.transform.change {
            Change::Rotate { axis, .. } => Some(*axis),
            _ => None,
        };
        if let (TypedChange::Turn(axis, value), Some(_)) = (&typed, own_axis) {
            // The row of an axis the step does not turn about.
            let change = turn(*axis, value.clone());
            self.take_change(change, self.step_pivot(), anchors);
            return;
        }
        if let Some(index) = total.index {
            let at = |app: &Self| {
                let step = app.history.edits.steps().steps().get(index)?;
                step.made.pivot.map(|(_, to)| to)
            };
            let before = at(self);
            let is_pivot = matches!(typed, TypedChange::Pivot(..));
            self.take_typed(index, Typed::Change(typed));
            let after = at(self);
            if let Some((before, after)) = before.zip(after) {
                self.carry_pivot(after - before);
            }
            if let (true, Some(at)) = (is_pivot, after) {
                let selection = self.pick.selection.clone();
                self.transform.set_pivot(at, &selection);
            }
            return;
        }
        let unit = self.metres_per_unit();
        if let TypedChange::Pivot(axis, input) = &typed {
            let mut at = total.pivot.1;
            at[*axis] = input.value() * unit;
            let selection = self.pick.selection.clone();
            self.transform.set_pivot(at, &selection);
            return;
        }
        // Only what was typed: the places the other fields show are no wish.
        let mut transform = Transform {
            change: nothing(self.transform_operation(), total.axes),
            ..total.transform.clone()
        };
        change_transform(&mut transform, &typed, unit, Some(total.pivot), anchors);
        self.take_typed_change(transform.change);
    }

    /// `change`, typed for what is picked, as a new step: about the pivot, or for a move to a
    /// place with the pivot that moves along.
    fn take_typed_change(&mut self, change: Change) {
        let anchors = self.anchors_placed_points();
        let Change::Move { frame, mut along } = change else {
            self.take_change(change, self.step_pivot(), anchors);
            return;
        };
        if self.moving_pivot().is_none()
            && let Some(at) = self.resting_pivot()
        {
            // The pivot stays behind: it says how far, but not where to.
            for (i, along) in along.iter_mut().enumerate() {
                if let MoveAlong::To(to) = along {
                    *along = MoveAlong::By(StepValue::number(to.value - at[i]));
                }
            }
        }
        self.take_move(frame, along, Placement::Typed);
    }

    /// A click on step `index` in the tree: it opens, and a transform takes its tool up
    /// again, about its pivot; for another step the transform tools are left.
    pub(super) fn click_step(&mut self, index: usize) {
        let taken_up = self.active_transform(index).cloned();
        if taken_up.is_none() && self.is_transform_tool_active() {
            self.leave_transform_tools();
        }
        self.open_step(index);
        let Some(transform) = taken_up else {
            return;
        };
        self.cancel_transform_drag();
        self.pick.mouse_tool = transform.change.tool();
        self.transform.is_pivot_editing = false;
        self.transform.is_local = match &transform.change {
            Change::Move { frame: axes, .. } | Change::Scale { axes, .. } => {
                *axes != DMat3::IDENTITY
            }
            Change::Rotate { axis, .. } => axis.abs().max_element() < 1.0 - 1e-12,
        };
        let at = self.history.edits.steps().steps()[index].made.pivot;
        if let (StepPivot::Point(_) | StepPivot::At(_), Some((_, at))) = (&transform.pivot, at) {
            let selection = self.pick.selection.clone();
            self.transform.set_pivot(at, &selection);
        }
    }

    /// The point that stays while the picks move and is where a drag snapped to.
    pub(super) fn point_snapped_to(&self, at: DVec3) -> Option<(VertexId, DVec3)> {
        let model = &self.document.as_ref()?.model;
        (model.iter_vertices())
            .find(|(id, v)| v.world_position == at && !self.pick.selection.contains(*id))
            .map(|(id, v)| (id, v.world_position))
    }
}
