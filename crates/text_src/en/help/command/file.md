# File commands

Command entries are named after the action ids (`file.new_dictionary`), like the menu items
in `labels/menu/file.md`.

## new_dictionary
tip: Start an empty blockMeshDict and choose where it will be written

Starts a new, empty [[help::glossary::BLOCKMESHDICT|blockMeshDict]]. Choose where it will be
written first; then build the mesh with the Create commands, or add a
[[help::templates::WINDOW|template]].

## open_dictionary
tip: Open a blockMeshDict file

Opens a blockMeshDict file: from `system/`, `system/<region>/`, `constant/polyMesh/`, or a
file meant for `blockMesh -dict`. Problems found while reading are listed in the reports
panel.

## open_case
tip: Open the blockMeshDict of an OpenFOAM case folder

Opens a case folder and finds its blockMeshDict. When there is more than one, the
[[help::file_dialog::CASE_CHOICE_WINDOW|case choice window]] asks which to open.

## export
tip: Check the mesh and write it as a blockMeshDict

Checks the mesh and opens the [[help::export::WINDOW|export dialog]], which shows what will
be written, and where, before it writes the blockMeshDict.

## close
tip: Close the dictionary and go back to the start screen

Closes the open dictionary and goes back to the start screen. Changes that have not been
exported are autosaved first, and offered back in the
[[help::recovery::WINDOW|recovery dialog]] when you open the dictionary again. A `*` in the
window's title shows that there are such changes.

## quit
tip: Close gui4blockMesh

Closes gui4blockMesh. As with [[help::command::file::CLOSE]], changes that have not been
exported are autosaved first and offered back the next time the dictionary opens.

## import_geometry
tip: Read a STEP, STL or OBJ file and add it to the geometry

Asks for a STEP, STL or OBJ file and opens [[help::geometry::IMPORT_WINDOW|Import geometry]],
which adds it to the dictionary's [[help::glossary::GEOMETRY|geometry]], to project edges onto
and to snap to.
