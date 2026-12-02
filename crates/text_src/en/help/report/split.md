# Split report explanations

## not_split
tip: The mesh was not split

The reason says why:

- The plane crosses blocks so that the parts would not be hexahedra: it must cross the four
edges of one direction of each block it meets. Move or turn the plane, or cut the blocks
first with [[help::command::mesh::SUBDIVIDE]].

- No face lies between the two sides: the plane misses the mesh, or only touches its
outside.

Nothing changed; the blocks in the way are selected.

## merging_blocks_split
tip: Split is off while coincident points are merged

Split leaves points of the two sides on top of each other, and "merge coincident points"
would weld them shut at the next move. Turn it off on the Editing page of the
[[help::preferences::WINDOW|Preferences]] first.

## blocks_crossed
tip: The plane crosses blocks the wrong way

Those blocks are drawn in the warning colour. See
[[help::report::split::NOT_SPLIT|why the mesh was not split]].
