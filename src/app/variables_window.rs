//! The Variables dialog: names with numbers or expressions, for the top of the dictionary.
//!
//! The dialog shows the model's variables and changes them as they are typed: leaving a
//! field applies it as one undo step through [`commands_to_apply_variables`], which also
//! moves every point and changes every count and dimension that uses a variable. What cannot
//! be used is refused with an error, and the row keeps what it had. With the step tree on, all
//! steps are carried out again with the new values. A new name is carried
//! into every expression that uses the variable.

use foam_dict::expressions::{Number, Values, evaluate_variables};
use mesh_model::{BlockMeshModel, Variable};

use super::ViewportApp;
use crate::editing::apply_to_scratch;
use crate::editing::relations::{ConflictPolicy, settle};
use crate::editing::steps::StepTree;
use crate::editing::variables::{
    commands_to_apply_variables, rename_variable, variable_pairs, variable_values,
};
use crate::ui::help::HelpHover;
use crate::ui::number_field::typed_text;
use diagnostics::Severity;
use text_src::numbers::parse_field;
use text_src::{LabelId, Message, ReportId, help, labels, report, status};

/// The start of the export's own entries, which a variable may not take.
const RESERVED_PREFIX: &str = "gui4bm_";

/// What is wrong with the name of row `index`, if anything.
fn name_problem(rows: &[(String, String)], index: usize) -> Option<LabelId> {
    let name = rows[index].0.trim();
    if !dialects::openfoam14::is_valid_word(name)
        || !name.starts_with(|c: char| c.is_ascii_alphabetic())
        || !name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
    {
        return Some(labels::variables::NAME_INVALID);
    }
    if name.starts_with(RESERVED_PREFIX) {
        return Some(labels::variables::NAME_RESERVED);
    }
    if foam_dict::expressions::is_constant(name) {
        return Some(labels::variables::NAME_CONSTANT);
    }
    if rows[..index].iter().any(|(other, _)| other.trim() == name) {
        return Some(labels::variables::NAME_TAKEN);
    }
    None
}

/// What each row shows: its value, or what is wrong (by row index).
fn row_results(rows: &[(String, String)]) -> Vec<Result<Number, String>> {
    let names: Vec<Option<LabelId>> = (0..rows.len()).map(|i| name_problem(rows, i)).collect();
    let pairs: Vec<(String, String)> = rows
        .iter()
        .map(|(n, e)| (n.trim().to_string(), e.trim().to_string()))
        .collect();
    let values: Result<Values, (String, String)> =
        evaluate_variables(&pairs).map_err(|(name, message)| (name, message.resolve()));
    rows.iter()
        .enumerate()
        .map(|(i, (name, _))| {
            if let Some(problem) = names[i] {
                return Err(text_src::label(problem).to_string());
            }
            match &values {
                Ok(values) => values.get(name.trim()).copied().ok_or_else(String::new),
                Err((bad, message)) if bad == name.trim() => Err(message.clone()),
                // Another row is wrong, so this one cannot be worked out.
                Err(_) => Err(String::new()),
            }
        })
        .collect()
}

/// A variable's value: a decimal one keeps its point (`3.0`), as it tells the two apart.
fn value_text(value: Number) -> String {
    let text = text_src::numbers::decimals(value.value(), super::dimension_view::VIEW_DECIMALS);
    if value.is_whole() || text.contains('.') {
        text
    } else {
        format!("{text}.0")
    }
}

impl ViewportApp {
    /// Opens the Variables dialog, or closes it.
    pub(super) fn toggle_variables_window(&mut self) {
        let is_open = self.is_variables_window_open;
        if !is_open {
            self.close_tool_windows();
        }
        self.is_variables_window_open = !is_open && self.document.is_some();
    }

    /// The Variables dialog: a row per variable (name, expression, value), add and remove.
    pub(super) fn show_variables_window(
        &mut self,
        ctx: &egui::Context,
        dock: Option<&mut egui::Ui>,
    ) {
        if !self.is_variables_window_open {
            return;
        }
        let Some(document) = &self.document else {
            self.is_variables_window_open = false;
            return;
        };
        let rows = variable_pairs(&document.model.settings().variables);
        let results = row_results(&rows);
        let mut is_open = true;
        let mut edits = Vec::new();
        super::side_panel::dialog_frame(
            ctx,
            dock,
            text_src::label(labels::tools::VARIABLES),
            egui::Id::new("variables_window"),
            &mut is_open,
            egui::Align2::RIGHT_BOTTOM,
            |ui| {
                crate::ui::help::window_area(ui, help::variables::WINDOW);
                if rows.is_empty() {
                    ui.label(egui::RichText::new(text_src::label(labels::variables::NONE)).weak());
                }
                egui::Grid::new("variables_grid")
                    .num_columns(4)
                    .striped(true)
                    .show(ui, |ui| {
                        if !rows.is_empty() {
                            ui.strong(text_src::label(labels::variables::NAME));
                            ui.strong(text_src::label(labels::variables::EXPRESSION));
                            ui.strong(text_src::label(labels::variables::VALUE));
                            ui.end_row();
                        }
                        for (index, (name, expression)) in rows.iter().enumerate() {
                            let (field, typed) =
                                typed_text(ui, &format!("name.{index}"), name, 70.0, false, "");
                            field.help(help::variables::NAME);
                            edits.extend(typed.map(|name| VariableEdit::Name(index, name)));
                            let key = format!("expression.{index}");
                            let (field, typed) = typed_text(ui, &key, expression, 130.0, false, "");
                            field.help(help::variables::EXPRESSION);
                            edits.extend(typed.map(|text| VariableEdit::Expression(index, text)));
                            match &results[index] {
                                Ok(value) => {
                                    ui.label(value_text(*value));
                                }
                                Err(problem) if problem.is_empty() => {
                                    ui.label("–");
                                }
                                // The problem itself is listed under the table.
                                Err(_) => {
                                    ui.colored_label(ui.visuals().warn_fg_color, "!");
                                }
                            }
                            if ui.small_button("🗑").help(help::variables::REMOVE).clicked() {
                                edits.push(VariableEdit::Remove(index));
                            }
                            ui.end_row();
                        }
                    });
                for problem in results.iter().filter_map(|r| r.as_ref().err()) {
                    if !problem.is_empty() {
                        ui.colored_label(ui.visuals().warn_fg_color, problem);
                    }
                }
                if ui.button(text_src::label(labels::variables::ADD)).clicked() {
                    edits.push(VariableEdit::Add);
                }
            },
        );
        self.is_variables_window_open = is_open;
        for edit in edits {
            self.apply_variable_edit(edit);
        }
    }

    /// Applies one edit of the dialog as one undo step; what refuses it is posted as an
    /// error, and the variables stay as they were.
    pub(super) fn apply_variable_edit(&mut self, edit: VariableEdit) {
        let Some(model) = self.document.as_ref().map(|d| &d.model) else {
            return;
        };
        let mut variables = model.settings().variables.clone();
        let values = variable_values(&variables).unwrap_or_default();
        let mut renamed = None;
        let mut rename = None;
        // What the error calls the edit.
        let subject;
        match edit {
            VariableEdit::Add => {
                let name = (1..)
                    .map(|i| format!("var{i}"))
                    .find(|n| variables.iter().all(|v| v.name != *n))
                    .unwrap_or_default();
                subject = name.clone();
                variables.push(Variable {
                    name,
                    expression: "1".to_string(),
                });
            }
            VariableEdit::Remove(index) => {
                if index >= variables.len() {
                    return;
                }
                subject = variables.remove(index).name;
            }
            VariableEdit::Name(index, name) => {
                let mut rows = variable_pairs(&variables);
                let Some(row) = rows.get_mut(index) else {
                    return;
                };
                subject = std::mem::replace(&mut row.0, name.clone());
                let is_taken = rows
                    .iter()
                    .enumerate()
                    .any(|(i, (other, _))| i != index && *other == name);
                let problem = if is_taken {
                    Some(labels::variables::NAME_TAKEN)
                } else {
                    name_problem(&rows, index)
                };
                if let Some(problem) = problem {
                    let refusal = Message::new(report::tools::VARIABLE_REFUSED)
                        .with("name", subject)
                        .with("reason", text_src::label(problem));
                    self.notices.post(Severity::Error, refusal);
                    return;
                }
                let (model, named) = rename_variable(model, index, &name);
                rename = Some((subject.clone(), name));
                variables = named;
                renamed = Some(model);
            }
            VariableEdit::Expression(index, text) => {
                let Some(variable) = variables.get_mut(index).filter(|_| !text.is_empty()) else {
                    return;
                };
                subject = variable.name.clone();
                variable.expression = match parse_field(&text) {
                    Some(_) => text.replace(',', "."),
                    None => foam_dict::expressions::from_calc(&text, &values).unwrap_or(text),
                };
            }
        }
        if self.has_step_tree {
            match self.take_variables(variables, rename.as_ref()) {
                Ok(()) => {
                    self.work_out_variables();
                    if let Some((old, new)) = rename {
                        self.rename_in_editors(&old, &new);
                    }
                }
                Err((name, reason)) => self.note_variable_refused(&subject, &name, &reason),
            }
            return;
        }
        let model = renamed.as_ref().unwrap_or(model);
        match commands_to_apply_variables(model, variables, self.expression_factor()) {
            Ok(commands) => {
                self.apply_edit(Message::new(status::step::APPLY_VARIABLES), commands);
                self.work_out_variables();
                if let Some((old, new)) = rename {
                    self.rename_in_editors(&old, &new);
                }
            }
            Err((name, message)) => self.note_variable_refused(&subject, &name, &message),
        }
    }

    /// Says why the variable `subject` stays as it was: `reason`, about the entry `name`,
    /// which is named too when it is not the variable itself: a point or another variable
    /// that uses it.
    fn note_variable_refused(&mut self, subject: &str, name: &str, reason: &Message<ReportId>) {
        let reason = if name.is_empty() || name == subject {
            reason.resolve()
        } else {
            format!("{name}: {}", reason.resolve())
        };
        let refusal = Message::new(report::tools::VARIABLE_REFUSED)
            .with("name", subject)
            .with("reason", reason);
        self.notices.post(Severity::Error, refusal);
    }

    /// Makes `variables` those of the model before the first step and carries all steps out
    /// again, one undoable step; `rename` is a variable that has a new name. The steps that
    /// cannot be done with the new values are suppressed, and a notice says how many.
    ///
    /// # Errors
    /// What fails, by its name (empty for what has none), and why; nothing changes then.
    fn take_variables(
        &mut self,
        variables: Vec<Variable>,
        rename: Option<&(String, String)>,
    ) -> Result<(), (String, Message<ReportId>)> {
        let Some(document) = &self.document else {
            return Ok(());
        };
        let model = &document.model;
        let factor = self.expression_factor();
        let mut steps = self.history.steps().clone();
        let has_steps = !steps.steps().is_empty();
        let base = steps.base().filter(|_| has_steps).unwrap_or(model);
        let mut base = base.clone();
        let mut current = model.clone();
        if let Some((old, new)) = rename {
            for model in [&mut base, &mut current] {
                let index = (model.settings().variables.iter()).position(|v| v.name == *old);
                if let Some(index) = index {
                    *model = rename_variable(model, index, new).0;
                }
            }
            steps = steps.with_variable_renamed(old, new);
        }
        for variable in &model.settings().variables {
            let is_there = |name: &str| variables.iter().any(|v| v.name == name);
            let is_renamed = rename.is_some_and(|(old, _)| *old == variable.name);
            if !is_renamed
                && !is_there(&variable.name)
                && let Some(index) = steps.first_use_of_variable(&variable.name)
            {
                let step = super::step_tree::step_text(&steps, index);
                let reason = Message::new(report::steps::VARIABLE_USED).with_text("step", step);
                return Err((String::new(), reason));
            }
        }
        // With them the model as it is shows which counts change, and what cannot be.
        let apply = |model: &mut BlockMeshModel| {
            let commands = commands_to_apply_variables(model, variables.clone(), factor)?;
            let settled = settle(model, commands, ConflictPolicy::Refuse)
                .map_err(|refusal| (String::new(), refusal.text()))?;
            apply_to_scratch(model, &settled.commands).map_err(|e| (String::new(), e))
        };
        apply(&mut current)?;
        let before = super::step_tree::n_active(&steps);
        let redone = if has_steps {
            apply(&mut base)?;
            (steps.with_counts_of(model, &current))
                .with_base(base)
                .redone(model)
        } else {
            (StepTree::default(), current)
        };
        let n_lost = before.saturating_sub(super::step_tree::n_active(&redone.0));
        let label = Message::new(status::step::APPLY_VARIABLES);
        if self.take_redone_steps(label, redone) && n_lost > 0 {
            self.notices.post(
                Severity::Warning,
                Message::new(report::steps::STEPS_LOST).with("n", n_lost),
            );
        }
        Ok(())
    }
}

/// An edit made in the Variables dialog; the number is the variable's row.
#[derive(Clone, Debug, PartialEq)]
pub(super) enum VariableEdit {
    /// Add a variable with a free name and the value 1.
    Add,
    /// Remove a variable.
    Remove(usize),
    /// Rename a variable.
    Name(usize, String),
    /// Give a variable another number or expression.
    Expression(usize, String),
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rows(pairs: &[(&str, &str)]) -> Vec<(String, String)> {
        pairs
            .iter()
            .map(|(n, e)| (n.to_string(), e.to_string()))
            .collect()
    }

    #[test]
    fn rows_show_values_or_what_is_wrong() {
        let results = row_results(&rows(&[("L", "2"), ("H", "L/2"), ("bad name", "1")]));
        assert!(results[2].is_err());
        // With a bad name, the others still show their values.
        assert_eq!(results[0], Ok(Number::Whole(2)));
        assert_eq!(results[1], Ok(Number::Whole(1)));
        let results = row_results(&rows(&[("L", "2*W"), ("W", "3.0")]));
        assert_eq!(
            results,
            [Ok(Number::Decimal(6.0)), Ok(Number::Decimal(3.0))]
        );
        assert_eq!(value_text(Number::Decimal(6.0)), "6.0");
        assert_eq!(value_text(Number::Whole(3)), "3");
        let results = row_results(&rows(&[("L", "2*Q")]));
        assert!(results[0].as_ref().is_err_and(|e| !e.is_empty()));
        for reserved in ["gui4bm_x", "pi", "2L"] {
            assert!(
                row_results(&rows(&[(reserved, "1")]))[0].is_err(),
                "{reserved}"
            );
        }
        assert!(row_results(&rows(&[("L", "1"), ("L", "2")]))[1].is_err());
    }
}
