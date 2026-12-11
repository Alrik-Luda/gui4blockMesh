//! The Non-conformal couples window (Mesh > Non-conformal couples…).
//!
//! It lists the couples of `createNonConformalCouplesDict` (written beside the blockMeshDict
//! on export) and edits one at a time: its name, the owner and neighbour patches and the
//! transform from the neighbour to the owner. Each Add, Apply or Remove is one undo step.
//! Couples kept as written (between regions, with patch fields) are counted, not edited.

use crate::ui::help::HelpHover;
use mesh_model::{CoupleTransform, NonConformalCouple};

use super::ViewportApp;
use super::patch_types::{
    FIELD_WIDTH, TRANSFORMS_NONE_BY_DEFAULT, TransformFields, work_out_button,
};
use crate::editing::patches::{commands_to_set_couple, couple_problem, free_couple_name};
use diagnostics::Severity;
use text_src::{Message, help, labels, report, status};

/// The Non-conformal couples window's state.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct CouplesWindow {
    /// The couple shown in the fields: its place in the list, or `None` for a new one.
    pub(super) editing: Option<usize>,
    /// The name being typed.
    pub(super) name: String,
    /// The owner side's original patch.
    pub(super) owner: String,
    /// The neighbour side's original patch.
    pub(super) neighbour: String,
    /// The transform from the neighbour to the owner.
    pub(super) transform: TransformFields,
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
        match found {
            Some((i, couple)) => CouplesWindow {
                editing: Some(i),
                name: couple.name.clone(),
                owner: couple.owner_patch.clone(),
                neighbour: couple.neighbour_patch.clone(),
                transform: TransformFields::of(&couple.transform, factor, true),
            },
            None => CouplesWindow {
                editing: None,
                name: model.map_or_else(
                    || "interface".to_string(),
                    |m| free_couple_name(m, "interface"),
                ),
                owner: String::new(),
                neighbour: String::new(),
                transform: TransformFields::of(&CoupleTransform::Automatic, factor, true),
            },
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
        let mut is_close_clicked = false;
        let is_docked = dock.is_some();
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
                ui.horizontal(|ui| {
                    ui.label(text_src::label(labels::common::NAME));
                    ui.add(egui::TextEdit::singleline(&mut window.name).desired_width(FIELD_WIDTH))
                        .help(help::couples::NAME);
                });
                for (label, value, salt) in [
                    (
                        text_src::label(labels::couples::OWNER),
                        &mut window.owner,
                        "couple_owner",
                    ),
                    (
                        text_src::label(labels::couples::NEIGHBOUR),
                        &mut window.neighbour,
                        "couple_neighbour",
                    ),
                ] {
                    ui.horizontal(|ui| {
                        ui.label(label);
                        let shown = if value.is_empty() {
                            text_src::label(labels::couples::PICK_PATCH).to_string()
                        } else {
                            value.clone()
                        };
                        egui::ComboBox::from_id_salt(salt)
                            .selected_text(shown)
                            .width(FIELD_WIDTH)
                            .show_ui(ui, |ui| {
                                for name in &names {
                                    ui.selectable_value(value, name.clone(), name);
                                }
                            });
                    });
                }
                window
                    .transform
                    .show(ui, "couple", &TRANSFORMS_NONE_BY_DEFAULT, &unit);
                let can_work_out = !window.owner.is_empty() && !window.neighbour.is_empty();
                if work_out_button(ui, can_work_out) {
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
                // Docked dialogs have no close button in their title.
                if is_docked {
                    is_close_clicked = ui.button(text_src::label(labels::common::CLOSE)).clicked();
                }
            },
        );
        if !is_open || is_close_clicked {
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
        let transform = match window.transform.value() {
            Ok(transform) => transform,
            Err(problem) => {
                self.notices.post(Severity::Warning, problem);
                return;
            }
        };
        let couple = NonConformalCouple {
            name: window.name.trim().to_string(),
            owner_patch: window.owner.clone(),
            neighbour_patch: window.neighbour.clone(),
            transform,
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
        if self.apply_edit(label, commands) {
            let n_couples = self
                .document
                .as_ref()
                .map_or(0, |d| d.model.settings().non_conformal.couples.len());
            let shown = index.unwrap_or(n_couples.saturating_sub(1));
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
        if self.apply_edit(
            Message::new(status::step::REMOVE_COUPLE).with("name", &name),
            commands,
        ) {
            self.couples_window = Some(self.couples_window_for(Some(0)));
        }
    }

    /// "Work out from the geometry" in the couples window: the transform that carries the
    /// neighbour onto the owner, as OpenFOAM 14 finds it from their faces.
    pub(super) fn work_out_couple_transform(&mut self) {
        let (Some(window), Some(document)) = (&mut self.couples_window, &self.document) else {
            return;
        };
        let model = &document.model;
        let start = window.transform.value().unwrap_or_default();
        let found = match (model.patch(&window.owner), model.patch(&window.neighbour)) {
            (Some(owner), Some(neighbour)) => {
                dialects::openfoam14::coupled_checks::worked_out_transform(
                    model, owner, neighbour, &start,
                )
            }
            _ => None,
        };
        match found {
            Some(transform) => window.transform.set(&transform, true),
            None => self.notices.post(
                Severity::Note,
                Message::new(report::patches::BOTH_PATCHES_NEED_FACES),
            ),
        }
    }
}
