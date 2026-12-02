# Non-conformal couples

Tips, hints and documentation of the non-conformal couples.

## name
tip: createNonConformalCouples names the coupled patches <name>_on_<patch>
hint: One word, used by no other couple.

## window
title: Non-conformal couples
tip: Join patches whose faces do not match, after blockMesh has run

Non-conformal couples join two [[help::glossary::PATCH|patches]] whose faces need not match,
such as the sliding interface around a rotating part. OpenFOAM 14 does not do this in
blockMesh. blockMesh builds the two sides as plain `patch` or `wall`, and the utility
createNonConformalCouples couples them afterwards, from `createNonConformalCouplesDict`. The
export writes that dictionary beside the blockMeshDict. Open the window with
[[help::command::mesh::NON_CONFORMAL_COUPLES]].

The window lists the couples and edits one at a time: its name, the owner and neighbour
patches, and the transform that carries the neighbour onto the owner, which can be none,
rotational or translational, or worked out from the geometry. Each Add, Apply or Remove is a
single step to undo. Couples the window can't edit, such as those between mesh regions or
with patch fields, are kept as written and counted.

For a couple named `<name>`, the utility adds the patches `<name>_on_<owner>` and
`<name>_on_<neighbour>`. The case's fields get their conditions from
`#includeEtc "caseDicts/setConstraintTypes"`. [[help::command::mesh::SPLIT]] can make such a
pair of patches with their couple in one go.
