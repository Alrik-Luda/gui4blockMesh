# Selection commands

## filter_auto
tip: Pick whatever lies nearest the pointer: point, edge, face or block

Sets the selection filter to auto: a click finds a point, else an edge, else a face under
the pointer, and the kind found becomes the active kind. Blocks are only found with
[[help::command::selection::FILTER_BLOCKS]]. Holding Shift with a click finds only the active
kind, so a Shift-click that misses a point and hits an edge does nothing.

## filter_points
tip: Pick points only

Sets the selection filter to points: hovering and clicking find only
[[help::glossary::POINT|points]], and the other elements are dimmed. Changing the filter
changes neither what is selected nor what is implied.

## filter_lines
tip: Pick edges only

Sets the selection filter to edges: hovering and clicking find only
[[help::glossary::EDGE|edges]], and the other elements are dimmed.

## filter_faces
tip: Pick faces only

Sets the selection filter to faces: hovering and clicking find only
[[help::glossary::FACE|faces]], and the other elements are dimmed.

## filter_blocks
tip: Pick blocks only

Sets the selection filter to blocks: hovering and clicking find only
[[help::glossary::BLOCK|blocks]], and the other elements are dimmed. Auto never finds blocks,
so this filter is the way to pick them.

## all
tip: Pick every element of the current kind

Picks every element of the current kind: every point, edge, face or block, as the filter or
the active kind says. What else was picked stays picked. With points, the edges, faces and
blocks follow as [[help::glossary::IMPLIED_ELEMENT|implied]] elements, and a transform moves
the whole mesh.

## none
tip: Select nothing

Clears the selection.

## invert
tip: Pick the elements of the current kind that are not selected, and let go of the rest

Picks the elements of the current kind that are not selected, picked or implied, and lets go
of everything else, so that nothing implies the old selection back.

## make_explicit
tip: Turn the implied elements of the current kind into picked ones

Turns the [[help::glossary::IMPLIED_ELEMENT|implied]] elements of the current kind into
picked ones. Tools that work on one kind, such as Assign patch or Extrude, use only picked
elements, so this is how to hand them faces or blocks that were implied by their points.
