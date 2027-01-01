# Geometry

Tips, hints and documentation of the geometry.

## add_surface_file
tip: Pick a STEP, STL or OBJ file: it becomes a triSurface entry. A file from outside the case is copied into its geometry folder, where blockMesh looks for it.

## step_unit
tip: The STEP file says so itself

## file_unit
tip: The unit the file was drawn in; it does not say so itself. Look at the size below: it has to be that of the real part

## size
tip: The box round the file, as large as it will be in the mesh

## deviation
tip: How far the triangles may be from the original faces. Smaller is more exact and gives more triangles; keep it well below the height of the first cell at a wall

## import
tip: Put the file into the case's geometry folder and add it to the dictionary's geometry

## import_window
title: Import geometry
tip: Reads a STEP, STL or OBJ file and adds it to the dictionary's geometry
needs: The file of the surface, its unit, and a name that is free.

Edges can be projected onto [[help::glossary::GEOMETRY|geometry]], and points snap to it. *File >
Import geometry* reads a file for that; the view shows its sharp edges where it will be until
you press Import.

**STL and OBJ** files are used as they are. They do not say which unit they were drawn in, so
choose it and compare the size with that of the real part. Is it another unit than the
dictionary's, the entry gets a `scale`; the file stays as it is.

**STEP** files hold exact shapes, which blockMesh cannot read: it projects onto triangles. So
they are converted into an OBJ file, which goes into the case; the STEP file itself does not.
"Largest deviation" says how far the triangles may be from the original faces. For another
fineness, import the file again. The unit is that of the file. All bodies of an assembly are at
their places, each a group of the OBJ file, together one geometry. Loose curves, drawings and
colours are not read.

A file from outside the case is copied into its geometry folder, where blockMesh will find it.
Nothing there is ever overwritten.

## window
title: Geometry
tip: The geometry surfaces of the dictionary, each shown or hidden

The Geometry window lists the surfaces of the dictionary's
[[help::glossary::GEOMETRY|geometry]] entries: shapes such as a box, sphere, cylinder or
plane, and surface files. Each row says what it was read from and has its own switch for
showing it in the view; [[help::command::display::GEOMETRY]] shows or hides all of them.
Open the window with [[help::command::display::GEOMETRY_WINDOW]].

A surface file is looked up where OpenFOAM 14 looks for it: in `constant/geometry` if that
folder exists, else in `constant/triSurface`. STL files, text or binary, and OBJ files are read. A file that can't
be found or read is listed with the reason. Reading happens in the background, so a large
file never holds up the window, and it never changes the dictionary.

"Import a file" adds a STEP, STL or OBJ file as a new `triSurface` entry: see
[[help::geometry::IMPORT_WINDOW|Import geometry]].

Surfaces are drawn see-through. Points, edges and faces projected onto them are shown where
blockMesh will put them, and the move tool snaps to their corners, edges and faces while
Ctrl is held.
