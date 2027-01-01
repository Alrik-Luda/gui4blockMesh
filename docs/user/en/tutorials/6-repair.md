# Repairing a dictionary

_Last changed: 2026-12-25_

A dictionary someone typed by hand: a duct with a branch from below. It has five mistakes in it,
and blockMesh stops at the first one it meets. The reports show all of them at once. It takes
about 15 minutes.

Copy the folder [`examples/repair`](../../examples/repair/system/blockMeshDict) and open the
`blockMeshDict` in its `system` folder with `Ctrl+O`. The result is in
[`examples/repair-finished`](../../examples/repair-finished/system/blockMeshDict).

## 1. What is wrong

Open the reports with `F9`.

![Four errors, two warnings and four notes](../../images/tutorial/repair-01-reports.png)

| Report | What it means |
|---|---|
| A face of patch `outlet` matches no block face | A wrong point number in the list of its faces |
| Two blocks share an edge but give it 10 and 8 cells | The branch has another cell count than the duct |
| A block is inside out | Its corners are listed in the wrong order |
| 3 outer faces without a patch | The outlet, and two faces that nobody expected |
| Cells jump in size by a factor of 4 | The branch has too few cells |
| Points 8 and 12 are at the same position (a note) | The outlet part has points of its own, so it isn't connected |

Click a report to pick the element it is about and bring it into view.

## 2. The block that is inside out

Click the report "Block … is inside out".

![The block of the report, picked](../../images/tutorial/repair-02-inside-out.png)

Choose Mesh > Reorder vertices. The block keeps its place and shape; its corners are listed so
that x1, x2 and x3 run along x, y and z. The report is gone.

## 3. The cells that don't match

Press `4`, click the branch and press `F2`. In the direction across the flow, front to back, it
has 8 cells and the duct 10. Type `10` and Apply.

![Ten cells, as in the duct](../../images/tutorial/repair-03-counts.png)

## 4. The missing outlet

Turn the view to the right end. Press `P` and click the end face. Choose `outlet` from the list
in the dialog, as the patch is there and only has no face, and press `Enter`. Press `P` to close
the dialog.

![The face for the outlet](../../images/tutorial/repair-04-outlet.png)

The report about it stays, since it tells what happened when the file was opened. Click the ×
beside it to put it away.

## 5. Two parts that only touch

The outlet part and the duct lie against each other, but blockMesh joins blocks by their points,
and here each side has its own. Such a mesh would have a wall in the middle of the duct, and
nothing says so but the four notes.

1. Press `1` and `B`, look at the front (`Alt+1`), and drag a box round the points where the two
   parts meet. Eight are picked.
2. Choose Mesh > Merge points…, then **only those closer than**, and type `0.01`. Apply.

![Eight points, four places](../../images/tutorial/repair-05-merge.png)

The four pairs become four points, and the two unexpected faces become one inside the mesh.

## 6. The jump in size

One warning is left. With the cells shown (`F4`) you see it: the cells of the branch are four
times as long as those of the duct.

![Long cells in the branch](../../images/tutorial/repair-06-jump.png)

Click the branch, press `F2` and give it `20` cells along its length.

![Even cells](../../images/tutorial/repair-07-cells.png)

## 7. Export

![Nothing left to report](../../images/tutorial/repair-08-clean.png)

Press `Ctrl+E`. The dialog says that the comments of the original are not kept in the new file.
The original stays beside it as `blockMeshDict.gui4blockMesh.bak`.

![The export dialog](../../images/tutorial/repair-09-export.png)

`blockMesh` now makes 8000 cells, and `checkMesh` finds one connected region.

## Next

[A CAD part](7-cad-part.md), or any other from the [list](README.md). [Reports](../reports.md)
explains every report with its cause and its cure.
