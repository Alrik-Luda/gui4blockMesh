# Display commands

## skeleton
tip: Draw the mesh as points and lines only

Draws the mesh as points and lines only, with no faces. Everything can be seen and
picked.

## surface
tip: Draw the outer faces of the mesh as solid surfaces

Draws the outer faces of the mesh as solid surfaces in the colours of their patches, or
their regions. Lines and points behind the faces are hidden.

## xray
tip: Draw the faces see-through, so that blocks inside can be seen and picked

Draws the faces see-through, so that blocks inside the mesh can be seen and picked, and
every line and point is drawn.
[[help::command::display::INTERNAL_FACES]] adds the faces between blocks.

## internal_faces
tip: Show or hide the faces between blocks in X-ray

Shows or hides the faces between blocks in X-ray. They are hidden in the other modes.

## origin
tip: Show or hide the mark at the world origin

Shows or hides a small ring at the world origin, (0 0 0), for orientation in the view. It is
drawn under the model, so the model covers it.

## world_axes
tip: Show or hide the faint world axes through the origin

Shows or hides three faint lines through the world origin along X (red), Y (green) and Z
(blue), for orientation in the view. They are drawn under the model and reach to the edges
of the view.

## divisions
tip: Show or hide the cell divisions on the block faces

Shows or hides the cell divisions: on every block face, the grid of cells blockMesh will
make, from the block's [[help::glossary::CELL_COUNT|cell counts]] and
[[help::glossary::GRADING|grading]]. The points along each edge are placed as blockMesh
places them. The cells inside a block are not drawn, and on a face of more than a million
cells only every second, third or further line.

## colour_by_region
tip: Colour the outer faces by region instead of by patch, or back

Colours the outer faces by the [[help::glossary::CELL_ZONE|region]] of their block instead
of by their patch, and the legend lists the regions. Used again, it goes back to patch
colours.

## relation_marks
tip: Show or hide the marks of relations and locks

Shows or hides the small badges that mark [[help::glossary::RELATION|relations]] and
[[help::glossary::LOCK|locks]] on the edges.

## geometry
tip: Show or hide the geometry surfaces

Shows or hides the [[help::glossary::GEOMETRY|geometry]] surfaces of the dictionary. Which
surfaces are shown is chosen in the [[help::geometry::WINDOW|Geometry window]].

## geometry_window
tip: Open or close the Geometry window: the surfaces, each shown or hidden

Opens or closes the [[help::geometry::WINDOW|Geometry window]], which lists the surfaces of
the dictionary's [[help::glossary::GEOMETRY|geometry]] and shows or hides each.
