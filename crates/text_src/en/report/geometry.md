# Geometry

Reading the surfaces of geometry entries.

## no_extension
a file without an extension is not read (STL and OBJ are)

## format_not_read
`.{extension}` files are not read yet (STL and OBJ are)

## at_line
line {line}: {problem}

## obj_point_coordinates
a point needs three coordinates

## obj_not_face_corner
`{token}` is not a face corner

## obj_no_point
there is no point {number}

## obj_no_point_of
there is no point {corner}: the file has {n_points}

## stl_too_short
a binary STL starts with {n_prefix_bytes} bytes of header and triangle count; the file has
{n_bytes}

## stl_count_mismatch
the header gives {n_triangles} triangles, the file holds {n_held}

## stl_no_triangles
the file has no triangles

## stl_extra_bytes
{n_extra} bytes after the last of the {n_triangles} triangles were left unread.

## stl_corner_not_finite
triangle {triangle} has a corner that is not a finite number

## stl_vertex_coordinates
a vertex needs three coordinates

## stl_facet_too_many
a facet has more than three vertices

## stl_facet_vertices
a facet has {n} vertices instead of three

## stl_ends_in_facet
the file ends inside a facet

## stl_no_facets
the file has no facets

## box_corners_not_finite
its corners are not finite numbers

## box_min_above_max
its `min` {min} lies above its `max` {max} in some direction

## radius_not_positive
its radius {radius} is not a positive number

## cylinder_points_same
its `point1` and `point2` are the same point

## plane_normal_zero
its normal has zero length

## not_a_coordinate
`{token}` is not a coordinate

## obj_only_lines
the file has lines but no faces: it describes a curve, not a surface

## obj_no_faces
the file has no faces

## obj_relative_corners
The file counts some face corners back from the last point (negative numbers), which
OpenFOAM 14 does not read.

## stl_binary_solid_header
The file is a binary STL whose header starts with `solid`: OpenFOAM 14 takes such a file for
ASCII and fails on it. Change the header, or save it as ASCII.

## keyword_missing
its `{keyword}` is missing

## keyword_not_number
its `{keyword}` `{written}` is not a number

## keyword_not_vector
its `{keyword}` `{written}` is not three numbers in brackets

## box_not_two_points
its `box` `{written}` is not two points in brackets

## box_and_min_max
it has both `box` and `min`/`max`; OpenFOAM 14 takes one of them

## box_missing
it has neither `box` nor `min` and `max`

## plane_values_missing
its `{form}` values are missing, both in the entry and in a `{form}Dict` sub-dictionary

## plane_type_unknown
its `planeType` `{other}` is not one of planeEquation, embeddedPoints and pointAndNormal

## plane_form_unclear
it needs `planeType`, or the keywords of exactly one form: `point` and `normal`; `point1`,
`point2` and `point3`; or `a`, `b`, `c` and `d`

## file_empty
its `file` is empty

## scale_and_units
it has both `scale` and `units`; OpenFOAM 14 takes one of them

## units_unknown
its `units` `{written}` is not a known length

## scale_not_positive
its scale {scale} is not a positive number

## not_added
Not added: {problem}.

## not_added_copy_failed
Not added: {file} could not be copied: {error}.

## not_surface_file
{file} is not a STEP, STL or OBJ file

## file_name_taken
a different {file_name} is already in {folder}; rename one of them

## geometry_unreadable
Reading the geometry failed; no surface is shown.

## geometry_added
Geometry `{name}` added.

## file_copied
{file} was copied to {copy}.

## read
Geometry: {n_shown} of {entries} shown.

## read_triangles
Geometry: {n_shown} of {entries} shown, {triangles} read from the case.

## read_problems
Geometry: {n_shown} of {entries} shown; {problems} in the reports.

## read_triangles_problems
Geometry: {n_shown} of {entries} shown, {triangles} read from the case; {problems} in the
reports.

## not_shown
Geometry `{name}` is not shown: {problem}.

## no_file_chosen
no file was chosen

## found_elsewhere
Geometry `{name}`: {file} is in {folder}, but OpenFOAM 14 looks for {expected} (it reads
constant/triSurface only while the case has no constant/geometry folder), so blockMesh will
not find it. It is shown here anyway.

## file_missing
{path} does not exist; blockMesh stops when it cannot find it

## not_in_case
the dictionary is not in a case folder, so {file} cannot be looked up (a case keeps it in
constant/geometry)

## file_unreadable
{file} could not be read: {error}

## file_note
Geometry `{name}`, {file}: {note}

## file_read
Geometry `{name}`: read {file} ({format}, {triangles}) from {folder}.

## step_not_step
it does not start like a STEP file (`ISO-10303-21`)

## step_empty
it holds no entities

## step_no_solid
it holds no solids or surfaces, only curves, points or a drawing

## step_nothing_converted
none of the faces in {file} could be converted

## nothing_read
{file} could not be read

## name_taken
There is a geometry `{name}` already.

## faces_missing
{faces} could not be converted; there is a hole in their place.

## file_converted
{file} was converted to {copy}.
