# Face editor

Help of the face editor.

## window
title: Face editor
tip: Patch, cell counts and grading of the picked face, in the Element section

The face editor, in the Element section of the [[help::side_panel::WINDOW|side panel]],
shows the picked [[help::glossary::FACE|face]] whenever one face is picked;
[[help::command::mesh::EDIT_FACE]] and [[help::command::mesh::EDIT_ELEMENT]] pick the
selected face and bring the section into view.

On the boundary, the first row is the [[help::glossary::PATCH|patch]] the face belongs to;
choosing another works like [[help::command::mesh::ASSIGN_PATCH]] for this one face. A face
between two blocks lies inside the mesh and has no patch.

Below come the [[help::glossary::CELL_COUNT|cell counts]] and
[[help::glossary::GRADING|grading]] of the two
[[help::glossary::BLOCK_DIRECTION|directions]] of its block that lie in the face, as rows
like those of the block editor. They belong to the block: a change here changes the
block, and carries over to the blocks sharing edges with it, as in the block editor. A face that
belongs to no block has only the patch row.

Edits wait, previewed in the view, until Apply, which makes all of it a single step to
undo; Cancel, [[help::command::tool::SELECT]] or picking another element drops them.
