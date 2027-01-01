# Flow past a cylinder

_Last changed: 2026-12-26_

The channel of the benchmark "Flow around a cylinder" (Schäfer and Turek, 1996): 2.2 m long and
0.41 m high, with a cylinder of 0.1 m at 0.2, 0.2. This time you build the blocks yourself, from
points: four round the cylinder and one behind them. It takes about 25 minutes.

The finished case is in [`examples/cylinder`](../../examples/cylinder/system/blockMeshDict).
Make a new dictionary first and leave its unit at metres.

## 1. The cylinder from one point

1. Press `Alt+1` for the front view and make the point 0.25 0.2 0: `Alt+V`, then the three
   coordinates in the step's dialog. The small anchor at the point says that its place was typed:
   relations never move it.
2. With the point picked, press `Shift+E` for **Revolve**. Choose the axis **Z** through
   `0.2`, `0.2`, `0`, tick **Full rotation**, and type `4` **Segments**.

![One point, about to become a circle](../../images/tutorial/cylinder-01-revolve.png)

3. Apply. The point has become four points and four arcs, exactly round.

## 2. Turned by 45°

The blocks should meet at the corners of the channel, so the points have to lie on the
diagonals. Press `1` and `A` to pick all four points, `R` to rotate, and type `45` in the field
**z** of the tool's dialog. The pivot is the middle of the picks, which is the cylinder's.

![The four points on the diagonals](../../images/tutorial/cylinder-02-turned.png)

Press `Esc` to put the tool away.

## 3. The square round it

Make the points 0 0 0, 0.4 0 0, 0.4 0.41 0 and 0 0.41 0. Then make the four faces between the
square and the cylinder: pick the two points on the right of the cylinder and the two corners on
the right of the square, and press `Alt+F`.

![Four points for the first face](../../images/tutorial/cylinder-03-points.png)

A face makes the edges it lacks and uses those that are there, here the arc. Do the same above,
on the left and below.

![The ring of four faces](../../images/tutorial/cylinder-04-faces.png)

They are drawn hatched, as they belong to no block yet.

## 4. Blocks

1. Press `3` and `A` to pick the four faces, then `E`. Type `0.01` as the **Depth** and `1` as
   **Cells along**: one cell thick, for a 2D mesh.

   ![The slab](../../images/tutorial/cylinder-05-slab.png)

2. Pick the face on the right of the slab (x = 0.4), press `E`, and type `1.8` and `80`.

   ![The channel behind the ring](../../images/tutorial/cylinder-06-channel.png)

## 5. The cells

Press `4`, click the block below the cylinder and press `F2`. Give both directions in the plane
`32` cells. In the one between the cylinder and the wall, the last cell shall be eight times the
first: a **ratio** of `8` if the arrow points away from the cylinder, `0.125` if it points to it.
Apply.

![The cells of the block below](../../images/tutorial/cylinder-07-cells.png)

The other three blocks of the ring share the edges from the cylinder outward, so they follow in
that direction. Round the cylinder each has its own count: give the left, right and upper block
`32` as well. The channel gets `100` cells along x with a ratio of `2.5`, growing downstream.

![The cell divisions](../../images/tutorial/cylinder-08-divisions.png)

## 6. Patches

Press `P` and assign:

| Patch | Type | Faces |
|---|---|---|
| `cylinder` | wall | the four inside the hole |
| `inlet` | patch | the left end |
| `outlet` | patch | the right end |
| `walls` | wall | the two on top and the two below |

![The cylinder's faces and the Assign dialog](../../images/tutorial/cylinder-09-assign.png)

The front and back are left for the default patch. Right-click `defaultFaces` in the legend,
**Edit default patch…**, name it `frontAndBack` with the type `empty`, and Apply.

## 7. Check and export

The reports (`F9`) show only the note about the default patch.

![Nothing to put right](../../images/tutorial/cylinder-10-check.png)

`Ctrl+E`, **Export**, `blockMesh`: 7296 cells.

![The export dialog](../../images/tutorial/cylinder-11-export.png)

## Try this

Click the first step and type another x for the point, say 0.27: the cylinder gets a radius of
0.07, as all steps after it are carried out again.

## Next

[An aerofoil in a C-grid](4-aerofoil.md), or any other from the [list](README.md).
