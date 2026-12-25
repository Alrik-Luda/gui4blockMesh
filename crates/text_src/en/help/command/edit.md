# Edit commands

## undo
tip: Take back the last edit, or the last change to the selection

Takes back the last edit, or the last change of the selection. Selection changes with no
edit between them count as one step. Holding the key opens the
[[help::history::WINDOW|History window]] instead. On a large mesh, an undo can take a moment;
a banner then shows the step being processed.

## redo
tip: Do again what was last taken back

Does again the last step that was taken back. Holding the key opens the
[[help::history::WINDOW|History window]].

## history
tip: Show every kept step, to go back or forward to any of them

Opens the [[help::history::WINDOW|History window]], to go back or forward to any kept step
in one go.

## preferences
tip: Open or close the Preferences: display, units, keys and language

Opens or closes the [[help::preferences::WINDOW|Preferences window]].

## delete
tip: Delete the picked elements, and what can't exist without them
needs: Something picked. The step goes on with the picks that are left, and with all pieces
  of one that was cut earlier.

Deletes the picked elements, and everything that can't exist without them: a point takes
its edges, the faces through it and the blocks on it; an edge takes the faces and blocks it
bounds; a face takes the blocks on it. A picked block also takes its faces, edges and corners
that nothing else uses, so a neighbour keeps what it shares. Deleted faces leave their
patches. It is a single step to undo.
