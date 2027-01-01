//! The actions and the menu entries they appear under. The menu bar is generated from
//! [`MENU_ENTRIES`], so every action has an entry (a few have keys only); which key triggers it is up to the
//! active keymap ([`crate::input::keymap`]).

mod entries;
mod menu_entry;

pub use self::entries::MENU_ENTRIES;
pub use self::menu_entry::{MENU_TITLES, MenuEntry};
use crate::editing::Axis;
use crate::selection::{BoxMode, SelectionFilter};
use crate::viewport::camera::{RollDirection, StandardView};
use crate::viewport::gizmos::OrientationGizmo;
use crate::viewport::scene::DisplayMode;
use text_src::labels;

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

impl ReplicateKind {
    /// Its name.
    pub fn label(self) -> &'static str {
        text_src::label(match self {
            ReplicateKind::Mirror => labels::tools::MIRROR,
            ReplicateKind::Linear => labels::tools::LINEAR,
            ReplicateKind::Polar => labels::tools::POLAR,
        })
    }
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
    /// Read a surface or STEP file and add it to the dictionary's geometry.
    ImportGeometry,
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
    /// Open or close the Mesh quality dialog.
    MeshQuality,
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
            InputAction::ImportGeometry | InputAction::ExportDictionary => 1,
            InputAction::CloseDictionary | InputAction::Quit => 2,
            InputAction::Undo | InputAction::Redo => 12,
            InputAction::ShowHistory => 13,
            InputAction::DeleteSelection => 24,
            InputAction::MeshQuality => 25,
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
    use text_src::LabelId;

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
