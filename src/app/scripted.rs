//! What tests and screenshots do in a user's place where drawing the fields and typing in
//! them would be long: drags, and values typed in the tool dialog and in an extrusion's Edit
//! block.

use diagnostics::Severity;
use glam::DVec3;

use super::ViewportApp;
use super::step_moves::{TypedChange, step_value};
use super::step_tree::Typed;
use super::transform::Placement;
use crate::editing::step_changes::{Change, MoveAlong};
use crate::editing::{PointMap, TransformConstraint};
use crate::selection::MouseTool;
use crate::ui::number_field::{FieldInput, FieldUnit, read};

impl ViewportApp {
    /// Moves the picks by `delta` (metres), as a drag.
    pub(super) fn move_selection_by(&mut self, delta: DVec3, placement: Placement) {
        self.transform_selection(PointMap::Translate(delta), placement);
    }

    /// Moves, turns or scales the picks by `map`, as a drag.
    pub(super) fn transform_selection(&mut self, map: PointMap, placement: Placement) {
        self.take_map(map, None, TransformConstraint::Free, placement);
    }

    /// Types `text` into field `index` of the active tool's dialog.
    pub(super) fn commit_dialog_value(&mut self, index: usize, text: &str) {
        if self.transform.is_pivot_editing {
            return self.commit_pivot(index, text);
        }
        if let Err(problem) = read(&self.field_variables(), text, FieldUnit::Plain) {
            return self.messages.notices.post(Severity::Error, problem);
        }
        self.type_in_tool(self.pick.mouse_tool, index, text);
    }

    /// Types `text` into field `index` of `tool`'s dialog, whose text must be readable.
    pub(super) fn type_in_tool(&mut self, tool: MouseTool, index: usize, text: &str) {
        self.pick.mouse_tool = tool;
        self.sync_tool_step();
        let total = self.tool_total().expect("something is picked");
        let typed = match (&total.transform.change, total.index) {
            (Change::Move { along, .. }, _) => {
                let is_to_place = matches!(along[index], MoveAlong::To(_));
                TypedChange::Distance(index, self.typed(text, FieldUnit::Length), is_to_place)
            }
            (Change::Rotate { axis, .. }, Some(_)) if axis[index] == 1.0 => {
                TypedChange::Angle(self.typed(text, FieldUnit::Plain))
            }
            (Change::Rotate { .. }, _) => {
                let value = step_value(&self.typed(text, FieldUnit::Plain), 1.0);
                TypedChange::Turn(total.axes.col(index), value)
            }
            (Change::Scale { .. }, _) => {
                TypedChange::Factor(index, self.typed(text, FieldUnit::Plain))
            }
        };
        self.take_typed_total(&total, typed);
    }

    /// Types `text` as the depth of the extrusion that is step `index`.
    pub(super) fn type_depth(&mut self, index: usize, text: &str) {
        let input = self.typed(text, FieldUnit::Length);
        self.take_typed(index, Typed::Depth(input));
    }

    /// Makes the extrusion taken last `metres` deep.
    pub(super) fn set_extrusion_depth(&mut self, metres: f64) {
        let last = self.history.edits.steps().steps().len() - 1;
        self.type_depth(last, &format!("{}", metres / self.metres_per_unit()));
    }

    /// `text` as a field reads it.
    fn typed(&self, text: &str, unit: FieldUnit) -> FieldInput {
        read(&self.field_variables(), text, unit).expect("a readable value")
    }
}
