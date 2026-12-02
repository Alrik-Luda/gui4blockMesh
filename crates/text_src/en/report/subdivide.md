# Subdivide

Notices and failure texts of Subdivide and Join.

## cut_outside_edge
the cut must lie inside the edge

## ring_meets_edge_twice
the ring meets an edge it already cuts at another place

## ring_cuts_two_directions
the ring would cut a block in two directions

## ring_meets_block_twice
the ring meets a block it already cuts at another place

## edge_in_no_block
the edge belongs to no block

## join_different_regions
the two blocks are in different regions

## join_no_shared_face
the two blocks share no face

## join_face_not_quad
the shared face must have four corners

## join_not_sound
the two blocks would not make a sound hex together

## cut_not_followed
the cut cannot be followed through a block along it

## cut_nothing_across
the cut reaches a block with nothing across it to join with

## cut_not_followed_every
the cut cannot be followed through every block along it

## join_face_outside
a face across the cut belongs to no block being joined

## cut_point_missing
the cut point on the edge is missing

## block_gone
a block is gone

## corner_gone
a corner is gone

## join_side_split
a side of the join lies half in {first_patch} and half in {second_patch}

## face_crossed_one_side
a face the ring crosses on one side only cannot be split (a loose face?)

## not_subdivided
Not subdivided: {problem}.

## subdivided
Subdivided: {blocks} cut, {points} new.

## pick_two_blocks
Pick the two blocks to join (the block filter helps); {blocks} picked.

## not_joined
Not joined: {problem}.

## two_blocks_joined
Two blocks joined into one.

## joined_across_cut
Joined across the whole cut: {blocks} into {n_pairs}.
