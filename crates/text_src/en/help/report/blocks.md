# Block report explanations

## needs_eight_points
tip: Create block needs nothing, eight points, or faces selected

A block is made from eight corners, from faces, or from nothing (a box at the placement
point). See [[help::command::create::BLOCK]].

## needs_facing_faces
tip: Create block needs two facing faces, or a closed shell

Two faces make the block between them; five or six faces that close a shell make the block
inside. See [[help::command::create::BLOCK]].

## two_faces_rule
tip: Two faces make a block only in certain arrangements

Both faces must be quads, apart from each other or sharing an edge for a wedge, or both
triangles apart. Other pairs have no hexahedron between them.

## quads_share_corners
tip: The two quads share corners but not an edge

Two quads sharing an edge make a wedge; sharing two corners that are not an edge, they fold
across each other and make no block.

## faces_touch_at_point
tip: The faces touch at one point only

Faces that only touch at a corner have no block between them. Pick faces that face each
other, or share an edge.

## faces_not_closed
tip: The faces don't close a shell

For a block from a shell, every edge must belong to exactly two of the picked faces. Pick
the missing faces, or leave out the extra ones.

## shell_rule
tip: A shell makes a block only as a box or a wedge

Six quads make a box; three quads and two triangles make a wedge. Other shells have no
hexahedron inside.

## not_a_block
tip: The corners make no proper block

The block would be flat, twisted or inside out. Check that the eight points are the corners
of one box, and that none of them lie in the same place.

## first_cell_too_large
tip: The first cell is larger than the cells of an even division

Refining toward a wall makes the cells there smaller than in the core. A first cell larger
than an even division gives nothing to grow into. Type a smaller first cell, or give the
direction fewer cells.

## refine_both_walls_needs_cells
tip: Refining both walls needs more cells

Each wall and the core get cells of their own, so the direction needs at least the number
given. Raise its cell count in the [[help::edit_block::WINDOW|Edit block window]].

## refine_wall_needs_cells
tip: Refining a wall needs more cells

The wall and the core get cells of their own, so the direction needs at least the number
given. Raise its cell count in the [[help::edit_block::WINDOW|Edit block window]].

## linked_need_same_cells
tip: Two directions of this block are linked and need the same cell count

Going round through the neighbouring blocks, one direction of this block leads back to
another. Edges that are linked like that must have the same cell count, so change both
together.

## linked_need_same_grading
tip: Two directions of this block are linked and need the same grading

As with cell counts, edges linked through the neighbouring blocks must be graded the same.
Give both directions the same grading.

## extrusion_changed
tip: The extrusion changed since, so its depth can't be set any more

The depth field only works right after [[help::command::create::EXTRUDE]]. Move the outer
faces with the move tool instead.

## select_one_block
tip: Edit block works on exactly one block

Pick one block, or select all its corners; the block filter
([[help::command::selection::FILTER_BLOCKS]]) helps.
