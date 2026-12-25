# Check

Findings of the checks run on the model before an export.

## no_blocks
There is no block that can be written; blockMesh needs at least one.

## diagonal_collapse
Block {block} collapses a corner onto the diagonally opposite corner of a face; only
collapses onto a neighbouring corner are valid.

## block_not_writable
Block {id} uses a deleted point and is left out of the file.

## broken_block
Block {id} lost a line, face or point that was not redrawn; it is written from its corner
points.

## broken_face
Face {id} lost a line or point that was not redrawn.

## face_not_used_by_block
Face {id} is projected or swept but no block uses it; it is left out.

## point_name_invalid
The name of point {id} is not a valid unique word; its index is used instead.

## block_name_invalid
The name `{name}` of block {block} is not a valid unique word; it is left out.

## block_zone_invalid
The zone `{zone}` of block {block} is not a valid word; it is left out.

## patch_name_invalid
The patch name `{patch_name}` is not a valid dictionary word.

## unknown_geometry
`project` refers to the undefined geometry `{name}`.

## external_geometry_units
Geometry `{geometry}` is kept in its original units and is not rescaled; exporting with a
different scale shifts it relative to the mesh.

## patch_face_not_writable
Face {face_id} of patch `{patch_name}` is not part of any writable block and is left out.

## face_in_two_patches
Face {face_id} is listed in the patches `{other}` and `{patch_name}`; blockMesh fails on a
face that already belongs to another patch.

## internal_face_in_patch
Face {face_id} of patch `{patch_name}` lies between two blocks; blockMesh fails on an
internal face in a patch.

## merge_pair_unknown_patch
`mergePatchPairs` names the missing patch `{name}`.

## zero_rotation_axis
Patch `{patch_name}` has a rotational transform with a zero axis.

## steep_grading
In block {block} neighbouring cells along x{direction} differ in size by a factor of
{steepest}; more cells or a smaller ratio keep it under {limit}.

## cell_size_jump
Cells jump in size by a factor of {factor} from block {smaller} to block {larger} at point
{point}; grading toward the shared face, or more cells in block {larger}, smooths it.

## couples_written
{couples} written to `{file}`: run createNonConformalCouples after blockMesh, and give
the fields `#includeEtc "caseDicts/setConstraintTypes"` so the coupled patches get their
conditions.

## inside_out_block
Block {block} is inside out: its corners are ordered left-handed. Swap the first four
corners with the last four, or reverse both loops.

## unused_point
Point {point} is used by no block; blockMesh ignores it.

## duplicate_point_on_patch
Points {first_point} and {second_point} are at the same position on patch faces; they stay
separate, as on a non-conformal interface.

## duplicate_point
Points {first_point} and {second_point} are at the same position; blocks using one are not
connected to blocks using the other.

## two_dimensional_cells
Block {block} lies between two empty or wedge faces but has {n_cells} cells across them; a
2D mesh needs exactly 1.

## arc_point_on_line
The arc of edge {name} has its point on the line of the edge; blockMesh stops ("lies on the
line of edge"). Move the point off the line.

## arc_angle_not_positive
The arc of edge {name} turns by {angle_deg}°; OpenFOAM 14 takes only angles above 0 (turn
the other way with the opposite axis).

## arc_zero_axis
The arc of edge {name} has a zero axis; it cannot be built.

## arc_full_turn
The arc of edge {name} turns by {angle_deg}°, a full turn or more.

## arc_axis_along_edge
The arc of edge {name} has its axis along the edge, so blockMesh makes it a straight line.

## curve_points_coincide
Two neighbouring points of the curved edge {name} coincide.

## curve_turns_back
The curved edge {name} turns back on itself at one of its points; check their order.

## mapped_internal_no_offset
Patch `{name}` (mappedInternal) samples at its own faces: give it an offset into the mesh (a
negative distance along the outward normals).

## neighbour_is_itself
Patch `{name}` names itself as its neighbour; OpenFOAM 14 stops on this.

## neighbour_missing
Patch `{name}` ({patch_type}) names the missing neighbour `{partner_name}`.

## mapped_face_count_mismatch
Patch `{name}` maps from `{partner_name}`, which has {n_partner_faces} mesh faces against
its {n_own_faces}; without a `method` entry OpenFOAM 14 takes the patches as conforming
(give `method intersection` for non-conforming ones).

## neighbour_type_differs
Patch `{name}` is {patch_type} with neighbour `{partner_name}`, which is {partner_type}; the
neighbour of a cyclic must be cyclic too (OpenFOAM 14 stops on this).

## neighbour_type_uncoupled
Patch `{name}` is {patch_type} but its neighbour `{partner_name}` is {partner_type}; both
sides are normally of the same type.

## neighbour_names_other
Patch `{name}` names `{partner_name}` as its neighbour, but that names
`{partner_neighbour}`; OpenFOAM 14 warns about this.

## cyclic_face_count_mismatch
The cyclic patches `{name}` and `{partner_name}` have {n_own_faces} and {n_partner_faces}
mesh faces; a cyclic couples its faces one to one, so the cell counts on the two sides must
match.

## couple_name_invalid
The non-conformal couple name `{name}` is empty, used twice or not a dictionary word.

## couple_with_itself
The non-conformal couple `{name}` couples `{patch}` with itself.

## couple_patch_missing
The non-conformal couple `{name}` names the missing patch `{side}`;
createNonConformalCouples stops on it.

## couple_patch_coupled
The non-conformal couple `{name}` uses `{side}`, which is {patch_type} already; the original
patches of a couple are normally plain patch or wall.

## couple_zero_axis
The non-conformal couple `{name}` has a rotational transform with a zero axis.

## twisted_block
Block {block} is twisted: {n_negative} of its {n_measured} corners are left-handed.

## twisted_block_reported
Block {block} is twisted: {n_negative} of its {n_measured} corners are left-handed.
blockMesh will report it unless checkBlockFaceOrientation is off.

## incompatible_transforms
Patch `{own_name}` and its neighbour `{neighbour_name}` have incompatible transforms
({own_transform} against {neighbour_transform}); OpenFOAM 14 stops on this. Use "Couple both
sides" in the patch editor to give the neighbour the inverse.

## cyclic_geometry_mismatch
Patches `{own_name}` and `{neighbour_name}` are not geometrically similar enough to be
coupled: the transform ({transform}) carries the centre of `{neighbour_name}` {distance}
away from that of `{own_name}`, more than the patch length scale ({length_scale}) times the
match tolerance ({tolerance}). OpenFOAM 14 stops on this; check the faces of the two patches
and the transform.

## grading_ratio_invalid
Block {block} has the grading {ratio}; expansion ratios must be positive numbers.

## grading_segment_invalid
Block {block} has the grading segment ({length_share} {cell_share} {ratio}); its shares and
expansion ratio must be positive numbers.

## grading_segment_empty
Block {block} has a grading segment along x{direction} that gets none of its {n_cells}
cells; more cells or a larger cell share give it at least one.

## shared_edge_cells
Blocks {first_block} and {other_block} share the edge between points {low_point} and
{high_point} but give it {first_cells} and {other_cells} cells; blockMesh will fail with
inconsistent point locations.

## shared_edge_grading
Blocks {first_block} and {other_block} share the edge between points {low_point} and
{high_point} but give it different grading; blockMesh will fail with inconsistent point
locations.

## sweep_fraction_outside
Sweep face {face} cannot be meshed: its rotation fraction {fraction} is outside 0 to 1.

## sweep_face_collapsed
Sweep face {face} cannot be meshed: it is collapsed; sweep needs a face with four points.

## unassigned_faces_to_default_patch
{outer_faces} without a patch, going to the default patch `{patch}`.

## unassigned_faces_to_default_faces
{outer_faces} without a patch, going to blockMesh's automatic `defaultFaces` patch (type
empty).

## symmetry_plane_not_planar
The symmetryPlane patch {patch} is not one plane, which blockMesh refuses; split it into
planar patches, or make it a symmetry patch.

## high_aspect_ratio
Cells of block {block} are {ratio} times longer than wide, over the {limit} checkMesh accepts;
less steep grading or more cells along their long side brings it down.
