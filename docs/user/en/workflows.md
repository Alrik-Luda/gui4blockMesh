# Workflows

_Last changed: 2026-12-26_

Proposed ways through common tasks. New to the program? Start with the
[first tutorial](tutorials/1-backward-step.md), or pick another of the
[tutorials](tutorials/README.md). The keys are
those of the default keymap; every command is also in the menus. [Tools](tools.md)
describes each tool in full. The pictures are taken by the program itself from the test
dictionaries.

## Create a basic mesh

A duct from scratch: two blocks, one end narrower, cells refined toward the walls, three
patches, exported for blockMesh.

1. **A new dictionary.** `Ctrl+N` (File > New blockMeshDict…) asks where to write it, for
   example `system/blockMeshDict` of a new case folder.

   ![The file dialog of a new dictionary](../images/workflow/basic-01-new.png)

2. **It opens empty.** The reports remind you that blockMesh needs at least one block.

   ![An empty dictionary with its one report](../images/workflow/basic-02-empty.png)

3. **The first block.** Look at the front (`Alt+1`), point where the block should go and
   press `Alt+B` with nothing selected. The box appears under the cursor, and its step opens on
   the right with its corners and cell counts. Every step from now on is listed on the left.

   ![A new box and its step](../images/workflow/basic-03-box.png)

4. **Extrude.** Press `3` for the face filter, click the face to grow from and press `E`. A
   new block grows from it; type its length as the depth in the step on the right.

   ![The second block extruded from the first](../images/workflow/basic-04-extrude.png)

5. **Shape it.** Pick the four points of the outlet end (`1` for the point filter, `Shift` +
   click, or box select with `B`), press `S` to scale, `Tab` for the tool dialog, and type
   `0.6` for y. The end narrows to 60 %. Move (`M`) and rotate (`R`) work the same way;
   `X`, `Y`, `Z` lock to an axis, and `Ctrl` while dragging snaps to points, the grid or
   geometry.

   ![The outlet end scaled in y](../images/workflow/basic-05-taper.png)

6. **Cut a block.** Subdivide (`Ctrl+R`): point at an edge of the block, and a ring shows
   where the cut goes through it and its neighbours. Click to cut there, or press and drag
   along the edge.

   ![The Subdivide ring on the first block](../images/workflow/basic-06-subdivide.png)

   With the cell divisions on (`F4`) the cells show as blockMesh will make them.

   ![The cut, with the cell divisions](../images/workflow/basic-07-cut.png)

7. **Refine toward the walls.** Select a block and press `F2`. For the direction across the
   duct choose "segments", type the first cell size and press "both": the cells grow from
   both walls toward the middle. The change carries over to every block sharing an edge, so
   the neighbours keep matching.

   ![Segments grading toward both walls](../images/workflow/basic-08-grade.png)

8. **Patches.** Pick the inlet face and press `P`. Choose "New patch…", type its name and
   type, and Assign (`Enter`). Do the same for the outlet, and for the side faces as a
   `wall` patch.

   ![The inlet face and the Assign patch window](../images/workflow/basic-09-assign.png)

   Faces you leave out go to the default patch; the legend lists it with its count, so
   nothing is left out by accident.

   ![Inlet, outlet and walls in the legend](../images/workflow/basic-10-patches.png)

9. **Check.** Open the reports panel (`F9`). Here the cells jump in size from the short
   blocks to the long one; the warning names the blocks and the point and says what helps.

   ![A warning about a jump in cell size](../images/workflow/basic-11-check.png)

   Select the long block, press `F2` and give it more cells along the duct (40 instead of
   10), so its cells match the short blocks'.

   ![More cells along the duct in Edit block](../images/workflow/basic-12-fix.png)

10. **Export** (`Ctrl+E`). The dialog shows the check's summary before it writes; an existing
    file is kept as `blockMeshDict.gui4blockMesh.bak`. Then run `blockMesh` in the case.

    ![The export dialog with nothing reported](../images/workflow/basic-13-export.png)

To change something later, click its step on the left and type another value: the steps after it
are carried out again. Right-click a step to suppress it.

## Check and fix an existing dictionary

1. Open the case folder (`Ctrl+Shift+O`) or the dictionary (`Ctrl+O`). A case with several
   dictionaries (regions) asks which one.

   ![Choosing among the dictionaries of a case](../images/workflow/check-01-choose-dictionary.png)

2. Open the reports panel (`F9`). Errors are what blockMesh would stop on; fix those first.

   ![An error in the reports panel](../images/workflow/check-02-reports.png)

3. Click a report to select its element and bring it into view.

   ![The block of the report, selected and in view](../images/workflow/check-03-report-selected.png)

4. Fix it in the matching editor: select the element and press `F2` (Edit block, face or
   edge) for cell counts, grading and patches. Here two blocks give the edge they share
   14 and 10 cells; giving the selected block 14 cells in that direction makes them agree,
   and Apply carries the count over to the blocks along it.

   ![The cell count made to match in Edit block](../images/workflow/check-04-fix-cells.png)

5. Turn on the cell divisions (`F4`) to see the cells, and check warnings about cells that
   grow too fast or jump in size between blocks. The reports panel is empty now.

   ![The cell divisions, with nothing left to report](../images/workflow/check-05-divisions.png)

6. Export (`Ctrl+E`). The previous file stays as `blockMeshDict.gui4blockMesh.bak`.

   ![The export dialog with nothing reported](../images/workflow/check-06-export.png)

## Start from a template

1. On the welcome screen choose "New from a template…", or with a dictionary open use
   Mesh > Templates….
2. Pick a template (box, channel, O-grid, axisymmetric wedge), type its sizes and
   choose where it goes.

   ![The Templates window](../images/workflow/template-01-window.png)

   The template arrives with its patches set.

   ![A box from the templates](../images/workflow/template-02-inserted.png)

3. Adjust cell counts and grading with `F2` on a block; a change carries over to every
   block that shares an edge with it, so neighbours always match.

   ![More cells along the box in Edit block](../images/workflow/template-03-edit-block.png)

4. Rename the patches or change their types in the legend (right-click a patch).

   ![The menu of the walls patch in the legend](../images/workflow/template-04-patch-menu.png)

5. Export.

## Curved and projected edges

1. Select an edge (press `2` for the line filter) and choose Mesh > Edge shape > Arc or
   Spline, or right-click the edge.

   ![The menu of an edge](../images/workflow/edges-01-menu.png)

2. A curved edge shows diamonds at its points. Pick one and move it with `M` (or type in
   Edit edge, `F2`); dragging a diamond slides it along the edge.

   ![A spline shaped by moving its middle point](../images/workflow/edges-02-spline.png)

3. "Also the matching edges" in Edit edge gives the other edges of that block direction the
   same shape (concentric arcs stay concentric).

   ![An arc in Edit edge, to be given to the matching edges](../images/workflow/edges-03-arc-to-matching.png)

   ![The arc on all four edges of the direction](../images/workflow/edges-04-arcs-matched.png)

4. Edges can also be projected onto geometry. Add geometry (View > Geometry… lists it and adds an STL or OBJ file) and
   project edges onto it with Mesh > Edge shape > Project onto geometry…. Projected edges,
   and projected points and faces already in the dictionary, are drawn where blockMesh
   will put them. This tutorial contains a sphere shown in X-ray mode:

   ![The Geometry window](../images/workflow/edges-05-geometry.png)

   ![An edge picked near the sphere, in the Project edges window](../images/workflow/edges-06-project.png)

   ![An edge projected onto the sphere](../images/workflow/edges-07-projected.png)

## Periodic and coupled patches

1. Select the faces of one side and assign them to a patch, then the other side.

   ![The faces of one side picked for their patch](../images/workflow/periodic-01-assign.png)

2. Right-click the patch in the legend, Edit patch…, and set the type to `cyclic`.

   ![The menu of the patch in the legend](../images/workflow/periodic-02-patch-menu.png)

3. Choose the neighbour patch and press "Work out from the geometry" to fill in the
   transform; keep "Couple both sides" ticked so the neighbour is set up to match.

   ![A cyclic patch in the patch editor](../images/workflow/periodic-03-cyclic.png)

4. The checks report it if the two sides do not match the way OpenFOAM 14 requires. Here the check
   fails because a point of one side was moved, so turning about the axis no longer carries one side
   onto the other.

   ![Two cyclic sides that no longer match](../images/workflow/periodic-04-mismatch.png)

For patches whose faces do not match one to one, use a non-conformal couple (Mesh >
Non-conformal couples…). See [Coupled patches](../../coupled-patches.md).

![The Non-conformal couples window](../images/workflow/periodic-05-couples.png)

## Exact geometry with relations

1. Open Mesh > Relations > Relations and locks….
2. Select edges or points; the window offers the relations that fit them: along an axis,
   parallel, perpendicular, equal length, fixed length, concentric, tangent, midpoint,
   symmetric and more.

   ![The Relations and locks window with two parallel edges](../images/workflow/relations-01-window.png)

3. The first element you pick stays; the others follow. Swap turns that round.
4. Lock elements in place, or anchor points: points you type or snap are anchored
   automatically, so relations never move them.
5. From then on every edit keeps the relations and locks true, or is refused with an
   explanation.

   ![A move of a locked point, refused with the reason](../images/workflow/relations-02-refused.png)

   Preferences > Editing can instead let an edit break the relations it conflicts with,
   always or while `Alt` is held.

   ![The Editing tab of the preferences](../images/workflow/relations-03-preferences.png)
