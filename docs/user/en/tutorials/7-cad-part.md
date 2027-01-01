# A CAD part

_Last changed: 2026-12-25_

An S-shaped duct from a STEP file: round at the inlet, elliptic at the outlet, which lies 60 mm
higher. You lay an O-grid through it and let blockMesh pull its wall onto the part. It takes
about 30 minutes.

You need [`s-duct.step`](../../examples/s-duct/s-duct.step). The finished case is in the
[same folder](../../examples/s-duct). Make a new dictionary in millimetres first, as in
[the first tutorial](1-backward-step.md).

## 1. The part

Choose File > Import geometry… and open `s-duct.step`.

![The part, read but not yet imported](../../images/tutorial/projection-01-import.png)

blockMesh projects onto triangles, not onto CAD surfaces. **Largest deviation** says how far the
triangles may be off: 0.1 mm is fine here, and well below a cell. Click **Import**. The
triangles go into `constant/geometry` of your case, and the view shows the part.

![The part](../../images/tutorial/projection-02-part.png)

## 2. An O-grid from end to end

1. Mesh > Templates…, **O-grid, improved (4 + 8)**: **Depth (z)** `300`, **Radius** `50`,
   **Cells per direction** `10`, at the origin.
2. Bring its far end onto the outlet. Press `1` and `B`, look from the right (`Alt+2`) and drag
   a box round the points of the far end: 17 of them.
3. Press `S` and type `1.6` for x and `0.7` for y: the circle of 50 mm becomes an ellipse of
   80 by 35 mm. The pivot is the middle of the picks, so the end stays where it is.
4. Press `M` and type `60` for y.

![The far end on the outlet of the part](../../images/tutorial/projection-03-ends.png)

`F7` switches to X-ray, which shows the blocks inside the part.

The template with eight blocks round its core, rather than four, is worth it: each edge then
starts near the part. blockMesh moves the points of an edge to the nearest place on the surface,
and from far away the nearest place is easily a wrong one.

## 3. The edges along the duct

Press `2` and pick the eight long edges on the outside, turning the view for those at the back.
Choose Mesh > Edge shape > Project onto geometry…; the dialog has `s_duct` already. Click
**Project**.

![Eight edges, and where they will go](../../images/tutorial/projection-04-project.png)

## 4. Rings

Between its edges a block's face is only interpolated. One stretch of 300 mm would cut the
corners of the S, so give it rings in between.

Press `Ctrl+R` for **Subdivide**, set **Cuts** to `3`, and click one of the long edges. The
cuts go through all blocks. As the edges are projected, the new points are too.

![Three cuts along the picked edge](../../images/tutorial/projection-05-subdivide.png)

Press `Esc`. Now pick the edges round the outside of the three rings, 24 in all, and project
them as before.

![The edges of the three rings](../../images/tutorial/projection-06-rings.png)

Leave the edges at the two ends as they are, arcs of the circle and the ellipse. The part has
flat ends, and for a point in the plane of such an end the nearest place on the part is right
where it is: projected, those edges would become straight.

![The blocks on the part](../../images/tutorial/projection-07-projected.png)

## 5. Cells and check

Give the blocks of each of the four stretches `15` cells along the duct. One block of a stretch
is enough, the others follow.

![Cells along the part](../../images/tutorial/projection-08-check.png)

The patches `inlet`, `outlet` and `wall` came with the template. The reports have only a note
about the geometry.

## 6. Export

![The export dialog](../../images/tutorial/projection-09-export.png)

`blockMesh` makes 72 000 cells. Their volume is 0.3 % below that of the part, and most of the
wall lies within half a millimetre of it, near the outlet within two. More rings bring it closer:
click the step **Subdivide** and type another number of cuts, then project the new edges and
set the cells of the new stretches.

## Next

[A small turbine](8-turbine.md), or any other from the [list](README.md).
