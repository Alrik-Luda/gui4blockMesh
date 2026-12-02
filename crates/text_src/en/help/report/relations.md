# Relation report explanations

## refused
tip: An edit was refused because it would break a relation

Every edit keeps the [[help::glossary::RELATION|relations]] true. This one couldn't, so
nothing changed; the reason names the relation in the way. Edit the other element of the
relation, remove or change the relation in the
[[help::relations::WINDOW|Relations and locks window]], or let edits break relations: see the
next explanation.

## refused_setting_hint
tip: An edit was refused; the preferences can let a held key break relations

Nothing changed, because the edit would break a relation. On the Editing page of the
[[help::preferences::WINDOW|Preferences]], "Edits that conflict with relations" can be set so
that holding Alt breaks the relations in the way instead.

## refused_alt_hint
tip: An edit was refused; hold Alt to break the relations in the way

Nothing changed. Do the edit again while holding Alt: the relations in the way are then
broken and named, and the edit is made.

## stops_edit
tip: A relation stops this edit

The named relations would have to break for the edit to happen, so it was not made. See the
[[help::relations::WINDOW|Relations and locks window]] to change or remove them.

## stopped_where_allowed
tip: A drag stopped where the relations allow

The selection moved as far as it could without breaking a relation, and stopped there. Drag
another element, or change the relation that holds it.

## broke_to_edit
tip: Relations were broken to make an edit

The edit could not keep them, and the preferences say to break relations in that case. The
broken relations are named and removed. Undo brings them back with the edit undone.

## removed_no_longer_fit
tip: Relations were removed because their elements changed

A relation needs elements of a certain kind, such as straight edges or arcs. After the
edit, these no longer were, so the relations were removed. Undo brings them back.

## points_kept_place
tip: Locked points kept their place

The edit would have moved [[help::glossary::LOCK|locked]] points, so their locked coordinates
were put back. Unlock them with [[help::command::mesh::UNLOCK]] if they should move.

## swapped_roles
tip: A new relation was added the other way round: the element that can't move stays

When a relation is added, the element picked first normally stays and the others follow.
Here a follower was locked or anchored, or the relation could not be met that way round, so
the roles were swapped when it was added: the element that can't move stays, and the first
pick follows. Swap in the [[help::relations::WINDOW|Relations and locks window]] turns them
round again where that works.

## corners_moved
tip: Relations moved block corners

To keep the [[help::glossary::RELATION|relations]] true, the corners named were moved along
with your edit. Undo takes it all back in one step.

## kind_takes_pick_first
tip: A relation needs other picks first

Each kind of relation takes certain elements, such as two straight edges or an arc and a
point; the message says which. Pick those, then add the relation.
