# Extrude dialog

Tips and documentation of the Extrude dialog.

## depth
tip: How far the new blocks reach out of the faces; a new depth moves their outer faces

## cells_along
tip: Cells of the new blocks along the extrusion; every block sharing that direction follows

## window
title: Extrude
tip: The depth of the blocks just extruded and their cells along it

After [[help::command::create::EXTRUDE]], the step's dialog shows the new
[[help::glossary::BLOCK|blocks]]' depth and their [[help::glossary::CELL_COUNT|cells]] along
the extrusion. It opens again with a click on the step in the
[[help::step_tree::WINDOW|step tree]]. A value applies as soon as you leave its field, as a
change of the step: a new depth moves the outer faces along the extrusion, a new count goes on
through every block that shares that direction, and all later steps follow. The new outer
faces are picked, so a transform tool can move them as well.
