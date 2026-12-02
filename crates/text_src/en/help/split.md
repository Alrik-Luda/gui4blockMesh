# Split window

Tips, hints and documentation of the split window.

## plane_handle
title: Handles in the view
tip: Or drag the round handle in the view; the square one turns the plane

## pair_uncoupled
tip: Two plain patches: couple them later, for example non-conformally with createNonConformalCouples after blockMesh.

## pair_cyclic
tip: A cyclic pair without transform: the flow passes as if the sides were connected, and jump conditions (fan, porous baffle) can be set on it.

## pair_mapped_walls
tip: Two walls that exchange values with each other, for a thermal baffle.

## pair_walls
tip: Two walls: a thin solid baffle.

## pair_non_conformal
tip: Two plain patches coupled by createNonConformalCouples after blockMesh (written to createNonConformalCouplesDict): the cells on the two sides need not match, as for a sliding or rotating interface.

## window
title: Split
tip: Split the mesh along a plane into a pair of coincident patches

Split cuts the mesh along a plane into two sides that touch but don't share points. The
faces between them become a pair of [[help::glossary::PATCH|patches]] lying on each other,
`<name>_a` on the near side and `<name>_b` on the side the normal points to: an interface for
a fan, a baffle or a sliding part. Open it with [[help::command::mesh::SPLIT]].

Set the plane by the point it passes through and its normal: type them, take the pivot, or
drag the handles in the view, the round one to move the plane and the square one to turn it.
While the window is open, the view shows the plane and where it would cut. Choose how the
pair is coupled: two plain patches, a `cyclic` pair, `mappedWall`s that exchange values,
plain walls, or a [[help::couples::WINDOW|non-conformal couple]].

Every block the plane crosses is cut the way [[help::command::mesh::SUBDIVIDE]] cuts it. The
plane must cross the four edges of one [[help::glossary::BLOCK_DIRECTION|direction]] of each
such block, so that both parts stay hexahedra; a block crossed any other way is shown in the
warning colour, and Apply refuses and selects it.

Apply makes it a single step to undo. Split is not available while "merge coincident points"
is on in the preferences, because the next move would weld the interface shut again.
