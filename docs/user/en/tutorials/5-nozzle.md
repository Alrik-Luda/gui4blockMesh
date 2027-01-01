# A nozzle with variables

_Last changed: 2026-12-25_

A convergent-divergent nozzle for axisymmetric flow. Its sizes are variables, so the same steps
make any nozzle of this kind: at the end you type three numbers and have another one. It takes
about 30 minutes.

The finished case is in [`examples/nozzle`](../../examples/nozzle/system/blockMeshDict). Make a
new dictionary in millimetres first, as in [the first tutorial](1-backward-step.md). Set the
units before you add a variable: variables are in the unit of the file.

## 1. The variables

Open Mesh > Variables… and add six:

| Name | Value or expression | |
|---|---|---|
| Rin | 20.0 | radius at the inlet |
| Rt | 8.0 | radius of the throat |
| Rout | 14.0 | radius at the outlet |
| Lin | 2*Rin | length up to the throat |
| Lout | 5*Rout | length behind it |
| n | 30 | cells from the axis to the wall |

![Six variables, two of them expressions](../../images/tutorial/nozzle-01-variables.png)

Write lengths with a decimal point. In the file they become OpenFOAM's `#calc` entries, and
there `7/2` is 3 while `7.0/2` is 3.5.

## 2. Points from expressions

The dialog can stay open beside the others. Press `Alt+1` and make six points. The fields take
variables and expressions like numbers:

| x | y | z |
|---|---|---|
| 0 | 0 | 0 |
| Lin | 0 | 0 |
| Lin + Lout | 0 | 0 |
| Lin + Lout | Rout | 0 |
| Lin | Rt | 0 |
| 0 | Rin | 0 |

![The six points; blue fields follow a variable](../../images/tutorial/nozzle-02-points.png)

## 3. Two faces and a curve

1. Make the two faces: pick the four points on the left and press `Alt+F`, then the four on the
   right.
2. Press `2`, click the upper edge on the left, from the inlet to the throat, and press `F2`.
   Set the **Shape** to **Spline** and type two points: 27 9 0 and 13 18 0, in the direction the
   editor names above the table. The wall now leaves the inlet and meets the throat almost
   level. Apply.

![The curve of the inlet](../../images/tutorial/nozzle-03-faces.png)

## 4. A wedge

OpenFOAM solves axisymmetric flow on a thin wedge, one cell wide, that lies evenly on both sides
of a coordinate plane. So turn the faces back by half its angle, then sweep them forward by the
whole.

1. Press `3` and `A`, then `R`. Press `P` to move the pivot, click **Move to origin**, and press
   `P` again: the faces now turn about the axis of the nozzle. Type `-2.5` for **x**.

   ![The faces turned back by 2.5°](../../images/tutorial/nozzle-04-turned.png)

2. Press `Esc` and `Shift+E` for **Revolve**: axis **X** through `0`, `0`, `0`, `1` segment, an
   **Angle between segments** of `5`, and `1` cell per segment.

   ![The sweep to 2.5° on the other side](../../images/tutorial/nozzle-05-revolve.png)

3. Apply. The faces have an edge on the axis, so the blocks come out as wedges.

## 5. The cells

Press `4`, click the inlet block and press `F2`:

- Along the axis: `40` cells.
- From the axis to the wall: type `n` instead of a number, and a ratio of `0.2` seen toward the
  wall.

Apply, and give the other block `70` cells along the axis.

![A cell count that follows a variable](../../images/tutorial/nozzle-06-cells.png)

## 6. Patches

| Patch | Type | Faces |
|---|---|---|
| `wedgeBack` | wedge | the two at the back |
| `wedgeFront` | wedge | the two in front |
| `inlet` | patch | the left end |
| `outlet` | patch | the right end |
| `walls` | wall | the default patch, renamed |

![The front of the wedge](../../images/tutorial/nozzle-07-wedge-patches.png)

The reports check wedges too: a wedge patch has to be flat, and must not lie in a coordinate
plane.

![Nothing to put right](../../images/tutorial/nozzle-08-check.png)

## 7. Export

`Ctrl+E`. As the dictionary has variables, the dialog offers to write numbers only; leave that
off. `blockMesh` makes 3300 cells.

![The export dialog](../../images/tutorial/nozzle-09-export.png)

## 8. Another nozzle

Open Mesh > Variables… again and type `12.0` for `Rt`, `25.0` for `Rout` and `20` for `n`. After
each, all steps are carried out again: the lengths follow the radii, and the wedge, the cells and
the patches come along.

![The same steps with other numbers](../../images/tutorial/nozzle-10-changed.png)

This works in the program, also after opening the file again, as the steps are kept in it. A
turned or swept point is written as plain numbers, so changing a variable by hand in the file
would only move part of the mesh. Where every coordinate comes straight from a variable, a change
in the file is enough.

## Next

[Repairing a dictionary](6-repair.md), or any other from the [list](README.md).
