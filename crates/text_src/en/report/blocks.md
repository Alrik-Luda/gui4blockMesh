# Blocks

Notices and failure texts of Create block, Extrude, Edit block and the grading tools.

## block_gone
That block no longer exists.

## quads_share_corners
These quads share two corners but not an edge; they make no block.

## faces_touch_at_point
These faces touch at a point only; they make no block.

## two_faces_rule
Two faces make a block when both are quads (apart, or sharing an edge for a wedge) or both
are triangles apart.

## faces_not_closed
These faces do not close a shell: some edge belongs to one face only, or to more than two.

## shell_rule
A shell makes a block when it is six quads (a box), or three quads and two triangles apart
(a wedge).

## needs_eight_points
Create block needs nothing, eight vertices or faces selected; {points} selected.

## needs_facing_faces
Create block needs two faces facing each other, or five or six faces closing a shell;
{faces} picked.

## first_cell_too_large
The first cell must be smaller than the cells of a uniform division.

## not_a_block
These make no proper block: it would be flat, twisted or inside out.

## refine_both_walls_needs_cells
Refining both walls needs at least {n_cells} cells in the direction.

## refine_wall_needs_cells
Refining a wall needs at least {n_cells} cells in the direction.

## linked_need_same_cells
x{first} and x{second} of this block are linked through neighbouring blocks, so they need
the same number of cells.

## linked_need_same_grading
x{first} and x{second} of this block are linked through neighbouring blocks, so they need
the same grading.

## extrusion_changed
The extrusion changed since; move its outer faces instead.

## select_one_block
Select one block to edit (the block filter helps); {blocks} selected.

## block_set
Block set to {x1} × {x2} × {x3} cells.

## block_set_graded
Block set to {x1} × {x2} × {x3} cells, {grading}.

## block_set_others
Block set to {x1} × {x2} × {x3} cells; {blocks} sharing edges with it follow.

## block_set_graded_others
Block set to {x1} × {x2} × {x3} cells, {grading}; {blocks} sharing edges with it follow.

## direction_uniform
x{direction} uniform

## direction_graded
x{direction} {grading}

## direction_edge_by_edge
x{direction} edge by edge
