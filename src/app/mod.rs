//! Top-level application: wires the menu, input, camera, viewport, reports and the open
//! dictionary together.
//!
//! This file holds the app and opening and closing dictionaries; `state.rs` its state by area;
//! `frame.rs` one frame of the window; `actions.rs` what each command does; `edits.rs` how an
//! edit reaches the model; `viewport.rs` the panes with navigation, selection and the gizmos'
//! events; `dialogs.rs` the welcome screen and the file, export and case dialogs; `records.rs`
//! the conversions between what is saved and the live state; `history.rs` undo and redo;
//! `geometry.rs` reading the surfaces of the dictionary's geometry from the case;
//! `cell_quality.rs` working out the quality of the cells;
//! `transform.rs` the move tool; `patches.rs` the face tools; `stacks.rs` the stack disc;
//! `create.rs` the Create menu; `blocks.rs` creating blocks, the block editor and joining
//! automatically; `relations.rs` the relations and locks between edges and points, which every
//! edit passes in `ViewportApp::apply_steps`.

mod actions;
mod autosave;
mod block_menu;
mod block_window;
mod blocks;
mod cell_quality;
mod couples_window;
mod create;
mod dialogs;
mod dimension_view;
mod edge_shape_fields;
mod edge_tools;
mod edge_window;
mod edits;
mod element_section;
mod export;
mod face_window;
mod frame;
mod geometry;
mod geometry_import;
mod grading_preview;
mod history;
mod inventory_section;
mod key_bindings;
mod live_preview;
mod local_frame;
mod patch_types;
mod patches;
mod preferences;
mod quality_window;
mod records;
mod reference_view;
mod reference_window;
mod regions;
mod relations;
mod replicate_window;
mod report_upkeep;
mod revolve_window;
#[cfg(any(test, feature = "screenshots"))]
pub mod screenshots;
#[cfg(any(test, feature = "screenshots"))]
mod scripted;
mod side_panel;
mod split_window;
mod stacks;
mod state;
mod step_adjustments;
mod step_builds;
mod step_marks;
mod step_moves;
mod step_relations;
mod step_rows;
mod step_tool;
mod step_tree;
mod subdivide_tool;
mod template_preview;
mod template_window;
mod tool_dialog;
mod transform;
mod variables_window;
mod view_actions;
mod viewport;
mod work_plane;

#[cfg(test)]
mod tests;

/// The program's name and version, as the window title shows them.
pub const APP_TITLE: &str = concat!("gui4blockMesh ", env!("CARGO_PKG_VERSION"));
use std::path::{Path, PathBuf};

use diagnostics::{Report, ReportList, ReportSource, Severity, SeverityCounts};
use glam::DVec2;
use project_storage::{ProjectOverrides, StoreRoot};

use self::patches::PatchState;
use self::records::{camera_of, options_of, orbit_mode_of, up_axis_of, view_state_of};
use self::regions::RegionState;
use self::state::{
    DimensionState, ElementSectionState, ExportState, FileState, GeometryState, HistoryState,
    InventoryState, MessageState, PickState, PreviewState, SettingsState, SidePanelState,
    ToolWindows, VariableState, ViewState,
};
use self::transform::TransformSession;
use crate::editing::EditHistory;
use crate::input::keymap::Keymap;
use crate::project::session::ProjectSession;
use crate::project::{OpenDictionary, open_dictionary, short_path};
use crate::selection::MouseTool;
use crate::viewport::camera::CameraState;
use crate::viewport::panes::{PaneId, ViewPanes};
use crate::viewport::scene::{Highlight, ModelScene};
use text_src::{Message, report};

/// Size the viewport is assumed to have before the first frame, in pixels.
const INITIAL_VIEWPORT_SIZE: DVec2 = DVec2::new(1280.0, 640.0);

/// Top-level application state. The state of each area is grouped in `state.rs`, or lives with
/// its tool.
#[derive(Default)]
pub struct ViewportApp {
    /// The panes with their cameras, and where the pointer is in them.
    view: ViewState,
    /// The settings in force, and the preferences window.
    settings: SettingsState,
    /// The open dictionary, if any.
    document: Option<OpenDictionary>,
    /// The model as the view draws it.
    scene: ModelScene,
    /// The surfaces of the case, and the Geometry window.
    geometry: GeometryState,
    /// What the user is told: reports and notices.
    messages: MessageState,
    /// Choosing, opening and saving files.
    files: FileState,
    /// The export dialog and its choices.
    export: ExportState,
    /// What is selected and what the pointer rests on.
    pick: PickState,
    /// Undo and redo, and the History window.
    history: HistoryState,
    /// The Help window.
    help_window: crate::ui::help::HelpWindow,
    /// The lock, pivot, drag and dialog of the transform tools.
    transform: TransformSession,
    /// The patch tool's dialog, the patch editor and the face menu.
    patching: PatchState,
    /// The Assign region window and the block menu.
    region_state: RegionState,
    /// The windows of the tools; each is open while there is one.
    windows: ToolWindows,
    /// The edge tools' handles, menus and Project edges window.
    edge_tools: edge_tools::EdgeToolState,
    /// The side panel itself.
    side_panel: SidePanelState,
    /// The Element section of the side panel.
    section: ElementSectionState,
    /// The variables of the dictionary, and their dialog.
    variables: VariableState,
    /// The quality of the cells blockMesh would make, and its dialog.
    quality: cell_quality::QualityState,
    /// The work plane new geometry goes on, if one is set.
    work_plane: Option<work_plane::WorkPlane>,
    /// Typing the value of a dimension in the view.
    dimension: DimensionState,
    /// Selects a text field's text when Tab brings the focus to it.
    tab_select: crate::ui::tab_select::TabSelect,
    /// The Inventory section of the side panel.
    inventory: InventoryState,
    /// The preview of an edit in the view, before it is applied.
    preview: PreviewState,
    /// What the step tree shows: the open step and the hidden ones.
    step_tree: step_tree::StepTreeState,
    /// The relations' window, marks and conflict key.
    relations: relations::RelationState,
    /// The Subdivide tool's state.
    subdivide: subdivide_tool::SubdivideTool,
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
            app.settings.session = session;
            text_src::set_language(preferences::language_of(
                &app.settings.session.settings().language,
            ));
            let preferences = &app.settings.session.settings().viewport;
            app.view.panes = ViewPanes::new(
                CameraState::home_for(
                    orbit_mode_of(preferences.orbit_mode),
                    up_axis_of(preferences.up_axis),
                ),
                INITIAL_VIEWPORT_SIZE,
            );
            let (keymap, keymap_problems) =
                Keymap::from_settings(&app.settings.session.settings().keymap);
            app.settings.keymap = keymap;
            let problems: Vec<Report> = problems.into_iter().chain(keymap_problems).collect();
            if let Some(first) = problems.first() {
                app.messages
                    .notices
                    .post(Severity::Warning, first.message.clone());
            }
            app.messages.reports.extend(problems);
        }
        app
    }

    /// Remembers the open dictionary's view, so it opens the same way next time.
    fn remember_view(&mut self) {
        let Some(document) = &self.document else {
            return;
        };
        if let Some(problem) = self.settings.session.remember(
            &document.path,
            Some(document.fingerprint.clone()),
            view_state_of(&self.view.panes.camera_to_save(), &self.view.options),
        ) {
            self.messages.reports.push(problem);
        }
    }

    /// Closes the open dictionary and shows the welcome screen again.
    fn close_document(&mut self) {
        self.keep_unexported_work();
        self.files.recovery = None;
        self.remember_view();
        self.document = None;
        self.quality.forget();
        self.scene = ModelScene::default();
        self.preview.commands = None;
        self.request_geometry();
        self.geometry.is_window_open = false;
        self.messages.reports.clear();
        self.pick.highlight = Highlight::default();
        self.pick.selection.clear();
        self.history.edits = EditHistory::default();
        self.step_tree = Default::default();
        self.history.is_window_open = false;
        self.transform.drag = None;
        self.transform.reset();
        self.close_stack_disc();
        self.patching = PatchState::default();
        self.region_state = RegionState::default();
        self.windows.assign = None;
        self.close_element_editors();
        self.close_tool_windows();
        self.relations.window = None;
        self.settings.overrides = ProjectOverrides::default();
        self.export.evaluates_expressions = None;
        self.export.leaves_out_comments = None;
        self.pick.mouse_tool = MouseTool::Select;
        self.pick.box_drag = None;
        self.pick.hovered = None;
        self.messages.panel.clear_selection();
        self.messages.panel.is_open = false;
        self.messages.notices.clear();
        self.files.is_title_stale = true;
    }

    /// Opens the blockMesh dictionary of the case at `folder`; if it has several (regions),
    /// asks which one.
    fn open_case(&mut self, folder: &Path) {
        let mut found = foam_io::find_block_mesh_dicts(folder);
        match found.len() {
            0 => {
                let message = Message::new(report::program::NO_DICTIONARY_IN_CASE)
                    .with("folder", folder.display());
                self.messages.notices.post(Severity::Error, message.clone());
                self.messages.reports.push(Report::new(
                    Severity::Error,
                    ReportSource::Program,
                    message,
                ));
                self.messages.panel.is_open = true;
            }
            1 => {
                let path = found.remove(0);
                self.open_path(&path);
            }
            _ => {
                self.files.case_choice = Some(CaseChoice {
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
                self.step_tree = Default::default();
                self.quality.forget();
                self.scene = self.scene_of(&opened.document.model);
                self.preview.commands = None;
                self.relations.window = None;
                self.messages.reports.clear();
                self.messages
                    .reports
                    .set_dismissed_keys(self.settings.session.dismissed_reports(path));
                self.messages.reports.extend(opened.reports);
                // Import reports dismissed before that the file no longer makes are solved.
                self.messages.reports.forget_solved(ReportSource::Import);
                self.messages.saved_dismissals = self.messages.reports.dismissed_keys();
                if let Some(problem) = self.settings.session.note_opened(path) {
                    self.messages.reports.push(problem);
                }
                let restored = self.settings.session.restore(path);
                self.settings.overrides = self.settings.session.overrides(path);
                self.messages.reports.extend(restored.report);
                let main = self.view.panes.end_camera(PaneId::Main);
                match restored.view {
                    Some(view) => {
                        *self.view.panes.main_mut() =
                            camera_of(&view, main.orbit_mode, main.up_axis);
                        self.view.options = options_of(&view, self.view.options);
                        self.view.is_fit_pending = false;
                    }
                    None => self.view.is_fit_pending = true,
                }
                self.view.panes.reset_sides();
                self.pick.highlight = Highlight::default();
                self.pick.selection.clear();
                self.history.edits = EditHistory::new(&self.pick.selection);
                self.history
                    .edits
                    .set_limit(self.settings.session.settings().history_limit);
                self.history.is_window_open = false;
                self.transform.drag = None;
                self.transform.reset();
                self.close_stack_disc();
                self.patching.editor = None;
                self.close_tool_windows();
                self.pick.box_drag = None;
                self.pick.hovered = None;
                self.messages.panel.clear_selection();
                let counts = self.messages.reports.counts();
                if counts.n_errors + counts.n_warnings > 0 {
                    self.messages.panel.is_open = true;
                }
                let (n_lines, n_points, _) = self.scene.counts();
                let n_blocks = opened.document.model.iter_blocks().count();
                self.messages.notices.post(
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
                    self.files.browse_folder = folder.to_path_buf();
                }
                self.start_with_steps(opened.steps, &opened.document.model);
                self.document = Some(opened.document);
                self.request_geometry();
                self.refresh_relation_states();
                self.files.is_title_stale = true;
                self.look_for_recovery();
                true
            }
            Err(error) => {
                let report = error.to_report();
                self.messages
                    .notices
                    .post(Severity::Error, report.message.clone());
                self.messages.reports.push(report);
                self.messages.panel.is_open = true;
                false
            }
        }
    }

    /// True if the open model has changes that are not written yet.
    pub fn is_modified(&self) -> bool {
        self.document.is_some() && self.history.edits.is_modified()
    }

    /// The open dictionary, if any.
    pub fn document(&self) -> Option<&OpenDictionary> {
        self.document.as_ref()
    }

    /// Everything reported so far for the open dictionary.
    pub fn reports(&self) -> &ReportList {
        &self.messages.reports
    }

    /// The notice shown now, if any.
    pub fn notice_text(&self) -> Option<String> {
        self.messages.notices.current_text()
    }

    /// The active key bindings.
    pub fn keymap(&self) -> &Keymap {
        &self.settings.keymap
    }
}

impl eframe::App for ViewportApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        self.show(ui);
    }
}
