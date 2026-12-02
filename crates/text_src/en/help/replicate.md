# Replicate window

Tips, hints and documentation of the replicate window.

## direction_handle
title: Handles in the view
tip: Or drag the round handle in the view; the square one turns the direction

## one_instance
tip: Each copy starts where the one before ends and shares its points
hint: The spacing is then the length of the selection along the direction, so the copies form one connected run.

## full_circle
tip: The copies and the original share the circle evenly

## window
title: Replicate
tip: Mirror what is selected, or copy it along a direction or about an axis

Replicate copies what is selected: every selected point, and every line, face and block
whose points are all selected. Open it with [[help::command::mesh::MIRROR]],
[[help::command::mesh::LINEAR_PATTERN]] or [[help::command::mesh::POLAR_PATTERN]]; the
window can switch between the three.

**Mirror** reflects the selection across a plane, set by a point and a normal. "Remove the
original" moves the selection to the mirror side instead of copying it. **Linear** makes
copies along a direction, a given spacing apart or "one instance apart", so each copy
starts where the one before ends. **Polar** makes copies about an axis, a given angle apart
or sharing the full circle evenly; the axis can also come from a picked edge, the line of a
straight edge or the axis of an arc. Planes and axes go through a point that you type, take
from the pivot, or drag by the round handle in the view; the square handle turns the
direction.

The copies keep the shapes of their edges, the cell counts, grading and
[[help::glossary::CELL_ZONE|region]] of their blocks, and the patches of their faces. Mirrored
blocks have their corners reordered so that they are not inside out. Points of a copy that
land on existing points are merged into them, so copies that touch form one connected mesh,
and a face that ends up between two blocks leaves its patch.

While the window is open, the view shows the copies as faint lines. Apply makes them a
single step to undo and selects them.
