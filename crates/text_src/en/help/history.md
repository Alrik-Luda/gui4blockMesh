# History

Help of the History window.

## window
title: History
tip: Every kept step: click one to go back or forward to it

The History window lists every kept step, from the oldest kept state on, and marks the step
you are at. Click
a step to go back or forward to it in one go. Open it with
[[help::command::edit::HISTORY]], or by holding the key of [[help::command::edit::UNDO]] or
[[help::command::edit::REDO]].

Edits of the mesh and changes of the selection share one history. A run of selection changes
with no edit between them counts as one step, so undoing brings back the selection from
before the last change, and the next undo the one from before the run. How many steps are
kept is set in the [[help::preferences::WINDOW|Preferences]]; the oldest are forgotten.
