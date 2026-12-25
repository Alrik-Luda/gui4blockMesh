# Step tree

Tips and documentation of the step tree and of the dialog of a step.

## window
title: Steps
tip: The steps the mesh was made with, and which builds on which

Every step has a row, the oldest on top. A line leads from a step to those that use what it
made; a step that uses nothing starts a branch of its own. Rest the pointer on a step to see
what it does, and click it to open it with its values. A full dot is a step that is carried
out, an empty one a step that is not.

Right-click a step to suppress it: it is not carried out, and neither are the steps that
cannot do without what it made. All others stay: where a step does the same to several elements,
one that is left is enough. What each tool needs is said with it in this Help. Unsuppress it, and they come back by
themselves. Hide takes what a step made out of the view only; it stays in the mesh, but
cannot be picked.

*Tree* and *List* at the top show the same steps in two ways: with the lines, or one below the
other with what each one does beside its name.

What was in the file when you opened it stands first: a step for every vertex, block, curved
edge, patch and relation, folded away by kind, with the numbers the dictionary gives them. Click
a kind to unfold it. You can change and suppress these steps like your own: suppress a block to
see the mesh without it, or type another place for a vertex.

Moving, turning or scaling the same elements again goes on with the same step, until another
step uses them: a point moved four times to where it belongs is one move, and the tool's
fields show the total. A click on such a
step takes its tool up again. A deletion is a step as well, so suppressing it brings back what
it took.

Pattern, Revolve, Subdivide, Split, Join and Merge are set up in their own windows; once
applied, their values are in the step. If an earlier step cuts up what a later one was given,
the later one works on all the pieces; if it joins or merges it, on what became of it.

The shape of an edge, [[help::glossary::CELL_COUNT|cells]] and gradings, and the length of a
block are steps too. Setting the same thing on the same element again goes on with the same
step. A shape goes along if an earlier step moves, turns or stretches its edge. If an earlier
step cuts the edge or the block, a straight or projected shape goes to all pieces; curves,
cells, gradings and lengths are not carried out, as they were meant for the whole.

Patches, regions, references and templates are steps as well. A reference plane or axis follows
the elements it was made from, and what was snapped to it or patterned about it follows it. If
you change the name of a patch or a reference in its step, the later steps go on with the new
name. A template can be given other sizes; what was built on it stays.

Relations, locks, anchors and non-conformal couples are steps too. A relation goes on acting on
the steps after it: suppress it, and they stay, but what followed it no longer moves along. Its
value, its roles and the way it holds can be changed in its step. If an edit ends a relation,
because it no longer fits or because you have relations in the way broken, a step "Remove
relation" stands before the edit; suppress both to have it back. What is deleted takes its
relations along without a step of its own.

[[help::variables::WINDOW|Variables]] are no steps: there is one table for the whole mesh. A new
value carries all steps out again, and a new name goes into every step that uses it. A variable
that a step uses, even a suppressed one, cannot be removed. A step that cannot be done with the
new value is not carried out until another value fits.

An export keeps the steps in the dictionary as comments, so they are there again when the
file is opened, suppressed ones too. If the file was changed outside the program meanwhile,
the steps follow it as far as they can: moved points become a step "Changed outside" at the
end, what was added becomes steps that create it, other cells, gradings, edge shapes, patches,
regions, relations, locks and couples become steps that set them, and steps whose elements are
gone are suppressed.

## opened_file
tip: What was in the file when it was opened: units, variables, geometry and references, and its elements as steps below; click to show or fold them

## step
title: The dialog of a step
tip: The values of this step; a new one carries it and the steps after it out again

A value applies as soon as you leave its field, each as a step of its own to undo; the shape of
an edge, a grading, a couple and a patch's name, type and groups wait for Apply. Points
marked *picked* belong to an earlier step: change them there. Coordinates and
[[help::glossary::CELL_COUNT|cells]] take [[help::variables::WINDOW|variables]] and
expressions and follow them.

A move goes *by* a distance or *to* a place along each axis; a point snapped onto another one
goes *onto* it, wherever that is by then. A turn or a scale works about the middle of the
picks, wherever that is by then, or about the pivot you placed; placed on a point, the pivot
follows that point.

## by_or_to
tip: Whether the points go by this distance or to this place; to change it leaves them where they are

## anchored
tip: Relations leave these points where they are, as with every point that was typed or snapped

## opened_kind
tip: Elements the opened file held, a step each; click to show or fold them

## as_tree
tip: The steps with lines from each one to those that use what it made

## as_list
tip: The steps in their order, with what each one does
