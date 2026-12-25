# Import report explanations

Why reading a dictionary reported what it did, and what to do about it. Each entry is named
after its report in `report/import.md`.

## older_transform_keyword
tip: A coupled patch uses the older keyword `transform`

Older OpenFOAM versions wrote the kind of transform as `transform`. OpenFOAM 14 still reads
it, and the export writes the current keyword, `transformType`. Nothing needs doing.

## rotation_unreadable
tip: A rotational patch lacks a readable axis or centre

A rotational transform needs `rotationAxis` and `rotationCentre`. Without them the patch was
read with an automatic transform, which OpenFOAM works out from the faces. Check the
transform in the [[help::patch_editor::WINDOW|patch editor]], or use "Work out from the
geometry".

## older_separation_keyword
tip: A coupled patch uses the older keyword `separationVector`

OpenFOAM 14 still reads `separationVector`, and the export writes the current keyword,
`separation`. Nothing needs doing.

## unknown_transform
tip: A coupled patch has a transform OpenFOAM 14 doesn't know

OpenFOAM 14 knows the transforms none, rotational and translational. The patch was read with
an automatic transform instead. Set the transform you meant in the
[[help::patch_editor::WINDOW|patch editor]].

## older_mapping_keywords
tip: A mapped patch uses older keywords

OpenFOAM 14 still reads them, and the export writes the current ones. Nothing needs doing.

## esi_sample_mode
tip: A mapped patch uses `sampleMode`, from ESI OpenFOAM

The file was written for ESI OpenFOAM (openfoam.com). OpenFOAM 14 reads that entry as
`method`, which takes matching, nearest, intersection or inverseDistance. The entry is kept
as written; check that its value is one of those before running the case.

## esi_offset_mode
tip: A mapped patch uses `offsetMode`, from ESI OpenFOAM

OpenFOAM 14 offsets only `mappedInternal` patches, along the normal or a direction. The entry
is kept as written; set the patch up in the [[help::patch_editor::WINDOW|patch editor]] if
OpenFOAM 14 should use it.

## mapped_internal_offset_missing
tip: A mappedInternal patch has no distance or offset

`mappedInternal` takes values from the cells at an offset from its faces, so it needs
`distance` or `offset`. Give one in the [[help::patch_editor::WINDOW|patch editor]]; the
normals point out of the mesh, so a distance into the mesh is negative.

## extruded_region_missing
tip: A mappedExtrudedWall patch doesn't say which side is extruded

`mappedExtrudedWall` needs `isExtrudedRegion yes` or `no`. Set it in the
[[help::patch_editor::WINDOW|patch editor]].

## foreign_type
tip: A patch has a type OpenFOAM 14 doesn't have

The type comes from another OpenFOAM version; the message says what OpenFOAM 14 uses
instead. The patch is kept as written, so the file stays as it was, but OpenFOAM 14 won't
run with it. Give the patch the type the message suggests in the
[[help::patch_editor::WINDOW|patch editor]].

## type_made_after_blockmesh
tip: A patch has a type that a utility creates after blockMesh

Some patch types are made by a utility after blockMesh, not by blockMesh itself; the message
names the utility. blockMesh can't build them from a blockMeshDict. Give the patch a plain
type (`patch` or `wall`) and let the utility turn it into the coupled one, for example with
a [[help::couples::WINDOW|non-conformal couple]].

## old_cyclic_odd
tip: An old-style cyclic patch has an odd number of faces

Older files wrote both sides of a cyclic as one patch, half of its faces each. With an odd
number of faces there are no two halves, so the patch was read as a plain `patch`. Split it
into two patches yourself and couple them in the [[help::patch_editor::WINDOW|patch
editor]].

## old_cyclic_split
tip: An old-style cyclic patch was split into its two halves

OpenFOAM 14's blockMesh refuses a cyclic written as one patch, so it was split: the first
half of its faces became one patch and the second half the other, coupled as a cyclic pair.
Check that the halves are the two sides you meant.

## step_skipped
tip: A step of reading the dictionary failed and was skipped

The rest of the dictionary was read, but what this step reads is missing; the message names
the step and the reason. Fix the part of the file it names in a text editor and open it
again.

## entry_kept
tip: An entry gui4blockMesh doesn't model is kept as it is

gui4blockMesh can't edit this entry, but it isn't lost: the export writes it back unchanged.

## beside_unreadable
tip: A file beside the dictionary could not be read

The message names the file and the reason. Whatever it holds is not shown. Check the file,
for example its permissions, or remove it if it isn't needed.

## comment_point_missing
tip: A gui4blockMesh comment names a point that doesn't exist

gui4blockMesh keeps its own data, such as relations, in comments. This one names a point the
dictionary no longer has, for example because the file was edited by hand, so it was skipped.
Nothing else is affected.

## exclusive_keywords
tip: Keywords that exclude each other are both given

Only one of the keywords may be given, as with `convertToMeters`, `scale` and `units`. The
one named in the message was used. Remove the others from the file.

## no_vertices
tip: The dictionary has no vertices

Every block is built from points listed under `vertices`. Without them nothing can be read
as a mesh. Check that this is a blockMeshDict.

## edge_point_missing
tip: An edge names a point that doesn't exist

The edge was skipped, so that edge stays straight. Check the point numbers in the `edges`
list: they count from 0.

## block_point_missing
tip: A block names a point that doesn't exist

The block was skipped. Check its point numbers: they count from 0, and must be below the
number of points in `vertices`.

## face_point_missing
tip: A faces entry names a point that doesn't exist

The entry was skipped. Check its point numbers in the `faces` list.

## face_degenerate
tip: A faces entry has too few distinct points

A face needs at least three different points; this one doesn't have them, so it was
skipped.

## patches_converted
tip: The older `patches` list was read as `boundary`

OpenFOAM 14 calls `patches` deprecated. The patches were read as usual, and the export writes
them in the current `boundary` form. Nothing needs doing.

## patch_face_missing
tip: A face of a patch names a point or block that doesn't exist

The face was skipped, so it goes to the [[help::glossary::DEFAULT_PATCH|default patch]].
Assign it again with [[help::command::mesh::ASSIGN_PATCH]].

## patch_face_unmatched
tip: A face of a patch matches no face of a block

A patch can only list faces of blocks. These four points are no block face, so the face was
skipped. Assign the block face you meant with [[help::command::mesh::ASSIGN_PATCH]].

## patch_collapsed_faces
tip: A patch lists faces that collapse to a line or point

On a wedge, the faces along the axis collapse. They are kept and written back as they are;
blockMesh handles them.

## patch_entries_kept
tip: A patch has entries gui4blockMesh doesn't model

They aren't lost: the export writes them back unchanged.

## couples_read_kept
tip: Some non-conformal couples are kept as written

Couples between mesh regions, or with patch fields, can't be edited in the
[[help::couples::WINDOW|Non-conformal couples window]]. They are kept and written back as
they are.

## couples_dict_unreadable
tip: The non-conformal couples dictionary could not be read

Its couples are not shown, and an export would replace the file with the couples
gui4blockMesh knows, possibly none. Fix the file before exporting, or set the couples up
again in the [[help::couples::WINDOW|Non-conformal couples window]].

## not_a_list
tip: An entry that should be a list isn't one

Entries such as `vertices`, `blocks` and `edges` are lists in round brackets. This one isn't,
so it was skipped. Check its brackets in a text editor.

## point_unreadable
tip: A point is not written as three numbers

A point is written `(x y z)`. This one couldn't be read, so it was put at the origin, and the
blocks using it are wrong until it is fixed. Type its position in the tool dialog with the
point selected, or correct the file.

## block_shape_unsupported
tip: A block has a shape other than hex

blockMesh blocks are hexahedra, written `hex`. The entry was skipped.

## plain_density
tip: A block gives its cell counts in the older plain form

Older files wrote the cell counts as three plain numbers. They were read as usual, and the
export writes them in brackets, `(nx ny nz)`. Nothing needs doing.

## count_decimal
tip: A cell count is a decimal number

blockMesh takes only whole numbers as cell counts. In `#calc`, a result is decimal as soon as
one number in it has a decimal point: with `n 3.0;`, `$n*2` is the decimal 6. The count was
rounded, and an export writes it as a whole number.

## block_unreadable
tip: A block entry could not be read

Its corners, cell counts or grading are malformed, so the block was skipped. Check the entry
in a text editor: `hex (8 point numbers)`, an optional region name, `(nx ny nz)`, then the
grading.

## edge_ends_invalid
tip: An edge has no valid end points

The edge was skipped, so that edge stays straight.

## edge_type_unsupported
tip: An edge has a type gui4blockMesh doesn't support

gui4blockMesh reads `arc`, `spline`, `polyLine`, `BSpline`, `project` and `projectCurve`.
The edge was skipped, so it stays straight.

## edge_malformed
tip: An edge entry is malformed

The edge was skipped, so it stays straight. Check the entry in a text editor.

## face_entry_malformed
tip: A faces entry is malformed or of an unsupported kind

The entry was skipped. Check it in a text editor.

## faces_incomplete
tip: The faces list ends in an incomplete entry

The last entry was skipped. Check the end of the `faces` list for a missing bracket.

## patch_faces_unreadable
tip: A patch has no readable faces list

The patch was read without faces, so its faces go to the
[[help::glossary::DEFAULT_PATCH|default patch]]. Assign them again with
[[help::command::mesh::ASSIGN_PATCH]].

## patch_face_malformed
tip: A face of a patch is malformed

The face was skipped and goes to the default patch. Check the patch's `faces` list in a text
editor.

## boundary_entry_malformed
tip: An entry of boundary is not written as name {{ … }}

Each patch in `boundary` is a name followed by a dictionary in braces. This entry was
skipped.

## legacy_patch_malformed
tip: An entry of the older patches list is malformed

The entry was skipped. In the older form each patch is its type, its name and its faces.

## geometry_nested
tip: A geometry entry holds dictionaries of its own

Only its plain `key value;` entries are kept; the nested ones are lost when the file is
exported. Check the geometry entry before exporting.

## geometry_kept
tip: A geometry entry is kept as written

gui4blockMesh doesn't model this kind of surface, but it keeps the entry and writes it back
unchanged, so projections onto it still work in blockMesh.

## geometry_kept_unshown
tip: A geometry entry is kept but can't be shown

gui4blockMesh can't draw this kind of surface, so what is projected onto it is drawn without
the projection. The entry is written back unchanged, and blockMesh still projects onto it.

## parametric_evaluated
tip: Variables and calculations in the file were worked out

gui4blockMesh works on numbers, so `$variables`, `#calc`, `#include` and the like were
evaluated when the file was read. An export writes the results as plain numbers; the file
that is replaced is kept as a backup with its variables.

## parametric_evaluated_listed
tip: Variables and calculations were worked out, and some are not written back

As with other variables, the export writes plain numbers. The variables named in the
message won't be in the exported file at all. Keep the backup if you still need them.

## parametric_evaluated_listed_more
tip: Variables and calculations were worked out, and some are not written back

As with other variables, the export writes plain numbers, and the variables named in the
message won't be in the exported file. Keep the backup if you still need them.

## eval_evaluated
tip: The file uses `#eval`, which OpenFOAM 14 can't read

`#eval` and its `${{{{ }}}}` shorthand come from the openfoam.com releases, and OpenFOAM 14 stops
on them. gui4blockMesh evaluated them, so an export writes plain numbers that OpenFOAM 14 can
read.

## crossed_faces_entry
tip: A faces entry lists a block face's corners in a crossed order

The corners don't run round the face. The face was found by its points and is written in
the block's order, which blockMesh treats the same. Nothing needs doing.

## crossed_patch_face
tip: A face of a patch lists its corners in a crossed order

The face was found by its points and is written in the block's order, which blockMesh treats
the same. Nothing needs doing.

## esi_transform_none
tip: A coupled patch uses ESI OpenFOAM's transform syntax; read as none

OpenFOAM 14 (Foundation) knows the transforms none, rotational and translational. The patch
was read as none. Check the transform in the [[help::patch_editor::WINDOW|patch editor]].

## esi_transform_automatic
tip: A coupled patch uses ESI OpenFOAM's transform syntax; read as automatic

OpenFOAM 14 (Foundation) knows the transforms none, rotational and translational. The patch
was read as automatic, which OpenFOAM works out from the faces. Check the transform in the
[[help::patch_editor::WINDOW|patch editor]].

## edge_repeated
tip: Two curved edges between the same points

Between two points there can be one edge: blockMesh stops at the second curved edge with
"is a duplicate of curved edge", and a block could follow only one of them anyway. The
first was kept, and the file written from here has only it. Where both curves are needed, as
on the two sides of an aerofoil, put a point on one of them, so that they no longer share
both ends.
