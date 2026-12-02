# Subdivide report explanations

## not_subdivided
tip: A cut could not be made

A cut runs as a ring through every block along it, so that the neighbours keep matching. The
reason says where that fails:

- The ring meets an edge or block it already cuts, at another place, or would cut a block in
two directions: the blocks are arranged so that the ring comes back on itself. Cut somewhere
else, or cut the blocks in a different direction.

- The edge belongs to no block: only block edges can be cut.

- A face the ring crosses on one side only: a loose face lies against the blocks. Delete it
or build its block.

Nothing changed.

## not_joined
tip: Two blocks could not be joined

Joining needs two blocks that share a face of four corners, are in the same
[[help::glossary::CELL_ZONE|region]], and together make a sound hexahedron, and the shared
face's points must belong to nothing else. The reason names what is missing. A side whose
faces lie in two different patches can't be joined either: assign them to one patch first.

## pick_two_blocks
tip: Joining needs exactly two picked blocks

Pick the two blocks, with the block filter
([[help::command::selection::FILTER_BLOCKS]]), then join them.
