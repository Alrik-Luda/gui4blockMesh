# Patch report explanations

## faces_without_patch
tip: The faces are in no patch yet

Groups hold patches, so faces must be in a [[help::glossary::PATCH|patch]] before their
patches can join a group. Assign them with [[help::command::mesh::ASSIGN_PATCH]] first.

## unassigned_already
tip: The picked faces are in no patch already

They go to the [[help::glossary::DEFAULT_PATCH|default patch]]. Nothing changed.

## both_patches_need_faces
tip: Working out the transform needs faces in both patches

The transform is worked out from the faces of the two patches. Assign faces of blocks to
both, then work it out again, or type the transform in the
[[help::patch_editor::WINDOW|patch editor]].

## type_needs_neighbour
tip: A coupled patch type needs its neighbour patch

`cyclic`, `cyclicSlip` and the mapped types take their values from another patch. Choose the
neighbour in the [[help::patch_editor::WINDOW|patch editor]] before applying.

## uncoupled
tip: A patch is no longer coupled and has a plain type now

Its neighbour was changed to another type, or coupled with another patch, so this side was
given a plain type. Couple it again in the [[help::patch_editor::WINDOW|patch editor]] if
that is not what you meant.

## kept_entries_lost
tip: A patch lost entries kept from the file

gui4blockMesh keeps patch entries it doesn't model, but only for the type they were written
for. The patch's type changed, so they were dropped. Undo brings them back.

## name_taken
tip: Another patch has that name

Patch names must be unique. Choose another name, or put the faces into the existing patch.
