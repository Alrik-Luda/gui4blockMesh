//! The dialog of one step of the tree.

use super::{
    NAME_WIDTH, POSITION_FIELD_WIDTH, deed_text, n_active, numbered, row_text, standing_text,
};
use crate::app::ViewportApp;
use crate::app::step_adjustments::{StepEditor, is_plain_deed};
use crate::app::step_builds::BuildRows;
use crate::app::step_marks::MarkEditor;
use crate::app::step_moves::{ShownTransform, TotalFields, change_transform, transform_rows};
use crate::app::step_relations::relate_rows;
use crate::editing::step_adjustments::{Adjustment, cell_count};
use crate::editing::step_builds::Build;
use crate::editing::step_marks::Mark;
use crate::editing::step_relations::Relate;
use crate::editing::steps::{
    Placed, Step, StepAction, StepCells, StepOutcome, StepTree, direction_along,
};
use crate::ui::help::HelpHover;
use crate::ui::number_field::{FieldInput, FieldUnit, TypedField, confirmed_number, typed_number};
use crate::viewport::scene::point_label;
use diagnostics::Severity;
use glam::DVec3;
use text_src::{Message, help, labels, report, status};

/// The fields of a step without an editor of its own.
pub(super) struct StepFields<'a> {
    pub(super) step: &'a Step,
    /// The cells of a block, with the variables they are bound to.
    pub(super) cells: Option<([u32; 3], [Option<String>; 3])>,
    /// The cells along an extrusion, with the variable they are bound to.
    pub(super) along: Option<(u32, Option<String>)>,
    /// What the rows need; its key leads those of the fields.
    pub(super) rows: BuildRows<'a>,
}

impl StepFields<'_> {
    /// Shows the fields; returns what was typed, once a field is left.
    fn show(&self, ui: &mut egui::Ui) -> Option<Typed> {
        let grid = egui::Grid::new((&self.rows.key, "rows"))
            .num_columns(2)
            .spacing([8.0, 6.0])
            .min_col_width(NAME_WIDTH);
        grid.show(ui, |ui| {
            let mut typed = self.show_corners(ui);
            typed = self.show_extrusion(ui).or(typed);
            match &self.step.action {
                StepAction::Transform(transform) => {
                    let shown = ShownTransform {
                        key: &self.rows.key,
                        transform,
                        pivot: self.step.made.pivot,
                        tool_axes: None,
                        has_step: true,
                    };
                    let (factor, fields) = (self.rows.factor, &mut TotalFields::default());
                    let change = transform_rows(ui, &shown, factor, self.rows.unit, fields);
                    typed = change.map(Typed::Change).or(typed);
                }
                StepAction::Build(build) => {
                    let changed = self.rows.show(ui, build);
                    typed = (changed.map(|build| Typed::Build(Box::new(build)))).or(typed);
                }
                _ => {}
            }
            self.show_cells(ui).or(typed)
        })
        .inner
    }

    /// The positions of the points the step places; its picked points for information.
    fn show_corners(&self, ui: &mut egui::Ui) -> Option<Typed> {
        let mut typed = None;
        for (corner_index, corner) in self.step.action.corners().iter().enumerate() {
            ui.label(point_label(corner.point, None));
            let vertex = self.rows.model.vertex(corner.point);
            ui.horizontal(|ui| {
                let Some(placed) = &corner.placed else {
                    ui.weak(text_src::label(labels::step_tree::PICKED));
                    return;
                };
                let at = vertex.map_or(placed.position, |v| v.world_position);
                let key = format!("{}.{corner_index}", self.rows.key);
                let input = placed_fields(
                    ui,
                    &key,
                    at / self.rows.factor,
                    placed,
                    self.rows.unit,
                    confirmed_number,
                );
                if let Some((axis, input)) = input {
                    typed = Some(Typed::Coordinate(corner_index, axis, input));
                }
            });
            ui.end_row();
        }
        typed
    }

    /// The depth of an extrusion and the cells along it.
    fn show_extrusion(&self, ui: &mut egui::Ui) -> Option<Typed> {
        let (StepAction::Extrude { depth, .. }, Some((count, link))) =
            (&self.step.action, &self.along)
        else {
            return None;
        };
        ui.label(text_src::label(labels::extrude::DEPTH))
            .help(help::extrude::DEPTH);
        let typed_depth = ui
            .horizontal(|ui| {
                let input = typed_number(
                    ui,
                    &format!("{}.depth", self.rows.key),
                    depth.value / self.rows.factor,
                    depth.expression.as_deref(),
                    POSITION_FIELD_WIDTH,
                    FieldUnit::Length,
                );
                ui.weak(self.rows.unit);
                input
            })
            .inner;
        ui.end_row();
        ui.label(text_src::label(labels::extrude::CELLS_ALONG))
            .help(help::extrude::CELLS_ALONG);
        let typed_count = self.show_count(ui, "along", *count, link.as_deref());
        ui.end_row();
        (typed_count.map(Typed::Along)).or(typed_depth.map(Typed::Depth))
    }

    /// The cells of a block in its three directions.
    fn show_cells(&self, ui: &mut egui::Ui) -> Option<Typed> {
        let (cells, links) = self.cells.as_ref()?;
        let mut typed = None;
        for direction in 0..3 {
            let name = Message::new(labels::step_tree::CELLS);
            ui.label(
                name.with("direction", format!("x{}", direction + 1))
                    .resolve(),
            );
            let key = format!("cells.{direction}");
            let input = self.show_count(ui, &key, cells[direction], links[direction].as_deref());
            typed = (input.map(|input| Typed::Cells(direction, input))).or(typed);
            ui.end_row();
        }
        typed
    }

    /// The field of a number of cells.
    fn show_count(
        &self,
        ui: &mut egui::Ui,
        key: &str,
        count: u32,
        link: Option<&str>,
    ) -> Option<FieldInput> {
        let (key, value) = (format!("{}.{key}", self.rows.key), f64::from(count));
        typed_number(
            ui,
            &key,
            value,
            link,
            POSITION_FIELD_WIDTH,
            FieldUnit::Plain,
        )
    }
}

/// The x, y and z fields of a point a step places (`at` in the shown unit); the axis and
/// what was typed, once one is left.
pub(in crate::app) fn placed_fields(
    ui: &mut egui::Ui,
    key: &str,
    at: DVec3,
    placed: &Placed,
    unit: &str,
    field: TypedField,
) -> Option<(usize, FieldInput)> {
    let mut typed = None;
    for (axis, name) in ["x", "y", "z"].into_iter().enumerate() {
        ui.label(
            egui::RichText::new(name).color(crate::viewport::gizmos::axes::axis_colour(
                mesh_model::Axis::ALL[axis],
            )),
        );
        let input = field(
            ui,
            &format!("{key}.{name}"),
            at[axis],
            placed.expressions[axis].as_deref(),
            POSITION_FIELD_WIDTH,
            FieldUnit::Length,
        );
        if let Some(input) = input {
            typed = Some((axis, input));
        }
    }
    ui.weak(unit);
    typed
}

/// A value typed in the dialog of a step.
pub(in crate::app) enum Typed {
    /// A coordinate: the corner, the axis and what was typed.
    Coordinate(usize, usize, FieldInput),
    /// A cell count: the direction and what was typed.
    Cells(usize, FieldInput),
    /// The depth of an extrusion.
    Depth(FieldInput),
    /// The cells along an extrusion.
    Along(FieldInput),
    /// A value of a move, a turn or a scale.
    Change(crate::app::step_moves::TypedChange),
    /// A revolve, pattern, cut or merge with a value changed.
    Build(Box<Build>),
    /// An edge shape, cells, a grading or a length with a value changed.
    Adjust(Box<Adjustment>),
    /// A patch, a region or a reference with something changed.
    Mark(Box<Mark>),
    /// A relation or a lock with something changed.
    Relate(Box<Relate>),
}

impl ViewportApp {
    /// The dialog of the open step: its new points' positions and a block's cells, as fields
    /// that apply when they are left; its picked points for information.
    pub(in crate::app) fn show_step_dialog(
        &mut self,
        ctx: &egui::Context,
        dock: Option<&mut egui::Ui>,
    ) {
        let Some(index) = self.step_tree.open else {
            return;
        };
        // The tool's own dialog shows it.
        if self.has_tool_total() && self.active_transform(index).is_some() {
            return;
        }
        let tree = self.history.edits.steps();
        let (Some(step), Some(document)) =
            (tree.steps().get(index).cloned(), self.document.as_ref())
        else {
            self.step_tree.open = None;
            return;
        };
        let title = row_text(tree, index);
        let standing = standing_text(tree, index);
        let has_no_values = match &step.action {
            StepAction::Delete { .. } => true,
            StepAction::Adjust(adjustment) => is_plain_deed(adjustment),
            StepAction::Mark(mark) => crate::app::step_marks::is_plain_deed(mark),
            StepAction::Relate(relate) => crate::app::step_relations::is_plain_deed(relate),
            _ => false,
        };
        let (factor, unit) = (self.metres_per_unit(), self.unit_label());
        let deed = has_no_values.then(|| deed_text(&step, &document.model, factor, &unit));
        let mut editor = match &step.action {
            StepAction::Adjust(own) => Some(
                (self.step_tree.editor.clone())
                    .filter(|editor| editor.is_of(index, own))
                    .unwrap_or_else(|| StepEditor::of(index, own, factor)),
            ),
            _ => None,
        };
        let mut mark_editor = match &step.action {
            StepAction::Mark(own) => Some(
                (self.step_tree.mark_editor.clone())
                    .filter(|editor| editor.is_of(index, own))
                    .unwrap_or_else(|| MarkEditor::of(index, own, factor)),
            ),
            _ => None,
        };
        let block_lengths = match &step.action {
            StepAction::Adjust(own) => match **own {
                Adjustment::Cells { block, .. } => document.model.block(block),
                _ => None,
            },
            _ => None,
        }
        .map_or([0.0; 12], |block| self.edge_lengths(block));
        let fields = StepFields {
            step: &step,
            cells: self.cells_of_step(index),
            along: self.count_along_step(index),
            rows: BuildRows {
                key: format!("step.{index}"),
                model: &document.model,
                factor,
                unit: &unit,
            },
        };
        let patches = self.scene.patch_names();
        let groups = Self::known_groups(&document.model);
        let mut problems = Vec::new();
        let (mut is_open, mut typed) = (true, None);
        crate::app::side_panel::Dialog::new("step_dialog", title, help::step_tree::STEP).show(
            ctx,
            dock,
            &mut is_open,
            |ui| {
                if let Some(standing) = standing {
                    ui.colored_label(ui.visuals().warn_fg_color, standing.resolve());
                }
                if let Some(deed) = deed {
                    ui.label(deed.resolve());
                } else if let Some(editor) = &mut editor {
                    let (changed, told) = editor.show(ui, &fields.rows, &block_lengths);
                    typed = changed.map(|new| Typed::Adjust(Box::new(new)));
                    problems = told;
                } else if let Some(editor) = &mut mark_editor {
                    let (changed, told) = editor.show(ui, &fields.rows, &patches, &groups);
                    typed = changed.map(|new| Typed::Mark(Box::new(new)));
                    problems = told;
                } else if let StepAction::Relate(relate) = &step.action {
                    let changed = relate_rows(ui, &fields.rows, relate);
                    typed = changed.map(|new| Typed::Relate(Box::new(new)));
                } else {
                    typed = fields.show(ui);
                }
            },
        );
        self.step_tree.editor = editor.filter(|_| is_open);
        self.step_tree.mark_editor = mark_editor.filter(|_| is_open);
        for problem in problems {
            self.messages.notices.post(Severity::Warning, problem);
        }
        if !is_open {
            self.step_tree.open = None;
        }
        if let Some(typed) = typed {
            self.take_typed(index, typed);
        }
    }

    /// Takes a value typed in the dialog of step `index` over into the step.
    pub(in crate::app) fn take_typed(&mut self, index: usize, typed: Typed) {
        let factor = self.metres_per_unit();
        let anchors = self.anchors_placed_points();
        let Some(document) = &self.document else {
            return;
        };
        let steps = self.history.edits.steps();
        let tree = match typed {
            Typed::Coordinate(corner, axis, input) => steps.with_changed(index, |step| {
                let corner = &mut step.action.corners_mut()[corner];
                let shown = (document.model.vertex(corner.point))
                    .map(|vertex| vertex.world_position[axis] / factor);
                let Some(placed) = &mut corner.placed else {
                    return;
                };
                placed.is_anchored |= anchors;
                // `Enter` on the place the point has only anchors it: a later step may have
                // moved it there.
                if input.expression().is_some() || shown != Some(input.value()) {
                    placed.expressions[axis] = input.expression().map(str::to_string);
                    placed.position[axis] = input.value() * factor;
                }
            }),
            Typed::Change(typed) => steps.with_changed(index, |step| {
                let pivot = step.made.pivot;
                if let StepAction::Transform(transform) = &mut step.action {
                    change_transform(transform, &typed, factor, pivot, anchors);
                }
            }),
            Typed::Build(build) => steps.with_action(index, StepAction::Build(build)),
            Typed::Mark(mark) => steps.with_action(index, StepAction::Mark(mark)),
            Typed::Relate(relate) => steps.with_action(index, StepAction::Relate(relate)),
            Typed::Depth(input) => steps.with_changed(index, |step| {
                if let StepAction::Extrude { depth, .. } = &mut step.action {
                    depth.value = input.value() * factor;
                    depth.expression = input.expression().map(str::to_string);
                }
            }),
            Typed::Along(input) => {
                let count = cell_count(input.value());
                let link = input.expression().map(str::to_string);
                match steps.with_count_along(index, count, link, &document.model) {
                    Ok(tree) => tree,
                    Err(reason) => return self.note_not_changed(index, reason),
                }
            }
            Typed::Adjust(adjustment) => {
                match steps.with_adjustment(index, *adjustment, &document.model) {
                    Ok(tree) => tree,
                    Err(reason) => return self.note_not_changed(index, reason),
                }
            }
            Typed::Cells(direction, input) => {
                let Some((mut cells, mut links)) = self.cells_of_step(index) else {
                    return;
                };
                cells[direction] = cell_count(input.value());
                links[direction] = input.expression().map(str::to_string);
                match steps.with_cells(index, cells, links, &document.model) {
                    Ok(tree) => tree,
                    Err(reason) => return self.note_not_changed(index, reason),
                }
            }
        };
        if tree.steps()[index] != steps.steps()[index] {
            self.edit_step(index, &tree);
        }
    }

    /// The cells of the block step `index` makes, and the expressions that give them: as the
    /// model has them, or as the step keeps them while it is not carried out.
    pub(super) fn cells_of_step(&self, index: usize) -> Option<([u32; 3], [Option<String>; 3])> {
        let step = self.history.edits.steps().steps().get(index)?;
        let StepAction::Block {
            cells:
                StepCells {
                    fallback,
                    typed,
                    links,
                },
            ..
        } = &step.action
        else {
            return None;
        };
        let model = &self.document.as_ref()?.model;
        let standing = (step.made.blocks.values().next())
            .and_then(|id| Some((model.block(*id)?.cells, *id)))
            .map(|(cells, id)| (cells, crate::editing::variables::cell_links(model, id)));
        Some(standing.unwrap_or_else(|| (typed.unwrap_or([*fallback; 3]), links.clone())))
    }

    /// The cells along the extrusion of step `index`, and the expression that gives them: as
    /// the model has them, or as the step keeps them while it is not carried out.
    pub(super) fn count_along_step(&self, index: usize) -> Option<(u32, Option<String>)> {
        let step = self.history.edits.steps().steps().get(index)?;
        let StepAction::Extrude { along, .. } = &step.action else {
            return None;
        };
        let model = &self.document.as_ref()?.model;
        let standing = step.made.blocks.values().find_map(|id| {
            let block = model.block(*id)?;
            let direction = direction_along(&block.vertices, &step.made.copies)?;
            let link = crate::editing::variables::cell_links(model, *id)[direction].clone();
            Some((block.cells[direction], link))
        });
        Some(standing.unwrap_or_else(|| {
            let count = along.typed.unwrap_or(along.fallback);
            (count, along.link.clone())
        }))
    }

    /// Gives step `index` the changed `tree`, as one undoable step. If the step itself could
    /// not be done with its new values, it keeps the old ones, and a notice says why.
    pub(super) fn edit_step(&mut self, index: usize, tree: &StepTree) {
        let Some(document) = &self.document else {
            return;
        };
        let before = n_active(self.history.edits.steps());
        let was_active = self.history.edits.steps().steps()[index].outcome == StepOutcome::Active;
        let redone = tree.redone(&document.model);
        if let StepOutcome::Refused(reason) = &redone.0.steps()[index].outcome
            && was_active
        {
            return self.note_not_changed(index, reason.clone());
        }
        let n_lost = before.saturating_sub(n_active(&redone.0));
        if self.take_redone_steps(numbered(status::step::EDIT_STEP, tree, index), redone)
            && n_lost > 0
        {
            self.messages.notices.post(
                Severity::Warning,
                Message::new(report::steps::STEPS_LOST).with("n", n_lost),
            );
        }
    }
}
