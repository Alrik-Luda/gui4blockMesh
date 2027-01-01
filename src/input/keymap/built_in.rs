//! The keymap presets shipped with the program.
//!
//! The gui4blockMesh preset is complete; the other presets list only the actions they bind
//! differently, and take everything else from it. Modifier convention of the gui4blockMesh
//! keys: `Ctrl` for program and file commands, `Alt`
//! for the view family (views, lock rotation `Alt+L`, next orbit mode `Alt+Shift+L`) and for
//! creating geometry (`Alt+V`, `Alt+E`, `Alt+F`, `Alt+B`: vertex, edge, face, block), plain
//! keys for frequent editing actions (`M` move, `P` patch tool, `E` extrude), and `Shift` in
//! front of any of them for a variant of the same action: the opposite side (`Alt+1` front,
//! `Shift+Alt+1` back), more (`F` fits the highlight, `Shift+F` everything) or finer
//! (`Shift` with a drag or the wheel). Plain `1`–`4` and `0` are the selection filters
//! (points, lines, faces, blocks, auto). The function keys:
//! `F2` edits the selected element, `F3` colours by region or by patch, `F4` to `F8` are
//! the display row (cell divisions, the three display modes, internal faces), `F9` the
//! reports panel, `F11` full screen, `F1` help on what is under the pointer; `F10` and `F12` left free.

use super::KeyChord;
use crate::editing::Axis;
use crate::input::shortcuts::{InputAction, WorkPlaneChoice};
use crate::selection::{BoxMode, ElementKind, SelectionFilter};
use crate::viewport::camera::{RollDirection, StandardView};
use crate::viewport::gizmos::OrientationGizmo;
use crate::viewport::scene::DisplayMode;

use egui::Key;

/// No modifier.
const NONE: egui::Modifiers = egui::Modifiers::NONE;
/// `Shift`.
const SHIFT: egui::Modifiers = egui::Modifiers::SHIFT;
/// `Alt`.
const ALT: egui::Modifiers = egui::Modifiers::ALT;
/// `Alt+Shift`.
const ALT_SHIFT: egui::Modifiers = egui::Modifiers::ALT.plus(egui::Modifiers::SHIFT);
/// `Ctrl` (`Cmd` on macOS).
const COMMAND: egui::Modifiers = egui::Modifiers::COMMAND;
/// `Ctrl+Shift` (`Cmd+Shift` on macOS).
const COMMAND_SHIFT: egui::Modifiers = egui::Modifiers::COMMAND.plus(egui::Modifiers::SHIFT);
/// `Ctrl+Alt` (`Cmd+Alt` on macOS).
const COMMAND_ALT: egui::Modifiers = egui::Modifiers::COMMAND.plus(egui::Modifiers::ALT);

/// Shorthand for a chord in the tables below.
const fn chord(modifiers: egui::Modifiers, key: Key) -> KeyChord {
    KeyChord { key, modifiers }
}

/// One row of a preset table: an action and its keys; the first key is the one the menus
/// show.
pub type PresetRow = (InputAction, &'static [KeyChord]);

/// The gui4blockMesh keys, for every action (an empty list for actions without a key).
pub const GUI4BLOCKMESH_KEYS: &[PresetRow] = &[
    (InputAction::NewDictionary, &[chord(COMMAND, Key::N)]),
    (InputAction::OpenDictionary, &[chord(COMMAND, Key::O)]),
    (InputAction::OpenCase, &[chord(COMMAND_SHIFT, Key::O)]),
    (InputAction::ImportGeometry, &[]),
    (InputAction::ExportDictionary, &[chord(COMMAND, Key::E)]),
    (InputAction::CloseDictionary, &[chord(COMMAND, Key::W)]),
    (InputAction::Quit, &[chord(COMMAND, Key::Q)]),
    (InputAction::Undo, &[chord(COMMAND, Key::Z)]),
    // `Ctrl+Y` too, as many Windows programs redo with it.
    (
        InputAction::Redo,
        &[chord(COMMAND_SHIFT, Key::Z), chord(COMMAND, Key::Y)],
    ),
    (InputAction::ShowHistory, &[]),
    (
        InputAction::DeleteSelection,
        &[chord(NONE, Key::Delete), chord(NONE, Key::Backspace)],
    ),
    (InputAction::FitView, &[chord(NONE, Key::F)]),
    (InputAction::FitAll, &[chord(SHIFT, Key::F)]),
    (InputAction::ResetView, &[chord(NONE, Key::H)]),
    // `=` too, so zooming in needs no `Shift` on keyboards where `+` does.
    (
        InputAction::ZoomIn,
        &[chord(NONE, Key::Plus), chord(NONE, Key::Equals)],
    ),
    (InputAction::ZoomOut, &[chord(NONE, Key::Minus)]),
    (
        InputAction::SetStandardView(StandardView::Front),
        &[chord(ALT, Key::Num1)],
    ),
    (
        InputAction::SetStandardView(StandardView::Back),
        &[chord(ALT_SHIFT, Key::Num1)],
    ),
    (
        InputAction::SetStandardView(StandardView::Right),
        &[chord(ALT, Key::Num2)],
    ),
    (
        InputAction::SetStandardView(StandardView::Left),
        &[chord(ALT_SHIFT, Key::Num2)],
    ),
    (
        InputAction::SetStandardView(StandardView::Top),
        &[chord(ALT, Key::Num3)],
    ),
    (
        InputAction::SetStandardView(StandardView::Bottom),
        &[chord(ALT_SHIFT, Key::Num3)],
    ),
    (InputAction::RollView(RollDirection::Clockwise), &[]),
    (InputAction::RollView(RollDirection::CounterClockwise), &[]),
    (InputAction::ToggleQuadView, &[chord(NONE, Key::Space)]),
    (InputAction::ToggleProjection, &[chord(NONE, Key::O)]),
    (InputAction::ToggleRotationLock, &[chord(ALT, Key::L)]),
    (InputAction::CycleOrbitMode, &[chord(ALT_SHIFT, Key::L)]),
    (
        InputAction::SetDisplayMode(DisplayMode::Skeleton),
        &[chord(NONE, Key::F5)],
    ),
    (
        InputAction::SetDisplayMode(DisplayMode::Surface),
        &[chord(NONE, Key::F6)],
    ),
    (
        InputAction::SetDisplayMode(DisplayMode::XRay),
        &[chord(NONE, Key::F7)],
    ),
    (InputAction::ToggleInternalFaces, &[chord(NONE, Key::F8)]),
    (InputAction::ToggleDivisions, &[chord(NONE, Key::F4)]),
    (InputAction::ToggleOrigin, &[]),
    (InputAction::ToggleWorldAxes, &[]),
    (InputAction::SetWorkPlane(WorkPlaneChoice::Off), &[]),
    (InputAction::SetWorkPlane(WorkPlaneChoice::World(2)), &[]),
    (InputAction::SetWorkPlane(WorkPlaneChoice::World(0)), &[]),
    (InputAction::SetWorkPlane(WorkPlaneChoice::World(1)), &[]),
    (InputAction::SetWorkPlane(WorkPlaneChoice::PickedPlane), &[]),
    (InputAction::ToggleRegionColours, &[chord(NONE, Key::F3)]),
    (InputAction::ToggleGeometry, &[chord(ALT, Key::G)]),
    (InputAction::ShowGeometry, &[]),
    (InputAction::ToggleReportsPanel, &[chord(NONE, Key::F9)]),
    (InputAction::ToggleFullscreen, &[chord(NONE, Key::F11)]),
    (
        InputAction::ToggleBoxTool(BoxMode::Replace),
        &[chord(NONE, Key::B)],
    ),
    (
        InputAction::ToggleBoxTool(BoxMode::Toggle),
        &[chord(SHIFT, Key::B)],
    ),
    (InputAction::LeaveTool, &[chord(NONE, Key::Escape)]),
    (InputAction::ToggleLassoTool, &[]),
    (InputAction::ToggleMoveTool, &[chord(NONE, Key::M)]),
    (InputAction::ToggleRotateTool, &[chord(NONE, Key::R)]),
    (InputAction::ToggleScaleTool, &[chord(NONE, Key::S)]),
    // The transform keys below act only inside a transform tool; none of
    // them is a program-wide key.
    (InputAction::LockAxis(Axis::X), &[chord(NONE, Key::X)]),
    (InputAction::LockAxis(Axis::Y), &[chord(NONE, Key::Y)]),
    (InputAction::LockAxis(Axis::Z), &[chord(NONE, Key::Z)]),
    (InputAction::LockPlane(Axis::X), &[chord(SHIFT, Key::X)]),
    (InputAction::LockPlane(Axis::Y), &[chord(SHIFT, Key::Y)]),
    (InputAction::LockPlane(Axis::Z), &[chord(SHIFT, Key::Z)]),
    (InputAction::TogglePivotEditing, &[chord(NONE, Key::P)]),
    (InputAction::ToggleLocalFrame, &[chord(NONE, Key::L)]),
    (InputAction::FocusToolDialog, &[chord(NONE, Key::Tab)]),
    // `P` is the patch tool everywhere, and the pivot inside the transform tools while
    // something is selected.
    (InputAction::ToggleAssignPatch, &[chord(NONE, Key::P)]),
    (InputAction::ToggleAssignRegion, &[chord(SHIFT, Key::P)]),
    (InputAction::AssignToTarget, &[chord(NONE, Key::Enter)]),
    (InputAction::UnassignSelection, &[chord(NONE, Key::U)]),
    (InputAction::NewTarget, &[chord(NONE, Key::N)]),
    (InputAction::EditElement, &[chord(NONE, Key::F2)]),
    (InputAction::CreateVertex, &[chord(ALT, Key::V)]),
    (InputAction::CreateEdge, &[chord(ALT, Key::E)]),
    (InputAction::CreateFace, &[chord(ALT, Key::F)]),
    (InputAction::CreateBlock, &[chord(ALT, Key::B)]),
    (InputAction::ExtrudeFaces, &[chord(NONE, Key::E)]),
    (InputAction::RevolveFaces, &[chord(SHIFT, Key::E)]),
    (InputAction::ReferenceGeometry, &[]),
    (InputAction::Variables, &[]),
    (InputAction::MeshQuality, &[]),
    (InputAction::LookAtWorkPlane, &[]),
    (InputAction::SnapToPlane, &[]),
    (InputAction::LockToPlane, &[]),
    (InputAction::EditBlock, &[]),
    (InputAction::EditEdge, &[]),
    (InputAction::EditFace, &[]),
    (InputAction::ToggleAutoJoin, &[]),
    (
        InputAction::Replicate(crate::input::shortcuts::ReplicateKind::Mirror),
        &[],
    ),
    (
        InputAction::Replicate(crate::input::shortcuts::ReplicateKind::Linear),
        &[],
    ),
    (
        InputAction::Replicate(crate::input::shortcuts::ReplicateKind::Polar),
        &[],
    ),
    (InputAction::MergePoints, &[]),
    (InputAction::ToggleSubdivideTool, &[chord(COMMAND, Key::R)]),
    (InputAction::JoinBlocks, &[chord(COMMAND, Key::J)]),
    (InputAction::SplitPlane, &[]),
    (InputAction::InsertTemplate, &[]),
    (InputAction::ReorderVertices, &[]),
    (InputAction::ReorderVerticesAdvanced, &[]),
    (InputAction::EditNonConformalCouples, &[]),
    (
        InputAction::SetEdgeShape(crate::input::shortcuts::EdgeShapeChoice::Straight),
        &[],
    ),
    (
        InputAction::SetEdgeShape(crate::input::shortcuts::EdgeShapeChoice::Arc),
        &[],
    ),
    (
        InputAction::SetEdgeShape(crate::input::shortcuts::EdgeShapeChoice::Spline),
        &[],
    ),
    (
        InputAction::SetEdgeShape(crate::input::shortcuts::EdgeShapeChoice::PolyLine),
        &[],
    ),
    (
        InputAction::SetEdgeShape(crate::input::shortcuts::EdgeShapeChoice::BSpline),
        &[],
    ),
    (
        InputAction::SetEdgeShape(crate::input::shortcuts::EdgeShapeChoice::Project),
        &[],
    ),
    (InputAction::CopyEdgeShape, &[]),
    (InputAction::ShowRelations, &[]),
    (InputAction::LockInPlace, &[]),
    (InputAction::Unlock, &[]),
    (InputAction::ToggleRelationMarks, &[]),
    (InputAction::ShowPreferences, &[chord(COMMAND, Key::Comma)]),
    (InputAction::SelectAll, &[chord(NONE, Key::A)]),
    (InputAction::SelectNone, &[chord(SHIFT, Key::A)]),
    (InputAction::InvertSelection, &[chord(NONE, Key::I)]),
    (InputAction::MakeImpliedExplicit, &[chord(SHIFT, Key::I)]),
    (InputAction::ShowHelp, &[chord(NONE, Key::F1)]),
    (InputAction::ShowHelpContents, &[]),
    (
        InputAction::SetSelectionFilter(SelectionFilter::Auto),
        &[chord(NONE, Key::Num0)],
    ),
    (
        InputAction::SetSelectionFilter(SelectionFilter::Only(ElementKind::Point)),
        &[chord(NONE, Key::Num1)],
    ),
    (
        InputAction::SetSelectionFilter(SelectionFilter::Only(ElementKind::Line)),
        &[chord(NONE, Key::Num2)],
    ),
    (
        InputAction::SetSelectionFilter(SelectionFilter::Only(ElementKind::Face)),
        &[chord(NONE, Key::Num3)],
    ),
    (
        InputAction::SetSelectionFilter(SelectionFilter::Only(ElementKind::Block)),
        &[chord(NONE, Key::Num4)],
    ),
    (InputAction::ToggleViewCube, &[]),
    (InputAction::ToggleSidePanel, &[]),
    (
        InputAction::SetOrientationGizmo(OrientationGizmo::Axes),
        &[],
    ),
    (
        InputAction::SetOrientationGizmo(OrientationGizmo::ViewBall),
        &[],
    ),
    (InputAction::SwapOverlaySides, &[]),
    (InputAction::ToggleTransitions, &[]),
    (InputAction::ToggleSideViewsFixed, &[]),
];

/// Where Blender differs: its numpad view keys (1 front, 3 right, 7 top, `Ctrl` for the
/// opposite side, 5 for orthographic, `.` for the selection) on the number row with `Alt`,
/// because egui cannot tell the numpad from the number row, `Home` for everything, and
/// `Ctrl+Alt+Q` for the quad view, `Alt+A` to select none and `Ctrl+I` to invert.
pub const BLENDER_CHANGES: &[PresetRow] = &[
    (InputAction::FitView, &[chord(ALT, Key::Period)]),
    (InputAction::FitAll, &[chord(NONE, Key::Home)]),
    (
        InputAction::SetStandardView(StandardView::Front),
        &[chord(ALT, Key::Num1)],
    ),
    (
        InputAction::SetStandardView(StandardView::Back),
        &[chord(COMMAND_ALT, Key::Num1)],
    ),
    (
        InputAction::SetStandardView(StandardView::Right),
        &[chord(ALT, Key::Num3)],
    ),
    (
        InputAction::SetStandardView(StandardView::Left),
        &[chord(COMMAND_ALT, Key::Num3)],
    ),
    (
        InputAction::SetStandardView(StandardView::Top),
        &[chord(ALT, Key::Num7)],
    ),
    (
        InputAction::SetStandardView(StandardView::Bottom),
        &[chord(COMMAND_ALT, Key::Num7)],
    ),
    (InputAction::ToggleProjection, &[chord(ALT, Key::Num5)]),
    (InputAction::ToggleQuadView, &[chord(COMMAND_ALT, Key::Q)]),
    (InputAction::SelectNone, &[chord(ALT, Key::A)]),
    (InputAction::InvertSelection, &[chord(COMMAND, Key::I)]),
];

/// Where ParaView differs: nowhere yet. ParaView has no default keys for its camera and view
/// commands (they are toolbar buttons), so it takes the gui4blockMesh keys; its own keys
/// (`Ctrl+Space` for quick launch) join here when the matching actions exist. Its mouse
/// scheme is the navigation preset of the same name.
pub const PARAVIEW_CHANGES: &[PresetRow] = &[];
