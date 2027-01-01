# Changelog

_Last changed: 2027-01-01_

All notable changes, newest first. Versions follow [semantic versioning](https://semver.org);
before 1.0, minor versions may change behaviour.

## [Unreleased]

## [0.4.1] - 2027-01-01

Fixes for 0.4.0, a set of tutorials, and two additions: importing geometry, which one of the
tutorials uses, and the mesh quality. Files of 0.4.0 open as before. Work of
0.4.1 that was saved but not exported cannot be recovered with 0.4.0.

### Fixed

- A file opens with all its steps and with everything in the order it was written. Before, about
  3 in 100 files with many edits opened with blocks or patch faces in another order, without
  their steps, or with a suppressed step on again. With an area relation a file can still open
  with one step more, which puts points back where the file has them.
- New patches stay in the order they were made; those of a template or of Split went to their
  alphabetical place until the file was opened again.
- A new dictionary takes the write-back unit of the preferences as its own while it is empty, so
  variables are in the unit that will be written. Before, `L` with `20` in a new file in
  millimetres was 20 metres.
- A point typed in the step that creates it (Create > Vertex, Edge, Face, Block) is anchored, as
  one typed anywhere else.
- Cutting a spline, poly-line or B-spline edge keeps its curve.
- A region typed in the block editor is taken over when the field is left.
- Split leaves the shapes of edges alone that belong to faces of the other side.
- Join blocks turned the grading of one block round when the blocks were picked in the other
  order.
- Merge points takes every face that vanishes out of its patch.
- A lock on a projected face of no block is there again after opening the file.
- A block blockMesh would refuse is reported as an error before the export.
- A curved edge or a projected face that belongs to no block is kept in a comment of the
  dictionary. blockMesh stopped at such an edge.
- Moving only what is locked no longer makes a step that does nothing.
- The notice about how far an area relation may reshape a face names the place where that is
  changed: the dialog of the relation's step.
- `Esc` during a drag takes it back.
- Damaged files no longer stop the program or fill the memory: variables that double each
  other, arcs of huge angles, autosaves whose mesh does not fit together. More than 100 000
  cells along an edge are reported as an error.
- German: the filters of the reports panel and a few other texts.
- Cyclic pairs whose cells do not meet, `wedge` patches that are not flat, askew or in a
  coordinate plane, and `mergePatchPairs` whose patches do not touch are reported before the
  export.
- So are a face that belongs to more than two blocks and a curved edge without any length.
- Edits with relations of areas, picking many faces and redrawing large meshes are faster.
- On Linux, the D-Bus library is updated: messages from other programs could cut the connection or
  use up memory (RUSTSEC-2026-0724, -0740, -0741, -0752).

### Tutorials and documentation

- Eight tutorials, in English and German, each with pictures in its language: a backward-facing
  step, a pipe bend with wall layers, flow past a cylinder, an aerofoil in a C-grid, a nozzle
  with variables, repairing a dictionary, a CAD part, and the small turbine, rewritten for
  today's tools. Their cases are in `docs/user/examples`; each was meshed with OpenFOAM 14.
- Getting started and the workflows are there in German too, and all German pages show German
  pictures.

### New

- Mesh > Mesh quality… shows what checkMesh would report for the mesh, without running OpenFOAM:
  non-orthogonality, skewness, aspect ratio and cell volumes, with what is beyond checkMesh's
  limits. It follows every edit, lists the worst cells and outlines them in the view.
- File > Import geometry… reads STEP, STL and OBJ files. The view shows the file's sharp edges
  where it will be, and the window its size, before anything is added.
- STEP files, assemblies included, are converted to triangles as finely as you ask and go into
  the case as an OBJ file, since blockMesh projects onto triangles.
- STL and OBJ files: choose the unit they were drawn in. If it is not the dictionary's, the entry
  gets a `scale`.
- Fit all shows the geometry while there is no mesh yet.
- The list of steps stays with the newest one.
- A control point of a curved edge picked on its own shows its position, in the Element section
  and in the options of the Move tool; typing another moves it there.
- The Variables dialog stays open while others come and go.
- `Enter` on a coordinate a point has already anchors the point there.

## [0.4.0] - 2026-12-25

### Step tree

- A panel on the left shows the steps the mesh was made with, and which builds on which. Rest
  the pointer on a step to see what it does, click it to change its values, right-click it to
  suppress it, bring it back or hide what it made. Every edit is a step: creating, extruding,
  moving, deleting, patterns and cuts, edge shapes, cells and gradings, patches and regions,
  references, templates, relations, locks and non-conformal couples.
- What was in an opened file is steps too, one per vertex, block, edge shape, patch and
  relation, folded away by kind: switch a single block off, or type another place for a vertex.
- The panel shows the steps as a tree with lines, or as a list with what each one does.
- A new value of a variable carries all steps out again; a new name goes into every step that
  uses it. A variable a step uses cannot be removed.
- Moving, turning or scaling the same elements again goes on with the same step. A click on
  such a step takes its tool up again.
- A pattern gets more or fewer copies, a revolve other segments, a cut another place, and
  what was built on them stays. A later step works on the pieces of what an earlier one cut.
- The shape of an edge goes along when an earlier step moves, turns or stretches the edge.
- A reference plane or axis follows the elements it was made from. A patch or a reference
  renamed in its step is renamed in the later steps too.
- An inserted template can be given other sizes later.
- A relation goes on acting on the steps after it; suppressed, they stay and what followed it
  no longer moves along. A relation an edit ends is removed by a step of its own before it.
- A relation of areas keeps the limits it was made with (largest stretch, smallest corner
  angle); the preferences are for new ones.
- The Help window and the user documentation say what each tool needs, and what its step cannot
  do without.
- Revolve says why it cannot be done: no axis direction, an angle of 0, too few segments, or
  nothing proper about the axis.
- A block's length typed as 0 or less is refused with a warning instead of being ignored.
- Creating, copying and merging elements and exporting are many times faster on large meshes.
- The steps are kept in the dictionary as comments and are there again when it is opened. If
  the file was changed outside the program, they follow it as far as they can.
- Export dialog and Preferences: leave out all comments the program writes for itself, for a
  clean file to hand on.

### New platforms, languages and downloads

- macOS: every release has `gui4blockMesh-macos-universal.zip`, an app for Apple Silicon and
  Intel Macs (macOS 11 or newer, not signed). On a Mac the program names the keys `Cmd` and
  `Option`, and a failed start or a crash shows a message box.
- German interface (Preferences > General > Language: Deutsch): every text of the program in
  German: menus, buttons and window texts, hover tips and hints, the Help window with the
  glossary and the explanations of the reports, the reports and notices, and the status bar.
  The crash report stays English, as it goes to files and the terminal.
- German user documentation in `docs/user/de/`: tools, reference, glossary, reports and keys,
  generated from the German texts like the English pages. The English pages moved to
  `docs/user/en/`; the pictures stay in `docs/user/images/`.
- Every download contains `THIRD-PARTY-LICENSES.txt`, the licence texts of the libraries and
  fonts inside the program.

### Templates

- Templates: the window sorts them into building blocks, benchmark cases, applications and
  blockMesh techniques, and resting the pointer on a name shows a turning preview of its mesh,
  cells included (flat 2D templates face-on). New: pipe bend, T-junction of square ducts, and
  five benchmark cases at the proportions of their publications, named in the window: the
  lid-driven cavity (Ghia et al. 1982), the backward-facing step (Driver & Seegmiller 1985),
  the zero-pressure-gradient flat plate (NASA TMR), the DFG cylinder in a channel (Schäfer &
  Turek 1996) and the NACA 0012 in a C-grid (Ladson 1988). Nine more benchmarks: the square
  cylinder (Lyn et al. 1995), the wall-mounted cube (Martinuzzi & Tropea 1993, 3D), the bump in
  a channel (NASA TMR), the asymmetric planar diffuser (Buice & Eaton 1997), the conical
  diffuser (Azad 1996) and the FDA nozzle (2011) as axisymmetric wedges, the dam break (Martin &
  Moyce 1952), the Sod shock tube (1978) and the forward-facing step at Mach 3 (Woodward &
  Colella 1984). Building blocks: annulus, reducer, duct with rounded corners, sphere and torus.
  Techniques: boundary-layer channel (multi-grading), curved edges and a periodic channel
  (cyclic). Applications: Venturi tube and orifice plate (ISO 5167), convergent-divergent
  nozzle, labyrinth seal, rib-roughened channel and a 2D wind tunnel with a model. Seven more
  are listed as planned.
- Templates of NASA's transonic rotors: one blade passage of Rotor 37 (Reid & Moore 1978) and of
  Rotor 67 (Strazisar et al. 1989), from their published blade sections, hub and casing: an
  H-grid along the blade with one layer of blocks per blade section and cyclic sides one pitch
  apart. The tip gap is left out.
- The Pipe template is gone: it was the O-grid (1 + 4). Both O-grids now have the patches inlet,
  outlet and wall.

### Modelling

- Variables (Mesh > Variables…): names with a number or an expression of other variables,
  written at the top of the blockMeshDict (`L 0.3;`, `H #calc "${L}/2";`). Every field that
  holds a number takes a number, a variable (`L` or `$L`) or an expression; anything else is
  refused with an error and the previous value stays. A point's coordinates, a block's cell
  counts and a dimension's value keep the expression and follow the variable; it is written
  into the dictionary (`$L` or a `#calc` entry), so changing a variable in the file changes the
  mesh. Other fields calculate it once. Expressions mean what OpenFOAM's compiler makes of
  them, in the program as in the file: a number without a decimal point is a whole number, so
  with `n 3;`, `$n / 2` is 1. A dictionary's own expressions are read and written that way and
  show in the fields they give, cell counts included. A dimension with an expression drives the
  points it moves through their coordinates, the only thing blockMesh reads. Changing a
  variable in the dialog applies when its field is left and moves everything using it, in one
  undo step; a new name is carried into every expression. An export writes the variables or
  numbers only: Preferences > General > Variables on export, and for one export in its dialog.
  Opening a dictionary keeps its variables and where they are used, instead of writing plain
  numbers (scoped names such as `$domain/xMax`, `#include` and `#eval` are still worked out to
  numbers, with a warning). The
  written form is tested with OpenFOAM 14, also after a variable is changed in the file.
- Revolve (Mesh > Shape > Revolve, Shift+E) sweeps the picks about an axis: points into chains of
  arcs, edges into bands of faces (triangles where an end is on the axis) and faces into
  rings of blocks (wedge blocks where an edge is on the axis), split into equal segments
  over a full rotation or a given angle. The view shows the result before Apply.
- Pattern > Polar and Revolve share their axis and angle rows: "pick" takes the axis from the
  next edge or reference axis clicked in the view, and with "Full rotation" off, the angle
  between copies (segments) and the angle to the last one are linked, so that changing
  either changes the other.
- Reference geometry (Mesh > Reference geometry…): planes and axes that are not meshed,
  made from the picks the way SolidWorks makes them. Planes: offset, parallel through a
  point, at an angle about a line, three points, line and point, mid plane, normal to a
  line, or a world plane. Axes: along an edge, two points, two planes, normal to a plane
  through a point, an arc's axis, or a world axis. They are drawn in the view, picked by
  their frame or line, moved and turned with Move and Rotate (Scale leaves them), deleted,
  listed in the Inventory and kept in the blockMeshDict as comments.
- A work plane (View > Work plane): the XY, YZ or ZX plane through the origin, or a picked
  reference plane at any angle. Its grid is drawn in the view, and with nothing picked new
  points, edges and faces go under the cursor on it, snapped to the grid, lined up with the
  plane's axes.
- Mesh > Snap to plane moves the picked points straight onto the picked reference plane (or
  the work plane). Mesh > Lock to plane also keeps them there with the new relation On a
  plane: later edits keep them on it, and moving or turning the plane takes them along.
- Local coordinates for the transform tools (L, or Local coordinates in the tool dialog):
  move, rotate and scale along a picked face's own axes (the up axis on its normal, the
  pivot at its centre), a reference plane's, or an edge's or reference axis's. The gizmo,
  the axis and plane locks, grid snapping along a lock and the dialog's Δ, angle and factor
  fields follow; points alone stay in world coordinates.
- Driving dimensions, as relations (Relations and locks > Dimension, Angle): the distance
  between two points in space or along X, Y or Z (signed), and the angle between two edges
  (in degrees, read at the corner they share). They start at what the model measures; a new
  value in the list moves the model to it, and the solver keeps it through later edits.
  They are drawn in the view with their values (a dashed line, an arc at the corner);
  double-click a value to type a new one there.
- Area relations (Relations > Faces > Area): Fixed keeps a face's area, Equal gives the
  other picked faces the first face's area, Ratio keeps the second face's area a multiple of
  the first's. The area is the surface blockMesh spans between the face's edges, curved
  edges and all; the sides are free to follow. An edit that would squash a face past the new
  limits under Preferences > Editing (aspect ratio 100:1, corner 10°) is refused, naming the
  face and the limit, and can break the area like any relation conflict. A length ratio
  (Relations > Edges > Length: Ratio) keeps straight edges and arcs in proportion. Areas
  and ratios are written in the view and edited there with a double-click, and kept in the
  dictionary's comments like the other relations.
- Move to origin in the move dialog while the pivot is edited: puts the pivot at (0, 0, 0).

### Checks and reports

- Checks: a `symmetryPlane` patch that is not one plane is an error (blockMesh refuses it), cells
  more than 1000 times longer than wide are a warning (checkMesh fails them), and reading a file
  with a second curved edge between the same two points reports it and keeps the first
  (blockMesh refuses such a file).
- Pattern checks before it joins copies to existing blocks: where a shared face would get
  different cell counts, it lists those faces and asks whether to adapt the copies, adapt
  the existing blocks, or not join them and leave a thin wall.
- Reports settle by themselves: a report about an element leaves once the element is gone,
  and a failed save is forgotten once the next one works.
- Reports can be dismissed with the × in front of each line (or group). A dismissed report
  stays out of the list and the counts in this project, also after reopening, until its
  problem is solved; Show dismissed brings them back.

### View and dialogs

- An Inventory at the bottom of the side panel lists the whole model, by type (points,
  edges, faces, blocks, patches, regions) or as a tree (region, block, face, edge, point;
  patches; and what is in no block). Points, edges and faces in no block are counted and
  marked. Entries light up their element in the view and pick it on a click; picking an
  element anywhere opens the Inventory's way to it.
- An Extrude dialog: right after Extrude faces, the new blocks' depth and their cells along
  the extrusion, each applied as you type it. It replaces the depth field the block editor
  showed after an extrusion.
- Tool section: a new row, Shape, holds Subdivide, Extrude and Revolve, the actions that
  build or split blocks and need no pivot; Transform keeps Move, Rotate and Scale.
- Every dialog has a × in its title again; on a tool's options it leaves the tool. The
  Close buttons at the bottom of some dialogs are gone.
- Geometry, Templates, Reorder vertices and New patch group open in the side panel like
  the other dialogs; History and Preferences stay windows of their own.
- View > Default camera angles > Work plane looks straight at the work plane, at whatever
  angle, in orthographic, with the plane's axes right and up.
- In the quad view, right-click a side pane's name to choose what it shows: any standard
  view, the work plane or a reference plane straight on. A plane view follows its plane; a
  pane whose plane is gone goes back to its default view.
- Zooming in stays smooth: while the view moves, the faces' hidden-line buffer and the
  geometry surfaces are drawn at half resolution when a full drawing would be slow, and in
  full once the view rests. Frames while zooming into a large case took a quarter of the
  time in our measurements.
- A preference, Typed tool values: apply at once (on by default). Switched off, values
  typed in the move, rotate and scale dialogs wait until Apply, the next stop for Tab
  after the last field; a move or a scale applies as one step.
- Tabbing into a field selects its value, so a new one can be typed straight over it.

### Numbers and corrections

- Written dictionaries no longer carry rounding dust such as `-0.00000000000000287`:
  lengths too small for the model's size are written as 0, and quarter turns, half turns
  and mirrors across planes such as the 45° plane copy exact coordinates exactly.
- Angles, gradings and fractions computed by the program are written without rounding dust
  (`90` instead of `90.00000000000001`); values typed or read from a file are written as
  they were. A reference plane at a quarter turn to another is exactly perpendicular.
- Numbers read the same everywhere: the status bar's cursor position shows `(0.5 0 -1)`
  instead of `(0.500000 0.000000 -1.000000)`, and no number shows as `-0`.
- Two points are the same place by one measure everywhere (the checks, Pattern, Merge,
  snapping), taken from the model's own size, also for a model far from the origin.
- A point made from the keyboard (Alt+V and the like) goes under the cursor even when the
  window system briefly loses track of the pointer, as reported on Windows, where new
  points landed at the origin or on the last one.
- Corrected: Tab in the move, rotate and scale dialogs skipped a field (from x straight to
  z).

## [0.3.0] - 2026-12-11

- Side panel on the right: the legend, the tools in rows by family (Select, Transform
  mode, Transform, Pattern, Assign, with the selection mode), the open dialog, and
  Relations and locks. View > Side panel switches it off; dialogs then float as before.
- Element section in the side panel: the one picked point, edge, face or block with its
  values to type in, such as a point's position or a block's point 0 and its lengths along
  x1, x2 and x3, and with what it is made of and part of as lists you can click through.
- The Element section takes over Edit block, Edit face and Edit edge: their cell counts,
  grading, patch and edge shape are edited there. Changes there are previewed in the view
  and wait for Apply; Cancel, Esc or picking another element drops them.
- Every dialog in the side panel has the same frame, a title over a line and no close
  button, and sits above the Element section. Tool options close with their tool; the
  other dialogs with Cancel or Close.
- Grading preview before Apply, and resizable windows.
- Right-click menus for blocks, the up axis and the units; interface scale in Preferences.
- Lengths always name their unit; metres are the default unless the dictionary or your
  preferences say otherwise.
- Relations in labelled rows, with In plane, face Tangent and Collinear, Length and
  Radius; relation badges in the Relations window.
- Transform mode row: Geometry or Pivot. While the pivot is edited only Move is available.
- Origin and world axes in the view, each switched under Display.
- Replicate is now called Pattern, and every tool has one name across menus, panel and
  help.
- A new tutorial: a small turbine in a pipe, built with relations.
- Corrected: box selection missed blocks partly hidden behind others in Surface mode.
- Corrected: extruding faces with curved edges straightened them, curved edges did not
  lie in their plane, and thin curved faces or deep scenes could be drawn wrongly.

## [0.2.0] - 2026-12-02

- Built-in help: a tip on every control, a longer hint when the pointer rests on it, and
  the full text in the Help window (`F1` on what is under the pointer, or Help >
  Contents), with a glossary and an explanation of every report.
- Unexported work is autosaved every few minutes and when you close the dictionary, open
  another or quit; the next time the dictionary is opened, it offers to restore the work
  or discard it. Closing or quitting no longer loses unexported changes.
- User documentation: a new "Create a basic mesh" workflow, pictures of every tool and
  workflow step, and the Tools, Reference, Glossary and Reports pages, made from the
  built-in help so that they say what the program says.
- Every text of the interface comes from one place, as a start for other languages.
- Corrected: the help said that dragging the point of an arc or spline bends the curve.
  The drag slides the point along the curve; to reshape it, move the point with the move
  tool.

## [0.1.0] - 2026-11-30

The first public release, for Linux and Windows.

- Start a new dictionary, empty or from a template.
- Read OpenFOAM 14 `blockMeshDict` files, case folders and region dictionaries, with
  macros and geometry files (STL, OBJ).
- View in 3D and in a quad view, in Skeleton, Surface and X-ray modes, with cell divisions,
  patch and region colours and the projection preview.
- Edit: create, extrude, move, rotate, scale, delete; cell counts and grading; edge shapes;
  relations, locks and anchored points; replicate, merge, subdivide, join, split,
  templates and vertex reordering.
- Patches, groups and regions; coupled and mapped patches; non-conformal couples.
- Checks while editing, with the errors blockMesh would stop on.
- Export with a check, a backup of the replaced file and a safe replace.
- Preferences with units, themes and keymaps (gui4blockMesh, Blender, ParaView, own keys).

See [capabilities](docs/capabilities.md) for what is coming.
