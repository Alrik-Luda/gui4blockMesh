//! The actions and the menu entries they appear under. The menu bar is generated from
//! [`MENU_ENTRIES`], so every action has an entry (a few have keys only); which key triggers it is up to the
//! active keymap ([`crate::input::keymap`]).

use crate::editing::Axis;
use crate::selection::{BoxMode, ElementKind, SelectionFilter};
use crate::viewport::camera::{RollDirection, StandardView};
use crate::viewport::gizmos::OrientationGizmo;
use crate::viewport::scene::DisplayMode;
use text_src::{LabelId, labels};

/// The three modes of Mesh > Replicate.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReplicateKind {
    /// One mirror image.
    Mirror,
    /// Copies along a direction.
    Linear,
    /// Copies about an axis.
    Polar,
}

/// The shapes of Mesh > Edge shape.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EdgeShapeChoice {
    /// Straight again.
    Straight,
    /// An arc through a point (a quarter circle bulging away from the blocks).
    Arc,
    /// A spline through points spread along the edge.
    Spline,
    /// A poly-line through points spread along the edge.
    PolyLine,
    /// A B-spline near points spread along the edge.
    BSpline,
    /// Projected onto geometry (a window asks onto which).
    Project,
}

/// Which plane is the work plane, as a menu item sets it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WorkPlaneChoice {
    /// No work plane.
    Off,
    /// The world plane normal to axis 0, 1 or 2 (YZ, ZX, XY), through the origin.
    World(usize),
    /// The picked reference plane.
    PickedPlane,
}

/// A user intent produced by a key press or a menu click.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InputAction {
    /// Start a new, empty dictionary, written where the user chooses.
    NewDictionary,
    /// Choose a blockMeshDict and open it.
    OpenDictionary,
    /// Choose a case folder and open its blockMeshDict.
    OpenCase,
    /// Close the open dictionary and show the welcome screen.
    CloseDictionary,
    /// Check the model and write it as a blockMeshDict.
    ExportDictionary,
    /// Close the program.
    Quit,
    /// Undo the newest model edit, or the last change of a selection run.
    Undo,
    /// Redo the newest undone step.
    Redo,
    /// Show the History window, to jump to any kept step (also: hold the undo or redo key).
    ShowHistory,
    /// Delete the picked elements with what needs them (`Delete`, `Backspace`).
    DeleteSelection,
    /// Fit the selected elements into the viewport, else the highlighted ones, else the whole
    /// model.
    FitView,
    /// Fit the whole model into the viewport, whatever is highlighted.
    FitAll,
    /// Reset the camera to the home view (and fit the model, if one is open).
    ResetView,
    /// Snap the camera to an axis-aligned view.
    SetStandardView(StandardView),
    /// Turn the view a quarter turn about its viewing direction.
    RollView(RollDirection),
    /// Switch between one pane and the quad view; from the quad view, show the pane under the
    /// cursor alone.
    ToggleQuadView,
    /// Zoom in one step toward the middle of the view.
    ZoomIn,
    /// Zoom out one step.
    ZoomOut,
    /// Switch between perspective and orthographic.
    ToggleProjection,
    /// Stop or allow orbiting (the orbit gesture pans while orbiting is locked).
    ToggleRotationLock,
    /// Switch to the next orbit mode: trackball, then turntable with X, Y and Z up.
    CycleOrbitMode,
    /// Draw the model as a skeleton, a surface or in X-ray.
    SetDisplayMode(DisplayMode),
    /// Show or hide the faces between blocks in X-ray.
    ToggleInternalFaces,
    /// Show or hide the cell divisions on the block faces.
    ToggleDivisions,
    /// Show or hide the mark at the world origin.
    ToggleOrigin,
    /// Show or hide the faint world axes through the origin.
    ToggleWorldAxes,
    /// Show or hide the reports panel.
    ToggleReportsPanel,
    /// Switch full screen on or off.
    ToggleFullscreen,
    /// Switch to the box select tool with this mode, or back to the select tool if it is
    /// already active with this mode.
    ToggleBoxTool(BoxMode),
    /// Back to the select tool. Inside a tool's dialog, leaves only the dialog; during a
    /// drag, cancels only the drag.
    LeaveTool,
    /// Switch to the move tool (`M`), or back to the select tool if it is active.
    ToggleMoveTool,
    /// Reserved for the lasso select tool, which comes later.
    ToggleLassoTool,
    /// Switch to the rotate tool (`R`), or back to the select tool if it is active.
    ToggleRotateTool,
    /// Switch to the scale tool (`S`), or back to the select tool if it is active.
    ToggleScaleTool,
    /// In a transform tool: lock to this axis, or free the transform if locked to it.
    LockAxis(Axis),
    /// In a transform tool: lock to the plane perpendicular to this axis, or free it.
    LockPlane(Axis),
    /// In a transform tool: move the pivot instead of the selection, or back (`P`).
    TogglePivotEditing,
    /// In a transform tool: work in the picked face's, plane's or edge's local frame, or in
    /// world coordinates again (`L`).
    ToggleLocalFrame,
    /// In a transform tool or an Assign window: go into its dialog at the first field, or
    /// out of it (`Tab`).
    FocusToolDialog,
    /// Open the Assign patch window on the selected faces (`P`), or close it. Inside the
    /// transform tools with something selected, `P` edits the pivot instead.
    ToggleAssignPatch,
    /// Open the Assign region window on the selected blocks (`Shift+P`), or close it.
    ToggleAssignRegion,
    /// In an Assign window: put the picked faces or blocks into the chosen patch or region
    /// (`Enter`).
    AssignToTarget,
    /// In an Assign window: take the picked faces out of their patches, or the picked
    /// blocks out of their region (`U`).
    UnassignSelection,
    /// In an Assign window: start a new patch or region, at its name field (`N`).
    NewTarget,
    /// Create a vertex at the placement point (`Alt+V`).
    CreateVertex,
    /// Create an edge: two new vertices, from one vertex, or between two (`Alt+E`).
    CreateEdge,
    /// Create a face from nothing, three or four vertices, or edges (`Alt+F`).
    CreateFace,
    /// Create a block from nothing, eight vertices, two faces or a closed shell (`Alt+B`).
    CreateBlock,
    /// Grow a block out of each picked face, along its normal (`E`).
    ExtrudeFaces,
    /// Open the Revolve dialog: sweep the picked faces about an axis (`Shift+E`).
    RevolveFaces,
    /// Open the Reference geometry dialog: a plane or axis from what is picked.
    ReferenceGeometry,
    /// Open or close the Variables dialog.
    Variables,
    /// Set the work plane new geometry goes on, or switch it off.
    SetWorkPlane(WorkPlaneChoice),
    /// Look straight at the work plane, orthographic, its axes right and up.
    LookAtWorkPlane,
    /// Move the picked points onto the picked reference plane or the work plane.
    SnapToPlane,
    /// Snap the picked points onto a reference plane and keep them on it.
    LockToPlane,
    /// Open the block editor (cell counts, grading, region) on the selected block.
    EditBlock,
    /// Open the edge editor (the grading of one edge) on the selected edge.
    EditEdge,
    /// Open the face editor (patch, cell counts and grading of its two directions) on
    /// the selected face.
    EditFace,
    /// Open the Replicate window in one of its modes.
    Replicate(ReplicateKind),
    /// Open the Merge points window.
    MergePoints,
    /// Switch the Subdivide tool on or off (`Ctrl+R`).
    ToggleSubdivideTool,
    /// Join the two picked blocks into one (`Ctrl+J`).
    JoinBlocks,
    /// Open the Split window: split along a plane into a coincident patch pair.
    SplitPlane,
    /// Open the Templates window.
    InsertTemplate,
    /// Reorder the corners of the selected blocks in one go: right side out, x1, x2 and x3
    /// as near +X, +Y and +Z as the block allows.
    ReorderVertices,
    /// Open the Reorder vertices window (advanced) on the selected block.
    ReorderVerticesAdvanced,
    /// Open the Non-conformal couples window.
    EditNonConformalCouples,
    /// Give the picked edges a shape.
    SetEdgeShape(EdgeShapeChoice),
    /// Give the matching edges of the picked edge its shape.
    CopyEdgeShape,
    /// Open the Relations and locks window, or close it.
    ShowRelations,
    /// Lock the picked elements in place.
    LockInPlace,
    /// Take the locks of the picked elements away.
    Unlock,
    /// Show or hide the marks of the relations and locks on the edges.
    ToggleRelationMarks,
    /// Colour the outer faces by region instead of by patch, or back (`F3`).
    ToggleRegionColours,
    /// Show or hide the surfaces of the dictionary's geometry (`Alt+G`).
    ToggleGeometry,
    /// Open or close the Geometry window, which lists the surfaces and switches each on or
    /// off.
    ShowGeometry,
    /// Open the editor of what is selected: Edit block, else Edit face, else Edit edge
    /// (`F2`).
    EditElement,
    /// Close faces and blocks automatically: a new edge that closes a loop makes the face, a
    /// new face that closes a shell makes the block (a setting, off by default).
    ToggleAutoJoin,
    /// Open or close the Preferences window.
    ShowPreferences,
    /// Select every point (and with them everything else).
    SelectAll,
    /// Select nothing.
    SelectNone,
    /// Select exactly what is not selected.
    InvertSelection,
    /// Make the implied elements of the current kind explicit (picked).
    MakeImpliedExplicit,
    /// Open the Help window on what is under the pointer: a field, a menu item, a window;
    /// on the contents when nothing with help is there.
    ShowHelp,
    /// Open the Help window on its contents: the glossary and every command.
    ShowHelpContents,
    /// Set which kind of element hovering and clicking find.
    SetSelectionFilter(SelectionFilter),
    /// Swap the controls side and the information side of the viewport.
    SwapOverlaySides,
    /// Show or hide the view cube.
    ToggleViewCube,
    /// Show or hide the side panel (the open dialog and Relations and locks).
    ToggleSidePanel,
    /// Choose the orientation gizmo of the 3D view: the axes or the view ball.
    SetOrientationGizmo(OrientationGizmo),
    /// Animate camera moves, or jump.
    ToggleTransitions,
    /// Keep a side view (Top, Front, Right) shown alone fixed (the orbit gesture pans), or let
    /// rotating it hand over to the 3D view.
    ToggleSideViewsFixed,
}

/// Where a key acts: everywhere, or only inside a tool family or window. A key may be bound
/// once everywhere and once inside a family on purpose (`P`: Assign patch, and inside the
/// transform tools the pivot); inside the family its action wins while it applies.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KeyScope {
    /// Everywhere.
    Global,
    /// Inside the transform tools (move, rotate, scale).
    TransformTools,
    /// While an Assign window (patch or region) is open.
    AssignWindows,
    /// Inside any tool family with a dialog.
    AnyTool,
}

impl KeyScope {
    /// True if a key bound in both scopes would be ambiguous.
    pub fn overlaps(self, other: KeyScope) -> bool {
        match (self, other) {
            (KeyScope::Global, KeyScope::Global) => true,
            (KeyScope::Global, _) | (_, KeyScope::Global) => false,
            (KeyScope::AnyTool, _) | (_, KeyScope::AnyTool) => true,
            (a, b) => a == b,
        }
    }
}

impl InputAction {
    /// Where its keys act.
    pub fn key_scope(self) -> KeyScope {
        match self {
            InputAction::LockAxis(_)
            | InputAction::LockPlane(_)
            | InputAction::TogglePivotEditing
            | InputAction::ToggleLocalFrame => KeyScope::TransformTools,
            InputAction::AssignToTarget
            | InputAction::UnassignSelection
            | InputAction::NewTarget => KeyScope::AssignWindows,
            InputAction::FocusToolDialog => KeyScope::AnyTool,
            _ => KeyScope::Global,
        }
    }

    /// The group of related items it belongs to in its menu; a separator goes between groups.
    pub fn menu_group(self) -> u8 {
        match self {
            InputAction::NewDictionary | InputAction::OpenDictionary | InputAction::OpenCase => 0,
            InputAction::ExportDictionary => 1,
            InputAction::CloseDictionary | InputAction::Quit => 2,
            InputAction::Undo | InputAction::Redo => 12,
            InputAction::ShowHistory => 13,
            InputAction::DeleteSelection => 24,
            InputAction::Replicate(_) | InputAction::MergePoints => 23,
            InputAction::JoinBlocks | InputAction::SplitPlane => 27,
            InputAction::InsertTemplate
            | InputAction::ReorderVertices
            | InputAction::ReorderVerticesAdvanced => 28,
            InputAction::EditElement | InputAction::EditEdge | InputAction::EditFace => 22,
            InputAction::SetEdgeShape(_) | InputAction::CopyEdgeShape => 22,
            InputAction::ShowRelations | InputAction::LockInPlace | InputAction::Unlock => 29,
            InputAction::FitView
            | InputAction::FitAll
            | InputAction::ResetView
            | InputAction::ZoomIn
            | InputAction::ZoomOut => 3,
            InputAction::SetStandardView(_)
            | InputAction::RollView(_)
            | InputAction::LookAtWorkPlane => 4,
            InputAction::ToggleQuadView
            | InputAction::ToggleProjection
            | InputAction::ToggleRotationLock
            | InputAction::CycleOrbitMode => 5,
            InputAction::SetDisplayMode(_)
            | InputAction::ToggleInternalFaces
            | InputAction::ToggleDivisions
            | InputAction::ToggleOrigin
            | InputAction::ToggleWorldAxes
            | InputAction::SetWorkPlane(_)
            | InputAction::ToggleRegionColours
            | InputAction::ToggleRelationMarks => 6,
            InputAction::ToggleGeometry | InputAction::ShowGeometry => 30,
            InputAction::ToggleReportsPanel | InputAction::ToggleFullscreen => 7,
            InputAction::ToggleBoxTool(_)
            | InputAction::ToggleLassoTool
            | InputAction::LeaveTool => 9,
            InputAction::ToggleMoveTool
            | InputAction::ToggleRotateTool
            | InputAction::ToggleScaleTool => 14,
            InputAction::LockAxis(_) => 15,
            InputAction::LockPlane(_) => 16,
            InputAction::TogglePivotEditing
            | InputAction::ToggleLocalFrame
            | InputAction::FocusToolDialog => 17,
            InputAction::ToggleAssignPatch
            | InputAction::ToggleAssignRegion
            | InputAction::EditNonConformalCouples => 18,
            InputAction::AssignToTarget
            | InputAction::UnassignSelection
            | InputAction::NewTarget => 19,
            InputAction::CreateVertex
            | InputAction::CreateEdge
            | InputAction::CreateFace
            | InputAction::CreateBlock => 20,
            InputAction::ToggleSubdivideTool
            | InputAction::ExtrudeFaces
            | InputAction::RevolveFaces
            | InputAction::ReferenceGeometry
            | InputAction::Variables
            | InputAction::SnapToPlane
            | InputAction::LockToPlane => 21,
            InputAction::EditBlock => 22,
            InputAction::ToggleAutoJoin => 23,
            InputAction::ShowPreferences => 26,
            InputAction::SelectAll
            | InputAction::SelectNone
            | InputAction::InvertSelection
            | InputAction::MakeImpliedExplicit => 10,
            InputAction::ShowHelp | InputAction::ShowHelpContents => 40,
            InputAction::SetSelectionFilter(_) => 11,
            InputAction::ToggleViewCube
            | InputAction::ToggleSidePanel
            | InputAction::SetOrientationGizmo(_)
            | InputAction::SwapOverlaySides
            | InputAction::ToggleTransitions
            | InputAction::ToggleSideViewsFixed => 8,
        }
    }
}

/// The menus of the menu bar, in order; every entry names one of them. File:
/// files. Edit: how the program works (undo, history, settings), not the mesh. View: how the
/// model is shown. Mesh: what builds and changes the mesh (Create; Shape, Pattern and Assign,
/// the rows of the side panel's Tool section; the Edit windows, Delete). Tools: the rows
/// Select and Transform.
/// Help: the documentation.
pub const MENU_TITLES: [LabelId; 6] = [
    labels::menu::FILE,
    labels::menu::EDIT,
    labels::menu::VIEW,
    labels::menu::MESH,
    labels::menu::TOOLS,
    labels::menu::HELP,
];

/// One menu item. Its documentation is the command entry named after its id
/// (`help::command::view::FRONT` for `view.front`), see [`MenuEntry::help_id`].
#[derive(Clone, Copy, Debug)]
pub struct MenuEntry {
    /// Action fired by the item (and by its keys).
    pub action: InputAction,
    /// Stable name of the action in settings files, such as `view.front`.
    pub id: &'static str,
    /// Menu path as `(menu, item)`.
    pub menu_path: (LabelId, LabelId),
    /// The submenu the item sits in, if any (Tools > Selection).
    pub submenu: Option<LabelId>,
    /// False for an action that only has keys and no menu item (`Esc` to leave a tool).
    pub is_listed: bool,
}

impl MenuEntry {
    /// Its command entry in the help texts, named after its id.
    pub fn help_id(&self) -> text_src::HelpId {
        text_src::HelpId::command(self.id).expect("every action has a command entry")
    }

    /// The menu entry whose command entry is `help`, if it is one.
    pub fn of_help(help: text_src::HelpId) -> Option<&'static MenuEntry> {
        let id = help.action_id()?;
        MENU_ENTRIES.iter().find(|e| e.id == id)
    }
}

/// A menu entry.
const fn entry(action: InputAction, id: &'static str, menu: LabelId, item: LabelId) -> MenuEntry {
    MenuEntry {
        action,
        id,
        menu_path: (menu, item),
        submenu: None,
        is_listed: true,
    }
}

/// An action with keys but no menu item; `menu` and `item` still name it in the key list.
const fn key_only_entry(
    action: InputAction,
    id: &'static str,
    menu: LabelId,
    item: LabelId,
) -> MenuEntry {
    MenuEntry {
        action,
        id,
        menu_path: (menu, item),
        submenu: None,
        is_listed: false,
    }
}

/// A menu entry in a submenu.
const fn sub_entry(
    action: InputAction,
    id: &'static str,
    menu: LabelId,
    submenu: LabelId,
    item: LabelId,
) -> MenuEntry {
    MenuEntry {
        action,
        id,
        menu_path: (menu, item),
        submenu: Some(submenu),
        is_listed: true,
    }
}

/// Every action, in menu order. Settings the Preferences window holds (the
/// gizmos, the controls side, animated view changes, fixed side views, the orbit mode, closing
/// faces and blocks automatically) have no menu item, only keys the user can bind in the Keys
/// tab (`Alt+Shift+L` for the next orbit mode).
pub const MENU_ENTRIES: &[MenuEntry] = &[
    entry(
        InputAction::NewDictionary,
        "file.new_dictionary",
        labels::menu::FILE,
        labels::menu::file::NEW_DICTIONARY,
    ),
    entry(
        InputAction::OpenDictionary,
        "file.open_dictionary",
        labels::menu::FILE,
        labels::menu::file::OPEN_DICTIONARY,
    ),
    entry(
        InputAction::OpenCase,
        "file.open_case",
        labels::menu::FILE,
        labels::menu::file::OPEN_CASE,
    ),
    entry(
        InputAction::ExportDictionary,
        "file.export",
        labels::menu::FILE,
        labels::menu::file::EXPORT,
    ),
    entry(
        InputAction::CloseDictionary,
        "file.close",
        labels::menu::FILE,
        labels::menu::file::CLOSE,
    ),
    entry(
        InputAction::Quit,
        "file.quit",
        labels::menu::FILE,
        labels::menu::file::QUIT,
    ),
    entry(
        InputAction::Undo,
        "edit.undo",
        labels::menu::EDIT,
        labels::menu::edit::UNDO,
    ),
    entry(
        InputAction::Redo,
        "edit.redo",
        labels::menu::EDIT,
        labels::menu::edit::REDO,
    ),
    entry(
        InputAction::ShowHistory,
        "edit.history",
        labels::menu::EDIT,
        labels::menu::edit::HISTORY,
    ),
    key_only_entry(
        InputAction::ToggleAutoJoin,
        "create.join_automatically",
        labels::menu::EDIT,
        labels::menu::create::JOIN_AUTOMATICALLY,
    ),
    entry(
        InputAction::ShowPreferences,
        "edit.preferences",
        labels::menu::EDIT,
        labels::menu::edit::PREFERENCES,
    ),
    entry(
        InputAction::FitView,
        "view.fit",
        labels::menu::VIEW,
        labels::menu::view::FIT,
    ),
    entry(
        InputAction::FitAll,
        "view.fit_all",
        labels::menu::VIEW,
        labels::menu::view::FIT_ALL,
    ),
    entry(
        InputAction::ResetView,
        "view.home",
        labels::menu::VIEW,
        labels::menu::view::HOME,
    ),
    entry(
        InputAction::ZoomIn,
        "view.zoom_in",
        labels::menu::VIEW,
        labels::menu::view::ZOOM_IN,
    ),
    entry(
        InputAction::ZoomOut,
        "view.zoom_out",
        labels::menu::VIEW,
        labels::menu::view::ZOOM_OUT,
    ),
    sub_entry(
        InputAction::SetStandardView(StandardView::Front),
        "view.front",
        labels::menu::VIEW,
        labels::menu::DEFAULT_CAMERA_ANGLES,
        labels::menu::view::FRONT,
    ),
    sub_entry(
        InputAction::SetStandardView(StandardView::Back),
        "view.back",
        labels::menu::VIEW,
        labels::menu::DEFAULT_CAMERA_ANGLES,
        labels::menu::view::BACK,
    ),
    sub_entry(
        InputAction::SetStandardView(StandardView::Right),
        "view.right",
        labels::menu::VIEW,
        labels::menu::DEFAULT_CAMERA_ANGLES,
        labels::menu::view::RIGHT,
    ),
    sub_entry(
        InputAction::SetStandardView(StandardView::Left),
        "view.left",
        labels::menu::VIEW,
        labels::menu::DEFAULT_CAMERA_ANGLES,
        labels::menu::view::LEFT,
    ),
    sub_entry(
        InputAction::SetStandardView(StandardView::Top),
        "view.top",
        labels::menu::VIEW,
        labels::menu::DEFAULT_CAMERA_ANGLES,
        labels::menu::view::TOP,
    ),
    sub_entry(
        InputAction::SetStandardView(StandardView::Bottom),
        "view.bottom",
        labels::menu::VIEW,
        labels::menu::DEFAULT_CAMERA_ANGLES,
        labels::menu::view::BOTTOM,
    ),
    sub_entry(
        InputAction::LookAtWorkPlane,
        "view.work_plane_view",
        labels::menu::VIEW,
        labels::menu::DEFAULT_CAMERA_ANGLES,
        labels::menu::view::WORK_PLANE_VIEW,
    ),
    sub_entry(
        InputAction::RollView(RollDirection::Clockwise),
        "view.turn_clockwise",
        labels::menu::VIEW,
        labels::menu::DEFAULT_CAMERA_ANGLES,
        labels::menu::view::TURN_CLOCKWISE,
    ),
    sub_entry(
        InputAction::RollView(RollDirection::CounterClockwise),
        "view.turn_counter_clockwise",
        labels::menu::VIEW,
        labels::menu::DEFAULT_CAMERA_ANGLES,
        labels::menu::view::TURN_COUNTER_CLOCKWISE,
    ),
    entry(
        InputAction::ToggleQuadView,
        "view.quad",
        labels::menu::VIEW,
        labels::menu::view::QUAD,
    ),
    entry(
        InputAction::ToggleProjection,
        "view.orthographic",
        labels::menu::VIEW,
        labels::menu::view::ORTHOGRAPHIC,
    ),
    entry(
        InputAction::ToggleRotationLock,
        "view.lock_rotation",
        labels::menu::VIEW,
        labels::menu::view::LOCK_ROTATION,
    ),
    key_only_entry(
        InputAction::CycleOrbitMode,
        "view.next_orbit_mode",
        labels::menu::VIEW,
        labels::menu::view::NEXT_ORBIT_MODE,
    ),
    entry(
        InputAction::SetDisplayMode(DisplayMode::Skeleton),
        "display.skeleton",
        labels::menu::VIEW,
        labels::menu::display::SKELETON,
    ),
    entry(
        InputAction::SetDisplayMode(DisplayMode::Surface),
        "display.surface",
        labels::menu::VIEW,
        labels::menu::display::SURFACE,
    ),
    entry(
        InputAction::SetDisplayMode(DisplayMode::XRay),
        "display.xray",
        labels::menu::VIEW,
        labels::menu::display::XRAY,
    ),
    entry(
        InputAction::ToggleInternalFaces,
        "display.internal_faces",
        labels::menu::VIEW,
        labels::menu::display::INTERNAL_FACES,
    ),
    entry(
        InputAction::ToggleDivisions,
        "display.divisions",
        labels::menu::VIEW,
        labels::menu::display::DIVISIONS,
    ),
    entry(
        InputAction::ToggleOrigin,
        "display.origin",
        labels::menu::VIEW,
        labels::menu::display::ORIGIN,
    ),
    entry(
        InputAction::ToggleWorldAxes,
        "display.world_axes",
        labels::menu::VIEW,
        labels::menu::display::WORLD_AXES,
    ),
    sub_entry(
        InputAction::SetWorkPlane(WorkPlaneChoice::Off),
        "view.work_plane_off",
        labels::menu::VIEW,
        labels::menu::WORK_PLANE,
        labels::menu::work_plane::OFF,
    ),
    sub_entry(
        InputAction::SetWorkPlane(WorkPlaneChoice::World(2)),
        "view.work_plane_xy",
        labels::menu::VIEW,
        labels::menu::WORK_PLANE,
        labels::menu::work_plane::XY,
    ),
    sub_entry(
        InputAction::SetWorkPlane(WorkPlaneChoice::World(0)),
        "view.work_plane_yz",
        labels::menu::VIEW,
        labels::menu::WORK_PLANE,
        labels::menu::work_plane::YZ,
    ),
    sub_entry(
        InputAction::SetWorkPlane(WorkPlaneChoice::World(1)),
        "view.work_plane_zx",
        labels::menu::VIEW,
        labels::menu::WORK_PLANE,
        labels::menu::work_plane::ZX,
    ),
    sub_entry(
        InputAction::SetWorkPlane(WorkPlaneChoice::PickedPlane),
        "view.work_plane_picked",
        labels::menu::VIEW,
        labels::menu::WORK_PLANE,
        labels::menu::work_plane::PICKED,
    ),
    entry(
        InputAction::ToggleRegionColours,
        "display.colour_by_region",
        labels::menu::VIEW,
        labels::menu::display::COLOUR_BY_REGION,
    ),
    entry(
        InputAction::ToggleRelationMarks,
        "display.relation_marks",
        labels::menu::VIEW,
        labels::menu::display::RELATION_MARKS,
    ),
    entry(
        InputAction::ToggleGeometry,
        "display.geometry",
        labels::menu::VIEW,
        labels::menu::display::GEOMETRY,
    ),
    entry(
        InputAction::ShowGeometry,
        "display.geometry_window",
        labels::menu::VIEW,
        labels::menu::display::GEOMETRY_WINDOW,
    ),
    sub_entry(
        InputAction::SetSelectionFilter(SelectionFilter::Auto),
        "selection.filter_auto",
        labels::menu::VIEW,
        labels::tools::SELECTION_MODE,
        labels::tools::AUTO,
    ),
    sub_entry(
        InputAction::SetSelectionFilter(SelectionFilter::Only(ElementKind::Point)),
        "selection.filter_points",
        labels::menu::VIEW,
        labels::tools::SELECTION_MODE,
        labels::tools::POINTS,
    ),
    sub_entry(
        InputAction::SetSelectionFilter(SelectionFilter::Only(ElementKind::Line)),
        "selection.filter_lines",
        labels::menu::VIEW,
        labels::tools::SELECTION_MODE,
        labels::tools::LINES,
    ),
    sub_entry(
        InputAction::SetSelectionFilter(SelectionFilter::Only(ElementKind::Face)),
        "selection.filter_faces",
        labels::menu::VIEW,
        labels::tools::SELECTION_MODE,
        labels::tools::FACES,
    ),
    sub_entry(
        InputAction::SetSelectionFilter(SelectionFilter::Only(ElementKind::Block)),
        "selection.filter_blocks",
        labels::menu::VIEW,
        labels::tools::SELECTION_MODE,
        labels::tools::BLOCKS,
    ),
    entry(
        InputAction::ToggleReportsPanel,
        "window.reports",
        labels::menu::VIEW,
        labels::menu::window::REPORTS,
    ),
    entry(
        InputAction::ToggleFullscreen,
        "window.fullscreen",
        labels::menu::VIEW,
        labels::menu::window::FULLSCREEN,
    ),
    entry(
        InputAction::ToggleSidePanel,
        "window.side_panel",
        labels::menu::VIEW,
        labels::menu::window::SIDE_PANEL,
    ),
    key_only_entry(
        InputAction::ToggleViewCube,
        "window.view_cube",
        labels::menu::VIEW,
        labels::menu::window::VIEW_CUBE,
    ),
    key_only_entry(
        InputAction::SetOrientationGizmo(OrientationGizmo::Axes),
        "window.axes",
        labels::menu::VIEW,
        labels::menu::window::AXES,
    ),
    key_only_entry(
        InputAction::SetOrientationGizmo(OrientationGizmo::ViewBall),
        "window.view_ball",
        labels::menu::VIEW,
        labels::menu::window::VIEW_BALL,
    ),
    key_only_entry(
        InputAction::SwapOverlaySides,
        "window.controls_on_right",
        labels::menu::VIEW,
        labels::menu::window::CONTROLS_ON_RIGHT,
    ),
    key_only_entry(
        InputAction::ToggleTransitions,
        "window.transitions",
        labels::menu::VIEW,
        labels::menu::window::TRANSITIONS,
    ),
    key_only_entry(
        InputAction::ToggleSideViewsFixed,
        "window.side_views_fixed",
        labels::menu::VIEW,
        labels::menu::window::SIDE_VIEWS_FIXED,
    ),
    sub_entry(
        InputAction::CreateVertex,
        "create.vertex",
        labels::menu::MESH,
        labels::menu::CREATE,
        labels::menu::create::VERTEX,
    ),
    sub_entry(
        InputAction::CreateEdge,
        "create.edge",
        labels::menu::MESH,
        labels::menu::CREATE,
        labels::menu::create::EDGE,
    ),
    sub_entry(
        InputAction::CreateFace,
        "create.face",
        labels::menu::MESH,
        labels::menu::CREATE,
        labels::menu::create::FACE,
    ),
    sub_entry(
        InputAction::CreateBlock,
        "create.block",
        labels::menu::MESH,
        labels::menu::CREATE,
        labels::menu::create::BLOCK,
    ),
    // The rows of the side panel's Tool section, by the same names and in the same order.
    sub_entry(
        InputAction::ToggleSubdivideTool,
        "mesh.subdivide",
        labels::menu::MESH,
        labels::tools::SHAPE,
        labels::tools::SUBDIVIDE,
    ),
    sub_entry(
        InputAction::ExtrudeFaces,
        "create.extrude",
        labels::menu::MESH,
        labels::tools::SHAPE,
        labels::tools::EXTRUDE,
    ),
    sub_entry(
        InputAction::RevolveFaces,
        "create.revolve",
        labels::menu::MESH,
        labels::tools::SHAPE,
        labels::tools::REVOLVE,
    ),
    sub_entry(
        InputAction::Replicate(ReplicateKind::Mirror),
        "mesh.mirror",
        labels::menu::MESH,
        labels::tools::PATTERN,
        labels::tools::MIRROR,
    ),
    sub_entry(
        InputAction::Replicate(ReplicateKind::Linear),
        "mesh.linear_pattern",
        labels::menu::MESH,
        labels::tools::PATTERN,
        labels::tools::LINEAR,
    ),
    sub_entry(
        InputAction::Replicate(ReplicateKind::Polar),
        "mesh.polar_pattern",
        labels::menu::MESH,
        labels::tools::PATTERN,
        labels::tools::POLAR,
    ),
    sub_entry(
        InputAction::ToggleAssignPatch,
        "mesh.assign_patch",
        labels::menu::MESH,
        labels::tools::ASSIGN,
        labels::tools::PATCH,
    ),
    sub_entry(
        InputAction::ToggleAssignRegion,
        "mesh.assign_region",
        labels::menu::MESH,
        labels::tools::ASSIGN,
        labels::tools::REGION,
    ),
    entry(
        InputAction::ReferenceGeometry,
        "mesh.reference_geometry",
        labels::menu::MESH,
        labels::menu::mesh::REFERENCE_GEOMETRY,
    ),
    entry(
        InputAction::Variables,
        "mesh.variables",
        labels::menu::MESH,
        labels::menu::mesh::VARIABLES,
    ),
    entry(
        InputAction::SnapToPlane,
        "mesh.snap_to_plane",
        labels::menu::MESH,
        labels::menu::mesh::SNAP_TO_PLANE,
    ),
    entry(
        InputAction::LockToPlane,
        "mesh.lock_to_plane",
        labels::menu::MESH,
        labels::menu::mesh::LOCK_TO_PLANE,
    ),
    entry(
        InputAction::EditElement,
        "mesh.edit_element",
        labels::menu::MESH,
        labels::menu::mesh::EDIT_ELEMENT,
    ),
    entry(
        InputAction::EditBlock,
        "create.edit_block",
        labels::menu::MESH,
        labels::menu::create::EDIT_BLOCK,
    ),
    entry(
        InputAction::EditFace,
        "mesh.edit_face",
        labels::menu::MESH,
        labels::menu::mesh::EDIT_FACE,
    ),
    entry(
        InputAction::EditEdge,
        "mesh.edit_edge",
        labels::menu::MESH,
        labels::menu::mesh::EDIT_EDGE,
    ),
    sub_entry(
        InputAction::SetEdgeShape(EdgeShapeChoice::Straight),
        "mesh.edge_straight",
        labels::menu::MESH,
        labels::menu::EDGE_SHAPE,
        labels::menu::mesh::EDGE_STRAIGHT,
    ),
    sub_entry(
        InputAction::SetEdgeShape(EdgeShapeChoice::Arc),
        "mesh.edge_arc",
        labels::menu::MESH,
        labels::menu::EDGE_SHAPE,
        labels::menu::mesh::EDGE_ARC,
    ),
    sub_entry(
        InputAction::SetEdgeShape(EdgeShapeChoice::Spline),
        "mesh.edge_spline",
        labels::menu::MESH,
        labels::menu::EDGE_SHAPE,
        labels::menu::mesh::EDGE_SPLINE,
    ),
    sub_entry(
        InputAction::SetEdgeShape(EdgeShapeChoice::PolyLine),
        "mesh.edge_polyline",
        labels::menu::MESH,
        labels::menu::EDGE_SHAPE,
        labels::menu::mesh::EDGE_POLYLINE,
    ),
    sub_entry(
        InputAction::SetEdgeShape(EdgeShapeChoice::BSpline),
        "mesh.edge_bspline",
        labels::menu::MESH,
        labels::menu::EDGE_SHAPE,
        labels::menu::mesh::EDGE_BSPLINE,
    ),
    sub_entry(
        InputAction::SetEdgeShape(EdgeShapeChoice::Project),
        "mesh.edge_project",
        labels::menu::MESH,
        labels::menu::EDGE_SHAPE,
        labels::menu::mesh::EDGE_PROJECT,
    ),
    sub_entry(
        InputAction::CopyEdgeShape,
        "mesh.edge_copy_shape",
        labels::menu::MESH,
        labels::menu::EDGE_SHAPE,
        labels::menu::mesh::EDGE_COPY_SHAPE,
    ),
    sub_entry(
        InputAction::ShowRelations,
        "mesh.relations",
        labels::menu::MESH,
        labels::menu::RELATIONS,
        labels::menu::mesh::RELATIONS,
    ),
    sub_entry(
        InputAction::LockInPlace,
        "mesh.lock",
        labels::menu::MESH,
        labels::menu::RELATIONS,
        labels::menu::mesh::LOCK,
    ),
    sub_entry(
        InputAction::Unlock,
        "mesh.unlock",
        labels::menu::MESH,
        labels::menu::RELATIONS,
        labels::menu::mesh::UNLOCK,
    ),
    entry(
        InputAction::EditNonConformalCouples,
        "mesh.non_conformal_couples",
        labels::menu::MESH,
        labels::menu::mesh::NON_CONFORMAL_COUPLES,
    ),
    key_only_entry(
        InputAction::AssignToTarget,
        "assign.assign",
        labels::menu::MESH,
        labels::menu::assign::ASSIGN,
    ),
    key_only_entry(
        InputAction::UnassignSelection,
        "assign.unassign",
        labels::menu::MESH,
        labels::menu::assign::UNASSIGN,
    ),
    key_only_entry(
        InputAction::NewTarget,
        "assign.new",
        labels::menu::MESH,
        labels::menu::assign::NEW,
    ),
    entry(
        InputAction::MergePoints,
        "mesh.merge_points",
        labels::menu::MESH,
        labels::menu::mesh::MERGE_POINTS,
    ),
    entry(
        InputAction::JoinBlocks,
        "mesh.join_blocks",
        labels::menu::MESH,
        labels::menu::mesh::JOIN_BLOCKS,
    ),
    entry(
        InputAction::SplitPlane,
        "mesh.split",
        labels::menu::MESH,
        labels::menu::mesh::SPLIT,
    ),
    entry(
        InputAction::InsertTemplate,
        "mesh.templates",
        labels::menu::MESH,
        labels::menu::mesh::TEMPLATES,
    ),
    entry(
        InputAction::ReorderVertices,
        "mesh.reorder_vertices",
        labels::menu::MESH,
        labels::menu::mesh::REORDER_VERTICES,
    ),
    entry(
        InputAction::ReorderVerticesAdvanced,
        "mesh.reorder_vertices_advanced",
        labels::menu::MESH,
        labels::menu::mesh::REORDER_VERTICES_ADVANCED,
    ),
    entry(
        InputAction::DeleteSelection,
        "edit.delete",
        labels::menu::MESH,
        labels::menu::edit::DELETE,
    ),
    sub_entry(
        InputAction::ToggleBoxTool(BoxMode::Replace),
        "tool.box",
        labels::menu::TOOLS,
        labels::tools::SELECT,
        labels::tools::BOX,
    ),
    sub_entry(
        InputAction::ToggleBoxTool(BoxMode::Toggle),
        "tool.box_toggle",
        labels::menu::TOOLS,
        labels::tools::SELECT,
        labels::tools::BOX_TOGGLE,
    ),
    sub_entry(
        InputAction::ToggleLassoTool,
        "tool.lasso",
        labels::menu::TOOLS,
        labels::tools::SELECT,
        labels::menu::tool::LASSO,
    ),
    key_only_entry(
        InputAction::LeaveTool,
        "tool.select",
        labels::menu::TOOLS,
        labels::menu::tool::SELECT,
    ),
    sub_entry(
        InputAction::ToggleMoveTool,
        "transform.move",
        labels::menu::TOOLS,
        labels::tools::TRANSFORM,
        labels::tools::MOVE,
    ),
    sub_entry(
        InputAction::ToggleRotateTool,
        "transform.rotate",
        labels::menu::TOOLS,
        labels::tools::TRANSFORM,
        labels::tools::ROTATE,
    ),
    sub_entry(
        InputAction::ToggleScaleTool,
        "transform.scale",
        labels::menu::TOOLS,
        labels::tools::TRANSFORM,
        labels::tools::SCALE,
    ),
    sub_entry(
        InputAction::LockAxis(Axis::X),
        "transform.lock_x",
        labels::menu::TOOLS,
        labels::tools::TRANSFORM,
        labels::menu::transform::LOCK_X,
    ),
    sub_entry(
        InputAction::LockAxis(Axis::Y),
        "transform.lock_y",
        labels::menu::TOOLS,
        labels::tools::TRANSFORM,
        labels::menu::transform::LOCK_Y,
    ),
    sub_entry(
        InputAction::LockAxis(Axis::Z),
        "transform.lock_z",
        labels::menu::TOOLS,
        labels::tools::TRANSFORM,
        labels::menu::transform::LOCK_Z,
    ),
    sub_entry(
        InputAction::LockPlane(Axis::X),
        "transform.lock_yz",
        labels::menu::TOOLS,
        labels::tools::TRANSFORM,
        labels::menu::transform::LOCK_YZ,
    ),
    sub_entry(
        InputAction::LockPlane(Axis::Y),
        "transform.lock_xz",
        labels::menu::TOOLS,
        labels::tools::TRANSFORM,
        labels::menu::transform::LOCK_XZ,
    ),
    sub_entry(
        InputAction::LockPlane(Axis::Z),
        "transform.lock_xy",
        labels::menu::TOOLS,
        labels::tools::TRANSFORM,
        labels::menu::transform::LOCK_XY,
    ),
    sub_entry(
        InputAction::TogglePivotEditing,
        "transform.edit_pivot",
        labels::menu::TOOLS,
        labels::tools::TRANSFORM,
        labels::tools::PIVOT,
    ),
    sub_entry(
        InputAction::ToggleLocalFrame,
        "transform.local_coordinates",
        labels::menu::TOOLS,
        labels::tools::TRANSFORM,
        labels::menu::transform::LOCAL_COORDINATES,
    ),
    sub_entry(
        InputAction::FocusToolDialog,
        "transform.dialog",
        labels::menu::TOOLS,
        labels::tools::TRANSFORM,
        labels::menu::transform::DIALOG,
    ),
    sub_entry(
        InputAction::SelectAll,
        "selection.all",
        labels::menu::TOOLS,
        labels::tools::SELECT,
        labels::menu::selection::ALL,
    ),
    sub_entry(
        InputAction::SelectNone,
        "selection.none",
        labels::menu::TOOLS,
        labels::tools::SELECT,
        labels::menu::selection::NONE,
    ),
    sub_entry(
        InputAction::InvertSelection,
        "selection.invert",
        labels::menu::TOOLS,
        labels::tools::SELECT,
        labels::menu::selection::INVERT,
    ),
    sub_entry(
        InputAction::MakeImpliedExplicit,
        "selection.make_explicit",
        labels::menu::TOOLS,
        labels::tools::SELECT,
        labels::menu::selection::MAKE_EXPLICIT,
    ),
    key_only_entry(
        InputAction::ShowHelp,
        "help.show",
        labels::menu::HELP,
        labels::menu::help::SHOW,
    ),
    entry(
        InputAction::ShowHelpContents,
        "help.contents",
        labels::menu::HELP,
        labels::menu::help::CONTENTS,
    ),
];

impl InputAction {
    /// The action's menu entry.
    pub fn menu_entry(self) -> &'static MenuEntry {
        MENU_ENTRIES
            .iter()
            .find(|e| e.action == self)
            .expect("every action has a menu entry")
    }

    /// Stable name of the action in settings files, such as `view.front`.
    pub fn id(self) -> &'static str {
        self.menu_entry().id
    }

    /// The action with the stable name `id`, if there is one.
    pub fn from_id(id: &str) -> Option<Self> {
        MENU_ENTRIES.iter().find(|e| e.id == id).map(|e| e.action)
    }

    /// The text of its menu item.
    pub fn menu_item(self) -> &'static str {
        text_src::label(self.menu_entry().menu_path.1)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_the_preferences_hold_have_keys_but_no_menu_item() {
        for action in [
            InputAction::ToggleAutoJoin,
            InputAction::CycleOrbitMode,
            InputAction::ToggleViewCube,
            InputAction::SwapOverlaySides,
            InputAction::ToggleTransitions,
            InputAction::ToggleSideViewsFixed,
        ] {
            assert!(!action.menu_entry().is_listed, "{action:?}");
        }
        assert!(InputAction::ShowPreferences.menu_entry().is_listed);
        assert!(
            InputAction::ToggleRotationLock.menu_entry().is_listed,
            "a view state, kept"
        );
    }

    #[test]
    fn esc_leaves_tools_without_a_menu_item_and_scopes_overlap_as_they_should() {
        let leave = MENU_ENTRIES
            .iter()
            .find(|e| e.action == InputAction::LeaveTool)
            .unwrap();
        assert!(!leave.is_listed);
        assert!(!KeyScope::Global.overlaps(KeyScope::TransformTools));
        assert!(KeyScope::AnyTool.overlaps(KeyScope::AssignWindows));
        assert!(!KeyScope::TransformTools.overlaps(KeyScope::AssignWindows));
        assert!(KeyScope::Global.overlaps(KeyScope::Global));
    }

    #[test]
    fn every_action_has_a_command_entry_and_every_command_entry_an_action() {
        for entry in MENU_ENTRIES {
            assert!(
                text_src::HelpId::command(entry.id).is_some(),
                "`{}` has no entry in help/command/",
                entry.id
            );
        }
        for help in text_src::HelpId::all_in("help.command") {
            assert!(
                MenuEntry::of_help(help).is_some(),
                "`{}` names no action",
                help.key()
            );
        }
    }

    #[test]
    fn every_entry_is_in_a_known_menu_and_has_its_own_id() {
        for (i, entry) in MENU_ENTRIES.iter().enumerate() {
            assert!(
                MENU_TITLES.contains(&entry.menu_path.0),
                "{:?}",
                entry.menu_path
            );
            assert_eq!(InputAction::from_id(entry.id), Some(entry.action));
            assert!(
                MENU_ENTRIES[i + 1..]
                    .iter()
                    .all(|other| other.id != entry.id && other.action != entry.action),
                "{} is listed twice",
                entry.id
            );
        }
    }

    #[test]
    fn the_mesh_menu_has_the_tool_rows_of_the_side_panel() {
        use labels::tools;
        let mut rows: Vec<(LabelId, Vec<LabelId>)> = Vec::new();
        for entry in MENU_ENTRIES {
            let Some(row) = entry.submenu else { continue };
            if entry.menu_path.0 != labels::menu::MESH
                || ![tools::SHAPE, tools::PATTERN, tools::ASSIGN].contains(&row)
            {
                continue;
            }
            match rows.last_mut() {
                Some((last, items)) if *last == row => items.push(entry.menu_path.1),
                _ => rows.push((row, vec![entry.menu_path.1])),
            }
        }
        assert_eq!(
            rows,
            [
                (
                    tools::SHAPE,
                    vec![tools::SUBDIVIDE, tools::EXTRUDE, tools::REVOLVE]
                ),
                (
                    tools::PATTERN,
                    vec![tools::MIRROR, tools::LINEAR, tools::POLAR]
                ),
                (tools::ASSIGN, vec![tools::PATCH, tools::REGION]),
            ]
        );
    }
}
