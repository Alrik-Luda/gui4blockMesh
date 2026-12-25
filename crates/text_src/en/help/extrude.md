# Extrude dialog

Tips and documentation of the Extrude dialog.

## depth
tip: How far the new blocks reach out of the faces; a new depth moves their outer faces

## cells_along
tip: Cells of the new blocks along the extrusion; every block sharing that direction follows

## window
title: Extrude
tip: The depth of the blocks just extruded and their cells along it

Right after [[help::command::create::EXTRUDE]], the Extrude dialog shows the new
[[help::glossary::BLOCK|blocks]]' depth and their [[help::glossary::CELL_COUNT|cells]] along
the extrusion. A value applies as soon as you leave its field (or let go of a drag), each as
a step of its own to undo: a new depth moves the outer faces along the extrusion, a new
count goes on through every block that shares that direction. The dialog stays while the new
outer faces stay picked, so a transform tool can move them as well, and closes when you pick
something else, when an undo takes the extrusion back, or with its close button.
