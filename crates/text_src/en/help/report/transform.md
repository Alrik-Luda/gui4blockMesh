# Transform report explanations

## points_stayed_on_geometry
tip: Points projected onto geometry stayed on it

A projected point belongs to its surface, so moving the selection doesn't take it off. To
move it freely, remove its projection first.

## points_merged_on_landing
tip: Moved points landed on other points and were merged

"Merge coincident points" is on in the [[help::preferences::WINDOW|Preferences]], so points
that land exactly on others become one. Undo takes it back.

## points_not_merged
tip: Moved points landed on others but could not be merged

The reason is given, such as a block that would collapse too far. The points stay on top of
each other, unmerged; move them apart, or merge them with
[[help::command::mesh::MERGE_POINTS]].

## lasso_not_built
tip: Lasso selection is not built yet

The key is reserved for it. Use the box tool,
[[help::command::tool::BOX]], meanwhile.
