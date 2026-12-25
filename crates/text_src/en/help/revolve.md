# Revolve dialog

Tips and documentation of the Revolve dialog.

## window
title: Revolve
tip: Sweep the picked points, edges and faces about an axis, in equal segments

Mesh > Shape > Revolve ([[help::command::create::REVOLVE]]) opens the Revolve dialog for the picked
points, edges and faces. A face sweeps into a ring of blocks, an edge into a band of faces, a
point into a chain of arcs, one per segment, all turning the same angle. Blocks are not
revolved: pick their faces. An edge that is a side of a picked face, or a point that is a
corner of a picked edge or face, sweeps with it.

The axis rows are the ones of Pattern's polar mode: X, Y, Z, a typed direction, or "pick" and
then click a straight edge, an arc (its circle's axis) or a reference axis in the view. The
axis runs through a point you type, put at the pivot, or drag in the view by its round handle
(its square tip turns it). If you pick one edge among the other elements, the axis runs along
that edge and it is not swept.

With Full rotation on, the sweep goes all the way round and closes on the picked elements.
Off, two linked fields appear: the angle between segments and the angle between the original
and the last segment (the first times the segments; change either and the other follows),
positive turning right-handed about the axis. No segment may turn through 179° or more, so a
full rotation needs at least three segments. Each block gets the cells per segment along the turn and, across, the cells
of the blocks it shares edges with.

A corner on the axis stays where it is: a face edge on the axis makes wedge blocks (the turned
blocks meet in that edge, as for an axisymmetric case), an edge end on the axis makes
triangles, and a point on the axis sweeps nothing. The edges the corners sweep are arcs, and a
curved picked edge or face side is turned onto every segment. The picked face's patch moves to
the end face of a partial turn. The view shows where everything would end until Apply; Apply
sweeps as one undo step and picks the ends of a partial turn, or everything made by a full
turn.

## segments
tip: How many blocks along the turn; each turns the same angle

## cells_per_segment
tip: Cells of each new block along the turn

