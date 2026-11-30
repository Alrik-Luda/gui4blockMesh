//! The actions and the menu entries they appear under. The menu bar is generated from
//! [`MENU_ENTRIES`], so every action has an entry (a few have keys only); which key triggers it is up to the
//! active keymap ([`crate::input::keymap`]).

use crate::editing::Axis;
use crate::selection::{BoxMode, ElementKind, SelectionFilter};
use crate::viewport::camera::{RollDirection, StandardView};
use crate::viewport::gizmos::OrientationGizmo;
use crate::viewport::scene::DisplayMode;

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
    /// Open the Edit block window (cell counts, grading, region) on the selected block.
    EditBlock,
    /// Open the Edit edge window (the grading of one edge) on the selected edge.
    EditEdge,
    /// Open the Edit face window (patch, cell counts and grading of its two directions) on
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
    /// Set which kind of element hovering and clicking find.
    SetSelectionFilter(SelectionFilter),
    /// Swap the controls side and the information side of the viewport.
    SwapOverlaySides,
    /// Show or hide the view cube.
    ToggleViewCube,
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
            | InputAction::TogglePivotEditing => KeyScope::TransformTools,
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
            InputAction::ToggleSubdivideTool
            | InputAction::JoinBlocks
            | InputAction::SplitPlane => 27,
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
            InputAction::SetStandardView(_) | InputAction::RollView(_) => 4,
            InputAction::ToggleQuadView
            | InputAction::ToggleProjection
            | InputAction::ToggleRotationLock
            | InputAction::CycleOrbitMode => 5,
            InputAction::SetDisplayMode(_)
            | InputAction::ToggleInternalFaces
            | InputAction::ToggleDivisions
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
            InputAction::TogglePivotEditing | InputAction::FocusToolDialog => 17,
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
            InputAction::ExtrudeFaces => 21,
            InputAction::EditBlock => 22,
            InputAction::ToggleAutoJoin => 23,
            InputAction::ShowPreferences => 26,
            InputAction::SelectAll
            | InputAction::SelectNone
            | InputAction::InvertSelection
            | InputAction::MakeImpliedExplicit => 10,
            InputAction::SetSelectionFilter(_) => 11,
            InputAction::ToggleViewCube
            | InputAction::SetOrientationGizmo(_)
            | InputAction::SwapOverlaySides
            | InputAction::ToggleTransitions
            | InputAction::ToggleSideViewsFixed => 8,
        }
    }
}

/// The menus of the menu bar, in order; every entry names one of them. File:
/// files. Edit: how the program works (undo, history, settings), not the mesh. View: how the
/// model is shown. Mesh: one-shot actions on the mesh (Create, Extrude, the Edit and Assign
/// windows, Delete). Tools: modes that stay until left, in families (Selection, Transform).
pub const MENU_TITLES: [&str; 5] = ["File", "Edit", "View", "Mesh", "Tools"];

/// One menu item.
#[derive(Clone, Copy, Debug)]
pub struct MenuEntry {
    /// Action fired by the item (and by its keys).
    pub action: InputAction,
    /// Stable name of the action in settings files, such as `view.front`.
    pub id: &'static str,
    /// Menu path as `(menu, item)`.
    pub menu_path: (&'static str, &'static str),
    /// The submenu the item sits in, if any (Tools > Selection).
    pub submenu: Option<&'static str>,
    /// False for an action that only has keys and no menu item (`Esc` to leave a tool).
    pub is_listed: bool,
}

/// A menu entry.
const fn entry(
    action: InputAction,
    id: &'static str,
    menu: &'static str,
    item: &'static str,
) -> MenuEntry {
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
    menu: &'static str,
    item: &'static str,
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
    menu: &'static str,
    submenu: &'static str,
    item: &'static str,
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
        "File",
        "New blockMeshDict…",
    ),
    entry(
        InputAction::OpenDictionary,
        "file.open_dictionary",
        "File",
        "Open blockMeshDict…",
    ),
    entry(
        InputAction::OpenCase,
        "file.open_case",
        "File",
        "Open case folder…",
    ),
    entry(
        InputAction::ExportDictionary,
        "file.export",
        "File",
        "Export blockMeshDict…",
    ),
    entry(
        InputAction::CloseDictionary,
        "file.close",
        "File",
        "Close dictionary",
    ),
    entry(InputAction::Quit, "file.quit", "File", "Quit"),
    entry(InputAction::Undo, "edit.undo", "Edit", "Undo"),
    entry(InputAction::Redo, "edit.redo", "Edit", "Redo"),
    entry(
        InputAction::ShowHistory,
        "edit.history",
        "Edit",
        "History… (hold the undo key)",
    ),
    key_only_entry(
        InputAction::ToggleAutoJoin,
        "create.join_automatically",
        "Edit",
        "Close faces and blocks automatically",
    ),
    entry(
        InputAction::ShowPreferences,
        "edit.preferences",
        "Edit",
        "Preferences…",
    ),
    entry(
        InputAction::FitView,
        "view.fit",
        "View",
        "Fit highlight, or all",
    ),
    entry(InputAction::FitAll, "view.fit_all", "View", "Fit all"),
    entry(InputAction::ResetView, "view.home", "View", "Home view"),
    entry(InputAction::ZoomIn, "view.zoom_in", "View", "Zoom in"),
    entry(InputAction::ZoomOut, "view.zoom_out", "View", "Zoom out"),
    sub_entry(
        InputAction::SetStandardView(StandardView::Front),
        "view.front",
        "View",
        "Default camera angles",
        "Front",
    ),
    sub_entry(
        InputAction::SetStandardView(StandardView::Back),
        "view.back",
        "View",
        "Default camera angles",
        "Back",
    ),
    sub_entry(
        InputAction::SetStandardView(StandardView::Right),
        "view.right",
        "View",
        "Default camera angles",
        "Right",
    ),
    sub_entry(
        InputAction::SetStandardView(StandardView::Left),
        "view.left",
        "View",
        "Default camera angles",
        "Left",
    ),
    sub_entry(
        InputAction::SetStandardView(StandardView::Top),
        "view.top",
        "View",
        "Default camera angles",
        "Top",
    ),
    sub_entry(
        InputAction::SetStandardView(StandardView::Bottom),
        "view.bottom",
        "View",
        "Default camera angles",
        "Bottom",
    ),
    sub_entry(
        InputAction::RollView(RollDirection::Clockwise),
        "view.turn_clockwise",
        "View",
        "Default camera angles",
        "Turn 90° clockwise",
    ),
    sub_entry(
        InputAction::RollView(RollDirection::CounterClockwise),
        "view.turn_counter_clockwise",
        "View",
        "Default camera angles",
        "Turn 90° counter-clockwise",
    ),
    entry(
        InputAction::ToggleQuadView,
        "view.quad",
        "View",
        "Quad view (the pane under the cursor alone)",
    ),
    entry(
        InputAction::ToggleProjection,
        "view.orthographic",
        "View",
        "Orthographic",
    ),
    entry(
        InputAction::ToggleRotationLock,
        "view.lock_rotation",
        "View",
        "Lock rotation",
    ),
    key_only_entry(
        InputAction::CycleOrbitMode,
        "view.next_orbit_mode",
        "View",
        "Next orbit mode",
    ),
    entry(
        InputAction::SetDisplayMode(DisplayMode::Skeleton),
        "display.skeleton",
        "View",
        "Skeleton (points and lines)",
    ),
    entry(
        InputAction::SetDisplayMode(DisplayMode::Surface),
        "display.surface",
        "View",
        "Surface",
    ),
    entry(
        InputAction::SetDisplayMode(DisplayMode::XRay),
        "display.xray",
        "View",
        "X-ray",
    ),
    entry(
        InputAction::ToggleInternalFaces,
        "display.internal_faces",
        "View",
        "Internal faces in X-ray",
    ),
    entry(
        InputAction::ToggleDivisions,
        "display.divisions",
        "View",
        "Cell divisions",
    ),
    entry(
        InputAction::ToggleRegionColours,
        "display.colour_by_region",
        "View",
        "Colour by region",
    ),
    entry(
        InputAction::ToggleRelationMarks,
        "display.relation_marks",
        "View",
        "Relation marks",
    ),
    entry(
        InputAction::ToggleGeometry,
        "display.geometry",
        "View",
        "Geometry surfaces",
    ),
    entry(
        InputAction::ShowGeometry,
        "display.geometry_window",
        "View",
        "Geometry…",
    ),
    sub_entry(
        InputAction::SetSelectionFilter(SelectionFilter::Auto),
        "selection.filter_auto",
        "View",
        "View filters",
        "Filter: auto",
    ),
    sub_entry(
        InputAction::SetSelectionFilter(SelectionFilter::Only(ElementKind::Point)),
        "selection.filter_points",
        "View",
        "View filters",
        "Filter: points",
    ),
    sub_entry(
        InputAction::SetSelectionFilter(SelectionFilter::Only(ElementKind::Line)),
        "selection.filter_lines",
        "View",
        "View filters",
        "Filter: lines",
    ),
    sub_entry(
        InputAction::SetSelectionFilter(SelectionFilter::Only(ElementKind::Face)),
        "selection.filter_faces",
        "View",
        "View filters",
        "Filter: faces",
    ),
    sub_entry(
        InputAction::SetSelectionFilter(SelectionFilter::Only(ElementKind::Block)),
        "selection.filter_blocks",
        "View",
        "View filters",
        "Filter: blocks",
    ),
    entry(
        InputAction::ToggleReportsPanel,
        "window.reports",
        "View",
        "Reports panel",
    ),
    entry(
        InputAction::ToggleFullscreen,
        "window.fullscreen",
        "View",
        "Full screen",
    ),
    key_only_entry(
        InputAction::ToggleViewCube,
        "window.view_cube",
        "View",
        "View cube",
    ),
    key_only_entry(
        InputAction::SetOrientationGizmo(OrientationGizmo::Axes),
        "window.axes",
        "View",
        "3D view: axes",
    ),
    key_only_entry(
        InputAction::SetOrientationGizmo(OrientationGizmo::ViewBall),
        "window.view_ball",
        "View",
        "3D view: view ball",
    ),
    key_only_entry(
        InputAction::SwapOverlaySides,
        "window.controls_on_right",
        "View",
        "Controls on the right",
    ),
    key_only_entry(
        InputAction::ToggleTransitions,
        "window.transitions",
        "View",
        "Animated view changes",
    ),
    key_only_entry(
        InputAction::ToggleSideViewsFixed,
        "window.side_views_fixed",
        "View",
        "Side views shown alone stay fixed",
    ),
    sub_entry(
        InputAction::CreateVertex,
        "create.vertex",
        "Mesh",
        "Create",
        "Vertex",
    ),
    sub_entry(
        InputAction::CreateEdge,
        "create.edge",
        "Mesh",
        "Create",
        "Edge",
    ),
    sub_entry(
        InputAction::CreateFace,
        "create.face",
        "Mesh",
        "Create",
        "Face",
    ),
    sub_entry(
        InputAction::CreateBlock,
        "create.block",
        "Mesh",
        "Create",
        "Block",
    ),
    entry(
        InputAction::ExtrudeFaces,
        "create.extrude",
        "Mesh",
        "Extrude faces",
    ),
    entry(
        InputAction::EditElement,
        "mesh.edit_element",
        "Mesh",
        "Edit element…",
    ),
    entry(
        InputAction::EditBlock,
        "create.edit_block",
        "Mesh",
        "Edit block…",
    ),
    entry(
        InputAction::EditFace,
        "mesh.edit_face",
        "Mesh",
        "Edit face…",
    ),
    entry(
        InputAction::EditEdge,
        "mesh.edit_edge",
        "Mesh",
        "Edit edge…",
    ),
    sub_entry(
        InputAction::SetEdgeShape(EdgeShapeChoice::Straight),
        "mesh.edge_straight",
        "Mesh",
        "Edge shape",
        "Straight",
    ),
    sub_entry(
        InputAction::SetEdgeShape(EdgeShapeChoice::Arc),
        "mesh.edge_arc",
        "Mesh",
        "Edge shape",
        "Arc",
    ),
    sub_entry(
        InputAction::SetEdgeShape(EdgeShapeChoice::Spline),
        "mesh.edge_spline",
        "Mesh",
        "Edge shape",
        "Spline",
    ),
    sub_entry(
        InputAction::SetEdgeShape(EdgeShapeChoice::PolyLine),
        "mesh.edge_polyline",
        "Mesh",
        "Edge shape",
        "Poly-line",
    ),
    sub_entry(
        InputAction::SetEdgeShape(EdgeShapeChoice::BSpline),
        "mesh.edge_bspline",
        "Mesh",
        "Edge shape",
        "B-spline",
    ),
    sub_entry(
        InputAction::SetEdgeShape(EdgeShapeChoice::Project),
        "mesh.edge_project",
        "Mesh",
        "Edge shape",
        "Project onto geometry…",
    ),
    sub_entry(
        InputAction::CopyEdgeShape,
        "mesh.edge_copy_shape",
        "Mesh",
        "Edge shape",
        "Copy to the matching edges",
    ),
    sub_entry(
        InputAction::ShowRelations,
        "mesh.relations",
        "Mesh",
        "Relations",
        "Relations and locks…",
    ),
    sub_entry(
        InputAction::LockInPlace,
        "mesh.lock",
        "Mesh",
        "Relations",
        "Lock in place",
    ),
    sub_entry(
        InputAction::Unlock,
        "mesh.unlock",
        "Mesh",
        "Relations",
        "Unlock",
    ),
    entry(
        InputAction::ToggleAssignPatch,
        "mesh.assign_patch",
        "Mesh",
        "Assign patch…",
    ),
    entry(
        InputAction::ToggleAssignRegion,
        "mesh.assign_region",
        "Mesh",
        "Assign region…",
    ),
    entry(
        InputAction::EditNonConformalCouples,
        "mesh.non_conformal_couples",
        "Mesh",
        "Non-conformal couples…",
    ),
    key_only_entry(
        InputAction::AssignToTarget,
        "assign.assign",
        "Mesh",
        "Assign (in an Assign window)",
    ),
    key_only_entry(
        InputAction::UnassignSelection,
        "assign.unassign",
        "Mesh",
        "Unassign (in an Assign window)",
    ),
    key_only_entry(
        InputAction::NewTarget,
        "assign.new",
        "Mesh",
        "New patch or region (in an Assign window)",
    ),
    sub_entry(
        InputAction::Replicate(ReplicateKind::Mirror),
        "mesh.mirror",
        "Mesh",
        "Replicate",
        "Mirror…",
    ),
    sub_entry(
        InputAction::Replicate(ReplicateKind::Linear),
        "mesh.linear_pattern",
        "Mesh",
        "Replicate",
        "Linear…",
    ),
    sub_entry(
        InputAction::Replicate(ReplicateKind::Polar),
        "mesh.polar_pattern",
        "Mesh",
        "Replicate",
        "Polar…",
    ),
    entry(
        InputAction::MergePoints,
        "mesh.merge_points",
        "Mesh",
        "Merge points…",
    ),
    entry(
        InputAction::ToggleSubdivideTool,
        "mesh.subdivide",
        "Mesh",
        "Subdivide (ring cut)",
    ),
    entry(
        InputAction::JoinBlocks,
        "mesh.join_blocks",
        "Mesh",
        "Join blocks",
    ),
    entry(
        InputAction::SplitPlane,
        "mesh.split",
        "Mesh",
        "Split (interface)…",
    ),
    entry(
        InputAction::InsertTemplate,
        "mesh.templates",
        "Mesh",
        "Templates…",
    ),
    entry(
        InputAction::ReorderVertices,
        "mesh.reorder_vertices",
        "Mesh",
        "Reorder vertices",
    ),
    entry(
        InputAction::ReorderVerticesAdvanced,
        "mesh.reorder_vertices_advanced",
        "Mesh",
        "Reorder vertices (advanced)…",
    ),
    entry(
        InputAction::DeleteSelection,
        "edit.delete",
        "Mesh",
        "Delete",
    ),
    sub_entry(
        InputAction::ToggleBoxTool(BoxMode::Replace),
        "tool.box",
        "Tools",
        "Selection",
        "Box select",
    ),
    sub_entry(
        InputAction::ToggleBoxTool(BoxMode::Toggle),
        "tool.box_toggle",
        "Tools",
        "Selection",
        "Box select, toggling",
    ),
    sub_entry(
        InputAction::ToggleLassoTool,
        "tool.lasso",
        "Tools",
        "Selection",
        "Lasso select (later)",
    ),
    key_only_entry(
        InputAction::LeaveTool,
        "tool.select",
        "Tools",
        "Leave the tool",
    ),
    sub_entry(
        InputAction::ToggleMoveTool,
        "transform.move",
        "Tools",
        "Transform",
        "Move",
    ),
    sub_entry(
        InputAction::ToggleRotateTool,
        "transform.rotate",
        "Tools",
        "Transform",
        "Rotate",
    ),
    sub_entry(
        InputAction::ToggleScaleTool,
        "transform.scale",
        "Tools",
        "Transform",
        "Scale",
    ),
    sub_entry(
        InputAction::LockAxis(Axis::X),
        "transform.lock_x",
        "Tools",
        "Transform",
        "Lock to X axis",
    ),
    sub_entry(
        InputAction::LockAxis(Axis::Y),
        "transform.lock_y",
        "Tools",
        "Transform",
        "Lock to Y axis",
    ),
    sub_entry(
        InputAction::LockAxis(Axis::Z),
        "transform.lock_z",
        "Tools",
        "Transform",
        "Lock to Z axis",
    ),
    sub_entry(
        InputAction::LockPlane(Axis::X),
        "transform.lock_yz",
        "Tools",
        "Transform",
        "Lock to YZ plane",
    ),
    sub_entry(
        InputAction::LockPlane(Axis::Y),
        "transform.lock_xz",
        "Tools",
        "Transform",
        "Lock to XZ plane",
    ),
    sub_entry(
        InputAction::LockPlane(Axis::Z),
        "transform.lock_xy",
        "Tools",
        "Transform",
        "Lock to XY plane",
    ),
    sub_entry(
        InputAction::TogglePivotEditing,
        "transform.edit_pivot",
        "Tools",
        "Transform",
        "Edit pivot",
    ),
    sub_entry(
        InputAction::FocusToolDialog,
        "transform.dialog",
        "Tools",
        "Transform",
        "Tool dialog",
    ),
    sub_entry(
        InputAction::SelectAll,
        "selection.all",
        "Tools",
        "Selection",
        "Select all",
    ),
    sub_entry(
        InputAction::SelectNone,
        "selection.none",
        "Tools",
        "Selection",
        "Select none",
    ),
    sub_entry(
        InputAction::InvertSelection,
        "selection.invert",
        "Tools",
        "Selection",
        "Invert selection",
    ),
    sub_entry(
        InputAction::MakeImpliedExplicit,
        "selection.make_explicit",
        "Tools",
        "Selection",
        "Make implied explicit",
    ),
];

impl InputAction {
    /// The action's menu entry.
    fn menu_entry(self) -> &'static MenuEntry {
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
        self.menu_entry().menu_path.1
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
}
