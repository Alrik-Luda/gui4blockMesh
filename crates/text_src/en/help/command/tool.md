# Tool commands

## box
tip: Select with a box, or go back to the select tool

Starts the box tool, or goes back to the select tool. Drag a box in the view: the elements
of the current kind inside it become the selection. Hold Shift while dragging to toggle them
instead. In Surface, only what you see counts: points, edges and faces need all their points
in sight. A block counts if all its corners are inside the box and one of them is in sight,
since its far corners are always behind its own faces. In X-ray everything inside counts.

## box_toggle
tip: Toggle the selection of what a box encloses, or go back to the select tool

Starts the box tool in toggling mode, or goes back to the select tool. Each element inside
the box flips: selected ones are taken out, the others are added. This covers both adding to
and taking from the selection.

## lasso
tip: Select with a lasso (not available yet)

Lasso selection is planned but not available yet.

## select
tip: Go back to the select tool; in a tool dialog, leave only the dialog; during a drag, cancel only the drag

Goes back to the select tool, where a click picks what is under the pointer. It does less
when there is something smaller to leave: in the [[help::tool_dialog::WINDOW|tool dialog]] it
only leaves the dialog, during a drag it only takes the drag back, and with an edit pending
in the Element section it only drops that edit.
