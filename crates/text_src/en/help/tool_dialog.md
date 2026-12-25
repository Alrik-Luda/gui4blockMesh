# Tool dialog

Tips, hints and documentation of the tool dialog.

## snap_to_geometry
tip: Onto a vertex, else an edge, else the face of a geometry surface under the cursor. Points of the model come first.

## apply_typed
tip: Applies the values typed above: a move or a scale as one step, a rotation about each axis typed in turn

## pivot_to_origin
tip: Puts the pivot at the origin (0, 0, 0), so the selection rotates and scales about it. Only the pivot moves.

## window
title: Tool dialog
tip: Type the exact move, rotation or scale of the transform tool

The tool dialog takes typed values for the transform tools: in the Tool section of the
[[help::side_panel::WINDOW|side panel]], or below the legend over the view while the panel is
hidden. Go into it
with [[help::command::transform::DIALOG]].

**Move**, and every tool while the pivot is being edited: x, y and z in the dictionary's
units, either as a shift (Δ) or as the absolute position; while the pivot is being edited,
Move to origin puts it at (0, 0, 0). **Rotate:** an angle in degrees
about x, y and z through the pivot, each applied on its own; a positive angle turns
counter-clockwise looking down the axis. **Scale:** a factor for x, y and z.

The fields go one after the other, and tabbing into a field selects its value, so you can
type the new one straight over it; finishing a field applies it (or, with the preference
Typed tool values: apply at once switched off, keeps it until Apply, the next stop for Tab
after the last field; Enter applies them too, [[help::command::tool::SELECT]] drops them). [[help::command::tool::SELECT]] leaves a field
without applying it. The fields also take [[help::variables::WINDOW|variables and
expressions]]. During a drag, the fields show what the drag does. Hold
Ctrl while dragging to snap to points, the grid or geometry surfaces when moving, to 15°
steps when rotating, and to steps of 0.1 when scaling.

## local_coordinates
tip: Work along the picked face's, plane's or edge's own axes instead of the world's (L)
