//! Top-level application: wires the menu, input, camera, viewport, reports and the open
//! dictionary together.
//!
//! This file holds the app's state, opening and closing dictionaries, the actions and the
//! frame; `viewport.rs` the panes with navigation, selection and the gizmos' events;
//! `dialogs.rs` the welcome screen and the file, export and case dialogs; `records.rs` the
//! conversions between what is saved and the live state; `history.rs` undo and redo;
//! `geometry.rs` reading the surfaces of the dictionary's geometry from the case;
//! `transform.rs` the move tool; `patches.rs` the face tools; `stacks.rs` the stack disc;
//! `create.rs` the Create menu; `blocks.rs` creating blocks, the Edit block window and
//! joining automatically; `relations.rs` the relations and locks between edges and points,
//! which every edit passes in [`ViewportApp::apply_edit`].

mod autosave;
mod block_menu;
mod block_window;
mod blocks;
mod couples_window;
mod create;
mod dialogs;
mod edge_shape_fields;
mod edge_tools;
mod edge_window;
mod element_section;
mod face_window;
mod geometry;
mod grading_preview;
mod history;
mod key_bindings;
mod live_preview;
mod patch_types;
mod patches;
mod preferences;
mod records;
mod regions;
mod relations;
mod replicate_window;
#[cfg(feature = "screenshots")]
pub mod screenshots;
mod side_panel;
mod split_window;
mod stacks;
mod subdivide_tool;
mod template_window;
mod tool_dialog;
mod transform;
mod viewport;

#[cfg(test)]
mod tests;

/// The program's name and version, as the window title shows them.
pub const APP_TITLE: &str = concat!("gui4blockMesh ", env!("CARGO_PKG_VERSION"));
use std::path::{Path, PathBuf};

use self::preferences::PreferencesWindow;
use diagnostics::{Report, ReportList, ReportSource, Severity, SeverityCounts};
use glam::{DVec2, DVec3};
use project_storage::{OrientationGizmoSetting, ProjectOverrides, StoreRoot, ThemeSetting};

use self::block_window::BlockWindow;
use self::edge_window::EdgeWindow;
use self::face_window::FaceWindow;
use self::history::{HistoryJob, HistoryKeyHold};
use self::patches::{AssignKind, PatchState};
use self::records::{
    camera_of, options_of, orbit_mode_of, orbit_setting_of, orientation_gizmo_of, up_axis_of,
    up_axis_setting_of, view_state_of,
};
use self::regions::RegionState;
use self::stacks::StackDisc;
use self::transform::TransformSession;
use crate::editing::EditHistory;
use crate::editing::delete::commands_to_delete;
use crate::input::keymap::Keymap;
use crate::input::shortcuts::InputAction;
use crate::project::session::ProjectSession;
use crate::project::{ExportPreview, OpenDictionary, check_reports, open_dictionary, short_path};
use crate::reports::ReportsPanel;
use crate::reports::notice::Notices;
use crate::selection::{ElementKind, MouseTool, Selection, SelectionFilter};
use crate::ui::file_dialog::FileDialog;
use crate::ui::menu::show_menu_bar;
use crate::ui::overlay::OverlayLayout;
use crate::ui::status_bar::{StatusLine, show_status_bar};
use crate::viewport::camera::{CameraState, Projection};
use crate::viewport::gizmos::OrientationGizmo;
use crate::viewport::panes::{PaneId, PaneLayout, ViewPanes};
use crate::viewport::scene::{DisplayMode, Highlight, Hovered, ModelScene, ViewOptions};
use text_src::{Message, StatusId, report, status};

/// Zoom factor of one `+` key press (`-` uses its inverse).
const KEY_ZOOM_FACTOR: f64 = 0.8;
/// Starting height of the reports panel, in points.
const REPORTS_PANEL_HEIGHT: f32 = 180.0;
/// Size the viewport is assumed to have before the first frame, in pixels.
const INITIAL_VIEWPORT_SIZE: DVec2 = DVec2::new(1280.0, 640.0);

/// Top-level application state.
pub struct ViewportApp {
    /// The viewport's panes with their cameras; the 3D pane's camera is the main one.
    panes: ViewPanes,
    /// Which keys trigger which actions.
    keymap: Keymap,
    document: Option<OpenDictionary>,
    scene: ModelScene,
    /// The surfaces of the open dictionary's geometry entries, as far as they are read.
    geometry: std::sync::Arc<crate::project::geometry::CaseGeometry>,
    /// The geometry being read on a worker thread.
    geometry_job: Option<geometry::GeometryJob>,
    /// Projections onto the geometry that were worked out already, kept between rebuilds of
    /// the scene.
    projection_cache: std::sync::Arc<crate::viewport::scene::ProjectionCache>,
    /// The surfaces as the viewport draws them, each switched on or off.
    geometry_layer: crate::viewport::geometry::GeometryLayer,
    /// True while the Geometry window is open.
    is_geometry_window_open: bool,
    reports: ReportList,
    reports_panel: ReportsPanel,
    notices: Notices,
    file_dialog: Option<FileDialog>,
    export_preview: Option<ExportPreview>,
    /// The export dialog's choice to keep loose edges and faces as comments; the next export
    /// starts with it.
    keeps_loose_geometry: bool,
    highlight: Highlight,
    hovered: Option<Hovered>,
    /// How the model is drawn.
    view_options: ViewOptions,
    /// Where the file dialog starts.
    browse_folder: PathBuf,
    /// Fit the camera at the next frames, until the viewport size settles (panels slide open
    /// over a few frames).
    is_fit_pending: bool,
    /// The viewport size of the last fit while one is pending.
    last_fit_size: Option<DVec2>,
    /// Update the window title at the next frame.
    is_title_stale: bool,
    /// Settings, recent projects and remembered views.
    session: ProjectSession,
    /// The dictionaries of a case folder, while the user picks one.
    case_choice: Option<CaseChoice>,
    /// When the next autosave of unexported work is due, in seconds of egui's clock;
    /// `None` while there is nothing to save.
    autosave_due_at: Option<f64>,
    /// Unexported work found for the dictionary just opened, while the user decides.
    recovery: Option<crate::project::session::Recovery>,
    /// While orbiting: the model point the orbit turns around, or `None` for the target in
    /// the middle of the view.
    orbit_pivot: Option<DVec3>,
    /// The pane the left button orbits in, while it does.
    orbiting_pane: Option<PaneId>,
    /// The pane under the cursor this frame, if any.
    hovered_pane: Option<PaneId>,
    /// The pane the cursor points into this frame and where, if nothing covers the pane
    /// there (a menu, the legend, a dialog): where create commands put new geometry.
    pointer_in_pane: Option<(PaneId, egui::Pos2)>,
    /// Where the viewport was drawn last.
    viewport_rect: egui::Rect,
    /// The selected points (lines, faces and blocks are selected through them).
    selection: Selection,
    /// Undo and redo of model edits and selection changes; new for each dictionary. Moved
    /// to the worker while a [`HistoryJob`] runs.
    history: EditHistory,
    /// The undo or redo running on a worker thread; no input is taken meanwhile.
    history_job: Option<HistoryJob>,
    /// The undo or redo key while it is held (a long press opens the History window).
    history_key_hold: Option<HistoryKeyHold>,
    /// True while the History window is shown.
    is_history_window_open: bool,
    /// The Help window.
    help_window: crate::ui::help::HelpWindow,
    /// The history position the History window last scrolled to; it scrolls to the current
    /// step only when that changes, so the user can scroll freely in between.
    history_scrolled_to: Option<usize>,
    /// The lock, pivot, drag and dialog of the transform tools.
    transform: TransformSession,
    /// The disc that fans out a stack of elements lying on top of each other.
    stack_disc: StackDisc,
    /// The patch tool's dialog, the patch editor and the face menu.
    patching: PatchState,
    /// The Assign region window and the block menu.
    region_state: RegionState,
    /// The Assign window that is open, if any.
    assign_window: Option<AssignKind>,
    /// The Edit block window, while it is open.
    block_window: Option<BlockWindow>,
    /// The Edit edge window, while open.
    edge_window: Option<EdgeWindow>,
    /// The Edit face window, while open.
    face_window: Option<FaceWindow>,
    /// The Replicate window, while open.
    replicate_window: Option<replicate_window::ReplicateWindow>,
    /// The Merge points window, while open.
    merge_window: Option<replicate_window::MergeWindow>,
    /// The region row of the legend the pointer rests on (`Some(None)`: the default
    /// region), set each frame while it does.
    legend_hover: Option<Option<String>>,
    /// The Split window, while open.
    split_window: Option<split_window::SplitWindow>,
    /// The Non-conformal couples window, while open.
    couples_window: Option<couples_window::CouplesWindow>,
    /// The edge tools' handles, menus and Project edges window.
    edge_tools: edge_tools::EdgeToolState,
    /// The right-click menu on blocks and faces, while it is open.
    element_menu: Option<block_menu::ElementMenuState>,
    /// The editing dialogs open last frame, to tell which one opened since (the side panel
    /// keeps the newest).
    open_dialogs: Vec<side_panel::DockedDialog>,
    /// The Element section's field being typed into, if any.
    element_edit: element_section::FieldEdit,
    /// True while the Element section lights up the element the pointer rests on.
    is_element_lit: bool,
    /// True once something in the Element section's editor changed and is not applied yet.
    is_editor_pending: bool,
    /// True for one frame after an Edit command: the Element section opens and scrolls into
    /// view.
    is_element_focused: bool,
    /// The picks right after an extrusion: while they stay, the Element section shows the
    /// first new block with its depth.
    extrusion_picks: Option<crate::selection::Selection>,
    /// True in the frame a dialog opens, so the side panel scrolls it into view.
    is_dialog_new: bool,
    /// True to show the edit of the Edit block or Edit face window in the view before
    /// Apply (their "Preview in the view" box).
    shows_grading_preview: bool,
    /// The edit the view shows as a preview now, if any: the scene is then built from the
    /// model with these commands applied.
    grading_preview: Option<Vec<mesh_model::ModelCommand>>,
    /// The relations' window, marks and conflict key.
    relations: relations::RelationState,
    /// The Templates window, while open.
    template_window: Option<template_window::TemplateWindow>,
    /// The Reorder vertices window, while open.
    reorder_window: Option<template_window::ReorderWindow>,
    /// The Subdivide tool's state.
    subdivide: subdivide_tool::SubdivideTool,
    /// Which kinds of element hovering and clicking find.
    selection_filter: SelectionFilter,
    /// The kind the selection works with in auto mode: the kind found last.
    active_kind: ElementKind,
    /// What the left mouse button does.
    mouse_tool: MouseTool,
    /// The selection box being dragged: its pane, start and current corner.
    box_drag: Option<(PaneId, egui::Pos2, egui::Pos2)>,
    /// True while orbiting is locked: the orbit gesture pans instead.
    is_rotation_locked: bool,
    /// The overlay layout of the viewport this frame, so elements drawn later (notices) stack
    /// below the ones drawn with the viewport.
    overlay: Option<OverlayLayout>,
    /// The open project's own settings, laid over the user's.
    project_overrides: ProjectOverrides,
    /// The preferences window, while it is open.
    preferences_window: Option<PreferencesWindow>,
    /// The theme set in egui last; the theme is set again when the preference changes.
    applied_theme: Option<ThemeSetting>,
    /// The interface scale last given to egui; `None` until the first frame.
    applied_interface_scale: Option<f32>,
}

impl Default for ViewportApp {
    fn default() -> Self {
        Self {
            panes: ViewPanes::new(CameraState::home(), INITIAL_VIEWPORT_SIZE),
            keymap: Keymap::default(),
            document: None,
            scene: ModelScene::default(),
            geometry: std::sync::Arc::default(),
            geometry_job: None,
            projection_cache: std::sync::Arc::default(),
            geometry_layer: crate::viewport::geometry::GeometryLayer::default(),
            is_geometry_window_open: false,
            reports: ReportList::new(),
            reports_panel: ReportsPanel::default(),
            notices: Notices::default(),
            file_dialog: None,
            export_preview: None,
            keeps_loose_geometry: true,
            highlight: Highlight::default(),
            hovered: None,
            view_options: ViewOptions::default(),
            browse_folder: std::env::current_dir().unwrap_or_else(|_| PathBuf::from(".")),
            is_fit_pending: false,
            last_fit_size: None,
            is_title_stale: true,
            session: ProjectSession::without_storage(),
            case_choice: None,
            autosave_due_at: None,
            recovery: None,
            orbit_pivot: None,
            orbiting_pane: None,
            hovered_pane: None,
            pointer_in_pane: None,
            viewport_rect: egui::Rect::NOTHING,
            selection: Selection::default(),
            history: EditHistory::default(),
            history_job: None,
            history_key_hold: None,
            is_history_window_open: false,
            help_window: crate::ui::help::HelpWindow::default(),
            history_scrolled_to: None,
            transform: TransformSession::default(),
            stack_disc: StackDisc::default(),
            patching: PatchState::default(),
            region_state: RegionState::default(),
            assign_window: None,
            block_window: None,
            edge_window: None,
            face_window: None,
            replicate_window: None,
            merge_window: None,
            legend_hover: None,
            subdivide: subdivide_tool::SubdivideTool::default(),
            split_window: None,
            couples_window: None,
            edge_tools: edge_tools::EdgeToolState::default(),
            element_menu: None,
            open_dialogs: Vec::new(),
            element_edit: None,
            is_element_lit: false,
            is_editor_pending: false,
            is_element_focused: false,
            extrusion_picks: None,
            is_dialog_new: false,
            shows_grading_preview: true,
            grading_preview: None,
            relations: relations::RelationState::default(),
            template_window: None,
            reorder_window: None,
            selection_filter: SelectionFilter::default(),
            active_kind: ElementKind::default(),
            mouse_tool: MouseTool::default(),
            box_drag: None,
            is_rotation_locked: false,
            overlay: None,
            project_overrides: ProjectOverrides::default(),
            preferences_window: None,
            applied_theme: None,
            applied_interface_scale: None,
        }
    }
}

/// A case folder with several blockMesh dictionaries, one of which the user picks.
#[derive(Clone, Debug, PartialEq)]
struct CaseChoice {
    /// The case folder.
    case_folder: PathBuf,
    /// Its dictionaries, as `find_block_mesh_dicts` lists them.
    dictionaries: Vec<PathBuf>,
}

/// The most serious severity that occurs.
fn worst_severity(counts: SeverityCounts) -> Severity {
    if counts.n_errors > 0 {
        Severity::Error
    } else if counts.n_warnings > 0 {
        Severity::Warning
    } else {
        Severity::Note
    }
}

impl ViewportApp {
    /// The app with what is remembered in `store_root` (settings, recent projects, views);
    /// `None` remembers nothing. Problems with the stored files are reported, never fatal.
    pub fn new(store_root: Option<StoreRoot>) -> Self {
        let mut app = Self::default();
        if let Some(root) = store_root {
            let (session, problems) = ProjectSession::load(root);
            app.session = session;
            text_src::set_language(preferences::language_of(&app.session.settings().language));
            let preferences = &app.session.settings().viewport;
            app.panes = ViewPanes::new(
                CameraState::home_for(
                    orbit_mode_of(preferences.orbit_mode),
                    up_axis_of(preferences.up_axis),
                ),
                INITIAL_VIEWPORT_SIZE,
            );
            let (keymap, keymap_problems) = Keymap::from_settings(&app.session.settings().keymap);
            app.keymap = keymap;
            let problems: Vec<Report> = problems.into_iter().chain(keymap_problems).collect();
            if let Some(first) = problems.first() {
                app.notices.post(Severity::Warning, first.message.clone());
            }
            app.reports.extend(problems);
        }
        app
    }

    /// Remembers the open dictionary's view, so it opens the same way next time.
    fn remember_view(&mut self) {
        let Some(document) = &self.document else {
            return;
        };
        if let Some(problem) = self.session.remember(
            &document.path,
            Some(document.fingerprint.clone()),
            view_state_of(&self.panes.camera_to_save(), &self.view_options),
        ) {
            self.reports.push(problem);
        }
    }

    /// Closes the open dictionary and shows the welcome screen again.
    fn close_document(&mut self) {
        self.keep_unexported_work();
        self.recovery = None;
        self.remember_view();
        self.document = None;
        self.scene = ModelScene::default();
        self.grading_preview = None;
        self.request_geometry();
        self.is_geometry_window_open = false;
        self.reports.clear();
        self.highlight = Highlight::default();
        self.selection.clear();
        self.history = EditHistory::default();
        self.is_history_window_open = false;
        self.transform.drag = None;
        self.transform.reset();
        self.close_stack_disc();
        self.patching = PatchState::default();
        self.region_state = RegionState::default();
        self.assign_window = None;
        self.close_element_editors();
        self.extrusion_picks = None;
        self.close_tool_windows();
        self.relations.window = None;
        self.project_overrides = ProjectOverrides::default();
        self.mouse_tool = MouseTool::Select;
        self.box_drag = None;
        self.hovered = None;
        self.reports_panel.clear_selection();
        self.reports_panel.is_open = false;
        self.notices.clear();
        self.is_title_stale = true;
    }

    /// Opens the blockMesh dictionary of the case at `folder`; if it has several (regions),
    /// asks which one.
    fn open_case(&mut self, folder: &Path) {
        let mut found = foam_io::find_block_mesh_dicts(folder);
        match found.len() {
            0 => {
                let message = Message::new(report::program::NO_DICTIONARY_IN_CASE)
                    .with("folder", folder.display());
                self.notices.post(Severity::Error, message.clone());
                self.reports
                    .push(Report::new(Severity::Error, ReportSource::Program, message));
                self.reports_panel.is_open = true;
            }
            1 => {
                let path = found.remove(0);
                self.open_path(&path);
            }
            _ => {
                self.case_choice = Some(CaseChoice {
                    case_folder: folder.to_path_buf(),
                    dictionaries: found,
                });
            }
        }
    }

    /// Opens the dictionary at `path`, replacing the open one. On failure the open
    /// dictionary stays and the problem is reported. Returns true if it opened.
    pub fn open_path(&mut self, path: &Path) -> bool {
        match open_dictionary(path) {
            Ok(opened) => {
                self.keep_unexported_work();
                self.remember_view();
                self.scene = self.scene_of(&opened.document.model);
                self.grading_preview = None;
                self.relations.window = None;
                self.reports.clear();
                self.reports.extend(opened.reports);
                if let Some(problem) = self.session.note_opened(path) {
                    self.reports.push(problem);
                }
                let restored = self.session.restore(path);
                self.project_overrides = self.session.overrides(path);
                self.reports.extend(restored.report);
                let main = self.panes.end_camera(PaneId::Main);
                match restored.view {
                    Some(view) => {
                        *self.panes.main_mut() = camera_of(&view, main.orbit_mode, main.up_axis);
                        self.view_options = options_of(&view, self.view_options);
                        self.is_fit_pending = false;
                    }
                    None => self.is_fit_pending = true,
                }
                self.panes.reset_sides();
                self.highlight = Highlight::default();
                self.selection.clear();
                self.history = EditHistory::new(&self.selection);
                self.history
                    .set_limit(self.session.settings().history_limit);
                self.is_history_window_open = false;
                self.transform.drag = None;
                self.transform.reset();
                self.close_stack_disc();
                self.patching.editor = None;
                self.close_tool_windows();
                self.box_drag = None;
                self.hovered = None;
                self.reports_panel.clear_selection();
                let counts = self.reports.counts();
                if counts.n_errors + counts.n_warnings > 0 {
                    self.reports_panel.is_open = true;
                }
                let (n_lines, n_points, _) = self.scene.counts();
                let n_blocks = opened.document.model.iter_blocks().count();
                self.notices.post(
                    worst_severity(counts),
                    Message::new(report::program::OPENED)
                        .with("path", short_path(path))
                        .with_text(
                            "blocks",
                            Message::new(report::count::BLOCKS).with("n", n_blocks),
                        )
                        .with_text(
                            "lines",
                            Message::new(report::count::LINES).with("n", n_lines),
                        )
                        .with_text(
                            "points",
                            Message::new(report::count::POINTS).with("n", n_points),
                        )
                        .with_text("reports", counts.summary_message()),
                );
                if let Some(folder) = path.parent() {
                    self.browse_folder = folder.to_path_buf();
                }
                self.document = Some(opened.document);
                self.request_geometry();
                self.refresh_relation_states();
                self.is_title_stale = true;
                self.look_for_recovery();
                true
            }
            Err(error) => {
                let report = error.to_report();
                self.notices.post(Severity::Error, report.message.clone());
                self.reports.push(report);
                self.reports_panel.is_open = true;
                false
            }
        }
    }

    /// Applies `commands` to the open model as one undoable step called `label` (the entry
    /// point of every editing tool), then redraws the model and checks it again. On the way
    /// the relations and locks have their say ([`crate::editing::relations::settle`]): the
    /// step also holds whatever keeps them, and an edit they do not allow is refused as the
    /// preference and the `Alt` key say. Returns false, with a notice, if there is no model,
    /// the relations refuse, or a command fails; nothing changes then.
    pub fn apply_edit(
        &mut self,
        label: Message<StatusId>,
        commands: Vec<mesh_model::ModelCommand>,
    ) -> bool {
        let policy = self.relation_policy();
        self.apply_edit_with_policy(label, commands, policy)
    }

    /// [`Self::apply_edit`] with relations that conflict treated by `policy` (a drag commits
    /// as its preview ran; adding a relation never breaks others).
    pub(super) fn apply_edit_with_policy(
        &mut self,
        label: Message<StatusId>,
        commands: Vec<mesh_model::ModelCommand>,
        policy: crate::editing::relations::ConflictPolicy,
    ) -> bool {
        if self.is_busy() {
            return false;
        }
        let Some(document) = &self.document else {
            return false;
        };
        let mut settled = match crate::editing::relations::settle(&document.model, commands, policy)
        {
            Ok(settled) => settled,
            Err(refusal) => {
                let message = self.refusal_text(&label, &refusal);
                self.notices.post(Severity::Warning, message.clone());
                self.reports.push(Report::new(
                    Severity::Warning,
                    ReportSource::Program,
                    message,
                ));
                return false;
            }
        };
        let Some(document) = &mut self.document else {
            return false;
        };
        match self.history.execute(
            &mut document.model,
            &mut self.selection,
            label.clone(),
            std::mem::take(&mut settled.commands),
        ) {
            Ok(()) => {
                self.refresh_after_model_change();
                self.post_relation_notes(&settled);
                true
            }
            Err(error) => {
                let message = Message::new(report::program::EDIT_FAILED)
                    .with_text("label", label)
                    .with_text("error", error.message());
                self.notices.post(Severity::Error, message.clone());
                self.reports
                    .push(Report::new(Severity::Error, ReportSource::Program, message));
                false
            }
        }
    }

    /// [`Self::apply_edit`] that also makes `selection_after` the selection, in the same
    /// undoable step: undoing the edit brings the selection from before it back. If the edit
    /// is not done, the selection stays as it was.
    pub(super) fn apply_edit_selecting(
        &mut self,
        label: Message<StatusId>,
        commands: Vec<mesh_model::ModelCommand>,
        selection_after: Selection,
    ) -> bool {
        let policy = self.relation_policy();
        self.apply_edit_selecting_with_policy(label, commands, selection_after, policy)
    }

    /// [`Self::apply_edit_selecting`] with relations that conflict treated by `policy`.
    pub(super) fn apply_edit_selecting_with_policy(
        &mut self,
        label: Message<StatusId>,
        commands: Vec<mesh_model::ModelCommand>,
        selection_after: Selection,
        policy: crate::editing::relations::ConflictPolicy,
    ) -> bool {
        let before = self.selection.clone();
        self.history.note_selection(&self.selection);
        self.selection = selection_after;
        self.history.hold_selection(&self.selection);
        if self.apply_edit_with_policy(label, commands, policy) {
            true
        } else {
            self.selection = before;
            self.history.cancel_held_selection();
            false
        }
    }

    /// Edit > Delete (`Delete`): removes the picked elements with what needs them (see
    /// [`commands_to_delete`]) as one undo step, which also takes back the selection, and
    /// says what went.
    fn delete_selection(&mut self) {
        if self.selection.points().is_empty() && !self.selection.control_points().is_empty() {
            self.delete_control_points();
            return;
        }
        let Some(document) = &self.document else {
            return;
        };
        let picked = |kind: ElementKind| -> Vec<Vec<mesh_model::VertexId>> {
            self.selection.explicit(kind).iter().cloned().collect()
        };
        let deletion = commands_to_delete(
            &document.model,
            &picked(ElementKind::Point),
            &picked(ElementKind::Line),
            &picked(ElementKind::Face),
            &picked(ElementKind::Block),
        );
        if deletion.is_empty() {
            self.notices.post(
                Severity::Note,
                Message::new(report::program::SELECT_TO_DELETE),
            );
            return;
        }
        let mut parts = Vec::new();
        for (n, count_id) in [
            (deletion.n_blocks, report::count::BLOCKS),
            (deletion.n_faces, report::count::FACES),
            (deletion.n_lines, report::count::EDGES),
            (deletion.n_points, report::count::POINTS),
        ] {
            if n > 0 {
                parts.push(Message::new(count_id).with("n", n));
            }
        }
        if self.apply_edit_selecting(
            Message::new(status::step::DELETE),
            deletion.commands,
            Selection::default(),
        ) {
            self.notices.post(
                Severity::Note,
                Message::new(report::program::DELETED).with_text(
                    "parts",
                    text_src::joined(parts, report::common::LIST_COMMA).expect("not empty"),
                ),
            );
        }
    }

    /// Rebuilds what is derived from the model after it changed: the scene, the check
    /// results (the import findings stay), and the window title's modified mark.
    fn refresh_after_model_change(&mut self) {
        self.refresh_scene_and_check();
        self.is_title_stale = true;
    }

    /// Rebuilds the scene and runs the check again (also while a drag shows its move).
    fn refresh_scene_and_check(&mut self) {
        let Some(document) = &self.document else {
            return;
        };
        self.reports
            .replace_source(ReportSource::Check, check_reports(&document.model));
        self.refresh_scene();
    }

    /// Rebuilds the scene alone: while a drag shows its move with the live check off.
    fn refresh_scene(&mut self) {
        let Some(document) = &self.document else {
            return;
        };
        self.scene = self.scene_of(&document.model);
        self.grading_preview = None;
        self.reports_panel.clear_selection();
        self.highlight = Highlight::default();
        self.hovered = None;
        self.request_geometry();
        self.refresh_relation_states();
    }

    /// The action a key press stands for: of the actions bound to its chord, one that acts
    /// inside the active tool family (the pivot inside the transform tools only while
    /// something is selected), else the one that acts everywhere. `None` if none applies.
    fn resolve_key_press(&self, candidates: &[InputAction]) -> Option<InputAction> {
        use crate::input::shortcuts::KeyScope;
        let applies = |action: InputAction| match action.key_scope() {
            KeyScope::Global => false,
            KeyScope::TransformTools => {
                self.is_transform_tool_active()
                    && (action != InputAction::TogglePivotEditing || !self.selection.is_empty())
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

    /// True if the open model has changes that are not written yet.
    pub fn is_modified(&self) -> bool {
        self.document.is_some() && self.history.is_modified()
    }

    /// The open dictionary, if any.
    pub fn document(&self) -> Option<&OpenDictionary> {
        self.document.as_ref()
    }

    /// Everything reported so far for the open dictionary.
    pub fn reports(&self) -> &ReportList {
        &self.reports
    }

    /// The notice shown now, if any.
    pub fn notice_text(&self) -> Option<String> {
        self.notices.current_text()
    }

    /// The active key bindings.
    pub fn keymap(&self) -> &Keymap {
        &self.keymap
    }

    /// Changes the key bindings (preset, custom keys) and saves them in the user settings.
    /// Keys the change binds twice are reported; of two actions on one key, the earlier in
    /// the menus wins. Used by the Keys tab of the Preferences window.
    pub fn change_keymap(&mut self, change: impl FnOnce(&mut Keymap)) {
        change(&mut self.keymap);
        let settings = self.keymap.to_settings();
        let problem = self
            .session
            .update_keymap_settings(|stored| *stored = settings);
        self.reports.extend(problem);
        for clash in self.keymap.clashes() {
            let names: Vec<&str> = clash.actions.iter().map(|a| a.menu_item()).collect();
            let message = Message::new(report::program::KEY_CLASH)
                .with("key", clash.chord.to_text())
                .with_text(
                    "actions",
                    text_src::joined_names(&names, report::common::LIST_AND).expect("not empty"),
                )
                .with("action", names[0]);
            self.notices.post(Severity::Warning, message.clone());
            self.reports.push(Report::new(
                Severity::Warning,
                ReportSource::Program,
                message,
            ));
        }
    }

    /// ` (key)` for a notice that names the key of `action`; empty without one.
    fn key_hint(&self, ctx: &egui::Context, action: InputAction) -> String {
        let key = self.keymap.key_text(ctx, action);
        if key.is_empty() {
            key
        } else {
            format!(" ({key})")
        }
    }

    /// Whether a menu item does something right now.
    fn is_action_enabled(&self, action: InputAction) -> bool {
        match action {
            InputAction::ExportDictionary
            | InputAction::SelectAll
            | InputAction::InvertSelection
            | InputAction::MakeImpliedExplicit
            | InputAction::FitView
            | InputAction::FitAll
            | InputAction::CloseDictionary => self.document.is_some(),
            InputAction::Undo => {
                self.document.is_some() && !self.is_busy() && self.history.can_undo(&self.selection)
            }
            InputAction::Redo => {
                self.document.is_some() && !self.is_busy() && self.history.can_redo(&self.selection)
            }
            InputAction::ShowHistory => self.document.is_some(),
            InputAction::ShowPreferences
            | InputAction::ShowHelp
            | InputAction::ShowHelpContents => true,
            InputAction::DeleteSelection => self.document.is_some() && !self.selection.is_empty(),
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
                self.is_transform_tool_active() && !self.selection.is_empty()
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

    /// Applies one [`InputAction`] to the application state.
    fn handle_action(&mut self, action: InputAction, ctx: &egui::Context) {
        if action == InputAction::LeaveTool && self.close_stack_disc() {
            return;
        }
        // Esc drops what is pending in the Element section's editor first.
        if action == InputAction::LeaveTool && self.is_editor_pending {
            self.close_element_editors();
            return;
        }
        if action == InputAction::LeaveTool && self.has_tool_window() {
            self.close_tool_windows();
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
            | InputAction::FocusToolDialog
            | InputAction::ToggleAssignPatch
            | InputAction::ToggleAssignRegion
            | InputAction::AssignToTarget
            | InputAction::UnassignSelection
            | InputAction::NewTarget => {}
            InputAction::NewDictionary => {
                self.file_dialog = Some(FileDialog::for_creating_empty(&self.browse_folder));
            }
            InputAction::OpenDictionary => {
                self.file_dialog = Some(FileDialog::for_opening(&self.browse_folder));
            }
            InputAction::OpenCase => {
                self.file_dialog = Some(FileDialog::for_opening_case(&self.browse_folder));
            }
            InputAction::CloseDictionary => self.close_document(),
            InputAction::CreateVertex => self.create_vertex(),
            InputAction::CreateEdge => self.create_edge(),
            InputAction::CreateFace => self.create_face(),
            InputAction::CreateBlock => self.create_block(),
            InputAction::ExtrudeFaces => self.extrude_faces(),
            InputAction::EditBlock => {
                self.open_block_window();
                self.focus_element_editor();
            }
            InputAction::EditEdge => {
                self.open_edge_window();
                self.focus_element_editor();
            }
            InputAction::EditFace => {
                self.open_face_window();
                self.focus_element_editor();
            }
            InputAction::EditElement => {
                self.edit_element();
                self.focus_element_editor();
            }
            InputAction::Replicate(kind) => {
                use crate::input::shortcuts::ReplicateKind;
                use replicate_window::ReplicateMode;
                self.open_replicate_window(match kind {
                    ReplicateKind::Mirror => ReplicateMode::Mirror,
                    ReplicateKind::Linear => ReplicateMode::Linear,
                    ReplicateKind::Polar => ReplicateMode::Polar,
                });
            }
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
                self.is_geometry_window_open = !self.is_geometry_window_open;
            }
            InputAction::ToggleAutoJoin => self.toggle_auto_join(),
            InputAction::ShowPreferences => self.toggle_preferences_window(),
            InputAction::ExportDictionary => self.begin_export(None),
            InputAction::Quit => {
                self.keep_unexported_work();
                self.remember_view();
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
            InputAction::Undo | InputAction::Redo => {
                let now = ctx.input(|i| i.time);
                self.request_history_steps(action == InputAction::Undo, 1, now);
            }
            InputAction::ShowHistory => self.is_history_window_open = true,
            InputAction::ShowHelp => self
                .help_window
                .open_on(crate::ui::help::under_pointer(ctx)),
            InputAction::ShowHelpContents => self.help_window.open_on(None),
            InputAction::DeleteSelection => self.delete_selection(),
            InputAction::FitView if !self.selection.is_empty() => {
                let (pane, mut to) = self.active_end_camera();
                self.scene
                    .focus_on_points(&mut to, self.selection.points(), self.panes.size(pane));
                self.move_camera(pane, to);
            }
            InputAction::FitView if !self.highlight.is_empty() => {
                let (pane, mut to) = self.active_end_camera();
                self.scene
                    .focus_camera(&mut to, &self.highlight, self.panes.size(pane));
                self.move_camera(pane, to);
            }
            InputAction::FitView | InputAction::FitAll => {
                let (pane, mut to) = self.active_end_camera();
                self.scene.fit_camera(&mut to, self.panes.size(pane));
                self.move_camera(pane, to);
            }
            InputAction::ResetView => {
                let (pane, current) = self.active_end_camera();
                let mut to = match pane.side_view() {
                    None => CameraState {
                        projection: current.projection,
                        ..CameraState::home_for(current.orbit_mode, current.up_axis)
                    },
                    Some(view) => {
                        let mut side = current;
                        side.projection = Projection::Orthographic;
                        side.set_standard_view(view);
                        side
                    }
                };
                self.scene.fit_camera(&mut to, self.panes.size(pane));
                self.move_camera(pane, to);
            }
            InputAction::SetStandardView(view) => {
                let (pane, mut to) = self.active_end_camera();
                to.set_standard_view(view);
                self.move_camera(pane, to);
            }
            InputAction::RollView(direction) => {
                let (pane, mut to) = self.active_end_camera();
                to.roll_quarter(direction);
                self.move_camera(pane, to);
            }
            InputAction::ZoomIn | InputAction::ZoomOut => {
                let factor = if action == InputAction::ZoomIn {
                    KEY_ZOOM_FACTOR
                } else {
                    1.0 / KEY_ZOOM_FACTOR
                };
                let (pane, mut to) = self.active_end_camera();
                to.zoom_about(to.world_target, factor);
                self.move_camera(pane, to);
            }
            InputAction::ToggleQuadView => {
                self.panes.toggle_quad(self.hovered_pane);
                self.orbiting_pane = None;
                self.orbit_pivot = None;
            }
            InputAction::ToggleProjection => {
                let camera = self.panes.camera_mut(self.panes.active());
                let (projection, message_id) = match camera.projection {
                    Projection::Perspective => {
                        (Projection::Orthographic, report::view::ORTHOGRAPHIC)
                    }
                    Projection::Orthographic => {
                        (Projection::Perspective, report::view::PERSPECTIVE)
                    }
                };
                camera.projection = projection;
                let hint = self.key_hint(ctx, InputAction::ToggleProjection);
                self.notices
                    .post(Severity::Note, Message::new(message_id).with("hint", hint));
            }
            InputAction::ToggleRotationLock => {
                self.is_rotation_locked = !self.is_rotation_locked;
                let hint = self.key_hint(ctx, InputAction::ToggleRotationLock);
                let message = Message::new(if self.is_rotation_locked {
                    report::view::ROTATION_LOCKED
                } else {
                    report::view::ROTATION_UNLOCKED
                });
                self.notices
                    .post(Severity::Note, message.with("hint", hint));
            }
            InputAction::CycleOrbitMode => {
                let orbit_mode = self.panes.main().orbit_mode.next();
                self.panes.set_orbit_mode(orbit_mode);
                let up_axis = self.panes.main().up_axis;
                let problem = self.session.update_viewport_preferences(|p| {
                    p.orbit_mode = orbit_setting_of(orbit_mode);
                    p.up_axis = up_axis_setting_of(up_axis);
                });
                self.reports.extend(problem);
                let hint = self.key_hint(ctx, InputAction::CycleOrbitMode);
                self.notices.post(
                    Severity::Note,
                    Message::new(report::view::ORBIT)
                        .with("mode", orbit_mode.label())
                        .with("hint", hint),
                );
            }
            InputAction::SwapOverlaySides => {
                let problem = self.session.update_viewport_preferences(|p| {
                    p.has_controls_on_right = !p.has_controls_on_right
                });
                self.reports.extend(problem);
            }
            InputAction::ToggleSidePanel => {
                let problem = self
                    .session
                    .update_viewport_preferences(|p| p.shows_side_panel = !p.shows_side_panel);
                self.reports.extend(problem);
            }
            InputAction::ToggleViewCube => {
                let problem = self
                    .session
                    .update_viewport_preferences(|p| p.shows_view_cube = !p.shows_view_cube);
                self.reports.extend(problem);
            }
            InputAction::SetOrientationGizmo(gizmo) => {
                let setting = match gizmo {
                    OrientationGizmo::Axes => OrientationGizmoSetting::Axes,
                    OrientationGizmo::ViewBall => OrientationGizmoSetting::ViewBall,
                };
                let problem = self
                    .session
                    .update_viewport_preferences(|p| p.orientation_gizmo = setting);
                self.reports.extend(problem);
            }
            InputAction::ToggleTransitions => {
                let problem = self
                    .session
                    .update_viewport_preferences(|p| p.has_transitions = !p.has_transitions);
                self.reports.extend(problem);
            }
            InputAction::ToggleSideViewsFixed => {
                let problem = self.session.update_viewport_preferences(|p| {
                    p.is_orthographic_orbit_locked = !p.is_orthographic_orbit_locked
                });
                self.reports.extend(problem);
            }
            InputAction::SetDisplayMode(mode) => self.view_options.mode = mode,
            InputAction::ToggleOrigin => {
                self.view_options.show_origin = !self.view_options.show_origin;
            }
            InputAction::ToggleWorldAxes => {
                self.view_options.show_world_axes = !self.view_options.show_world_axes;
            }
            InputAction::ToggleDivisions => {
                self.view_options.show_divisions = !self.view_options.show_divisions;
            }
            InputAction::ToggleRegionColours => {
                self.view_options.colours_by_region = !self.view_options.colours_by_region;
                let message = Message::new(if self.view_options.colours_by_region {
                    report::view::COLOURED_BY_REGION
                } else {
                    report::view::COLOURED_BY_PATCH
                });
                let hint = self.key_hint(ctx, InputAction::ToggleRegionColours);
                self.notices
                    .post(Severity::Note, message.with("hint", hint));
            }
            InputAction::ToggleInternalFaces => {
                self.view_options.show_internal_faces = !self.view_options.show_internal_faces;
                if self.view_options.mode != DisplayMode::XRay {
                    let message = Message::new(if self.view_options.show_internal_faces {
                        report::view::INTERNAL_FACES_SHOWN
                    } else {
                        report::view::INTERNAL_FACES_HIDDEN
                    });
                    let hint = self.key_hint(ctx, InputAction::SetDisplayMode(DisplayMode::XRay));
                    self.notices
                        .post(Severity::Note, message.with("hint", hint));
                }
            }
            InputAction::ToggleReportsPanel => {
                self.reports_panel.is_open = !self.reports_panel.is_open;
            }
            InputAction::ToggleFullscreen => {
                let is_fullscreen = ctx.input(|i| i.viewport().fullscreen.unwrap_or(false));
                ctx.send_viewport_cmd(egui::ViewportCommand::Fullscreen(!is_fullscreen));
            }
            InputAction::ToggleBoxTool(mode) => {
                if self.is_transform_tool_active() {
                    self.leave_transform_tools();
                }
                self.mouse_tool = if self.mouse_tool == MouseTool::Box(mode) {
                    MouseTool::Select
                } else {
                    MouseTool::Box(mode)
                };
                self.box_drag = None;
            }
            InputAction::LeaveTool => {
                self.mouse_tool = MouseTool::Select;
                self.box_drag = None;
                self.is_history_window_open = false;
            }
            InputAction::SelectAll => {
                let kind = self.selection_filter.kind(self.active_kind);
                self.selection
                    .select_all(kind, &self.scene.elements_of(kind));
            }
            InputAction::SelectNone => self.selection.clear(),
            InputAction::InvertSelection => {
                let kind = self.selection_filter.kind(self.active_kind);
                self.selection.invert(kind, &self.scene.elements_of(kind));
            }
            InputAction::MakeImpliedExplicit => {
                let kind = self.selection_filter.kind(self.active_kind);
                self.selection
                    .make_explicit(kind, &self.scene.elements_of(kind));
            }
            InputAction::SetSelectionFilter(filter) => {
                self.selection_filter = filter;
                if let SelectionFilter::Only(kind) = filter {
                    self.active_kind = kind;
                }
            }
        }
    }

    /// True for menu items that are switched on: the display mode, the toggles, the
    /// projection, the rotation lock and the swapped sides.
    fn is_action_selected(&self, action: InputAction) -> bool {
        match action {
            InputAction::ToggleBoxTool(mode) => self.mouse_tool == MouseTool::Box(mode),
            InputAction::LeaveTool => self.mouse_tool == MouseTool::Select,
            InputAction::ToggleMoveTool => self.mouse_tool == MouseTool::Move,
            InputAction::ToggleRotateTool => self.mouse_tool == MouseTool::Rotate,
            InputAction::ToggleScaleTool => self.mouse_tool == MouseTool::Scale,
            InputAction::ToggleSubdivideTool => self.mouse_tool == MouseTool::Subdivide,
            InputAction::ToggleAssignPatch => self.assign_window == Some(AssignKind::Patch),
            InputAction::ToggleAssignRegion => self.assign_window == Some(AssignKind::Region),
            InputAction::ToggleRegionColours => self.view_options.colours_by_region,
            InputAction::ToggleRelationMarks => self.relations.shows_marks,
            InputAction::ToggleGeometry => self.view_options.show_geometry,
            InputAction::ShowGeometry => self.is_geometry_window_open,
            InputAction::ShowRelations => self.relations.window.is_some(),
            InputAction::LockAxis(axis) => {
                self.effective_constraint() == crate::editing::TransformConstraint::Axis(axis)
            }
            InputAction::LockPlane(axis) => {
                self.effective_constraint() == crate::editing::TransformConstraint::Plane(axis)
            }
            InputAction::TogglePivotEditing => self.transform.is_pivot_editing,
            InputAction::SetSelectionFilter(filter) => self.selection_filter == filter,
            InputAction::SetDisplayMode(mode) => self.view_options.mode == mode,
            InputAction::ToggleInternalFaces => self.view_options.show_internal_faces,
            InputAction::ToggleDivisions => self.view_options.show_divisions,
            InputAction::ToggleOrigin => self.view_options.show_origin,
            InputAction::ToggleWorldAxes => self.view_options.show_world_axes,
            InputAction::ToggleProjection => {
                self.panes.camera(self.panes.active()).projection == Projection::Orthographic
            }
            InputAction::ToggleRotationLock => self.is_rotation_locked,
            InputAction::ToggleAutoJoin => self.closes_automatically(),
            InputAction::ToggleQuadView => self.panes.is_quad(),
            InputAction::SwapOverlaySides => self.session.settings().viewport.has_controls_on_right,
            InputAction::ToggleViewCube => self.session.settings().viewport.shows_view_cube,
            InputAction::ToggleSidePanel => self.session.settings().viewport.shows_side_panel,
            InputAction::SetOrientationGizmo(gizmo) => {
                orientation_gizmo_of(self.session.settings().viewport.orientation_gizmo) == gizmo
            }
            InputAction::ToggleTransitions => self.session.settings().viewport.has_transitions,
            InputAction::ToggleSideViewsFixed => {
                self.session
                    .settings()
                    .viewport
                    .is_orthographic_orbit_locked
            }
            _ => false,
        }
    }

    /// Highlights the element a report is about, selects it and moves the camera onto it;
    /// with `is_shift_held` it is added to the selection, or taken out if all of it was
    /// selected.
    fn focus_report(&mut self, index: usize, is_shift_held: bool) {
        let (Some(document), Some(report)) = (&self.document, self.reports.get(index)) else {
            return;
        };
        let Some(subject) = &report.subject else {
            self.highlight = Highlight::default();
            return;
        };
        self.highlight = self.scene.highlight_of(&document.model, subject);
        if let Some((kind, elements)) = self.scene.selection_of(subject) {
            if is_shift_held {
                self.selection.toggle_all(kind, &elements);
            } else {
                self.select_explicitly(kind, &elements);
            }
        }
        if self.highlight.is_empty() {
            return;
        }
        let shown: Vec<PaneId> = match self.panes.layout() {
            PaneLayout::Single(pane) => vec![pane],
            PaneLayout::Quad => PaneId::ALL.to_vec(),
        };
        for pane in shown {
            let mut to = self.panes.end_camera(pane);
            self.scene
                .focus_camera(&mut to, &self.highlight, self.panes.size(pane));
            self.move_camera(pane, to);
        }
    }

    /// Draws one frame into the root `ui`.
    pub fn show(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        self.apply_theme(&ctx);
        self.apply_interface_scale(&ctx);
        let is_modal_open = self.file_dialog.is_some()
            || self.export_preview.is_some()
            || self.case_choice.is_some()
            || self.is_recovery_open();
        if ctx.input(|i| i.viewport().close_requested()) {
            self.keep_unexported_work();
            self.remember_view();
        }
        self.poll_history_job(&ctx);
        self.autosave_if_due(&ctx);
        self.poll_geometry_job(&ctx);
        self.maintain_pivot();
        self.relations.is_alt_held = ctx.input(|i| i.modifiers.alt);
        crate::ui::help::begin_frame(&ctx, &self.keymap);
        let is_capturing_key = self.capture_key_for_binding(&ctx);
        let presses = if is_modal_open || is_capturing_key {
            Vec::new()
        } else {
            self.keymap.take_pressed_keys(&ctx)
        };
        let mut actions: Vec<InputAction> = presses
            .iter()
            .filter_map(|candidates| self.resolve_key_press(candidates))
            .collect();
        self.handle_history_keys(&mut actions, &ctx);
        if self.is_title_stale {
            let title = match &self.document {
                Some(document) => format!(
                    "{}{} — {APP_TITLE}",
                    if self.history.is_modified() { "*" } else { "" },
                    short_path(&document.path)
                ),
                None => APP_TITLE.to_string(),
            };
            ctx.send_viewport_cmd(egui::ViewportCommand::Title(title));
            self.is_title_stale = false;
        }

        egui::Panel::top("menu_bar").show(ui, |ui| {
            if let Some(action) = show_menu_bar(
                ui,
                &self.keymap,
                |a| self.is_action_enabled(a),
                |a| self.is_action_selected(a),
            ) {
                actions.push(action);
            }
            if self.is_busy() {
                actions.clear();
            }
            if self.transform.drag.is_some() {
                actions.retain(|a| {
                    matches!(
                        a,
                        InputAction::LockAxis(_)
                            | InputAction::LockPlane(_)
                            | InputAction::LeaveTool
                    )
                });
            }
        });
        let mut is_counts_clicked = false;
        egui::Panel::bottom("status_bar").show(ui, |ui| {
            let mut view_text = self.document.as_ref().and_then(|_| self.view_status_text());
            if self.is_reading_geometry() {
                let reading = "reading the geometry…";
                view_text = Some(match view_text {
                    Some(text) => format!("{text}; {reading}"),
                    None => reading.to_string(),
                });
            }
            let is_shift_held = ui.input(|i| i.modifiers.shift);
            let selection_text = self
                .document
                .as_ref()
                .map(|_| self.selection_status_text(is_shift_held));
            let display_unit = self.display_unit();
            let shown_in = self.shown_unit();
            let status = StatusLine {
                file: self.document.as_ref().map(|d| d.path.as_path()),
                scaling: self.document.as_ref().map(|d| &d.model.settings().scaling),
                shown_in: &shown_in,
                counts: self.reports.counts(),
                hovered: self.hovered.as_ref(),
                view: view_text.as_deref(),
                selection: selection_text.as_deref(),
                up_axis: self.panes.main().up_axis,
                display_unit: &display_unit,
            };
            let choice = show_status_bar(ui, &status);
            is_counts_clicked = choice.opens_reports;
            if let Some(axis) = choice.up_axis {
                self.set_up_axis(axis);
            }
            if let Some(unit) = choice.display_unit {
                self.set_display_unit(unit);
            }
        });
        let mut clicked_report = None;
        let mut is_reports_open = self.reports_panel.is_open;
        egui::Panel::bottom("reports_panel")
            .resizable(true)
            .default_size(REPORTS_PANEL_HEIGHT)
            .show_collapsible(ui, &mut is_reports_open, |ui| {
                crate::ui::help::panel_area(ui, text_src::help::reports::WINDOW);
                clicked_report = self.reports_panel.show(ui, &self.reports);
            });
        self.reports_panel.is_open = is_reports_open || is_counts_clicked;
        let is_panel_shown = self.show_side_panel(ui);
        let viewport_rect = egui::CentralPanel::default()
            .show(ui, |ui| {
                crate::ui::help::panel_area(
                    ui,
                    if self.document.is_some() {
                        text_src::help::viewport::WINDOW
                    } else {
                        text_src::help::welcome::WINDOW
                    },
                );
                if self.document.is_some() {
                    self.show_viewport(ui)
                } else {
                    self.show_welcome_screen(ui)
                }
            })
            .inner;
        let has_controls_on_right = self.session.settings().viewport.has_controls_on_right;
        let mut overlay = self
            .overlay
            .take()
            .unwrap_or_else(|| OverlayLayout::new(viewport_rect, has_controls_on_right));
        self.notices.show(&ctx, &mut overlay);
        self.show_file_dialog(&ctx);
        self.show_export_dialog(&ctx);
        self.show_case_choice(&ctx);
        self.show_recovery_dialog(&ctx);
        if !is_panel_shown {
            self.show_dialogs(&ctx, None);
        }
        if !is_panel_shown {
            self.show_subdivide_window(&ctx, None);
        }
        self.show_geometry_window(&ctx);
        self.show_template_window(&ctx);
        self.show_reorder_window(&ctx);
        self.show_preferences_window(&ctx);
        self.show_new_group_window(&ctx);
        self.show_history_window(&ctx);
        self.help_window.show(&ctx, &self.keymap);
        self.show_busy_banner(&ctx);

        if self.is_busy() {
            return;
        }
        if let Some(index) = clicked_report {
            let is_shift_held = ctx.input(|i| i.modifiers.shift);
            self.focus_report(index, is_shift_held);
        }
        for action in actions {
            self.handle_action(action, &ctx);
        }
        if !self.is_busy() {
            self.history.note_selection(&self.selection);
        }
    }
}

impl eframe::App for ViewportApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        self.show(ui);
    }
}
