# Edge shape

Tips, hints and documentation of the edge shape.

## set_radius
title: Radius: Set
tip: The arc takes this radius, on the side it bulges to now
hint: The ends stay where they are, and the arc keeps going the short or the long way round. A radius shorter than half the distance between the ends can't be reached.

## flip_arc
title: Flip (the arc)
tip: Bulge to the other side

## remove_point
title: 🗑 (a point)
tip: Remove this point

## add_point
tip: A point between the last one and the end, on the curve

## spread_points
title: Spread … points evenly
tip: Puts this many points evenly along the curve as it is now
hint: The curve keeps its course; only the points move along it. Useful after dragging points unevenly.

## project_window
title: Project edges
tip: Choose the geometry the picked edges are projected onto

The Project edges window chooses the [[help::glossary::GEOMETRY|geometry]] that the picked
edges follow. Open it with [[help::command::mesh::EDGE_PROJECT]].

**Onto surfaces** (`project`) moves each edge onto one surface. With a second surface
chosen ("and"), the edge follows the line where the two meet.

**Onto a curve** (`projectCurve`) does the same, but when a surface is an extruded circle,
such as a pipe bent along a curve, blockMesh places the edge's points by their position
along that curve. That keeps them evenly spread where a plain projection could bunch them
up.

blockMesh projects the edges when it builds the mesh. In the view, a projected edge is
drawn along the surface while its geometry is shown, and straight and dashed otherwise. The
dictionary needs geometry for this; without any, the window says so.
