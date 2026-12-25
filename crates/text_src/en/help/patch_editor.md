# Patch editor

Tips, hints and documentation of the patch editor and the Assign patch and Assign region
windows.

## couple_both_sides
tip: The neighbour gets the same type naming this patch, with the inverse transform; a former partner is freed
hint: Without it, give the neighbour a matching type yourself: OpenFOAM 14 stops when a cyclic's neighbour is not cyclic, or when the two transforms disagree.

## work_out
tip: Fills in the transform OpenFOAM 14 finds from the faces of the two patches (keeping a given axis and centre)
hint: OpenFOAM checks that the transform carries the centre of one side onto the centre of the other. The checks here do the same before you export.

## work_out_disabled
tip: Pick the neighbour patch in this mesh first

## neighbour_region
tip: neighbourRegion: the region the values come from; empty for this mesh
hint: A mesh region of a multi-region case, such as the solid next to this fluid. Its patch is then chosen under "patch of that region".

## type_patch
tip: A plain boundary: inlets, outlets, open sides.

## type_wall
tip: A wall (wall functions and wall distance use it).

## type_empty
tip: The front and back of a 2D mesh (one cell across).
hint: Give it every face parallel to the plane of the flow, on both sides; the mesh is one cell thick between them.

## type_symmetry_plane
title: symmetryPlane
tip: A flat plane of symmetry.

## type_symmetry
tip: Symmetry on a surface that need not be flat.

## type_wedge
tip: The sides of an axisymmetric wedge (one cell across).
hint: Two wedge patches, one on each side of a thin slice of a few degrees about the axis; the mesh is one cell thick around it.

## type_cyclic
tip: Couples its faces one to one with the neighbour patch's, through a transform: periodic sides, or a coincident interface for a fan or baffle jump.
hint: Both patches need the same number of faces. With the transform set to automatic, OpenFOAM works out the rotation or shift between them from their faces.

## type_cyclic_slip
title: cyclicSlip
tip: A cyclic whose points slide along the interface when the mesh moves.

## type_mapped
tip: Takes values from another patch (here or in another region), such as a recycled inlet.
hint: Name the neighbour patch, and its region when it lies in another mesh.

## type_mapped_wall
title: mappedWall
tip: A wall that exchanges values with another patch: coupled walls between regions or the two sides of a thermal baffle.

## type_mapped_internal
title: mappedInternal
tip: Takes values from the cells at an offset from its faces, such as a developed inlet.

## type_mapped_extruded_wall
title: mappedExtrudedWall
tip: A wall coupled with a region extruded from it (a film or a thermal baffle region).

## type_other
tip: Any other OpenFOAM 14 type word, written as typed.

## window
title: Patch editor
tip: The name, type and groups of one patch
needs: The patch, and a free name if you change it; a coupled type also needs the partner
  patch. The step needs the patch.

The patch editor changes one [[help::glossary::PATCH|patch]]: its name, its
[[help::glossary::PATCH_TYPE|type]] and the groups it belongs to. Open it from the legend:
right-click a patch row and choose Edit…. For the
[[help::glossary::DEFAULT_PATCH|default patch]] it sets the name and type that faces in no
patch get. The same menu deletes a patch; its faces then go to the default patch.

A name must be a single word, and no other patch may have it.

[[help::glossary::COUPLED_PATCH|Coupled and mapped types]] need more than the type word.
`cyclic` and `cyclicSlip` name their neighbour patch and the transform between the two
sides: automatic, none, rotational or translational. "Work out from the geometry" fills in
the rotation or shift that OpenFOAM 14 would find from the faces. "Couple both sides" gives
the neighbour the matching type, naming this patch, with the inverse transform, in the same
step. The mapped types name the region and patch their values come from; `mappedInternal`
samples the cells at a distance along the normals or at an offset, and
`mappedExtrudedWall` says which side is the extruded region.

Lengths are typed in the display unit. Apply makes all of it a single step to undo.

## new_group_window
title: New group
tip: Name a new group for the patches it was opened for

Patches can belong to groups (`inGroups`), so that a case can set boundary conditions for
the whole group at once instead of patch by patch. This window names a new group for the
patches it was opened for: from a patch row in the legend, or from the right-click menu on
faces in the Assign patch window, where it takes the patches of the picked faces.

A group name is one word: if you type more, the first word is taken. Assign makes it a
single step to undo.

## assign_patch_window
title: Assign patch
tip: Put the picked faces into a patch

Assign patch puts boundary [[help::glossary::FACE|faces]] into
[[help::glossary::PATCH|patches]]. Open it with [[help::command::mesh::ASSIGN_PATCH]]: the
selection filter switches to faces, and the window stays open while you pick faces as
usual, by clicking or with a box.

Choose the target: an existing patch, or "New patch…", which asks for a name, a
[[help::glossary::PATCH_TYPE|type]] and groups. [[help::command::assign::ASSIGN]] puts all
picked faces into the target. [[help::command::assign::UNASSIGN]] takes them out of their
patches, so they go to the [[help::glossary::DEFAULT_PATCH|default patch]].
[[help::command::assign::NEW]] starts a new patch at its name field.

Faces between two blocks lie inside the mesh and can't belong to a patch: the window
counts them and leaves them out. Right-clicking a face gives the same actions as a menu,
and also puts the patches of the picked faces into a group.

Every assignment is a single step to undo, and the checks run at once.
[[help::command::mesh::ASSIGN_PATCH]] again closes the window.

## assign_region_window
title: Assign region
tip: Put the picked blocks into a region

Assign region puts [[help::glossary::BLOCK|blocks]] into
[[help::glossary::CELL_ZONE|regions]]; blockMesh writes each region as a cell zone. Open it
with [[help::command::mesh::ASSIGN_REGION]]: the selection filter switches to blocks, and
the window stays open while you pick blocks as usual.

Choose the target: an existing region, or "New region…" with a name of a single word.
[[help::command::assign::ASSIGN]] puts all picked blocks into it, and
[[help::command::assign::UNASSIGN]] takes them out, so they belong to no region.
[[help::command::assign::NEW]] starts a new region at its name field.

The region row of the block editor does the same for one block. Every assignment is a
single step to undo. [[help::command::mesh::ASSIGN_REGION]] again closes the window.
