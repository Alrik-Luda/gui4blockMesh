# Transform commands

## move
tip: Move the selection, or go back to the select tool
needs: Something picked. Points that are projected onto geometry stay where they are. The
  step goes on with the picks that are left, and with all pieces of one that was cut
  earlier. If its pivot is on a point, it needs that point.

Starts the move tool, or goes back to the select tool. Drag anywhere in the view to move
the selected [[help::glossary::POINT|points]] in the plane through the pivot that faces the
view, or drag a handle of the gizmo to move along its axis or plane; the tool never moves
points in depth where you can't see it. Hold Ctrl to snap to points, the grid or geometry
surfaces. Type exact values in the [[help::tool_dialog::WINDOW|tool dialog]].

Letting go makes the move a single step to undo; [[help::command::tool::SELECT]] during the
drag takes it back. Every edit keeps the [[help::glossary::RELATION|relations]] and
[[help::glossary::LOCK|locks]], and points projected onto geometry stay where they are.

## rotate
tip: Rotate the selection, or go back to the select tool
needs: As [[help::command::transform::MOVE]].

Starts the rotate tool, or goes back to the select tool. A drag turns the selection
about the pivot by the angle the pointer turns around it, as in Blender; a handle of the
gizmo or an axis lock turns it about one axis. Hold Ctrl for 15° steps. Type exact angles in
the [[help::tool_dialog::WINDOW|tool dialog]].

## scale
tip: Scale the selection, or go back to the select tool
needs: As [[help::command::transform::MOVE]]. Reference planes and axes alone have no size
  to scale.

Starts the scale tool, or goes back to the select tool. A drag scales the selection
about the pivot by how much the pointer's distance from it changes; a handle of the gizmo or
an axis lock scales along one axis only. Hold Ctrl for steps of 0.1. Type exact factors in
the [[help::tool_dialog::WINDOW|tool dialog]].

## lock_x
tip: Lock the transform to the X axis, or free it

While a transform tool is on, limits it to the X axis: move along X, rotate about X,
scale along X. Used again, it frees the transform. The other axis and plane locks work the
same way.

## lock_y
tip: Lock the transform to the Y axis, or free it

While a transform tool is on, limits it to the Y axis: move along Y, rotate about Y,
scale along Y. Used again, it frees the transform.

## lock_z
tip: Lock the transform to the Z axis, or free it

While a transform tool is on, limits it to the Z axis: move along Z, rotate about Z,
scale along Z. Used again, it frees the transform.

## lock_yz
tip: Lock the transform to the YZ plane, or free it

While a transform tool is on, limits it to the YZ plane, leaving X alone. Used again, it
frees the transform.

## lock_xz
tip: Lock the transform to the XZ plane, or free it

While a transform tool is on, limits it to the XZ plane, leaving Y alone. Used again, it
frees the transform.

## lock_xy
tip: Lock the transform to the XY plane, or free it

While a transform tool is on, limits it to the XY plane, leaving Z alone. Used again, it
frees the transform.

## local_coordinates
tip: Move, rotate and scale along the picked face's, plane's or edge's own axes (L)

Switches the transform tools between world coordinates and a local frame the picks give: for
a face, the up axis (Y, or Z with Z up) along its normal and x along its first side, with the
pivot put at the face's centre; for a reference plane, the up axis along its normal; for an
edge or a reference axis, the up axis along it. The gizmo shows the local axes, the axis and
plane locks (X, Y, Z and Shift with them) and snapping to the grid along a lock work along
them, and the tool dialog's Δ moves, angles and scale factors are local; absolute positions
stay world positions. Points alone give no frame, so the tools stay in world coordinates for
them. The choice stays when the tools are left.

## edit_pivot
tip: Move the pivot instead of the selection, or back

Switches between moving the selection and moving the pivot. The pivot is where rotating
and scaling turn and grow from: the middle of the selection, unless you have moved it. While
the pivot is being edited, every transform tool moves the pivot instead of the selection. A
moved pivot stays until the selection changes or the transform tools are left.

## dialog
tip: Go into the tool's dialog at its first field, or out of it

Goes into the [[help::tool_dialog::WINDOW|tool dialog]] of the transform tool at its first
field, or out of it again, to type an exact shift, angle or factor.
