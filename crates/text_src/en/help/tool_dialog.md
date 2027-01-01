# Tool dialog

Tips, hints and documentation of the tool dialog.

## snap_to_geometry
tip: Onto a vertex, else an edge, else the face of a geometry surface under the cursor. Points of the model come first.

## pivot_to_origin
tip: Puts the pivot at the origin (0, 0, 0), so the selection rotates and scales about it. Only the pivot moves.

## window
title: Tool dialog
tip: Type the exact move, rotation or scale of the transform tool

The tool dialog takes typed values for the transform tools: in the Tool section of the
[[help::side_panel::WINDOW|side panel]], or below the legend over the view while the panel is
hidden. Go into it
with [[help::command::transform::DIALOG]].

It shows the total of the step the tool goes on with, not the next move. **Move:** along x, y
and z in the dictionary's units, each as a shift or as the place to go to. **Rotate:** an
angle in degrees about an axis through the pivot; a positive angle turns counter-clockwise
looking down the axis. **Scale:** a factor for x, y and z. While the pivot is being edited,
the fields place the pivot, by a shift (Δ) or at an absolute position, and Move to origin puts
it at (0, 0, 0).

The fields go one after the other, and tabbing into a field selects its value, so you can
type the new one straight over it; finishing a field applies it.
[[help::command::tool::SELECT]] leaves a field without applying it. The fields also take [[help::variables::WINDOW|variables and
expressions]]. During a drag, the fields show what the drag does. Hold
Ctrl while dragging to snap to points, the grid or geometry surfaces when moving, to 15°
steps when rotating, and to steps of 0.1 when scaling.

## local_coordinates
tip: Work along the picked face's, plane's or edge's own axes instead of the world's (L)
