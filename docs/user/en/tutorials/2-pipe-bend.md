# A pipe bend with wall layers

_Last changed: 2026-12-25_

A pipe of 50 mm that turns through 90°, with a straight leg before and after. The section is an
O-grid: a square core and four blocks round it, so that the cells at the wall can be thin
without being thin in the middle too. It takes about 20 minutes.

The finished case is in [`examples/pipe-bend`](../../examples/pipe-bend/system/blockMeshDict).
Make a new dictionary in millimetres first, as in [the first tutorial](1-backward-step.md).

## 1. The section from a template

Open Mesh > Templates…. Under **Building blocks** choose **O-grid (1 + 4)** and type:

| Field | Value |
|---|---|
| Depth (z) | 150 |
| Radius | 25 |
| Cells per direction | 20 |

Insert it at the origin.

![The O-grid in the Templates dialog](../../images/tutorial/pipe-01-template.png)

You get the first leg of the pipe: five blocks, with the patches `inlet`, `outlet` and `wall`.

![The first leg](../../images/tutorial/pipe-02-inserted.png)

## 2. Layers at the wall

How thin should the first cell be? A model that resolves the flow at the wall wants y⁺ about 1.
For water at 0.2 m/s in this pipe (Re = 10 000) the friction velocity is about 0.012 m/s, so
y⁺ = 1 lies 0.08 mm from the wall. A first cell of 0.2 mm has its middle there.

Press `4`, click one of the four outer blocks and press `F2`:

1. In the direction from the core to the wall choose **segments**, type `0.2` beside "refine
   with first cell", and click **end** if the arrow points to the wall, **start** if it points
   to the core.
2. In the direction along the pipe type `50` cells.
3. Apply.

![Thin cells at the wall](../../images/tutorial/pipe-03-layers.png)

The other three outer blocks take the layers too, as they share edges with this one.

## 3. The bend

Press `3` and pick the five faces at the far end of the pipe (z = 150). Press `Shift+E` for
**Revolve** and fill in:

| Field | Value |
|---|---|
| Axis | Y |
| Axis through | 75, 0, 150 |
| Segments | 3 |
| Angle between segments | 30 |
| Cells per segment | 14 |

![The bend, outlined before Apply](../../images/tutorial/pipe-04-revolve.png)

The lines in the view show where it goes. If it turns the other way, type −30. Apply. Three
segments rather than one keep the round section round: blockMesh only knows the edges, and fills
what lies between them.

## 4. The second leg

The five end faces are picked. Press `E` and type `150` as the **Depth** and `50` as **Cells
along**. The patch `outlet` goes along to the new end.

![The second leg](../../images/tutorial/pipe-05-leg.png)

## 5. The wall

The reports (`F9`) warn about 16 faces without a patch: the wall of the bend and the second leg.

![Sixteen faces without a patch](../../images/tutorial/pipe-06-check.png)

1. Press `P`, then click `defaultFaces` in the legend: that picks them all.
2. Choose `wall` from the list in the dialog and press `Enter`.

![The faces go into the patch wall](../../images/tutorial/pipe-07-wall.png)

The report is gone. With the cells shown (`F4`), the inlet looks like this:

![The O-grid at the inlet](../../images/tutorial/pipe-08-inlet.png)

## 6. Export

`Ctrl+E`, **Export**, then `blockMesh` in the case folder: 284 000 cells.

![The export dialog](../../images/tutorial/pipe-09-export.png)

## Try this

- Click the step **Revolve** and type another angle or radius (**Axis through**). The second leg
  stays at the end of the bend.
- Click the step **Insert O-grid (1 + 4)** and give the pipe another radius.

## Next

[Flow past a cylinder](3-cylinder.md), or any other from the [list](README.md).
