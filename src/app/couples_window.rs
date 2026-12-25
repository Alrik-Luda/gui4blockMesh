//! The Non-conformal couples window (Mesh > Non-conformal couples…).
//!
//! It lists the couples of `createNonConformalCouplesDict` (written beside the blockMeshDict
//! on export) and edits one at a time: its name, the owner and neighbour patches and the
//! transform from the neighbour to the owner. Each Add, Apply or Remove is one undo step.
//! Couples kept as written (between regions, with patch fields) are counted, not edited.

use crate::ui::help::HelpHover;
use mesh_model::{BlockMeshModel, CoupleTransform, NonConformalCouple};

use super::ViewportApp;
use super::patch_types::{
    FIELD_WIDTH, TRANSFORMS_NONE_BY_DEFAULT, TransformFields, work_out_button,
};
use crate::editing::patches::{commands_to_set_couple, couple_problem, free_couple_name};
use diagnostics::Severity;
use text_src::{Message, ReportId, help, labels, report, status};

use crate::editing::step_marks::Mark;

/// The Non-conformal couples window's state.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct CouplesWindow {
    /// The couple shown in the fields: its place in the list, or `None` for a new one.
    pub(super) editing: Option<usize>,
    /// Its fields.
    pub(super) fields: CoupleFields,
}

/// The fields of a couple.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct CoupleFields {
    /// The name being typed.
    pub(super) name: String,
    /// The owner side's original patch.
    pub(super) owner: String,
    /// The neighbour side's original patch.
    pub(super) neighbour: String,
    /// The transform from the neighbour to the owner.
    pub(super) transform: TransformFields,
}

impl CoupleFields {
    /// The fields of `couple`, lengths in units of `factor` metres.
    pub(super) fn of(couple: &NonConformalCouple, factor: f64) -> Self {
        Self {
            name: couple.name.clone(),
            owner: couple.owner_patch.clone(),
            neighbour: couple.neighbour_patch.clone(),
            transform: TransformFields::of(&couple.transform, factor, true),
        }
    }

    /// The couple in the fields.
    ///
    /// # Errors
    /// A transform that cannot be read.
    pub(super) fn value(&self) -> Result<NonConformalCouple, Message<ReportId>> {
        Ok(NonConformalCouple {
            name: self.name.trim().to_string(),
            owner_patch: self.owner.clone(),
            neighbour_patch: self.neighbour.clone(),
            transform: self.transform.value()?,
        })
    }

    /// Draws them, `names` being the patches of the mesh; true once "Work out from the
    /// geometry" is clicked.
    pub(super) fn show(
        &mut self,
        ui: &mut egui::Ui,
        salt: &str,
        names: &[String],
        unit: &str,
    ) -> bool {
        ui.horizontal(|ui| {
            ui.label(text_src::label(labels::common::NAME));
            ui.add(egui::TextEdit::singleline(&mut self.name).desired_width(FIELD_WIDTH))
                .help(help::couples::NAME);
        });
        for (label, value, side) in [
            (labels::couples::OWNER, &mut self.owner, "owner"),
            (labels::couples::NEIGHBOUR, &mut self.neighbour, "neighbour"),
        ] {
            ui.horizontal(|ui| {
                ui.label(text_src::label(label));
                let shown = if value.is_empty() {
                    text_src::label(labels::couples::PICK_PATCH).to_string()
                } else {
                    value.clone()
                };
                egui::ComboBox::from_id_salt((salt, side))
                    .selected_text(shown)
                    .width(FIELD_WIDTH)
                    .show_ui(ui, |ui| {
                        for name in names {
                            ui.selectable_value(value, name.clone(), name);
                        }
                    });
            });
        }
        self.transform
            .show(ui, salt, &TRANSFORMS_NONE_BY_DEFAULT, unit);
        work_out_button(ui, !self.owner.is_empty() && !self.neighbour.is_empty())
    }

    /// Sets the transform that carries the neighbour onto the owner, as OpenFOAM 14 finds it
    /// from their faces; what to say if it cannot be found.
    pub(super) fn work_out(&mut self, model: &BlockMeshModel) -> Option<Message<ReportId>> {
        let start = self.transform.value().unwrap_or_default();
        let sides = model.patch(&self.owner).zip(model.patch(&self.neighbour));
        let found = sides.and_then(|(owner, neighbour)| {
            dialects::openfoam14::coupled_checks::worked_out_transform(
                model, owner, neighbour, &start,
            )
        });
        match found {
            Some(transform) => {
                self.transform.set(&transform, true);
                None
            }
            None => Some(Message::new(report::patches::BOTH_PATCHES_NEED_FACES)),
        }
    }
}

/// What was clicked in the window.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum CouplesChoice {
    Show(usize),
    Remove(usize),
    New,
    Apply,
    WorkOut,
}

impl ViewportApp {
    /// Mesh > Non-conformal couples…: opens the window on the first couple, or on a new one.
    pub(super) fn open_couples_window(&mut self) {
        if self.document.is_none() {
            return;
        }
        self.close_tool_windows();
        self.couples_window = Some(self.couples_window_for(Some(0)));
    }

    /// The window showing the couple at `index` (a new one if there is none there).
    fn couples_window_for(&self, index: Option<usize>) -> CouplesWindow {
        let factor = self.metres_per_unit();
        let model = self.document.as_ref().map(|d| &d.model);
        let found = index.and_then(|i| {
            model.and_then(|m| m.settings().non_conformal.couples.get(i).map(|c| (i, c)))
        });
        let couple = match found {
            Some((_, couple)) => couple.clone(),
            None => NonConformalCouple {
                name: model.map_or_else(
                    || "interface".to_string(),
                    |m| free_couple_name(m, "interface"),
                ),
                owner_patch: String::new(),
                neighbour_patch: String::new(),
                transform: CoupleTransform::Automatic,
            },
        };
        CouplesWindow {
            editing: found.map(|(i, _)| i),
            fields: CoupleFields::of(&couple, factor),
        }
    }

    /// The Non-conformal couples window.
    pub(super) fn show_couples_window(&mut self, ctx: &egui::Context, dock: Option<&mut egui::Ui>) {
        let unit = self.unit_label();
        let names = self.scene.patch_names();
        let (Some(window), Some(document)) = (&mut self.couples_window, &self.document) else {
            return;
        };
        let setup = &document.model.settings().non_conformal;
        let mut choice = None;
        let mut is_open = true;
        super::side_panel::dialog_frame(
            ctx,
            dock,
            text_src::label(labels::couples::NON_CONFORMAL_COUPLES),
            egui::Id::new("couples_window"),
            &mut is_open,
            egui::Align2::RIGHT_BOTTOM,
            |ui| {
                crate::ui::help::window_area(ui, text_src::help::couples::WINDOW);
                ui.label(
                    egui::RichText::new(text_src::label(
                        labels::couples::COUPLES_TWO_PATCHES_WHOSE_CELLS,
                    ))
                    .small()
                    .weak(),
                );
                if setup.couples.is_empty() {
                    ui.label(
                        egui::RichText::new(text_src::label(labels::couples::NO_COUPLES_YET))
                            .weak(),
                    );
                }
                for (i, couple) in setup.couples.iter().enumerate() {
                    ui.horizontal(|ui| {
                        let text = format!(
                            "{}: {} – {}{}",
                            couple.name,
                            couple.owner_patch,
                            couple.neighbour_patch,
                            couple
                                .transform
                                .type_word()
                                .map_or(String::new(), |w| format!(", {w}"))
                        );
                        if ui
                            .selectable_label(window.editing == Some(i), text)
                            .clicked()
                        {
                            choice = Some(CouplesChoice::Show(i));
                        }
                        if ui
                            .small_button(text_src::label(labels::common::REMOVE))
                            .clicked()
                        {
                            choice = Some(CouplesChoice::Remove(i));
                        }
                    });
                }
                if !setup.kept_couples.is_empty() {
                    ui.label(
                        egui::RichText::new(
                            Message::new(status::window::couples::KEPT_AS_WRITTEN)
                                .with_text(
                                    "couples",
                                    Message::new(report::count::MORE_COUPLES)
                                        .with("n", setup.kept_couples.len()),
                                )
                                .resolve(),
                        )
                        .small()
                        .weak(),
                    );
                }
                ui.separator();
                ui.label(
                    egui::RichText::new(match window.editing {
                        Some(_) => text_src::label(labels::couples::COUPLE),
                        None => text_src::label(labels::couples::NEW_COUPLE),
                    })
                    .strong(),
                );
                if window.fields.show(ui, "couple", &names, &unit) {
                    choice = Some(CouplesChoice::WorkOut);
                }
                ui.horizontal(|ui| {
                    let apply = if window.editing.is_some() {
                        text_src::label(labels::common::APPLY)
                    } else {
                        text_src::label(labels::couples::ADD)
                    };
                    if ui.button(apply).clicked() {
                        choice = Some(CouplesChoice::Apply);
                    }
                    if window.editing.is_some()
                        && ui
                            .button(text_src::label(labels::couples::NEW_COUPLE))
                            .clicked()
                    {
                        choice = Some(CouplesChoice::New);
                    }
                });
            },
        );
        if !is_open {
            self.couples_window = None;
            return;
        }
        match choice {
            Some(CouplesChoice::Show(i)) => {
                self.couples_window = Some(self.couples_window_for(Some(i)))
            }
            Some(CouplesChoice::New) => self.couples_window = Some(self.couples_window_for(None)),
            Some(CouplesChoice::Remove(i)) => self.remove_couple(i),
            Some(CouplesChoice::Apply) => self.apply_couples_window(),
            Some(CouplesChoice::WorkOut) => self.work_out_couple_transform(),
            None => {}
        }
    }

    /// Add or Apply in the couples window: one undo step.
    pub(super) fn apply_couples_window(&mut self) {
        let (Some(window), Some(document)) = (&self.couples_window, &self.document) else {
            return;
        };
        let couple = match window.fields.value() {
            Ok(couple) => couple,
            Err(problem) => {
                self.notices.post(Severity::Warning, problem);
                return;
            }
        };
        let index = window.editing;
        if let Some(problem) = couple_problem(&document.model, &couple, index) {
            self.notices.post(Severity::Warning, problem);
            return;
        }
        let commands = commands_to_set_couple(&document.model, index, Some(couple.clone()));
        let label = Message::new(match index {
            Some(_) => status::step::EDIT_COUPLE,
            None => status::step::ADD_COUPLE,
        })
        .with("name", &couple.name);
        let is_done = if self.has_step_tree {
            let own = index.and_then(|i| document.model.settings().non_conformal.couples.get(i));
            let mark = Mark::Couple {
                couple: own.map(|own| own.name.clone()),
                to: couple.clone(),
            };
            self.take_mark(label, mark)
        } else {
            self.apply_edit(label, commands)
        };
        if is_done {
            let n_couples = self
                .document
                .as_ref()
                .map_or(0, |d| d.model.settings().non_conformal.couples.len());
            let shown = index.unwrap_or(n_couples.saturating_sub(1));
            self.step_tree.open = None;
            self.couples_window = Some(self.couples_window_for(Some(shown)));
            self.notices.post(
                Severity::Note,
                Message::new(report::couples::COUPLE_WRITTEN)
                    .with("couple_name", &couple.name)
                    .with("couple_owner_patch", &couple.owner_patch)
                    .with("couple_neighbour_patch", &couple.neighbour_patch),
            );
        }
    }

    /// Removes the couple at `index`, one undo step.
    fn remove_couple(&mut self, index: usize) {
        let Some(document) = &self.document else {
            return;
        };
        let name = document
            .model
            .settings()
            .non_conformal
            .couples
            .get(index)
            .map(|c| c.name.clone())
            .unwrap_or_default();
        let commands = commands_to_set_couple(&document.model, Some(index), None);
        let label = Message::new(status::step::REMOVE_COUPLE).with("name", &name);
        let is_done = if self.has_step_tree {
            self.take_mark(label, Mark::RemoveCouple(name))
        } else {
            self.apply_edit(label, commands)
        };
        if is_done {
            self.step_tree.open = None;
            self.couples_window = Some(self.couples_window_for(Some(0)));
        }
    }

    /// "Work out from the geometry" in the couples window: the transform that carries the
    /// neighbour onto the owner, as OpenFOAM 14 finds it from their faces.
    pub(super) fn work_out_couple_transform(&mut self) {
        let (Some(window), Some(document)) = (&mut self.couples_window, &self.document) else {
            return;
        };
        if let Some(problem) = window.fields.work_out(&document.model) {
            self.notices.post(Severity::Note, problem);
        }
    }
}
