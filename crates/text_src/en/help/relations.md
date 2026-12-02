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

## kind_takes
tip: Takes {picks}.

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

The Relations and locks window keeps the shape of the mesh as you edit, like the
constraints of a CAD sketch. Open it with [[help::command::mesh::RELATIONS]].

**Adding.** Pick edges and points, then click a kind under "Add for the picks": along an
axis, parallel, perpendicular, collinear, equal length or radius, fixed length or radius,
concentric, coradial, tangent, midpoint, coincident, symmetric, and more. The kinds are
sorted by what they act on, and each is greyed out until the picks fit it; rest the pointer
on it to see what it takes. The first element you pick is the
[[help::glossary::RELATION|reference]], which stays; the others follow it. A fixed length or
radius starts at the edge's own and can be changed in the list. Adding is refused when it
contradicts the relations already there. The right-click menu on an edge offers the same
kinds.

**Locking.** Under "Lock the picks", tick the axes whose coordinates the picked elements
keep, and for edges, faces and blocks the axes they must not turn about, then click "Lock as
ticked". [[help::command::mesh::LOCK]] locks in every direction at once, and
[[help::command::mesh::UNLOCK]] takes the locks away. A [[help::glossary::LOCK|lock]] holds
against your own edits too, and never breaks.

**Anchoring.** An [[help::glossary::ANCHOR|anchored]] point is one no relation moves, though
you still can. "Anchor points" anchors the picked points, and "Release anchors" frees them.
Points you type or snap into place are anchored as you place them, as long as the Editing
page of the [[help::preferences::WINDOW|Preferences]] says so, which it does at first.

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
