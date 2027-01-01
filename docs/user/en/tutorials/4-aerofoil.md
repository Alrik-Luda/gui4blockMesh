# An aerofoil in a C-grid

_Last changed: 2026-12-25_

A NACA 0012 of 1 m chord in a C-grid: the grid lines run round the nose and leave along the
wake, so the thin cells at the wall carry on where the wake needs them. You type half of the
aerofoil, mirror it, and add the wake. It takes about 40 minutes.

The finished case is in [`examples/aerofoil`](../../examples/aerofoil/system/blockMeshDict).
Make a new dictionary first and leave its unit at metres.

## 1. Two faces above the aerofoil

Make six points:

| Point | x | y | z |
|---|---|---|---|
| nose | 0 | 0 | 0 |
| thickest place | 0.3 | 0.06001 | 0 |
| tail | 1 | 0 | 0 |
| above the tail | 1 | 12 | 0 |
| where the two blocks meet the far field | −6.7135 | 9.1925 | 0 |
| in front | −11 | 0 | 0 |

The three points far out lie on a circle of 12 m about the tail.

Then two faces, each from four points and `Alt+F`: nose, thickest place, the meeting point and
the point in front; and thickest place, tail, the point above the tail and the meeting point.

![The two faces, still with straight edges](../../images/tutorial/aerofoil-01-face.png)

Why two? A corner of a block has to stay well below 180°. With one block from the nose to the
tail, its corner at the nose would be flat, and the program would refuse it.

## 2. The profile

Press `2`, click the edge from the nose to the thickest place and press `F2`. In the editor set
the **Shape** to **Spline** and type its points. **+ point** adds a row:

| x | y |
|---|---|
| 0.0015 | 0.00679 |
| 0.006 | 0.01334 |
| 0.015 | 0.02064 |
| 0.035 | 0.03043 |
| 0.07 | 0.04086 |
| 0.13 | 0.05119 |
| 0.21 | 0.05791 |

![The points of the nose](../../images/tutorial/aerofoil-02-spline.png)

Look at the two points named above the table: the rows run from the first to the second. If that
is from the thickest place to the nose, type them in the other order. Apply, and shape the edge
from the thickest place to the tail with these:

| x | y |
|---|---|
| 0.4 | 0.058 |
| 0.52 | 0.05154 |
| 0.66 | 0.04018 |
| 0.8 | 0.02572 |
| 0.92 | 0.01105 |

The points are close together at the nose, where the profile bends most.

## 3. The far field

Click the outer edge from the point in front to the meeting point, set its **Shape** to
**Arc**, type `12` as the **Radius** and click **Set**. If it bends inward, click **Flip**.
Apply, and do the same with the edge from the meeting point to the point above the tail.

![The first arc of the far field](../../images/tutorial/aerofoil-03-arc.png)

## 4. Blocks and cells

1. Press `3` and `A`, then `E`. **Depth** `1`, **Cells along** `1`.
2. Press `4`, click the front block and press `F2`:

   | Direction | Cells | Ratio |
   |---|---|---|
   | along the nose, seen from the nose | 40 | 6 |
   | out to the far field, seen from the wall | 80 | 1000 |

   Where the arrow points the other way, type one over the ratio (0.1667 and 0.001). Apply.

![The cells of the front block](../../images/tutorial/aerofoil-04-cells.png)

3. The rear block needs its own count along the profile: `50` cells, with a ratio of `0.25`
   seen toward the tail, so that they get small there. Apply.

Set the cells before you mirror: the copies take them along.

## 5. The lower half

Press `A` to pick both blocks and choose Mesh > Pattern > Mirror. The **Plane normal** is **Y**,
the plane goes through `0`, `0`, `0`. Apply.

![The upper half, about to be mirrored](../../images/tutorial/aerofoil-05-mirror.png)

In front of the nose the two halves share a face and are one mesh.

## 6. The wake

Pick the two faces behind the tail (x = 1), press `E`, and type `12` and `60`.

![The wake](../../images/tutorial/aerofoil-06-wake.png)

Its cells should start small: about as long as those at the tail on the line of the wake, but ten
times as long far above, where the grid lines are further apart. One ratio cannot do both, so
grade the edges one by one. Press `4`, click the upper wake block, press `F2`, tick **edge
grading**, and in the direction downstream type:

- `150` for the two edges on the wake's line (y = 0),
- `6` for the two far above (y = 12).

Apply. The lower block shares the edges on the line; give its two far below `6` as well.

![Cells round the aerofoil and into the wake](../../images/tutorial/aerofoil-07-divisions.png)

![The whole C-grid](../../images/tutorial/aerofoil-08-all.png)

## 7. Patches, check, export

| Patch | Type | Faces |
|---|---|---|
| `aerofoil` | wall | the four on the profile |
| `outlet` | patch | the two at the end of the wake |
| `farField` | patch | the six round the outside |
| `frontAndBack` | empty | the default patch, renamed |

![The patches, and nothing to put right](../../images/tutorial/aerofoil-09-check.png)

`Ctrl+E`, **Export**, `blockMesh`: 24 000 cells.

![The export dialog](../../images/tutorial/aerofoil-10-export.png)

The first cell at the wall is 1 mm high. That suits wall functions; for a boundary layer
resolved down to the wall, use more cells and two or more segments across.

## Next

[A nozzle with variables](5-nozzle.md), or any other from the [list](README.md).
