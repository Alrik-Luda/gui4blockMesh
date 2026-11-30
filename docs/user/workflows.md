# Workflows

_Last changed: 2026-11-30_

Proposed ways through common tasks. The keys are those of the default keymap; every
command is also in the menus. [Tools](tools.md) describes each tool in full.

## Check and fix an existing dictionary

1. Open the case folder (`Ctrl+Shift+O`) or the dictionary (`Ctrl+O`).
2. Open the reports panel (`F9`). Errors are what blockMesh would stop on; fix those first.
3. Click a report to select its element and bring it into view.
4. Fix it in the matching editor: select the element and press `F2` (Edit block, face or
   edge) for cell counts, grading and patches.
5. Turn on the cell divisions (`F4`) to see the cells, and check warnings about cells that
   grow too fast or jump in size between blocks.
6. Export (`Ctrl+E`). The previous file stays as `blockMeshDict.gui4blockMesh.bak`.

## Start from a template

1. On the welcome screen choose "New from a template…", or with a dictionary open use
   Mesh > Templates….
2. Pick a template (box, channel, O-grid, pipe, axisymmetric wedge), type its sizes and
   choose where it goes.
3. Adjust cell counts and grading with `F2` on a block; a change carries over to every
   block that shares an edge with it, so neighbours always match.
4. Rename the patches or change their types in the legend (right-click a patch).
5. Export.

## Build a mesh from blocks

1. Start a new dictionary with `Ctrl+N` (File > New blockMeshDict…), or open one to add to.
   Press `Alt+B` with nothing selected: a box appears under the cursor and the Edit block
   window opens. Set the cell counts and Apply.
2. Pick a face of the box (press `3` for the face filter, then click it) and press `E` to
   extrude a new block from it; type the depth in the Edit block window.
3. Move points or faces with `M` (move), `R` (rotate) or `S` (scale). `X`, `Y`, `Z` lock to an
   axis; hold `Ctrl` while dragging to snap to points, the grid or geometry; `Tab` opens the
   tool dialog for typed values.
4. Cut blocks with Subdivide (`Ctrl+R`): point at an edge, drag the ring to where the cut
   goes, release.
5. Grade cells toward walls in Edit block: "segments" with a first cell size refines toward
   the start, the end or both.
6. Assign patches: select faces and press `P`, choose or create a patch and its type.
7. Faces that belong to no patch go to the default patch; the legend lists them, so nothing
   is left out by accident.

## Curved edges and geometry

1. Select an edge (press `2` for the line filter) and choose Mesh > Edge shape > Arc or
   Spline, or right-click the edge.
2. Drag the diamonds on the edge to shape it, or type points in Edit edge (`F2`).
3. "Copy to the matching edges" gives the other edges of that block direction the same
   shape (concentric arcs stay concentric).
4. With geometry in the case (View > Geometry… adds an STL or OBJ file), project edges
   onto it with Mesh > Edge shape > Project onto geometry…. Projected edges, and projected
   points and faces already in the dictionary, are drawn where blockMesh will put them.

## Periodic and coupled patches

1. Select the faces of one side and assign them to a patch, then the other side.
2. Right-click the patch in the legend, Edit patch…, and set the type to `cyclic`.
3. Choose the neighbour patch and press "Work out from the geometry" to fill in the
   transform; keep "Couple both sides" ticked so the neighbour is set up to match.
4. The checks report it if the two sides do not match the way OpenFOAM 14 requires.

For patches whose faces do not match one to one, use a non-conformal couple (Mesh >
Non-conformal couples…). See [Coupled patches](../coupled-patches.md).

## Exact geometry with relations

1. Open Mesh > Relations > Relations and locks….
2. Select edges or points; the window offers the relations that fit them: along an axis,
   parallel, perpendicular, equal length, fixed length, concentric, tangent, midpoint,
   symmetric and more.
3. The first element you pick stays; the others follow. Swap turns that round.
4. Lock elements in place, or anchor points: points you type or snap are anchored
   automatically, so relations never move them.
5. From then on every edit keeps the relations true, or is refused with an explanation.
   Preferences > Editing can instead let an edit break the relations it conflicts with,
   always or while `Alt` is held.
