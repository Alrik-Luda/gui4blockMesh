# Mesh commands

## edit_element
tip: Show what is selected in the Element section: a block, else a face, else an edge

Picks what is selected and brings the Element section of the
[[help::side_panel::WINDOW|side panel]] into view, with the editor that fits it: the
[[help::edit_block::WINDOW|block editor]] when a block is selected, else the
[[help::edit_face::WINDOW|face editor]] for a face, else the
[[help::edit_edge::WINDOW|edge editor]] for an edge.

## edit_face
tip: Show the selected face in the Element section: patch, cell counts and grading

Picks the selected [[help::glossary::FACE|face]] and brings the Element section into view,
with the [[help::edit_face::WINDOW|face editor]]: its [[help::glossary::PATCH|patch]], and the cell counts and
grading of the two block directions that lie in it.

## edit_edge
tip: Show the selected edge in the Element section: its shape and grading

Picks the selected [[help::glossary::EDGE|edge]] and brings the Element section into view,
with the [[help::edit_edge::WINDOW|edge editor]]: its shape and its [[help::glossary::GRADING|grading]].

## edge_straight
tip: Make the picked edges straight again

Makes the picked edges straight lines between their two points again. Straight
is what blockMesh assumes, so a straight edge is left out of the `edges` list.

## edge_arc
tip: Make the picked edges arcs

Makes each picked [[help::glossary::EDGE|edge]] an `arc`: part of a circle through
its two points. A new arc bulges away from the blocks. Set its radius, give it by angle and
axis, or flip it to the other side in the [[help::edit_edge::WINDOW|edge editor]].
To reshape it in the view, move the diamond on it with [[help::command::transform::MOVE]]:
with the tool on, drag the diamond, or pick it and type the shift. In the select tool, a drag
slides the diamond along the arc and leaves the circle as it is.

## edge_spline
tip: Make the picked edges splines through points along them

Makes each picked edge a `spline`: a smooth curve that passes through every one
of its points. To bend it, move the diamonds on the picked edge with
[[help::command::transform::MOVE]]; in the select tool, a drag slides a diamond along the
curve instead. Points can also be added, removed and spread in the
[[help::edit_edge::WINDOW|edge editor]].

blockMesh writes it as a Catmull-Rom spline.

## edge_polyline
tip: Make the picked edges poly-lines through points along them

Makes each picked edge a `polyLine`: straight pieces from point to point. The
cells follow the pieces, so a poly-line has corners where a spline would be smooth. Edit its
points like those of a spline.

## edge_bspline
tip: Make the picked edges B-splines near points along them

Makes each picked edge a `BSpline`: a smooth curve that starts and ends at the
edge's points but only passes near the points between, which pull it like handles. For the
same points it is smoother than a spline, and further from them. Edit its points like those
of a spline.

## edge_project
tip: Project the picked edges onto geometry, chosen in a window

Opens the [[help::edge_shape::PROJECT_WINDOW|Project edges window]], to make
the picked edges follow [[help::glossary::GEOMETRY|geometry]]: one surface, the line where
two surfaces meet, or a curve.

## edge_copy_shape
tip: Give the picked edge's shape to the matching edges

Gives the shape of the picked edge to the matching edges: the other edges
of the same [[help::glossary::BLOCK_DIRECTION|block direction]], in every block that uses
the edge. The shape is carried across the block sides the edges share, keeping its place
relative to the line between the ends and scaled to each edge's length. A block bent by one
curved edge is then bent the same way along all four.

## relations
tip: Open or close the Relations and locks window

Opens the [[help::relations::WINDOW|Relations and locks window]], or closes it when it is
open: adding [[help::glossary::RELATION|relations]] between the picked points and edges,
locking, anchoring, and the list of what there is.

## lock
tip: Lock the picked elements in place

Locks the picked points, edges, faces and blocks in place: every point keeps all three
coordinates, and edges, faces and blocks don't turn. A [[help::glossary::LOCK|locked]] element
doesn't move, neither by your own edits nor through a relation; an edit that would move it
has the locked coordinates put back. To lock only some axes, use the lock row of the
[[help::relations::WINDOW|Relations and locks window]].

## unlock
tip: Take the locks off the picked elements

Takes the locks off the picked elements, so that they can move again. It is a single step to
undo.

## assign_patch
tip: Open or close the Assign patch window on the selected faces

Opens the [[help::patch_editor::ASSIGN_PATCH_WINDOW|Assign patch window]], or closes it
when it is open. While it is open, the selection filter is set to faces, and the picked
faces can be put into a [[help::glossary::PATCH|patch]] or taken out of theirs.

## assign_region
tip: Open or close the Assign region window on the selected blocks

Opens the [[help::patch_editor::ASSIGN_REGION_WINDOW|Assign region window]], or closes it
when it is open. While it is open, the selection filter is set to blocks, and the picked
blocks can be put into a [[help::glossary::CELL_ZONE|region]] or taken out of theirs.

## non_conformal_couples
tip: Open the Non-conformal couples window

Opens the [[help::couples::WINDOW|Non-conformal couples window]], to join patches whose faces
need not match through createNonConformalCouples, after blockMesh has run.

## mirror
tip: Mirror the picked blocks across a plane

Opens the [[help::replicate::WINDOW|Pattern window]] to mirror the selection across a
plane, as a copy or in place of the original.

## linear_pattern
tip: Copy the picked blocks along a direction

Opens the [[help::replicate::WINDOW|Pattern window]] to copy the selection along a
direction, a spacing apart or one instance apart.

## polar_pattern
tip: Copy the picked blocks about an axis

Opens the [[help::replicate::WINDOW|Pattern window]] to copy the selection about an
axis, an angle apart or around the full circle.

## merge_points
tip: Open the Merge points window, to join points that lie close together

Opens the [[help::merge_points::WINDOW|Merge points window]], to join the selected
points into one, or only those closer than a tolerance.

## subdivide
tip: Switch the Subdivide tool on or off: cut a ring of blocks in two

Switches the [[help::subdivide::WINDOW|Subdivide tool]] on or off. While it is on,
pointing at a block edge shows the ring a cut would make; a click or a drag cuts the blocks
there in two.

## join_blocks
tip: Join the two picked blocks into one

Joins the two picked [[help::glossary::BLOCK|blocks]] into one, when they share a
face whose points belong to nothing else: the cells add up, the grading of the joined edges
becomes two [[help::glossary::GRADING_SEGMENT|segments]], and the side faces join. It undoes
a cut made with [[help::command::mesh::SUBDIVIDE]].

## split
tip: Split the mesh along a plane into a pair of coincident patches

Opens the [[help::split::WINDOW|Split window]], to cut the mesh along a plane into two
sides with a pair of patches between them.

## templates
tip: Open the Templates window, to add a ready-made mesh

Opens the [[help::templates::WINDOW|Templates window]], to add a
[[help::glossary::TEMPLATE|ready-made mesh]] from a few sizes.

## reorder_vertices
tip: Reorder the corners of the selected blocks: right side out, directions near +X, +Y, +Z

Reorders the corners of every selected [[help::glossary::BLOCK|block]], picked or
with all its corners selected: blocks that are inside out are turned right side out, and
the [[help::glossary::BLOCK_DIRECTION|directions]] x1, x2 and x3 run as near +X, +Y and +Z as
each block allows. Nothing moves, and cell counts and grading go with their directions. It
is a single step to undo.

## reorder_vertices_advanced
tip: Open the Reorder vertices window on the selected block, to choose the order

Opens the [[help::templates::REORDER_WINDOW|Reorder vertices window]] on the one
selected block, to choose which axes x1 and x2 run along.
