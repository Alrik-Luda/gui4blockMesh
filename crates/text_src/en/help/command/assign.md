# Assign commands

These work inside an Assign window.

## assign
tip: Put the picked faces or blocks into the chosen patch or region

In the [[help::patch_editor::ASSIGN_PATCH_WINDOW|Assign patch window]], puts every
picked boundary face into the chosen patch, or into the new one described there. In the
[[help::patch_editor::ASSIGN_REGION_WINDOW|Assign region window]], puts every picked block
into the chosen region. Either way it is a single step to undo.

## unassign
tip: Take the picked faces out of their patches, or the picked blocks out of their region

In the [[help::patch_editor::ASSIGN_PATCH_WINDOW|Assign patch window]], takes the picked
faces out of their patches; they go to the
[[help::glossary::DEFAULT_PATCH|default patch]]. In the
[[help::patch_editor::ASSIGN_REGION_WINDOW|Assign region window]], takes the picked blocks
out of their regions, so their cells belong to no cell zone.

## new
tip: Start a new patch or region, at its name field

In an Assign window, chooses a new patch or region as the target and puts the cursor in
its name field, ready to type.
