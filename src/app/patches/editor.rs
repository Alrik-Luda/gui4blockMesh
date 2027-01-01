//! The Edit patch window.

use super::TargetChoice;
use crate::app::ViewportApp;
use crate::app::patch_types::{FIELD_WIDTH, TypeFields};
use crate::editing::patches::{commands_to_edit_patch, parse_groups, patch_name_problem};
use crate::editing::step_marks::Mark;
use crate::ui::help::HelpHover;
use diagnostics::Severity;
use mesh_model::BlockMeshModel;
use text_src::{Message, ReportId, help, labels, report, status};

/// The patch editor window: a patch's (or the default patch's) name, type and groups.
#[derive(Clone, Debug)]
pub(in crate::app) struct PatchEditor {
    /// The patch edited, or `None` for the default patch.
    pub(in crate::app) original: Option<String>,
    /// The name being typed.
    pub(in crate::app) name: String,
    /// The type being edited.
    pub(in crate::app) patch_type: TypeFields,
    /// The groups the patch is in.
    pub(in crate::app) groups: GroupFields,
    /// "Couple both sides": the partner gets the matching type, a former partner is freed.
    pub(in crate::app) does_couple_partner: bool,
}

/// The groups of a patch being edited: a dropdown like Type's, where each existing group is
/// ticked on or off and "Other…" opens a field for a new one.
#[derive(Clone, Debug, Default, PartialEq)]
pub(in crate::app) struct GroupFields {
    /// The groups chosen.
    pub(in crate::app) groups: Vec<String>,
    /// True after "Other…": the field for a new group shows.
    pub(in crate::app) is_adding: bool,
    /// The new group being typed.
    pub(in crate::app) typed: String,
}

impl GroupFields {
    /// The groups chosen.
    pub(in crate::app) fn chosen(&self) -> Vec<String> {
        self.groups.clone()
    }

    /// Fields holding `groups`.
    pub(in crate::app) fn of(groups: &[String]) -> Self {
        Self {
            groups: groups.to_vec(),
            ..Self::default()
        }
    }

    /// The "Groups" row (label and dropdown, like "Type") and, after "Other…", a row with the
    /// field for a new group. `known` are the groups of the model.
    pub(in crate::app) fn show(&mut self, ui: &mut egui::Ui, id: &str, known: &[String]) {
        ui.horizontal(|ui| {
            ui.label(text_src::label(labels::patches::GROUPS));
            let shown = if self.groups.is_empty() {
                text_src::label(labels::common::NONE).to_string()
            } else {
                self.groups.join(", ")
            };
            egui::ComboBox::from_id_salt((id, "groups"))
                .selected_text(shown)
                .width(FIELD_WIDTH)
                .show_ui(ui, |ui| {
                    let mut offered: Vec<String> = known.to_vec();
                    for group in &self.groups {
                        if !offered.contains(group) {
                            offered.push(group.clone());
                        }
                    }
                    for group in offered {
                        let is_in = self.groups.contains(&group);
                        if ui.selectable_label(is_in, &group).clicked() {
                            if is_in {
                                self.groups.retain(|g| *g != group);
                            } else {
                                self.groups.push(group);
                            }
                        }
                    }
                    if !known.is_empty() || !self.groups.is_empty() {
                        ui.separator();
                    }
                    if ui
                        .selectable_label(false, text_src::label(labels::patches::OTHER))
                        .clicked()
                    {
                        self.is_adding = true;
                    }
                });
        });
        if self.is_adding {
            ui.horizontal(|ui| {
                ui.label(text_src::label(labels::patches::NEW_GROUP));
                let field = ui.add(
                    egui::TextEdit::singleline(&mut self.typed)
                        .desired_width(FIELD_WIDTH * 0.7)
                        .hint_text(text_src::label(labels::patches::WALLS)),
                );
                let is_entered =
                    field.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                if ui.button(text_src::label(labels::patches::ADD)).clicked() || is_entered {
                    for group in parse_groups(&self.typed) {
                        if !self.groups.contains(&group) {
                            self.groups.push(group);
                        }
                    }
                    self.typed.clear();
                    self.is_adding = false;
                }
            });
        }
    }
}

/// Fills the transform OpenFOAM 14 finds between patch `own` and the neighbour of `fields`
/// into `fields`; what to say if it finds none.
pub(in crate::app) fn worked_out(
    model: &BlockMeshModel,
    own: Option<&str>,
    fields: &mut TypeFields,
) -> Option<Message<ReportId>> {
    let (own, partner) = (
        own.and_then(|name| model.patch(name)),
        model.patch(fields.neighbour.trim()),
    );
    let start = (fields.patch_type().ok())
        .and_then(|t| t.transform().cloned())
        .unwrap_or_default();
    let found = own.zip(partner).and_then(|(own, partner)| {
        dialects::openfoam14::coupled_checks::worked_out_transform(model, own, partner, &start)
    });
    match found {
        Some(transform) => {
            fields.set_transform(&transform);
            None
        }
        None => Some(Message::new(report::patches::BOTH_PATCHES_NEED_FACES)),
    }
}

impl ViewportApp {
    /// The patch editor window: name, type (with the partner, transform and the rest of a
    /// coupled type) and groups of a patch, or name and type of the default
    /// patch. Apply makes it one undo step; with "Couple both sides" the partner is set to
    /// match in the same step.
    pub(in crate::app) fn show_patch_editor(
        &mut self,
        ctx: &egui::Context,
        dock: Option<&mut egui::Ui>,
    ) {
        let unit = self.unit_label();
        let Some(editor) = &mut self.patching.editor else {
            return;
        };
        let names = self.scene.patch_names();
        let groups = self.scene.group_names();
        let title = match &editor.original {
            Some(name) => Message::new(status::window::patch_editor::TITLE).with("name", name),
            None => Message::new(status::window::patch_editor::TITLE_DEFAULT_PATCH),
        }
        .resolve();
        let mut is_open = true;
        let mut is_applied = false;
        let mut is_cancelled = false;
        let mut is_work_out_clicked = false;
        crate::app::side_panel::Dialog::new(
            "patch_editor",
            title,
            text_src::help::patch_editor::WINDOW,
        )
        .centred()
        .show(ctx, dock, &mut is_open, |ui| {
            ui.horizontal(|ui| {
                ui.label(text_src::label(labels::common::NAME));
                ui.add(egui::TextEdit::singleline(&mut editor.name).desired_width(FIELD_WIDTH));
            });
            let neighbours: Vec<String> = names
                .iter()
                .filter(|n| Some(n.as_str()) != editor.original.as_deref() && **n != editor.name)
                .cloned()
                .collect();
            let is_patch = editor.original.is_some();
            let event = editor
                .patch_type
                .show(ui, "patch_editor", is_patch, &neighbours, &unit);
            is_work_out_clicked = event.is_work_out_clicked;
            if is_patch {
                editor.groups.show(ui, "patch_editor", &groups);
                if editor.patch_type.has_partner_here() {
                    ui.checkbox(
                        &mut editor.does_couple_partner,
                        text_src::label(labels::patches::COUPLE_BOTH_SIDES),
                    )
                    .help(help::patch_editor::COUPLE_BOTH_SIDES);
                }
            } else {
                ui.label(
                    egui::RichText::new(text_src::label(labels::patches::FACES_IN_NO_PATCH_GO))
                        .small()
                        .weak(),
                );
            }
            ui.horizontal(|ui| {
                is_applied = ui.button(text_src::label(labels::common::APPLY)).clicked();
                is_cancelled = ui.button(text_src::label(labels::common::CANCEL)).clicked();
            });
        });
        if !is_open || is_cancelled {
            self.patching.editor = None;
            return;
        }
        if is_work_out_clicked {
            self.work_out_editor_transform();
        }
        if is_applied {
            self.apply_patch_editor();
        }
    }

    /// Apply in the patch editor: one undo step for the patch (and, with "Couple both
    /// sides", its partner); the editor closes, or stays with a warning if it cannot apply.
    pub(in crate::app) fn apply_patch_editor(&mut self) {
        let Some(editor) = self.patching.editor.clone() else {
            return;
        };
        let Some(document) = &self.document else {
            return;
        };
        let name = editor.name.trim().to_string();
        let patch_type = match editor.patch_type.patch_type() {
            Ok(patch_type) => patch_type,
            Err(problem) => {
                self.messages.notices.post(Severity::Warning, problem);
                return;
            }
        };
        let mark = Mark::EditPatch {
            patch: editor.original.clone(),
            name: name.clone(),
            patch_type: patch_type.clone(),
            groups: editor.groups.chosen(),
            couples_partner: editor.does_couple_partner,
        };
        let result = match &editor.original {
            Some(original) => commands_to_edit_patch(
                &document.model,
                original,
                &name,
                patch_type,
                editor.groups.groups.clone(),
                editor.does_couple_partner,
            )
            .map(|edit| {
                let label = Message::new(status::step::EDIT_PATCH).with("name", &name);
                (label, edit.notes)
            }),
            None => match patch_name_problem(&document.model, &name, None) {
                Some(problem) => Err(problem),
                None => Ok((Message::new(status::step::EDIT_DEFAULT_PATCH), Vec::new())),
            },
        };
        match result {
            Ok((label, notes)) => {
                if self.take_mark(label, mark) {
                    self.patching.editor = None;
                    if let TargetChoice::Existing(target) = &self.patching.dialog.target
                        && editor.original.as_ref() == Some(target)
                    {
                        self.patching.dialog.target = TargetChoice::Existing(name);
                    }
                    if !notes.is_empty() {
                        let message = diagnostics::joined_sentences(notes);
                        self.messages
                            .notices
                            .post(Severity::Note, message.expect("notes are not empty"));
                    }
                }
            }
            Err(problem) => self.messages.notices.post(Severity::Warning, problem),
        }
    }

    /// "Work out from the geometry" in the patch editor: fills in the transform OpenFOAM 14
    /// finds between the edited patch and its neighbour, or says why it cannot.
    pub(in crate::app) fn work_out_editor_transform(&mut self) {
        let (Some(editor), Some(document)) = (&mut self.patching.editor, &self.document) else {
            return;
        };
        let own = editor.original.as_deref();
        let problem = worked_out(&document.model, own, &mut editor.patch_type);
        if let Some(problem) = problem {
            self.messages.notices.post(Severity::Note, problem);
        }
    }
}
