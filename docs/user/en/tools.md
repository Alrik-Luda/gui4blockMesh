# Tools

_Generated for gui4blockMesh 0.4.1_

<!-- Generated from the help texts by a test (src/user_docs.rs); do not edit by hand.
Rewrite with `GUI4BLOCKMESH_UPDATE_DOCS=1 cargo test -p gui4blockmesh user_docs`. -->

What each part of gui4blockMesh does, with its commands and their keys in the default keymap. Each window and command has its full text in the [Reference](reference.md); the words are explained in the [Glossary](glossary.md), and every report in [Reports](reports.md). Whole meshes from start to finish are in the [Tutorials](tutorials/README.md), ways through common tasks in [Workflows](workflows.md), and every key in [Keys and menus](keys.md).

## Files and history

### Welcome screen

The start screen appears while no dictionary is open. Start a new, empty [blockMeshDict](glossary.md#glossary-blockmeshdict) or one from a [template](glossary.md#glossary-template), written where you choose; open a blockMeshDict file; or open a case folder and let its dictionaries be found. Below are the dictionaries you opened recently; click one to open it again, or remove it from the list. [More](reference.md#welcome-window)

#### In-window options

- **Open a blockMeshDict…**: Any blockMeshDict: system/, system/<region>/, constant/polyMesh/, or a file meant for blockMesh -dict.
- **Open a case folder…**: Choose the case folder; its blockMesh dictionaries are found for you.
- **New blockMeshDict…**: An empty dictionary, written where you choose; then build it with Mesh > Create.
- **New from a template…**: A box, channel, O-grid or wedge to start from, written where you choose.
- **View a mesh from constant/**: Planned: reading meshes from constant/polyMesh.
- **Remove**: Remove it from the recent list

### File dialog

The file dialog chooses a file or a folder: type or edit the folder at the top, or go up with the parent folder button; click a folder in the list to go into it, or a file to take its name; when writing, type the file name at the bottom. [More](reference.md#file_dialog-window)

#### In-window options

- **Up**: Parent folder

### Which dictionary?

A case can hold more than one blockMeshDict: `system/blockMeshDict`, one per [mesh region](glossary.md#glossary-mesh_region) in `system/<region>/`, or an older one in `constant/polyMesh/`. This window lists those found in the case folder; choose the one to open. gui4blockMesh works on one dictionary at a time. [More](reference.md#file_dialog-case_choice_window)

### Export

The export dialog shows what will be written before it is: the target file, the result of the checks, and what else happens. Open it with [Export blockMeshDict…](reference.md#command-file-export) (`Ctrl+E`). [More](reference.md#export-window)

#### In-window options

- **Leave the program's own comments out**: Write a clean dictionary to hand on: without the steps, relations, locks and loose geometry the program keeps for itself

### Recovering unexported work

While a dictionary has changes that are not exported, gui4blockMesh autosaves them, every few minutes as set in the [Preferences](reference.md#preferences-window), and once more when you close the dictionary, open another or quit. This dialog appears when you open a dictionary that has such work waiting. [More](reference.md#recovery-window)

### History

The History window lists every kept step, from the oldest kept state on, and marks the step you are at. Click a step to go back or forward to it in one go. Open it with [History… (hold the undo key)](reference.md#command-edit-history), or by holding the key of [Undo](reference.md#command-edit-undo) (`Ctrl+Z`) or [Redo](reference.md#command-edit-redo) (`Ctrl+Shift+Z`). [More](reference.md#history-window)

### Steps

Every step has a row, the oldest on top. A line leads from a step to those that use what it made; a step that uses nothing starts a branch of its own. Rest the pointer on a step to see what it does, and click it to open it with its values. A full dot is a step that is carried out, an empty one a step that is not. [More](reference.md#step_tree-window)

#### In-window options

- **Tree**: The steps with lines from each one to those that use what it made
- **List**: The steps in their order, with what each one does
- **Opened file**: What was in the file when it was opened: units, variables, geometry and references, and its elements as steps below; click to show or fold them

### The dialog of a step

A value applies as soon as you leave its field, each as a step of its own to undo; the shape of an edge, a grading, a couple and a patch's name, type and groups wait for Apply. Points marked *picked* belong to an earlier step: change them there. Coordinates and [cells](glossary.md#glossary-cell_count) take [variables](reference.md#variables-window) and expressions and follow them. [More](reference.md#step_tree-step)

#### In-window options

- **by**: Whether the points go by this distance or to this place; to change it leaves them where they are
- **Anchor the points**: Relations leave these points where they are, as with every point that was typed or snapped

### Commands

| Command | Keys | Does |
|---|---|---|
| [New blockMeshDict…](reference.md#command-file-new_dictionary) | `Ctrl+N` | Start an empty blockMeshDict and choose where it will be written |
| [Open blockMeshDict…](reference.md#command-file-open_dictionary) | `Ctrl+O` | Open a blockMeshDict file |
| [Open case folder…](reference.md#command-file-open_case) | `Ctrl+Shift+O` | Open the blockMeshDict of an OpenFOAM case folder |
| [Import geometry…](reference.md#command-file-import_geometry) | – | Read a STEP, STL or OBJ file and add it to the geometry |
| [Export blockMeshDict…](reference.md#command-file-export) | `Ctrl+E` | Check the mesh and write it as a blockMeshDict |
| [Close dictionary](reference.md#command-file-close) | `Ctrl+W` | Close the dictionary and go back to the start screen |
| [Quit](reference.md#command-file-quit) | `Ctrl+Q` | Close gui4blockMesh |
| [Undo](reference.md#command-edit-undo) | `Ctrl+Z` | Take back the last edit, or the last change to the selection |
| [Redo](reference.md#command-edit-redo) | `Ctrl+Shift+Z`, `Ctrl+Y` | Do again what was last taken back |
| [History… (hold the undo key)](reference.md#command-edit-history) | – | Show every kept step, to go back or forward to any of them |

![The welcome screen](../images/tools/files-start-screen.png)

![Choosing among the dictionaries of a case](../images/tools/files-case-choice.png)

![The export dialog](../images/tools/files-export.png)

![The History window](../images/tools/files-history.png)

![Restoring unexported work](../images/tools/files-recovery.png)

![A pattern of blocks and the steps it was made with](../images/tools/step-tree.png)

![An opened dictionary with one block suppressed](../images/tools/step-tree-opened.png)

## The view

### Viewport

The viewport shows the mesh in 3D. Point at an element to see what it is, click to pick it, and drag to move the view or, with a transform tool on, the selection. [More](reference.md#viewport-window)

#### In-window options

- **Turn arrow, clockwise (by the view cube)**: Turn the view 90° clockwise
- **Turn arrow, counter-clockwise (by the view cube)**: Turn the view 90° counter-clockwise

### Views of the side panes

In the quad view (the space bar), each side pane shows one view, Top, Front and Right to start with. Right-click the name at the pane's top to choose another for it: one of the six standard views, the work plane (while one is set) or any reference plane, looked at straight on, orthographic, with the plane's axes right and up; Default gives the pane its first view back. The pane fits the model in its new view. A plane view follows its plane when the plane moves or turns; if the plane is deleted (or the work plane switched off), the pane goes back to its default view. Going back to the quad view turns every side pane to its own view again. [More](reference.md#view_gizmos-pane_view)

### Legend

The legend lists the [patches](glossary.md#glossary-patch) with the colours of their faces, and the [regions](glossary.md#glossary-cell_zone) when the view colours by region. Patches in a group are listed under it. [More](reference.md#legend-window)

#### In-window options

- **A patch row**: Select these faces (Shift: add or take out; right-click: more)
- **A region row**: Select these blocks (Shift: add them)

### Commands

| Command | Keys | Does |
|---|---|---|
| [Fit highlight, or all](reference.md#command-view-fit) | `F` | Fit the selection into the view; with nothing selected, the highlighted elements or all |
| [Fit all](reference.md#command-view-fit_all) | `Shift+F` | Fit the whole mesh into the view |
| [Home view](reference.md#command-view-home) | `H` | Go back to the home view |
| [Zoom in](reference.md#command-view-zoom_in) | `Plus`, `Equals` | Zoom in one step toward the middle of the view |
| [Zoom out](reference.md#command-view-zoom_out) | `Minus` | Zoom out one step |
| [Default camera angles > Front](reference.md#command-view-front) | `Alt+1` | Look at the mesh from the front |
| [Default camera angles > Back](reference.md#command-view-back) | `Alt+Shift+1` | Look at the mesh from the back |
| [Default camera angles > Right](reference.md#command-view-right) | `Alt+2` | Look at the mesh from the right |
| [Default camera angles > Left](reference.md#command-view-left) | `Alt+Shift+2` | Look at the mesh from the left |
| [Default camera angles > Top](reference.md#command-view-top) | `Alt+3` | Look at the mesh from the top |
| [Default camera angles > Bottom](reference.md#command-view-bottom) | `Alt+Shift+3` | Look at the mesh from below |
| [Default camera angles > Work plane](reference.md#command-view-work_plane_view) | – | Look straight at the work plane, orthographic, with its axes right and up |
| [Default camera angles > Turn 90° clockwise](reference.md#command-view-turn_clockwise) | – | Turn the view a quarter turn clockwise about the viewing direction |
| [Default camera angles > Turn 90° counter-clockwise](reference.md#command-view-turn_counter_clockwise) | – | Turn the view a quarter turn counter-clockwise about the viewing direction |
| [Quad view (the pane under the cursor alone)](reference.md#command-view-quad) | `Space` | Switch between one view and four; in four views, show the one under the pointer alone |
| [Orthographic](reference.md#command-view-orthographic) | `O` | Switch between perspective and orthographic projection |
| [Lock rotation](reference.md#command-view-lock_rotation) | `Alt+L` | Stop or allow orbiting; while orbiting is locked, the orbit gesture pans |
| [Next orbit mode (keys only)](reference.md#command-view-next_orbit_mode) | `Alt+Shift+L` | Switch to the next orbit mode: trackball, or turntable with X, Y or Z up |
| [Skeleton (points and lines)](reference.md#command-display-skeleton) | `F5` | Draw the mesh as points and lines only |
| [Surface](reference.md#command-display-surface) | `F6` | Draw the outer faces of the mesh as solid surfaces |
| [X-ray](reference.md#command-display-xray) | `F7` | Draw the faces see-through, so that blocks inside can be seen and picked |
| [Internal faces in X-ray](reference.md#command-display-internal_faces) | `F8` | Show or hide the faces between blocks in X-ray |
| [Cell divisions](reference.md#command-display-divisions) | `F4` | Show or hide the cell divisions on the block faces |
| [Origin](reference.md#command-display-origin) | – | Show or hide the mark at the world origin |
| [World axes](reference.md#command-display-world_axes) | – | Show or hide the faint world axes through the origin |
| [Work plane > Off](reference.md#command-view-work_plane_off) | – | No work plane: new geometry goes on the plane facing you, lined up with the world axes |
| [Work plane > XY plane](reference.md#command-view-work_plane_xy) | – | Draw new geometry on the XY plane through the origin, snapped to its grid |
| [Work plane > YZ plane](reference.md#command-view-work_plane_yz) | – | Draw new geometry on the YZ plane through the origin, snapped to its grid |
| [Work plane > ZX plane](reference.md#command-view-work_plane_zx) | – | Draw new geometry on the ZX plane through the origin, snapped to its grid |
| [Work plane > Picked reference plane](reference.md#command-view-work_plane_picked) | – | Draw new geometry on the picked reference plane, snapped to its grid; pick one plane first |
| [Colour by region](reference.md#command-display-colour_by_region) | `F3` | Colour the outer faces by region instead of by patch, or back |
| [Full screen](reference.md#command-window-fullscreen) | `F11` | Switch full screen on or off |
| [View cube (keys only)](reference.md#command-window-view_cube) | – | Show or hide the view cube |
| [3D view: axes (keys only)](reference.md#command-window-axes) | – | Show the axes as the orientation mark of the 3D view |
| [3D view: view ball (keys only)](reference.md#command-window-view_ball) | – | Show the view ball as the orientation mark of the 3D view |
| [Controls on the right (keys only)](reference.md#command-window-controls_on_right) | – | Swap the sides of the viewport for the controls and the information |
| [Animated view changes (keys only)](reference.md#command-window-transitions) | – | Animate camera moves, or jump straight to the new view |
| [Side views shown alone stay fixed (keys only)](reference.md#command-window-side_views_fixed) | – | Keep a side view shown alone fixed, or let rotating it switch to the 3D view |

![A dictionary opened, with a point under the pointer](../images/tools/view-opened.png)

![The quad view](../images/tools/view-quad.png)

![The quad view with the Top pane showing reference plane Plane1 straight on, chosen from the menu of the pane's name](../images/tools/view-quad-plane.png)

![Skeleton](../images/tools/view-skeleton.png)

![X-ray](../images/tools/view-xray.png)

![Cell divisions](../images/tools/view-divisions.png)

![Colour by region](../images/tools/view-colour-by-region.png)

![The view ball](../images/tools/view-ball.png)

## Selecting

A click picks what is under the pointer, a box picks what lies inside it, and the selection filter decides which kind of element is found. Picking every point of an edge, face or block selects that element too, as an [implied element](glossary.md#glossary-implied_element).

### Commands

| Command | Keys | Does |
|---|---|---|
| [Selection mode > Auto](reference.md#command-selection-filter_auto) | `0` | Pick whatever lies nearest the pointer: point, edge, face or block |
| [Selection mode > Points](reference.md#command-selection-filter_points) | `1` | Pick points only |
| [Selection mode > Lines](reference.md#command-selection-filter_lines) | `2` | Pick edges only |
| [Selection mode > Faces](reference.md#command-selection-filter_faces) | `3` | Pick faces only |
| [Selection mode > Blocks](reference.md#command-selection-filter_blocks) | `4` | Pick blocks only |
| [Select > Box](reference.md#command-tool-box) | `B` | Select with a box, or go back to the select tool |
| [Select > Box, toggling](reference.md#command-tool-box_toggle) | `Shift+B` | Toggle the selection of what a box encloses, or go back to the select tool |
| [Select > Lasso select (later)](reference.md#command-tool-lasso) | – | Select with a lasso (not available yet) |
| [Leave the tool (keys only)](reference.md#command-tool-select) | `Escape` | Go back to the select tool; in a tool dialog, leave only the dialog; during a drag, cancel only the drag |
| [Select > Select all](reference.md#command-selection-all) | `A` | Pick every element of the current kind |
| [Select > Select none](reference.md#command-selection-none) | `Shift+A` | Select nothing |
| [Select > Invert selection](reference.md#command-selection-invert) | `I` | Pick the elements of the current kind that are not selected, and let go of the rest |
| [Select > Make implied explicit](reference.md#command-selection-make_explicit) | `Shift+I` | Turn the implied elements of the current kind into picked ones |

![Faces picked, one more under the pointer](../images/tools/select-faces.png)

![Points that imply faces and a block](../images/tools/select-implied.png)

![Box select](../images/tools/select-box.png)

## Moving, rotating, scaling

### Tool dialog

The tool dialog takes typed values for the transform tools: in the Tool section of the [side panel](reference.md#side_panel-window), or below the legend over the view while the panel is hidden. Go into it with [Tool dialog](reference.md#command-transform-dialog) (`Tab`). [More](reference.md#tool_dialog-window)

#### In-window options

- **Move to origin**: Puts the pivot at the origin (0, 0, 0), so the selection rotates and scales about it. Only the pivot moves.
- **Local coordinates**: Work along the picked face's, plane's or edge's own axes instead of the world's (L)
- **to geometry surfaces**: Onto a vertex, else an edge, else the face of a geometry surface under the cursor. Points of the model come first.

### Commands

| Command | Keys | Does |
|---|---|---|
| [Transform > Move](reference.md#command-transform-move) | `M` | Move the selection, or go back to the select tool |
| [Transform > Rotate](reference.md#command-transform-rotate) | `R` | Rotate the selection, or go back to the select tool |
| [Transform > Scale](reference.md#command-transform-scale) | `S` | Scale the selection, or go back to the select tool |
| [Transform > Lock to X axis](reference.md#command-transform-lock_x) | `X` | Lock the transform to the X axis, or free it |
| [Transform > Lock to Y axis](reference.md#command-transform-lock_y) | `Y` | Lock the transform to the Y axis, or free it |
| [Transform > Lock to Z axis](reference.md#command-transform-lock_z) | `Z` | Lock the transform to the Z axis, or free it |
| [Transform > Lock to YZ plane](reference.md#command-transform-lock_yz) | `Shift+X` | Lock the transform to the YZ plane, or free it |
| [Transform > Lock to XZ plane](reference.md#command-transform-lock_xz) | `Shift+Y` | Lock the transform to the XZ plane, or free it |
| [Transform > Lock to XY plane](reference.md#command-transform-lock_xy) | `Shift+Z` | Lock the transform to the XY plane, or free it |
| [Transform > Local coordinates](reference.md#command-transform-local_coordinates) | `L` | Move, rotate and scale along the picked face's, plane's or edge's own axes (L) |
| [Transform > Pivot](reference.md#command-transform-edit_pivot) | `P` | Move the pivot instead of the selection, or back |
| [Transform > Tool dialog](reference.md#command-transform-dialog) | `Tab` | Go into the tool's dialog at its first field, or out of it |

### What the tools need

| Tool | Needs |
|---|---|
| [Transform > Move](reference.md#command-transform-move) | Something picked. Points that are projected onto geometry stay where they are. The step goes on with the picks that are left, and with all pieces of one that was cut earlier. If its pivot is on a point, it needs that point. |
| [Transform > Rotate](reference.md#command-transform-rotate) | As [Move](reference.md#command-transform-move) (`M`). |
| [Transform > Scale](reference.md#command-transform-scale) | As [Move](reference.md#command-transform-move) (`M`). Reference planes and axes alone have no size to scale. |

![The move tool](../images/tools/transform-move.png)

![Transform mode Pivot: the move dialog places the pivot, with Move to origin](../images/tools/transform-pivot.png)

![The rotate tool, locked to z](../images/tools/transform-rotate-locked.png)

![The scale tool](../images/tools/transform-scale.png)

![A value typed in the tool dialog](../images/tools/transform-tool-dialog.png)

![Dragging a point while holding Ctrl](../images/tools/transform-snap.png)

![The move tool in local coordinates on a slanted face: the gizmo along the face's own axes, its y on the normal, the pivot at the face's centre](../images/tools/transform-local.png)

## Creating

New points, edges, faces and blocks are made from what is selected, or at the pointer when nothing is. Extrude grows new blocks out of picked faces.

### Extrude

After [Extrude](reference.md#command-create-extrude) (`E`), the step's dialog shows the new [blocks](glossary.md#glossary-block)' depth and their [cells](glossary.md#glossary-cell_count) along the extrusion. It opens again with a click on the step in the [step tree](reference.md#step_tree-window). A value applies as soon as you leave its field, as a change of the step: a new depth moves the outer faces along the extrusion, a new count goes on through every block that shares that direction, and all later steps follow. The new outer faces are picked, so a transform tool can move them as well. [More](reference.md#extrude-window)

#### In-window options

- **Depth**: How far the new blocks reach out of the faces; a new depth moves their outer faces
- **Cells along**: Cells of the new blocks along the extrusion; every block sharing that direction follows

### Revolve

Mesh > Shape > Revolve ([Revolve](reference.md#command-create-revolve) (`Shift+E`)) opens the Revolve dialog for the picked points, edges and faces. A face sweeps into a ring of blocks, an edge into a band of faces, a point into a chain of arcs, one per segment, all turning the same angle. Blocks are not revolved: pick their faces. An edge that is a side of a picked face, or a point that is a corner of a picked edge or face, sweeps with it. [More](reference.md#revolve-window)

#### In-window options

- **Segments**: How many blocks along the turn; each turns the same angle
- **Cells per segment**: Cells of each new block along the turn

### Reference geometry

Mesh > Reference geometry opens this dialog. A reference plane or axis is not meshed: it is a guide to draw on, snap to and hold points against. Pick what it is made from first (points, edges, faces, other reference planes and axes), then choose Plane or Axis. The dialog lists the ways the picks allow, the likeliest first, as SolidWorks offers them: [More](reference.md#references-window)

#### In-window options

- **Plane or axis**: Make a plane or an axis
- **Made by**: How the picks make it; the ways they allow, the likeliest first
- **flip**: Turn the plane's normal or the axis round
- **Name**: Its name, unique among the references

### Commands

| Command | Keys | Does |
|---|---|---|
| [Create > Vertex](reference.md#command-create-vertex) | `Alt+V` | Create a point at the placement point |
| [Create > Edge](reference.md#command-create-edge) | `Alt+E` | Create an edge: from two new points, from one point, or between two |
| [Create > Face](reference.md#command-create-face) | `Alt+F` | Create a face: from nothing, from three or four points, or from edges |
| [Create > Block](reference.md#command-create-block) | `Alt+B` | Create a block: from nothing, from eight points, from two faces or from a closed shell |
| [Shape > Extrude](reference.md#command-create-extrude) | `E` | Grow a block out of each picked face, along its normal |
| [Shape > Revolve](reference.md#command-create-revolve) | `Shift+E` | Sweep the picked points into arcs, edges into faces and faces into rings of blocks about an axis; an edge on the axis makes wedges |
| [Reference geometry…](reference.md#command-mesh-reference_geometry) | – | Make a reference plane or axis from what is picked: offset, at an angle, through points, and more |
| [Snap to plane](reference.md#command-mesh-snap_to_plane) | – | Move the picked points straight onto the picked reference plane, or the work plane |
| [Lock to plane](reference.md#command-mesh-lock_to_plane) | – | Snap the picked points onto the reference plane and keep them on it, even when it moves |
| [Close faces and blocks automatically (keys only)](reference.md#command-create-join_automatically) | – | Close faces and blocks by themselves: an edge that closes a loop makes a face, a face that closes a shell makes a block |
| [Delete](reference.md#command-edit-delete) | `Delete`, `Backspace` | Delete the picked elements, and what can't exist without them |

### What the tools need

| Tool | Needs |
|---|---|
| [Create > Vertex](reference.md#command-create-vertex) | An open dictionary; nothing has to be picked. |
| [Create > Edge](reference.md#command-create-edge) | Up to two picked points that no edge joins yet; a missing end is a new point. The step needs all of its picked points. |
| [Create > Face](reference.md#command-create-face) | Three or four corners that are not on one line, from picked points or edges, and no face there yet. The step needs all of its picks. |
| [Create > Block](reference.md#command-create-block) | Eight points, two faces or a closed shell of faces that give a proper block or wedge, and no block there yet. The step needs all of its picks. |
| [Shape > Extrude](reference.md#command-create-extrude) | Picked faces with three or four corners that are not between two blocks. The step goes on with the picks that are left, and with all pieces of one that was cut earlier. |
| [Shape > Revolve](reference.md#command-create-revolve) | Picked points, edges, or outer or loose faces that make something when turned: a face must not lie across the axis, an edge or a point not on it. Each segment turns by less than 180°. The step goes on with what is left of the picks, but needs the edge or the reference axis it turns about. |
| [Reference geometry…](reference.md#command-mesh-reference_geometry) | Picked points, edges, faces or references that give a plane or an axis the way you choose, and a free name. The step needs all of them, and the plane or axis follows them. |
| [Snap to plane](reference.md#command-mesh-snap_to_plane) | Picked points, and a picked reference plane or a work plane. The step goes on with the points that are left, but needs the reference plane. |
| [Lock to plane](reference.md#command-mesh-lock_to_plane) | Picked points and a reference plane. The step goes on with the points that are left, but needs the plane. |
| [Delete](reference.md#command-edit-delete) | Something picked. The step goes on with the picks that are left, and with all pieces of one that was cut earlier. |

![A new block and the block editor](../images/tools/create-block.png)

![Faces extruded](../images/tools/create-extrude.png)

![The outlet's faces about to be revolved a quarter turn in three segments; their bottom edge is on the axis, so the blocks are wedges](../images/tools/create-revolve.png)

![The Reference geometry dialog with an outlet face picked: an offset plane previewed, and an axis made before along x](../images/tools/reference-geometry.png)

![A reference plane turned 30° about x as the work plane: its grid, with every fifth line stronger and its axes strongest](../images/tools/work-plane.png)

![View > Default camera angles > Work plane: looking straight at the tilted work plane, orthographic, with its axes right and up](../images/tools/work-plane-view.png)

## Editing elements

### Block editor

The block editor, in the Element section of the [side panel](reference.md#side_panel-window), sets how a picked [block](glossary.md#glossary-block) is divided into cells: the [cell count](glossary.md#glossary-cell_count) and the [grading](glossary.md#glossary-grading) in each of its three [directions](glossary.md#glossary-block_direction), x1, x2 and x3. It shows whenever one block is picked; [Edit block…](reference.md#command-create-edit_block) and [Edit element…](reference.md#command-mesh-edit_element) (`F2`) pick the selected block and bring the section into view. The picked block shows which way its directions run. Its [region](glossary.md#glossary-cell_zone) is set above the editor, in the Element section, and applies at once. [More](reference.md#edit_block-window)

#### In-window options

- **ratio**: Expansion ratio: the last cell over the first. A negative number is taken as the inverse: -2 gives 0.5

  The ratio is for the whole edge, not from one cell to the next: with 20 cells, a ratio of 10 makes each cell about 13 % longer than the one before. The line below the row shows the first and last cell size.

- **start**: Small cells at the start, growing into a uniform core

  Type the first cell size to the left before you click. The start is the end at the block's point 0. Half of the cells grow from the first cell size to the size of the core, so the step into the core is smooth.

- **both**: Small cells at both ends, a uniform core in between

  Type the first cell size to the left before you click. Each end gets 30 % of the cells, growing from the first cell size to the size of the core, so the step into the core is smooth.

- **end**: Small cells at the end, growing out of a uniform core

  Type the first cell size to the left before you click. The end is the one away from the block's point 0. Half of the cells grow from the first cell size to the size of the core, so the step into the core is smooth.

- **length**: Share of the length (blockMesh scales the shares to add up to 1)

  Shares of 1, 2 and 1 give a quarter, a half and a quarter of the length, the same as 0.25, 0.5 and 0.25.

- **cells**: Share of the cells (scaled like the lengths, then rounded)

  Shares of 1, 3 and 1 on 50 cells give 10, 30 and 10 cells. The segment with the largest share takes what the rounding leaves over.

- **+ segment**: Add a segment after the last, like it
- **Preview in the view**: Shows the cell counts and grading as edited in the view before Apply, with the cell divisions drawn

  Nothing changes until Apply; Cancel or clearing the box shows the mesh as it is again. The same box is in the face editor.

- **🗑 (a segment)**: Remove this segment
- **edge grading**: Grade each of the four edges of a direction on its own (edgeGrading); each edge carries over to the blocks sharing it

  Each direction then shows its four edges, named by their points, each with a row of its own. The cell count stays with the direction.

- **edge by edge**: The four edges are graded differently; kept as it is unless you choose one ratio or segments, or switch on edge grading
- **Cell count of an edge (shown only)**: The cell count belongs to the block's direction: set it in the block editor
- **region**: The block's region, written as its cell zone; empty for none

  Blocks with the same region name end up in one cell zone. The name must be a single word.

- **Region list**: Choose an existing region

### Face editor

The face editor, in the Element section of the [side panel](reference.md#side_panel-window), shows the picked [face](glossary.md#glossary-face) whenever one face is picked; [Edit face…](reference.md#command-mesh-edit_face) and [Edit element…](reference.md#command-mesh-edit_element) (`F2`) pick the selected face and bring the section into view. [More](reference.md#edit_face-window)

### Edge editor

The edge editor, in the Element section of the [side panel](reference.md#side_panel-window), shows the picked [edge](glossary.md#glossary-edge) whenever one edge is picked: its shape and, if it belongs to a block, its [grading](glossary.md#glossary-grading). [Edit edge…](reference.md#command-mesh-edit_edge) and [Edit element…](reference.md#command-mesh-edit_element) (`F2`) pick the selected edge and bring the section into view. [More](reference.md#edit_edge-window)

#### In-window options

- **Radius: Set**: The arc takes this radius, on the side it bulges to now

  The ends stay where they are, and the arc keeps going the short or the long way round. A radius shorter than half the distance between the ends can't be reached.

- **Flip (the arc)**: Bulge to the other side
- **+ point**: A point between the last one and the end, on the curve
- **🗑 (a point)**: Remove this point
- **Spread … points evenly**: Puts this many points evenly along the curve as it is now

  The curve keeps its course; only the points move along it. Useful after dragging points unevenly.

- **Grading arrow (in the view)**: The arrow on the edge shows which way the grading runs

  The grading runs from the tail to the head: an expansion ratio above 1 makes the cells grow toward the head.

- **Flip (the grading)**: Turn the grading round: it runs from the other end

  A ratio of 4 run from the other end is the same as 0.25 from this one.

- **Edit block…**: The cell count belongs to the block's direction

  Picks a block of this edge, so the block editor shows it; there the count of its direction is set for all the blocks along it.

### Commands

| Command | Keys | Does |
|---|---|---|
| [Edit element…](reference.md#command-mesh-edit_element) | `F2` | Show what is selected in the Element section: a block, else a face, else an edge |
| [Edit block…](reference.md#command-create-edit_block) | – | Show the selected block in the Element section: cell counts, grading, region |
| [Edit face…](reference.md#command-mesh-edit_face) | – | Show the selected face in the Element section: patch, cell counts and grading |
| [Edit edge…](reference.md#command-mesh-edit_edge) | – | Show the selected edge in the Element section: its shape and grading |

### What the tools need

| Tool | Needs |
|---|---|
| [Edit block…](reference.md#command-create-edit_block) | One block. The step needs the whole block: if an earlier step cuts it, its cells and gradings are not set. |
| [Edit face…](reference.md#command-mesh-edit_face) | One face. If an earlier step cuts it, all its pieces get the patch; its cells and gradings need the whole block. |
| [Edit edge…](reference.md#command-mesh-edit_edge) | One edge. If an earlier step cuts it, all its pieces get a straight or projected shape; a curve or a grading needs the whole edge. |

![Edit block with segments](../images/tools/edit-block.png)

![A count changed and not applied yet: the view previews it, Apply and Cancel wait below](../images/tools/edit-block-pending.png)

![Edit face](../images/tools/edit-face.png)

![Edit edge on an arc](../images/tools/edit-edge-arc.png)

## Edge shapes

### Project edges

The Project edges window chooses the [geometry](glossary.md#glossary-geometry) that the picked edges follow. Open it with [Project onto geometry…](reference.md#command-mesh-edge_project). [More](reference.md#edge_shape-project_window)

### Commands

| Command | Keys | Does |
|---|---|---|
| [Edge shape > Straight](reference.md#command-mesh-edge_straight) | – | Make the picked edges straight again |
| [Edge shape > Arc](reference.md#command-mesh-edge_arc) | – | Make the picked edges arcs |
| [Edge shape > Spline](reference.md#command-mesh-edge_spline) | – | Make the picked edges splines through points along them |
| [Edge shape > Poly-line](reference.md#command-mesh-edge_polyline) | – | Make the picked edges poly-lines through points along them |
| [Edge shape > B-spline](reference.md#command-mesh-edge_bspline) | – | Make the picked edges B-splines near points along them |
| [Edge shape > Project onto geometry…](reference.md#command-mesh-edge_project) | – | Project the picked edges onto geometry, chosen in a window |
| [Edge shape > Copy to the matching edges](reference.md#command-mesh-edge_copy_shape) | – | Give the picked edge's shape to the matching edges |

### What the tools need

| Tool | Needs |
|---|---|
| [Edge shape > Straight](reference.md#command-mesh-edge_straight) | Picked edges. The step goes on with the picks that are left, and with all pieces of one that was cut earlier. |
| [Edge shape > Arc](reference.md#command-mesh-edge_arc) | At least one picked edge. The step leaves out an edge that was cut earlier, as the curve was meant for the whole. |
| [Edge shape > Spline](reference.md#command-mesh-edge_spline) | At least one picked edge. The step leaves out an edge that was cut earlier, as the curve was meant for the whole. |
| [Edge shape > Poly-line](reference.md#command-mesh-edge_polyline) | At least one picked edge. The step leaves out an edge that was cut earlier, as the curve was meant for the whole. |
| [Edge shape > B-spline](reference.md#command-mesh-edge_bspline) | At least one picked edge. The step leaves out an edge that was cut earlier, as the curve was meant for the whole. |
| [Edge shape > Project onto geometry…](reference.md#command-mesh-edge_project) | Picked edges and one or two geometries. The step goes on with the picks that are left, and with all pieces of one that was cut earlier. |
| [Edge shape > Copy to the matching edges](reference.md#command-mesh-edge_copy_shape) | One picked edge of a block. The step needs the whole edge. |

![The menu of an edge](../images/tools/edge-menu.png)

![A new spline with its diamonds](../images/tools/edge-spline.png)

![A spline shaped by moving its middle point](../images/tools/edge-spline-shaped.png)

![An arc in Edit edge, to be given to the matching edges](../images/tools/edge-arc-copy.png)

![The arc on all four edges of the direction](../images/tools/edge-arcs-copied.png)

![The Project edges window](../images/tools/edge-project.png)

![An edge projected onto a sphere](../images/tools/edge-projected.png)

## Relations, locks and anchors

### Relations and locks

The Relations and locks window keeps the shape of the mesh as you edit, like the constraints of a CAD sketch. Open it with [Relations and locks…](reference.md#command-mesh-relations). [More](reference.md#relations-window)

#### In-window options

- **Anchor points**: No relation moves an anchored point; only you do.

  Points you type in or snap to something are anchored by themselves. Release anchors frees the picked points again.

- **Degrees of freedom**: Free directions the related points and arc points can still move in without breaking a relation or lock. Fully defined takes a chain of relations back to a lock or an anchored point.
- **over-defined**: It says nothing the relations and locks above it do not already say; remove it or one of them.
- **How free the followers are**: How free its followers still are
- **Swap**: Turn the roles round: the first follower stays, the reference follows

  If the relation was not met, the new followers move to meet it; if they can't, nothing changes.

- **Flip**: Now smooth: the curve carries on through the point. Flip: it turns back there (a cusp)
- **Flip**: Now a cusp: both edges leave the point the same way. Flip: smooth through it
- **Flip**: Now start pairs with start. Flip: start pairs with end
- **Flip**: Now start pairs with end. Flip: start pairs with start

### Variables

Mesh > Variables opens this dialog. A variable is a name with a number or an expression of other variables, such as `L` with `0.3` and `H` with `L/2`. They are written at the top of the blockMeshDict, a number as `L 0.3;` and an expression as `H #calc "$L / 2";`, in the order they depend on each other. [More](reference.md#variables-window)

#### In-window options

- **Name**: The variable's name, as the dictionary writes it after $
- **Value or expression**: A number, or an expression of the other variables such as 2*L + 0.1
- **Remove**: Remove this variable; refused while something still uses it

### Commands

| Command | Keys | Does |
|---|---|---|
| [Relations > Relations and locks…](reference.md#command-mesh-relations) | – | Open or close the Relations and locks window |
| [Variables…](reference.md#command-mesh-variables) | – | Name numbers and expressions to use in any number field |
| [Relations > Lock in place](reference.md#command-mesh-lock) | – | Lock the picked elements in place |
| [Relations > Unlock](reference.md#command-mesh-unlock) | – | Take the locks off the picked elements |
| [Relation marks](reference.md#command-display-relation_marks) | – | Show or hide the marks of relations and locks |

### What the tools need

| Tool | Needs |
|---|---|
| [Relations and locks](reference.md#relations-window) | Picks that fit the relation, as its button says when the pointer rests on it, and that can meet it together with the relations and locks there are. The step needs all of its elements whole: it is not carried out if one is gone or was cut earlier. Points can be anchored and released one by one. |
| [Variables…](reference.md#command-mesh-variables) | Names of letters, digits and `_`, and expressions that can be worked out. A variable that a step uses cannot be removed. |
| [Relations > Lock in place](reference.md#command-mesh-lock) | Picked points, edges, faces or blocks. The step goes on with the picks that are left, and with all pieces of one that was cut earlier. |
| [Relations > Unlock](reference.md#command-mesh-unlock) | Picked elements. The step goes on with the picks that are left, and with all pieces of one that was cut earlier. |

![The Relations and locks window with two parallel edges](../images/tools/relations-window.png)

![A move of a locked point, refused with the reason](../images/tools/relations-refused.png)

![Driving dimensions in the view: a distance across the first block, its length along x, and the angle at the taper's corner; double-click a value to change it](../images/tools/dimensions.png)

![The Variables dialog with two numbers and an expression, and a corner of the outlet picked: its x given by the variable L](../images/tools/variables.png)

## Patches and regions

### Assign patch

Assign patch puts boundary [faces](glossary.md#glossary-face) into [patches](glossary.md#glossary-patch). Open it with [Patch](reference.md#command-mesh-assign_patch) (`P`): the selection filter switches to faces, and the window stays open while you pick faces as usual, by clicking or with a box. [More](reference.md#patch_editor-assign_patch_window)

### Assign region

Assign region puts [blocks](glossary.md#glossary-block) into [regions](glossary.md#glossary-cell_zone); blockMesh writes each region as a cell zone. Open it with [Region](reference.md#command-mesh-assign_region) (`Shift+P`): the selection filter switches to blocks, and the window stays open while you pick blocks as usual. [More](reference.md#patch_editor-assign_region_window)

### Patch editor

The patch editor changes one [patch](glossary.md#glossary-patch): its name, its [type](glossary.md#glossary-patch_type) and the groups it belongs to. Open it from the legend: right-click a patch row and choose Edit…. For the [default patch](glossary.md#glossary-default_patch) it sets the name and type that faces in no patch get. The same menu deletes a patch; its faces then go to the default patch. [More](reference.md#patch_editor-window)

#### In-window options

- **patch**: A plain boundary: inlets, outlets, open sides.
- **wall**: A wall (wall functions and wall distance use it).
- **empty**: The front and back of a 2D mesh (one cell across).

  Give it every face parallel to the plane of the flow, on both sides; the mesh is one cell thick between them.

- **symmetryPlane**: A flat plane of symmetry.
- **symmetry**: Symmetry on a surface that need not be flat.
- **wedge**: The sides of an axisymmetric wedge (one cell across).

  Two wedge patches, one on each side of a thin slice of a few degrees about the axis; the mesh is one cell thick around it.

- **cyclic**: Couples its faces one to one with the neighbour patch's, through a transform: periodic sides, or a coincident interface for a fan or baffle jump.

  Both patches need the same number of faces. With the transform set to automatic, OpenFOAM works out the rotation or shift between them from their faces.

- **cyclicSlip**: A cyclic whose points slide along the interface when the mesh moves.
- **mapped**: Takes values from another patch (here or in another region), such as a recycled inlet.

  Name the neighbour patch, and its region when it lies in another mesh.

- **mappedWall**: A wall that exchanges values with another patch: coupled walls between regions or the two sides of a thermal baffle.
- **mappedInternal**: Takes values from the cells at an offset from its faces, such as a developed inlet.
- **mappedExtrudedWall**: A wall coupled with a region extruded from it (a film or a thermal baffle region).
- **Other…**: Any other OpenFOAM 14 type word, written as typed.
- **Couple both sides**: The neighbour gets the same type naming this patch, with the inverse transform; a former partner is freed

  Without it, give the neighbour a matching type yourself: OpenFOAM 14 stops when a cyclic's neighbour is not cyclic, or when the two transforms disagree.

- **Work out from the geometry**: Fills in the transform OpenFOAM 14 finds from the faces of the two patches (keeping a given axis and centre)

  OpenFOAM checks that the transform carries the centre of one side onto the centre of the other. The checks here do the same before you export.

- **Region**: neighbourRegion: the region the values come from; empty for this mesh

  A mesh region of a multi-region case, such as the solid next to this fluid. Its patch is then chosen under "patch of that region".

### New group

Patches can belong to groups (`inGroups`), so that a case can set boundary conditions for the whole group at once instead of patch by patch. This window names a new group for the patches it was opened for: from a patch row in the legend, or from the right-click menu on faces in the Assign patch window, where it takes the patches of the picked faces. [More](reference.md#patch_editor-new_group_window)

### Non-conformal couples

Non-conformal couples join two [patches](glossary.md#glossary-patch) whose faces need not match, such as the sliding interface around a rotating part. OpenFOAM 14 does not do this in blockMesh. blockMesh builds the two sides as plain `patch` or `wall`, and the utility createNonConformalCouples couples them afterwards, from `createNonConformalCouplesDict`. The export writes that dictionary beside the blockMeshDict. Open the window with [Non-conformal couples…](reference.md#command-mesh-non_conformal_couples). [More](reference.md#couples-window)

#### In-window options

- **Name**: createNonConformalCouples names the coupled patches <name>_on_<patch>

  One word, used by no other couple.

### Commands

| Command | Keys | Does |
|---|---|---|
| [Assign > Patch](reference.md#command-mesh-assign_patch) | `P` | Open or close the Assign patch window on the selected faces |
| [Assign > Region](reference.md#command-mesh-assign_region) | `Shift+P` | Open or close the Assign region window on the selected blocks |
| [Non-conformal couples…](reference.md#command-mesh-non_conformal_couples) | – | Open the Non-conformal couples window |
| [Assign (in an Assign window) (keys only)](reference.md#command-assign-assign) | `Enter` | Put the picked faces or blocks into the chosen patch or region |
| [Unassign (in an Assign window) (keys only)](reference.md#command-assign-unassign) | `U` | Take the picked faces out of their patches, or the picked blocks out of their region |
| [New patch or region (in an Assign window) (keys only)](reference.md#command-assign-new) | `N` | Start a new patch or region, at its name field |

### What the tools need

| Tool | Needs |
|---|---|
| [Patch editor](reference.md#patch_editor-window) | The patch, and a free name if you change it; a coupled type also needs the partner patch. The step needs the patch. |
| [Assign > Patch](reference.md#command-mesh-assign_patch) | Picked outer or loose faces; faces between two blocks are left out. A new patch needs a free name. The step goes on with the picks that are left, and with all pieces of one that was cut earlier. It needs the patch, if an earlier step makes it. |
| [Assign > Region](reference.md#command-mesh-assign_region) | Picked blocks and the name of the region. The step goes on with the picks that are left, and with all pieces of one that was cut earlier. |
| [Non-conformal couples…](reference.md#command-mesh-non_conformal_couples) | Two different patches and a free name. The step needs both patches. |

![The Assign patch window](../images/tools/patches-assign.png)

![The Assign region window](../images/tools/patches-assign-region.png)

![The menu of a patch in the legend](../images/tools/patches-legend-menu.png)

![A cyclic patch in the patch editor](../images/tools/patches-editor-cyclic.png)

![Two cyclic sides that no longer match](../images/tools/patches-cyclic-mismatch.png)

![The Non-conformal couples window](../images/tools/patches-couples.png)

## Mesh tools

### Pattern

Pattern copies what is selected: every selected point, and every line, face and block whose points are all selected. Open it with [Mirror](reference.md#command-mesh-mirror), [Linear](reference.md#command-mesh-linear_pattern) or [Polar](reference.md#command-mesh-polar_pattern); the window can switch between the three. [More](reference.md#replicate-window)

#### In-window options

- **Handles in the view**: Or drag the round handle in the view; the square one turns the direction
- **one instance apart**: Each copy starts where the one before ends and shares its points

  The spacing is then the length of the selection along the direction, so the copies form one connected run.

- **Full rotation**: All the way round: the copies (or segments) and the original share the circle evenly
- **Angle between copies**: The turn from one copy (or segment) to the next; the angle to the last one follows
- **Angle between original and last copy**: The turn from the original to the last copy (or the end of the last segment); the angle between them follows
- **pick**: Click an edge or a reference axis in the view to take its axis: a straight edge's line, an arc's circle axis
- **Adapt the copies**: The copies take the cell counts of the blocks they meet; every block sharing those directions follows
- **Adapt the existing blocks**: The blocks already there take the copies' cell counts; every block sharing those directions follows
- **Don't join: thin wall**: The copies keep their own points on these faces, so each side has its own face: a thin wall inside the domain, to be given a wall patch

### Merge points

Merge points joins the selected [points](glossary.md#glossary-point). Open it with [Merge points…](reference.md#command-mesh-merge_points). [More](reference.md#merge_points-window)

### Subdivide tool

Subdivide cuts [blocks](glossary.md#glossary-block) in two. Switch the tool on with [Subdivide](reference.md#command-mesh-subdivide) (`Ctrl+R`), then point at an edge of a block: a ring shows where the cut would run. Click to cut there, or press on the edge and drag along it to move the ring before letting go. [More](reference.md#subdivide-window)

### Split

Split cuts the mesh along a plane into two sides that touch but don't share points. The faces between them become a pair of [patches](glossary.md#glossary-patch) lying on each other, `<name>_a` on the near side and `<name>_b` on the side the normal points to: an interface for a fan, a baffle or a sliding part. Open it with [Split (interface)…](reference.md#command-mesh-split). [More](reference.md#split-window)

#### In-window options

- **Handles in the view**: Or drag the round handle in the view; the square one turns the plane
- **Uncoupled (patch)**: Two plain patches: couple them later, for example non-conformally with createNonConformalCouples after blockMesh.
- **Coupled (cyclic)**: A cyclic pair without transform: the flow passes as if the sides were connected, and jump conditions (fan, porous baffle) can be set on it.
- **Baffle, coupled walls (mappedWall)**: Two walls that exchange values with each other, for a thermal baffle.
- **Baffle, plain walls (wall)**: Two walls: a thin solid baffle.
- **Non-conformal couple (after blockMesh)**: Two plain patches coupled by createNonConformalCouples after blockMesh (written to createNonConformalCouplesDict): the cells on the two sides need not match, as for a sliding or rotating interface.

### Templates

The Templates window adds a [ready-made mesh](glossary.md#glossary-template). The templates are sorted into four groups: building blocks (from a box and O-grids to a pipe bend, an annulus, a sphere and a torus), benchmark cases with published reference data (from the lid-driven cavity and the backward-facing step to the NACA 0012, the wall-mounted cube, the FDA nozzle and one blade passage each of NASA Rotor 37 and Rotor 67), applications (Venturi tube, orifice plate, nozzle, labyrinth seal, ribbed channel, wind tunnel), and blockMesh techniques (the axisymmetric wedge, multi-grading, the curved edge types, cyclic patches). Templates still to come are listed greyed out under "Planned" in their group. [More](reference.md#templates-window)

#### In-window options

- **Create…**: Choose where the new blockMeshDict goes; it opens at once
- **Insert**: Put it into the open model, one undo step

### Reorder vertices

Reorder vertices takes the eight corners of a [block](glossary.md#glossary-block) in another order. Nothing moves: only which corner is point 0, and so which way the [directions](glossary.md#glossary-block_direction) x1, x2 and x3 run. The cell counts and grading go with their directions. Open it on one selected block with [Reorder vertices (advanced)…](reference.md#command-mesh-reorder_vertices_advanced). [More](reference.md#templates-reorder_window)

### Commands

| Command | Keys | Does |
|---|---|---|
| [Pattern > Mirror](reference.md#command-mesh-mirror) | – | Mirror the picked blocks across a plane |
| [Pattern > Linear](reference.md#command-mesh-linear_pattern) | – | Copy the picked blocks along a direction |
| [Pattern > Polar](reference.md#command-mesh-polar_pattern) | – | Copy the picked blocks about an axis |
| [Merge points…](reference.md#command-mesh-merge_points) | – | Open the Merge points window, to join points that lie close together |
| [Shape > Subdivide](reference.md#command-mesh-subdivide) | `Ctrl+R` | Switch the Subdivide tool on or off: cut a ring of blocks in two |
| [Join blocks](reference.md#command-mesh-join_blocks) | `Ctrl+J` | Join the two picked blocks into one |
| [Split (interface)…](reference.md#command-mesh-split) | – | Split the mesh along a plane into a pair of coincident patches |
| [Templates…](reference.md#command-mesh-templates) | – | Open the Templates window, to add a ready-made mesh |
| [Reorder vertices](reference.md#command-mesh-reorder_vertices) | – | Reorder the corners of the selected blocks: right side out, directions near +X, +Y, +Z |
| [Reorder vertices (advanced)…](reference.md#command-mesh-reorder_vertices_advanced) | – | Open the Reorder vertices window on the selected block, to choose the order |

### What the tools need

| Tool | Needs |
|---|---|
| [Pattern > Mirror](reference.md#command-mesh-mirror) | Something picked and a plane. No copy may lie exactly on a block that is there. The step goes on with what is left of the picks, but needs the edge or the reference the plane was taken from. |
| [Pattern > Linear](reference.md#command-mesh-linear_pattern) | Something picked and a direction. No copy may lie exactly on a block that is there. The step goes on with what is left of the picks. |
| [Pattern > Polar](reference.md#command-mesh-polar_pattern) | Something picked and an axis. No copy may lie exactly on a block that is there. The step goes on with what is left of the picks, but needs the edge or the reference axis it goes about. |
| [Merge points…](reference.md#command-mesh-merge_points) | Two or more points, close enough together if you merge by distance. No block may collapse further than to a wedge. The step goes on as long as two of the points are left. |
| [Shape > Subdivide](reference.md#command-mesh-subdivide) | An edge of a block. Its ring has to go on through every block it meets and must not cut one twice. The step needs the whole edge. |
| [Join blocks](reference.md#command-mesh-join_blocks) | Two blocks that share a face with four corners, in the same region, with side faces in the same patches, and that give one proper block. The step needs both blocks. |
| [Split (interface)…](reference.md#command-mesh-split) | A plane that crosses every block it meets in four edges of one direction, with blocks on both sides, and two free patch names. The step cuts whatever the plane meets by then. |
| [Templates…](reference.md#command-mesh-templates) | A place where no block of the template lies exactly on one that is there. |
| [Reorder vertices](reference.md#command-mesh-reorder_vertices) | Picked blocks. The step goes on with the picks that are left, and with all pieces of one that was cut earlier. |
| [Reorder vertices (advanced)…](reference.md#command-mesh-reorder_vertices_advanced) | One block, and two different axes for x1 and x2. |

![Pattern, polar](../images/tools/tools-replicate-polar.png)

![A mirror whose copy would meet the core on a face with other cell counts: the three ways on](../images/tools/tools-pattern-cells-differ.png)

![Merge points](../images/tools/tools-merge-points.png)

![Subdivide](../images/tools/tools-subdivide.png)

![Split](../images/tools/tools-split.png)

![Templates](../images/tools/tools-templates.png)

![A box from the templates](../images/tools/templates-inserted.png)

![Reorder vertices](../images/tools/tools-reorder.png)

## Geometry

### Geometry

The Geometry window lists the surfaces of the dictionary's [geometry](glossary.md#glossary-geometry) entries: shapes such as a box, sphere, cylinder or plane, and surface files. Each row says what it was read from and has its own switch for showing it in the view; [Geometry surfaces](reference.md#command-display-geometry) (`Alt+G`) shows or hides all of them. Open the window with [Geometry…](reference.md#command-display-geometry_window). [More](reference.md#geometry-window)

#### In-window options

- **Import a file…**: Pick a STEP, STL or OBJ file: it becomes a triSurface entry. A file from outside the case is copied into its geometry folder, where blockMesh looks for it.

### Import geometry

Edges can be projected onto [geometry](glossary.md#glossary-geometry), and points snap to it. *File > Import geometry* reads a file for that; the view shows its sharp edges where it will be until you press Import. [More](reference.md#geometry-import_window)

#### In-window options

- **Unit of the file**: The unit the file was drawn in; it does not say so itself. Look at the size below: it has to be that of the real part
- **Size**: The box round the file, as large as it will be in the mesh
- **Largest deviation**: How far the triangles may be from the original faces. Smaller is more exact and gives more triangles; keep it well below the height of the first cell at a wall
- **Import**: Put the file into the case's geometry folder and add it to the dictionary's geometry

### Commands

| Command | Keys | Does |
|---|---|---|
| [Geometry surfaces](reference.md#command-display-geometry) | `Alt+G` | Show or hide the geometry surfaces |
| [Geometry…](reference.md#command-display-geometry_window) | – | Open or close the Geometry window: the surfaces, each shown or hidden |

### What the tools need

| Tool | Needs |
|---|---|
| [Import geometry](reference.md#geometry-import_window) | The file of the surface, its unit, and a name that is free. |

![The Geometry window](../images/tools/geometry-window.png)

![A STEP file about to be imported, its edges in the view](../images/tools/geometry-import.png)

## Checks and reports

### Reports panel

The model is checked as you edit, and the reports panel lists what the checks found. [Errors](glossary.md#glossary-report) are what blockMesh would stop on, warnings what it accepts but would probably give a poor or unintended mesh, and notes are information only. The counts in the status bar open the panel. [More](reference.md#reports-window)

#### In-window options

- **Errors, Warnings, Notes**: Show or hide these reports
- **A report row**: Click to show it in the viewport
- **Dismiss a report**: Dismiss: hide this report (or this group) in this project until its problem is solved and comes back
- **Show dismissed**: Bring the dismissed reports back into the list
- **A notice**: Click to close
- **Report counts in the status bar**: Show the reports panel

  The counts are the errors, warnings and notes the checks found, in their colours; they are grey while there are none.

- **Units in the status bar**: How the dictionary scales its coordinates, then the unit lengths are shown in (metres unless the dictionary or you name another); right-click to show them in another unit

  The unit chosen here is the open project's own, as on the General page of the Preferences; with no dictionary open it is your default.

- **Up axis in the status bar**: The world axis that points up in the view; right-click to choose another

  The views stand upright around it. In a turntable orbit it is also the axis the view turns about. The axes in the corner of the view offer the same menu.

### Mesh quality

Mesh > Mesh quality opens this dialog. It works out the cells as blockMesh would make them, without running OpenFOAM, and shows the values checkMesh would report for them. While it is open the values follow every edit, a moment after it; pale values are those from before the last change. [More](reference.md#mesh_quality-window)

#### In-window options

- **Show the worst cells**: Outline the worst cells in the view, over the model
- **Calculate**: Work out this mesh even though it is large; it can take a while and a lot of memory

### Commands

| Command | Keys | Does |
|---|---|---|
| [Reports panel](reference.md#command-window-reports) | `F9` | Show or hide the reports panel |
| [Mesh quality…](reference.md#command-mesh-quality) | – | Open or close the Mesh quality dialog: what checkMesh would report for this mesh |

### What the tools need

| Tool | Needs |
|---|---|
| [Mesh quality…](reference.md#command-mesh-quality) | Blocks whose cells meet. A mesh of more than 5 million cells is worked out only when you ask for it. |

![The reports panel](../images/tools/reports-panel.png)

![The block of a report, selected and in view](../images/tools/reports-focused.png)

![The Mesh quality dialog on a channel whose top was pulled sideways, and the worst cells outlined](../images/tools/mesh-quality.png)

## The side panel

### Side panel

The side panel holds, from the top: the [legend](reference.md#legend-window) of regions and patches; the Tool section, with the tools in families, one row each (Select: Box, Click; Transform mode: Geometry, Pivot, whether a transform moves the picked points or only the pivot it turns and scales about; Transform: Move, Rotate, Scale; Shape: Subdivide, Extrude, Revolve, which build or split blocks and need no pivot; Pattern: Mirror, Linear, Polar; Assign: Patch, Region), the selection mode (Auto, Points, Lines, Faces, Blocks), and the options of the tool in use (the [tool dialog](reference.md#tool_dialog-window), Subdivide, the Assign dialogs); the dialog that is open (Extrude, Revolve, Reference geometry, Pattern, Merge points, Split, Non-conformal couples, Project edges, Edit patch, Geometry, Templates, Reorder vertices, New patch group) and [Relations and locks](reference.md#relations-window); the Element section; and the [Inventory](reference.md#inventory-window) of the whole model, collapsed until you open it. History and Preferences stay windows of their own. It scrolls as one column, so a long dialog pushes the rest down instead of covering the model. Drag its edge to make it wider or narrower. [More](reference.md#side_panel-window)

### Inventory

The Inventory section at the bottom of the side panel lists the whole model, so that no element goes missing. It starts collapsed; click its heading to open it. Its first line counts the points, edges, faces and blocks; if some of them are in no block, a second line says how many. blockMesh meshes blocks only, so a point, edge or face that is in no block is either the start of something not finished yet (a face not extruded yet) or left over. [More](reference.md#inventory-window)

#### In-window options

- **By type**: List every element by its type: points, edges, faces, blocks, patches, regions
- **By hierarchy**: Show the model as a tree: regions hold blocks, blocks faces, faces edges, edges points

### Commands

| Command | Keys | Does |
|---|---|---|
| [Side panel](reference.md#command-window-side_panel) | – | Show or hide the side panel |

![The Element section with a point picked: its position and what it is part of](../images/tools/element-point.png)

![The Inventory by type, with the list of points opened at the point just picked](../images/tools/inventory-by-type.png)

![The Inventory by hierarchy: the way from the region through a block, a face and an edge to the point just picked](../images/tools/inventory-tree.png)

## Preferences

### Preferences

The Preferences window sets how gui4blockMesh looks and works. Every change applies at once. Open it with [Preferences…](reference.md#command-edit-preferences) (`Ctrl+Comma`). [More](reference.md#preferences-window)

#### In-window options

- **Apply as default**: Make this page's values your defaults for every project
- **Use defaults**: This project follows your defaults again on this page
- **Source mark: own value**: This project's own value applies. Click to use your default instead.
- **Source mark: own value, same as the default**: This project's own value applies (the same as your default). Click to follow your default.
- **Source mark: default**: Your default applies. Change the value to set this project's own.
- **Display unit**: What you see and type in everywhere; the model stays in metres underneath

  "As the dictionary has it" shows the dictionary's own unit when it names one (`units [mm];`), and metres otherwise: a bare factor such as `scale 0.1` names no unit. The status bar always says which unit is shown.

- **Write-back unit**: The scale the dictionary gets on export
- **Significant digits**: Digits kept of every written coordinate, counted from the size of the whole model, so small geometry keeps its detail in any unit and leftover rounding (such as 0.00000000000000287) is written as 0
- **Variables on export**: Write the dictionary with its variables and expressions, or with every expression worked out to a number. The Export dialog starts with this and can differ for one export
- **Comments on export**: Keep the steps, relations, locks and loose geometry in the dictionary as comments, or write a clean one without them. The Export dialog starts with this and can differ for one export
- **Interface size**: The size of the whole interface: text, menus, windows, panels and the regions and patches legend
- **Gizmo size**: A magnifier for the transform gizmo, the view axes, view cube and view ball, and the direction marks
- **Close faces and blocks**: A new edge that closes a loop makes the face, a new face that closes a shell makes the block
- **Merge coincident points**: A point dropped exactly onto another (as a Ctrl snap does) merges into the one already there
- **Anchor placed points**: A point you type or snap into place is anchored: relations never move it, only you do. Anchor and release by hand in the Relations window
- **Check while dragging**: Off: the check runs when the drag ends (faster on big models)
- **Cells of a new block**: Per direction, where no neighbouring block decides
- **Edits that conflict with relations**: When the relations between edges cannot give way to an edit. A broken relation is removed (undo brings it back), and the notice names it. Locks never break.
- **Area relations: largest aspect ratio**: How far an area relation (fixed, equal or ratio of areas) may stretch a face to keep its area: the mean length of one pair of opposite sides over the other's. An edit that would stretch a face further is refused, and the notice says which face; a face already past the limit may stay so
- **Area relations: smallest corner angle**: How far an area relation may close a corner of a face to keep its area. An edit that would close a corner further is refused, and the notice says which face; a face already past the limit may stay so
- **reset all**: Give every action the keys of the base preset again
- **Key button**: Click, then press the new key
- **none**: Leave it without a key
- **reset**: The base preset's keys again

### Commands

| Command | Keys | Does |
|---|---|---|
| [Preferences…](reference.md#command-edit-preferences) | `Ctrl+Comma` | Open or close the Preferences: display, units, keys and language |

![The preferences](../images/tools/preferences.png)

![The Navigation tab of the preferences](../images/tools/preferences-navigation.png)

![The Editing tab of the preferences](../images/tools/preferences-editing.png)

![The Keys tab of the preferences](../images/tools/preferences-keys.png)

## Help

The Help window shows the full text of what is under the pointer, or its contents: the glossary, the explanations of the reports, and every command.

### Commands

| Command | Keys | Does |
|---|---|---|
| [Help on what is under the pointer (keys only)](reference.md#command-help-show) | `F1` | Show the documentation of what is under the pointer |
| [Help contents](reference.md#command-help-contents) | – | Show the contents of the help: the glossary and every command |

![The Help window](../images/tools/help-window.png)

![The explanation of a report](../images/tools/help-report-explanation.png)
