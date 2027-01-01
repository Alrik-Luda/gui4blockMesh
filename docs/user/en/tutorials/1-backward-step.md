# A backward-facing step

_Last changed: 2026-12-25_

You mesh a plane channel that suddenly widens: three blocks, cells that shrink toward the walls
and toward the step, and the patches of a 2D case. The sizes are those of the experiment of
Armaly and others (1983): an inlet 5.2 mm high and a step of 4.9 mm. It takes about 20 minutes.
[What all tutorials assume](README.md#what-they-all-assume) is worth a look first.

The finished case is in [`examples/backward-step`](../../examples/backward-step/system/blockMeshDict).

## 1. A new dictionary

Press `Ctrl+N`. Go to a new folder `backward-step` with a `system` folder in it, and click
**Create**.

![The file dialog of a new dictionary](../../images/tutorial/step-01-new.png)

## 2. Millimetres

Open Edit > Preferences… (`Ctrl+Comma`). On the page **General** set **Display unit** and
**Write-back unit** to `mm`. The tick beside each says that it holds for this project only. You
now type millimetres, and the file gets them too, with `scale 0.001`.

![Millimetres in the preferences](../../images/tutorial/step-02-units.png)

## 3. The inlet channel

1. Press `Alt+1` to look at the front, point at the middle of the view and press `Alt+B`. A
   block appears under the pointer and is picked.
2. In the **Element** section on the right, type where it goes and how large it is:

   | Field | Value |
   |---|---|
   | Point 0 at | −20, 0, 0 |
   | Length x1 | 20 |
   | Length x2 | 5.2 |
   | Length x3 | 1 |

3. Press `Shift+F` to see all of it.

![The first block, with its position and lengths](../../images/tutorial/step-03-inlet.png)

The arrows on the block show which way x1, x2 and x3 run. The mesh is one millimetre and, later,
one cell thick: OpenFOAM solves 2D cases on such a slab. On the left every edit is a step; you
will come back to that at the end.

## 4. The channel behind the step

Turn the view a little (right drag). Press `3` for faces, click the right end of the block and
press `E`. A block grows out of the face. In the dialog of the step, type `100` as the
**Depth**.

![The second block, extruded from the first](../../images/tutorial/step-04-extrude.png)

## 5. Down the step

Turn the view until you see the underside. Click the lower face of the new block, press `E`, and
type `4.9`. The corner between the two lower walls is the step.

![The third block, below the second](../../images/tutorial/step-05-step.png)

## 6. The cells

Press `4` for blocks, click the inlet block and press `F2`. The editor in the Element section
has a row for each direction. Choose **segments** in x1 and x2; "refine with first cell" then
takes the size of the smallest cell:

| Direction | Cells | First cell | Button |
|---|---|---|---|
| x1, along the channel | 40 | 0.1 | **end** |
| x2, across it | 30 | 0.05 | **both** |
| x3 | 1 | | |

Click **Apply**.

![The cells of the inlet block](../../images/tutorial/step-06-cells.png)

"both" makes small cells at both walls that grow into an even middle. "end" makes them at the
far end of the arrow, here at the step.

Then the other two blocks:

- The upper block behind the step: `120` cells along the channel, first cell `0.1`, small at
  the step. If its arrow points away from the step that is **start**.
- The lower block: `30` cells from top to bottom, first cell `0.05`, **both**.

You don't have to repeat what blocks share: cells and grading carry on to every block along the
same edges. `F4` shows the cells as blockMesh will make them.

![The cell divisions near the step](../../images/tutorial/step-07-divisions.png)

## 7. The patches

1. Press `P`. Click the inlet face, at the left end, choose **New patch…**, type `inlet` as its
   name, leave the type at `patch`, and press `Enter`.

   ![The inlet face and the Assign dialog](../../images/tutorial/step-08-assign.png)

2. Do the same for the two faces at the right end: `outlet`, type `patch`.
3. The five faces of the channel's walls are the new patch `walls`, type `wall`: two on top, the
   floor of the inlet, the step itself and the floor behind it. Press `P` again to close the
   dialog.
4. What is left are the front and the back. They go to the default patch. Right-click
   `defaultFaces` in the legend, choose **Edit default patch…**, name it `frontAndBack`, leave
   the type at `empty`, which is what OpenFOAM wants for the two sides of a 2D mesh, and Apply.

![The default patch, named and empty](../../images/tutorial/step-09-default-patch.png)

## 8. Check and export

Open the reports with `F9`. No errors and no warnings; the one note says where the faces without
a patch go, as you want it.

![Nothing to put right](../../images/tutorial/step-10-check.png)

Press `Ctrl+E` and click **Export**.

![The export dialog](../../images/tutorial/step-11-export.png)

In the case folder, `blockMesh` makes 8400 cells of it, and `checkMesh` ends with "Mesh OK".

## 9. Another step

Say you want the step twice as high. Don't start again: click the second **Extrude faces** in
the list on the left and type `9.8` as its depth. The block, its cells and its patches follow.

![The step's depth changed in the list on the left](../../images/tutorial/step-12-change.png)

Every step can be changed like this, also after you have exported and opened the file again: the
steps are kept in it as comments. A right-click on a step suppresses it, to see the mesh without
it.

## Next

[A pipe bend with wall layers](2-pipe-bend.md), or any other from the [list](README.md).
