# Create report explanations

## face_corner_count
tip: The edges don't run round three or four corners

A face has three or four corners. Pick edges that form one loop of three or four, or an
open chain that one more edge closes.

## edges_not_one_face
tip: The picked edges branch or fall apart

They don't form one loop or chain, so there is no single face to make. Pick only the edges
of one face.

## on_a_line
tip: The points lie on one line

Points on a line enclose no area, so they make no face. Pick points that span a face.

## edge_without_length
tip: The edge has no length

Its two ends lie in the same place, so a square on it would have no size. Move one end, or
merge the two points.

## create_block_mixed_pick
tip: Create block works from points or from faces, not both

Select only the eight corners, or only the faces.

## create_face_mixed_pick
tip: Create face works from points or from edges, not both

Select only the corners, or only the edges.

## shared_faces_left_out
tip: Faces two blocks share were left out of the extrusion

A face between two blocks has no outside to grow into. The other faces were extruded.

## closed_automatically
tip: Faces or blocks were made by themselves

Joining automatically is on: an edge that closes a loop made its face, and a face that
closes a shell made its block. Switch it off with
[[help::command::create::JOIN_AUTOMATICALLY]], or undo to take them back.
