# Reference

_Generated for gui4blockMesh 0.4.1_

<!-- Generated from the help texts by a test (src/user_docs.rs); do not edit by hand.
Rewrite with `GUI4BLOCKMESH_UPDATE_DOCS=1 cargo test -p gui4blockmesh user_docs`. -->

The full text of every window and command, as the Help window shows it, in the order of [Tools](tools.md).

## Files and history

<a id="welcome-window"></a>
### Welcome screen

_The start screen: start a new mesh, open one, or begin from a template_

The start screen appears while no dictionary is open. Start a new, empty [blockMeshDict](glossary.md#glossary-blockmeshdict) or one from a [template](glossary.md#glossary-template), written where you choose; open a blockMeshDict file; or open a case folder and let its dictionaries be found. Below are the dictionaries you opened recently; click one to open it again, or remove it from the list.

A dictionary opened from a case shows the case's [geometry](glossary.md#glossary-geometry), and the export writes back into it. Reading a mesh from `constant/polyMesh` is planned.

<a id="file_dialog-window"></a>
### File dialog

_Choose a file or a folder_

The file dialog chooses a file or a folder: type or edit the folder at the top, or go up with the parent folder button; click a folder in the list to go into it, or a file to take its name; when writing, type the file name at the bottom.

<a id="file_dialog-case_choice_window"></a>
### Which dictionary?

_The case has more than one blockMeshDict: choose the one to open_

A case can hold more than one blockMeshDict: `system/blockMeshDict`, one per [mesh region](glossary.md#glossary-mesh_region) in `system/<region>/`, or an older one in `constant/polyMesh/`. This window lists those found in the case folder; choose the one to open. gui4blockMesh works on one dictionary at a time.

<a id="export-window"></a>
### Export

_Check what will be written, then write the blockMeshDict_

The export dialog shows what will be written before it is: the target file, the result of the checks, and what else happens. Open it with [Export blockMeshDict…](#command-file-export) (`Ctrl+E`).

If the checks found errors, blockMesh will probably stop on them; they are listed in the reports panel, and the file can be written anyway. A file that is replaced is kept as a backup beside it. Edges and faces that belong to no block can be kept as comments or left out. The model's [variables](#variables-window) are written at the top of the dictionary and used where they give a coordinate or a cell count; "Write numbers only" works every expression out instead and writes no variables, for this export; which of the two the dialog starts with is set in the Preferences, page General. What the original computed with `#include` or `#eval` is written as plain numbers; the original stays in the backup. The dictionary of [non-conformal couples](#couples-window) is written beside the blockMeshDict when there are couples.

"Choose another file" writes somewhere else. The [steps](#step_tree-window) the mesh was made with, [relations](glossary.md#glossary-relation) and locks are written into the dictionary as comments, which blockMesh ignores and gui4blockMesh reads back.

<a id="recovery-window"></a>
### Recovering unexported work

_Unexported work on this dictionary was autosaved: restore it, or discard it_

While a dictionary has changes that are not exported, gui4blockMesh autosaves them, every few minutes as set in the [Preferences](#preferences-window), and once more when you close the dictionary, open another or quit. This dialog appears when you open a dictionary that has such work waiting.

**Restore it** puts the autosaved work in place of what was read from the file. It counts as unexported, so export it to write it to the file. **Discard it** removes the autosave and keeps what the file holds.

If the file has changed outside gui4blockMesh since the work began, the dialog says so. Restoring then brings back the work as it was in gui4blockMesh, and the next export replaces the file, which is kept as a backup.

The autosave is removed after every export, and when you close with nothing unexported.

<a id="history-window"></a>
### History

_Every kept step: click one to go back or forward to it_

The History window lists every kept step, from the oldest kept state on, and marks the step you are at. Click a step to go back or forward to it in one go. Open it with [History… (hold the undo key)](#command-edit-history), or by holding the key of [Undo](#command-edit-undo) (`Ctrl+Z`) or [Redo](#command-edit-redo) (`Ctrl+Shift+Z`).

Edits of the mesh and changes of the selection share one history. A run of selection changes with no edit between them counts as one step, so undoing brings back the selection from before the last change, and the next undo the one from before the run. How many steps are kept is set in the [Preferences](#preferences-window); the oldest are forgotten.

<a id="step_tree-window"></a>
### Steps

_The steps the mesh was made with, and which builds on which_

Every step has a row, the oldest on top. A line leads from a step to those that use what it made; a step that uses nothing starts a branch of its own. Rest the pointer on a step to see what it does, and click it to open it with its values. A full dot is a step that is carried out, an empty one a step that is not.

Right-click a step to suppress it: it is not carried out, and neither are the steps that cannot do without what it made. All others stay: where a step does the same to several elements, one that is left is enough. What each tool needs is said with it in this Help. Unsuppress it, and they come back by themselves. Hide takes what a step made out of the view only; it stays in the mesh, but cannot be picked.

*Tree* and *List* at the top show the same steps in two ways: with the lines, or one below the other with what each one does beside its name.

What was in the file when you opened it stands first: a step for every vertex, block, curved edge, patch and relation, folded away by kind, with the numbers the dictionary gives them. Click a kind to unfold it. You can change and suppress these steps like your own: suppress a block to see the mesh without it, or type another place for a vertex.

Moving, turning or scaling the same elements again goes on with the same step, until another step uses them: a point moved four times to where it belongs is one move, and the tool's fields show the total. A click on such a step takes its tool up again. A deletion is a step as well, so suppressing it brings back what it took.

Pattern, Revolve, Subdivide, Split, Join and Merge are set up in their own windows; once applied, their values are in the step. If an earlier step cuts up what a later one was given, the later one works on all the pieces; if it joins or merges it, on what became of it.

The shape of an edge, [cells](glossary.md#glossary-cell_count) and gradings, and the length of a block are steps too. Setting the same thing on the same element again goes on with the same step. A shape goes along if an earlier step moves, turns or stretches its edge. If an earlier step cuts the edge or the block, a straight or projected shape goes to all pieces; curves, cells, gradings and lengths are not carried out, as they were meant for the whole.

Patches, regions, references and templates are steps as well. A reference plane or axis follows the elements it was made from, and what was snapped to it or patterned about it follows it. If you change the name of a patch or a reference in its step, the later steps go on with the new name. A template can be given other sizes; what was built on it stays.

Relations, locks, anchors and non-conformal couples are steps too. A relation goes on acting on the steps after it: suppress it, and they stay, but what followed it no longer moves along. Its value, its roles and the way it holds can be changed in its step. If an edit ends a relation, because it no longer fits or because you have relations in the way broken, a step "Remove relation" stands before the edit; suppress both to have it back. What is deleted takes its relations along without a step of its own.

[Variables](#variables-window) are no steps: there is one table for the whole mesh. A new value carries all steps out again, and a new name goes into every step that uses it. A variable that a step uses, even a suppressed one, cannot be removed. A step that cannot be done with the new value is not carried out until another value fits.

An export keeps the steps in the dictionary as comments, so they are there again when the file is opened, suppressed ones too. If the file was changed outside the program meanwhile, the steps follow it as far as they can: moved points become a step "Changed outside" at the end, what was added becomes steps that create it, other cells, gradings, edge shapes, patches, regions, relations, locks and couples become steps that set them, and steps whose elements are gone are suppressed.

<a id="step_tree-step"></a>
### The dialog of a step

_The values of this step; a new one carries it and the steps after it out again_

A value applies as soon as you leave its field, each as a step of its own to undo; the shape of an edge, a grading, a couple and a patch's name, type and groups wait for Apply. Points marked *picked* belong to an earlier step: change them there. Coordinates and [cells](glossary.md#glossary-cell_count) take [variables](#variables-window) and expressions and follow them.

A move goes *by* a distance or *to* a place along each axis; a point snapped onto another one goes *onto* it, wherever that is by then. A turn or a scale works about the middle of the picks, wherever that is by then, or about the pivot you placed; placed on a point, the pivot follows that point.

<a id="command-file-new_dictionary"></a>
### New blockMeshDict…

_Start an empty blockMeshDict and choose where it will be written_ \
Menu: File > New blockMeshDict… · Keys: `Ctrl+N`

Starts a new, empty [blockMeshDict](glossary.md#glossary-blockmeshdict). Choose where it will be written first; then build the mesh with the Create commands, or add a [template](#templates-window).

<a id="command-file-open_dictionary"></a>
### Open blockMeshDict…

_Open a blockMeshDict file_ \
Menu: File > Open blockMeshDict… · Keys: `Ctrl+O`

Opens a blockMeshDict file: from `system/`, `system/<region>/`, `constant/polyMesh/`, or a file meant for `blockMesh -dict`. Problems found while reading are listed in the reports panel.

<a id="command-file-open_case"></a>
### Open case folder…

_Open the blockMeshDict of an OpenFOAM case folder_ \
Menu: File > Open case folder… · Keys: `Ctrl+Shift+O`

Opens a case folder and finds its blockMeshDict. When there is more than one, the [case choice window](#file_dialog-case_choice_window) asks which to open.

<a id="command-file-import_geometry"></a>
### Import geometry…

_Read a STEP, STL or OBJ file and add it to the geometry_ \
Menu: File > Import geometry…

Asks for a STEP, STL or OBJ file and opens [Import geometry](#geometry-import_window), which adds it to the dictionary's [geometry](glossary.md#glossary-geometry), to project edges onto and to snap to.

<a id="command-file-export"></a>
### Export blockMeshDict…

_Check the mesh and write it as a blockMeshDict_ \
Menu: File > Export blockMeshDict… · Keys: `Ctrl+E`

Checks the mesh and opens the [export dialog](#export-window), which shows what will be written, and where, before it writes the blockMeshDict.

<a id="command-file-close"></a>
### Close dictionary

_Close the dictionary and go back to the start screen_ \
Menu: File > Close dictionary · Keys: `Ctrl+W`

Closes the open dictionary and goes back to the start screen. Changes that have not been exported are autosaved first, and offered back in the [recovery dialog](#recovery-window) when you open the dictionary again. A `*` in the window's title shows that there are such changes.

<a id="command-file-quit"></a>
### Quit

_Close gui4blockMesh_ \
Menu: File > Quit · Keys: `Ctrl+Q`

Closes gui4blockMesh. As with [Close dictionary](#command-file-close) (`Ctrl+W`), changes that have not been exported are autosaved first and offered back the next time the dictionary opens.

<a id="command-edit-undo"></a>
### Undo

_Take back the last edit, or the last change to the selection_ \
Menu: Edit > Undo · Keys: `Ctrl+Z`

Takes back the last edit, or the last change of the selection. Selection changes with no edit between them count as one step. Holding the key opens the [History window](#history-window) instead. On a large mesh, an undo can take a moment; a banner then shows the step being processed.

<a id="command-edit-redo"></a>
### Redo

_Do again what was last taken back_ \
Menu: Edit > Redo · Keys: `Ctrl+Shift+Z`, `Ctrl+Y`

Does again the last step that was taken back. Holding the key opens the [History window](#history-window).

<a id="command-edit-history"></a>
### History… (hold the undo key)

_Show every kept step, to go back or forward to any of them_ \
Menu: Edit > History… (hold the undo key)

Opens the [History window](#history-window), to go back or forward to any kept step in one go.

## The view

<a id="viewport-window"></a>
### Viewport

_The mesh in 3D: point at it, click to pick, drag to move the view_

The viewport shows the mesh in 3D. Point at an element to see what it is, click to pick it, and drag to move the view or, with a transform tool on, the selection.

**Picking.** A click picks what is under the pointer, and a click on empty space lets go of everything. Hold Shift while clicking to add an element or take it out again. Right-click an edge for its menu: its shape, giving the shape to the matching edges, the [edge editor](#edit_edge-window), and relations and locks. Right-click a face for the face's commands (Edit face, Extrude faces, Assign patch) and, below them, the commands of the block it belongs to: Edit block, Assign region, the mirror, linear and polar copies, locks, relations, and Delete. A block command picks the block first. With the block filter (`4`) a right-click on a block opens the block commands alone. Right-click the axes in the corner of the view to choose which axis points up.

**Moving the view.** With the shipped mouse layout, a right drag orbits around the point under the pointer, a middle drag pans, and the wheel zooms toward the pointer; hold Shift to make orbiting and panning finer and to fly along the view with the wheel. The left button belongs to the active tool. Layouts like Blender's and ParaView's can be chosen in the [Preferences](#preferences-window).

**Cameras.** [Fit highlight, or all](#command-view-fit) (`F`) fits the selection, [Fit all](#command-view-fit_all) (`Shift+F`) the whole mesh, and [Home view](#command-view-home) (`H`) goes back to the home view. The standard views, such as [Front](#command-view-front) (`Alt+1`) and [Top](#command-view-top) (`Alt+3`), look along the axes. [Quad view (the pane under the cursor alone)](#command-view-quad) (`Space`) shows top, front, right and 3D side by side, like a technical drawing; each pane has its own camera, and the side panes only pan and zoom.

**What is drawn.** [Skeleton (points and lines)](#command-display-skeleton) (`F5`) shows points and lines, [Surface](#command-display-surface) (`F6`) the outer faces in their patch colours, and [X-ray](#command-display-xray) (`F7`) everything see-through. [Cell divisions](#command-display-divisions) (`F4`) draws the cells blockMesh will make on the block faces, with their grading, as a grid. The view cube or view ball in the corner shows which way you are looking; click it to look from a side, edge or corner.

Where several elements lie exactly on top of each other, a small ring marks the [stack](glossary.md#glossary-stack); rest the pointer on it to choose one.

<a id="view_gizmos-pane_view"></a>
### Views of the side panes

_Right-click to choose what this pane shows: a standard view, the work plane or a reference plane_

In the quad view (the space bar), each side pane shows one view, Top, Front and Right to start with. Right-click the name at the pane's top to choose another for it: one of the six standard views, the work plane (while one is set) or any reference plane, looked at straight on, orthographic, with the plane's axes right and up; Default gives the pane its first view back. The pane fits the model in its new view. A plane view follows its plane when the plane moves or turns; if the plane is deleted (or the work plane switched off), the pane goes back to its default view. Going back to the quad view turns every side pane to its own view again.

<a id="legend-window"></a>
### Legend

_What the colours and marks in the view stand for_

The legend lists the [patches](glossary.md#glossary-patch) with the colours of their faces, and the [regions](glossary.md#glossary-cell_zone) when the view colours by region. Patches in a group are listed under it.

Click a row to select its faces or blocks; hold Shift to add them, or take them out again. Right-click a patch row to edit the patch in the [patch editor](#patch_editor-window), put it into a group, start a new group, or delete it. The [default patch](glossary.md#glossary-default_patch) can be edited the same way.

The legend is the first section of the [side panel](#side_panel-window); while the panel is hidden it sits over the view, on the information side.

<a id="command-view-fit"></a>
### Fit highlight, or all

_Fit the selection into the view; with nothing selected, the highlighted elements or all_ \
Menu: View > Fit highlight, or all · Keys: `F`

Fits the selected elements into the view; with nothing selected, the highlighted ones; with nothing highlighted, the whole mesh.

<a id="command-view-fit_all"></a>
### Fit all

_Fit the whole mesh into the view_ \
Menu: View > Fit all · Keys: `Shift+F`

Fits the whole mesh into the view, whatever is selected or highlighted.

<a id="command-view-home"></a>
### Home view

_Go back to the home view_ \
Menu: View > Home view · Keys: `H`

Goes back to the home view: looking at the mesh from above one corner, with orbiting by trackball, and the whole mesh fitted into the view.

<a id="command-view-zoom_in"></a>
### Zoom in

_Zoom in one step toward the middle of the view_ \
Menu: View > Zoom in · Keys: `Plus`, `Equals`

Zooms in one step toward the middle of the view. The wheel zooms toward the pointer instead.

<a id="command-view-zoom_out"></a>
### Zoom out

_Zoom out one step_ \
Menu: View > Zoom out · Keys: `Minus`

Zooms out one step from the middle of the view.

<a id="command-view-front"></a>
### Front

_Look at the mesh from the front_ \
Menu: View > Default camera angles > Front · Keys: `Alt+1`

Looks at the mesh from the front. With Y up, that is looking along −Z with X to the right; with Z up, looking along +Y. The up axis is set in the [Preferences](#preferences-window).

<a id="command-view-back"></a>
### Back

_Look at the mesh from the back_ \
Menu: View > Default camera angles > Back · Keys: `Alt+Shift+1`

Looks at the mesh from the back, the opposite of the front view.

<a id="command-view-right"></a>
### Right

_Look at the mesh from the right_ \
Menu: View > Default camera angles > Right · Keys: `Alt+2`

Looks at the mesh from the right side.

<a id="command-view-left"></a>
### Left

_Look at the mesh from the left_ \
Menu: View > Default camera angles > Left · Keys: `Alt+Shift+2`

Looks at the mesh from the left side, the opposite of the right view.

<a id="command-view-top"></a>
### Top

_Look at the mesh from the top_ \
Menu: View > Default camera angles > Top · Keys: `Alt+3`

Looks down on the mesh from above, along the up axis.

<a id="command-view-bottom"></a>
### Bottom

_Look at the mesh from below_ \
Menu: View > Default camera angles > Bottom · Keys: `Alt+Shift+3`

Looks up at the mesh from below, the opposite of the top view.

<a id="command-view-work_plane_view"></a>
### Work plane

_Look straight at the work plane, orthographic, with its axes right and up_ \
Menu: View > Default camera angles > Work plane

Turns the view to look straight at the [work plane](#command-view-work_plane_xy), from the side the camera is on, in orthographic, with the plane's own right and up axes along the screen, and fits the model: a custom standard view for a reference plane at any angle (for a world plane it is the matching standard view). Needs a work plane.

<a id="command-view-turn_clockwise"></a>
### Turn 90° clockwise

_Turn the view a quarter turn clockwise about the viewing direction_ \
Menu: View > Default camera angles > Turn 90° clockwise

Turns the view a quarter turn clockwise about the viewing direction, like the arrow above the view cube.

<a id="command-view-turn_counter_clockwise"></a>
### Turn 90° counter-clockwise

_Turn the view a quarter turn counter-clockwise about the viewing direction_ \
Menu: View > Default camera angles > Turn 90° counter-clockwise

Turns the view a quarter turn counter-clockwise about the viewing direction, like the arrow above the view cube.

<a id="command-view-quad"></a>
### Quad view (the pane under the cursor alone)

_Switch between one view and four; in four views, show the one under the pointer alone_ \
Menu: View > Quad view (the pane under the cursor alone) · Keys: `Space`

Switches to four panes: top, front and right, orthographic and aligned to the axes, and the 3D view. In the four panes, it shows the pane under the pointer alone; used again, it goes back to the four. Keys act on the pane under the pointer.

<a id="command-view-orthographic"></a>
### Orthographic

_Switch between perspective and orthographic projection_ \
Menu: View > Orthographic · Keys: `O`

Switches between perspective, where far things look smaller, and orthographic projection, where sizes and parallel lines stay true, as in a technical drawing.

<a id="command-view-lock_rotation"></a>
### Lock rotation

_Stop or allow orbiting; while orbiting is locked, the orbit gesture pans_ \
Menu: View > Lock rotation · Keys: `Alt+L`

Stops orbiting, or allows it again. While orbiting is locked, the orbit gesture pans instead, which keeps a 2D view from tipping over.

<a id="command-view-next_orbit_mode"></a>
### Next orbit mode

_Switch to the next orbit mode: trackball, or turntable with X, Y or Z up_ \
Menu: View > Next orbit mode (keys only) · Keys: `Alt+Shift+L`

Switches how orbiting turns the view: trackball, which turns freely, then turntable with X, Y or Z kept upright.

<a id="command-display-skeleton"></a>
### Skeleton (points and lines)

_Draw the mesh as points and lines only_ \
Menu: View > Skeleton (points and lines) · Keys: `F5`

Draws the mesh as points and lines only, with no faces. Everything can be seen and picked.

<a id="command-display-surface"></a>
### Surface

_Draw the outer faces of the mesh as solid surfaces_ \
Menu: View > Surface · Keys: `F6`

Draws the outer faces of the mesh as solid surfaces in the colours of their patches, or their regions. Lines and points behind the faces are hidden.

<a id="command-display-xray"></a>
### X-ray

_Draw the faces see-through, so that blocks inside can be seen and picked_ \
Menu: View > X-ray · Keys: `F7`

Draws the faces see-through, so that blocks inside the mesh can be seen and picked, and every line and point is drawn. [Internal faces in X-ray](#command-display-internal_faces) (`F8`) adds the faces between blocks.

<a id="command-display-internal_faces"></a>
### Internal faces in X-ray

_Show or hide the faces between blocks in X-ray_ \
Menu: View > Internal faces in X-ray · Keys: `F8`

Shows or hides the faces between blocks in X-ray. They are hidden in the other modes.

<a id="command-display-divisions"></a>
### Cell divisions

_Show or hide the cell divisions on the block faces_ \
Menu: View > Cell divisions · Keys: `F4`

Shows or hides the cell divisions: on every block face, the grid of cells blockMesh will make, from the block's [cell counts](glossary.md#glossary-cell_count) and [grading](glossary.md#glossary-grading). The points along each edge are placed as blockMesh places them. The cells inside a block are not drawn, and on a face of more than a million cells only every second, third or further line.

<a id="command-display-origin"></a>
### Origin

_Show or hide the mark at the world origin_ \
Menu: View > Origin

Shows or hides a small ring at the world origin, (0 0 0), for orientation in the view. It is drawn under the model, so the model covers it.

<a id="command-display-world_axes"></a>
### World axes

_Show or hide the faint world axes through the origin_ \
Menu: View > World axes

Shows or hides three faint lines through the world origin along X (red), Y (green) and Z (blue), for orientation in the view. They are drawn under the model and reach to the edges of the view.

<a id="command-view-work_plane_off"></a>
### Off

_No work plane: new geometry goes on the plane facing you, lined up with the world axes_ \
Menu: View > Work plane > Off

Switches the work plane off. New points, edges and faces go on the plane facing you through the camera's focus (or at the picked elements), lined up with the world axes nearest the screen's right and up, as without a work plane.

<a id="command-view-work_plane_xy"></a>
### XY plane

_Draw new geometry on the XY plane through the origin, snapped to its grid_ \
Menu: View > Work plane > XY plane

Makes the XY plane through the origin the work plane. Its grid is drawn in the view, and with nothing picked, new points, edges and faces go under the cursor on it, snapped to the grid; new squares and boxes line up with its axes. With something picked, new geometry goes there, as always. The grid's spacing follows the zoom; every fifth line is stronger and the plane's own axes are strongest.

<a id="command-view-work_plane_yz"></a>
### YZ plane

_Draw new geometry on the YZ plane through the origin, snapped to its grid_ \
Menu: View > Work plane > YZ plane

Makes the YZ plane through the origin the work plane, as [XY plane](#command-view-work_plane_xy) does for XY.

<a id="command-view-work_plane_zx"></a>
### ZX plane

_Draw new geometry on the ZX plane through the origin, snapped to its grid_ \
Menu: View > Work plane > ZX plane

Makes the ZX plane through the origin the work plane, as [XY plane](#command-view-work_plane_xy) does for XY.

<a id="command-view-work_plane_picked"></a>
### Picked reference plane

_Draw new geometry on the picked reference plane, snapped to its grid; pick one plane first_ \
Menu: View > Work plane > Picked reference plane

Makes the picked [reference plane](#references-window) the work plane, at any angle: its grid is drawn on it, counted from the plane's point, and new geometry goes on it, snapped to that grid and lined up with the plane's axes. Moving or turning the plane takes the work plane with it; deleting the plane switches the work plane off.

<a id="command-display-colour_by_region"></a>
### Colour by region

_Colour the outer faces by region instead of by patch, or back_ \
Menu: View > Colour by region · Keys: `F3`

Colours the outer faces by the [region](glossary.md#glossary-cell_zone) of their block instead of by their patch, and the legend lists the regions. Used again, it goes back to patch colours.

<a id="command-window-fullscreen"></a>
### Full screen

_Switch full screen on or off_ \
Menu: View > Full screen · Keys: `F11`

Switches full screen on or off.

<a id="command-window-view_cube"></a>
### View cube

_Show or hide the view cube_ \
Menu: View > View cube (keys only)

Shows or hides the view cube in the corner of the 3D view. Click a face, edge or corner of it to look from there, drag it to orbit, and use its arrows to turn the view a quarter turn.

<a id="command-window-axes"></a>
### 3D view: axes

_Show the axes as the orientation mark of the 3D view_ \
Menu: View > 3D view: axes (keys only)

Shows small X, Y and Z axes in the corner of the 3D view, turning with the camera, as its orientation mark.

<a id="command-window-view_ball"></a>
### 3D view: view ball

_Show the view ball as the orientation mark of the 3D view_ \
Menu: View > 3D view: view ball (keys only)

Shows the view ball in the corner of the 3D view as its orientation mark: a disc with the six axis directions. Click one to look from that axis, again to look from the opposite side; drag the disc to orbit.

<a id="command-window-controls_on_right"></a>
### Controls on the right

_Swap the sides of the viewport for the controls and the information_ \
Menu: View > Controls on the right (keys only)

Swaps the two sides of the view: the controls (view cube, gizmos) and the information: the [side panel](#side_panel-window) or, while it is hidden, the legend and tool dialog.

<a id="command-window-transitions"></a>
### Animated view changes

_Animate camera moves, or jump straight to the new view_ \
Menu: View > Animated view changes (keys only)

Switches between animated camera moves and jumping straight to the new view.

<a id="command-window-side_views_fixed"></a>
### Side views shown alone stay fixed

_Keep a side view shown alone fixed, or let rotating it switch to the 3D view_ \
Menu: View > Side views shown alone stay fixed (keys only)

Decides what orbiting does to a side view (top, front, right) shown alone: keep it fixed, so the orbit gesture pans, or hand over to the 3D view.

## Selecting

<a id="command-selection-filter_auto"></a>
### Auto

_Pick whatever lies nearest the pointer: point, edge, face or block_ \
Menu: View > Selection mode > Auto · Keys: `0`

Sets the selection filter to auto: a click finds a point, else an edge, else a face under the pointer, and the kind found becomes the active kind. Blocks are only found with [Blocks](#command-selection-filter_blocks) (`4`). Holding Shift with a click finds only the active kind, so a Shift-click that misses a point and hits an edge does nothing.

<a id="command-selection-filter_points"></a>
### Points

_Pick points only_ \
Menu: View > Selection mode > Points · Keys: `1`

Sets the selection filter to points: hovering and clicking find only [points](glossary.md#glossary-point), and the other elements are dimmed. Changing the filter changes neither what is selected nor what is implied.

<a id="command-selection-filter_lines"></a>
### Lines

_Pick edges only_ \
Menu: View > Selection mode > Lines · Keys: `2`

Sets the selection filter to edges: hovering and clicking find only [edges](glossary.md#glossary-edge), and the other elements are dimmed.

<a id="command-selection-filter_faces"></a>
### Faces

_Pick faces only_ \
Menu: View > Selection mode > Faces · Keys: `3`

Sets the selection filter to faces: hovering and clicking find only [faces](glossary.md#glossary-face), and the other elements are dimmed.

<a id="command-selection-filter_blocks"></a>
### Blocks

_Pick blocks only_ \
Menu: View > Selection mode > Blocks · Keys: `4`

Sets the selection filter to blocks: hovering and clicking find only [blocks](glossary.md#glossary-block), and the other elements are dimmed. Auto never finds blocks, so this filter is the way to pick them.

<a id="command-tool-box"></a>
### Box

_Select with a box, or go back to the select tool_ \
Menu: Tools > Select > Box · Keys: `B`

Starts the box tool, or goes back to the select tool. Drag a box in the view: the elements of the current kind inside it become the selection. Hold Shift while dragging to toggle them instead. In Surface, only what you see counts: points, edges and faces need all their points in sight. A block counts if all its corners are inside the box and one of them is in sight, since its far corners are always behind its own faces. In X-ray everything inside counts.

<a id="command-tool-box_toggle"></a>
### Box, toggling

_Toggle the selection of what a box encloses, or go back to the select tool_ \
Menu: Tools > Select > Box, toggling · Keys: `Shift+B`

Starts the box tool in toggling mode, or goes back to the select tool. Each element inside the box flips: selected ones are taken out, the others are added. This covers both adding to and taking from the selection.

<a id="command-tool-lasso"></a>
### Lasso select (later)

_Select with a lasso (not available yet)_ \
Menu: Tools > Select > Lasso select (later)

Lasso selection is planned but not available yet.

<a id="command-tool-select"></a>
### Leave the tool

_Go back to the select tool; in a tool dialog, leave only the dialog; during a drag, cancel only the drag_ \
Menu: Tools > Leave the tool (keys only) · Keys: `Escape`

Goes back to the select tool, where a click picks what is under the pointer. It does less when there is something smaller to leave: in the [tool dialog](#tool_dialog-window) it only leaves the dialog, during a drag it only takes the drag back, and with an edit pending in the Element section it only drops that edit.

<a id="command-selection-all"></a>
### Select all

_Pick every element of the current kind_ \
Menu: Tools > Select > Select all · Keys: `A`

Picks every element of the current kind: every point, edge, face or block, as the filter or the active kind says. What else was picked stays picked. With points, the edges, faces and blocks follow as [implied](glossary.md#glossary-implied_element) elements, and a transform moves the whole mesh.

<a id="command-selection-none"></a>
### Select none

_Select nothing_ \
Menu: Tools > Select > Select none · Keys: `Shift+A`

Clears the selection.

<a id="command-selection-invert"></a>
### Invert selection

_Pick the elements of the current kind that are not selected, and let go of the rest_ \
Menu: Tools > Select > Invert selection · Keys: `I`

Picks the elements of the current kind that are not selected, picked or implied, and lets go of everything else, so that nothing implies the old selection back.

<a id="command-selection-make_explicit"></a>
### Make implied explicit

_Turn the implied elements of the current kind into picked ones_ \
Menu: Tools > Select > Make implied explicit · Keys: `Shift+I`

Turns the [implied](glossary.md#glossary-implied_element) elements of the current kind into picked ones. Tools that work on one kind, such as Assign patch or Extrude, use only picked elements, so this is how to hand them faces or blocks that were implied by their points.

## Moving, rotating, scaling

<a id="tool_dialog-window"></a>
### Tool dialog

_Type the exact move, rotation or scale of the transform tool_

The tool dialog takes typed values for the transform tools: in the Tool section of the [side panel](#side_panel-window), or below the legend over the view while the panel is hidden. Go into it with [Tool dialog](#command-transform-dialog) (`Tab`).

It shows the total of the step the tool goes on with, not the next move. **Move:** along x, y and z in the dictionary's units, each as a shift or as the place to go to. **Rotate:** an angle in degrees about an axis through the pivot; a positive angle turns counter-clockwise looking down the axis. **Scale:** a factor for x, y and z. While the pivot is being edited, the fields place the pivot, by a shift (Δ) or at an absolute position, and Move to origin puts it at (0, 0, 0).

The fields go one after the other, and tabbing into a field selects its value, so you can type the new one straight over it; finishing a field applies it. [Leave the tool](#command-tool-select) (`Escape`) leaves a field without applying it. The fields also take [variables and expressions](#variables-window). During a drag, the fields show what the drag does. Hold Ctrl while dragging to snap to points, the grid or geometry surfaces when moving, to 15° steps when rotating, and to steps of 0.1 when scaling.

<a id="command-transform-move"></a>
### Move

_Move the selection, or go back to the select tool_ \
Menu: Tools > Transform > Move · Keys: `M`

Starts the move tool, or goes back to the select tool. Drag anywhere in the view to move the selected [points](glossary.md#glossary-point) in the plane through the pivot that faces the view, or drag a handle of the gizmo to move along its axis or plane; the tool never moves points in depth where you can't see it. Hold Ctrl to snap to points, the grid or geometry surfaces. Type exact values in the [tool dialog](#tool_dialog-window).

Letting go makes the move a single step to undo; [Leave the tool](#command-tool-select) (`Escape`) during the drag takes it back. Every edit keeps the [relations](glossary.md#glossary-relation) and [locks](glossary.md#glossary-lock), and points projected onto geometry stay where they are.

**Needs:** Something picked. Points that are projected onto geometry stay where they are. The step goes on with the picks that are left, and with all pieces of one that was cut earlier. If its pivot is on a point, it needs that point.

<a id="command-transform-rotate"></a>
### Rotate

_Rotate the selection, or go back to the select tool_ \
Menu: Tools > Transform > Rotate · Keys: `R`

Starts the rotate tool, or goes back to the select tool. A drag turns the selection about the pivot by the angle the pointer turns around it, as in Blender; a handle of the gizmo or an axis lock turns it about one axis. Hold Ctrl for 15° steps. Type exact angles in the [tool dialog](#tool_dialog-window).

**Needs:** As [Move](#command-transform-move) (`M`).

<a id="command-transform-scale"></a>
### Scale

_Scale the selection, or go back to the select tool_ \
Menu: Tools > Transform > Scale · Keys: `S`

Starts the scale tool, or goes back to the select tool. A drag scales the selection about the pivot by how much the pointer's distance from it changes; a handle of the gizmo or an axis lock scales along one axis only. Hold Ctrl for steps of 0.1. Type exact factors in the [tool dialog](#tool_dialog-window).

**Needs:** As [Move](#command-transform-move) (`M`). Reference planes and axes alone have no size to scale.

<a id="command-transform-lock_x"></a>
### Lock to X axis

_Lock the transform to the X axis, or free it_ \
Menu: Tools > Transform > Lock to X axis · Keys: `X`

While a transform tool is on, limits it to the X axis: move along X, rotate about X, scale along X. Used again, it frees the transform. The other axis and plane locks work the same way.

<a id="command-transform-lock_y"></a>
### Lock to Y axis

_Lock the transform to the Y axis, or free it_ \
Menu: Tools > Transform > Lock to Y axis · Keys: `Y`

While a transform tool is on, limits it to the Y axis: move along Y, rotate about Y, scale along Y. Used again, it frees the transform.

<a id="command-transform-lock_z"></a>
### Lock to Z axis

_Lock the transform to the Z axis, or free it_ \
Menu: Tools > Transform > Lock to Z axis · Keys: `Z`

While a transform tool is on, limits it to the Z axis: move along Z, rotate about Z, scale along Z. Used again, it frees the transform.

<a id="command-transform-lock_yz"></a>
### Lock to YZ plane

_Lock the transform to the YZ plane, or free it_ \
Menu: Tools > Transform > Lock to YZ plane · Keys: `Shift+X`

While a transform tool is on, limits it to the YZ plane, leaving X alone. Used again, it frees the transform.

<a id="command-transform-lock_xz"></a>
### Lock to XZ plane

_Lock the transform to the XZ plane, or free it_ \
Menu: Tools > Transform > Lock to XZ plane · Keys: `Shift+Y`

While a transform tool is on, limits it to the XZ plane, leaving Y alone. Used again, it frees the transform.

<a id="command-transform-lock_xy"></a>
### Lock to XY plane

_Lock the transform to the XY plane, or free it_ \
Menu: Tools > Transform > Lock to XY plane · Keys: `Shift+Z`

While a transform tool is on, limits it to the XY plane, leaving Z alone. Used again, it frees the transform.

<a id="command-transform-local_coordinates"></a>
### Local coordinates

_Move, rotate and scale along the picked face's, plane's or edge's own axes (L)_ \
Menu: Tools > Transform > Local coordinates · Keys: `L`

Switches the transform tools between world coordinates and a local frame the picks give: for a face, the up axis (Y, or Z with Z up) along its normal and x along its first side, with the pivot put at the face's centre; for a reference plane, the up axis along its normal; for an edge or a reference axis, the up axis along it. The gizmo shows the local axes, the axis and plane locks (X, Y, Z and Shift with them) and snapping to the grid along a lock work along them, and the tool dialog's Δ moves, angles and scale factors are local; absolute positions stay world positions. Points alone give no frame, so the tools stay in world coordinates for them. The choice stays when the tools are left.

<a id="command-transform-edit_pivot"></a>
### Pivot

_Move the pivot instead of the selection, or back_ \
Menu: Tools > Transform > Pivot · Keys: `P`

Switches between moving the selection and moving the pivot. The pivot is where rotating and scaling turn and grow from: the middle of the selection, unless you have moved it. While the pivot is being edited, every transform tool moves the pivot instead of the selection. A moved pivot stays until the selection changes or the transform tools are left.

<a id="command-transform-dialog"></a>
### Tool dialog

_Go into the tool's dialog at its first field, or out of it_ \
Menu: Tools > Transform > Tool dialog · Keys: `Tab`

Goes into the [tool dialog](#tool_dialog-window) of the transform tool at its first field, or out of it again, to type an exact shift, angle or factor.

## Creating

<a id="extrude-window"></a>
### Extrude

_The depth of the blocks just extruded and their cells along it_

After [Extrude](#command-create-extrude) (`E`), the step's dialog shows the new [blocks](glossary.md#glossary-block)' depth and their [cells](glossary.md#glossary-cell_count) along the extrusion. It opens again with a click on the step in the [step tree](#step_tree-window). A value applies as soon as you leave its field, as a change of the step: a new depth moves the outer faces along the extrusion, a new count goes on through every block that shares that direction, and all later steps follow. The new outer faces are picked, so a transform tool can move them as well.

<a id="revolve-window"></a>
### Revolve

_Sweep the picked points, edges and faces about an axis, in equal segments_

Mesh > Shape > Revolve ([Revolve](#command-create-revolve) (`Shift+E`)) opens the Revolve dialog for the picked points, edges and faces. A face sweeps into a ring of blocks, an edge into a band of faces, a point into a chain of arcs, one per segment, all turning the same angle. Blocks are not revolved: pick their faces. An edge that is a side of a picked face, or a point that is a corner of a picked edge or face, sweeps with it.

The axis rows are the ones of Pattern's polar mode: X, Y, Z, a typed direction, or "pick" and then click a straight edge, an arc (its circle's axis) or a reference axis in the view. The axis runs through a point you type, put at the pivot, or drag in the view by its round handle (its square tip turns it). If you pick one edge among the other elements, the axis runs along that edge and it is not swept.

With Full rotation on, the sweep goes all the way round and closes on the picked elements. Off, two linked fields appear: the angle between segments and the angle between the original and the last segment (the first times the segments; change either and the other follows), positive turning right-handed about the axis. No segment may turn through 179° or more, so a full rotation needs at least three segments. Each block gets the cells per segment along the turn and, across, the cells of the blocks it shares edges with.

A corner on the axis stays where it is: a face edge on the axis makes wedge blocks (the turned blocks meet in that edge, as for an axisymmetric case), an edge end on the axis makes triangles, and a point on the axis sweeps nothing. The edges the corners sweep are arcs, and a curved picked edge or face side is turned onto every segment. The picked face's patch moves to the end face of a partial turn. The view shows where everything would end until Apply; Apply sweeps as one undo step and picks the ends of a partial turn, or everything made by a full turn.

<a id="references-window"></a>
### Reference geometry

_Make a reference plane or axis from what is picked; they help place and hold the mesh_

Mesh > Reference geometry opens this dialog. A reference plane or axis is not meshed: it is a guide to draw on, snap to and hold points against. Pick what it is made from first (points, edges, faces, other reference planes and axes), then choose Plane or Axis. The dialog lists the ways the picks allow, the likeliest first, as SolidWorks offers them:

- Planes: offset from a plane or flat face by a distance; parallel to it through a point; at an angle about a line (an edge or axis), turned from a plane; through three points; through a line and a point; the mid plane between two planes (halfway between parallel ones, else halving their angle); normal to a line at a point; or a world plane (YZ, ZX, XY) through the first picked point or the origin. - Axes: along a straight edge or axis; through two points; where two planes meet; normal to a plane through a point; the axis of an arc's circle; or a world axis through the first picked point or the origin.

Flip turns the plane's normal or the axis round. The view shows the plane or axis before Create, which adds it as one undo step under its name and picks it. Planes are drawn as translucent squares and axes as dash-dot lines, sized to the model and named; click one's frame or line to pick it (the mesh under the pointer comes first). Move and Rotate take picked references along with the rest of the picks; Scale leaves them. Delete removes them. They are kept in the blockMeshDict as comments blockMesh skips, and listed in the Inventory.

<a id="command-create-vertex"></a>
### Vertex

_Create a point at the placement point_ \
Menu: Mesh > Create > Vertex · Keys: `Alt+V`

Creates a [point](glossary.md#glossary-point) at the placement point: the middle of the selection, else under the pointer on the plane facing the view, else the point the camera looks at. The new point is selected, so a transform tool can move it at once.

**Needs:** An open dictionary; nothing has to be picked.

<a id="command-create-edge"></a>
### Edge

_Create an edge: from two new points, from one point, or between two_ \
Menu: Mesh > Create > Edge · Keys: `Alt+E`

Creates an [edge](glossary.md#glossary-edge). Between two selected points it joins them; from one selected point it runs to a new point under the pointer; with nothing selected it makes two new points around the placement point, along the axis nearest to the screen's horizontal. New edges are a convenient length on screen, rounded to 1, 2 or 5 times a power of ten. The new edge is selected.

**Needs:** Up to two picked points that no edge joins yet; a missing end is a new point. The step needs all of its picked points.

<a id="command-create-face"></a>
### Face

_Create a face: from nothing, from three or four points, or from edges_ \
Menu: Mesh > Create > Face · Keys: `Alt+F`

Creates a [face](glossary.md#glossary-face) of three or four corners. Picked points are put in order around their middle. Picked edges are read as a loop: a closed loop of three or four is that face, an open chain of two or three is closed by one more edge, two separate edges are joined into a quad, and a single edge becomes one side of a new square, on the side of the pointer. With nothing selected, it makes a square in the axis plane nearest to the screen.

**Needs:** Three or four corners that are not on one line, from picked points or edges, and no face there yet. The step needs all of its picks.

<a id="command-create-block"></a>
### Block

_Create a block: from nothing, from eight points, from two faces or from a closed shell_ \
Menu: Mesh > Create > Block · Keys: `Alt+B`

Creates a [block](glossary.md#glossary-block): from eight selected points; from two picked faces, the block between them; from a closed shell of picked faces, the block they bound; or, with nothing selected, a box at the placement point. Two faces that share an edge, or two triangles, give a wedge: a block with one edge collapsed. The corners are put in a right-handed order.

The new block takes the cell counts and grading of the blocks it shares edges with, and 10 even cells elsewhere. It is selected, and the [block editor](#edit_block-window) opens on it.

**Needs:** Eight points, two faces or a closed shell of faces that give a proper block or wedge, and no block there yet. The step needs all of its picks.

<a id="command-create-extrude"></a>
### Extrude

_Grow a block out of each picked face, along its normal_ \
Menu: Mesh > Shape > Extrude · Keys: `E`

Grows a new [block](glossary.md#glossary-block) out of each picked [face](glossary.md#glossary-face), along its normal: away from its block, or toward you for a face of no block. Faces that share an edge give blocks that share a side. The picked face becomes an internal face, and the new outer face takes its [patch](glossary.md#glossary-patch). Faces between two blocks are left out, with a note.

The new blocks take the cell counts of the blocks below, and 10 cells across. Their outer faces are selected, so a transform tool can move them at once, and the [Extrude dialog](#extrude-window) opens with their depth and their cells along it.

**Needs:** Picked faces with three or four corners that are not between two blocks. The step goes on with the picks that are left, and with all pieces of one that was cut earlier.

<a id="command-create-revolve"></a>
### Revolve

_Sweep the picked points into arcs, edges into faces and faces into rings of blocks about an axis; an edge on the axis makes wedges_ \
Menu: Mesh > Shape > Revolve · Keys: `Shift+E`

Opens the [Revolve dialog](#revolve-window) for the picked points, edges and [faces](glossary.md#glossary-face): about an axis, points sweep into arcs, edges into faces and faces into rings of [blocks](glossary.md#glossary-block), split into equal segments along the turn. Pick one edge among them to turn about it.

**Needs:** Picked points, edges, or outer or loose faces that make something when turned: a face must not lie across the axis, an edge or a point not on it. Each segment turns by less than 180°. The step goes on with what is left of the picks, but needs the edge or the reference axis it turns about.

<a id="command-mesh-reference_geometry"></a>
### Reference geometry…

_Make a reference plane or axis from what is picked: offset, at an angle, through points, and more_ \
Menu: Mesh > Reference geometry…

Opens the [Reference geometry dialog](#references-window): a plane or an axis made from the picked points, edges, faces and reference geometry, the way SolidWorks makes them.

**Needs:** Picked points, edges, faces or references that give a plane or an axis the way you choose, and a free name. The step needs all of them, and the plane or axis follows them.

<a id="command-mesh-snap_to_plane"></a>
### Snap to plane

_Move the picked points straight onto the picked reference plane, or the work plane_ \
Menu: Mesh > Snap to plane

Moves every picked point (the corners of picked edges, faces and blocks too) straight onto the picked [reference plane](#references-window), or, with none picked, onto the work plane: each to its nearest place on it, the curves at it following, as one undo step. Points on the plane already stay. [Lock to plane](#command-mesh-lock_to_plane) also keeps them there.

**Needs:** Picked points, and a picked reference plane or a work plane. The step goes on with the points that are left, but needs the reference plane.

<a id="command-mesh-lock_to_plane"></a>
### Lock to plane

_Snap the picked points onto the reference plane and keep them on it, even when it moves_ \
Menu: Mesh > Lock to plane

Does what [Snap to plane](#command-mesh-snap_to_plane) does and adds the relation On a plane: the [relations](#relations-window) keep the points on that reference plane through later edits, and moving or turning the plane takes them along. It needs a reference plane (picked, or the work plane); the world planes are no reference. The relation is listed with the others and removed when the plane is deleted.

**Needs:** Picked points and a reference plane. The step goes on with the points that are left, but needs the plane.

<a id="command-create-join_automatically"></a>
### Close faces and blocks automatically

_Close faces and blocks by themselves: an edge that closes a loop makes a face, a face that closes a shell makes a block_ \
Menu: Edit > Close faces and blocks automatically (keys only)

Switches joining on or off. While it is on, an edge that closes a loop of three or four edges makes their [face](glossary.md#glossary-face), and a face that closes a shell makes the [block](glossary.md#glossary-block) inside, as part of the same step. It is off by default.

<a id="command-edit-delete"></a>
### Delete

_Delete the picked elements, and what can't exist without them_ \
Menu: Mesh > Delete · Keys: `Delete`, `Backspace`

Deletes the picked elements, and everything that can't exist without them: a point takes its edges, the faces through it and the blocks on it; an edge takes the faces and blocks it bounds; a face takes the blocks on it. A picked block also takes its faces, edges and corners that nothing else uses, so a neighbour keeps what it shares. Deleted faces leave their patches. It is a single step to undo.

**Needs:** Something picked. The step goes on with the picks that are left, and with all pieces of one that was cut earlier.

## Editing elements

<a id="edit_block-window"></a>
### Block editor

_Cell counts and grading of the picked block, in the Element section_

The block editor, in the Element section of the [side panel](#side_panel-window), sets how a picked [block](glossary.md#glossary-block) is divided into cells: the [cell count](glossary.md#glossary-cell_count) and the [grading](glossary.md#glossary-grading) in each of its three [directions](glossary.md#glossary-block_direction), x1, x2 and x3. It shows whenever one block is picked; [Edit block…](#command-create-edit_block) and [Edit element…](#command-mesh-edit_element) (`F2`) pick the selected block and bring the section into view. The picked block shows which way its directions run. Its [region](glossary.md#glossary-cell_zone) is set above the editor, in the Element section, and applies at once.

Each direction is one row. With **one ratio**, a single [expansion ratio](glossary.md#glossary-expansion_ratio) grades the whole direction. With **segments**, the direction is cut into [segments](glossary.md#glossary-grading_segment), each with its share of the length, its share of the cells and its own ratio. Under each row the editor shows what blockMesh will make of it: how long the direction is, the first and last cell size, and the cells of each segment.

To refine toward a wall, choose segments, type the first cell size after "refine with first cell", and click start, end or both. The editor lays out segments that begin with that size at the chosen ends and grow smoothly into a core of even cells. Start is the end at the block's point 0. When neighbouring cells differ in size by more than the checks allow, the row says how steep the steepest step is.

Cell counts and gradings belong to edges, and every block that shares an edge must agree on it. A change therefore carries over to all the blocks connected along that direction; the editor says how many follow. If two directions of this block are linked through its neighbours, they need the same count and grading, and the editor tells you when they don't.

**Edge grading** shows the four edges of each direction one by one, for a block whose edges are graded differently ([edgeGrading](glossary.md#glossary-simple_edge_grading)). A direction whose edges differ shows "edge by edge" and is kept as it is until you give it one ratio or segments again.

Nothing changes in the mesh while you edit: the view previews the edit, and Apply and Cancel appear below. Apply makes all of it a single step to undo. Cancel, [Leave the tool](#command-tool-select) (`Escape`), or picking another element leaves the mesh as it was. Right after [Extrude](#command-create-extrude) (`E`), the editor also shows the depth of the extrusion, as long as the new faces stay picked. A new depth takes effect as soon as you leave the field, as a step of its own.

<a id="edit_face-window"></a>
### Face editor

_Patch, cell counts and grading of the picked face, in the Element section_

The face editor, in the Element section of the [side panel](#side_panel-window), shows the picked [face](glossary.md#glossary-face) whenever one face is picked; [Edit face…](#command-mesh-edit_face) and [Edit element…](#command-mesh-edit_element) (`F2`) pick the selected face and bring the section into view.

On the boundary, the first row is the [patch](glossary.md#glossary-patch) the face belongs to; choosing another works like [Patch](#command-mesh-assign_patch) (`P`) for this one face. A face between two blocks lies inside the mesh and has no patch.

Below come the [cell counts](glossary.md#glossary-cell_count) and [grading](glossary.md#glossary-grading) of the two [directions](glossary.md#glossary-block_direction) of its block that lie in the face, as rows like those of the block editor. They belong to the block: a change here changes the block, and carries over to the blocks sharing edges with it, as in the block editor. A face that belongs to no block has only the patch row.

Edits wait, previewed in the view, until Apply, which makes all of it a single step to undo; Cancel, [Leave the tool](#command-tool-select) (`Escape`) or picking another element drops them.

<a id="edit_edge-window"></a>
### Edge editor

_Shape and grading of the picked edge, in the Element section_

The edge editor, in the Element section of the [side panel](#side_panel-window), shows the picked [edge](glossary.md#glossary-edge) whenever one edge is picked: its shape and, if it belongs to a block, its [grading](glossary.md#glossary-grading). [Edit edge…](#command-mesh-edit_edge) and [Edit element…](#command-mesh-edit_element) (`F2`) pick the selected edge and bring the section into view.

**Shape:** straight, arc, spline, poly-line, B-spline, or projected onto [geometry](glossary.md#glossary-geometry). An arc is given by a point on it or by its angle and axis; you can also type its radius, or flip it to the other side. Splines, poly-lines and B-splines are given by points along them: add, remove, or spread them evenly. When the edge has matching edges in its block direction, a checkbox offers to give them the same shape.

**Grading:** the same row as a direction in the block editor, with one ratio or segments and the presets that refine toward a wall. The arrow on the edge shows which way the grading runs, and Flip turns it round. The cell count is only shown: it belongs to the [block direction](glossary.md#glossary-block_direction), so change it in the block editor.

Edits wait until Apply, which appears with Cancel once something changed. Apply sets the shape on the edge and the grading in every block that uses it, reversed where a block runs the edge the other way, as a single step to undo. A block whose four edges in a direction then differ is written with [edgeGrading](glossary.md#glossary-simple_edge_grading).

An edge that belongs to no block has a shape but no grading.

<a id="command-mesh-edit_element"></a>
### Edit element…

_Show what is selected in the Element section: a block, else a face, else an edge_ \
Menu: Mesh > Edit element… · Keys: `F2`

Picks what is selected and brings the Element section of the [side panel](#side_panel-window) into view, with the editor that fits it: the [block editor](#edit_block-window) when a block is selected, else the [face editor](#edit_face-window) for a face, else the [edge editor](#edit_edge-window) for an edge.

<a id="command-create-edit_block"></a>
### Edit block…

_Show the selected block in the Element section: cell counts, grading, region_ \
Menu: Mesh > Edit block…

Picks the selected [block](glossary.md#glossary-block) and brings the Element section of the [side panel](#side_panel-window) into view (switching the panel on if it is off), with the [block editor](#edit_block-window) for its [cell counts](glossary.md#glossary-cell_count), [grading](glossary.md#glossary-grading) and [region](glossary.md#glossary-cell_zone). It needs exactly one block, picked or [implied](glossary.md#glossary-implied_element) by its selected corners.

[Edit element…](#command-mesh-edit_element) (`F2`) does the same for whatever is selected.

**Needs:** One block. The step needs the whole block: if an earlier step cuts it, its cells and gradings are not set.

<a id="command-mesh-edit_face"></a>
### Edit face…

_Show the selected face in the Element section: patch, cell counts and grading_ \
Menu: Mesh > Edit face…

Picks the selected [face](glossary.md#glossary-face) and brings the Element section into view, with the [face editor](#edit_face-window): its [patch](glossary.md#glossary-patch), and the cell counts and grading of the two block directions that lie in it.

**Needs:** One face. If an earlier step cuts it, all its pieces get the patch; its cells and gradings need the whole block.

<a id="command-mesh-edit_edge"></a>
### Edit edge…

_Show the selected edge in the Element section: its shape and grading_ \
Menu: Mesh > Edit edge…

Picks the selected [edge](glossary.md#glossary-edge) and brings the Element section into view, with the [edge editor](#edit_edge-window): its shape and its [grading](glossary.md#glossary-grading).

**Needs:** One edge. If an earlier step cuts it, all its pieces get a straight or projected shape; a curve or a grading needs the whole edge.

## Edge shapes

<a id="edge_shape-project_window"></a>
### Project edges

_Choose the geometry the picked edges are projected onto_

The Project edges window chooses the [geometry](glossary.md#glossary-geometry) that the picked edges follow. Open it with [Project onto geometry…](#command-mesh-edge_project).

**Onto surfaces** (`project`) moves each edge onto one surface. With a second surface chosen ("and"), the edge follows the line where the two meet.

**Onto a curve** (`projectCurve`) does the same, but when a surface is an extruded circle, such as a pipe bent along a curve, blockMesh places the edge's points by their position along that curve. That keeps them evenly spread where a plain projection could bunch them up.

blockMesh projects the edges when it builds the mesh. In the view, a projected edge is drawn along the surface while its geometry is shown, and straight and dashed otherwise. The dictionary needs geometry for this; without any, the window says so.

<a id="command-mesh-edge_straight"></a>
### Straight

_Make the picked edges straight again_ \
Menu: Mesh > Edge shape > Straight

Makes the picked edges straight lines between their two points again. Straight is what blockMesh assumes, so a straight edge is left out of the `edges` list.

**Needs:** Picked edges. The step goes on with the picks that are left, and with all pieces of one that was cut earlier.

<a id="command-mesh-edge_arc"></a>
### Arc

_Make the picked edges arcs_ \
Menu: Mesh > Edge shape > Arc

Makes each picked [edge](glossary.md#glossary-edge) an `arc`: part of a circle through its two points. A new arc bulges away from the blocks. Set its radius, give it by angle and axis, or flip it to the other side in the [edge editor](#edit_edge-window). To reshape it in the view, move the diamond on it with [Move](#command-transform-move) (`M`): with the tool on, drag the diamond, or pick it and type the shift. In the select tool, a drag slides the diamond along the arc and leaves the circle as it is.

**Needs:** At least one picked edge. The step leaves out an edge that was cut earlier, as the curve was meant for the whole.

<a id="command-mesh-edge_spline"></a>
### Spline

_Make the picked edges splines through points along them_ \
Menu: Mesh > Edge shape > Spline

Makes each picked edge a `spline`: a smooth curve that passes through every one of its points. To bend it, move the diamonds on the picked edge with [Move](#command-transform-move) (`M`); in the select tool, a drag slides a diamond along the curve instead. Points can also be added, removed and spread in the [edge editor](#edit_edge-window).

blockMesh writes it as a Catmull-Rom spline.

**Needs:** At least one picked edge. The step leaves out an edge that was cut earlier, as the curve was meant for the whole.

<a id="command-mesh-edge_polyline"></a>
### Poly-line

_Make the picked edges poly-lines through points along them_ \
Menu: Mesh > Edge shape > Poly-line

Makes each picked edge a `polyLine`: straight pieces from point to point. The cells follow the pieces, so a poly-line has corners where a spline would be smooth. Edit its points like those of a spline.

**Needs:** At least one picked edge. The step leaves out an edge that was cut earlier, as the curve was meant for the whole.

<a id="command-mesh-edge_bspline"></a>
### B-spline

_Make the picked edges B-splines near points along them_ \
Menu: Mesh > Edge shape > B-spline

Makes each picked edge a `BSpline`: a smooth curve that starts and ends at the edge's points but only passes near the points between, which pull it like handles. For the same points it is smoother than a spline, and further from them. Edit its points like those of a spline.

**Needs:** At least one picked edge. The step leaves out an edge that was cut earlier, as the curve was meant for the whole.

<a id="command-mesh-edge_project"></a>
### Project onto geometry…

_Project the picked edges onto geometry, chosen in a window_ \
Menu: Mesh > Edge shape > Project onto geometry…

Opens the [Project edges window](#edge_shape-project_window), to make the picked edges follow [geometry](glossary.md#glossary-geometry): one surface, the line where two surfaces meet, or a curve.

**Needs:** Picked edges and one or two geometries. The step goes on with the picks that are left, and with all pieces of one that was cut earlier.

<a id="command-mesh-edge_copy_shape"></a>
### Copy to the matching edges

_Give the picked edge's shape to the matching edges_ \
Menu: Mesh > Edge shape > Copy to the matching edges

Gives the shape of the picked edge to the matching edges: the other edges of the same [block direction](glossary.md#glossary-block_direction), in every block that uses the edge. The shape is carried across the block sides the edges share, keeping its place relative to the line between the ends and scaled to each edge's length. A block bent by one curved edge is then bent the same way along all four.

**Needs:** One picked edge of a block. The step needs the whole edge.

## Relations, locks and anchors

<a id="relations-window"></a>
### Relations and locks

_The relations between points and edges, and what is locked in place_

The Relations and locks window keeps the shape of the mesh as you edit, like the constraints of a CAD sketch. Open it with [Relations and locks…](#command-mesh-relations).

**Adding.** Pick points, edges or faces, then click a button under "Add for the picks". The buttons are sorted by what they act on (points, edges, arcs, faces), and each is greyed out until the picks fit it; rest the pointer on it to see its full name and what it takes. A row such as "Symmetry: XY XZ YZ Edge" is one type of relation, with a button for each thing it can be about. Each relation shows the badge it puts on its edges in the view: in front of a row whose buttons share one badge, inside the button where each has its own, and in front of every relation in the list. The first element you pick is the [reference](glossary.md#glossary-relation), which stays; the others follow it. A fixed length or radius starts at the edge's own and can be changed in the list. Adding is refused when it contradicts the relations already there. The right-click menu on an edge offers the same buttons.

**Dimensions.** Dimensions drive the geometry: the value is kept, and a new value moves the model to it. "Dimension: in space" keeps two points a distance apart; "Dimension: X, Y, Z" keeps the second point that far along the axis from the first (it has a sign: −20 mm puts it on the other side). "Angle" keeps two edges at an angle, in degrees: at the corner they share, read from the corner along each edge, else between their directions. Each starts at what the model measures and is set in the list or in the view, where each is drawn with its value (a dashed line between the points, an arc at the corner): double-click the value, type the new one and confirm it; clicking elsewhere leaves it as it was. The first point or edge stays, the other follows.

**In a plane, or parallel to it.** "Parallel to plane" holds an edge's two ends level, so the edge lies parallel to the plane; an arc's or spline's points stay free to move. "In plane", for arcs and splines, lays the whole curve flat: its ends and all its points.

**Faces.** Pick two faces that share an edge; the first stays. "Tangent: Face" makes the second run on smoothly from the first: at each end of the shared edge, the second face's side edge is made tangent to the first face's. "Collinear: Face" does the same for straight side edges, which go on along the line of the first face's. Each adds two edge relations, which the list shows and you can remove one by one. The second face's two side edges must be alike (both straight or both curved); otherwise use the edge relations. blockMesh fills a face from its edges, so the faces are tangent exactly at the corners of the shared edge and close to it between.

**Ratios and areas.** "Length: Ratio" keeps the second edge's length a multiple of the first's (straight edges and arcs; arcs by their length along the curve), and with more edges each follows the first. "Area: Fixed" holds one face's area, "Area: Equal" gives the other faces the first face's area, and "Area: Ratio" keeps the second face's area a multiple of the first's. Pick faces only; the first stays. A ratio starts at what the model measures and is set in the list. The area is the one blockMesh meshes: the surface spanned between the face's edges, curved edges and all. Only the area is held, so the sides are free to follow; but a face is never reshaped past the relation's limits (at first a 100:1 aspect ratio, a 10° corner). The dialog of its step in the step tree changes them; the Editing page of the [Preferences](#preferences-window) has those a new relation starts with. An edit that would need more is refused with the face and the limit named, and can break the area relation like any other conflict.

**Locking.** Under "Lock the picks", tick the axes whose coordinates the picked elements keep, and for edges, faces and blocks the axes they may still turn about, then click "Lock as ticked" at the end of that row. A box left empty is locked, so with no "turns about" box ticked the elements don't turn at all. [Lock in place](#command-mesh-lock) locks in every direction at once, and [Unlock](#command-mesh-unlock) takes the locks away. A [lock](glossary.md#glossary-lock) holds against your own edits too, and never breaks: moving only what is locked makes no step.

**Anchoring.** An [anchored](glossary.md#glossary-anchor) point is one no relation moves, though you still can. "Anchor points" anchors the picked points, and "Release anchors" frees them. Points you type or snap into place are anchored as you place them, also with `Enter` on a coordinate a point has already, as long as the Editing page of the [Preferences](#preferences-window) says so, which it does at first.

**The list** shows every relation and lock, whether it is met, and how free its followers still are ([degrees of freedom](glossary.md#glossary-degrees_of_freedom)). Select picks its elements, Solve makes an unmet one hold again, Swap turns its roles round, and Flip chooses the other way of a tangent or pairing. A relation marked over-defined says nothing the others don't already say.

Every edit keeps the relations true. When an edit can't, it is refused with the reason, unless the preference "Edits that conflict with relations" says to break the relations in the way; each broken one is named. In the view, each relation shows a small badge on its edges, with a red rim while it is not met. [Relation marks](#command-display-relation_marks) hides them.

Relations are not part of OpenFOAM: they are written into the blockMeshDict as comments, and come back when you open it again.

**Needs:** Picks that fit the relation, as its button says when the pointer rests on it, and that can meet it together with the relations and locks there are. The step needs all of its elements whole: it is not carried out if one is gone or was cut earlier. Points can be anchored and released one by one.

<a id="variables-window"></a>
### Variables

_Name values and expressions once and use them for coordinates, cell counts and dimensions_

Mesh > Variables opens this dialog. A variable is a name with a number or an expression of other variables, such as `L` with `0.3` and `H` with `L/2`. They are written at the top of the blockMeshDict, a number as `L 0.3;` and an expression as `H #calc "$L / 2";`, in the order they depend on each other.

**Whole and decimal numbers.** Expressions mean the same here as in OpenFOAM, which compiles them as C++: a number without a decimal point is a whole number, and dividing two whole numbers cuts the decimals off. With `n` as `3`, `n/2` is 1; with `3.0`, or as `n/2.0`, it is 1.5. The value column shows a decimal with its point, `3.0`. `%`, the remainder, works on whole numbers only, and a cell count that comes out as a decimal is rounded.

Every field that holds a number also takes a variable or an expression, typed as `L` or `$L`. What is typed is read in this order: a number, a variable of this table, a valid expression. Anything else is refused with an error, and the field goes back to its previous value.

Some fields keep the expression and follow the variable when it changes: a point's coordinates in the element section (or typed in Move as the absolute position of a single point), a block's cell counts, and the value of a [dimension](glossary.md#glossary-relation). They show it in colour and are written to the dictionary with it, `$L` or a `#calc` entry, so changing the variable in the file changes the mesh. A dimension's expression drives the points it moves: blockMesh only knows points, so the export writes the moved point's coordinates as expressions of the reference point's. Typing a plain number into the field again removes the expression. Every other field calculates the expression once: moving by `L` moves by the value `L` has now.

Expressions are `#calc` expressions: `+ - * /`, brackets, `pow`, `sqrt`, `sin`, `cos`, `tan`, `degToRad`, `round`, `pi` and more. Variables are in the dictionary's units, whatever unit is shown, and angles in degrees; a new dictionary has the write-back unit of the [Preferences](#preferences-window) as long as it is empty. Each row shows the variable's value. Leaving a field of the table applies it, with everything that uses the variable, as one undo step; a new name is carried into every expression.

The export can write numbers only instead, without the variables; see the [Export dialog](#export-window).

<a id="command-mesh-relations"></a>
### Relations and locks…

_Open or close the Relations and locks window_ \
Menu: Mesh > Relations > Relations and locks…

Opens the [Relations and locks window](#relations-window), or closes it when it is open: adding [relations](glossary.md#glossary-relation) between the picked points and edges, locking, anchoring, and the list of what there is.

<a id="command-mesh-variables"></a>
### Variables…

_Name numbers and expressions to use in any number field_ \
Menu: Mesh > Variables…

Opens the [Variables dialog](#variables-window): names with numbers or expressions, written at the top of the blockMeshDict and used in the fields that hold a number.

**Needs:** Names of letters, digits and `_`, and expressions that can be worked out. A variable that a step uses cannot be removed.

<a id="command-mesh-lock"></a>
### Lock in place

_Lock the picked elements in place_ \
Menu: Mesh > Relations > Lock in place

Locks the picked points, edges, faces and blocks in place: every point keeps all three coordinates, and edges, faces and blocks don't turn. A [locked](glossary.md#glossary-lock) element doesn't move, neither by your own edits nor through a relation; an edit that would move it has the locked coordinates put back. To lock only some axes, use the lock row of the [Relations and locks window](#relations-window).

**Needs:** Picked points, edges, faces or blocks. The step goes on with the picks that are left, and with all pieces of one that was cut earlier.

<a id="command-mesh-unlock"></a>
### Unlock

_Take the locks off the picked elements_ \
Menu: Mesh > Relations > Unlock

Takes the locks off the picked elements, so that they can move again. It is a single step to undo.

**Needs:** Picked elements. The step goes on with the picks that are left, and with all pieces of one that was cut earlier.

<a id="command-display-relation_marks"></a>
### Relation marks

_Show or hide the marks of relations and locks_ \
Menu: View > Relation marks

Shows or hides the small badges that mark [relations](glossary.md#glossary-relation) and [locks](glossary.md#glossary-lock) on the edges.

## Patches and regions

<a id="patch_editor-assign_patch_window"></a>
### Assign patch

_Put the picked faces into a patch_

Assign patch puts boundary [faces](glossary.md#glossary-face) into [patches](glossary.md#glossary-patch). Open it with [Patch](#command-mesh-assign_patch) (`P`): the selection filter switches to faces, and the window stays open while you pick faces as usual, by clicking or with a box.

Choose the target: an existing patch, or "New patch…", which asks for a name, a [type](glossary.md#glossary-patch_type) and groups. [Assign (in an Assign window)](#command-assign-assign) (`Enter`) puts all picked faces into the target. [Unassign (in an Assign window)](#command-assign-unassign) (`U`) takes them out of their patches, so they go to the [default patch](glossary.md#glossary-default_patch). [New patch or region (in an Assign window)](#command-assign-new) (`N`) starts a new patch at its name field.

Faces between two blocks lie inside the mesh and can't belong to a patch: the window counts them and leaves them out. Right-clicking a face gives the same actions as a menu, and also puts the patches of the picked faces into a group.

Every assignment is a single step to undo, and the checks run at once. [Patch](#command-mesh-assign_patch) (`P`) again closes the window.

<a id="patch_editor-assign_region_window"></a>
### Assign region

_Put the picked blocks into a region_

Assign region puts [blocks](glossary.md#glossary-block) into [regions](glossary.md#glossary-cell_zone); blockMesh writes each region as a cell zone. Open it with [Region](#command-mesh-assign_region) (`Shift+P`): the selection filter switches to blocks, and the window stays open while you pick blocks as usual.

Choose the target: an existing region, or "New region…" with a name of a single word. [Assign (in an Assign window)](#command-assign-assign) (`Enter`) puts all picked blocks into it, and [Unassign (in an Assign window)](#command-assign-unassign) (`U`) takes them out, so they belong to no region. [New patch or region (in an Assign window)](#command-assign-new) (`N`) starts a new region at its name field.

The region row of the block editor does the same for one block. Every assignment is a single step to undo. [Region](#command-mesh-assign_region) (`Shift+P`) again closes the window.

<a id="patch_editor-window"></a>
### Patch editor

_The name, type and groups of one patch_

The patch editor changes one [patch](glossary.md#glossary-patch): its name, its [type](glossary.md#glossary-patch_type) and the groups it belongs to. Open it from the legend: right-click a patch row and choose Edit…. For the [default patch](glossary.md#glossary-default_patch) it sets the name and type that faces in no patch get. The same menu deletes a patch; its faces then go to the default patch.

A name must be a single word, and no other patch may have it.

[Coupled and mapped types](glossary.md#glossary-coupled_patch) need more than the type word. `cyclic` and `cyclicSlip` name their neighbour patch and the transform between the two sides: automatic, none, rotational or translational. "Work out from the geometry" fills in the rotation or shift that OpenFOAM 14 would find from the faces. "Couple both sides" gives the neighbour the matching type, naming this patch, with the inverse transform, in the same step. The mapped types name the region and patch their values come from; `mappedInternal` samples the cells at a distance along the normals or at an offset, and `mappedExtrudedWall` says which side is the extruded region.

Lengths are typed in the display unit. Apply makes all of it a single step to undo.

**Needs:** The patch, and a free name if you change it; a coupled type also needs the partner patch. The step needs the patch.

<a id="patch_editor-new_group_window"></a>
### New group

_Name a new group for the patches it was opened for_

Patches can belong to groups (`inGroups`), so that a case can set boundary conditions for the whole group at once instead of patch by patch. This window names a new group for the patches it was opened for: from a patch row in the legend, or from the right-click menu on faces in the Assign patch window, where it takes the patches of the picked faces.

A group name is one word: if you type more, the first word is taken. Assign makes it a single step to undo.

<a id="couples-window"></a>
### Non-conformal couples

_Join patches whose faces do not match, after blockMesh has run_

Non-conformal couples join two [patches](glossary.md#glossary-patch) whose faces need not match, such as the sliding interface around a rotating part. OpenFOAM 14 does not do this in blockMesh. blockMesh builds the two sides as plain `patch` or `wall`, and the utility createNonConformalCouples couples them afterwards, from `createNonConformalCouplesDict`. The export writes that dictionary beside the blockMeshDict. Open the window with [Non-conformal couples…](#command-mesh-non_conformal_couples).

The window lists the couples and edits one at a time: its name, the owner and neighbour patches, and the transform that carries the neighbour onto the owner, which can be none, rotational or translational, or worked out from the geometry. Each Add, Apply or Remove is a single step to undo. Couples the window can't edit, such as those between mesh regions or with patch fields, are kept as written and counted.

For a couple named `<name>`, the utility adds the patches `<name>_on_<owner>` and `<name>_on_<neighbour>`. The case's fields get their conditions from `#includeEtc "caseDicts/setConstraintTypes"`. [Split (interface)…](#command-mesh-split) can make such a pair of patches with their couple in one go.

<a id="command-mesh-assign_patch"></a>
### Patch

_Open or close the Assign patch window on the selected faces_ \
Menu: Mesh > Assign > Patch · Keys: `P`

Opens the [Assign patch window](#patch_editor-assign_patch_window), or closes it when it is open. While it is open, the selection filter is set to faces, and the picked faces can be put into a [patch](glossary.md#glossary-patch) or taken out of theirs.

**Needs:** Picked outer or loose faces; faces between two blocks are left out. A new patch needs a free name. The step goes on with the picks that are left, and with all pieces of one that was cut earlier. It needs the patch, if an earlier step makes it.

<a id="command-mesh-assign_region"></a>
### Region

_Open or close the Assign region window on the selected blocks_ \
Menu: Mesh > Assign > Region · Keys: `Shift+P`

Opens the [Assign region window](#patch_editor-assign_region_window), or closes it when it is open. While it is open, the selection filter is set to blocks, and the picked blocks can be put into a [region](glossary.md#glossary-cell_zone) or taken out of theirs.

**Needs:** Picked blocks and the name of the region. The step goes on with the picks that are left, and with all pieces of one that was cut earlier.

<a id="command-mesh-non_conformal_couples"></a>
### Non-conformal couples…

_Open the Non-conformal couples window_ \
Menu: Mesh > Non-conformal couples…

Opens the [Non-conformal couples window](#couples-window), to join patches whose faces need not match through createNonConformalCouples, after blockMesh has run.

**Needs:** Two different patches and a free name. The step needs both patches.

<a id="command-assign-assign"></a>
### Assign (in an Assign window)

_Put the picked faces or blocks into the chosen patch or region_ \
Menu: Mesh > Assign (in an Assign window) (keys only) · Keys: `Enter`

In the [Assign patch window](#patch_editor-assign_patch_window), puts every picked boundary face into the chosen patch, or into the new one described there. In the [Assign region window](#patch_editor-assign_region_window), puts every picked block into the chosen region. Either way it is a single step to undo.

<a id="command-assign-unassign"></a>
### Unassign (in an Assign window)

_Take the picked faces out of their patches, or the picked blocks out of their region_ \
Menu: Mesh > Unassign (in an Assign window) (keys only) · Keys: `U`

In the [Assign patch window](#patch_editor-assign_patch_window), takes the picked faces out of their patches; they go to the [default patch](glossary.md#glossary-default_patch). In the [Assign region window](#patch_editor-assign_region_window), takes the picked blocks out of their regions, so their cells belong to no cell zone.

<a id="command-assign-new"></a>
### New patch or region (in an Assign window)

_Start a new patch or region, at its name field_ \
Menu: Mesh > New patch or region (in an Assign window) (keys only) · Keys: `N`

In an Assign window, chooses a new patch or region as the target and puts the cursor in its name field, ready to type.

## Mesh tools

<a id="replicate-window"></a>
### Pattern

_Mirror what is selected, or copy it along a direction or about an axis_

Pattern copies what is selected: every selected point, and every line, face and block whose points are all selected. Open it with [Mirror](#command-mesh-mirror), [Linear](#command-mesh-linear_pattern) or [Polar](#command-mesh-polar_pattern); the window can switch between the three.

**Mirror** reflects the selection across a plane, set by a point and a normal. "Remove the original" moves the selection to the mirror side instead of copying it. **Linear** makes copies along a direction, a given spacing apart or "one instance apart", so each copy starts where the one before ends. **Polar** makes copies about an axis, sharing the circle evenly with Full rotation on, or, with it off, at the angle between copies (or, linked to it, the angle between the original and the last copy); the axis can also come from a picked edge, the line of a straight edge or the axis of an arc, or from "pick" next to X, Y, Z and typed: the next click in the view on an edge or a reference axis takes its axis. Planes and axes go through a point that you type, take from the pivot, or drag by the round handle in the view; the square handle turns the direction.

The copies keep the shapes of their edges, the cell counts, grading and [region](glossary.md#glossary-cell_zone) of their blocks, and the patches of their faces. Mirrored blocks have their corners reordered so that they are not inside out. Points of a copy that land on existing points are merged into them, so copies that touch form one connected mesh, and a face that ends up between two blocks leaves its patch.

A face shared by two blocks needs the same cell counts on both sides. If a copy would meet a block that was already there on a face whose counts differ, Apply changes nothing yet: the window lists those faces (the copy's counts and the existing block's, along the face's two directions) and offers three ways on. **Adapt the copies** gives the copies the existing counts; **Adapt the existing blocks** gives the existing blocks the copies' counts. Either way every block that shares that direction follows, so the mesh stays consistent. **Don't join: thin wall** keeps the copies' own points on those faces, so each side has a face of its own: a wall inside the domain, which you then give a wall patch. Cancel goes back to the settings.

While the window is open, the view shows the copies as faint lines. Apply makes them a single step to undo and selects them.

<a id="merge_points-window"></a>
### Merge points

_Join the selected points into one, or every pair closer than a tolerance_

Merge points joins the selected [points](glossary.md#glossary-point). Open it with [Merge points…](#command-mesh-merge_points).

Merge them all into one: one of them, which stays where it is; a new point in their middle; or a point at a position you type. Or merge only the pairs closer than a tolerance, among the selected points; where two merge, the one with the lower number stays.

The lines, faces and blocks of the merged points move over to the point that stays, and any that then duplicate one already there are removed. A merge that would collapse a block further than a wedge is refused. Apply makes it a single step to undo.

Points dropped exactly onto another, as a snap does, merge by themselves while "merge coincident points" is on in the preferences.

<a id="subdivide-window"></a>
### Subdivide tool

_Cut a ring of blocks in two, at a ratio along their edges_

Subdivide cuts [blocks](glossary.md#glossary-block) in two. Switch the tool on with [Subdivide](#command-mesh-subdivide) (`Ctrl+R`), then point at an edge of a block: a ring shows where the cut would run. Click to cut there, or press on the edge and drag along it to move the ring before letting go.

A cut doesn't stop at one block. It runs as a ring through every block that shares a cut edge, across all four edges of that [direction](glossary.md#glossary-block_direction), until it reaches the boundary or closes on itself. blockMesh needs this: a block cut without its neighbour would leave the neighbour one face where it now has two. A ring that would cut an edge twice at different places, or a block in two directions, is refused.

Each cut block keeps its cells: they are shared out at the cell boundary nearest the cut, and the [grading](glossary.md#glossary-grading) is split so that the cells next to the cut keep their size. Curved edges are cut along their curve and keep their shape, and the faces crossed take the patch of the face they came from.

The window can set more than one cut, spread evenly, and cut a picked edge at a typed fraction of its length. Each cut is a single step to undo and selects the new points, so a transform tool can move the ring at once. [Join blocks](#command-mesh-join_blocks) (`Ctrl+J`) undoes a cut.

<a id="split-window"></a>
### Split

_Split the mesh along a plane into a pair of coincident patches_

Split cuts the mesh along a plane into two sides that touch but don't share points. The faces between them become a pair of [patches](glossary.md#glossary-patch) lying on each other, `<name>_a` on the near side and `<name>_b` on the side the normal points to: an interface for a fan, a baffle or a sliding part. Open it with [Split (interface)…](#command-mesh-split).

Set the plane by the point it passes through and its normal: type them, take the pivot, or drag the handles in the view, the round one to move the plane and the square one to turn it. While the window is open, the view shows the plane and where it would cut. Choose how the pair is coupled: two plain patches, a `cyclic` pair, `mappedWall`s that exchange values, plain walls, or a [non-conformal couple](#couples-window).

Every block the plane crosses is cut the way [Subdivide](#command-mesh-subdivide) (`Ctrl+R`) cuts it. The plane must cross the four edges of one [direction](glossary.md#glossary-block_direction) of each such block, so that both parts stay hexahedra; a block crossed any other way is shown in the warning colour, and Apply refuses and selects it.

Apply makes it a single step to undo. Split is not available while "merge coincident points" is on in the preferences, because the next move would weld the interface shut again.

<a id="templates-window"></a>
### Templates

_Add a ready-made mesh, sized by the numbers you type in_

The Templates window adds a [ready-made mesh](glossary.md#glossary-template). The templates are sorted into four groups: building blocks (from a box and O-grids to a pipe bend, an annulus, a sphere and a torus), benchmark cases with published reference data (from the lid-driven cavity and the backward-facing step to the NACA 0012, the wall-mounted cube, the FDA nozzle and one blade passage each of NASA Rotor 37 and Rotor 67), applications (Venturi tube, orifice plate, nozzle, labyrinth seal, ribbed channel, wind tunnel), and blockMesh techniques (the axisymmetric wedge, multi-grading, the curved edge types, cyclic patches). Templates still to come are listed greyed out under "Planned" in their group.

Rest the pointer on a name to see its mesh turning in a preview, cell divisions included, drawn from the very dictionary the template writes. Choose one, type its sizes and cell counts, and read what it is. A benchmark keeps the proportions of its publication, which is named below the description; only its reference length (the step height, the chord, …) is yours to set, and the cell count is the number of cells across it.

Insert puts it into the open mesh, at the pivot or at a point you type, as a single step to undo, with its blocks selected. From the start screen, a template starts a new dictionary instead, written where you choose, and opens at once. Either way the result is an ordinary mesh of blocks with patches, to edit like any other.

<a id="templates-reorder_window"></a>
### Reorder vertices

_Choose the order of the corners of the selected block_

Reorder vertices takes the eight corners of a [block](glossary.md#glossary-block) in another order. Nothing moves: only which corner is point 0, and so which way the [directions](glossary.md#glossary-block_direction) x1, x2 and x3 run. The cell counts and grading go with their directions. Open it on one selected block with [Reorder vertices (advanced)…](#command-mesh-reorder_vertices_advanced).

Choose the axis x1 runs along and the axis x2 runs along; x3 follows. A block that is inside out (its corners in a left-handed order) is marked, and "Turn it right side out" mends it without changing anything else. Apply makes it a single step to undo; the window stays on the block.

[Reorder vertices](#command-mesh-reorder_vertices) does the common case for every selected block at once.

<a id="command-mesh-mirror"></a>
### Mirror

_Mirror the picked blocks across a plane_ \
Menu: Mesh > Pattern > Mirror

Opens the [Pattern window](#replicate-window) to mirror the selection across a plane, as a copy or in place of the original.

**Needs:** Something picked and a plane. No copy may lie exactly on a block that is there. The step goes on with what is left of the picks, but needs the edge or the reference the plane was taken from.

<a id="command-mesh-linear_pattern"></a>
### Linear

_Copy the picked blocks along a direction_ \
Menu: Mesh > Pattern > Linear

Opens the [Pattern window](#replicate-window) to copy the selection along a direction, a spacing apart or one instance apart.

**Needs:** Something picked and a direction. No copy may lie exactly on a block that is there. The step goes on with what is left of the picks.

<a id="command-mesh-polar_pattern"></a>
### Polar

_Copy the picked blocks about an axis_ \
Menu: Mesh > Pattern > Polar

Opens the [Pattern window](#replicate-window) to copy the selection about an axis, an angle apart or around the full circle.

**Needs:** Something picked and an axis. No copy may lie exactly on a block that is there. The step goes on with what is left of the picks, but needs the edge or the reference axis it goes about.

<a id="command-mesh-merge_points"></a>
### Merge points…

_Open the Merge points window, to join points that lie close together_ \
Menu: Mesh > Merge points…

Opens the [Merge points window](#merge_points-window), to join the selected points into one, or only those closer than a tolerance.

**Needs:** Two or more points, close enough together if you merge by distance. No block may collapse further than to a wedge. The step goes on as long as two of the points are left.

<a id="command-mesh-subdivide"></a>
### Subdivide

_Switch the Subdivide tool on or off: cut a ring of blocks in two_ \
Menu: Mesh > Shape > Subdivide · Keys: `Ctrl+R`

Switches the [Subdivide tool](#subdivide-window) on or off. While it is on, pointing at a block edge shows the ring a cut would make; a click or a drag cuts the blocks there in two.

**Needs:** An edge of a block. Its ring has to go on through every block it meets and must not cut one twice. The step needs the whole edge.

<a id="command-mesh-join_blocks"></a>
### Join blocks

_Join the two picked blocks into one_ \
Menu: Mesh > Join blocks · Keys: `Ctrl+J`

Joins the two picked [blocks](glossary.md#glossary-block) into one, when they share a face whose points belong to nothing else: the cells add up, the grading of the joined edges becomes two [segments](glossary.md#glossary-grading_segment), and the side faces join. It undoes a cut made with [Subdivide](#command-mesh-subdivide) (`Ctrl+R`).

**Needs:** Two blocks that share a face with four corners, in the same region, with side faces in the same patches, and that give one proper block. The step needs both blocks.

<a id="command-mesh-split"></a>
### Split (interface)…

_Split the mesh along a plane into a pair of coincident patches_ \
Menu: Mesh > Split (interface)…

Opens the [Split window](#split-window), to cut the mesh along a plane into two sides with a pair of patches between them.

**Needs:** A plane that crosses every block it meets in four edges of one direction, with blocks on both sides, and two free patch names. The step cuts whatever the plane meets by then.

<a id="command-mesh-templates"></a>
### Templates…

_Open the Templates window, to add a ready-made mesh_ \
Menu: Mesh > Templates…

Opens the [Templates window](#templates-window), to add a [ready-made mesh](glossary.md#glossary-template) from a few sizes.

**Needs:** A place where no block of the template lies exactly on one that is there.

<a id="command-mesh-reorder_vertices"></a>
### Reorder vertices

_Reorder the corners of the selected blocks: right side out, directions near +X, +Y, +Z_ \
Menu: Mesh > Reorder vertices

Reorders the corners of every selected [block](glossary.md#glossary-block), picked or with all its corners selected: blocks that are inside out are turned right side out, and the [directions](glossary.md#glossary-block_direction) x1, x2 and x3 run as near +X, +Y and +Z as each block allows. Nothing moves, and cell counts and grading go with their directions. It is a single step to undo.

**Needs:** Picked blocks. The step goes on with the picks that are left, and with all pieces of one that was cut earlier.

<a id="command-mesh-reorder_vertices_advanced"></a>
### Reorder vertices (advanced)…

_Open the Reorder vertices window on the selected block, to choose the order_ \
Menu: Mesh > Reorder vertices (advanced)…

Opens the [Reorder vertices window](#templates-reorder_window) on the one selected block, to choose which axes x1 and x2 run along.

**Needs:** One block, and two different axes for x1 and x2.

## Geometry

<a id="geometry-window"></a>
### Geometry

_The geometry surfaces of the dictionary, each shown or hidden_

The Geometry window lists the surfaces of the dictionary's [geometry](glossary.md#glossary-geometry) entries: shapes such as a box, sphere, cylinder or plane, and surface files. Each row says what it was read from and has its own switch for showing it in the view; [Geometry surfaces](#command-display-geometry) (`Alt+G`) shows or hides all of them. Open the window with [Geometry…](#command-display-geometry_window).

A surface file is looked up where OpenFOAM 14 looks for it: in `constant/geometry` if that folder exists, else in `constant/triSurface`. STL files, text or binary, and OBJ files are read. A file that can't be found or read is listed with the reason. Reading happens in the background, so a large file never holds up the window, and it never changes the dictionary.

"Import a file" adds a STEP, STL or OBJ file as a new `triSurface` entry: see [Import geometry](#geometry-import_window).

Surfaces are drawn see-through. Points, edges and faces projected onto them are shown where blockMesh will put them, and the move tool snaps to their corners, edges and faces while Ctrl is held.

<a id="geometry-import_window"></a>
### Import geometry

_Reads a STEP, STL or OBJ file and adds it to the dictionary's geometry_

Edges can be projected onto [geometry](glossary.md#glossary-geometry), and points snap to it. *File > Import geometry* reads a file for that; the view shows its sharp edges where it will be until you press Import.

**STL and OBJ** files are used as they are. They do not say which unit they were drawn in, so choose it and compare the size with that of the real part. Is it another unit than the dictionary's, the entry gets a `scale`; the file stays as it is.

**STEP** files hold exact shapes, which blockMesh cannot read: it projects onto triangles. So they are converted into an OBJ file, which goes into the case; the STEP file itself does not. "Largest deviation" says how far the triangles may be from the original faces. For another fineness, import the file again. The unit is that of the file. All bodies of an assembly are at their places, each a group of the OBJ file, together one geometry. Loose curves, drawings and colours are not read.

A file from outside the case is copied into its geometry folder, where blockMesh will find it. Nothing there is ever overwritten.

**Needs:** The file of the surface, its unit, and a name that is free.

<a id="command-display-geometry"></a>
### Geometry surfaces

_Show or hide the geometry surfaces_ \
Menu: View > Geometry surfaces · Keys: `Alt+G`

Shows or hides the [geometry](glossary.md#glossary-geometry) surfaces of the dictionary. Which surfaces are shown is chosen in the [Geometry window](#geometry-window).

<a id="command-display-geometry_window"></a>
### Geometry…

_Open or close the Geometry window: the surfaces, each shown or hidden_ \
Menu: View > Geometry…

Opens or closes the [Geometry window](#geometry-window), which lists the surfaces of the dictionary's [geometry](glossary.md#glossary-geometry) and shows or hides each.

## Checks and reports

<a id="reports-window"></a>
### Reports panel

_What the checks found: errors, warnings and notes_

The model is checked as you edit, and the reports panel lists what the checks found. [Errors](glossary.md#glossary-report) are what blockMesh would stop on, warnings what it accepts but would probably give a poor or unintended mesh, and notes are information only. The counts in the status bar open the panel.

The checks cover blocks that are broken or inside out, cell counts and grading that neighbouring blocks disagree on, cells that grow too fast or jump in size from one block to the next, patch problems, coupled patches that don't match, and edge shapes blockMesh can't use.

Click a report to select its element and bring it into view. The buttons at the top show or hide each kind of report.

Reports go away by themselves once their problem is solved: the checks run again after every edit, a report about an element leaves when the element is gone, and a save that failed is forgotten once the next one works. The × in front of a report (or a group) dismisses it: it leaves the list and the counts in this project, and stays dismissed when it is found again, also after the project is opened again. Once the problem is solved its dismissal is forgotten, so if it comes back it is shown again. Show dismissed at the end of the list brings the dismissed reports back. Short notices about what was just done, such as "Opened …", appear over the viewport; click one to close it.

<a id="mesh_quality-window"></a>
### Mesh quality

_What checkMesh would report for this mesh, and where the worst cells are_

Mesh > Mesh quality opens this dialog. It works out the cells as blockMesh would make them, without running OpenFOAM, and shows the values checkMesh would report for them. While it is open the values follow every edit, a moment after it; pale values are those from before the last change.

The [non-orthogonality](glossary.md#glossary-non_orthogonality) should stay under 70°, the [skewness](glossary.md#glossary-skewness) under 4 and the [aspect ratio](glossary.md#glossary-aspect_ratio) under 1000, and every cell needs a volume above zero. Faces between 70° and 90° are a warning: checkMesh counts them, but the mesh passes. The aspect ratio is left out while cells are turned inside out, as it means nothing for them. The line below the values says how many checks fail.

Below are the ten worst cells beyond a limit, some for each value, by their [block](glossary.md#glossary-block) and their place in it, counted from 1 along the [directions](glossary.md#glossary-block_direction) x1, x2 and x3. Click one to select its block and bring it into view. The view outlines the cells: magenta for non-orthogonality, light blue for skewness, yellow for the aspect ratio and red for the volume; a cell too small to see has a ring around it. It outlines up to 100 cells for each value.

A mesh of more than 5 million cells is worked out only when you ask for it. The checks of checkMesh on the topology and on wedge and empty patches are not made here, and patches that `mergePatchPairs` joins are taken as they are before that.

<a id="command-window-reports"></a>
### Reports panel

_Show or hide the reports panel_ \
Menu: View > Reports panel · Keys: `F9`

Shows or hides the [reports panel](#reports-window).

<a id="command-mesh-quality"></a>
### Mesh quality…

_Open or close the Mesh quality dialog: what checkMesh would report for this mesh_ \
Menu: Mesh > Mesh quality…

Opens the [Mesh quality dialog](#mesh_quality-window), or closes it when it is open: non-orthogonality, skewness, aspect ratio and volume of the cells blockMesh would make, and where the worst of them are.

**Needs:** Blocks whose cells meet. A mesh of more than 5 million cells is worked out only when you ask for it.

## The side panel

<a id="side_panel-window"></a>
### Side panel

_The legend, the tools, the open dialog, Relations and locks, the picked element and the inventory, beside the view_

The side panel holds, from the top: the [legend](#legend-window) of regions and patches; the Tool section, with the tools in families, one row each (Select: Box, Click; Transform mode: Geometry, Pivot, whether a transform moves the picked points or only the pivot it turns and scales about; Transform: Move, Rotate, Scale; Shape: Subdivide, Extrude, Revolve, which build or split blocks and need no pivot; Pattern: Mirror, Linear, Polar; Assign: Patch, Region), the selection mode (Auto, Points, Lines, Faces, Blocks), and the options of the tool in use (the [tool dialog](#tool_dialog-window), Subdivide, the Assign dialogs); the dialog that is open (Extrude, Revolve, Reference geometry, Pattern, Merge points, Split, Non-conformal couples, Project edges, Edit patch, Geometry, Templates, Reorder vertices, New patch group) and [Relations and locks](#relations-window); the Element section; and the [Inventory](#inventory-window) of the whole model, collapsed until you open it. History and Preferences stay windows of their own. It scrolls as one column, so a long dialog pushes the rest down instead of covering the model. Drag its edge to make it wider or narrower.

The Element section shows the one picked element (point, edge, face or block). Its measures take typed values at once, each one undo step: a point's position; a block's region, the position of its point 0 and its lengths along x1, x2 and x3 (a typed length moves the far corners along the block's edges); tabbing into a field selects its value. A control point of a curved edge picked on its own shows its position too, here and in the options of the Move tool. An edge's ends, midpoint and length and a face's centre are shown. Below them sits the element's editor: the [block editor](#edit_block-window), [face editor](#edit_face-window) or [edge editor](#edit_edge-window), for cells, grading, a face's patch and an edge's shape. What you change there waits, previewed in the view, until Apply; Cancel, [Leave the tool](#command-tool-select) (`Escape`) or picking another element drops it. Below that, Made of lists what the element is built from (a block's faces, edges and points), Part of what it belongs to (a point's edges, faces, blocks, patches and regions), and Next to the blocks that share a face with a block. Lists of three or fewer are open; the others open on a click. Resting the pointer on an entry lights it up in the view, clicking it picks it, and Shift and click adds it to the picked elements. With several elements picked the section asks you to pick one. When a dialog opens, the panel scrolls it into view.

One dialog shows at a time: opening another closes the one that was there, dropping its edits as Cancel would. Only the Variables dialog stays beside the others until it is closed. Every dialog has the same frame: its title with a × to close it, over a line. The × of a tool's options (Move, Rotate, Scale, Subdivide, Assign) leaves the tool, as clicking its lit button does; the × of the other dialogs closes them as Cancel would. Dialogs sit above the Element section.

The panel sits on the side of the view opposite its controls (the view cube, the axes and the tools): on the right, unless [Controls on the right](#command-window-controls_on_right) puts the controls there. [Side panel](#command-window-side_panel) hides it; the dialogs then float as windows, and the legend and tool dialog sit over the view.

<a id="inventory-window"></a>
### Inventory

_Every element of the model, by type or as a tree, and what is not in any block_

The Inventory section at the bottom of the side panel lists the whole model, so that no element goes missing. It starts collapsed; click its heading to open it. Its first line counts the points, edges, faces and blocks; if some of them are in no block, a second line says how many. blockMesh meshes blocks only, so a point, edge or face that is in no block is either the start of something not finished yet (a face not extruded yet) or left over.

By type lists the points, edges, faces, blocks, patches and regions, each in a folding list. Elements in no block are marked, and the heading of their list counts them.

By hierarchy shows the model as a tree: each region holds its blocks, a block its faces, a face its edges and an edge its two points. Patches hold their faces in the same way. Not in a block holds the points, edges and faces that are in no block.

Resting the pointer on an entry lights it up in the view, clicking it picks it (the Element section above then shows it), and Shift and click adds it to the picked elements or takes it out. Picked elements are highlighted in the lists. The section scrolls on its own when the lists are long.

<a id="command-window-side_panel"></a>
### Side panel

_Show or hide the side panel_ \
Menu: View > Side panel

Shows or hides the [side panel](#side_panel-window) beside the view, which holds the open dialog and Relations and locks. Hidden, they float as windows.

## Preferences

<a id="preferences-window"></a>
### Preferences

_How gui4blockMesh looks and works: display, units, navigation, keys, language_

The Preferences window sets how gui4blockMesh looks and works. Every change applies at once. Open it with [Preferences…](#command-edit-preferences) (`Ctrl+Comma`).

**General:** the display unit you see and type in, the unit the dictionary is written in, the significant digits of written coordinates, the OpenFOAM dialect, the language, and how many undo steps are kept. **Appearance:** the theme (dark, light, or as the system is set; dark and light also with high contrast), the size of the gizmos, which side of the view holds the controls, and the view cube and 3D gizmo. **Navigation:** the mouse layout, how orbiting turns, the up axis, and animated view changes. **Editing:** joining faces and blocks automatically, merging coincident points, anchoring placed points, checking while dragging, the cells of a new block, and what happens when an edit conflicts with [relations](glossary.md#glossary-relation). **Keys:** the keymap, and each command's keys.

Your settings apply to every project. On the General and Editing pages, a value can also be set for the open project alone; it is kept in gui4blockMesh's own record of the project, under `~/.gui4blockMesh`, not in the dictionary. A mark next to each row says whose value applies. "Apply as default" makes a page's project values your own, and "Use defaults" makes the project follow yours again. Appearance, navigation and keys are always your own.

While there are changes that are not exported, they are autosaved at the interval set on the General page, and once more on closing; see the [recovery dialog](#recovery-window).

<a id="command-edit-preferences"></a>
### Preferences…

_Open or close the Preferences: display, units, keys and language_ \
Menu: Edit > Preferences… · Keys: `Ctrl+Comma`

Opens or closes the [Preferences window](#preferences-window).

## Help

<a id="command-help-show"></a>
### Help on what is under the pointer

_Show the documentation of what is under the pointer_ \
Menu: Help > Help on what is under the pointer (keys only) · Keys: `F1`

Opens the Help window on what is under the pointer: a field, a button, a menu item, a window or the view. Where there is nothing with help, it opens the contents.

<a id="command-help-contents"></a>
### Help contents

_Show the contents of the help: the glossary and every command_ \
Menu: Help > Help contents

Opens the Help window on its contents: the glossary, the explanations of the reports by family, and every command, menu by menu.
