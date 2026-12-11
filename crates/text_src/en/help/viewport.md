# Viewport

Help of the Viewport area.

## window
title: Viewport
tip: The mesh in 3D: point at it, click to pick, drag to move the view

The viewport shows the mesh in 3D. Point at an element to see what it is, click to pick it,
and drag to move the view or, with a transform tool on, the selection.

**Picking.** A click picks what is under the pointer, and a click on empty space lets go of
everything. Hold Shift while clicking to add an element or take it out again. Right-click an
edge for its menu: its shape, giving the shape to the matching edges, the
[[help::edit_edge::WINDOW|edge editor]], and relations and locks. Right-click a face for
the face's commands (Edit face, Extrude faces, Assign patch) and, below them, the commands
of the block it belongs to: Edit block, Assign region, the mirror, linear and polar copies,
locks, relations, and Delete. A block command picks the block first. With the block filter
(`4`) a right-click on a block opens the block commands alone. Right-click the axes in the
corner of the view to choose which axis points up.

**Moving the view.** With the shipped mouse layout, a right drag orbits around the point under
the pointer, a middle drag pans, and the wheel zooms toward the pointer; hold Shift to make
orbiting and panning finer and to fly along the view with the wheel. The left button belongs
to the active tool. Layouts like Blender's and ParaView's can be chosen in the
[[help::preferences::WINDOW|Preferences]].

**Cameras.** [[help::command::view::FIT]] fits the selection, [[help::command::view::FIT_ALL]]
the whole mesh, and [[help::command::view::HOME]] goes back to the home view. The standard
views, such as [[help::command::view::FRONT]] and [[help::command::view::TOP]], look along the
axes. [[help::command::view::QUAD]] shows top, front, right and 3D side by side, like a
technical drawing; each pane has its own camera, and the side panes only pan and zoom.

**What is drawn.** [[help::command::display::SKELETON]] shows points and lines,
[[help::command::display::SURFACE]] the outer faces in their patch colours, and
[[help::command::display::XRAY]] everything see-through.
[[help::command::display::DIVISIONS]] draws the cells blockMesh will make on the block faces,
with their grading, as a grid. The view cube or view ball in the corner shows which way you
are looking; click it to look from a side, edge or corner.

Where several elements lie exactly on top of each other, a small ring marks the
[[help::glossary::STACK|stack]]; rest the pointer on it to choose one.
