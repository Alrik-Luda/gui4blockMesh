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

use crate::editing::step_marks::Mark;
use crate::ui::help::HelpHover;
use mesh_model::{BlockMeshModel, DefaultPatch, ModelCommand, PatchType, VertexId};

use super::ViewportApp;
use super::patch_types::{FIELD_WIDTH, TypeFields};
use crate::editing::patches::{
    PatchTarget, assignment_note, commands_to_add_to_group, commands_to_assign,
    commands_to_delete_patch, commands_to_edit_patch, commands_to_unassign, default_patch_name,
    faces_of_keys, parse_groups, patch_name_problem, patches_of_faces,
};
use crate::input::shortcuts::InputAction;
use crate::selection::{ElementKind, SelectionFilter};
use crate::ui::overlay::{OverlayEdge, OverlayLayout, OverlaySide};
use crate::viewport::scene::legend::{LegendEvent, group_menu_items};
use crate::viewport::scene::{FaceRole, Hovered};
use diagnostics::Severity;
use text_src::{Message, ReportId, help, labels, report, status};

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
    new_type: TypeFields,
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

/// The patch editor window: a patch's (or the default patch's) name, type and groups.
#[derive(Clone, Debug)]
pub(super) struct PatchEditor {
    /// The patch edited, or `None` for the default patch.
    pub(super) original: Option<String>,
    /// The name being typed.
    pub(super) name: String,
    /// The type being edited.
    pub(super) patch_type: TypeFields,
    /// The groups the patch is in.
    groups: GroupFields,
    /// "Couple both sides": the partner gets the matching type, a former partner is freed.
    pub(super) does_couple_partner: bool,
}

/// The groups of a patch being edited: a dropdown like Type's, where each existing group is
/// ticked on or off and "Other…" opens a field for a new one.
#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct GroupFields {
    /// The groups chosen.
    groups: Vec<String>,
    /// True after "Other…": the field for a new group shows.
    is_adding: bool,
    /// The new group being typed.
    typed: String,
}

impl GroupFields {
    /// The groups chosen.
    pub(super) fn chosen(&self) -> Vec<String> {
        self.groups.clone()
    }

    /// Fields holding `groups`.
    pub(super) fn of(groups: &[String]) -> Self {
        Self {
            groups: groups.to_vec(),
            ..Self::default()
        }
    }

    /// The "Groups" row (label and dropdown, like "Type") and, after "Other…", a row with the
    /// field for a new group. `known` are the groups of the model.
    pub(super) fn show(&mut self, ui: &mut egui::Ui, id: &str, known: &[String]) {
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

/// The "New group…" window: a name for a new group for the patches it was opened for.
#[derive(Clone, Debug, Default)]
pub(super) struct NewGroupWindow {
    /// The patches that go into the new group.
    patches: Vec<String>,
    /// The name being typed.
    name: String,
    /// Give the name field the keyboard next frame.
    is_focus_pending: bool,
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
        self.assign_window == Some(AssignKind::Patch)
    }

    /// True while an Assign window (patch or region) is open.
    pub(super) fn is_assign_window_open(&self) -> bool {
        self.assign_window.is_some()
    }

    /// Opens the Assign window of `kind`: leaves the transform tools and switches the filter
    /// to faces (patch) or blocks (region); it stays so after closing.
    pub(super) fn open_assign_window(&mut self, kind: AssignKind) {
        if self.is_transform_tool_active() {
            self.leave_transform_tools();
        }
        self.assign_window = Some(kind);
        let kind_shown = match kind {
            AssignKind::Patch => ElementKind::Face,
            AssignKind::Region => ElementKind::Block,
        };
        self.selection_filter = SelectionFilter::Only(kind_shown);
        self.active_kind = kind_shown;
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
        self.assign_window = None;
        self.patching.dialog.focus_name = false;
        self.patching.menu_faces = None;
        self.region_state.dialog.focus_name = false;
        self.region_state.menu_blocks = None;
    }

    /// `P` or `Shift+P`: opens the Assign window of `kind`, or closes it if it is open.
    fn toggle_assign_window(&mut self, kind: AssignKind) {
        if self.assign_window == Some(kind) {
            self.close_assign_window();
        } else {
            self.open_assign_window(kind);
        }
    }

    /// The picked faces (explicit, not implied), as selection keys.
    pub(super) fn picked_face_keys(&self) -> Vec<Vec<VertexId>> {
        self.selection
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
        let kind = self.assign_window;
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
                    self.notices.post(Severity::Warning, problem);
                    return;
                }
            },
        };
        self.assign_faces_to(faces, target);
    }

    /// Puts `faces` into `target` as one undo step and says what happened.
    pub(super) fn assign_faces_to(&mut self, faces: &[Vec<VertexId>], target: PatchTarget) {
        if faces.is_empty() {
            self.notices.post(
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
                self.notices.post(Severity::Warning, problem);
                return;
            }
        };
        let note = assignment_note(&change, &target_name);
        if change.commands.is_empty() {
            self.notices.post(Severity::Note, note);
            return;
        }
        let label = Message::new(status::step::ASSIGN_FACES).with("patch", &target_name);
        let is_done = if self.has_step_tree {
            let faces = Self::faces_to_assign(&found);
            let to = Some(target);
            self.take_mark(label, Mark::Faces { faces, to })
        } else {
            self.apply_edit(label, change.commands)
        };
        if is_done {
            self.notices.post(Severity::Note, note);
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
            self.notices.post(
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
            self.notices.post(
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
        let is_done = if self.has_step_tree {
            let faces = Self::faces_to_assign(&found);
            self.take_mark(label, Mark::Faces { faces, to: None })
        } else {
            self.apply_edit(label, change.commands)
        };
        if is_done {
            self.notices.post(Severity::Note, text);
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
        super::side_panel::tool_frame(
            ctx,
            dock,
            id,
            place,
            &Message::new(labels::tools::FAMILY_TOOL)
                .with("family", text_src::label(labels::tools::ASSIGN))
                .with("tool", text_src::label(labels::tools::PATCH))
                .resolve(),
            &mut is_open,
            text_src::help::patch_editor::ASSIGN_PATCH_WINDOW,
            |ui| {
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
            },
        );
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
                        self.selection.replace(ElementKind::Face, &key);
                        self.history.hold_selection(&self.selection);
                        Some(vec![key])
                    }
                }
                _ => None,
            };
        }
        let Some(faces) = self.patching.menu_faces.clone() else {
            return;
        };
        let names = self.scene.patch_names();
        let groups = self.scene.group_names();
        let mut choice = None;
        let shown = response.context_menu(|ui| {
            let what = Message::new(report::count::FACES)
                .with("n", faces.len())
                .resolve();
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
        let is_closed = shown.is_none() && !response.secondary_clicked();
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
            self.history.release_held_selection(&self.selection);
        }
    }

    /// Opens the "New group…" window for `patches`; says so instead when there are none
    /// (faces in no patch).
    fn open_new_group_window(&mut self, patches: Vec<String>) {
        if patches.is_empty() {
            self.notices.post(
                Severity::Note,
                Message::new(report::patches::FACES_WITHOUT_PATCH),
            );
            self.history.release_held_selection(&self.selection);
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
    pub(super) fn show_new_group_window(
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
        super::side_panel::dialog_frame(
            ctx,
            dock,
            text_src::label(labels::patches::NEW_GROUP),
            egui::Id::new("new_group_window"),
            &mut is_open,
            egui::Align2::CENTER_CENTER,
            |ui| {
                crate::ui::help::window_area(ui, text_src::help::patch_editor::NEW_GROUP_WINDOW);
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
            },
        );
        if !is_open || is_cancelled {
            self.patching.new_group = None;
            self.history.release_held_selection(&self.selection);
            return;
        }
        if !is_assigned {
            return;
        }
        let window = self.patching.new_group.clone().expect("checked above");
        let Some(group) = parse_groups(&window.name).into_iter().next() else {
            self.notices.post(
                Severity::Warning,
                Message::new(report::patches::GROUP_NAME_MISSING),
            );
            return;
        };
        self.patching.new_group = None;
        self.assign_group_to_patches(&window.patches, &group);
        self.history.release_held_selection(&self.selection);
    }

    /// Puts the patches the faces are in into `group`, as one undo step.
    fn assign_group_to_faces(&mut self, faces: &[Vec<VertexId>], group: &str) {
        let Some(document) = &self.document else {
            return;
        };
        let found = faces_of_keys(&document.model, faces);
        let patches = patches_of_faces(&document.model, &found);
        self.assign_group_to_patches(&patches, group);
    }

    /// Puts `patches` into `group`, as one undo step, and says so.
    fn assign_group_to_patches(&mut self, patches: &[String], group: &str) {
        let Some(document) = &self.document else {
            return;
        };
        if patches.is_empty() {
            self.notices.post(
                Severity::Note,
                Message::new(report::patches::FACES_WITHOUT_PATCH),
            );
            return;
        }
        let commands = commands_to_add_to_group(&document.model, patches, group);
        if commands.is_empty() {
            self.notices.post(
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
        let is_done = if self.has_step_tree {
            let (patches, group) = (patches.to_vec(), group.to_string());
            self.take_mark(label, Mark::Group { patches, group })
        } else {
            self.apply_edit(label, commands)
        };
        if is_done {
            self.notices.post(Severity::Note, text);
        }
    }

    /// Acts on what was done in the legend: select a row's faces (`Shift`: add or take
    /// out), open the editor for a patch or the default patch, delete a patch.
    pub(super) fn handle_legend_event(&mut self, event: LegendEvent, is_shift_held: bool) {
        match event {
            LegendEvent::SelectRegion(region) => {
                self.select_region(region.as_deref(), is_shift_held)
            }
            LegendEvent::HoverRegion(region) => self.legend_hover = Some(region),
            LegendEvent::Select(role) => {
                let faces = self.scene.faces_with_role(&role);
                if is_shift_held {
                    self.selection.toggle_all(ElementKind::Face, &faces);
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
                let (Some(name), Some(document)) = (self.scene.patch_name(index), &self.document)
                else {
                    return;
                };
                let name = name.to_string();
                let commands = commands_to_delete_patch(&document.model, &name);
                let label = Message::new(status::step::DELETE_PATCH).with("name", &name);
                let is_done = if self.has_step_tree {
                    self.take_mark(label, Mark::DeletePatch(name.clone()))
                } else {
                    self.apply_edit(label, commands)
                };
                if is_done {
                    let default = self
                        .document
                        .as_ref()
                        .map_or_else(String::new, |d| default_patch_name(&d.model));
                    self.notices.post(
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

    /// The patch editor window: name, type (with the partner, transform and the rest of a
    /// coupled type) and groups of a patch, or name and type of the default
    /// patch. Apply makes it one undo step; with "Couple both sides" the partner is set to
    /// match in the same step.
    pub(super) fn show_patch_editor(&mut self, ctx: &egui::Context, dock: Option<&mut egui::Ui>) {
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
        super::side_panel::dialog_frame(
            ctx,
            dock,
            title,
            egui::Id::new("patch_editor"),
            &mut is_open,
            egui::Align2::CENTER_CENTER,
            |ui| {
                crate::ui::help::window_area(ui, text_src::help::patch_editor::WINDOW);
                ui.horizontal(|ui| {
                    ui.label(text_src::label(labels::common::NAME));
                    ui.add(egui::TextEdit::singleline(&mut editor.name).desired_width(FIELD_WIDTH));
                });
                let neighbours: Vec<String> = names
                    .iter()
                    .filter(|n| {
                        Some(n.as_str()) != editor.original.as_deref() && **n != editor.name
                    })
                    .cloned()
                    .collect();
                let is_patch = editor.original.is_some();
                let event =
                    editor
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
            },
        );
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
    pub(super) fn apply_patch_editor(&mut self) {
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
                self.notices.post(Severity::Warning, problem);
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
                (label, edit.commands, edit.notes)
            }),
            None => match patch_name_problem(&document.model, &name, None) {
                Some(problem) => Err(problem),
                None => {
                    let mut settings = document.model.settings().clone();
                    settings.default_patch = Some(DefaultPatch {
                        name: name.clone(),
                        patch_type,
                    });
                    Ok((
                        Message::new(status::step::EDIT_DEFAULT_PATCH),
                        vec![ModelCommand::set_settings(settings)],
                        Vec::new(),
                    ))
                }
            },
        };
        match result {
            Ok((label, commands, notes)) => {
                let is_done = if self.has_step_tree {
                    self.take_mark(label, mark)
                } else {
                    self.apply_edit(label, commands)
                };
                if is_done {
                    self.patching.editor = None;
                    if let TargetChoice::Existing(target) = &self.patching.dialog.target
                        && editor.original.as_ref() == Some(target)
                    {
                        self.patching.dialog.target = TargetChoice::Existing(name);
                    }
                    if !notes.is_empty() {
                        let message = diagnostics::joined_sentences(notes);
                        self.notices
                            .post(Severity::Note, message.expect("notes are not empty"));
                    }
                }
            }
            Err(problem) => self.notices.post(Severity::Warning, problem),
        }
    }

    /// "Work out from the geometry" in the patch editor: fills in the transform OpenFOAM 14
    /// finds between the edited patch and its neighbour, or says why it cannot.
    pub(super) fn work_out_editor_transform(&mut self) {
        let (Some(editor), Some(document)) = (&mut self.patching.editor, &self.document) else {
            return;
        };
        let own = editor.original.as_deref();
        let problem = worked_out(&document.model, own, &mut editor.patch_type);
        if let Some(problem) = problem {
            self.notices.post(Severity::Note, problem);
        }
    }
}

/// Fills the transform OpenFOAM 14 finds between patch `own` and the neighbour of `fields`
/// into `fields`; what to say if it finds none.
pub(super) fn worked_out(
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
