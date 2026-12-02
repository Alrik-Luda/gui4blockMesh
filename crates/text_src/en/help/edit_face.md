# Edit face

Help of the Edit face window.

## window
title: Edit face
tip: Patch, cell counts and grading of the selected face

The Edit face window shows one [[help::glossary::FACE|face]]. Open it on a selected face
with [[help::command::mesh::EDIT_FACE]] or [[help::command::mesh::EDIT_ELEMENT]].

On the boundary, the first row is the [[help::glossary::PATCH|patch]] the face belongs to;
choosing another works like [[help::command::mesh::ASSIGN_PATCH]] for this one face. A face
between two blocks lies inside the mesh and has no patch.

Below come the [[help::glossary::CELL_COUNT|cell counts]] and
[[help::glossary::GRADING|grading]] of the two
[[help::glossary::BLOCK_DIRECTION|directions]] of its block that lie in the face, as rows
like those of the Edit block window. They belong to the block: a change here changes the
block, and carries over to the blocks sharing edges with it, as in Edit block. A face that
belongs to no block has only the patch row.

Apply makes all of it a single step to undo.
