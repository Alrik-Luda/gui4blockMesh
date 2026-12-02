# File dialog

Tips, hints and documentation of the file dialog.

## parent_folder
tip: Parent folder

## window
title: File dialog
tip: Choose a file or a folder

The file dialog chooses a file or a folder: type or edit the folder at the top, or go up with
the parent folder button; click a folder in the list to go into it, or a file to take its
name; when writing, type the file name at the bottom.

## case_choice_window
title: Which dictionary?
tip: The case has more than one blockMeshDict: choose the one to open

A case can hold more than one blockMeshDict: `system/blockMeshDict`, one per
[[help::glossary::MESH_REGION|mesh region]] in `system/<region>/`, or an older one in
`constant/polyMesh/`. This window lists those found in the case folder; choose the one to
open. gui4blockMesh works on one dictionary at a time.
