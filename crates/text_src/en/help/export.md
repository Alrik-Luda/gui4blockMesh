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
out. A dictionary that used variables, `#calc` or `#include` is written with plain numbers;
the original stays in the backup. The dictionary of [[help::couples::WINDOW|non-conformal
couples]] is written beside the blockMeshDict when there are couples.

"Choose another file" writes somewhere else. [[help::glossary::RELATION|Relations]] and
locks are written into the dictionary as comments, which blockMesh ignores.
