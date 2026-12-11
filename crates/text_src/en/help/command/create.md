# Create commands

## join_automatically
tip: Close faces and blocks by themselves: an edge that closes a loop makes a face, a face that closes a shell makes a block

Switches joining on or off. While it is on, an edge that closes a loop of three or
four edges makes their [[help::glossary::FACE|face]], and a face that closes a shell makes the
[[help::glossary::BLOCK|block]] inside, as part of the same step. It is off by default.

## vertex
tip: Create a point at the placement point

Creates a [[help::glossary::POINT|point]] at the placement point: the middle of the
selection, else under the pointer on the plane facing the view, else the point the camera
looks at. The new point is selected, so a transform tool can move it at once.

## edge
tip: Create an edge: from two new points, from one point, or between two

Creates an [[help::glossary::EDGE|edge]]. Between two selected points it joins them;
from one selected point it runs to a new point under the pointer; with nothing selected it
makes two new points around the placement point, along the axis nearest to the screen's
horizontal. New edges are a convenient length on screen, rounded to 1, 2 or 5
times a power of ten. The new edge is selected.

## face
tip: Create a face: from nothing, from three or four points, or from edges

Creates a [[help::glossary::FACE|face]] of three or four corners. Picked points are put
in order around their middle. Picked edges are read as a loop: a closed loop of three or four
is that face, an open chain of two or three is closed by one more edge, two separate edges
are joined into a quad, and a single edge becomes one side of a new square, on the side of
the pointer. With nothing selected, it makes a square in the axis plane nearest to the
screen.

## block
tip: Create a block: from nothing, from eight points, from two faces or from a closed shell

Creates a [[help::glossary::BLOCK|block]]: from eight selected points; from two
picked faces, the block between them; from a closed shell of picked faces, the block they
bound; or, with nothing selected, a box at the placement point. Two faces that share an edge,
or two triangles, give a wedge: a block with one edge collapsed. The corners are put in a
right-handed order.

The new block takes the cell counts and grading of the blocks it shares edges with, and 10
even cells elsewhere. It is selected, and the [[help::edit_block::WINDOW|block editor]]
opens on it.

## extrude
tip: Grow a block out of each picked face, along its normal

Grows a new [[help::glossary::BLOCK|block]] out of each picked
[[help::glossary::FACE|face]], along its normal: away from its block, or toward you for a face
of no block. Faces that share an edge give blocks that share a side. The picked face becomes
an internal face, and the new outer face takes its [[help::glossary::PATCH|patch]]. Faces
between two blocks are left out, with a note.

The new blocks take the cell counts of the blocks below, and 10 cells across. Their outer
faces are selected, so a transform tool can move them at once, and the
[[help::edit_block::WINDOW|block editor]] opens on the first new block, with the depth
to type.

## edit_block
tip: Show the selected block in the Element section: cell counts, grading, region

Picks the selected [[help::glossary::BLOCK|block]] and brings the Element section of the
[[help::side_panel::WINDOW|side panel]] into view (switching the panel on if it is off),
with the [[help::edit_block::WINDOW|block editor]] for its [[help::glossary::CELL_COUNT|cell counts]],
[[help::glossary::GRADING|grading]] and [[help::glossary::CELL_ZONE|region]]. It needs
exactly one block, picked or [[help::glossary::IMPLIED_ELEMENT|implied]] by its selected
corners.

[[help::command::mesh::EDIT_ELEMENT]] does the same for whatever is selected.
