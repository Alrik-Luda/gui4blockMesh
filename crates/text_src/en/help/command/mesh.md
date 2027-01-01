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
needs: One face. If an earlier step cuts it, all its pieces get the patch; its cells and
  gradings need the whole block.

Picks the selected [[help::glossary::FACE|face]] and brings the Element section into view,
with the [[help::edit_face::WINDOW|face editor]]: its [[help::glossary::PATCH|patch]], and the cell counts and
grading of the two block directions that lie in it.

## edit_edge
tip: Show the selected edge in the Element section: its shape and grading
needs: One edge. If an earlier step cuts it, all its pieces get a straight or projected
  shape; a curve or a grading needs the whole edge.

Picks the selected [[help::glossary::EDGE|edge]] and brings the Element section into view,
with the [[help::edit_edge::WINDOW|edge editor]]: its shape and its [[help::glossary::GRADING|grading]].

## edge_straight
tip: Make the picked edges straight again
needs: Picked edges. The step goes on with the picks that are left, and with all pieces of
  one that was cut earlier.

Makes the picked edges straight lines between their two points again. Straight
is what blockMesh assumes, so a straight edge is left out of the `edges` list.

## edge_arc
tip: Make the picked edges arcs
needs: At least one picked edge. The step leaves out an edge that was cut earlier, as the
  curve was meant for the whole.

Makes each picked [[help::glossary::EDGE|edge]] an `arc`: part of a circle through
its two points. A new arc bulges away from the blocks. Set its radius, give it by angle and
axis, or flip it to the other side in the [[help::edit_edge::WINDOW|edge editor]].
To reshape it in the view, move the diamond on it with [[help::command::transform::MOVE]]:
with the tool on, drag the diamond, or pick it and type the shift. In the select tool, a drag
slides the diamond along the arc and leaves the circle as it is.

## edge_spline
tip: Make the picked edges splines through points along them
needs: At least one picked edge. The step leaves out an edge that was cut earlier, as the
  curve was meant for the whole.

Makes each picked edge a `spline`: a smooth curve that passes through every one
of its points. To bend it, move the diamonds on the picked edge with
[[help::command::transform::MOVE]]; in the select tool, a drag slides a diamond along the
curve instead. Points can also be added, removed and spread in the
[[help::edit_edge::WINDOW|edge editor]].

blockMesh writes it as a Catmull-Rom spline.

## edge_polyline
tip: Make the picked edges poly-lines through points along them
needs: At least one picked edge. The step leaves out an edge that was cut earlier, as the
  curve was meant for the whole.

Makes each picked edge a `polyLine`: straight pieces from point to point. The
cells follow the pieces, so a poly-line has corners where a spline would be smooth. Edit its
points like those of a spline.

## edge_bspline
tip: Make the picked edges B-splines near points along them
needs: At least one picked edge. The step leaves out an edge that was cut earlier, as the
  curve was meant for the whole.

Makes each picked edge a `BSpline`: a smooth curve that starts and ends at the
edge's points but only passes near the points between, which pull it like handles. For the
same points it is smoother than a spline, and further from them. Edit its points like those
of a spline.

## edge_project
tip: Project the picked edges onto geometry, chosen in a window
needs: Picked edges and one or two geometries. The step goes on with the picks that are
  left, and with all pieces of one that was cut earlier.

Opens the [[help::edge_shape::PROJECT_WINDOW|Project edges window]], to make
the picked edges follow [[help::glossary::GEOMETRY|geometry]]: one surface, the line where
two surfaces meet, or a curve.

## edge_copy_shape
tip: Give the picked edge's shape to the matching edges
needs: One picked edge of a block. The step needs the whole edge.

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
needs: Picked points, edges, faces or blocks. The step goes on with the picks that are left,
  and with all pieces of one that was cut earlier.

Locks the picked points, edges, faces and blocks in place: every point keeps all three
coordinates, and edges, faces and blocks don't turn. A [[help::glossary::LOCK|locked]] element
doesn't move, neither by your own edits nor through a relation; an edit that would move it
has the locked coordinates put back. To lock only some axes, use the lock row of the
[[help::relations::WINDOW|Relations and locks window]].

## unlock
tip: Take the locks off the picked elements
needs: Picked elements. The step goes on with the picks that are left, and with all pieces
  of one that was cut earlier.

Takes the locks off the picked elements, so that they can move again. It is a single step to
undo.

## assign_patch
tip: Open or close the Assign patch window on the selected faces
needs: Picked outer or loose faces; faces between two blocks are left out. A new patch needs
  a free name. The step goes on with the picks that are left, and with all pieces of one
  that was cut earlier. It needs the patch, if an earlier step makes it.

Opens the [[help::patch_editor::ASSIGN_PATCH_WINDOW|Assign patch window]], or closes it
when it is open. While it is open, the selection filter is set to faces, and the picked
faces can be put into a [[help::glossary::PATCH|patch]] or taken out of theirs.

## assign_region
tip: Open or close the Assign region window on the selected blocks
needs: Picked blocks and the name of the region. The step goes on with the picks that are
  left, and with all pieces of one that was cut earlier.

Opens the [[help::patch_editor::ASSIGN_REGION_WINDOW|Assign region window]], or closes it
when it is open. While it is open, the selection filter is set to blocks, and the picked
blocks can be put into a [[help::glossary::CELL_ZONE|region]] or taken out of theirs.

## non_conformal_couples
tip: Open the Non-conformal couples window
needs: Two different patches and a free name. The step needs both patches.

Opens the [[help::couples::WINDOW|Non-conformal couples window]], to join patches whose faces
need not match through createNonConformalCouples, after blockMesh has run.

## mirror
tip: Mirror the picked blocks across a plane
needs: Something picked and a plane. No copy may lie exactly on a block that is there. The
  step goes on with what is left of the picks, but needs the edge or the reference the plane
  was taken from.

Opens the [[help::replicate::WINDOW|Pattern window]] to mirror the selection across a
plane, as a copy or in place of the original.

## linear_pattern
tip: Copy the picked blocks along a direction
needs: Something picked and a direction. No copy may lie exactly on a block that is there.
  The step goes on with what is left of the picks.

Opens the [[help::replicate::WINDOW|Pattern window]] to copy the selection along a
direction, a spacing apart or one instance apart.

## polar_pattern
tip: Copy the picked blocks about an axis
needs: Something picked and an axis. No copy may lie exactly on a block that is there. The
  step goes on with what is left of the picks, but needs the edge or the reference axis it
  goes about.

Opens the [[help::replicate::WINDOW|Pattern window]] to copy the selection about an
axis, an angle apart or around the full circle.

## merge_points
tip: Open the Merge points window, to join points that lie close together
needs: Two or more points, close enough together if you merge by distance. No block may
  collapse further than to a wedge. The step goes on as long as two of the points are left.

Opens the [[help::merge_points::WINDOW|Merge points window]], to join the selected
points into one, or only those closer than a tolerance.

## subdivide
tip: Switch the Subdivide tool on or off: cut a ring of blocks in two
needs: An edge of a block. Its ring has to go on through every block it meets and must not
  cut one twice. The step needs the whole edge.

Switches the [[help::subdivide::WINDOW|Subdivide tool]] on or off. While it is on,
pointing at a block edge shows the ring a cut would make; a click or a drag cuts the blocks
there in two.

## join_blocks
tip: Join the two picked blocks into one
needs: Two blocks that share a face with four corners, in the same region, with side faces
  in the same patches, and that give one proper block. The step needs both blocks.

Joins the two picked [[help::glossary::BLOCK|blocks]] into one, when they share a
face whose points belong to nothing else: the cells add up, the grading of the joined edges
becomes two [[help::glossary::GRADING_SEGMENT|segments]], and the side faces join. It undoes
a cut made with [[help::command::mesh::SUBDIVIDE]].

## split
tip: Split the mesh along a plane into a pair of coincident patches
needs: A plane that crosses every block it meets in four edges of one direction, with blocks
  on both sides, and two free patch names. The step cuts whatever the plane meets by then.

Opens the [[help::split::WINDOW|Split window]], to cut the mesh along a plane into two
sides with a pair of patches between them.

## templates
tip: Open the Templates window, to add a ready-made mesh
needs: A place where no block of the template lies exactly on one that is there.

Opens the [[help::templates::WINDOW|Templates window]], to add a
[[help::glossary::TEMPLATE|ready-made mesh]] from a few sizes.

## reorder_vertices
tip: Reorder the corners of the selected blocks: right side out, directions near +X, +Y, +Z
needs: Picked blocks. The step goes on with the picks that are left, and with all pieces of
  one that was cut earlier.

Reorders the corners of every selected [[help::glossary::BLOCK|block]], picked or
with all its corners selected: blocks that are inside out are turned right side out, and
the [[help::glossary::BLOCK_DIRECTION|directions]] x1, x2 and x3 run as near +X, +Y and +Z as
each block allows. Nothing moves, and cell counts and grading go with their directions. It
is a single step to undo.

## reorder_vertices_advanced
tip: Open the Reorder vertices window on the selected block, to choose the order
needs: One block, and two different axes for x1 and x2.

Opens the [[help::templates::REORDER_WINDOW|Reorder vertices window]] on the one
selected block, to choose which axes x1 and x2 run along.

## reference_geometry
tip: Make a reference plane or axis from what is picked: offset, at an angle, through points, and more
needs: Picked points, edges, faces or references that give a plane or an axis the way you
  choose, and a free name. The step needs all of them, and the plane or axis follows them.

Opens the [[help::references::WINDOW|Reference geometry dialog]]: a plane or an axis made from
the picked points, edges, faces and reference geometry, the way SolidWorks makes them.

## snap_to_plane
tip: Move the picked points straight onto the picked reference plane, or the work plane
needs: Picked points, and a picked reference plane or a work plane. The step goes on with
  the points that are left, but needs the reference plane.

Moves every picked point (the corners of picked edges, faces and blocks too) straight onto the
picked [[help::references::WINDOW|reference plane]], or, with none picked, onto the work plane:
each to its nearest place on it, the curves at it following, as one undo step. Points on the
plane already stay. [[help::command::mesh::LOCK_TO_PLANE]] also keeps them there.

## lock_to_plane
tip: Snap the picked points onto the reference plane and keep them on it, even when it moves
needs: Picked points and a reference plane. The step goes on with the points that are left,
  but needs the plane.

Does what [[help::command::mesh::SNAP_TO_PLANE]] does and adds the relation On a plane: the
[[help::relations::WINDOW|relations]] keep the points on that reference plane through later
edits, and moving or turning the plane takes them along. It needs a reference plane (picked,
or the work plane); the world planes are no reference. The relation is listed with the others
and removed when the plane is deleted.

## variables
tip: Name numbers and expressions to use in any number field
needs: Names of letters, digits and `_`, and expressions that can be worked out. A variable
  that a step uses cannot be removed.

Opens the [[help::variables::WINDOW|Variables dialog]]: names with numbers or expressions,
written at the top of the blockMeshDict and used in the fields that hold a number.

## quality
tip: Open or close the Mesh quality dialog: what checkMesh would report for this mesh
needs: Blocks whose cells meet. A mesh of more than 5 million cells is worked out only when
  you ask for it.

Opens the [[help::mesh_quality::WINDOW|Mesh quality dialog]], or closes it when it is open:
non-orthogonality, skewness, aspect ratio and volume of the cells blockMesh would make, and
where the worst of them are.
