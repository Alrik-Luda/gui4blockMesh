# Edit edge window

Tips, hints and documentation of the edit edge window.

## arrow
title: Grading arrow (in the view)
tip: The arrow on the edge shows which way the grading runs
hint: The grading runs from the tail to the head: an expansion ratio above 1 makes the cells grow toward the head.

## flip
title: Flip (the grading)
tip: Turn the grading round: it runs from the other end
hint: A ratio of 4 run from the other end is the same as 0.25 from this one.

## edit_block
tip: The cell count belongs to the block's direction
hint: Opens the Edit block window on a block of this edge, where the count of its direction is set for all the blocks along it.

## window
title: Edit edge
tip: The grading of one edge

The Edit edge window shows one [[help::glossary::EDGE|edge]]: its shape and, if it belongs to
a block, its [[help::glossary::GRADING|grading]]. Open it on a selected edge with
[[help::command::mesh::EDIT_EDGE]] or [[help::command::mesh::EDIT_ELEMENT]].

**Shape:** straight, arc, spline, poly-line, B-spline, or projected onto
[[help::glossary::GEOMETRY|geometry]]. An arc is given by a point on it or by its angle and
axis; you can also type its radius, or flip it to the other side. Splines, poly-lines and
B-splines are given by points along them: add, remove, or spread them evenly. When the edge
has matching edges in its block direction, a checkbox offers to give them the same shape.

**Grading:** the same row as a direction in the Edit block window, with one ratio or
segments and the presets that refine toward a wall. The arrow on the edge shows which way
the grading runs, and Flip turns it round. The cell count is only shown: it belongs to the
[[help::glossary::BLOCK_DIRECTION|block direction]], so change it in the Edit block window.

Apply sets the shape on the edge and the grading in every block that uses it, reversed
where a block runs the edge the other way, as a single step to undo. A block whose four
edges in a direction then differ is written with
[[help::glossary::SIMPLE_EDGE_GRADING|edgeGrading]].

An edge that belongs to no block has a shape but no grading.
