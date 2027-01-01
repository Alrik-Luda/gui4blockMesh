# Side panel

Help of the side panel.

## window
title: Side panel
tip: The legend, the tools, the open dialog, Relations and locks, the picked element and the inventory, beside the view

The side panel holds, from the top: the [[help::legend::WINDOW|legend]] of regions and
patches; the Tool section, with the tools in families, one row each (Select: Box, Click;
Transform mode: Geometry, Pivot, whether a transform moves the picked points or only the
pivot it turns and scales about; Transform: Move, Rotate, Scale; Shape: Subdivide, Extrude,
Revolve, which build or split blocks and need no pivot; Pattern: Mirror, Linear, Polar;
Assign: Patch, Region), the selection mode (Auto, Points, Lines, Faces, Blocks), and the options of the
tool in use (the [[help::tool_dialog::WINDOW|tool dialog]], Subdivide, the
Assign dialogs); the dialog that is open (Extrude, Revolve, Reference geometry, Pattern, Merge points, Split,
Non-conformal couples, Project edges, Edit patch, Geometry, Templates, Reorder vertices, New
patch group) and [[help::relations::WINDOW|Relations and locks]]; the Element section; and
the [[help::inventory::WINDOW|Inventory]] of the whole model, collapsed until you open it.
History and Preferences stay windows of their own. It scrolls as one column, so a long dialog
pushes the rest down instead of covering the model. Drag its edge to make it wider or
narrower.

The Element section shows the one picked element (point, edge, face or block). Its
measures take typed values at once, each one undo step: a point's position; a block's
region, the position of its point 0 and its lengths along x1, x2 and x3 (a typed length
moves the far corners along the block's edges); tabbing into a field selects its value. A
control point of a curved edge picked on its own shows its position too, here and in the
options of the Move tool.
An edge's ends, midpoint and length and a
face's centre are shown. Below them sits the element's editor: the
[[help::edit_block::WINDOW|block editor]], [[help::edit_face::WINDOW|face editor]] or
[[help::edit_edge::WINDOW|edge editor]], for cells, grading, a face's patch and an edge's
shape. What you change there waits, previewed in the view, until Apply; Cancel,
[[help::command::tool::SELECT]] or picking another element drops it. Below that, Made of lists what the element is built from
(a block's faces, edges and points), Part of what it belongs to (a point's edges, faces,
blocks, patches and regions), and Next to the blocks that share a face with a block. Lists
of three or fewer are open; the others open on a click. Resting the pointer on an entry
lights it up in the view, clicking it picks it, and Shift and click adds it to the picked
elements. With several elements picked the section asks you to pick one. When a dialog
opens, the panel scrolls it into view.

One dialog shows at a time: opening another closes the one that was there, dropping its
edits as Cancel would. Only the Variables dialog stays beside the others until it is closed.
Every dialog has the same frame: its title with a × to close it,
over a line. The × of a tool's options (Move, Rotate, Scale, Subdivide, Assign) leaves the
tool, as clicking its lit button does; the × of the other dialogs closes them as Cancel
would. Dialogs sit above the Element section.

The panel sits on the side of the view opposite its controls (the view cube, the axes and
the tools): on the right, unless [[help::command::window::CONTROLS_ON_RIGHT]] puts the
controls there. [[help::command::window::SIDE_PANEL]] hides it; the dialogs then float as
windows, and the legend and tool dialog sit over the view.

## close
tip: Close; a tool's options close with their tool, so this leaves the tool
