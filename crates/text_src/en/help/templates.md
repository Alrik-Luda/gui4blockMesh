# Templates

Tips, hints and documentation of the templates.

## create_new
tip: Choose where the new blockMeshDict goes; it opens at once

## insert
tip: Put it into the open model, one undo step

## window
title: Templates
tip: Add a ready-made mesh, sized by the numbers you type in

The Templates window adds a [[help::glossary::TEMPLATE|ready-made mesh]]: a box, a channel,
O-grids, a pipe or an axisymmetric wedge. Templates still to come are listed greyed out.
Choose one, type its sizes and cell counts, and see it described before it is made.

Insert puts it into the open mesh, at the pivot or at a point you type, as a single step to
undo, with its blocks selected. From the start screen, a template starts a new dictionary
instead, written where you choose, and opens at once. Either way the result is an ordinary
mesh of blocks with patches, to edit like any other.

## reorder_window
title: Reorder vertices
tip: Choose the order of the corners of the selected block

Reorder vertices takes the eight corners of a [[help::glossary::BLOCK|block]] in another
order. Nothing moves: only which corner is point 0, and so which way the
[[help::glossary::BLOCK_DIRECTION|directions]] x1, x2 and x3 run. The cell counts and grading
go with their directions. Open it on one selected block with
[[help::command::mesh::REORDER_VERTICES_ADVANCED]].

Choose the axis x1 runs along and the axis x2 runs along; x3 follows. A block that is inside
out (its corners in a left-handed order) is marked, and "Turn it right side out" mends it
without changing anything else. Apply makes it a single step to undo; the window stays on
the block.

[[help::command::mesh::REORDER_VERTICES]] does the common case for every selected block at
once.
