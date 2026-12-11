# Tool dialog

Tips, hints and documentation of the tool dialog.

## snap_to_geometry
tip: Onto a vertex, else an edge, else the face of a geometry surface under the cursor. Points of the model come first.

## window
title: Tool dialog
tip: Type the exact move, rotation or scale of the transform tool

The tool dialog takes typed values for the transform tools: in the Tool section of the
[[help::side_panel::WINDOW|side panel]], or below the legend over the view while the panel is
hidden. Go into it
with [[help::command::transform::DIALOG]].

**Move**, and every tool while the pivot is being edited: x, y and z in the dictionary's
units, either as a shift (Δ) or as the absolute position. **Rotate:** an angle in degrees
about x, y and z through the pivot, each applied on its own; a positive angle turns
counter-clockwise looking down the axis. **Scale:** a factor for x, y and z.

The fields go one after the other; finishing a field applies it, and leaving the dialog
without finishing applies nothing. During a drag, the fields show what the drag does. Hold
Ctrl while dragging to snap to points, the grid or geometry surfaces when moving, to 15°
steps when rotating, and to steps of 0.1 when scaling.
