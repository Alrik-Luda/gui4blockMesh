# Revolve

Notes and failure texts of Revolve.

## nothing_to_revolve
Nothing to revolve: pick points, edges, or outer or loose faces; a face two blocks share cannot be swept.

## nothing_proper
Nothing here makes anything proper when turned about this axis: a face must not lie across the axis, an edge or a point not on it.

## no_blocks
Revolve sweeps points, edges and faces, not blocks: pick the faces of a block to sweep them.

## failed
Revolve failed: {error}.

## revolved
Revolved {swept} into {made}

## wedges
{n} of them are wedges: their edge on the axis stays where it is.

## skipped
count: n
one: 1 picked element was left out: two blocks share it, or it makes nothing proper about this axis.
other: {n} picked elements were left out: two blocks share them, or they make nothing proper about this axis.

## no_direction
The axis has no direction: give it one that is not (0 0 0).

## no_turn
The angle is 0: there is nothing to turn.

## too_few_segments
Too few segments for this turn: each must turn by less than 180°, so it needs at least {n}.
