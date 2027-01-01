//! What each command does: which are offered right now, which are switched on, which one a key
//! means, and carrying one out. The camera's and the panes' are in `view_actions.rs`.

use super::ViewportApp;
use crate::app::patches::AssignKind;
use crate::app::records::{orientation_gizmo_of, orientation_gizmo_setting_of};
use crate::input::keymap::Keymap;
use crate::input::shortcuts::{InputAction, WorkPlaneChoice};
use crate::selection::{ElementKind, MouseTool, Selection, SelectionFilter};
use crate::ui::file_dialog::FileDialog;
use crate::viewport::camera::Projection;
use diagnostics::{Report, ReportSource, Severity};
use text_src::{Message, report};

/// Zoom factor of one `+` key press (`-` uses its inverse).
pub(super) const KEY_ZOOM_FACTOR: f64 = 0.8;

/// Lets the window fill the screen, or gives it its place back.
fn toggle_fullscreen(ctx: &egui::Context) {
    let is_fullscreen = ctx.input(|i| i.viewport().fullscreen.unwrap_or(false));
    ctx.send_viewport_cmd(egui::ViewportCommand::Fullscreen(!is_fullscreen));
}

impl ViewportApp {
    /// The action a key press stands for: of the actions bound to its chord, one that acts
    /// inside the active tool family (the pivot inside the transform tools only while
    /// something is selected), else the one that acts everywhere. `None` if none applies.
    pub(super) fn resolve_key_press(&self, candidates: &[InputAction]) -> Option<InputAction> {
        use crate::input::shortcuts::KeyScope;
        let applies = |action: InputAction| match action.key_scope() {
            KeyScope::Global => false,
            KeyScope::TransformTools => {
                self.is_transform_tool_active()
                    && (action != InputAction::TogglePivotEditing
                        || !self.pick.selection.is_empty())
            }
            KeyScope::AssignWindows => self.is_assign_window_open(),
            KeyScope::AnyTool => self.is_transform_tool_active() || self.is_assign_window_open(),
        };
        candidates
            .iter()
            .copied()
            .find(|a| applies(*a))
            .or_else(|| {
                candidates
                    .iter()
                    .copied()
                    .find(|a| a.key_scope() == KeyScope::Global)
            })
    }

    /// Changes the key bindings (preset, custom keys) and saves them in the user settings.
    /// Keys the change binds twice are reported; of two actions on one key, the earlier in
    /// the menus wins. Used by the Keys tab of the Preferences window.
    pub fn change_keymap(&mut self, change: impl FnOnce(&mut Keymap)) {
        change(&mut self.settings.keymap);
        let settings = self.settings.keymap.to_settings();
        let problem = self
            .settings
            .session
            .update_keymap_settings(|stored| *stored = settings);
        self.settle_save(report::program::SETTINGS_NOT_SAVED, problem);
        for clash in self.settings.keymap.clashes() {
            let names: Vec<&str> = clash.actions.iter().map(|a| a.menu_item()).collect();
            let message = Message::new(report::program::KEY_CLASH)
                .with("key", clash.chord.display_text())
                .with_text(
                    "actions",
                    text_src::joined_names(&names, report::common::LIST_AND).expect("not empty"),
                )
                .with("action", names[0]);
            self.messages
                .notices
                .post(Severity::Warning, message.clone());
            self.messages.reports.push(Report::new(
                Severity::Warning,
                ReportSource::Program,
                message,
            ));
        }
    }

    /// ` (key)` for a notice that names the key of `action`; empty without one.
    pub(super) fn key_hint(&self, ctx: &egui::Context, action: InputAction) -> String {
        let key = self.settings.keymap.key_text(ctx, action);
        if key.is_empty() {
            key
        } else {
            format!(" ({key})")
        }
    }

    /// Whether a menu item does something right now.
    pub(super) fn is_action_enabled(&self, action: InputAction) -> bool {
        match action {
            InputAction::SetWorkPlane(WorkPlaneChoice::PickedPlane) => {
                self.picked_reference_plane().is_some()
            }
            InputAction::SetWorkPlane(_) => self.document.is_some(),
            InputAction::LookAtWorkPlane => self.placed_work_plane().is_some(),
            InputAction::SnapToPlane | InputAction::LockToPlane => {
                !self.pick.selection.points().is_empty() && self.snap_target_plane().is_some()
            }
            InputAction::ExportDictionary
            | InputAction::ImportGeometry
            | InputAction::SelectAll
            | InputAction::InvertSelection
            | InputAction::MakeImpliedExplicit
            | InputAction::FitView
            | InputAction::FitAll
            | InputAction::CloseDictionary => self.document.is_some(),
            InputAction::Undo => {
                self.document.is_some()
                    && !self.is_busy()
                    && self.history.edits.can_undo(&self.pick.selection)
            }
            InputAction::Redo => {
                self.document.is_some()
                    && !self.is_busy()
                    && self.history.edits.can_redo(&self.pick.selection)
            }
            InputAction::ShowHistory => self.document.is_some(),
            InputAction::ShowPreferences
            | InputAction::ShowHelp
            | InputAction::ShowHelpContents => true,
            InputAction::DeleteSelection => {
                self.document.is_some() && !self.pick.selection.is_empty()
            }
            InputAction::ToggleMoveTool => self.document.is_some(),
            // Editing the pivot only moves it: the other transforms wait for Geometry mode.
            InputAction::ToggleRotateTool | InputAction::ToggleScaleTool => {
                self.document.is_some() && !self.transform.is_pivot_editing
            }
            InputAction::ToggleSubdivideTool => {
                self.document.is_some() && !self.transform.is_pivot_editing
            }
            InputAction::ToggleLassoTool => false,
            InputAction::LockAxis(_) | InputAction::LockPlane(_) => self.is_transform_tool_active(),
            InputAction::TogglePivotEditing => {
                self.is_transform_tool_active() && !self.pick.selection.is_empty()
            }
            InputAction::ToggleLocalFrame => {
                self.is_transform_tool_active() && self.picks_local_frame().is_some()
            }
            InputAction::FocusToolDialog => {
                self.is_transform_tool_active() || self.is_assign_window_open()
            }
            InputAction::ToggleAssignPatch
            | InputAction::ToggleAssignRegion
            | InputAction::EditEdge
            | InputAction::EditFace
            | InputAction::EditElement
            | InputAction::CreateVertex
            | InputAction::CreateEdge
            | InputAction::CreateFace
            | InputAction::CreateBlock
            | InputAction::ExtrudeFaces
            | InputAction::RevolveFaces
            | InputAction::ReferenceGeometry
            | InputAction::Variables
            | InputAction::MeshQuality
            | InputAction::EditBlock
            | InputAction::Replicate(_)
            | InputAction::MergePoints
            | InputAction::JoinBlocks
            | InputAction::SplitPlane
            | InputAction::InsertTemplate
            | InputAction::ReorderVertices
            | InputAction::ReorderVerticesAdvanced
            | InputAction::EditNonConformalCouples
            | InputAction::SetEdgeShape(_)
            | InputAction::CopyEdgeShape
            | InputAction::ShowRelations
            | InputAction::ToggleGeometry
            | InputAction::ShowGeometry
            | InputAction::LockInPlace
            | InputAction::Unlock => self.document.is_some(),
            InputAction::AssignToTarget
            | InputAction::UnassignSelection
            | InputAction::NewTarget => self.is_assign_window_open(),
            _ => true,
        }
    }

    /// Esc closes what is innermost, one thing for each press: the stack disc, a drag before
    /// the dialog of the step it goes on with, what is pending in the Element section's
    /// editor, the tool windows. False if there is none of them.
    pub(super) fn leave_innermost(&mut self) -> bool {
        if self.close_stack_disc() {
            return true;
        }
        if self.transform.drag.is_some() {
            self.cancel_transform_drag();
        } else if self.section.is_pending {
            self.close_element_editors();
        } else if self.has_tool_window() {
            self.close_tool_windows();
        } else {
            return false;
        }
        true
    }

    /// Opens an editor of the Element section by `open` and puts the keyboard into it.
    pub(super) fn open_element_editor(&mut self, open: impl FnOnce(&mut Self)) {
        open(self);
        self.focus_element_editor();
    }

    /// Changes the selection by `how`, given the kind the filter asks for and all elements of
    /// that kind.
    pub(super) fn select_among_all(
        &mut self,
        how: impl FnOnce(&mut Selection, ElementKind, &[Vec<mesh_model::VertexId>]),
    ) {
        let kind = self.pick.filter.kind(self.pick.active_kind);
        how(
            &mut self.pick.selection,
            kind,
            &self.scene.elements_of(kind),
        );
    }

    /// Takes the box tool of `mode`, or leaves it.
    pub(super) fn toggle_box_tool(&mut self, mode: crate::selection::BoxMode) {
        if self.is_transform_tool_active() {
            self.leave_transform_tools();
        }
        self.pick.mouse_tool = if self.pick.mouse_tool == MouseTool::Box(mode) {
            MouseTool::Select
        } else {
            MouseTool::Box(mode)
        };
        self.pick.box_drag = None;
    }

    /// Applies one [`InputAction`] to the application state.
    pub(super) fn handle_action(&mut self, action: InputAction, ctx: &egui::Context) {
        if action == InputAction::LeaveTool && self.leave_innermost() {
            return;
        }
        if self.handle_assign_action(action, ctx) {
            return;
        }
        if self.handle_transform_action(action, ctx) {
            return;
        }
        match action {
            InputAction::ToggleMoveTool
            | InputAction::ToggleLassoTool
            | InputAction::ToggleRotateTool
            | InputAction::ToggleScaleTool
            | InputAction::LockAxis(_)
            | InputAction::LockPlane(_)
            | InputAction::TogglePivotEditing
            | InputAction::ToggleLocalFrame
            | InputAction::FocusToolDialog
            | InputAction::ToggleAssignPatch
            | InputAction::ToggleAssignRegion
            | InputAction::AssignToTarget
            | InputAction::UnassignSelection
            | InputAction::NewTarget => {}
            InputAction::NewDictionary => {
                self.files.dialog = Some(FileDialog::for_creating_empty(&self.files.browse_folder));
            }
            InputAction::OpenDictionary => {
                self.files.dialog = Some(FileDialog::for_opening(&self.files.browse_folder));
            }
            InputAction::OpenCase => {
                self.files.dialog = Some(FileDialog::for_opening_case(&self.files.browse_folder));
            }
            InputAction::CloseDictionary => self.close_document(),
            InputAction::CreateVertex => self.create_vertex(),
            InputAction::CreateEdge => self.create_edge(),
            InputAction::CreateFace => self.create_face(),
            InputAction::CreateBlock => self.create_block(),
            InputAction::ExtrudeFaces => self.extrude_faces(),
            InputAction::RevolveFaces => self.open_revolve_window(),
            InputAction::ReferenceGeometry => self.open_reference_window(),
            InputAction::Variables => self.toggle_variables_window(),
            InputAction::MeshQuality => self.toggle_quality_window(),
            InputAction::LookAtWorkPlane => self.look_at_work_plane(),
            InputAction::SnapToPlane => self.snap_to_plane(false),
            InputAction::LockToPlane => self.snap_to_plane(true),
            InputAction::EditBlock => self.open_element_editor(Self::open_block_window),
            InputAction::EditEdge => self.open_element_editor(Self::open_edge_window),
            InputAction::EditFace => self.open_element_editor(Self::open_face_window),
            InputAction::EditElement => self.open_element_editor(Self::edit_element),
            InputAction::Replicate(kind) => self.open_replicate_window(kind),
            InputAction::MergePoints => self.open_merge_window(),
            InputAction::ToggleSubdivideTool => self.toggle_subdivide_tool(),
            InputAction::JoinBlocks => self.join_picked_blocks(),
            InputAction::SplitPlane => self.open_split_window(),
            InputAction::InsertTemplate => self.open_template_window(),
            InputAction::ReorderVertices => self.reorder_selected_blocks(),
            InputAction::ReorderVerticesAdvanced => self.open_reorder_window(),
            InputAction::EditNonConformalCouples => self.open_couples_window(),
            InputAction::SetEdgeShape(choice) => self.set_edge_shape(choice),
            InputAction::CopyEdgeShape => self.copy_edge_shape(),
            InputAction::ShowRelations => self.toggle_relations_window(),
            InputAction::LockInPlace => self.lock_picked_in_place(),
            InputAction::Unlock => self.unlock_picked(),
            InputAction::ToggleRelationMarks => {
                self.relations.shows_marks = !self.relations.shows_marks;
            }
            InputAction::ToggleGeometry => self.toggle_geometry(ctx),
            InputAction::ShowGeometry => {
                self.geometry.is_window_open = !self.geometry.is_window_open;
            }
            InputAction::ToggleAutoJoin => self.toggle_auto_join(),
            InputAction::ShowPreferences => self.toggle_preferences_window(),
            InputAction::ExportDictionary => self.begin_export(None),
            InputAction::ImportGeometry => self.choose_geometry_to_import(),
            InputAction::Quit => {
                self.keep_unexported_work();
                self.remember_view();
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
            InputAction::Undo | InputAction::Redo => {
                let now = ctx.input(|i| i.time);
                self.request_history_steps(action == InputAction::Undo, 1, now);
            }
            InputAction::ShowHistory => self.history.is_window_open = true,
            InputAction::ShowHelp => self
                .help_window
                .open_on(crate::ui::help::under_pointer(ctx)),
            InputAction::ShowHelpContents => self.help_window.open_on(None),
            InputAction::DeleteSelection => self.delete_selection(),
            InputAction::FitView => self.fit_view(),
            InputAction::FitAll => self.fit_all(),
            InputAction::ResetView => self.reset_view(),
            InputAction::SetStandardView(view) => {
                self.move_active_camera(|to| to.set_standard_view(view));
            }
            InputAction::RollView(direction) => {
                self.move_active_camera(|to| to.roll_quarter(direction));
            }
            InputAction::ZoomIn => {
                self.move_active_camera(|to| to.zoom_about(to.world_target, KEY_ZOOM_FACTOR));
            }
            InputAction::ZoomOut => {
                self.move_active_camera(|to| to.zoom_about(to.world_target, 1.0 / KEY_ZOOM_FACTOR));
            }
            InputAction::ToggleQuadView => self.toggle_quad_view(),
            InputAction::ToggleProjection => self.toggle_projection(ctx),
            InputAction::ToggleRotationLock => self.toggle_rotation_lock(ctx),
            InputAction::CycleOrbitMode => self.cycle_orbit_mode(ctx),
            InputAction::SwapOverlaySides => self.change_viewport_preferences(|p| {
                p.has_controls_on_right = !p.has_controls_on_right;
            }),
            InputAction::ToggleSidePanel => {
                self.change_viewport_preferences(|p| p.shows_side_panel = !p.shows_side_panel);
            }
            InputAction::ToggleViewCube => {
                self.change_viewport_preferences(|p| p.shows_view_cube = !p.shows_view_cube);
            }
            InputAction::SetOrientationGizmo(gizmo) => {
                let setting = orientation_gizmo_setting_of(gizmo);
                self.change_viewport_preferences(|p| p.orientation_gizmo = setting);
            }
            InputAction::ToggleTransitions => {
                self.change_viewport_preferences(|p| p.has_transitions = !p.has_transitions);
            }
            InputAction::ToggleSideViewsFixed => self.change_viewport_preferences(|p| {
                p.is_orthographic_orbit_locked = !p.is_orthographic_orbit_locked;
            }),
            InputAction::SetDisplayMode(mode) => self.view.options.mode = mode,
            InputAction::ToggleOrigin => {
                self.view.options.show_origin = !self.view.options.show_origin;
            }
            InputAction::SetWorkPlane(choice) => self.set_work_plane(choice),
            InputAction::ToggleWorldAxes => {
                self.view.options.show_world_axes = !self.view.options.show_world_axes;
            }
            InputAction::ToggleDivisions => {
                self.view.options.show_divisions = !self.view.options.show_divisions;
            }
            InputAction::ToggleRegionColours => self.toggle_region_colours(ctx),
            InputAction::ToggleInternalFaces => self.toggle_internal_faces(ctx),
            InputAction::ToggleReportsPanel => {
                self.messages.panel.is_open = !self.messages.panel.is_open;
            }
            InputAction::ToggleFullscreen => toggle_fullscreen(ctx),
            InputAction::ToggleBoxTool(mode) => self.toggle_box_tool(mode),
            InputAction::LeaveTool => {
                self.pick.mouse_tool = MouseTool::Select;
                self.pick.box_drag = None;
                self.history.is_window_open = false;
            }
            InputAction::SelectAll => self.select_among_all(Selection::select_all),
            InputAction::SelectNone => self.pick.selection.clear(),
            InputAction::InvertSelection => self.select_among_all(Selection::invert),
            InputAction::MakeImpliedExplicit => self.select_among_all(Selection::make_explicit),
            InputAction::SetSelectionFilter(filter) => {
                self.pick.filter = filter;
                if let SelectionFilter::Only(kind) = filter {
                    self.pick.active_kind = kind;
                }
            }
        }
    }

    /// True for menu items that are switched on: the display mode, the toggles, the
    /// projection, the rotation lock and the swapped sides.
    pub(super) fn is_action_selected(&self, action: InputAction) -> bool {
        match action {
            InputAction::ToggleBoxTool(mode) => self.pick.mouse_tool == MouseTool::Box(mode),
            InputAction::LeaveTool => self.pick.mouse_tool == MouseTool::Select,
            InputAction::ToggleMoveTool => self.pick.mouse_tool == MouseTool::Move,
            InputAction::ToggleRotateTool => self.pick.mouse_tool == MouseTool::Rotate,
            InputAction::ToggleScaleTool => self.pick.mouse_tool == MouseTool::Scale,
            InputAction::ToggleSubdivideTool => self.pick.mouse_tool == MouseTool::Subdivide,
            InputAction::ToggleAssignPatch => self.windows.assign == Some(AssignKind::Patch),
            InputAction::ToggleAssignRegion => self.windows.assign == Some(AssignKind::Region),
            InputAction::ToggleRegionColours => self.view.options.colours_by_region,
            InputAction::ToggleRelationMarks => self.relations.shows_marks,
            InputAction::ToggleGeometry => self.view.options.show_geometry,
            InputAction::ShowGeometry => self.geometry.is_window_open,
            InputAction::ShowRelations => self.relations.window.is_some(),
            InputAction::MeshQuality => self.quality.is_window_open,
            InputAction::RevolveFaces => self.windows.revolve.is_some(),
            InputAction::LockAxis(axis) => {
                self.effective_constraint() == crate::editing::TransformConstraint::Axis(axis)
            }
            InputAction::LockPlane(axis) => {
                self.effective_constraint() == crate::editing::TransformConstraint::Plane(axis)
            }
            InputAction::TogglePivotEditing => self.transform.is_pivot_editing,
            InputAction::ToggleLocalFrame => self.is_transform_local(),
            InputAction::SetSelectionFilter(filter) => self.pick.filter == filter,
            InputAction::SetDisplayMode(mode) => self.view.options.mode == mode,
            InputAction::ToggleInternalFaces => self.view.options.show_internal_faces,
            InputAction::ToggleDivisions => self.view.options.show_divisions,
            InputAction::ToggleOrigin => self.view.options.show_origin,
            InputAction::ToggleWorldAxes => self.view.options.show_world_axes,
            InputAction::SetWorkPlane(choice) => self.is_work_plane(choice),
            InputAction::ToggleProjection => {
                self.view.panes.camera(self.view.panes.active()).projection
                    == Projection::Orthographic
            }
            InputAction::ToggleRotationLock => self.view.is_rotation_locked,
            InputAction::ToggleAutoJoin => self.closes_automatically(),
            InputAction::ToggleQuadView => self.view.panes.is_quad(),
            InputAction::SwapOverlaySides => {
                self.settings
                    .session
                    .settings()
                    .viewport
                    .has_controls_on_right
            }
            InputAction::ToggleViewCube => {
                self.settings.session.settings().viewport.shows_view_cube
            }
            InputAction::ToggleSidePanel => {
                self.settings.session.settings().viewport.shows_side_panel
            }
            InputAction::SetOrientationGizmo(gizmo) => {
                orientation_gizmo_of(self.settings.session.settings().viewport.orientation_gizmo)
                    == gizmo
            }
            InputAction::ToggleTransitions => {
                self.settings.session.settings().viewport.has_transitions
            }
            InputAction::ToggleSideViewsFixed => {
                self.settings
                    .session
                    .settings()
                    .viewport
                    .is_orthographic_orbit_locked
            }
            _ => false,
        }
    }
}
