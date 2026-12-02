# Merge points

Help of the Merge points window.

## window
title: Merge points
tip: Join the selected points into one, or every pair closer than a tolerance

Merge points joins the selected [[help::glossary::POINT|points]]. Open it with
[[help::command::mesh::MERGE_POINTS]].

Merge them all into one: one of them, which stays where it is; a new point in their middle;
or a point at a position you type. Or merge only the pairs closer than a tolerance, among
the selected points; where two merge, the one with the lower number stays.

The lines, faces and blocks of the merged points move over to the point that stays, and any
that then duplicate one already there are removed. A merge that would collapse a block
further than a wedge is refused. Apply makes it a single step to undo.

Points dropped exactly onto another, as a snap does, merge by themselves while "merge
coincident points" is on in the preferences.
