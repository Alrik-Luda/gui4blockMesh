# Subdivide tool

Tips, hints and documentation of the subdivide tool.

## cut_needs_edge
tip: Pick one edge (the line filter helps)

## window
title: Subdivide tool
tip: Cut a ring of blocks in two, at a ratio along their edges

Subdivide cuts [[help::glossary::BLOCK|blocks]] in two. Switch the tool on with
[[help::command::mesh::SUBDIVIDE]], then point at an edge of a block: a ring shows where the
cut would run. Click to cut there, or press on the edge and drag along it to move the ring
before letting go.

A cut doesn't stop at one block. It runs as a ring through every block that shares a cut
edge, across all four edges of that [[help::glossary::BLOCK_DIRECTION|direction]], until it
reaches the boundary or closes on itself. blockMesh needs this: a block cut without its
neighbour would leave the neighbour one face where it now has two. A ring that would cut an
edge twice at different places, or a block in two directions, is refused.

Each cut block keeps its cells: they are shared out at the cell boundary nearest the cut,
and the [[help::glossary::GRADING|grading]] is split so that the cells next to the cut keep
their size. Curved edges are cut along their curve and keep their shape, and the faces
crossed take the patch of the face they came from.

The window can set more than one cut, spread evenly, and cut a picked edge at a typed
fraction of its length. Each cut is a single step to undo and selects the new points, so a
transform tool can move the ring at once. [[help::command::mesh::JOIN_BLOCKS]] undoes a cut.
