# Pattern window

Tips, hints and documentation of the Pattern window.

## direction_handle
title: Handles in the view
tip: Or drag the round handle in the view; the square one turns the direction

## one_instance
tip: Each copy starts where the one before ends and shares its points
hint: The spacing is then the length of the selection along the direction, so the copies form one connected run.

## full_rotation
tip: All the way round: the copies (or segments) and the original share the circle evenly

## angle_between
tip: The turn from one copy (or segment) to the next; the angle to the last one follows

## angle_to_last
tip: The turn from the original to the last copy (or the end of the last segment); the angle between them follows

## adapt_copy
tip: The copies take the cell counts of the blocks they meet; every block sharing those directions follows

## adapt_existing
tip: The blocks already there take the copies' cell counts; every block sharing those directions follows

## thin_wall
tip: The copies keep their own points on these faces, so each side has its own face: a thin wall inside the domain, to be given a wall patch

## window
title: Pattern
tip: Mirror what is selected, or copy it along a direction or about an axis

Pattern copies what is selected: every selected point, and every line, face and block
whose points are all selected. Open it with [[help::command::mesh::MIRROR]],
[[help::command::mesh::LINEAR_PATTERN]] or [[help::command::mesh::POLAR_PATTERN]]; the
window can switch between the three.

**Mirror** reflects the selection across a plane, set by a point and a normal. "Remove the
original" moves the selection to the mirror side instead of copying it. **Linear** makes
copies along a direction, a given spacing apart or "one instance apart", so each copy
starts where the one before ends. **Polar** makes copies about an axis, sharing the circle evenly
with Full rotation on, or, with it off, at the angle between copies (or, linked to it, the
angle between the original and the last copy); the axis can also come from a picked edge, the line of a
straight edge or the axis of an arc, or from "pick" next to X, Y, Z and typed: the next click
in the view on an edge or a reference axis takes its axis. Planes and axes go through a point that you type, take
from the pivot, or drag by the round handle in the view; the square handle turns the
direction.

The copies keep the shapes of their edges, the cell counts, grading and
[[help::glossary::CELL_ZONE|region]] of their blocks, and the patches of their faces. Mirrored
blocks have their corners reordered so that they are not inside out. Points of a copy that
land on existing points are merged into them, so copies that touch form one connected mesh,
and a face that ends up between two blocks leaves its patch.

A face shared by two blocks needs the same cell counts on both sides. If a copy would meet
a block that was already there on a face whose counts differ, Apply changes nothing yet:
the window lists those faces (the copy's counts and the existing block's, along the face's
two directions) and offers three ways on. **Adapt the copies** gives the copies the
existing counts; **Adapt the existing blocks** gives the existing blocks the copies'
counts. Either way every block that shares that direction follows, so the mesh stays
consistent. **Don't join: thin wall** keeps the copies' own points on those faces, so each
side has a face of its own: a wall inside the domain, which you then give a wall patch.
Cancel goes back to the settings.

While the window is open, the view shows the copies as faint lines. Apply makes them a
single step to undo and selects them.

## pick_axis
tip: Click an edge or a reference axis in the view to take its axis: a straight edge's line, an arc's circle axis
