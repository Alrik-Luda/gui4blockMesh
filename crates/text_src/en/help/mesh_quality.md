# Mesh quality

Tips and documentation of the Mesh quality dialog.

## window
title: Mesh quality
tip: What checkMesh would report for this mesh, and where the worst cells are

Mesh > Mesh quality opens this dialog. It works out the cells as blockMesh would make them,
without running OpenFOAM, and shows the values checkMesh would report for them. While it is
open the values follow every edit, a moment after it; pale values are those from before the
last change.

The [[help::glossary::NON_ORTHOGONALITY|non-orthogonality]] should stay under 70°, the
[[help::glossary::SKEWNESS|skewness]] under 4 and the
[[help::glossary::ASPECT_RATIO|aspect ratio]] under 1000, and every cell needs a volume above
zero. Faces between 70° and 90° are a warning: checkMesh counts them, but the mesh passes. The
aspect ratio is left out while cells are turned inside out, as it means nothing for them. The
line below the values says how many checks fail.

Below are the ten worst cells beyond a limit, some for each value, by their [[help::glossary::BLOCK|block]]
and their place in it, counted from 1 along the
[[help::glossary::BLOCK_DIRECTION|directions]] x1, x2 and x3. Click one to select its block
and bring it into view. The view outlines the cells: magenta for non-orthogonality, light
blue for skewness, yellow for the aspect ratio and red for the volume; a cell too small to see
has a ring around it. It outlines up to 100 cells for each value.

A mesh of more than 5 million cells is worked out only when you ask for it. The checks of
checkMesh on the topology and on wedge and empty patches are not made here, and patches that
`mergePatchPairs` joins are taken as they are before that.

## show_marks
tip: Outline the worst cells in the view, over the model

## calculate
tip: Work out this mesh even though it is large; it can take a while and a lot of memory

## worst_cell
tip: Click to select the block of this cell and bring it into view

## volume
tip: The volume of the smallest cell; one that is not above zero is turned inside out

## verdict
tip: The checks on angles, skewness, aspect ratio, volumes, areas and the way the faces point
