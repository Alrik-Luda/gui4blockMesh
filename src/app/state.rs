//! The app's state, grouped by what it belongs to. The state of a larger tool lives with the tool.

use std::path::PathBuf;

use diagnostics::ReportList;
use glam::{DVec2, DVec3};
use project_storage::{ProjectOverrides, ThemeSetting};

use super::block_window::BlockWindow;
use super::edge_window::EdgeWindow;
use super::face_window::FaceWindow;
use super::history::{HistoryJob, HistoryKeyHold};
use super::patches::AssignKind;
use super::preferences::PreferencesWindow;
use super::stacks::StackDisc;
use super::{
    CaseChoice, INITIAL_VIEWPORT_SIZE, block_menu, couples_window, dimension_view, element_section,
    geometry, geometry_import, reference_window, replicate_window, revolve_window, side_panel,
    split_window, template_window,
};
use crate::editing::EditHistory;
use crate::input::keymap::Keymap;
use crate::project::ExportPreview;
use crate::project::session::ProjectSession;
use crate::reports::ReportsPanel;
use crate::reports::notice::Notices;
use crate::selection::{ElementKind, MouseTool, Selection, SelectionFilter};
use crate::ui::file_dialog::FileDialog;
use crate::ui::overlay::OverlayLayout;
use crate::viewport::camera::CameraState;
use crate::viewport::panes::{PaneId, ViewPanes};
use crate::viewport::scene::{Highlight, Hovered, ViewOptions};

/// The panes with their cameras, and where the pointer is in them.
pub(super) struct ViewState {
    /// The viewport's panes with their cameras; the 3D pane's camera is the main one.
    pub(super) panes: ViewPanes,
    /// How the model is drawn.
    pub(super) options: ViewOptions,
    /// Fit the camera at the next frames, until the viewport size settles (panels slide open
    /// over a few frames).
    pub(super) is_fit_pending: bool,
    /// The viewport size of the last fit while one is pending.
    pub(super) last_fit_size: Option<DVec2>,
    /// While orbiting: the model point the orbit turns around, or `None` for the target in
    /// the middle of the view.
    pub(super) orbit_pivot: Option<DVec3>,
    /// The pane the left button orbits in, while it does.
    pub(super) orbiting_pane: Option<PaneId>,
    /// The pane under the cursor this frame, if any.
    pub(super) hovered_pane: Option<PaneId>,
    /// The pane the cursor points into this frame and where, if nothing covers the pane
    /// there (a menu, the legend, a dialog): where create commands put new geometry.
    pub(super) pointer: Option<(PaneId, egui::Pos2)>,
    /// The last pointer position over a pane, kept while egui loses track of the pointer
    /// (it reports no position, or the pane stops counting as hovered with the pointer still
    /// inside it), so a create command from the keyboard still places at the cursor; cleared
    /// once the pointer is known to be elsewhere (over a menu or panel).
    pub(super) remembered_pointer: Option<(PaneId, egui::Pos2)>,
    /// Where the viewport was drawn last.
    pub(super) rect: egui::Rect,
    /// True while orbiting is locked: the orbit gesture pans instead.
    pub(super) is_rotation_locked: bool,
    /// The overlay layout of the viewport this frame, so elements drawn later (notices) stack
    /// below the ones drawn with the viewport.
    pub(super) overlay: Option<OverlayLayout>,
}

impl Default for ViewState {
    fn default() -> Self {
        Self {
            panes: ViewPanes::new(CameraState::home(), INITIAL_VIEWPORT_SIZE),
            options: ViewOptions::default(),
            is_fit_pending: false,
            last_fit_size: None,
            orbit_pivot: None,
            orbiting_pane: None,
            hovered_pane: None,
            pointer: None,
            remembered_pointer: None,
            rect: egui::Rect::NOTHING,
            is_rotation_locked: false,
            overlay: None,
        }
    }
}

/// What is selected and what the pointer rests on.
#[derive(Default)]
pub(super) struct PickState {
    /// The selected points (lines, faces and blocks are selected through them).
    pub(super) selection: Selection,
    /// Which kinds of element hovering and clicking find.
    pub(super) filter: SelectionFilter,
    /// The kind the selection works with in auto mode: the kind found last.
    pub(super) active_kind: ElementKind,
    /// What the left mouse button does.
    pub(super) mouse_tool: MouseTool,
    /// The selection box being dragged: its pane, start and current corner.
    pub(super) box_drag: Option<(PaneId, egui::Pos2, egui::Pos2)>,
    /// What the view lights up this frame.
    pub(super) highlight: Highlight,
    /// The element under the pointer.
    pub(super) hovered: Option<Hovered>,
    /// The reference plane or axis under the pointer (where no mesh element is).
    pub(super) hovered_reference: Option<String>,
    /// The reference lit up from a list (the Inventory), drawn as if hovered.
    pub(super) lit_reference: Option<String>,
    /// The region row of the legend the pointer rests on (`Some(None)`: the default
    /// region), set each frame while it does.
    pub(super) legend_region: Option<Option<String>>,
    /// The disc that fans out a stack of elements lying on top of each other.
    pub(super) stack_disc: StackDisc,
}

/// The surfaces of the case, and the Geometry window.
#[derive(Default)]
pub(super) struct GeometryState {
    /// The surfaces of the open dictionary's geometry entries, as far as they are read.
    pub(super) case: std::sync::Arc<crate::project::geometry::CaseGeometry>,
    /// The geometry being read on a worker thread.
    pub(super) job: Option<geometry::GeometryJob>,
    /// Projections onto the geometry that were worked out already, kept between rebuilds of
    /// the scene.
    pub(super) projections: std::sync::Arc<crate::viewport::scene::ProjectionCache>,
    /// The surfaces as the viewport draws them, each switched on or off.
    pub(super) layer: crate::viewport::geometry::GeometryLayer,
    /// True while the Geometry window is open.
    pub(super) is_window_open: bool,
    /// The file being imported as geometry, if any; the Geometry window shows it.
    pub(super) import: Option<geometry_import::GeometryImport>,
}

/// What the user is told: reports and notices.
pub(super) struct MessageState {
    /// What the checks, the reader and the tools reported.
    pub(super) reports: ReportList,
    /// The Reports panel.
    pub(super) panel: ReportsPanel,
    /// The short notices over the view.
    pub(super) notices: Notices,
    /// The dismissed reports as last saved with the project, so changes are saved once.
    pub(super) saved_dismissals: Vec<String>,
}

impl Default for MessageState {
    fn default() -> Self {
        Self {
            reports: ReportList::new(),
            panel: ReportsPanel::default(),
            notices: Notices::default(),
            saved_dismissals: Vec::new(),
        }
    }
}

/// Choosing, opening and saving files.
pub(super) struct FileState {
    /// The file dialog, while it is open.
    pub(super) dialog: Option<FileDialog>,
    /// Where the file dialog starts.
    pub(super) browse_folder: PathBuf,
    /// The dictionaries of a case folder, while the user picks one.
    pub(super) case_choice: Option<CaseChoice>,
    /// Update the window title at the next frame.
    pub(super) is_title_stale: bool,
    /// When the next autosave of unexported work is due, in seconds of egui's clock;
    /// `None` while there is nothing to save.
    pub(super) autosave_due_at: Option<f64>,
    /// Unexported work found for the dictionary just opened, while the user decides.
    pub(super) recovery: Option<crate::project::session::Recovery>,
}

impl Default for FileState {
    fn default() -> Self {
        Self {
            dialog: None,
            browse_folder: std::env::current_dir().unwrap_or_else(|_| PathBuf::from(".")),
            case_choice: None,
            is_title_stale: true,
            autosave_due_at: None,
            recovery: None,
        }
    }
}

/// The export dialog and its choices.
pub(super) struct ExportState {
    /// The export dialog, while it is open.
    pub(super) preview: Option<ExportPreview>,
    /// The export dialog's choice to keep loose edges and faces as comments; the next export
    /// starts with it.
    pub(super) keeps_loose_geometry: bool,
    /// The open export dialog's choice to write numbers only, no variables (or with them);
    /// `None` follows the preference.
    pub(super) evaluates_expressions: Option<bool>,
    /// Whether the export being prepared leaves the program's own comments out; `None`: as
    /// the preference says.
    pub(super) leaves_out_comments: Option<bool>,
}

impl Default for ExportState {
    fn default() -> Self {
        Self {
            preview: None,
            keeps_loose_geometry: true,
            evaluates_expressions: None,
            leaves_out_comments: None,
        }
    }
}

/// The settings in force, and the preferences window.
pub(super) struct SettingsState {
    /// Settings, recent projects and remembered views.
    pub(super) session: ProjectSession,
    /// Which keys trigger which actions.
    pub(super) keymap: Keymap,
    /// The open project's own settings, laid over the user's.
    pub(super) overrides: ProjectOverrides,
    /// The preferences window, while it is open.
    pub(super) window: Option<PreferencesWindow>,
    /// The theme set in egui last; the theme is set again when the preference changes.
    pub(super) applied_theme: Option<ThemeSetting>,
    /// The interface scale last given to egui; `None` until the first frame.
    pub(super) applied_interface_scale: Option<f32>,
}

impl Default for SettingsState {
    fn default() -> Self {
        Self {
            session: ProjectSession::without_storage(),
            keymap: Keymap::default(),
            overrides: ProjectOverrides::default(),
            window: None,
            applied_theme: None,
            applied_interface_scale: None,
        }
    }
}

/// Undo and redo, and the History window.
#[derive(Default)]
pub(super) struct HistoryState {
    /// Undo and redo of model edits and selection changes; new for each dictionary. Moved
    /// to the worker while a [`HistoryJob`] runs.
    pub(super) edits: EditHistory,
    /// The undo or redo running on a worker thread; no input is taken meanwhile.
    pub(super) job: Option<HistoryJob>,
    /// The undo or redo key while it is held (a long press opens the History window).
    pub(super) key_hold: Option<HistoryKeyHold>,
    /// True while the History window is shown.
    pub(super) is_window_open: bool,
    /// The history position the History window last scrolled to; it scrolls to the current
    /// step only when that changes, so the user can scroll freely in between.
    pub(super) scrolled_to: Option<usize>,
}

/// The windows of the tools; each is open while there is one.
#[derive(Default)]
pub(super) struct ToolWindows {
    /// The Assign window that is open, if any.
    pub(super) assign: Option<AssignKind>,
    /// The block editor, while it is open.
    pub(super) block: Option<BlockWindow>,
    /// The edge editor, while open.
    pub(super) edge: Option<EdgeWindow>,
    /// The face editor, while open.
    pub(super) face: Option<FaceWindow>,
    /// The Replicate window, while open.
    pub(super) replicate: Option<replicate_window::ReplicateWindow>,
    /// The Merge points window, while open.
    pub(super) merge: Option<replicate_window::MergeWindow>,
    /// The Split window, while open.
    pub(super) split: Option<split_window::SplitWindow>,
    /// The Non-conformal couples window, while open.
    pub(super) couples: Option<couples_window::CouplesWindow>,
    /// The Revolve dialog.
    pub(super) revolve: Option<revolve_window::RevolveWindow>,
    /// The Reference geometry dialog.
    pub(super) reference: Option<reference_window::ReferenceWindow>,
    /// The Templates window, while open.
    pub(super) template: Option<template_window::TemplateWindow>,
    /// The Reorder vertices window, while open.
    pub(super) reorder: Option<template_window::ReorderWindow>,
    /// The right-click menu on blocks and faces, while it is open.
    pub(super) element_menu: Option<block_menu::ElementMenuState>,
}

/// The Element section of the side panel.
#[derive(Default)]
pub(super) struct ElementSectionState {
    /// True while the Element section lights up the element the pointer rests on.
    pub(super) is_lit: bool,
    /// True once something in the Element section's editor changed and is not applied yet.
    pub(super) is_pending: bool,
    /// True for one frame after an Edit command: the Element section opens and scrolls into
    /// view.
    pub(super) is_focused: bool,
    /// The element the Element section showed last, to see when it changes.
    pub(super) last_subject: Option<crate::editing::element_info::Subject>,
}

/// The Inventory section of the side panel.
#[derive(Default)]
pub(super) struct InventoryState {
    /// True if the Inventory section shows the model as a tree, false: by type.
    pub(super) is_by_hierarchy: bool,
    /// The Inventory entry the pointer rests on this frame, lit up with the Element
    /// section's.
    pub(super) met: Option<element_section::Member>,
    /// An element just picked, for the Inventory to open its way to and scroll to.
    pub(super) reveal: Option<crate::editing::element_info::Subject>,
    /// True while the Inventory section is open; it starts collapsed.
    pub(super) is_open: bool,
    /// Where the Inventory's lists scroll to next frame, to show a revealed element.
    pub(super) scroll_to: Option<f32>,
}

/// The side panel itself.
#[derive(Default)]
pub(super) struct SidePanelState {
    /// The editing dialogs open last frame, to tell which one opened since (the side panel
    /// keeps the newest).
    pub(super) open_dialogs: Vec<side_panel::DockedDialog>,
    /// True in the frame a dialog opens, so the side panel scrolls it into view.
    pub(super) is_dialog_new: bool,
    /// The side panel's scroll area, once drawn (the pictures scroll it to its end).
    pub(super) scroll_id: Option<egui::Id>,
    /// True while the steps are shown as a list, false for the tree.
    pub(super) is_step_list: bool,
}

/// The preview of an edit in the view, before it is applied.
pub(super) struct PreviewState {
    /// True to show the edit of the block or face editor in the view before
    /// Apply (their "Preview in the view" box).
    pub(super) is_wanted: bool,
    /// The edit the view shows as a preview now, if any: the scene is then built from the
    /// model with these commands applied.
    pub(super) commands: Option<Vec<mesh_model::ModelCommand>>,
}

impl Default for PreviewState {
    fn default() -> Self {
        Self {
            is_wanted: true,
            commands: None,
        }
    }
}

/// The variables of the dictionary, and their dialog.
#[derive(Default)]
pub(super) struct VariableState {
    /// The Variables dialog, while open.
    pub(super) is_window_open: bool,
    /// The variables as last worked out, and their values: worked out again only when the
    /// variables change (an edit, undo, another dictionary).
    pub(super) values: (Vec<mesh_model::Variable>, foam_dict::expressions::Values),
}

/// Typing the value of a dimension in the view.
#[derive(Default)]
pub(super) struct DimensionState {
    /// The dimension whose value is being typed in the view, if any.
    pub(super) edit: Option<dimension_view::DimensionEdit>,
    /// True the frame typing a dimension starts, to put the focus in its field.
    pub(super) is_new: bool,
}
