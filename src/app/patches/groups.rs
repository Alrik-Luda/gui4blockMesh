//! Patch groups: the New group window and assigning.

use crate::app::ViewportApp;
use crate::app::patch_types::FIELD_WIDTH;
use crate::editing::patches::{
    commands_to_add_to_group, faces_of_keys, parse_groups, patches_of_faces,
};
use crate::editing::step_marks::Mark;
use diagnostics::Severity;
use mesh_model::VertexId;
use text_src::{Message, labels, report, status};

/// The "New group…" window: a name for a new group for the patches it was opened for.
#[derive(Clone, Debug, Default)]
pub(in crate::app) struct NewGroupWindow {
    /// The patches that go into the new group.
    pub(in crate::app) patches: Vec<String>,
    /// The name being typed.
    pub(in crate::app) name: String,
    /// Give the name field the keyboard next frame.
    pub(in crate::app) is_focus_pending: bool,
}

impl ViewportApp {
    /// Opens the "New group…" window for `patches`; says so instead when there are none
    /// (faces in no patch).
    pub(super) fn open_new_group_window(&mut self, patches: Vec<String>) {
        if patches.is_empty() {
            self.messages.notices.post(
                Severity::Note,
                Message::new(report::patches::FACES_WITHOUT_PATCH),
            );
            self.history
                .edits
                .release_held_selection(&self.pick.selection);
            return;
        }
        self.patching.new_group = Some(NewGroupWindow {
            patches,
            name: String::new(),
            is_focus_pending: true,
        });
    }

    /// The "New group…" window: a name field (`Enter` or Assign) and Cancel. The new group
    /// takes the patches it was opened for, as one undo step with the faces just picked.
    pub(in crate::app) fn show_new_group_window(
        &mut self,
        ctx: &egui::Context,
        dock: Option<&mut egui::Ui>,
    ) {
        let Some(window) = &mut self.patching.new_group else {
            return;
        };
        let field_id = egui::Id::new("new_group_name");
        if std::mem::take(&mut window.is_focus_pending) {
            ctx.memory_mut(|m| m.request_focus(field_id));
        }
        let mut is_open = true;
        let mut is_assigned = false;
        let mut is_cancelled = false;
        crate::app::side_panel::Dialog::new(
            "new_group_window",
            text_src::label(labels::patches::NEW_GROUP),
            text_src::help::patch_editor::NEW_GROUP_WINDOW,
        )
        .centred()
        .show(ctx, dock, &mut is_open, |ui| {
            ui.horizontal(|ui| {
                ui.label(text_src::label(labels::common::NAME));
                let field = ui.add(
                    egui::TextEdit::singleline(&mut window.name)
                        .id(field_id)
                        .desired_width(FIELD_WIDTH)
                        .hint_text(text_src::label(labels::patches::WALLS)),
                );
                if field.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                    is_assigned = true;
                }
            });
            ui.label(
                egui::RichText::new(
                    Message::new(labels::patches::FOR_PATCHES)
                        .with_text(
                            "patches",
                            text_src::joined_names(&window.patches, report::common::LIST_COMMA)
                                .expect("not empty"),
                        )
                        .resolve(),
                )
                .small()
                .weak(),
            );
            ui.horizontal(|ui| {
                is_assigned |= ui
                    .button(text_src::label(labels::patches::ASSIGN))
                    .clicked();
                is_cancelled = ui.button(text_src::label(labels::common::CANCEL)).clicked();
            });
        });
        if !is_open || is_cancelled {
            self.patching.new_group = None;
            self.history
                .edits
                .release_held_selection(&self.pick.selection);
            return;
        }
        if !is_assigned {
            return;
        }
        let window = self.patching.new_group.clone().expect("checked above");
        let Some(group) = parse_groups(&window.name).into_iter().next() else {
            self.messages.notices.post(
                Severity::Warning,
                Message::new(report::patches::GROUP_NAME_MISSING),
            );
            return;
        };
        self.patching.new_group = None;
        self.assign_group_to_patches(&window.patches, &group);
        self.history
            .edits
            .release_held_selection(&self.pick.selection);
    }

    /// Puts the patches the faces are in into `group`, as one undo step.
    pub(super) fn assign_group_to_faces(&mut self, faces: &[Vec<VertexId>], group: &str) {
        let Some(document) = &self.document else {
            return;
        };
        let found = faces_of_keys(&document.model, faces);
        let patches = patches_of_faces(&document.model, &found);
        self.assign_group_to_patches(&patches, group);
    }

    /// Puts `patches` into `group`, as one undo step, and says so.
    pub(super) fn assign_group_to_patches(&mut self, patches: &[String], group: &str) {
        let Some(document) = &self.document else {
            return;
        };
        if patches.is_empty() {
            self.messages.notices.post(
                Severity::Note,
                Message::new(report::patches::FACES_WITHOUT_PATCH),
            );
            return;
        }
        let commands = commands_to_add_to_group(&document.model, patches, group);
        if commands.is_empty() {
            self.messages.notices.post(
                Severity::Note,
                Message::new(report::patches::ALREADY_IN_GROUP).with("group", group),
            );
            return;
        }
        let text = Message::new(report::patches::PATCHES_GROUPED)
            .with_text(
                "patches",
                text_src::joined_names(patches.iter(), report::common::LIST_COMMA)
                    .expect("not empty"),
            )
            .with("group", group);
        let label = Message::new(status::step::ASSIGN_GROUP).with("group", group);
        let is_done = {
            let (patches, group) = (patches.to_vec(), group.to_string());
            self.take_mark(label, Mark::Group { patches, group })
        };
        if is_done {
            self.messages.notices.post(Severity::Note, text);
        }
    }
}
