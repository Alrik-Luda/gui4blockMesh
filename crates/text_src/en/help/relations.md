# Relations

Tips, hints and documentation of the relations.

## anchor_points
tip: No relation moves an anchored point; only you do.
hint: Points you type in or snap to something are anchored by themselves. Release anchors frees the picked points again.

## freedom
title: Degrees of freedom
tip: Free directions the related points and arc points can still move in without breaking a relation or lock. Fully defined takes a chain of relations back to a lock or an anchored point.

## over_defined
tip: It says nothing the relations and locks above it do not already say; remove it or one of them.

## followers_free
title: How free the followers are
tip: How free its followers still are

## swap
tip: Turn the roles round: the first follower stays, the reference follows
hint: If the relation was not met, the new followers move to meet it; if they can't, nothing changes.

## flip_tangent_smooth
tip: Now smooth: the curve carries on through the point. Flip: it turns back there (a cusp)

## flip_tangent_cusp
tip: Now a cusp: both edges leave the point the same way. Flip: smooth through it

## flip_start_to_start
tip: Now start pairs with start. Flip: start pairs with end

## flip_start_to_end
tip: Now start pairs with end. Flip: start pairs with start

## mark_anchored
tip: Anchored: no relation moves this point


## dimension_value
tip: Double-click to type a new value: the model moves to it

## mark_relation
tip: {relation}

## mark_relation_stays
tip: {relation}: it stays

## mark_relation_follows
tip: {relation}: it follows

## mark_relation_follows_freedom
tip: {relation}: it follows, {freedom}

## mark_lock
tip: Locked {element}: {axes}

## mark_lock_in_place
tip: Locked {element}: in place

## window
title: Relations and locks
tip: The relations between points and edges, and what is locked in place
needs: Picks that fit the relation, as its button says when the pointer rests on it, and
  that can meet it together with the relations and locks there are. The step needs all of
  its elements whole: it is not carried out if one is gone or was cut earlier. Points can be
  anchored and released one by one.

The Relations and locks window keeps the shape of the mesh as you edit, like the
constraints of a CAD sketch. Open it with [[help::command::mesh::RELATIONS]].

**Adding.** Pick points, edges or faces, then click a button under "Add for the picks". The
buttons are sorted by what they act on (points, edges, arcs, faces), and each is greyed out
until the picks fit it; rest the pointer on it to see its full name and what it takes. A row
such as "Symmetry: XY XZ YZ Edge" is one type of relation, with a button for each thing it
can be about. Each relation shows the badge it puts on its edges in the view: in front of a
row whose buttons share one badge, inside the button where each has its own, and in front of
every relation in the list. The first element you pick is the [[help::glossary::RELATION|reference]], which
stays; the others follow it. A fixed length or radius starts at the edge's own and can be
changed in the list. Adding is refused when it contradicts the relations already there. The
right-click menu on an edge offers the same buttons.

**Dimensions.** Dimensions drive the geometry: the value is kept, and a new value moves the
model to it. "Dimension: in space" keeps two points a distance apart; "Dimension: X, Y, Z"
keeps the second point that far along the axis from the first (it has a sign: −20 mm puts it
on the other side). "Angle" keeps two edges at an angle, in degrees: at the corner they share,
read from the corner along each edge, else between their directions. Each starts at what the
model measures and is set in the list or in the view, where each is drawn with its value (a
dashed line between the points, an arc at the corner): double-click the value, type the new
one and confirm it; clicking elsewhere leaves it as it was. The first point or edge stays,
the other follows.

**In a plane, or parallel to it.** "Parallel to plane" holds an edge's two ends level, so the
edge lies parallel to the plane; an arc's or spline's points stay free to move. "In plane",
for arcs and splines, lays the whole curve flat: its ends and all its points.

**Faces.** Pick two faces that share an edge; the first stays. "Tangent: Face" makes the
second run on smoothly from the first: at each end of the shared edge, the second face's side
edge is made tangent to the first face's. "Collinear: Face" does the same for straight side
edges, which go on along the line of the first face's. Each adds two edge relations, which
the list shows and you can remove one by one. The second face's two side edges must be alike
(both straight or both curved); otherwise use the edge relations. blockMesh fills a face from
its edges, so the faces are tangent exactly at the corners of the shared edge and close to
it between.

**Ratios and areas.** "Length: Ratio" keeps the second edge's length a multiple of the
first's (straight edges and arcs; arcs by their length along the curve), and with more
edges each follows the first. "Area: Fixed" holds one face's area, "Area: Equal" gives the
other faces the first face's area, and "Area: Ratio" keeps the second face's area a
multiple of the first's. Pick faces only; the first stays. A ratio starts at what the model
measures and is set in the list. The area is the one blockMesh meshes: the surface spanned
between the face's edges, curved edges and all. Only the area is held, so the sides are
free to follow; but a face is never reshaped past the relation's limits (at first a 100:1
aspect ratio, a 10° corner). The dialog of its step in the step tree changes them; the Editing
page of the [[help::preferences::WINDOW|Preferences]] has those a new relation starts with.
An edit that would need more is refused with the face and the limit named, and can break
the area relation like any other conflict.

**Locking.** Under "Lock the picks", tick the axes whose coordinates the picked elements
keep, and for edges, faces and blocks the axes they may still turn about, then click "Lock as
ticked" at the end of that row. A box left empty is locked, so with no "turns about" box ticked
the elements don't turn at all. [[help::command::mesh::LOCK]] locks in every direction at once, and
[[help::command::mesh::UNLOCK]] takes the locks away. A [[help::glossary::LOCK|lock]] holds
against your own edits too, and never breaks: moving only what is locked makes no step.

**Anchoring.** An [[help::glossary::ANCHOR|anchored]] point is one no relation moves, though
you still can. "Anchor points" anchors the picked points, and "Release anchors" frees them.
Points you type or snap into place are anchored as you place them, also with `Enter` on a
coordinate a point has already, as long as the Editing page of the
[[help::preferences::WINDOW|Preferences]] says so, which it does at first.

**The list** shows every relation and lock, whether it is met, and how free its followers
still are ([[help::glossary::DEGREES_OF_FREEDOM|degrees of freedom]]). Select picks its
elements, Solve makes an unmet one hold again, Swap turns its roles round, and Flip chooses
the other way of a tangent or pairing. A relation marked over-defined says nothing the
others don't already say.

Every edit keeps the relations true. When an edit can't, it is refused with the reason,
unless the preference "Edits that conflict with relations" says to break the relations in
the way; each broken one is named. In the view, each relation shows a small badge on its
edges, with a red rim while it is not met.
[[help::command::display::RELATION_MARKS]] hides them.

Relations are not part of OpenFOAM: they are written into the blockMeshDict as comments,
and come back when you open it again.

## named_kind_takes
tip: {name}. Takes {picks}.

## face_tangent
tip: Face tangent: the second face runs on smoothly from the first, which stays. At each end of the edge they share, the second face's side edge is made tangent to the first face's. Takes two faces that share an edge; the second face's side edges must both be curved, or the first face's curved where the second's are straight.

## face_collinear
tip: Face collinear: the second face runs on flat from the first, which stays. At each end of the edge they share, the second face's straight side edge goes on along the line of the first face's. Takes two faces that share an edge, with straight side edges on both.
