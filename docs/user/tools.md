# Tools

_Last changed: 2026-11-30_

What each part of gui4blockMesh does. All keys are listed in [Keys and menus](keys.md).
Windows that change the mesh apply in one step, and one `Ctrl+Z` takes it back.

## The view

- **Navigation:** right drag orbits around the point under the cursor, middle drag pans,
  the wheel zooms toward the cursor, `Shift` + wheel flies. `Shift` makes every movement
  finer. Mouse layouts like Blender's and ParaView's are in Preferences > Navigation.
- **Camera:** `F` fits the selection, `Shift+F` everything, `H` the home view; `Alt+1/2/3`
  front, right, top (with `Shift` the opposite side); `O` orthographic; `Alt+L` locks
  rotation; `Alt+Shift+L` cycles trackball and turntable orbiting.
- **Quad view** (`Space`): top, front, right and 3D side by side; `Space` again shows the
  pane under the cursor alone.
- **View cube and view ball:** click a face, edge or corner to look from there; the arrows
  turn the view by 90°.
- **Display modes:** Skeleton `F5` (points and lines), Surface `F6` (faces in patch colours),
  X-ray `F7` (see-through, with internal faces on `F8`).
- **Cell divisions** (`F4`): the grid blockMesh will make on the block faces, with grading.
- **Colour by region** (`F3`): faces coloured by cell zone instead of patch.
- **Legend:** patches and regions with their colours. Click a row to select its faces or
  blocks (`Shift` adds); right-click a patch to edit, rename or delete it.

## Selecting

- **Filters:** `0` auto, `1` points, `2` lines (edges), `3` faces, `4` blocks.
- **Click** selects, `Shift` + click adds or removes; **box select** `B`, toggling box
  `Shift+B`. `A` all, `Shift+A` none, `I` invert.
- Selecting all points of a face implies the face, shown cross-hatched; `Shift+I` makes
  implied elements properly selected. Tools that work on one kind (assign patch, extrude)
  use only what you picked.
- Where several elements lie exactly on top of each other, a small ring marks the stack;
  rest the cursor on it to choose one.

## Moving, rotating, scaling

`M`, `R` and `S` start the move, rotate and scale tools. Drag anywhere or a handle of the
gizmo at the pivot.

- `X`, `Y`, `Z` lock to an axis, `Shift` + `X`/`Y`/`Z` to a plane.
- `P` moves the pivot.
- `Ctrl` while dragging snaps: to points, the grid, geometry surfaces, 15° steps or factor
  steps of 0.1.
- `Tab` opens the tool dialog for typed distances, angles and factors.
- Points that land on another point can merge with it (Preferences > Editing).

## Creating

- **Vertex, edge, face, block** (`Alt+V`, `Alt+E`, `Alt+F`, `Alt+B`): from the selection
  (two points make an edge, four a face, eight or two opposite faces a block), else under
  the cursor.
- **Extrude** (`E`): each picked face grows a new block; type the depth in Edit block.
- **Close faces and blocks automatically** (Preferences > Editing): an edge that closes a
  loop makes its face, a face that closes a shell makes its block.

## Editing elements

`F2` opens the editor of the selected block, face or edge.

- **Edit block:** cell counts and grading per direction: one expansion ratio, or segments
  with their own ratios, with presets that refine toward a wall from a first cell size.
  Changes carry over to every block that shares an edge, so the mesh stays valid. Also the
  block's region (cell zone).
- **Edit face:** its patch, and the counts and grading of its two directions.
- **Edit edge:** its shape and its grading.
- **Delete** (`Delete`): removes the picked elements with what depends on them.

## Edge shapes

Mesh > Edge shape, or right-click an edge: straight, arc, spline, poly-line, B-spline, or
projected onto geometry. A picked curved edge shows diamonds at its points: drag them, or
select them and use the move tools. "Copy to the matching edges" shapes the other edges of
that block direction alike.

## Relations, locks and anchors

Mesh > Relations > Relations and locks…:

- **Relations** between edges and points, as in a CAD sketch: along an axis, parallel to a
  plane, parallel, perpendicular, collinear, equal, fixed length or radius, concentric,
  coradial, tangent, midpoint, coincident, symmetric.
- **Roles:** the first element picked stays, the rest follow. Swap and Flip change that.
- **Degrees of freedom:** the window shows how much of the geometry is still free.
- **Locks** fix elements in place; **anchored** points are never moved by relations (points
  you type or snap are anchored automatically).

Every edit keeps the relations true or is refused with the reason. Relations are stored as
comments in the exported dictionary.

## Patches and regions

- **Assign patch** (`P`): put the picked faces into a patch, or a new one with type and
  groups. Right-click a face for the same as a menu.
- **Assign region** (`Shift+P`): put the picked blocks into a cell zone.
- **Patch types:** `patch`, `wall`, `empty`, `symmetryPlane`, `symmetry`, `wedge`, and the
  coupled and mapped types `cyclic`, `cyclicSlip`, `mapped`, `mappedWall`,
  `mappedInternal`, `mappedExtrudedWall`, with transforms that can be worked out from the
  geometry. See [Coupled patches](../coupled-patches.md).
- **Non-conformal couples** (Mesh > Non-conformal couples…): couplings that OpenFOAM 14's
  `createNonConformalCouples` makes after blockMesh, written to
  `createNonConformalCouplesDict` beside the dictionary.

## Mesh tools

- **Replicate:** mirror, linear or polar copies of the selection, previewed before Apply.
- **Merge points:** join picked points, or all points closer than a tolerance.
- **Subdivide** (`Ctrl+R`): cut a ring of blocks at a dragged or typed position.
- **Join blocks** (`Ctrl+J`): undo a cut.
- **Split (interface):** cut along a plane into blocks whose faces lie on each other, as an
  interface pair, coupled or not.
- **Templates:** box, channel, O-grids, pipe, axisymmetric wedge.
- **Reorder vertices:** turn blocks right side out and order their corners.

## Geometry

The dictionary's geometry entries (box, sphere, cylinder, plane, STL and OBJ surfaces) are
drawn see-through (`Alt+G`; View > Geometry… for each one, and to add a surface file).
`Ctrl` in the move tool snaps to their corners, edges and faces. Projected points, edges
and faces are shown where blockMesh will put them.

## Checks and reports

The model is checked as you edit. The reports panel (`F9`) lists errors (blockMesh would
stop), warnings and notes; click one to show its element. Checks cover broken or inside-out
blocks, cell counts and grading that neighbours disagree on, cells that grow too fast or
jump in size, patch problems, coupled patches that do not match, and invalid edge shapes.

## Preferences

Edit > Preferences… (`Ctrl+,`): display and export units and precision, themes (with high
contrast), sizes of the gizmos, mouse layout and keys, and editing behaviour. Settings about
units, tools and the exported file can be set for one project alone.
