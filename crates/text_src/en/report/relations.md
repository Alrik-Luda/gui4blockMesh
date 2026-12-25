# Relations

Notices and failure texts of relations, locks and anchors, and what each relation takes.

## edge_missing
edge {edge} does not exist

## named_twice
an element is named twice

## for_arcs
it is for arcs, and an edge is no arc

## for_curves
it is for arcs and splines, and an edge is straight or projected

## for_straight_and_arcs
it is for straight edges and arcs, not other curves

## cannot_mirror_arc
a straight edge cannot mirror an arc

## point_is_edge_end
the point is an end of the edge

## tangent_two_edges
tangent takes two edges

## edges_share_no_point
the edges do not share exactly one point

## projected_edge
a projected edge's way depends on its surface

## straight_tangent_collinear
two straight edges are tangent only when collinear

## value_not_positive
its value must be above 0

## for_straight
it is for straight edges, and an edge is curved

## kind_takes
{relation} takes {picks}

## takes_tangent_edges
two edges sharing a point, at least one of them curved

## takes_mirror_about_edge
two points or two edges, and the edge to mirror about

## takes_arcs_or_point
two or more arcs, or arcs and a point

## takes_two_points
two points

## takes_points_and_plane
one or more points and a reference plane

## plane_missing
reference plane {plane} does not exist

## takes_point_and_edge
a point and a straight edge or an arc

## takes_straight_edges
two or more straight edges

## takes_points_or_edges
two points or two edges

## takes_edges
two or more edges

## takes_one_straight_edge
one straight edge

## takes_arcs
two or more arcs

## takes_two_edges
two edges

## takes_one_edge
one edge

## takes_one_arc
one arc

## takes_one_curve
one arc or spline

## no_face_relation
the two faces must share one edge, the second face's side edges must be alike (both straight or both curved), and both pairs of side edges must call for the same relation

## stops_edit
count: n
one: {names} stops this edit.
other: {names} stop this edit.

## now_straight
{edge} is straight now

## points_kept_place
count: n
one: {n} point kept its place: it is locked.
other: {n} points kept their place: they are locked.

## removed_item
{relation} ({reason})

## removed_no_longer_fit
count: n
one: {n} relation was removed, as it no longer fits: {relations}.
other: {n} relations were removed, as they no longer fit: {relations}.

## broke_to_edit
Broke {relations} to make the edit: {names}.

## relation_exists
That relation is there already.

## holds_already
It holds already.

## pick_to_lock
Pick the points, edges, faces or blocks to lock first.

## refused
{step} was refused: {reason}

## refused_setting_hint
{step} was refused: {reason} (Preferences > Editing can let Alt break relations.)

## refused_alt_hint
{step} was refused: {reason} Hold Alt to break them.

## stopped_where_allowed
Stopped where the relations allow. {refusal}

## swapped_roles
{reference} cannot move to meet it, so it stays and {follower} follows.

## corner_moved_by
{corner} by {distance} {unit}

## corners_moved
count: n
one: The relations moved block corner {moves}.
other: The relations moved block corners {moves}.

## kind_takes_pick_first
{relation} takes {picks}: pick those first.

## added
Added the relation {relation}.

## locked_in_place
Locked in place: {elements}.

## locked
Locked: {elements}.

## unlocked
Unlocked: {elements}.

## anchored
Anchored: {points}.

## released
Released: {points}.

## nothing_to_anchor
Pick points that are not anchored yet first.

## nothing_to_release
Pick anchored points first.

## takes_straight_edges_or_arcs
two or more straight edges or arcs

## takes_one_face
one face

## takes_faces
two or more faces

## takes_two_faces
two faces

## face_not_closed
face {face} has fewer than three corners

## face_named_twice
a face is named twice

## face_projected
face {face} has an edge projected onto geometry, whose surface is known only after blockMesh has run

## face_too_stretched
face {face} would stretch to {ratio}:1, past the limit of {limit}:1

## face_too_pinched
face {face} would close to a corner of {angle}°, under the limit of {limit}°

## stops_edit_because
count: n
one: {names} stops this edit: {reasons}. The limits for how far an area relation may reshape a face are under Preferences > Editing.
other: {names} stop this edit: {reasons}. The limits for how far an area relation may reshape a face are under Preferences > Editing.
