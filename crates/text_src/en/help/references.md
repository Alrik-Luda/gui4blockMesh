# Reference geometry

Tips and documentation of the Reference geometry dialog.

## window
title: Reference geometry
tip: Make a reference plane or axis from what is picked; they help place and hold the mesh

Mesh > Reference geometry opens this dialog. A reference plane or axis is not meshed: it is a
guide to draw on, snap to and hold points against. Pick what it is made from first (points,
edges, faces, other reference planes and axes), then choose Plane or Axis. The dialog lists
the ways the picks allow, the likeliest first, as SolidWorks offers them:

- Planes: offset from a plane or flat face by a distance; parallel to it through a point; at
  an angle about a line (an edge or axis), turned from a plane; through three points; through
  a line and a point; the mid plane between two planes (halfway between parallel ones, else
  halving their angle); normal to a line at a point; or a world plane (YZ, ZX, XY) through the
  first picked point or the origin.
- Axes: along a straight edge or axis; through two points; where two planes meet; normal to a
  plane through a point; the axis of an arc's circle; or a world axis through the first picked
  point or the origin.

Flip turns the plane's normal or the axis round. The view shows the plane or axis before
Create, which adds it as one undo step under its name and picks it. Planes are drawn as
translucent squares and axes as dash-dot lines, sized to the model and named; click one's
frame or line to pick it (the mesh under the pointer comes first). Move and Rotate take picked
references along with the rest of the picks; Scale leaves them. Delete removes them. They are
kept in the blockMeshDict as comments blockMesh skips, and listed in the Inventory.

## kind
title: Plane or axis
tip: Make a plane or an axis

## method
tip: How the picks make it; the ways they allow, the likeliest first

## flip
tip: Turn the plane's normal or the axis round

## name
tip: Its name, unique among the references
