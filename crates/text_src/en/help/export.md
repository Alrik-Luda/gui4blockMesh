# Export

Help of the Export window.

## window
title: Export
tip: Check what will be written, then write the blockMeshDict

The export dialog shows what will be written before it is: the target file, the result of
the checks, and what else happens. Open it with [[help::command::file::EXPORT]].

If the checks found errors, blockMesh will probably stop on them; they are listed in the
reports panel, and the file can be written anyway. A file that is replaced is kept as a
backup beside it. Edges and faces that belong to no block can be kept as comments or left
out. The model's [[help::variables::WINDOW|variables]] are written at the top of the
dictionary and used where they give a coordinate or a cell count; "Write numbers only" works
every expression out instead and writes no variables, for this export; which of the two the
dialog starts with is set in the Preferences, page General. What the original computed with
`#include` or `#eval` is written as plain numbers; the original stays in the backup. The dictionary of [[help::couples::WINDOW|non-conformal
couples]] is written beside the blockMeshDict when there are couples.

"Choose another file" writes somewhere else. The [[help::step_tree::WINDOW|steps]] the mesh was
made with, [[help::glossary::RELATION|relations]] and locks are written into the dictionary as
comments, which blockMesh ignores and gui4blockMesh reads back.

## evaluate_expressions
tip: Work every expression out and write numbers only, without the variables at the top

## leave_comments_out
tip: Write a clean dictionary to hand on: without the steps, relations, locks and loose geometry the program keeps for itself
