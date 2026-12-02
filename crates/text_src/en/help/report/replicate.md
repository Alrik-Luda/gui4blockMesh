# Replicate and merge report explanations

## not_replicated
tip: Nothing was copied

The reason says why. Most often a copy would land exactly on a block that is already there;
check the spacing or the angle, or use "one instance apart". If what was to be copied is
gone, after an undo, select it again.

## not_merged
tip: The points were not merged

A merge that would collapse a block flatter than a wedge is refused: two corners of a block
may meet, but not more. Nothing changed. Merge fewer points, or delete the block first.

## nothing_to_merge
tip: No two of the selected points are as close as the tolerance

Nothing changed. Raise the tolerance in the [[help::merge_points::WINDOW|Merge points
window]], or merge them all into one instead.

## replicate_source_gone
tip: What was to be copied no longer exists

It was undone, or deleted, while the Replicate window was open. Select it again.
