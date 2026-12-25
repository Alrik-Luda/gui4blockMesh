# Geometry

Tips, hints and documentation of the geometry.

## add_surface_file
tip: Pick an STL or OBJ file: it becomes a triSurface entry. A file from outside the case is copied into its geometry folder, where blockMesh looks for it.

## window
title: Geometry
tip: The geometry surfaces of the dictionary, each shown or hidden
needs: The file of the surface, and a name that is free.

The Geometry window lists the surfaces of the dictionary's
[[help::glossary::GEOMETRY|geometry]] entries: shapes such as a box, sphere, cylinder or
plane, and surface files. Each row says what it was read from and has its own switch for
showing it in the view; [[help::command::display::GEOMETRY]] shows or hides all of them.
Open the window with [[help::command::display::GEOMETRY_WINDOW]].

A surface file is looked up where OpenFOAM 14 looks for it: in `constant/geometry` if that
folder exists, else in `constant/triSurface`. STL files, text or binary, and OBJ files are read. A file that can't
be found or read is listed with the reason. Reading happens in the background, so a large
file never holds up the window, and it never changes the dictionary.

"Add surface file" takes an STL or OBJ file as a new `triSurface` entry. A file from outside
the case is copied into its geometry folder, where blockMesh will find it.

Surfaces are drawn see-through. Points, edges and faces projected onto them are shown where
blockMesh will put them, and the move tool snaps to their corners, edges and faces while
Ctrl is held.
