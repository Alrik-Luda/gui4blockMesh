# Import

Findings made while reading a dictionary.

## older_transform_keyword
Patch `{patch}` uses the older keyword `transform`; OpenFOAM 14 reads it and the export
writes `transformType`.

## rotation_unreadable
Patch `{patch}` is rotational but lacks a readable `rotationAxis` or `rotationCentre`;
OpenFOAM 14 needs both. It was read as automatic.

## older_separation_keyword
Patch `{patch}` uses the older keyword `separationVector`; OpenFOAM 14 reads it and the
export writes `separation`.

## unknown_transform
Patch `{patch}` has the unknown transform `{other}`; OpenFOAM 14 knows none, rotational and
translational. It was read as automatic.

## older_mapping_keywords
Patch `{patch}` uses the older {keywords}; OpenFOAM 14 reads them and the export writes the
current keywords.

## esi_sample_mode
Patch `{patch}` has `sampleMode {mode}` (ESI OpenFOAM); OpenFOAM 14 reads it as `method`,
which takes matching, nearest, intersection or inverseDistance. It is kept as written.

## esi_offset_mode
Patch `{patch}` has `offsetMode {mode}` (ESI OpenFOAM); OpenFOAM 14 offsets only
mappedInternal patches, with normal or direction. It is kept as written.

## mapped_internal_offset_missing
Patch `{patch}` (mappedInternal) needs either `distance` or `offset` (or `offsetMode` to say
which); it is kept as written.

## extruded_region_missing
Patch `{patch}` (mappedExtrudedWall) needs `isExtrudedRegion yes` or `no`; it is kept as
written.

## foreign_type
Patch `{patch}` has type `{type_word}`, which OpenFOAM 14 (Foundation) does not have:
{instead}. It is kept as written.

## type_made_after_blockmesh
Patch `{patch}` has type `{type_word}`, which {utility} creates after blockMesh; blockMesh
cannot build it from a blockMeshDict. It is kept as written.

## old_cyclic_odd
The old-style cyclic `{name}` has an odd number of faces and cannot be split into two
halves; it was read as type patch.

## old_cyclic_split
The old-style cyclic `{name}` (OpenFOAM 14's blockMesh refuses it) was split into
`{first_half}` and `{second_half}`, the first and second half of its faces.

## step_skipped
{label} was skipped: {error}.

## entry_kept
Entry `{keyword}` is not modelled by gui4blockMesh; it is kept and written back unchanged.

## relations_read
{relations} and {locks} were read from gui4blockMesh comments.

## beside_unreadable
`{name}` beside the dictionary could not be read: {reason}.

## comment_point_missing
`{line}` names a point that does not exist, or cannot be read; it was skipped.

## loose_geometry_read
{loose_edges} and {loose_faces} that no block uses were read from gui4blockMesh comments.

## exclusive_keywords
{present} are mutually exclusive; `{used}` is used.

## no_vertices
The dictionary has no `vertices`.

## edge_point_missing
An edge refers to a point that does not exist; it was skipped.

## block_point_missing
Block {position} refers to a point that does not exist; it was skipped.

## face_point_missing
A `faces` entry refers to a point that does not exist; it was skipped.

## face_degenerate
A `faces` entry is degenerate; skipped.

## patches_converted
The deprecated `patches` list was converted to `boundary`.

## patch_face_missing
A face of patch `{patch}` refers to a point or block that does not exist; it was skipped.

## patch_face_unmatched
A face of patch `{patch}` matches no block face; it was skipped.

## patch_collapsed_faces
Patch `{patch}` lists {faces} collapsed to a line or point (as on a wedge axis), kept and
written back as they are.

## patch_entries_kept
Patch `{patch}` has entries gui4blockMesh does not model; they are kept and written back
unchanged.

## couples_read
`{file}` read with the dictionary: {couples}.

## couples_read_kept
`{file}` read with the dictionary: {couples}, and {kept} kept as written (between regions or
with patch fields).

## couples_dict_unreadable
`{file}` could not be read ({error}); it is left out and an export would replace it.

## not_a_list
`{entry}` is not a list and was skipped.

## point_unreadable
Point {point} is not `(x y z)`; it was placed at the origin, so the mesh will be wrong until
it is fixed.

## block_shape_unsupported
Block shape `{shape}` is not supported (only `hex`); the entry was skipped.

## plain_density
A block uses the deprecated plain `nx ny nz` density; it is written as `(nx ny nz)` on
export.

## count_decimal
Block {block} has a cell count that is a decimal number, which blockMesh refuses; it was
rounded to a whole number.

## block_unreadable
Block {block} could not be read (corners, cell counts or grading are malformed); it was
skipped.

## edge_ends_invalid
Edge `{keyword}` has no valid end points; skipped.

## edge_type_unsupported
Edge type `{keyword}` is not supported; skipped.

## edge_malformed
Edge `{keyword}` is malformed; skipped.

## face_entry_malformed
Face entry `{keyword}` is malformed or unsupported; skipped.

## faces_incomplete
The `faces` list ends in an incomplete entry; it was skipped.

## patch_faces_unreadable
Patch `{patch}` has no readable `faces` list.

## patch_face_malformed
A face of patch `{patch}` is malformed; skipped.

## boundary_entry_malformed
An entry of `boundary` is not `name {{ ... }}`; skipped.

## legacy_patch_malformed
An entry of the legacy `patches` list is malformed; skipped.

## geometry_nested
Geometry sub-dictionary `{keyword}` holds sub-dictionaries of its own; only its `key value;`
entries are kept.

## geometry_kept
Geometry `{keyword}` of type `{type_name}` is kept as written.

## geometry_kept_unshown
Geometry `{keyword}` of type `{type_name}` is kept as written and not shown; what is
projected onto it is drawn unprojected.

## parametric_evaluated
Parametric expressions ($variables, #calc, #include, ...) were evaluated on import; an
export writes their results as plain numbers, without the variables.

## parametric_evaluated_listed
Parametric expressions ($variables, #calc, #include, ...) were evaluated on import; an
export writes their results as plain numbers, without the variables. Not written back:
{variables} ({names}).

## parametric_evaluated_listed_more
Parametric expressions ($variables, #calc, #include, ...) were evaluated on import; an
export writes their results as plain numbers, without the variables. Not written back:
{variables} ({names} and {n_more} more).

## eval_evaluated
`#eval` and its shorthand `${{{{ }}}}` come from the openfoam.com releases; OpenFOAM 14
stops on them (for `#eval` with "Unknown functionEntry 'eval'"), so it cannot read this file
as it is. gui4blockMesh evaluated them, and an export writes plain numbers, which OpenFOAM
14 reads.

## crossed_faces_entry
A `faces` entry lists the corners of a block face in a crossed order; it is matched by its
points and written in the block's order, which blockMesh treats the same.

## crossed_patch_face
A face of patch `{patch}` lists the corners of a block face in a crossed order; it is
matched by its points and written in the block's order, which blockMesh treats the same.

## esi_transform_none
Patch `{patch}` has `{keyword} {esi}`, which is ESI OpenFOAM syntax; OpenFOAM 14
(Foundation) knows none, rotational and translational. It was read as none.

## esi_transform_automatic
Patch `{patch}` has `{keyword} {esi}`, which is ESI OpenFOAM syntax; OpenFOAM 14
(Foundation) knows none, rotational and translational. It was read as automatic.

## instead_non_conformal
non-conformal coupling replaces it: give both sides type patch (or wall) and couple them
with createNonConformalCouples after blockMesh

## instead_mapped
it is ESI OpenFOAM's name; OpenFOAM 14 has mapped (from another patch) and mappedInternal
(from the cells at an offset)

## instead_mapped_mixed
it is a boundary condition, not a patch type; use mapped or mappedWall as the patch type

## variables_read
count: n
one: Read {n} variable. It is written back at the top of the dictionary and used again where it gives a point's coordinate or a cell count; elsewhere its value is written.
other: Read {n} variables. They are written back at the top of the dictionary and used again where they give a point's coordinate or a cell count; elsewhere their values are written.

## edge_repeated
A second curved edge between points {first} and {second} was left out; blockMesh allows one
edge between two points and refuses the file otherwise. The first is kept.
