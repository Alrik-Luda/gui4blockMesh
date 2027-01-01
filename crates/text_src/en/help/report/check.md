# Check report explanations

Why the check reports what it does, and how to fix it. Each entry is named after its report
in `report/check.md` (`report::check::INSIDE_OUT_BLOCK` is explained by
`help::report::check::INSIDE_OUT_BLOCK`). The errors come first: what blockMesh, or the
utility after it, stops on.

## arc_angle_not_positive
tip: An arc given by angle and axis has an angle of 0° or less

OpenFOAM 14 builds an arc given by angle and axis only for an angle above 0°. Which way it
turns comes from the axis: to turn the other way, keep the angle positive and reverse the
axis.

Open the edge in the [[help::edit_edge::WINDOW|edge editor]] and give it a positive
angle with the opposite axis, or switch it to "a point on it".

## arc_point_on_line
tip: The point an arc passes through lies on the straight line between its ends

Three points on one line have no circle through them, so blockMesh stops with "lies on the
line of edge". This happens when an arc's point was moved onto the line, or the ends were
moved so that the line runs through it.

Move the arc's diamond off the line with [[help::command::transform::MOVE]], set a radius in
the [[help::edit_edge::WINDOW|edge editor]], or make the edge straight with
[[help::command::mesh::EDGE_STRAIGHT]].

## arc_zero_axis
tip: An arc given by angle and axis has an axis of length zero

An axis of length zero gives no direction to turn about, so the arc can't be built. Type an
axis with a length in the [[help::edit_edge::WINDOW|edge editor]], or give the arc by a
point on it instead.

## block_not_writable
tip: A block uses a point that no longer exists

The block refers to a point that no longer exists, so it can't be written and is left out of
the file. Delete the block with [[help::command::edit::DELETE]] and build it again from
existing points.

## couple_name_invalid
tip: A non-conformal couple has an empty, repeated or unusable name

Each couple becomes an entry of `createNonConformalCouplesDict`, and its name becomes part of
the patch names `<name>_on_<patch>`. It must be a single word, used by no other couple.
Rename it in the [[help::couples::WINDOW|Non-conformal couples window]].

## couple_patch_coupled
tip: A side of a non-conformal couple already has a coupled type

createNonConformalCouples adds its own coupled patches next to the two original ones, which
are normally plain `patch` or `wall`. An original that is already `cyclic` or mapped would
be coupled twice. Give it the type `patch` or `wall` in the
[[help::patch_editor::WINDOW|patch editor]].

## couple_patch_missing
tip: A non-conformal couple names a patch that does not exist

createNonConformalCouples stops when it can't find a patch it is to couple. The patch may
have been renamed outside gui4blockMesh or deleted. Choose an existing patch for that side
in the [[help::couples::WINDOW|Non-conformal couples window]], or remove the couple.

## couple_with_itself
tip: A non-conformal couple has the same patch on both sides

A couple joins two different patches. Choose another patch for one side in the
[[help::couples::WINDOW|Non-conformal couples window]].

## couple_zero_axis
tip: A non-conformal couple turns about an axis of length zero

A rotational transform needs an axis to turn about. Type an axis with a length in the
[[help::couples::WINDOW|Non-conformal couples window]], or let it be worked out from the
geometry.

## cyclic_face_count_mismatch
tip: Two cyclic patches have different numbers of mesh faces

A `cyclic` patch couples each of its faces to one face of its neighbour, so both sides need
the same number of mesh faces: the block faces on each side must be divided into the same
number of cells.
Compare the [[help::glossary::CELL_COUNT|cell counts]] of the blocks on the two sides in the
[[help::edit_block::WINDOW|block editor]], and make them match. If the faces can't
match, couple the sides non-conformally instead.

## cyclic_geometry_mismatch
tip: The transform of a cyclic pair doesn't carry one side onto the other

OpenFOAM 14 checks that the transform between a cyclic pair carries the centre of one patch
onto the centre of the other, within the patch's length scale times the match tolerance.
Here it misses, so OpenFOAM stops.

Either the faces of the two patches are not the same shape, or the transform is wrong. In
the [[help::patch_editor::WINDOW|patch editor]], use "Work out from the geometry", or check
the axis, centre, angle or separation. Make sure each patch holds the faces you meant.

## diagonal_collapse
tip: A block collapses a corner onto the opposite corner of a face

A block can collapse an edge to make a wedge, by giving two neighbouring corners the same
point. Collapsing a corner onto the diagonally opposite corner of a face folds the face and
gives no usable cells. Move one of the two points apart, or rebuild the block from the right
corners with [[help::command::create::BLOCK]].

## face_in_two_patches
tip: A boundary face is listed in two patches

Every boundary face belongs to one [[help::glossary::PATCH|patch]], and blockMesh fails on a
face that already belongs to another. Select the face and put it into the one patch it
should have with [[help::command::mesh::ASSIGN_PATCH]].

## grading_ratio_invalid
tip: A grading has an expansion ratio of zero, less, or no number

An [[help::glossary::EXPANSION_RATIO|expansion ratio]] is the last cell over the first, so
it must be a positive number; OpenFOAM 14 does not take a negative one. Give the direction a
positive ratio in the
[[help::edit_block::WINDOW|block editor]]; typing a negative number there gives its
inverse.

## grading_segment_empty
tip: A grading segment gets no cells

Each [[help::glossary::GRADING_SEGMENT|segment]] gets its share of the cells, rounded. With
few cells, or a small cell share, that can round to none, and blockMesh can't place the
segment. Give the direction more cells, raise the segment's cell share, or remove the
segment in the [[help::edit_block::WINDOW|block editor]].

## grading_segment_invalid
tip: A grading segment has a share or ratio that is not a positive number

A segment is three positive numbers: its share of the length, its share of the cells and
its expansion ratio. Fix the segment in the [[help::edit_block::WINDOW|block editor]].

## incompatible_transforms
tip: Two coupled patches have transforms that don't match

The two sides of a coupled pair must agree: each side's transform must be the inverse of the
other's, with the opposite angle or separation. OpenFOAM 14 stops on "incompatible
transforms". In the [[help::patch_editor::WINDOW|patch editor]], set one side and use
"Couple both sides" to give the other the inverse.

## inside_out_block
tip: A block's corners are ordered left-handed, so it is inside out

blockMesh needs the corners of each [[help::glossary::BLOCK|block]] in a right-handed order:
the faces must point outwards. A block built from points picked in the wrong order, or
mirrored, can end up inside out.

[[help::command::mesh::REORDER_VERTICES]] turns it right side out without moving anything,
and its cell counts and grading go with their directions.

## internal_face_in_patch
tip: A face between two blocks is listed in a patch

Patches hold boundary faces only. A face between two blocks lies inside the mesh, and
blockMesh fails when a patch lists it. Take the face out of its patch with
[[help::command::assign::UNASSIGN]] in the Assign patch window.

## merge_pair_unknown_patch
tip: mergePatchPairs names a patch that does not exist

The dictionary's `mergePatchPairs` names pairs of patches for blockMesh to stitch together.
A name that no patch has stops blockMesh. The patch may have been renamed or deleted; give a
patch that name again, or edit the dictionary's `mergePatchPairs` entry.

## neighbour_is_itself
tip: A coupled patch names itself as its neighbour

A coupled patch takes values from another patch. OpenFOAM 14 stops when it names itself.
Choose the right neighbour in the [[help::patch_editor::WINDOW|patch editor]].

## neighbour_missing
tip: A coupled patch names a neighbour that does not exist

The neighbour may have been renamed or deleted. Choose an existing patch as the neighbour in
the [[help::patch_editor::WINDOW|patch editor]], or give the patch a plain type.

## neighbour_type_differs
tip: The neighbour of a cyclic patch is not cyclic

The two sides of a `cyclic` pair must both be cyclic, each naming the other; OpenFOAM 14
stops otherwise. In the [[help::patch_editor::WINDOW|patch editor]], use "Couple both sides"
to give the neighbour the matching type.

## no_blocks
tip: There is no block to write

blockMesh needs at least one [[help::glossary::BLOCK|block]]. Points, edges and faces alone
make no mesh. Build a block with [[help::command::create::BLOCK]], grow one out of a face
with [[help::command::create::EXTRUDE]], or start from a
[[help::templates::WINDOW|template]].

## patch_face_not_writable
tip: A face of a patch belongs to no block that can be written

A patch can only list faces of blocks. This face has no block, or only one that is left out,
so it is left out of the patch. Delete the face, or build the block it should bound.

## patch_name_invalid
tip: A patch name is not a single word

A patch name becomes a dictionary keyword, so it must be one word: no spaces, quotes,
brackets, `;`, `,`, `/`, `$` or `#`, and not a number. Rename the patch in the
[[help::patch_editor::WINDOW|patch editor]].

## shared_edge_cells
tip: Two blocks give an edge they share different cell counts

The cells of neighbouring blocks must meet point to point, so every block that uses an edge
must divide it into the same number of cells. Otherwise blockMesh fails with inconsistent
point locations.

Set the count once in the [[help::edit_block::WINDOW|block editor]]: a count set there
carries over to every block connected along that direction.

## shared_edge_grading
tip: Two blocks grade an edge they share differently

Like the cell count, the [[help::glossary::GRADING|grading]] of an edge must be the same in
every block that uses it, or the points along it don't meet and blockMesh fails. Set the
grading in the [[help::edit_block::WINDOW|block editor]] or the
[[help::edit_edge::WINDOW|edge editor]]; both carry it over to the blocks sharing the
edge.

## sweep_face_collapsed
tip: A sweep face has fewer than four points

A `sweep` face can only be meshed with four corners. Give the face four distinct points.

## sweep_fraction_outside
tip: A sweep face's rotation fraction is outside 0 to 1

A `sweep` face sweeps one pair of its edges toward the other, and its rotation fraction says
how far the swept edges turn to follow a bend in the path: 0 not at all, 1 fully. blockMesh
stops on any value outside 0 to 1. Correct it in the dictionary.

## too_many_cells
tip: The mesh has more points than OpenFOAM can number

OpenFOAM numbers points and cells with 32 bits, up to 2147483647, and blockMesh counts the
points of each block before it merges those that blocks share. Look for a mistyped
[[help::glossary::CELL_COUNT|cell count]] in the block the report names, in the
[[help::edit_block::WINDOW|block editor]].

## two_dimensional_cells
tip: A block between two empty or wedge faces has more than one cell across

A 2D mesh is one cell thick between its `empty` or `wedge` faces. Set the
[[help::glossary::CELL_COUNT|cell count]] across them to 1 in the
[[help::edit_block::WINDOW|block editor]], or give the faces another
[[help::glossary::PATCH_TYPE|type]] if the mesh is meant to be 3D.

## unknown_geometry
tip: A projection names geometry the dictionary doesn't define

`project` names a surface of the dictionary's [[help::glossary::GEOMETRY|geometry]], and
blockMesh stops when there is none of that name. Project onto an existing surface with
[[help::command::mesh::EDGE_PROJECT]], add the surface in the
[[help::geometry::WINDOW|Geometry window]], or make the element plain again.

## zero_rotation_axis
tip: A coupled patch turns about an axis of length zero

A rotational transform needs an axis to turn about. Type an axis with a length in the
[[help::patch_editor::WINDOW|patch editor]], or use "Work out from the geometry".

## arc_axis_along_edge
tip: An arc's axis runs along the edge, so blockMesh draws it straight

An arc given by angle and axis turns about the axis. When the axis runs along the line
between the arc's ends, there is nothing to turn round, and blockMesh makes the edge
straight. Give the axis at right angles to the edge in the
[[help::edit_edge::WINDOW|edge editor]], or make the edge straight on purpose with
[[help::command::mesh::EDGE_STRAIGHT]].

## arc_full_turn
tip: An arc turns a full circle or more

An edge runs from one point to another, so an arc that turns 360° or more passes its own end
on the way. Give it an angle below 360°, or split the curve over two edges.

## block_name_invalid
tip: A block's name is not a single word, or another block has it

Blocks can carry names in the dictionary. A name must be one word, and no two blocks may
share one; an unusable name is left out of the file. Nothing else changes: the block is
written as before, without its name.

## block_zone_invalid
tip: A block's region name is not a single word

The [[help::glossary::CELL_ZONE|region]] of a block becomes the name of a cell zone, so it
must be one word. The unusable name is left out of the file. Give the block a proper region
in the [[help::edit_block::WINDOW|block editor]] or with
[[help::command::mesh::ASSIGN_REGION]].

## broken_block
tip: A block lost an edge, face or point and is written from its corners

Something the block used was removed without the block being rebuilt. The block is still
written, from its eight corner points, so the file is fine; but in the view it may miss an
edge or face. Rebuild the missing parts, or delete the block and create it again.

## broken_face
tip: A face lost an edge or point

Something the face used was removed. Rebuild the missing edge, or delete the face and create
it again with [[help::command::create::FACE]].

## cell_size_jump
tip: Cells change size sharply where two blocks meet

Each block's cells can be even, but where two blocks meet, the cells on one side may be much
larger than on the other. Most solvers lose accuracy at such a jump.

Grade the larger block's cells toward the shared face, so that they start at the size of
their neighbours, or give the larger block more cells. Both are set in the
[[help::edit_block::WINDOW|block editor]].

## couples_written
tip: The export wrote the non-conformal couples for createNonConformalCouples

blockMesh builds the two sides of each couple as plain patches. To couple them, run
createNonConformalCouples after blockMesh; it reads the dictionary written beside the
blockMeshDict. The case's fields also need
`#includeEtc "caseDicts/setConstraintTypes"`, so that the new patches get their conditions.
See the [[help::couples::WINDOW|Non-conformal couples window]].

## curve_is_a_point
tip: A curved edge has no length

The ends and all points of this curved edge are in the same place. Make it a line, or move its
ends apart.

## curve_points_coincide
tip: Two neighbouring points of a curved edge lie on each other

A curve through the same place twice in a row has no direction there, which can give it a
kink or a loop. Move one of the points, or remove it in the
[[help::edit_edge::WINDOW|edge editor]].

## cyclic_cells_do_not_meet
tip: The cells on the two sides of a cyclic pair do not lie opposite each other

A `cyclic` pair couples the first cell face of one patch with the first of the other, and so
on. So both sides need the same mesh points, only moved or turned: the same number of cells,
the same grading and the same curves on matching edges. Edit the edges of one side in the
[[help::edit_edge::WINDOW|edge editor]], or make one side out of the other with
[[help::command::mesh::LINEAR_PATTERN]].

## wedge_oblique
tip: A wedge patch is not close to a coordinate plane

OpenFOAM works out the axis of an axisymmetric mesh from its `wedge` patches. Each has to be
close to the xy, xz or yz plane, at a few degrees. Turn all blocks with the Rotate tool.

## wedge_in_coordinate_plane
tip: A wedge patch lies exactly in a coordinate plane

The two `wedge` patches have to lie evenly on both sides of a coordinate plane. This one lies
in it, as happens when a wedge is drawn from the plane instead of around it. Turn all blocks
back about the axis by half the wedge angle with the Rotate tool.

## face_of_many_blocks
tip: More than two blocks have the same face

A face lies between two blocks, or on the outside of one. A third block on it overlaps one of
the others. Take the block out that is one too many, or build it on another face.

## wedge_not_flat
tip: A wedge patch is not one plane

All faces of a `wedge` patch have to lie in one plane through the axis. Put the points that
are off back onto it, for example by snapping them to a reference plane.

## merge_pair_apart
tip: Two patches that blockMesh should merge do not touch

`mergePatchPairs` connects blocks whose faces lie on each other but have other cells. These
two patches are too far apart or lie side by side. Move the blocks together, or take the pair
out of the dictionary.

## curve_of_no_block
tip: A curved edge belongs to no block

blockMesh stops at a curved edge that is no edge of a block. So the export writes this one as a
comment, which only this program reads, or leaves it out if comments are switched off. This
happens when the blocks beside the edge were deleted, or while an edge is drawn before its
block. Build the block that uses it, or delete the edge.

## curve_turns_back
tip: A curved edge doubles back on itself at one of its points

The curve's points are probably in the wrong order, so it runs past a point and comes back.
Cells along such an edge fold over. Check the order of the points in the
[[help::edit_edge::WINDOW|edge editor]], or spread them evenly along the curve.

## duplicate_point
tip: Two points lie in the same place, so the blocks on them are not connected

Blocks are joined only through points they share. Two points in the same place look joined
but aren't: the faces between their blocks become boundary faces on top of each other.

If they should be joined, merge them with [[help::command::mesh::MERGE_POINTS]]. If they
are meant to stay apart, as on an interface, put the faces between them into patches.

## duplicate_point_on_patch
tip: Two points lie in the same place on patch faces, as on an interface

The points stay separate on purpose: their faces are in patches, which is how an interface
between two parts is built, for example after [[help::command::mesh::SPLIT]]. If the parts
should be one mesh, merge the points with [[help::command::mesh::MERGE_POINTS]].

## external_geometry_units
tip: A geometry surface keeps its own units and is not rescaled

The dictionary's [[help::glossary::SCALE|scale]] applies to its points, not to surface
files. If you export with a different scale than the dictionary had, the mesh changes size
but the surface doesn't, and projections land in the wrong place. Keep the scale, or rescale
the surface file to match.

## face_not_used_by_block
tip: A projected or swept face belongs to no block

blockMesh only knows faces of blocks. This one carries a projection or sweep but has no block,
so the export writes it as a comment, which only this program reads, or leaves it out if
comments are switched off. Build the block it should bound, or delete the face.

## mapped_face_count_mismatch
tip: A mapped patch and the patch it maps from have different numbers of faces

Without a `method` entry, OpenFOAM 14 takes a mapped pair as conforming, face for face. With
different face counts that can't be right. Make the cell counts on both sides match, or give
the patch `method intersection` for non-conforming sides.

## mapped_internal_no_offset
tip: A mappedInternal patch samples at its own faces

`mappedInternal` takes values from the cells at an offset from its faces. With no offset it
samples where it already is, which is rarely meant. The normals point out of the mesh, so
give a negative distance to sample inside. Set it in the
[[help::patch_editor::WINDOW|patch editor]].

## neighbour_names_other
tip: A coupled patch's neighbour names a third patch as its own neighbour

The two sides of a coupled pair should name each other. Here one names the other, but that
one names a third patch. OpenFOAM 14 only warns, but it is almost always a mistake. Use
"Couple both sides" in the [[help::patch_editor::WINDOW|patch editor]].

## neighbour_type_uncoupled
tip: A coupled patch's neighbour has a plain type

Both sides of a coupled pair normally have the same type. Give the neighbour the matching
type with "Couple both sides" in the [[help::patch_editor::WINDOW|patch editor]].

## point_name_invalid
tip: A point's name is not a single word, or another point has it

Points can carry names in the dictionary. An unusable name is left out, and the point is
written by its number instead. Nothing else changes.

## steep_grading
tip: Cells inside a block grow quickly from one to the next

The grading makes neighbouring cells differ in size by more than the checks allow. Most
solvers lose accuracy where cells change size quickly. Give the direction more cells, a
smaller [[help::glossary::EXPANSION_RATIO|expansion ratio]], or
[[help::glossary::GRADING_SEGMENT|segments]] that refine only near the wall, in the
[[help::edit_block::WINDOW|block editor]].

## twisted_block
tip: Some corners of a block are left-handed: the block is twisted

A block's corners should all be right-handed. Here some are left-handed, usually because
points were moved so far that the block folds over itself, and cells there can come out
inverted.
Move the points back, so that each face stays roughly flat and the block doesn't cross
itself.

## twisted_block_reported
tip: A block is so twisted that blockMesh stops at it

Some faces of the block point inwards: seen from them, all its other faces lie outside.
blockMesh stops at such a block unless `checkBlockFaceOrientation` is switched off. Move the
points so that the block doesn't fold over itself, or turn it right side out with
[[help::command::mesh::REORDER_VERTICES]] if its corners are simply in the wrong order.

## unassigned_faces_to_default_faces
tip: Boundary faces without a patch go to blockMesh's defaultFaces patch

blockMesh collects boundary faces that no patch names in the
[[help::glossary::DEFAULT_PATCH|default patch]], here `defaultFaces` of type `empty`.
That is right for the front and back of a 2D mesh, but faces of a 3D mesh need a real
patch with boundary conditions. Put them into patches with [[help::command::mesh::ASSIGN_PATCH]].

## unassigned_faces_to_default_patch
tip: Boundary faces without a patch go to the default patch

These faces end up in the dictionary's [[help::glossary::DEFAULT_PATCH|default patch]]. If
that is what you want, nothing needs doing; otherwise put them into patches with
[[help::command::mesh::ASSIGN_PATCH]].

## unused_point
tip: A point belongs to no block

blockMesh ignores points no block uses. It is harmless, but it may be left over from an
edit. Delete it with [[help::command::edit::DELETE]] if it isn't needed.

## symmetry_plane_not_planar
tip: A symmetry plane that is not flat

blockMesh needs every face of a `symmetryPlane` patch to lie in one plane, and stops with
"not planar" otherwise; a patch on two sides of a domain is the usual cause. Split it into
one patch per plane with the [[help::patch_editor::ASSIGN_PATCH_WINDOW|Assign patch window]], or give it the type `symmetry`,
which allows any shape.

## high_aspect_ratio
tip: Cells far longer than they are wide

checkMesh fails a mesh whose cells are more than 1000 times longer than wide, and most
solvers lose accuracy before that. Such cells usually come from strong grading toward a
wall in a block that is long the other way. Grade less steeply, or give the block more cells
along its long side, in the [[help::edit_block::WINDOW|block editor]]. A direction with a
single cell, the thickness of a 2D mesh, is not counted, as checkMesh does not count it.
