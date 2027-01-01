//! Patches in the app (Assign patch): the Assign patch window,
//! the right-click menu on faces while it is open, the menus on legend rows, and the patch
//! editor window. Also the Assign windows' shared keys (`Enter`, `U`, `N`, `Tab`, `Esc`),
//! which act on Assign patch or Assign region, whichever is open (`regions`).
//!
//! Assign patch (`P`, Mesh > Assign patch…) switches the filter to faces and stays open
//! until `P` again or `Esc`; selecting works as always (click, box). Its window sits below
//! the legend: the target patch (an existing one or a new one with name, type and groups),
//! Assign (`Enter`) and Unassign (`U`) for all picked faces at once; `N` starts a new patch
//! at its name field. Every change is one undo step and the check runs at once.

mod editor;
mod groups;

use crate::editing::step_marks::Mark;
use mesh_model::{PatchType, VertexId};

pub(super) use self::editor::{GroupFields, PatchEditor, worked_out};
pub(super) use self::groups::NewGroupWindow;
use super::ViewportApp;
use super::patch_types::{FIELD_WIDTH, TypeFields};
use crate::editing::patches::{
    PatchTarget, assignment_note, commands_to_assign, commands_to_unassign, default_patch_name,
    faces_of_keys, patches_of_faces,
};
use crate::input::shortcuts::InputAction;
use crate::selection::{ElementKind, SelectionFilter};
use crate::ui::overlay::{OverlayEdge, OverlayLayout, OverlaySide};
use crate::viewport::scene::legend::{LegendEvent, group_menu_items};
use crate::viewport::scene::{FaceRole, Hovered};
use diagnostics::Severity;
use text_src::{Message, labels, report, status};

/// What the patch dialog assigns to.
#[derive(Clone, Debug, Default, PartialEq)]
pub(super) enum TargetChoice {
    /// An existing patch, by name.
    Existing(String),
    /// A new patch, from the fields below the dropdown.
    #[default]
    New,
}

/// The patch tool's dialog.
#[derive(Clone, Debug, Default)]
pub(super) struct PatchDialog {
    /// Where Assign puts the faces.
    pub(super) target: TargetChoice,
    /// The new patch's name.
    pub(super) new_name: String,
    /// The new patch's type.
    pub(super) new_type: TypeFields,
    /// The new patch's groups.
    new_groups: GroupFields,
    /// Give the name field the keyboard next frame.
    focus_name: bool,
    /// True if the name field had the keyboard at the end of the last frame (egui drops it
    /// on `Esc` before the keys reach the app; that `Esc` leaves only the field).
    had_focus: bool,
    /// Whether the name field has the keyboard after this frame's drawing.
    has_focus_now: bool,
}

/// The id of the new patch's name field.
fn name_field_id() -> egui::Id {
    egui::Id::new("patch_dialog_name")
}

/// A choice from the right-click menu on faces.
#[derive(Clone, Debug, PartialEq)]
enum FaceMenuChoice {
    Assign(String),
    AssignGroup(String),
    NewGroup,
    Unassign,
    NewPatch,
}

/// Which Assign window is open: one at a time, as they share their keys and
/// their place below the legend.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum AssignKind {
    /// Assign patch: faces into patches.
    Patch,
    /// Assign region: blocks into regions (cell zones).
    Region,
}

/// Everything the patch windows keep.
#[derive(Clone, Debug, Default)]
pub(super) struct PatchState {
    /// The Assign patch window's state.
    pub(super) dialog: PatchDialog,
    /// The patch editor window, while open.
    pub(super) editor: Option<PatchEditor>,
    /// The faces a right-click menu acts on, while it is open (they are highlighted).
    pub(super) menu_faces: Option<Vec<Vec<VertexId>>>,
    /// The "New group…" window, while open.
    pub(super) new_group: Option<NewGroupWindow>,
}

impl ViewportApp {
    /// True while the Assign patch window is open.
    pub(super) fn is_assign_patch_open(&self) -> bool {
        self.windows.assign == Some(AssignKind::Patch)
    }

    /// True while an Assign window (patch or region) is open.
    pub(super) fn is_assign_window_open(&self) -> bool {
        self.windows.assign.is_some()
    }

    /// Opens the Assign window of `kind`: leaves the transform tools and switches the filter
    /// to faces (patch) or blocks (region); it stays so after closing.
    pub(super) fn open_assign_window(&mut self, kind: AssignKind) {
        if self.is_transform_tool_active() {
            self.leave_transform_tools();
        }
        self.windows.assign = Some(kind);
        let kind_shown = match kind {
            AssignKind::Patch => ElementKind::Face,
            AssignKind::Region => ElementKind::Block,
        };
        self.pick.filter = SelectionFilter::Only(kind_shown);
        self.pick.active_kind = kind_shown;
        match kind {
            AssignKind::Patch => {
                let dialog = &mut self.patching.dialog;
                let names = self.scene.patch_names();
                if let TargetChoice::Existing(name) = &dialog.target
                    && !names.contains(name)
                {
                    dialog.target = TargetChoice::New;
                }
                if dialog.target == TargetChoice::New
                    && dialog.new_name.is_empty()
                    && let Some(first) = names.first()
                {
                    dialog.target = TargetChoice::Existing(first.clone());
                }
            }
            AssignKind::Region => self.prepare_region_dialog(),
        }
    }

    /// Closes the Assign window, the filter as it is.
    pub(super) fn close_assign_window(&mut self) {
        self.windows.assign = None;
        self.patching.dialog.focus_name = false;
        self.patching.menu_faces = None;
        self.region_state.dialog.focus_name = false;
        self.region_state.menu_blocks = None;
    }

    /// `P` or `Shift+P`: opens the Assign window of `kind`, or closes it if it is open.
    fn toggle_assign_window(&mut self, kind: AssignKind) {
        if self.windows.assign == Some(kind) {
            self.close_assign_window();
        } else {
            self.open_assign_window(kind);
        }
    }

    /// The picked faces (explicit, not implied), as selection keys.
    pub(super) fn picked_face_keys(&self) -> Vec<Vec<VertexId>> {
        self.pick
            .selection
            .explicit(ElementKind::Face)
            .iter()
            .cloned()
            .collect()
    }

    /// Applies an Assign window's action (or opens one); true if it was one.
    pub(super) fn handle_assign_action(
        &mut self,
        action: InputAction,
        ctx: &egui::Context,
    ) -> bool {
        let kind = self.windows.assign;
        match action {
            InputAction::ToggleAssignPatch => self.toggle_assign_window(AssignKind::Patch),
            InputAction::ToggleAssignRegion => self.toggle_assign_window(AssignKind::Region),
            InputAction::AssignToTarget if kind == Some(AssignKind::Patch) => {
                let faces = self.picked_face_keys();
                self.assign_faces(&faces);
            }
            InputAction::AssignToTarget if kind == Some(AssignKind::Region) => {
                self.assign_picked_blocks();
            }
            InputAction::UnassignSelection if kind == Some(AssignKind::Patch) => {
                let faces = self.picked_face_keys();
                self.unassign_faces(&faces);
            }
            InputAction::UnassignSelection if kind == Some(AssignKind::Region) => {
                self.unassign_picked_blocks();
            }
            InputAction::NewTarget if kind == Some(AssignKind::Patch) => {
                self.patching.dialog.target = TargetChoice::New;
                self.patching.dialog.focus_name = true;
            }
            InputAction::NewTarget if kind == Some(AssignKind::Region) => {
                self.start_new_region();
            }
            InputAction::FocusToolDialog if kind == Some(AssignKind::Patch) => {
                let dialog = &mut self.patching.dialog;
                if ctx.memory(|m| m.has_focus(name_field_id())) {
                    ctx.memory_mut(|m| m.surrender_focus(name_field_id()));
                } else {
                    dialog.target = TargetChoice::New;
                    dialog.focus_name = true;
                }
            }
            InputAction::FocusToolDialog if kind == Some(AssignKind::Region) => {
                self.focus_region_name(ctx);
            }
            InputAction::LeaveTool if kind.is_some() => {
                let had_focus = match kind {
                    Some(AssignKind::Patch) => std::mem::take(&mut self.patching.dialog.had_focus),
                    _ => std::mem::take(&mut self.region_state.dialog.had_focus),
                };
                if !had_focus {
                    self.close_assign_window();
                }
            }
            _ => return false,
        }
        true
    }

    /// Puts `faces` into the dialog's target patch as one undo step and says what happened.
    fn assign_faces(&mut self, faces: &[Vec<VertexId>]) {
        let target = match &self.patching.dialog.target {
            TargetChoice::Existing(name) => PatchTarget::Existing(name.clone()),
            TargetChoice::New => match self.patching.dialog.new_type.patch_type() {
                Ok(patch_type) => PatchTarget::New {
                    name: self.patching.dialog.new_name.trim().to_string(),
                    patch_type,
                    groups: self.patching.dialog.new_groups.groups.clone(),
                },
                Err(problem) => {
                    self.messages.notices.post(Severity::Warning, problem);
                    return;
                }
            },
        };
        self.assign_faces_to(faces, target);
    }

    /// Puts `faces` into `target` as one undo step and says what happened.
    pub(super) fn assign_faces_to(&mut self, faces: &[Vec<VertexId>], target: PatchTarget) {
        if faces.is_empty() {
            self.messages.notices.post(
                Severity::Note,
                Message::new(report::patches::PICK_FACES_TO_ASSIGN),
            );
            return;
        }
        let Some(document) = &self.document else {
            return;
        };
        let target_name = match &target {
            PatchTarget::Existing(name) | PatchTarget::New { name, .. } => name.clone(),
        };
        let is_new = matches!(target, PatchTarget::New { .. });
        let found = faces_of_keys(&document.model, faces);
        let change = match commands_to_assign(&document.model, &found, &target) {
            Ok(change) => change,
            Err(problem) => {
                self.messages.notices.post(Severity::Warning, problem);
                return;
            }
        };
        let note = assignment_note(&change, &target_name);
        if change.commands.is_empty() {
            self.messages.notices.post(Severity::Note, note);
            return;
        }
        let label = Message::new(status::step::ASSIGN_FACES).with("patch", &target_name);
        let is_done = {
            let faces = Self::faces_to_assign(&found);
            let to = Some(target);
            self.take_mark(label, Mark::Faces { faces, to })
        };
        if is_done {
            self.messages.notices.post(Severity::Note, note);
            if is_new {
                let dialog = &mut self.patching.dialog;
                dialog.target = TargetChoice::Existing(target_name);
                dialog.new_name.clear();
                dialog.new_groups = GroupFields::default();
            }
        }
    }

    /// Takes `faces` out of their patches as one undo step, so they go to the default patch.
    fn unassign_faces(&mut self, faces: &[Vec<VertexId>]) {
        if faces.is_empty() {
            self.messages.notices.post(
                Severity::Note,
                Message::new(report::patches::PICK_FACES_TO_UNASSIGN),
            );
            return;
        }
        let Some(document) = &self.document else {
            return;
        };
        let default = default_patch_name(&document.model);
        let found = faces_of_keys(&document.model, faces);
        let change = commands_to_unassign(&document.model, &found);
        if change.n_changed == 0 {
            self.messages.notices.post(
                Severity::Note,
                Message::new(report::patches::UNASSIGNED_ALREADY).with("default", default),
            );
            return;
        }
        let text = Message::new(report::patches::FACES_UNASSIGNED)
            .with_text(
                "faces",
                Message::new(report::count::FACES).with("n", change.n_changed),
            )
            .with("default", default);
        let label = Message::new(status::step::UNASSIGN_FACES);
        let is_done = {
            let faces = Self::faces_to_assign(&found);
            self.take_mark(label, Mark::Faces { faces, to: None })
        };
        if is_done {
            self.messages.notices.post(Severity::Note, text);
        }
    }

    /// The Assign patch window below the legend: the target, the new patch's fields,
    /// Assign and Unassign, and what the picked faces are.
    pub(super) fn show_patch_dialog(
        &mut self,
        ctx: &egui::Context,
        dock: Option<&mut egui::Ui>,
        overlay: Option<&mut OverlayLayout>,
    ) {
        if !self.is_assign_patch_open() {
            return;
        }
        self.patching.dialog.had_focus = self.patching.dialog.has_focus_now;
        let id = egui::Id::new("patch_dialog");
        let place =
            overlay.map(|o| o.place_area(ctx, id, OverlaySide::Information, OverlayEdge::Top));
        let names = self.scene.patch_names();
        let groups = self.scene.group_names();
        let unit = self.unit_label();
        let picked = self.picked_face_keys();
        let n_internal = self.document.as_ref().map_or(0, |d| {
            faces_of_keys(&d.model, &picked)
                .iter()
                .filter(|(_, internal)| *internal)
                .count()
        });
        let default = self
            .document
            .as_ref()
            .map_or_else(String::new, |d| default_patch_name(&d.model));
        if std::mem::take(&mut self.patching.dialog.focus_name) {
            ctx.memory_mut(|m| m.request_focus(name_field_id()));
        }
        let mut is_assign_clicked = false;
        let mut is_unassign_clicked = false;
        let mut is_open = true;
        super::side_panel::Dialog::with_id(
            id,
            Message::new(labels::tools::FAMILY_TOOL)
                .with("family", text_src::label(labels::tools::ASSIGN))
                .with("tool", text_src::label(labels::tools::PATCH))
                .resolve(),
            text_src::help::patch_editor::ASSIGN_PATCH_WINDOW,
        )
        .show_at(ctx, dock, place, &mut is_open, |ui| {
            let dialog = &mut self.patching.dialog;
            let shown = match &dialog.target {
                TargetChoice::Existing(name) => name.clone(),
                TargetChoice::New => text_src::label(labels::patches::NEW_PATCH).to_string(),
            };
            egui::ComboBox::from_id_salt("patch_target")
                .selected_text(shown)
                .width(FIELD_WIDTH)
                .show_ui(ui, |ui| {
                    for name in &names {
                        ui.selectable_value(
                            &mut dialog.target,
                            TargetChoice::Existing(name.clone()),
                            name,
                        );
                    }
                    ui.selectable_value(
                        &mut dialog.target,
                        TargetChoice::New,
                        text_src::label(labels::patches::NEW_PATCH),
                    );
                });
            if dialog.target == TargetChoice::New {
                ui.horizontal(|ui| {
                    ui.label(text_src::label(labels::common::NAME));
                    let field = ui.add(
                        egui::TextEdit::singleline(&mut dialog.new_name)
                            .id(name_field_id())
                            .desired_width(FIELD_WIDTH)
                            .hint_text(text_src::label(labels::patches::INLET)),
                    );
                    if field.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                        is_assign_clicked = true;
                    }
                });
                let neighbours: Vec<String> = names
                    .iter()
                    .filter(|n| **n != dialog.new_name.trim())
                    .cloned()
                    .collect();
                dialog
                    .new_type
                    .show(ui, "new_patch", false, &neighbours, &unit);
                dialog.new_groups.show(ui, "new_patch", &groups);
            }
            ui.horizontal(|ui| {
                is_assign_clicked |= ui
                    .button(text_src::label(labels::common::ASSIGN_ENTER))
                    .clicked();
                is_unassign_clicked |= ui
                    .button(text_src::label(labels::common::UNASSIGN_U))
                    .clicked();
            });
            let faces = Message::new(report::count::FACES).with("n", picked.len());
            let status = match (picked.is_empty(), n_internal > 0) {
                (true, _) => Message::new(status::window::assign::NONE_PICKED),
                (false, false) => {
                    Message::new(status::window::assign::PICKED).with_text("faces", faces)
                }
                (false, true) => Message::new(status::window::assign::PICKED_INTERNAL)
                    .with_text("faces", faces)
                    .with("n_internal", n_internal),
            };
            ui.label(egui::RichText::new(status.resolve()).small().weak());
            ui.label(
                egui::RichText::new(
                    Message::new(status::window::assign::UNASSIGNED_GO_TO)
                        .with("default", &default)
                        .resolve(),
                )
                .small()
                .weak(),
            );
        });
        self.patching.dialog.has_focus_now = ctx.memory(|m| m.has_focus(name_field_id()));
        if is_assign_clicked {
            self.assign_faces(&picked);
        }
        if is_unassign_clicked {
            self.unassign_faces(&picked);
        }
        if !is_open {
            self.close_assign_window();
        }
    }

    /// The menu on `n` faces: whether it is open, and what was chosen in it.
    fn show_face_menu(
        &self,
        response: &egui::Response,
        n: usize,
    ) -> (bool, Option<FaceMenuChoice>) {
        let names = self.scene.patch_names();
        let groups = self.scene.group_names();
        let mut choice = None;
        let shown = response.context_menu(|ui| {
            let what = Message::new(report::count::FACES).with("n", n).resolve();
            ui.label(egui::RichText::new(what).small().weak());
            ui.menu_button(
                Message::new(labels::tools::FAMILY_TOOL)
                    .with("family", text_src::label(labels::tools::ASSIGN))
                    .with("tool", text_src::label(labels::tools::PATCH))
                    .resolve(),
                |ui| {
                    for name in &names {
                        if ui.button(name).clicked() {
                            choice = Some(FaceMenuChoice::Assign(name.clone()));
                        }
                    }
                    if names.is_empty() {
                        ui.label(
                            egui::RichText::new(text_src::label(labels::common::EMPTY)).weak(),
                        );
                    }
                },
            );
            ui.menu_button(text_src::label(labels::common::ASSIGN_GROUP), |ui| {
                if let Some(group) = group_menu_items(ui, &groups) {
                    choice = Some(FaceMenuChoice::AssignGroup(group));
                }
            });
            if ui
                .button(text_src::label(labels::common::UNASSIGN))
                .clicked()
            {
                choice = Some(FaceMenuChoice::Unassign);
            }
            if ui
                .button(text_src::label(labels::patches::NEW_PATCH))
                .clicked()
            {
                choice = Some(FaceMenuChoice::NewPatch);
            }
            if ui
                .button(text_src::label(labels::common::NEW_GROUP))
                .clicked()
            {
                choice = Some(FaceMenuChoice::NewGroup);
            }
        });
        (shown.is_some(), choice)
    }

    /// The right-click menu on a face while Assign patch is open: Assign patch, Assign group,
    /// Unassign, New patch, New group. It acts on all picked faces when the clicked face is
    /// one of them, else on that face.
    pub(super) fn handle_face_menu(
        &mut self,
        response: &egui::Response,
        hovered: Option<&Hovered>,
    ) {
        if !self.is_assign_patch_open() {
            self.patching.menu_faces = None;
            return;
        }
        if response.secondary_clicked() {
            self.patching.menu_faces = match hovered {
                Some(Hovered::Face(face)) => {
                    let key = crate::selection::element_key(&face.corners);
                    let picked = self.picked_face_keys();
                    if picked.contains(&key) {
                        Some(picked)
                    } else {
                        self.pick.selection.replace(ElementKind::Face, &key);
                        self.history.edits.hold_selection(&self.pick.selection);
                        Some(vec![key])
                    }
                }
                _ => None,
            };
        }
        let Some(faces) = self.patching.menu_faces.clone() else {
            return;
        };
        let (is_shown, choice) = self.show_face_menu(response, faces.len());
        let is_closed = !is_shown && !response.secondary_clicked();
        if is_closed || choice.is_some() {
            self.patching.menu_faces = None;
        }
        let is_finished = is_closed || choice.is_some();
        let keeps_selection_held = matches!(
            choice,
            Some(FaceMenuChoice::NewPatch | FaceMenuChoice::NewGroup)
        );
        match choice {
            Some(FaceMenuChoice::Assign(name)) => {
                self.assign_faces_to(&faces, PatchTarget::Existing(name));
            }
            Some(FaceMenuChoice::AssignGroup(group)) => self.assign_group_to_faces(&faces, &group),
            Some(FaceMenuChoice::Unassign) => self.unassign_faces(&faces),
            Some(FaceMenuChoice::NewPatch) => {
                self.patching.dialog.target = TargetChoice::New;
                self.patching.dialog.focus_name = true;
            }
            Some(FaceMenuChoice::NewGroup) => {
                let patches = self.document.as_ref().map_or_else(Vec::new, |d| {
                    patches_of_faces(&d.model, &faces_of_keys(&d.model, &faces))
                });
                self.open_new_group_window(patches);
            }
            None => {}
        }
        if is_finished && !keeps_selection_held {
            self.history
                .edits
                .release_held_selection(&self.pick.selection);
        }
    }

    /// Acts on what was done in the legend: select a row's faces (`Shift`: add or take
    /// out), open the editor for a patch or the default patch, delete a patch.
    pub(super) fn handle_legend_event(&mut self, event: LegendEvent, is_shift_held: bool) {
        match event {
            LegendEvent::SelectRegion(region) => {
                self.select_region(region.as_deref(), is_shift_held)
            }
            LegendEvent::HoverRegion(region) => self.pick.legend_region = Some(region),
            LegendEvent::Select(role) => {
                let faces = self.scene.faces_with_role(&role);
                if is_shift_held {
                    self.pick.selection.toggle_all(ElementKind::Face, &faces);
                } else {
                    self.select_explicitly(ElementKind::Face, &faces);
                }
            }
            LegendEvent::Edit(FaceRole::Patch(index)) => {
                let (Some(name), Some(document)) = (self.scene.patch_name(index), &self.document)
                else {
                    return;
                };
                if let Some(patch) = document.model.patch(name) {
                    self.patching.editor = Some(PatchEditor {
                        original: Some(patch.name.clone()),
                        name: patch.name.clone(),
                        patch_type: TypeFields::of(&patch.patch_type, self.metres_per_unit()),
                        groups: GroupFields::of(&patch.groups),
                        does_couple_partner: true,
                    });
                }
            }
            LegendEvent::Edit(_) => {
                let Some(document) = &self.document else {
                    return;
                };
                let (name, patch_type) = match &document.model.settings().default_patch {
                    Some(default) => (default.name.clone(), default.patch_type.clone()),
                    None => ("defaultFaces".to_string(), PatchType::Empty),
                };
                self.patching.editor = Some(PatchEditor {
                    original: None,
                    name,
                    patch_type: TypeFields::of(&patch_type, self.metres_per_unit()),
                    groups: GroupFields::default(),
                    does_couple_partner: false,
                });
            }
            LegendEvent::Delete(FaceRole::Patch(index)) => {
                let Some(name) = self.scene.patch_name(index).map(ToString::to_string) else {
                    return;
                };
                let label = Message::new(status::step::DELETE_PATCH).with("name", &name);
                if self.take_mark(label, Mark::DeletePatch(name.clone())) {
                    let default = self
                        .document
                        .as_ref()
                        .map_or_else(String::new, |d| default_patch_name(&d.model));
                    self.messages.notices.post(
                        Severity::Note,
                        Message::new(report::patches::PATCH_DELETED)
                            .with("name", name)
                            .with("default", default),
                    );
                }
            }
            LegendEvent::Delete(_) => {}
            LegendEvent::AssignGroup(FaceRole::Patch(index), group) => {
                if let Some(name) = self.scene.patch_name(index) {
                    let patches = vec![name.to_string()];
                    self.assign_group_to_patches(&patches, &group);
                }
            }
            LegendEvent::AssignGroup(..) => {}
            LegendEvent::NewGroup(FaceRole::Patch(index)) => {
                if let Some(name) = self.scene.patch_name(index) {
                    let patches = vec![name.to_string()];
                    self.open_new_group_window(patches);
                }
            }
            LegendEvent::NewGroup(_) => {}
        }
    }
}
