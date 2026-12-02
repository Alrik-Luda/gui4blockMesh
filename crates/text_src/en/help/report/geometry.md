# Geometry report explanations

## not_shown
tip: A geometry surface could not be shown

The message gives the reason: a file that can't be found or read, a shape with missing or
impossible values (a radius of 0, `min` above `max`), or a file format gui4blockMesh doesn't
read. The entry itself is kept and written back unchanged. If blockMesh needs the surface for
a projection, fix the entry or the file before running it.

## found_elsewhere
tip: A surface file is in a folder where OpenFOAM 14 won't look for it

OpenFOAM 14 reads surface files from `constant/geometry` if that folder exists, and from
`constant/triSurface` only when it doesn't. The file is in the other folder, so blockMesh
won't find it, even though gui4blockMesh shows it. Move the file into the folder OpenFOAM 14
uses.

## file_note
tip: A surface file was read, with a note

The file could be shown, but the note names something that matters for OpenFOAM 14:

- An OBJ file that counts face corners back from the end (negative numbers): gui4blockMesh
reads it, OpenFOAM 14 doesn't. Save it again with plain corner numbers, or as STL.

- A binary STL file whose header starts with `solid`: OpenFOAM 14 takes any file that starts
that way for text STL, and fails on it. Save it as text STL, or change its header.

## not_added
tip: The surface file could not be added

The message gives the reason: it isn't an STL or OBJ file, or a different file of the same
name is already in the case's geometry folder. Rename one of the two files, then add it
again in the [[help::geometry::WINDOW|Geometry window]].

## not_added_copy_failed
tip: The surface file could not be copied into the case

Files from outside the case are copied into its geometry folder, so that blockMesh finds
them. The copy failed for the reason given, often missing permission to write in the case
folder. Nothing was added.

## geometry_unreadable
tip: Reading the geometry failed as a whole

No surface is shown, but the dictionary's `geometry` entries are kept and written back
unchanged. Reopen the dictionary to try again.
