# Edge report explanations

## radius_too_small
tip: The radius is less than half the edge's length

No circle with that radius passes through both ends. The smallest possible radius is half
the distance between them, a half circle.

## no_matching_edges
tip: There were no matching edges to change

The edge belongs to no block, so it has no block direction, or the other edges of its
direction have its shape already.

## no_geometry
tip: There is no geometry to project onto

Projection needs surfaces in the dictionary's `geometry`. Add one in the
[[help::geometry::WINDOW|Geometry window]] first.

## arc_not_converted
tip: The arc can't be built as it is, so it was not converted

Its point lies on the line between its ends, or its axis is zero. Fix the arc in the
[[help::edit_edge::WINDOW|Edit edge window]] first.

## shape_needs_point
tip: A curve needs at least one point between its ends

Splines, poly-lines and B-splines are given by points along them. Add one in the
[[help::edit_edge::WINDOW|Edit edge window]], or make the edge straight.
