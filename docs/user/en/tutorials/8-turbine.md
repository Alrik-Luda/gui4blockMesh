# A small turbine

_Last changed: 2027-01-01_

A walk through gui4blockMesh, from an empty dictionary to a mesh ready for blockMesh. You
build a small in-pipe turbine: an **inlet pipe**, a stationary **hub cap** with a pointed tip,
a **rotor** of twelve blades with a tip gap, and an **outlet ring** around the hub. On the
way you meet nearly every tool: anchors, faces and blocks, extruding and revolving, relations,
merging, mirroring, polar copies, subdividing, rotating and scaling, cells and grading,
regions, patches and non-conformal couples.

It takes about two hours. If the program is new to you, do
[the first tutorial](1-backward-step.md) before;
[what all tutorials assume](README.md#what-they-all-assume) holds here too. The finished case is
in [`examples/turbine`](../../examples/turbine/system).

## The turbine

![The flow path of the turbine, with the blade and the end views](../../images/tutorial/turbine-00-drawing.svg)

Everything is in millimetres, around the z axis, with the flow toward +z.

- **Inlet pipe**: Ø100, meshed as an O-grid. Its core is split 2 × 2, and the
  core's middle point is the tip of the hub cap at the origin.
- **Hub cap**: a cone with a 90° tip, rounding off to Ø80 at z = 60. It stands still: it
  shields the bearing. The outer blocks of the O-grid run on over it.
- **Rotor**: z = 60 to 110, between two non-conformal interfaces. The hub rises from Ø80 to
  Ø120 along the blade (z = 65 to 105), and the shroud widens with it so that the flow area
  stays the same. Twelve blades, each 5° thick, curved from the axis at the leading edge to
  30° at the trailing edge, with a 0.5 mm gap between their tips and the shroud. It rotates: its blocks form the
  cell zone `rotor`.
- **Outlet ring**: Ø120 to Ø156.2, to z = 210.
- **Last step**: the inlet and the outlet are lengthened to five diameters: the inlet to
  z = −500, the outlet by 5 × (156.2 − 120) = 181 to z = 391.

You build a quarter of the pipe and one blade passage and copy them around the axis; the outlet
ring goes round in one step.

## Getting ready

### 1. A new dictionary

Make a new dictionary `system/blockMeshDict` in a folder `turbine`, and open Edit >
Preferences… (`Ctrl+Comma`):

1. On the page **General**, set **Display unit** and **Write-back unit** to `mm`, each with
   its tick for this project.
2. On the page **Editing**, tick **Close faces and blocks: automatically**, so that four
   edges round a face make the face.

![Faces that close by themselves](../../images/tutorial/turbine-01-editing.png)

### 2. The tip of the cap, at the origin

The tip of the hub cap is the origin, on the axis. Every later rotation and copy turns
about it.

1. Press `Alt+1` to look at the front, along the z axis.
2. Press `Alt+V` (Mesh > Create > Vertex). A point appears, and the dialog of its step on the
   right. Type `0`, `0`, `0` for x, y and z and press `Enter`.

A point whose place you typed is anchored: nothing but you ever moves it. `Enter` does the same
where the field shows the right number already.

![The tip, anchored](../../images/tutorial/turbine-02-anchored.png)

An anchor shows as a small badge at the point; View > Relation marks hides them, which keeps the view clear.
The pictures from here on are taken without them.

## Part 1: the inlet pipe and the cap

You build a quarter of the pipe, from 0° to 90°: the core's quarter and one outer block,
which you mirror to make the second outer block.

### 3. The core of the inlet

Make four points of the inlet face at z = −100, each as the origin (`Alt+V` and three
coordinates):

| Point | x | y | z |
|---|---|---|---|
| core middle | 0 | 0 | −100 |
| core side at 0° | 17 | 0 | −100 |
| core corner | 15 | 15 | −100 |
| core side at 90° | 0 | 17 | −100 |

Join them with edges: pick two points (click one, `Shift`+click the other) and press
`Alt+E`. Go round the core's quarter: middle, side at 0°, corner, side at 90°, back to the
middle. The closed loop of four becomes a face.

### 4. The wall

Make the point `50 0 −100` on the wall. The rest of the wall is this point, turned:

1. With the point picked, press `Shift+E` (Mesh > Shape > Revolve).
2. Set **Axis** Z through `0`, `0`, `0`, **Segments** `1` and **Angle between segments** `45`.

   ![The wall from one turned point](../../images/tutorial/turbine-03-wall.png)

3. Apply. You get the point at 45° and the arc between the two, exactly round, where typed
   coordinates would be rounded.

Join the side at 0° with the wall at 0°, and the wall at 45° with the corner. The second face
closes.

![The two faces of the inlet](../../images/tutorial/turbine-04-inlet.png)

The core keeps straight sides, which saves typing; only the wall is curved.

### 5. The pipe

Press `3` for the face filter, pick both faces (`Shift`+click the second) and press `E`
(Mesh > Shape > Extrude). The blocks grow toward you, along +z. Type `100` as the **Depth** and
`25` as **Cells along**. The arc comes along to the far end.

![The quarter of the pipe, extruded to z = 0](../../images/tutorial/turbine-05-pipe.png)

### 6. One tip, not two

The core's middle reached the origin, where the anchored tip already is: two points now lie
on each other. Merge them:

1. Press `1` for the point filter. Rest the pointer on the origin until the stack disc opens,
   and `Shift`+click both points on it.
2. Choose Mesh > Merge points…, pick **into one of them, where it is**, choose the anchored
   point (the first one made, with the lower number) and Apply.

![Merging the core's end into the anchored tip](../../images/tutorial/turbine-06-merge.png)

### 7. The cone

The core's far end becomes the cone of the cap: a 90° tip means that every point of it lies
as far along z as it lies from the axis. Pick the three points of the core's end that are
not the tip, one at a time, and type their new z in the **Element** section:

| Point | new z |
|---|---|
| 17 0 0 | 17 |
| 15 15 0 | 21.21 |
| 0 17 0 | 17 |

![The core ending on the cone of the cap](../../images/tutorial/turbine-07-cone.png)

### 8. The face at the rotor's inlet

The outer block continues over the cap, up to the rotor's inlet at z = 60. Make its far
face, then the block between the two faces:

1. Make the points `40 0 60` (hub) and `64.03 0 60` (shroud) and join them with `Alt+E`.
2. Press `2`, pick that edge and revolve it like the wall: `Shift+E`, Z through the origin, one
   segment of `45`°. An edge sweeps a face, with an arc at the hub and one at the shroud.
3. Press `3`, pick the slanted face at the far end of the pipe's outer block (from the
   core's edge on the cone out to the pipe wall at z = 0) and `Shift`+click the new face.

![The slanted face and the face at the rotor's inlet, picked](../../images/tutorial/turbine-08-cap-faces.png)

### 9. The block over the cap

1. Press `Alt+B` (Mesh > Create > Block): the block between the two faces appears.
2. Shape its two edges over the cap. Pick each and choose Mesh > Edge shape > Arc. Then use
   a relation to make the edge from `17 0 17` to `40 0 60` tangent to the core block's edge
   in the same plane: open Mesh > Relations > Relations and locks…, select the core block's
   edge from `0 0 0` to `17 0 17` first, `Shift`+click the edge from `17 0 17` to `40 0 60`,
   and click **Tangent**.
3. The edge at 45° has no such neighbour, so give it one for a moment. Create a temporary
   reference edge between `0 0 0` and `15 15 21.21` with `Alt+E`. The face it crosses is
   already complete and keeps its points, so nothing happens to it. Make the edge from
   `15 15 21.21` to `28.28 28.28 60` tangent to the reference edge in the same way. Then
   click **Remove** on this last tangent in the window and delete the reference edge; the
   arc keeps its shape. (Without the Remove, the program warns that the relation lost its
   edge.)
4. To keep the cross-section constant along the flow, set the block's two shroud edges by
   hand, with Mesh > Edit edge…, Arc **By** a point on it:

   | Edge | Point on it |
   |---|---|
   | 50 0 0 to 64.03 0 60, the shroud | 58.08 0 30 |
   | the wall at 45° to the shroud at 45° | 41.07 41.07 30 |

![The block over the cap, shaped](../../images/tutorial/turbine-09-cap.png)

The shroud widens over the cap as the hub grows, so that the flow area stays that of the
pipe.

### 10. The cells of the quarter

Set the cells now: the copies you make next take them along.

1. Press `4` for the block filter, click the core's block and press `F2` (Edit block). The
   arrows in the view show its directions. Set the two directions across the pipe to `6`
   cells each and Apply.
2. Click the outer block of the pipe and press `F2`. Set the direction from the core to the
   wall to `8` cells, and Apply. Along the pipe it has its 25 already.

A count you change carries on to every block that shares that direction, so the block over
the cap takes the 8 cells too.

![The outer block's cells in Edit block](../../images/tutorial/turbine-10-cells.png)

### 11. The other half of the quarter

1. With the block filter, pick the two outer blocks (the pipe's and the cap's).
2. Choose Mesh > Pattern > Mirror. Set **Plane normal** to typed `1`, `−1`, `0` and
   **Plane through** `0`, `0`, `0`: the plane through the axis at 45°. The view shows the
   copies as faint lines. Apply.

![The Pattern window mirroring the outer blocks across the 45° plane](../../images/tutorial/turbine-11-mirror.png)

The mirrored blocks land on the core's side at 90° and join it there.

### 12. The stator

Press `A` to select everything and choose Mesh > Pattern > Polar. Set **Axis** Z,
**Axis through** `0`, `0`, `0` (the anchored tip), tick **Full rotation** and set **Copies**
to `3`. Apply.

![The quarter copied around the axis](../../images/tutorial/turbine-12-stator-polar.png)

The copies meet their neighbours exactly and join into one pipe: a full O-grid, and its
outer ring running over the cap.

### 13. The stator's side of the rotor inlet

Name the stator's faces at z = 60 now, while nothing else lies there:

1. Press `P` (Mesh > Assign > Patch) and `3` for the face filter.
2. Look from the side (`Alt+2`), press `B` and drag a box around the downstream end only.
3. Choose **New patch…**, name it `rotorInlet_stator`, type `patch`, and press `Enter`.
   Close the window with `P`.

![The stator, with the rotorInlet_stator faces](../../images/tutorial/turbine-13-stator.png)

## Part 2: the rotor

You build one blade passage, from −2.5° to 27.5°: 30°, a twelfth of the ring. The 5° from
−2.5° to 2.5° become the blade.

### 14. The rotor's inlet face

1. Make the three points of the passage's edge at −2.5°, at z = 60:

   | Point | x | y | z |
   |---|---|---|---|
   | hub | 39.96 | −1.74 | 60 |
   | blade tip | 63.47 | −2.77 | 60 |
   | shroud | 63.97 | −2.79 | 60 |

   The blade tip lies 0.5 below the shroud: the layer between them is the tip gap.
2. Join hub to blade tip and blade tip to shroud with `Alt+E`.
3. Pick the two edges and revolve them once by `30`° about the axis (`Shift+E`, as in step 8).
   Two faces appear, the passage and the tip gap, with arcs at the hub, the blade tip and the
   shroud.

![One edge at −2.5°, about to become the rotor's inlet face](../../images/tutorial/turbine-14-rotor-face.png)

Why turn the edge instead of typing the points at 27.5°? Typed positions are rounded. When
the twelve passages are copied around later, the 27.5° side of one passage must land
exactly on the −2.5° side of the next, or they won't join. A turned edge lands exactly.

The rotor's points at z = 60 lie on the stator's face but are not the stator's points:
rotor and stator stay apart there, as an interface needs.

### 15. Through the rotor

Extrude the two faces three times, toward you in the front view (`Alt+1`):

1. Pick both faces (`3`), press `E` and type the depth `5` and `2` cells along: to the blade's
   leading edge at z = 65.
2. The new faces stay picked: press `E` again and type `40` and `16` cells: to the trailing edge
   at z = 105.
3. Widen the trailing end to the hub and shroud of the outlet. Press `1`, pick the two hub
   points at z = 105, and press `S` for the scale tool. Put its pivot on the axis: press `P`
   to edit the pivot, click **Move to origin**, and press `P` again. Type `1.5` for x and for y.
   Do the same with the two blade-tip points (`1.2215`) and the two shroud points (`1.2198`).
4. Pick the two faces at z = 105 and extrude them by `5` with `2` cells, to z = 110.

![The passage extruded through the rotor](../../images/tutorial/turbine-15-passage.png)

The pictures of the rotor are taken in X-ray (`F7`), which shows the blocks behind the
faces.

### 16. The blade

The blade is the 5° at the −2.5° side of the passage, from the leading to the trailing edge.

1. Press `Ctrl+R` for the subdivide tool and `2` for the line filter, and pick the hub edge
   at z = 60 (the arc from −2.5° to 27.5°).
2. In the Subdivide window, set **Picked edge at** to `0.167` and click **Cut**. The ring
   cuts the passage at 2.5°, all the way through. The fraction counts from the edge's
   first point, the one you typed; if the ring shows at the other end, use `0.833`.
3. Press `4`, pick the block between the cut and the −2.5° side, at the hub, between the
   leading and the trailing edge: that block is the blade.

![The blade's block picked](../../images/tutorial/turbine-16-blade-block.png)

4. Press `Delete`. The blade is now a gap in the mesh; its faces go to the walls.

![The gap the blade leaves](../../images/tutorial/turbine-17-blade-gap.png)

The blade-tip layer stays over the gap: the flow passes between the blade and the shroud.
The cut shared out the cells, so the blade's width already has its own few.

### 17. The blade's turn

A turbine blade turns the flow: turn its trailing edge by 10.59° about the axis, and the
outlet end of the passage a little further, so that the blade leaves at 30°.

1. Press `1` and `Alt+2` to look from the side, press `B` and drag a box around the
   passage's points at z = 105 and z = 110.
2. Press `R` for the rotate tool, move its pivot to the origin as before, and type `10.59` for
   z.
3. Box only the points at z = 110 and turn them by another `2.85`: over those last 5 mm the
   passage then runs at 30° to the axis.

![The trailing end of the passage turned](../../images/tutorial/turbine-18-turned.png)

### 18. The passage's cells

Set them before copying, as for the stator. Along the flow they came with the extrusions. Press
`4` and `F2` on each block in turn:

1. The tip layer over the blade: `2` cells from the blade tip to the shroud.
2. The passage between the leading and the trailing edge: `12` cells across the passage, and
   `12` from hub to blade tip, graded so that the cells shrink toward the tip. The ratio is the
   last cell over the first along the direction's arrow: `0.1` if the arrow points out to the
   tip, `10` if it points in to the hub.

The cut in the next step shares the passage's 16 cells along the flow between its halves.

![The passage's cells and grading in Edit block](../../images/tutorial/turbine-19-rotor-cells.png)

The tip layer's cells are only 0.25 mm high. The grading brings the passage's cells down to
meet them, so that no cell is many times its neighbour.

### 19. Curves along the blade, by relations

Between the leading and the trailing edge the hub rises and the blade curves. Each edge
along that stretch becomes two arcs, and Tangent relations shape them, so nothing is
typed:

- the first arc leaves the straight piece before the leading edge along that piece;
- the second arc joins the straight piece after the trailing edge along that one, at 30°;
- and the two arcs meet each other smoothly in the middle.

1. Press `Ctrl+R` and `2`, pick the hub edge on the blade's side (it runs along the flow
   from the leading edge, z = 65, to the trailing edge, z = 105, where the passage meets
   the gap at 2.5°), set **Picked edge at** to `0.5` and click **Cut**. The ring runs
   through the whole passage; the 16 cells along the flow become 8 and 8.
2. Click the first half of that hub edge and choose Mesh > Edge shape > Arc; do the same
   for the second half.
3. Open Mesh > Relations > Relations and locks…. Add three tangents, each time clicking
   the reference first and `Shift`+clicking the follower, then clicking **Tangent**:

   | Reference | Follower |
   |---|---|
   | the straight hub edge before it (z = 60 to 65) | the first arc |
   | the first arc | the second arc |
   | the straight hub edge after it (z = 105 to 110) | the second arc |

   The middle point is free: the relations slide it to where the two arcs can meet both
   straight pieces and each other.

![The hub's two arcs with their three tangents](../../images/tutorial/turbine-20-tangents.png)

4. Do the same, two arcs and three tangents, for the other seven edges along the blade:

   | Edge between the leading and the trailing edge | at |
   |---|---|
   | hub | 27.5° (the far side of the passage) |
   | blade tip | −2.5°, 2.5° and 27.5° |
   | shroud | −2.5°, 2.5° and 27.5° |

   Each time the references are the straight edges before and after it at the same radius
   and angle (the blade tip's run 0.5 below the shroud's).

Every one of the eight edges is built the same way from its own straight pieces: both
sides of the blade get the same curve, the blade keeps its 5°, and the blade tip stays
0.5 below the shroud all along. An arc leaving the trailing edge bends back toward the hub
at once, so the exit is flat: the curves stay within the final hub and shroud. The
relations stay in the dictionary as comments.

### 20. Twelve passages

Pick the rotor's blocks: press `4`, look from the side (`Alt+2`), press `B` and drag a box
around the rotor only. Choose Mesh > Pattern > Polar, Axis Z through `0`, `0`, `0`, tick
**Full rotation**, **Copies** `11`, and Apply.

![The passage copied around the axis](../../images/tutorial/turbine-21-rotor-polar.png)

Then join the passages where they meet. The relations shaped each passage's edges on its
own, so where two passages meet at mid-blade, their blade-tip and shroud points lie a hair
apart: less than a ten-thousandth of a millimetre, but not on each other. Pattern only
joins points that land exactly, so those stay separate, and the walls of the two passages
would not meet there.

1. Press `1`, look from the side, press `B` and drag a box around the rotor's points.
2. Choose Mesh > Merge points…, pick **only those closer than** and type
   `0.01` (mm), and Apply. The points at the twelve joins merge in pairs. They are not exactly on
   each other, since the relations that shape the curves are solved only so closely.

![Merging the passages' points that lie a hair apart](../../images/tutorial/turbine-22-joins.png)

### 21. The rotor's sides of the interfaces

At z = 60 the rotor's faces lie on the stator's. Box-pick both, then take the stator's out:

1. Press `P` and `3`, look from the side, press `B` and drag a box around the faces at
   z = 60.
2. In the legend, `Shift`+click `rotorInlet_stator`: its faces leave the selection.
3. Choose **New patch…**, name it `rotorInlet_rotor`, type `patch`, `Enter`.
4. Box the faces at z = 110 (only the rotor has faces there yet) and make them the new
   patch `rotorOutlet_rotor`.

![The rotor with its two interface patches](../../images/tutorial/turbine-23-rotor.png)

## Part 3: the outlet ring

### 22. All the way round

1. Make the points `60 0 110` (hub) and `78.1 0 110` (shroud) and join them.
2. Pick the edge and press `Shift+E`: Z through the origin, `8` **Segments**, and this time
   **Full rotation**. Eight faces make the ring at once.

   ![One edge, about to become the ring](../../images/tutorial/turbine-24-ring.png)

3. Apply. The eight faces are picked: press `E` and type `100` as the depth, to z = 210, and
   `20` cells along.
4. Box the faces at z = 110, `Shift`+click `rotorOutlet_rotor` in the legend to take the
   rotor's out, and make the rest the new patch `rotorOutlet_stator`.

![The outlet ring behind the rotor](../../images/tutorial/turbine-25-outlet.png)

## Part 4: regions, patches and couples

### 23. The rotor region

The rotating part must be a cell zone, so that OpenFOAM's mesh motion can move it. In
gui4blockMesh that is a **region**:

1. Press `Shift+P` (Mesh > Assign > Region). The selection filter switches to blocks.
2. Pick the rotor's blocks: from the side, `B` and a box around the rotor only.
3. Choose **New region…**, type `rotor` and press `Enter`.

![The rotor's blocks going into the region rotor](../../images/tutorial/turbine-26-region.png)

Close the window with `Shift+P`. The hub cap is not in it: it stands still.

### 24. Patches

1. Press `P` and `3`, box the faces at the inlet end (z = −100) and make them the new patch
   `inlet`, type `patch`. Do the same for the outlet end (z = 210), as `outlet`.
2. Everything else on the outside is wall: the pipe, the cap, the hub, the shroud and the
   blades. Use the default patch for them: right-click `defaultFaces` in the legend,
   Edit default patch…, name it `walls`, set the type to `wall`, and Apply.

![The default patch as walls](../../images/tutorial/turbine-27-patches.png)

### 25. The couples

Choose Mesh > Non-conformal couples…. Name the first couple `rotorInlet`, with **Owner**
`rotorInlet_stator` and **Neighbour** `rotorInlet_rotor`, and Apply. Click **New couple**
and add `rotorOutlet`, owner `rotorOutlet_rotor`, neighbour `rotorOutlet_stator`. Their
transform stays **None**: the two sides lie on each other.

![The two couples in the Non-conformal couples window](../../images/tutorial/turbine-28-couples.png)

### 26. Check

Open the reports panel (`F9`) and turn on the cell divisions (`F4`). There should be no
errors and no warnings, only notes: the faces going to the default patch `walls`, the couples
to be made after blockMesh, and which points the relations moved.

![No errors and no warnings, with the cell divisions](../../images/tutorial/turbine-29-check.png)

A warning that cells jump in size names the two blocks: open one with `F2` and give it
more cells, or grade it toward the shared face.

## Part 5: room for the flow

### 27. Five diameters upstream and downstream

The flow needs room before and after the turbine: five diameters is the rule of thumb.

1. Look from the back (`Alt+Shift+1`). Click `inlet` in the legend: its faces are picked.
   Press `E` and type the depth `400`, to z = −500, and `30` cells along. In Edit block, grade
   the direction along the pipe so that the cells grow away from the turbine: a ratio of `6`
   along an arrow pointing away from it, `0.167` along one pointing toward it.
2. Look from the front (`Alt+1`), click `outlet` in the legend, press `E` and type
   `181.02`, to z = 391: five times the outlet's 36.2 mm gap between hub and shroud, and `20`
   cells, growing downstream with a ratio of `4`.

The patches `inlet` and `outlet` move to the new ends.

![The turbine with its inlet and outlet lengthened](../../images/tutorial/turbine-30-extended.png)

### 28. Export

Export with `Ctrl+E`. The export also writes `createNonConformalCouplesDict` beside the
blockMeshDict.

![The export dialog](../../images/tutorial/turbine-31-export.png)

## In OpenFOAM

In the case folder, run:

```sh
blockMesh
createNonConformalCouples
```

To make the rotor turn, give the case a `constant/dynamicMeshDict` with a solid-body mover
for the cell zone `rotor`, turning about the axis `(0 0 1)` through the origin. The
OpenFOAM 14 tutorial `incompressibleFluid/propeller` has such a file to start from; change
its cell zone, axis and speed.

## Next

- The other [tutorials](README.md), if you started with this one.
- [Workflows](../workflows.md) has shorter routes through common tasks.
- [Tools](../tools.md) has every tool in full, and [Reference](../reference.md) the text of every
  window and command.
