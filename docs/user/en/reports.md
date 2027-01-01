# Reports

_Generated for gui4blockMesh 0.4.1_

<!-- Generated from the help texts by a test (src/user_docs.rs); do not edit by hand.
Rewrite with `GUI4BLOCKMESH_UPDATE_DOCS=1 cargo test -p gui4blockmesh user_docs`. -->

Every report that has an explanation: why it appears, what blockMesh or OpenFOAM would do, and how to fix it. The reports panel opens the same explanation for the report under the pointer.

## Blocks

<a id="report-blocks-faces_not_closed"></a>
### The faces don't close a shell

For a block from a shell, every edge must belong to exactly two of the picked faces. Pick the missing faces, or leave out the extra ones.

<a id="report-blocks-faces_touch_at_point"></a>
### The faces touch at one point only

Faces that only touch at a corner have no block between them. Pick faces that face each other, or share an edge.

<a id="report-blocks-first_cell_too_large"></a>
### The first cell is larger than the cells of an even division

Refining toward a wall makes the cells there smaller than in the core. A first cell larger than an even division gives nothing to grow into. Type a smaller first cell, or give the direction fewer cells.

<a id="report-blocks-linked_need_same_cells"></a>
### Two directions of this block are linked and need the same cell count

Going round through the neighbouring blocks, one direction of this block leads back to another. Edges that are linked like that must have the same cell count, so change both together.

<a id="report-blocks-linked_need_same_grading"></a>
### Two directions of this block are linked and need the same grading

As with cell counts, edges linked through the neighbouring blocks must be graded the same. Give both directions the same grading.

<a id="report-blocks-needs_eight_points"></a>
### Create block needs nothing, eight points, or faces selected

A block is made from eight corners, from faces, or from nothing (a box at the placement point). See [Block](reference.md#command-create-block) (`Alt+B`).

<a id="report-blocks-needs_facing_faces"></a>
### Create block needs two facing faces, or a closed shell

Two faces make the block between them; five or six faces that close a shell make the block inside. See [Block](reference.md#command-create-block) (`Alt+B`).

<a id="report-blocks-not_a_block"></a>
### The corners make no proper block

The block would be flat, twisted or inside out. Check that the eight points are the corners of one box, and that none of them lie in the same place.

<a id="report-blocks-quads_share_corners"></a>
### The two quads share corners but not an edge

Two quads sharing an edge make a wedge; sharing two corners that are not an edge, they fold across each other and make no block.

<a id="report-blocks-refine_both_walls_needs_cells"></a>
### Refining both walls needs more cells

Each wall and the core get cells of their own, so the direction needs at least the number given. Raise its cell count in the [block editor](reference.md#edit_block-window).

<a id="report-blocks-refine_wall_needs_cells"></a>
### Refining a wall needs more cells

The wall and the core get cells of their own, so the direction needs at least the number given. Raise its cell count in the [block editor](reference.md#edit_block-window).

<a id="report-blocks-select_one_block"></a>
### Edit block works on exactly one block

Pick one block, or select all its corners; the block filter ([Blocks](reference.md#command-selection-filter_blocks) (`4`)) helps.

<a id="report-blocks-shell_rule"></a>
### A shell makes a block only as a box or a wedge

Six quads make a box; three quads and two triangles make a wedge. Other shells have no hexahedron inside.

<a id="report-blocks-two_faces_rule"></a>
### Two faces make a block only in certain arrangements

Both faces must be quads, apart from each other or sharing an edge for a wedge, or both triangles apart. Other pairs have no hexahedron between them.

## Checks

<a id="report-check-arc_angle_not_positive"></a>
### An arc given by angle and axis has an angle of 0° or less

OpenFOAM 14 builds an arc given by angle and axis only for an angle above 0°. Which way it turns comes from the axis: to turn the other way, keep the angle positive and reverse the axis.

Open the edge in the [edge editor](reference.md#edit_edge-window) and give it a positive angle with the opposite axis, or switch it to "a point on it".

<a id="report-check-arc_axis_along_edge"></a>
### An arc's axis runs along the edge, so blockMesh draws it straight

An arc given by angle and axis turns about the axis. When the axis runs along the line between the arc's ends, there is nothing to turn round, and blockMesh makes the edge straight. Give the axis at right angles to the edge in the [edge editor](reference.md#edit_edge-window), or make the edge straight on purpose with [Straight](reference.md#command-mesh-edge_straight).

<a id="report-check-arc_full_turn"></a>
### An arc turns a full circle or more

An edge runs from one point to another, so an arc that turns 360° or more passes its own end on the way. Give it an angle below 360°, or split the curve over two edges.

<a id="report-check-arc_point_on_line"></a>
### The point an arc passes through lies on the straight line between its ends

Three points on one line have no circle through them, so blockMesh stops with "lies on the line of edge". This happens when an arc's point was moved onto the line, or the ends were moved so that the line runs through it.

Move the arc's diamond off the line with [Move](reference.md#command-transform-move) (`M`), set a radius in the [edge editor](reference.md#edit_edge-window), or make the edge straight with [Straight](reference.md#command-mesh-edge_straight).

<a id="report-check-arc_zero_axis"></a>
### An arc given by angle and axis has an axis of length zero

An axis of length zero gives no direction to turn about, so the arc can't be built. Type an axis with a length in the [edge editor](reference.md#edit_edge-window), or give the arc by a point on it instead.

<a id="report-check-block_name_invalid"></a>
### A block's name is not a single word, or another block has it

Blocks can carry names in the dictionary. A name must be one word, and no two blocks may share one; an unusable name is left out of the file. Nothing else changes: the block is written as before, without its name.

<a id="report-check-block_not_writable"></a>
### A block uses a point that no longer exists

The block refers to a point that no longer exists, so it can't be written and is left out of the file. Delete the block with [Delete](reference.md#command-edit-delete) (`Delete`) and build it again from existing points.

<a id="report-check-block_zone_invalid"></a>
### A block's region name is not a single word

The [region](glossary.md#glossary-cell_zone) of a block becomes the name of a cell zone, so it must be one word. The unusable name is left out of the file. Give the block a proper region in the [block editor](reference.md#edit_block-window) or with [Region](reference.md#command-mesh-assign_region) (`Shift+P`).

<a id="report-check-broken_block"></a>
### A block lost an edge, face or point and is written from its corners

Something the block used was removed without the block being rebuilt. The block is still written, from its eight corner points, so the file is fine; but in the view it may miss an edge or face. Rebuild the missing parts, or delete the block and create it again.

<a id="report-check-broken_face"></a>
### A face lost an edge or point

Something the face used was removed. Rebuild the missing edge, or delete the face and create it again with [Face](reference.md#command-create-face) (`Alt+F`).

<a id="report-check-cell_size_jump"></a>
### Cells change size sharply where two blocks meet

Each block's cells can be even, but where two blocks meet, the cells on one side may be much larger than on the other. Most solvers lose accuracy at such a jump.

Grade the larger block's cells toward the shared face, so that they start at the size of their neighbours, or give the larger block more cells. Both are set in the [block editor](reference.md#edit_block-window).

<a id="report-check-couple_name_invalid"></a>
### A non-conformal couple has an empty, repeated or unusable name

Each couple becomes an entry of `createNonConformalCouplesDict`, and its name becomes part of the patch names `<name>_on_<patch>`. It must be a single word, used by no other couple. Rename it in the [Non-conformal couples window](reference.md#couples-window).

<a id="report-check-couple_patch_coupled"></a>
### A side of a non-conformal couple already has a coupled type

createNonConformalCouples adds its own coupled patches next to the two original ones, which are normally plain `patch` or `wall`. An original that is already `cyclic` or mapped would be coupled twice. Give it the type `patch` or `wall` in the [patch editor](reference.md#patch_editor-window).

<a id="report-check-couple_patch_missing"></a>
### A non-conformal couple names a patch that does not exist

createNonConformalCouples stops when it can't find a patch it is to couple. The patch may have been renamed outside gui4blockMesh or deleted. Choose an existing patch for that side in the [Non-conformal couples window](reference.md#couples-window), or remove the couple.

<a id="report-check-couple_with_itself"></a>
### A non-conformal couple has the same patch on both sides

A couple joins two different patches. Choose another patch for one side in the [Non-conformal couples window](reference.md#couples-window).

<a id="report-check-couple_zero_axis"></a>
### A non-conformal couple turns about an axis of length zero

A rotational transform needs an axis to turn about. Type an axis with a length in the [Non-conformal couples window](reference.md#couples-window), or let it be worked out from the geometry.

<a id="report-check-couples_written"></a>
### The export wrote the non-conformal couples for createNonConformalCouples

blockMesh builds the two sides of each couple as plain patches. To couple them, run createNonConformalCouples after blockMesh; it reads the dictionary written beside the blockMeshDict. The case's fields also need `#includeEtc "caseDicts/setConstraintTypes"`, so that the new patches get their conditions. See the [Non-conformal couples window](reference.md#couples-window).

<a id="report-check-curve_is_a_point"></a>
### A curved edge has no length

The ends and all points of this curved edge are in the same place. Make it a line, or move its ends apart.

<a id="report-check-curve_of_no_block"></a>
### A curved edge belongs to no block

blockMesh stops at a curved edge that is no edge of a block. So the export writes this one as a comment, which only this program reads, or leaves it out if comments are switched off. This happens when the blocks beside the edge were deleted, or while an edge is drawn before its block. Build the block that uses it, or delete the edge.

<a id="report-check-curve_points_coincide"></a>
### Two neighbouring points of a curved edge lie on each other

A curve through the same place twice in a row has no direction there, which can give it a kink or a loop. Move one of the points, or remove it in the [edge editor](reference.md#edit_edge-window).

<a id="report-check-curve_turns_back"></a>
### A curved edge doubles back on itself at one of its points

The curve's points are probably in the wrong order, so it runs past a point and comes back. Cells along such an edge fold over. Check the order of the points in the [edge editor](reference.md#edit_edge-window), or spread them evenly along the curve.

<a id="report-check-cyclic_cells_do_not_meet"></a>
### The cells on the two sides of a cyclic pair do not lie opposite each other

A `cyclic` pair couples the first cell face of one patch with the first of the other, and so on. So both sides need the same mesh points, only moved or turned: the same number of cells, the same grading and the same curves on matching edges. Edit the edges of one side in the [edge editor](reference.md#edit_edge-window), or make one side out of the other with [Linear](reference.md#command-mesh-linear_pattern).

<a id="report-check-cyclic_face_count_mismatch"></a>
### Two cyclic patches have different numbers of mesh faces

A `cyclic` patch couples each of its faces to one face of its neighbour, so both sides need the same number of mesh faces: the block faces on each side must be divided into the same number of cells. Compare the [cell counts](glossary.md#glossary-cell_count) of the blocks on the two sides in the [block editor](reference.md#edit_block-window), and make them match. If the faces can't match, couple the sides non-conformally instead.

<a id="report-check-cyclic_geometry_mismatch"></a>
### The transform of a cyclic pair doesn't carry one side onto the other

OpenFOAM 14 checks that the transform between a cyclic pair carries the centre of one patch onto the centre of the other, within the patch's length scale times the match tolerance. Here it misses, so OpenFOAM stops.

Either the faces of the two patches are not the same shape, or the transform is wrong. In the [patch editor](reference.md#patch_editor-window), use "Work out from the geometry", or check the axis, centre, angle or separation. Make sure each patch holds the faces you meant.

<a id="report-check-diagonal_collapse"></a>
### A block collapses a corner onto the opposite corner of a face

A block can collapse an edge to make a wedge, by giving two neighbouring corners the same point. Collapsing a corner onto the diagonally opposite corner of a face folds the face and gives no usable cells. Move one of the two points apart, or rebuild the block from the right corners with [Block](reference.md#command-create-block) (`Alt+B`).

<a id="report-check-duplicate_point"></a>
### Two points lie in the same place, so the blocks on them are not connected

Blocks are joined only through points they share. Two points in the same place look joined but aren't: the faces between their blocks become boundary faces on top of each other.

If they should be joined, merge them with [Merge points…](reference.md#command-mesh-merge_points). If they are meant to stay apart, as on an interface, put the faces between them into patches.

<a id="report-check-duplicate_point_on_patch"></a>
### Two points lie in the same place on patch faces, as on an interface

The points stay separate on purpose: their faces are in patches, which is how an interface between two parts is built, for example after [Split (interface)…](reference.md#command-mesh-split). If the parts should be one mesh, merge the points with [Merge points…](reference.md#command-mesh-merge_points).

<a id="report-check-external_geometry_units"></a>
### A geometry surface keeps its own units and is not rescaled

The dictionary's [scale](glossary.md#glossary-scale) applies to its points, not to surface files. If you export with a different scale than the dictionary had, the mesh changes size but the surface doesn't, and projections land in the wrong place. Keep the scale, or rescale the surface file to match.

<a id="report-check-face_in_two_patches"></a>
### A boundary face is listed in two patches

Every boundary face belongs to one [patch](glossary.md#glossary-patch), and blockMesh fails on a face that already belongs to another. Select the face and put it into the one patch it should have with [Patch](reference.md#command-mesh-assign_patch) (`P`).

<a id="report-check-face_not_used_by_block"></a>
### A projected or swept face belongs to no block

blockMesh only knows faces of blocks. This one carries a projection or sweep but has no block, so the export writes it as a comment, which only this program reads, or leaves it out if comments are switched off. Build the block it should bound, or delete the face.

<a id="report-check-face_of_many_blocks"></a>
### More than two blocks have the same face

A face lies between two blocks, or on the outside of one. A third block on it overlaps one of the others. Take the block out that is one too many, or build it on another face.

<a id="report-check-grading_ratio_invalid"></a>
### A grading has an expansion ratio of zero, less, or no number

An [expansion ratio](glossary.md#glossary-expansion_ratio) is the last cell over the first, so it must be a positive number; OpenFOAM 14 does not take a negative one. Give the direction a positive ratio in the [block editor](reference.md#edit_block-window); typing a negative number there gives its inverse.

<a id="report-check-grading_segment_empty"></a>
### A grading segment gets no cells

Each [segment](glossary.md#glossary-grading_segment) gets its share of the cells, rounded. With few cells, or a small cell share, that can round to none, and blockMesh can't place the segment. Give the direction more cells, raise the segment's cell share, or remove the segment in the [block editor](reference.md#edit_block-window).

<a id="report-check-grading_segment_invalid"></a>
### A grading segment has a share or ratio that is not a positive number

A segment is three positive numbers: its share of the length, its share of the cells and its expansion ratio. Fix the segment in the [block editor](reference.md#edit_block-window).

<a id="report-check-high_aspect_ratio"></a>
### Cells far longer than they are wide

checkMesh fails a mesh whose cells are more than 1000 times longer than wide, and most solvers lose accuracy before that. Such cells usually come from strong grading toward a wall in a block that is long the other way. Grade less steeply, or give the block more cells along its long side, in the [block editor](reference.md#edit_block-window). A direction with a single cell, the thickness of a 2D mesh, is not counted, as checkMesh does not count it.

<a id="report-check-incompatible_transforms"></a>
### Two coupled patches have transforms that don't match

The two sides of a coupled pair must agree: each side's transform must be the inverse of the other's, with the opposite angle or separation. OpenFOAM 14 stops on "incompatible transforms". In the [patch editor](reference.md#patch_editor-window), set one side and use "Couple both sides" to give the other the inverse.

<a id="report-check-inside_out_block"></a>
### A block's corners are ordered left-handed, so it is inside out

blockMesh needs the corners of each [block](glossary.md#glossary-block) in a right-handed order: the faces must point outwards. A block built from points picked in the wrong order, or mirrored, can end up inside out.

[Reorder vertices](reference.md#command-mesh-reorder_vertices) turns it right side out without moving anything, and its cell counts and grading go with their directions.

<a id="report-check-internal_face_in_patch"></a>
### A face between two blocks is listed in a patch

Patches hold boundary faces only. A face between two blocks lies inside the mesh, and blockMesh fails when a patch lists it. Take the face out of its patch with [Unassign (in an Assign window)](reference.md#command-assign-unassign) (`U`) in the Assign patch window.

<a id="report-check-mapped_face_count_mismatch"></a>
### A mapped patch and the patch it maps from have different numbers of faces

Without a `method` entry, OpenFOAM 14 takes a mapped pair as conforming, face for face. With different face counts that can't be right. Make the cell counts on both sides match, or give the patch `method intersection` for non-conforming sides.

<a id="report-check-mapped_internal_no_offset"></a>
### A mappedInternal patch samples at its own faces

`mappedInternal` takes values from the cells at an offset from its faces. With no offset it samples where it already is, which is rarely meant. The normals point out of the mesh, so give a negative distance to sample inside. Set it in the [patch editor](reference.md#patch_editor-window).

<a id="report-check-merge_pair_apart"></a>
### Two patches that blockMesh should merge do not touch

`mergePatchPairs` connects blocks whose faces lie on each other but have other cells. These two patches are too far apart or lie side by side. Move the blocks together, or take the pair out of the dictionary.

<a id="report-check-merge_pair_unknown_patch"></a>
### mergePatchPairs names a patch that does not exist

The dictionary's `mergePatchPairs` names pairs of patches for blockMesh to stitch together. A name that no patch has stops blockMesh. The patch may have been renamed or deleted; give a patch that name again, or edit the dictionary's `mergePatchPairs` entry.

<a id="report-check-neighbour_is_itself"></a>
### A coupled patch names itself as its neighbour

A coupled patch takes values from another patch. OpenFOAM 14 stops when it names itself. Choose the right neighbour in the [patch editor](reference.md#patch_editor-window).

<a id="report-check-neighbour_missing"></a>
### A coupled patch names a neighbour that does not exist

The neighbour may have been renamed or deleted. Choose an existing patch as the neighbour in the [patch editor](reference.md#patch_editor-window), or give the patch a plain type.

<a id="report-check-neighbour_names_other"></a>
### A coupled patch's neighbour names a third patch as its own neighbour

The two sides of a coupled pair should name each other. Here one names the other, but that one names a third patch. OpenFOAM 14 only warns, but it is almost always a mistake. Use "Couple both sides" in the [patch editor](reference.md#patch_editor-window).

<a id="report-check-neighbour_type_differs"></a>
### The neighbour of a cyclic patch is not cyclic

The two sides of a `cyclic` pair must both be cyclic, each naming the other; OpenFOAM 14 stops otherwise. In the [patch editor](reference.md#patch_editor-window), use "Couple both sides" to give the neighbour the matching type.

<a id="report-check-neighbour_type_uncoupled"></a>
### A coupled patch's neighbour has a plain type

Both sides of a coupled pair normally have the same type. Give the neighbour the matching type with "Couple both sides" in the [patch editor](reference.md#patch_editor-window).

<a id="report-check-no_blocks"></a>
### There is no block to write

blockMesh needs at least one [block](glossary.md#glossary-block). Points, edges and faces alone make no mesh. Build a block with [Block](reference.md#command-create-block) (`Alt+B`), grow one out of a face with [Extrude](reference.md#command-create-extrude) (`E`), or start from a [template](reference.md#templates-window).

<a id="report-check-patch_face_not_writable"></a>
### A face of a patch belongs to no block that can be written

A patch can only list faces of blocks. This face has no block, or only one that is left out, so it is left out of the patch. Delete the face, or build the block it should bound.

<a id="report-check-patch_name_invalid"></a>
### A patch name is not a single word

A patch name becomes a dictionary keyword, so it must be one word: no spaces, quotes, brackets, `;`, `,`, `/`, `$` or `#`, and not a number. Rename the patch in the [patch editor](reference.md#patch_editor-window).

<a id="report-check-point_name_invalid"></a>
### A point's name is not a single word, or another point has it

Points can carry names in the dictionary. An unusable name is left out, and the point is written by its number instead. Nothing else changes.

<a id="report-check-shared_edge_cells"></a>
### Two blocks give an edge they share different cell counts

The cells of neighbouring blocks must meet point to point, so every block that uses an edge must divide it into the same number of cells. Otherwise blockMesh fails with inconsistent point locations.

Set the count once in the [block editor](reference.md#edit_block-window): a count set there carries over to every block connected along that direction.

<a id="report-check-shared_edge_grading"></a>
### Two blocks grade an edge they share differently

Like the cell count, the [grading](glossary.md#glossary-grading) of an edge must be the same in every block that uses it, or the points along it don't meet and blockMesh fails. Set the grading in the [block editor](reference.md#edit_block-window) or the [edge editor](reference.md#edit_edge-window); both carry it over to the blocks sharing the edge.

<a id="report-check-steep_grading"></a>
### Cells inside a block grow quickly from one to the next

The grading makes neighbouring cells differ in size by more than the checks allow. Most solvers lose accuracy where cells change size quickly. Give the direction more cells, a smaller [expansion ratio](glossary.md#glossary-expansion_ratio), or [segments](glossary.md#glossary-grading_segment) that refine only near the wall, in the [block editor](reference.md#edit_block-window).

<a id="report-check-sweep_face_collapsed"></a>
### A sweep face has fewer than four points

A `sweep` face can only be meshed with four corners. Give the face four distinct points.

<a id="report-check-sweep_fraction_outside"></a>
### A sweep face's rotation fraction is outside 0 to 1

A `sweep` face sweeps one pair of its edges toward the other, and its rotation fraction says how far the swept edges turn to follow a bend in the path: 0 not at all, 1 fully. blockMesh stops on any value outside 0 to 1. Correct it in the dictionary.

<a id="report-check-symmetry_plane_not_planar"></a>
### A symmetry plane that is not flat

blockMesh needs every face of a `symmetryPlane` patch to lie in one plane, and stops with "not planar" otherwise; a patch on two sides of a domain is the usual cause. Split it into one patch per plane with the [Assign patch window](reference.md#patch_editor-assign_patch_window), or give it the type `symmetry`, which allows any shape.

<a id="report-check-too_many_cells"></a>
### The mesh has more points than OpenFOAM can number

OpenFOAM numbers points and cells with 32 bits, up to 2147483647, and blockMesh counts the points of each block before it merges those that blocks share. Look for a mistyped [cell count](glossary.md#glossary-cell_count) in the block the report names, in the [block editor](reference.md#edit_block-window).

<a id="report-check-twisted_block"></a>
### Some corners of a block are left-handed: the block is twisted

A block's corners should all be right-handed. Here some are left-handed, usually because points were moved so far that the block folds over itself, and cells there can come out inverted. Move the points back, so that each face stays roughly flat and the block doesn't cross itself.

<a id="report-check-twisted_block_reported"></a>
### A block is so twisted that blockMesh stops at it

Some faces of the block point inwards: seen from them, all its other faces lie outside. blockMesh stops at such a block unless `checkBlockFaceOrientation` is switched off. Move the points so that the block doesn't fold over itself, or turn it right side out with [Reorder vertices](reference.md#command-mesh-reorder_vertices) if its corners are simply in the wrong order.

<a id="report-check-two_dimensional_cells"></a>
### A block between two empty or wedge faces has more than one cell across

A 2D mesh is one cell thick between its `empty` or `wedge` faces. Set the [cell count](glossary.md#glossary-cell_count) across them to 1 in the [block editor](reference.md#edit_block-window), or give the faces another [type](glossary.md#glossary-patch_type) if the mesh is meant to be 3D.

<a id="report-check-unassigned_faces_to_default_faces"></a>
### Boundary faces without a patch go to blockMesh's defaultFaces patch

blockMesh collects boundary faces that no patch names in the [default patch](glossary.md#glossary-default_patch), here `defaultFaces` of type `empty`. That is right for the front and back of a 2D mesh, but faces of a 3D mesh need a real patch with boundary conditions. Put them into patches with [Patch](reference.md#command-mesh-assign_patch) (`P`).

<a id="report-check-unassigned_faces_to_default_patch"></a>
### Boundary faces without a patch go to the default patch

These faces end up in the dictionary's [default patch](glossary.md#glossary-default_patch). If that is what you want, nothing needs doing; otherwise put them into patches with [Patch](reference.md#command-mesh-assign_patch) (`P`).

<a id="report-check-unknown_geometry"></a>
### A projection names geometry the dictionary doesn't define

`project` names a surface of the dictionary's [geometry](glossary.md#glossary-geometry), and blockMesh stops when there is none of that name. Project onto an existing surface with [Project onto geometry…](reference.md#command-mesh-edge_project), add the surface in the [Geometry window](reference.md#geometry-window), or make the element plain again.

<a id="report-check-unused_point"></a>
### A point belongs to no block

blockMesh ignores points no block uses. It is harmless, but it may be left over from an edit. Delete it with [Delete](reference.md#command-edit-delete) (`Delete`) if it isn't needed.

<a id="report-check-wedge_in_coordinate_plane"></a>
### A wedge patch lies exactly in a coordinate plane

The two `wedge` patches have to lie evenly on both sides of a coordinate plane. This one lies in it, as happens when a wedge is drawn from the plane instead of around it. Turn all blocks back about the axis by half the wedge angle with the Rotate tool.

<a id="report-check-wedge_not_flat"></a>
### A wedge patch is not one plane

All faces of a `wedge` patch have to lie in one plane through the axis. Put the points that are off back onto it, for example by snapping them to a reference plane.

<a id="report-check-wedge_oblique"></a>
### A wedge patch is not close to a coordinate plane

OpenFOAM works out the axis of an axisymmetric mesh from its `wedge` patches. Each has to be close to the xy, xz or yz plane, at a few degrees. Turn all blocks with the Rotate tool.

<a id="report-check-zero_rotation_axis"></a>
### A coupled patch turns about an axis of length zero

A rotational transform needs an axis to turn about. Type an axis with a length in the [patch editor](reference.md#patch_editor-window), or use "Work out from the geometry".

## Creating

<a id="report-create-closed_automatically"></a>
### Faces or blocks were made by themselves

Joining automatically is on: an edge that closes a loop made its face, and a face that closes a shell made its block. Switch it off with [Close faces and blocks automatically](reference.md#command-create-join_automatically), or undo to take them back.

<a id="report-create-create_block_mixed_pick"></a>
### Create block works from points or from faces, not both

Select only the eight corners, or only the faces.

<a id="report-create-create_face_mixed_pick"></a>
### Create face works from points or from edges, not both

Select only the corners, or only the edges.

<a id="report-create-edge_without_length"></a>
### The edge has no length

Its two ends lie in the same place, so a square on it would have no size. Move one end, or merge the two points.

<a id="report-create-edges_not_one_face"></a>
### The picked edges branch or fall apart

They don't form one loop or chain, so there is no single face to make. Pick only the edges of one face.

<a id="report-create-face_corner_count"></a>
### The edges don't run round three or four corners

A face has three or four corners. Pick edges that form one loop of three or four, or an open chain that one more edge closes.

<a id="report-create-on_a_line"></a>
### The points lie on one line

Points on a line enclose no area, so they make no face. Pick points that span a face.

<a id="report-create-shared_faces_left_out"></a>
### Faces two blocks share were left out of the extrusion

A face between two blocks has no outside to grow into. The other faces were extruded.

## Edges

<a id="report-edges-arc_not_converted"></a>
### The arc can't be built as it is, so it was not converted

Its point lies on the line between its ends, or its axis is zero. Fix the arc in the [edge editor](reference.md#edit_edge-window) first.

<a id="report-edges-no_geometry"></a>
### There is no geometry to project onto

Projection needs surfaces in the dictionary's `geometry`. Add one in the [Geometry window](reference.md#geometry-window) first.

<a id="report-edges-no_matching_edges"></a>
### There were no matching edges to change

The edge belongs to no block, so it has no block direction, or the other edges of its direction have its shape already.

<a id="report-edges-radius_too_small"></a>
### The radius is less than half the edge's length

No circle with that radius passes through both ends. The smallest possible radius is half the distance between them, a half circle.

<a id="report-edges-shape_needs_point"></a>
### A curve needs at least one point between its ends

Splines, poly-lines and B-splines are given by points along them. Add one in the [edge editor](reference.md#edit_edge-window), or make the edge straight.

## Names

<a id="report-edit-not_a_single_word"></a>
### A name is not a single word

Names of patches, regions, groups and couples become dictionary keywords, so they must be one word: no spaces, quotes, brackets, `;`, `,`, `/`, `$` or `#`, and not a number.

## Exporting

<a id="report-export-companions_failed"></a>
### The dictionaries beside the blockMeshDict could not be written

The blockMeshDict itself was written, but a dictionary that goes with it, such as the one for [non-conformal couples](reference.md#couples-window), was not. Run the utility that needs it only after exporting again successfully.

## Extrude

<a id="report-extrude-no_proper_block"></a>
### Extruding these faces gives no proper block

The new block would be flat, twisted or inside out, as happens with strongly bent faces. Extrude fewer or flatter faces.

<a id="report-extrude-nothing_to_extrude"></a>
### There is nothing to extrude

Extrude grows blocks out of boundary faces or loose faces. A face two blocks share lies inside the mesh and has no outside to grow into. Pick outer faces, with the face filter ([Faces](reference.md#command-selection-filter_faces) (`3`)).

## Geometry

<a id="report-geometry-file_note"></a>
### A surface file was read, with a note

The file could be shown, but the note names something that matters for OpenFOAM 14:

- An OBJ file that counts face corners back from the end (negative numbers): gui4blockMesh reads it, OpenFOAM 14 doesn't. Save it again with plain corner numbers, or as STL.

- A binary STL file whose header starts with `solid`: OpenFOAM 14 takes any file that starts that way for text STL, and fails on it. Save it as text STL, or change its header.

<a id="report-geometry-found_elsewhere"></a>
### A surface file is in a folder where OpenFOAM 14 won't look for it

OpenFOAM 14 reads surface files from `constant/geometry` if that folder exists, and from `constant/triSurface` only when it doesn't. The file is in the other folder, so blockMesh won't find it, even though gui4blockMesh shows it. Move the file into the folder OpenFOAM 14 uses.

<a id="report-geometry-geometry_unreadable"></a>
### Reading the geometry failed as a whole

No surface is shown, but the dictionary's `geometry` entries are kept and written back unchanged. Reopen the dictionary to try again.

<a id="report-geometry-not_added"></a>
### The surface file could not be added

The message gives the reason: it isn't an STL or OBJ file, or a different file of the same name is already in the case's geometry folder. Rename one of the two files, then add it again in the [Geometry window](reference.md#geometry-window).

<a id="report-geometry-not_added_copy_failed"></a>
### The surface file could not be copied into the case

Files from outside the case are copied into its geometry folder, so that blockMesh finds them. The copy failed for the reason given, often missing permission to write in the case folder. Nothing was added.

<a id="report-geometry-not_shown"></a>
### A geometry surface could not be shown

The message gives the reason: a file that can't be found or read, a shape with missing or impossible values (a radius of 0, `min` above `max`), or a file format gui4blockMesh doesn't read. The entry itself is kept and written back unchanged. If blockMesh needs the surface for a projection, fix the entry or the file before running it.

## Undo

<a id="report-history-undo_failed"></a>
### An undo or redo failed, and the history was lost

The model is as it was before the attempt, and nothing of your work is lost, but the steps to undo or redo were cleared. Export to keep the current state, and carry on editing from there.

## Reading a dictionary

<a id="report-import-beside_unreadable"></a>
### A file beside the dictionary could not be read

The message names the file and the reason. Whatever it holds is not shown. Check the file, for example its permissions, or remove it if it isn't needed.

<a id="report-import-block_point_missing"></a>
### A block names a point that doesn't exist

The block was skipped. Check its point numbers: they count from 0, and must be below the number of points in `vertices`.

<a id="report-import-block_shape_unsupported"></a>
### A block has a shape other than hex

blockMesh blocks are hexahedra, written `hex`. The entry was skipped.

<a id="report-import-block_unreadable"></a>
### A block entry could not be read

Its corners, cell counts or grading are malformed, so the block was skipped. Check the entry in a text editor: `hex (8 point numbers)`, an optional region name, `(nx ny nz)`, then the grading.

<a id="report-import-boundary_entry_malformed"></a>
### An entry of boundary is not written as name { … }

Each patch in `boundary` is a name followed by a dictionary in braces. This entry was skipped.

<a id="report-import-comment_point_missing"></a>
### A gui4blockMesh comment names a point that doesn't exist

gui4blockMesh keeps its own data, such as relations, in comments. This one names a point the dictionary no longer has, for example because the file was edited by hand, so it was skipped. Nothing else is affected.

<a id="report-import-comments-skipped"></a>
### A gui4blockMesh comment could not be read and was skipped

gui4blockMesh keeps its own data, such as [relations](glossary.md#glossary-relation) and locks, in comments starting with `// gui4blockMesh`. This one names something that no longer exists, or was changed by hand. Only that relation or lock is lost; the mesh is not affected.

<a id="report-import-count_decimal"></a>
### A cell count is a decimal number

blockMesh takes only whole numbers as cell counts. In `#calc`, a result is decimal as soon as one number in it has a decimal point: with `n 3.0;`, `$n*2` is the decimal 6. The count was rounded, and an export writes it as a whole number.

<a id="report-import-couples_dict_unreadable"></a>
### The non-conformal couples dictionary could not be read

Its couples are not shown, and an export would replace the file with the couples gui4blockMesh knows, possibly none. Fix the file before exporting, or set the couples up again in the [Non-conformal couples window](reference.md#couples-window).

<a id="report-import-couples_read_kept"></a>
### Some non-conformal couples are kept as written

Couples between mesh regions, or with patch fields, can't be edited in the [Non-conformal couples window](reference.md#couples-window). They are kept and written back as they are.

<a id="report-import-crossed_faces_entry"></a>
### A faces entry lists a block face's corners in a crossed order

The corners don't run round the face. The face was found by its points and is written in the block's order, which blockMesh treats the same. Nothing needs doing.

<a id="report-import-crossed_patch_face"></a>
### A face of a patch lists its corners in a crossed order

The face was found by its points and is written in the block's order, which blockMesh treats the same. Nothing needs doing.

<a id="report-import-edge_ends_invalid"></a>
### An edge has no valid end points

The edge was skipped, so that edge stays straight.

<a id="report-import-edge_malformed"></a>
### An edge entry is malformed

The edge was skipped, so it stays straight. Check the entry in a text editor.

<a id="report-import-edge_point_missing"></a>
### An edge names a point that doesn't exist

The edge was skipped, so that edge stays straight. Check the point numbers in the `edges` list: they count from 0.

<a id="report-import-edge_repeated"></a>
### Two curved edges between the same points

Between two points there can be one edge: blockMesh stops at the second curved edge with "is a duplicate of curved edge", and a block could follow only one of them anyway. The first was kept, and the file written from here has only it. Where both curves are needed, as on the two sides of an aerofoil, put a point on one of them, so that they no longer share both ends.

<a id="report-import-edge_type_unsupported"></a>
### An edge has a type gui4blockMesh doesn't support

gui4blockMesh reads `arc`, `spline`, `polyLine`, `BSpline`, `project` and `projectCurve`. The edge was skipped, so it stays straight.

<a id="report-import-entry_kept"></a>
### An entry gui4blockMesh doesn't model is kept as it is

gui4blockMesh can't edit this entry, but it isn't lost: the export writes it back unchanged.

<a id="report-import-esi_offset_mode"></a>
### A mapped patch uses `offsetMode`, from ESI OpenFOAM

OpenFOAM 14 offsets only `mappedInternal` patches, along the normal or a direction. The entry is kept as written; set the patch up in the [patch editor](reference.md#patch_editor-window) if OpenFOAM 14 should use it.

<a id="report-import-esi_sample_mode"></a>
### A mapped patch uses `sampleMode`, from ESI OpenFOAM

The file was written for ESI OpenFOAM (openfoam.com). OpenFOAM 14 reads that entry as `method`, which takes matching, nearest, intersection or inverseDistance. The entry is kept as written; check that its value is one of those before running the case.

<a id="report-import-esi_transform_automatic"></a>
### A coupled patch uses ESI OpenFOAM's transform syntax; read as automatic

OpenFOAM 14 (Foundation) knows the transforms none, rotational and translational. The patch was read as automatic, which OpenFOAM works out from the faces. Check the transform in the [patch editor](reference.md#patch_editor-window).

<a id="report-import-esi_transform_none"></a>
### A coupled patch uses ESI OpenFOAM's transform syntax; read as none

OpenFOAM 14 (Foundation) knows the transforms none, rotational and translational. The patch was read as none. Check the transform in the [patch editor](reference.md#patch_editor-window).

<a id="report-import-eval_evaluated"></a>
### The file uses `#eval`, which OpenFOAM 14 can't read

`#eval` and its `${{ }}` shorthand come from the openfoam.com releases, and OpenFOAM 14 stops on them. gui4blockMesh evaluated them, so an export writes plain numbers that OpenFOAM 14 can read.

<a id="report-import-exclusive_keywords"></a>
### Keywords that exclude each other are both given

Only one of the keywords may be given, as with `convertToMeters`, `scale` and `units`. The one named in the message was used. Remove the others from the file.

<a id="report-import-extruded_region_missing"></a>
### A mappedExtrudedWall patch doesn't say which side is extruded

`mappedExtrudedWall` needs `isExtrudedRegion yes` or `no`. Set it in the [patch editor](reference.md#patch_editor-window).

<a id="report-import-face_degenerate"></a>
### A faces entry has too few distinct points

A face needs at least three different points; this one doesn't have them, so it was skipped.

<a id="report-import-face_entry_malformed"></a>
### A faces entry is malformed or of an unsupported kind

The entry was skipped. Check it in a text editor.

<a id="report-import-face_point_missing"></a>
### A faces entry names a point that doesn't exist

The entry was skipped. Check its point numbers in the `faces` list.

<a id="report-import-faces_incomplete"></a>
### The faces list ends in an incomplete entry

The last entry was skipped. Check the end of the `faces` list for a missing bracket.

<a id="report-import-foreign_type"></a>
### A patch has a type OpenFOAM 14 doesn't have

The type comes from another OpenFOAM version; the message says what OpenFOAM 14 uses instead. The patch is kept as written, so the file stays as it was, but OpenFOAM 14 won't run with it. Give the patch the type the message suggests in the [patch editor](reference.md#patch_editor-window).

<a id="report-import-geometry_kept"></a>
### A geometry entry is kept as written

gui4blockMesh doesn't model this kind of surface, but it keeps the entry and writes it back unchanged, so projections onto it still work in blockMesh.

<a id="report-import-geometry_kept_unshown"></a>
### A geometry entry is kept but can't be shown

gui4blockMesh can't draw this kind of surface, so what is projected onto it is drawn without the projection. The entry is written back unchanged, and blockMesh still projects onto it.

<a id="report-import-geometry_nested"></a>
### A geometry entry holds dictionaries of its own

Only its plain `key value;` entries are kept; the nested ones are lost when the file is exported. Check the geometry entry before exporting.

<a id="report-import-legacy_patch_malformed"></a>
### An entry of the older patches list is malformed

The entry was skipped. In the older form each patch is its type, its name and its faces.

<a id="report-import-macros-calc_failed"></a>
### A #calc or #eval expression could not be worked out

The message shows the expression and why it failed, such as an undefined variable or a division by zero. Its value is missing; fix the expression in a text editor.

<a id="report-import-macros-directive_ignored"></a>
### A # directive is not supported and was ignored

gui4blockMesh evaluates `#include`, `#calc` and the other common directives. This one it doesn't know, so what it would have done is missing. Replace it with plain values, or check the result after opening.

<a id="report-import-macros-include_failed"></a>
### An included file could not be read

The message gives the reason. What the file would have added is missing.

<a id="report-import-macros-include_not_found"></a>
### An included file was not found

A relative `#include` path is read from the dictionary's folder; a path may also start with `<case>`, `<system>` or `<constant>`, or with an environment variable such as `$FOAM_CASE`. What the file would have added is missing. Check the path.

<a id="report-import-macros-include_too_deep"></a>
### Includes are nested too deeply

Files include files that include files, too many levels down, or in a circle. Check the chain of `#include`s.

<a id="report-import-macros-includes_itself"></a>
### A file includes itself

That would never end, so the include was skipped. Remove it.

<a id="report-import-macros-too_much_put_in"></a>
### The variables hold each other so often that the file grows without end

A variable that holds another one twice doubles it, and a chain of such variables soon fills the memory. Look at the variable the message names and what it is made of.

<a id="report-import-macros-undefined"></a>
### A macro word is not defined

The value it stands for is missing. Check its spelling, or the `#include` that should define it.

<a id="report-import-macros-unexpanded"></a>
### A macro word is not supported and was left as it is

gui4blockMesh can't expand it, so the entry it is in may not read correctly. Replace it with a plain value.

<a id="report-import-macros-unit_not_converted"></a>
### A $variable carries a unit gui4blockMesh doesn't convert

gui4blockMesh converts `[deg]`, `[rad]` and dimension sets. Give the value in plain numbers instead.

<a id="report-import-macros-variable_not_single"></a>
### A $variable used as a number holds more than one value

The place it is used needs a single number, but the variable holds a list or dictionary.

<a id="report-import-macros-variable_undefined"></a>
### A $variable is not defined

Variables must be defined before they are used, in this file or an included one. Check the spelling and the order.

<a id="report-import-mapped_internal_offset_missing"></a>
### A mappedInternal patch has no distance or offset

`mappedInternal` takes values from the cells at an offset from its faces, so it needs `distance` or `offset`. Give one in the [patch editor](reference.md#patch_editor-window); the normals point out of the mesh, so a distance into the mesh is negative.

<a id="report-import-no_vertices"></a>
### The dictionary has no vertices

Every block is built from points listed under `vertices`. Without them nothing can be read as a mesh. Check that this is a blockMeshDict.

<a id="report-import-not_a_list"></a>
### An entry that should be a list isn't one

Entries such as `vertices`, `blocks` and `edges` are lists in round brackets. This one isn't, so it was skipped. Check its brackets in a text editor.

<a id="report-import-old_cyclic_odd"></a>
### An old-style cyclic patch has an odd number of faces

Older files wrote both sides of a cyclic as one patch, half of its faces each. With an odd number of faces there are no two halves, so the patch was read as a plain `patch`. Split it into two patches yourself and couple them in the [patch editor](reference.md#patch_editor-window).

<a id="report-import-old_cyclic_split"></a>
### An old-style cyclic patch was split into its two halves

OpenFOAM 14's blockMesh refuses a cyclic written as one patch, so it was split: the first half of its faces became one patch and the second half the other, coupled as a cyclic pair. Check that the halves are the two sides you meant.

<a id="report-import-older_mapping_keywords"></a>
### A mapped patch uses older keywords

OpenFOAM 14 still reads them, and the export writes the current ones. Nothing needs doing.

<a id="report-import-older_separation_keyword"></a>
### A coupled patch uses the older keyword `separationVector`

OpenFOAM 14 still reads `separationVector`, and the export writes the current keyword, `separation`. Nothing needs doing.

<a id="report-import-older_transform_keyword"></a>
### A coupled patch uses the older keyword `transform`

Older OpenFOAM versions wrote the kind of transform as `transform`. OpenFOAM 14 still reads it, and the export writes the current keyword, `transformType`. Nothing needs doing.

<a id="report-import-parametric_evaluated"></a>
### Variables and calculations in the file were worked out

gui4blockMesh works on numbers, so `$variables`, `#calc`, `#include` and the like were evaluated when the file was read. An export writes the results as plain numbers; the file that is replaced is kept as a backup with its variables.

<a id="report-import-parametric_evaluated_listed"></a>
### Variables and calculations were worked out, and some are not written back

As with other variables, the export writes plain numbers. The variables named in the message won't be in the exported file at all. Keep the backup if you still need them.

<a id="report-import-parametric_evaluated_listed_more"></a>
### Variables and calculations were worked out, and some are not written back

As with other variables, the export writes plain numbers, and the variables named in the message won't be in the exported file. Keep the backup if you still need them.

<a id="report-import-patch_collapsed_faces"></a>
### A patch lists faces that collapse to a line or point

On a wedge, the faces along the axis collapse. They are kept and written back as they are; blockMesh handles them.

<a id="report-import-patch_entries_kept"></a>
### A patch has entries gui4blockMesh doesn't model

They aren't lost: the export writes them back unchanged.

<a id="report-import-patch_face_malformed"></a>
### A face of a patch is malformed

The face was skipped and goes to the default patch. Check the patch's `faces` list in a text editor.

<a id="report-import-patch_face_missing"></a>
### A face of a patch names a point or block that doesn't exist

The face was skipped, so it goes to the [default patch](glossary.md#glossary-default_patch). Assign it again with [Patch](reference.md#command-mesh-assign_patch) (`P`).

<a id="report-import-patch_face_unmatched"></a>
### A face of a patch matches no face of a block

A patch can only list faces of blocks. These four points are no block face, so the face was skipped. Assign the block face you meant with [Patch](reference.md#command-mesh-assign_patch) (`P`).

<a id="report-import-patch_faces_unreadable"></a>
### A patch has no readable faces list

The patch was read without faces, so its faces go to the [default patch](glossary.md#glossary-default_patch). Assign them again with [Patch](reference.md#command-mesh-assign_patch) (`P`).

<a id="report-import-patches_converted"></a>
### The older `patches` list was read as `boundary`

OpenFOAM 14 calls `patches` deprecated. The patches were read as usual, and the export writes them in the current `boundary` form. Nothing needs doing.

<a id="report-import-plain_density"></a>
### A block gives its cell counts in the older plain form

Older files wrote the cell counts as three plain numbers. They were read as usual, and the export writes them in brackets, `(nx ny nz)`. Nothing needs doing.

<a id="report-import-point_unreadable"></a>
### A point is not written as three numbers

A point is written `(x y z)`. This one couldn't be read, so it was put at the origin, and the blocks using it are wrong until it is fixed. Type its position in the tool dialog with the point selected, or correct the file.

<a id="report-import-rotation_unreadable"></a>
### A rotational patch lacks a readable axis or centre

A rotational transform needs `rotationAxis` and `rotationCentre`. Without them the patch was read with an automatic transform, which OpenFOAM works out from the faces. Check the transform in the [patch editor](reference.md#patch_editor-window), or use "Work out from the geometry".

<a id="report-import-step_skipped"></a>
### A step of reading the dictionary failed and was skipped

The rest of the dictionary was read, but what this step reads is missing; the message names the step and the reason. Fix the part of the file it names in a text editor and open it again.

<a id="report-import-syntax-at_position"></a>
### The dictionary has a syntax error at the given line and column

The file breaks the dictionary syntax there: a missing `;`, an unclosed bracket, brace, string or comment, or a word where none belongs. Open the file in a text editor at that line; the mistake is often just before it. OpenFOAM would stop on it too.

<a id="report-import-syntax-unexpected_end"></a>
### The dictionary ends in the middle of an entry

Something was opened and never closed: a bracket, a brace, a string or a comment. Look for the opening that has no partner.

<a id="report-import-syntax-unterminated_comment"></a>
### A `/*` comment is never closed

Everything after it was read as comment. Close it with `*/`.

<a id="report-import-syntax-unterminated_string"></a>
### A quoted string is never closed

Add the closing `"`.

<a id="report-import-type_made_after_blockmesh"></a>
### A patch has a type that a utility creates after blockMesh

Some patch types are made by a utility after blockMesh, not by blockMesh itself; the message names the utility. blockMesh can't build them from a blockMeshDict. Give the patch a plain type (`patch` or `wall`) and let the utility turn it into the coupled one, for example with a [non-conformal couple](reference.md#couples-window).

<a id="report-import-unknown_transform"></a>
### A coupled patch has a transform OpenFOAM 14 doesn't know

OpenFOAM 14 knows the transforms none, rotational and translational. The patch was read with an automatic transform instead. Set the transform you meant in the [patch editor](reference.md#patch_editor-window).

## Keys

<a id="report-keys-key_clash"></a>
### One key is bound to several commands

Only the command named is done. Change one of the keys on the Keys page of the [Preferences](reference.md#preferences-window).

<a id="report-keys-unknown_action"></a>
### The custom keymap names a command that doesn't exist

It may come from another version of gui4blockMesh. The line is skipped; the other keys work. Set the keys again on the Keys page of the [Preferences](reference.md#preferences-window) to write a clean keymap.

<a id="report-keys-unknown_key"></a>
### The custom keymap gives a key name gui4blockMesh doesn't know

The binding is skipped. Set the key again on the Keys page of the [Preferences](reference.md#preferences-window).

## Patches

<a id="report-patches-both_patches_need_faces"></a>
### Working out the transform needs faces in both patches

The transform is worked out from the faces of the two patches. Assign faces of blocks to both, then work it out again, or type the transform in the [patch editor](reference.md#patch_editor-window).

<a id="report-patches-faces_without_patch"></a>
### The faces are in no patch yet

Groups hold patches, so faces must be in a [patch](glossary.md#glossary-patch) before their patches can join a group. Assign them with [Patch](reference.md#command-mesh-assign_patch) (`P`) first.

<a id="report-patches-kept_entries_lost"></a>
### A patch lost entries kept from the file

gui4blockMesh keeps patch entries it doesn't model, but only for the type they were written for. The patch's type changed, so they were dropped. Undo brings them back.

<a id="report-patches-name_taken"></a>
### Another patch has that name

Patch names must be unique. Choose another name, or put the faces into the existing patch.

<a id="report-patches-type_needs_neighbour"></a>
### A coupled patch type needs its neighbour patch

`cyclic`, `cyclicSlip` and the mapped types take their values from another patch. Choose the neighbour in the [patch editor](reference.md#patch_editor-window) before applying.

<a id="report-patches-unassigned_already"></a>
### The picked faces are in no patch already

They go to the [default patch](glossary.md#glossary-default_patch). Nothing changed.

<a id="report-patches-uncoupled"></a>
### A patch is no longer coupled and has a plain type now

Its neighbour was changed to another type, or coupled with another patch, so this side was given a plain type. Couple it again in the [patch editor](reference.md#patch_editor-window) if that is not what you meant.

## The program

<a id="report-program-autosave_not_removed"></a>
### An old autosave could not be removed

The work is exported, so nothing is lost. Next time the dictionary opens it may offer the old work back; discard it.

<a id="report-program-autosave_not_saved"></a>
### The autosave could not be written

Unexported work is not protected until the next autosave succeeds. Export to be safe, and check that `~/.gui4blockMesh` can be written. See the [recovery dialog](reference.md#recovery-window).

<a id="report-program-autosave_unreadable"></a>
### The autosave could not be read

It was damaged and was set aside, so there is nothing to restore. The dictionary opened as read from the file.

<a id="report-program-dictionary_changed_outside"></a>
### The dictionary was changed elsewhere since you last had it open

gui4blockMesh keeps its own record of each dictionary, such as the view you left it in. Since the file changed outside gui4blockMesh, that record may no longer fit, so it was not used. The dictionary itself was read as usual.

<a id="report-program-edit_failed"></a>
### An edit could not be carried out

Something in the mesh stood in the way; the message gives the reason. Nothing was changed, so the mesh is as it was before.

<a id="report-program-export_impossible"></a>
### Nothing could be exported

The message gives the reason: no complete block, or a unit or scale that can't be written. Nothing was written. Fix what it names, then export again.

<a id="report-program-file_not_opened"></a>
### A dictionary could not be opened

The message gives the reason, usually a syntax error with its line and column. Fix it in a text editor and open the file again.

<a id="report-program-file_unreadable"></a>
### A file could not be read

The message gives the reason, such as a missing file or missing permission. Check the path.

<a id="report-program-key_clash"></a>
### One key is bound to several commands

Only one of them is done, the one the message names. Change the keys in the Keys page of the [Preferences](reference.md#preferences-window).

<a id="report-program-model_unchecked"></a>
### The model could not be checked

The checks could not run, for the reason given, so the reports panel may miss problems. Editing and exporting still work.

<a id="report-program-no_dictionary_in_case"></a>
### The case folder holds no blockMeshDict

gui4blockMesh looks in `system/`, in `system/<region>/` and in `constant/polyMesh/`. Check that you chose the case folder itself, or start a new dictionary with [New blockMeshDict…](reference.md#command-file-new_dictionary) (`Ctrl+N`).

<a id="report-program-project_settings_not_saved"></a>
### The project's settings could not be saved

They apply until the dictionary is closed. Check that `~/.gui4blockMesh` can be written.

<a id="report-program-project_state_not_saved"></a>
### The view of this dictionary could not be saved

Next time the dictionary opens with the default view. Check that `~/.gui4blockMesh` can be written.

<a id="report-program-project_state_unreadable"></a>
### The saved view of this dictionary could not be read

The dictionary opened as usual, only without the view you left it in.

<a id="report-program-recent_not_loaded"></a>
### The list of recent dictionaries could not be loaded

The start screen starts with an empty list; opening dictionaries fills it again.

<a id="report-program-recent_not_saved"></a>
### The list of recent dictionaries could not be saved

The start screen may not list the dictionary next time. Check that `~/.gui4blockMesh` can be written.

<a id="report-program-relation_not_held"></a>
### A relation doesn't hold at the moment

The [relation](glossary.md#glossary-relation) was not met after the last change, for example right after it was read from the file. The next edit near it makes it hold, or use Solve in the [Relations and locks window](reference.md#relations-window).

<a id="report-program-settings_not_loaded"></a>
### Your settings could not be loaded

gui4blockMesh started with its defaults. If the settings file under `~/.gui4blockMesh` was damaged, it was moved aside; setting your preferences again writes a new one.

<a id="report-program-settings_not_saved"></a>
### Your settings could not be saved

They apply until gui4blockMesh closes, but are lost after that. Check that `~/.gui4blockMesh` can be written.

<a id="report-program-write_failed"></a>
### The file could not be written

Often the folder is read-only, the disk is full, or another program holds the file. Nothing was changed: the old file is still there. Fix the cause, or choose another file in the [export dialog](reference.md#export-window).

## Relations and locks

<a id="report-relations-broke_to_edit"></a>
### Relations were broken to make an edit

The edit could not keep them, and the preferences say to break relations in that case. The broken relations are named and removed. Undo brings them back with the edit undone.

<a id="report-relations-corners_moved"></a>
### Relations moved block corners

To keep the [relations](glossary.md#glossary-relation) true, the corners named were moved along with your edit. Undo takes it all back in one step.

<a id="report-relations-kind_takes_pick_first"></a>
### A relation needs other picks first

Each kind of relation takes certain elements, such as two straight edges or an arc and a point; the message says which. Pick those, then add the relation.

<a id="report-relations-points_kept_place"></a>
### Locked points kept their place

The edit would have moved [locked](glossary.md#glossary-lock) points, so their locked coordinates were put back. Unlock them with [Unlock](reference.md#command-mesh-unlock) if they should move.

<a id="report-relations-refused"></a>
### An edit was refused because it would break a relation

Every edit keeps the [relations](glossary.md#glossary-relation) true. This one couldn't, so nothing changed; the reason names the relation in the way. Edit the other element of the relation, remove or change the relation in the [Relations and locks window](reference.md#relations-window), or let edits break relations: see the next explanation.

<a id="report-relations-refused_alt_hint"></a>
### An edit was refused; hold Alt to break the relations in the way

Nothing changed. Do the edit again while holding Alt: the relations in the way are then broken and named, and the edit is made.

<a id="report-relations-refused_setting_hint"></a>
### An edit was refused; the preferences can let a held key break relations

Nothing changed, because the edit would break a relation. On the Editing page of the [Preferences](reference.md#preferences-window), "Edits that conflict with relations" can be set so that holding Alt breaks the relations in the way instead.

<a id="report-relations-removed_no_longer_fit"></a>
### Relations were removed because their elements changed

A relation needs elements of a certain kind, such as straight edges or arcs. After the edit, these no longer were, so the relations were removed. Undo brings them back.

<a id="report-relations-stopped_where_allowed"></a>
### A drag stopped where the relations allow

The selection moved as far as it could without breaking a relation, and stopped there. Drag another element, or change the relation that holds it.

<a id="report-relations-stops_edit"></a>
### A relation stops this edit

The named relations would have to break for the edit to happen, so it was not made. See the [Relations and locks window](reference.md#relations-window) to change or remove them.

<a id="report-relations-swapped_roles"></a>
### A new relation was added the other way round: the element that can't move stays

When a relation is added, the element picked first normally stays and the others follow. Here a follower was locked or anchored, or the relation could not be met that way round, so the roles were swapped when it was added: the element that can't move stays, and the first pick follows. Swap in the [Relations and locks window](reference.md#relations-window) turns them round again where that works.

## Pattern and merge points

<a id="report-replicate-not_merged"></a>
### The points were not merged

A merge that would collapse a block flatter than a wedge is refused: two corners of a block may meet, but not more. Nothing changed. Merge fewer points, or delete the block first.

<a id="report-replicate-not_replicated"></a>
### Nothing was copied

The reason says why. Most often a copy would land exactly on a block that is already there; check the spacing or the angle, or use "one instance apart". If what was to be copied is gone, after an undo, select it again.

<a id="report-replicate-nothing_to_merge"></a>
### No two of the selected points are as close as the tolerance

Nothing changed. Raise the tolerance in the [Merge points window](reference.md#merge_points-window), or merge them all into one instead.

<a id="report-replicate-replicate_source_gone"></a>
### What was to be copied no longer exists

It was undone, or deleted, while the Pattern window was open. Select it again.

## Split

<a id="report-split-blocks_crossed"></a>
### The plane crosses blocks the wrong way

Those blocks are drawn in the warning colour. See [why the mesh was not split](#report-split-not_split).

<a id="report-split-merging_blocks_split"></a>
### Split is off while coincident points are merged

Split leaves points of the two sides on top of each other, and "merge coincident points" would weld them shut at the next move. Turn it off on the Editing page of the [Preferences](reference.md#preferences-window) first.

<a id="report-split-not_split"></a>
### The mesh was not split

The reason says why:

- The plane crosses blocks so that the parts would not be hexahedra: it must cross the four edges of one direction of each block it meets. Move or turn the plane, or cut the blocks first with [Subdivide](reference.md#command-mesh-subdivide) (`Ctrl+R`).

- No face lies between the two sides: the plane misses the mesh, or only touches its outside.

Nothing changed; the blocks in the way are selected.

## Subdivide and join

<a id="report-subdivide-not_joined"></a>
### Two blocks could not be joined

Joining needs two blocks that share a face of four corners, are in the same [region](glossary.md#glossary-cell_zone), and together make a sound hexahedron, and the shared face's points must belong to nothing else. The reason names what is missing. A side whose faces lie in two different patches can't be joined either: assign them to one patch first.

<a id="report-subdivide-not_subdivided"></a>
### A cut could not be made

A cut runs as a ring through every block along it, so that the neighbours keep matching. The reason says where that fails:

- The ring meets an edge or block it already cuts, at another place, or would cut a block in two directions: the blocks are arranged so that the ring comes back on itself. Cut somewhere else, or cut the blocks in a different direction.

- The edge belongs to no block: only block edges can be cut.

- A face the ring crosses on one side only: a loose face lies against the blocks. Delete it or build its block.

Nothing changed.

<a id="report-subdivide-pick_two_blocks"></a>
### Joining needs exactly two picked blocks

Pick the two blocks, with the block filter ([Blocks](reference.md#command-selection-filter_blocks) (`4`)), then join them.

## Templates

<a id="report-templates-not_created"></a>
### A new dictionary was not created

The reason is given: the template could not be built from the sizes, or the file could not be written. Nothing was written.

<a id="report-templates-not_created_exists"></a>
### A new dictionary was not created: the file exists already

A template never overwrites a file. Choose another folder or name, or open the existing file.

<a id="report-templates-not_inserted"></a>
### A template was not inserted

The reason is given, usually sizes that make no proper block, such as an inner radius above the outer one. Nothing changed.

## Tools

<a id="report-tools-scale_factor_minimum"></a>
### Scale factors don't go below a minimum

A factor of 0 would collapse the selection, and a negative one would mirror it inside out. To mirror, use [Mirror](reference.md#command-mesh-mirror).

## Moving

<a id="report-transform-lasso_not_built"></a>
### Lasso selection is not built yet

The key is reserved for it. Use the box tool, [Box](reference.md#command-tool-box) (`B`), meanwhile.

<a id="report-transform-points_merged_on_landing"></a>
### Moved points landed on other points and were merged

"Merge coincident points" is on in the [Preferences](reference.md#preferences-window), so points that land exactly on others become one. Undo takes it back.

<a id="report-transform-points_not_merged"></a>
### Moved points landed on others but could not be merged

The reason is given, such as a block that would collapse too far. The points stay on top of each other, unmerged; move them apart, or merge them with [Merge points…](reference.md#command-mesh-merge_points).

<a id="report-transform-points_stayed_on_geometry"></a>
### Points projected onto geometry stayed on it

A projected point belongs to its surface, so moving the selection doesn't take it off. To move it freely, remove its projection first.
