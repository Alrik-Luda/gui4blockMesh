# Glossary

The terms other help texts link to instead of explaining them again. Every entry needs a
body. The OpenFOAM statements are checked against the OpenFOAM 14 (Foundation) source.

## blockmeshdict
title: blockMeshDict
tip: The dictionary blockMesh reads to build the mesh

The blockMeshDict describes the mesh as a few large blocks. blockMesh fills every block
with cells and writes the mesh to `constant/polyMesh`. It lies in `system/blockMeshDict`, or
in `system/<region>/blockMeshDict` for one [[help::glossary::MESH_REGION|mesh region]] of a
multi-region case.

gui4blockMesh reads the dictionary, lets you change it by pointing and clicking, and writes
it back. Comments that start with `// gui4blockMesh` keep what OpenFOAM has no keyword
for, such as [[help::glossary::RELATION|relations]]. blockMesh ignores them.

## point
title: Point
tip: A corner of one or more blocks; called a vertex in the dictionary

A point is an entry of the `vertices` list. Blocks, faces and edges name their points by
their number in that list, counted from 0.

A point can also be projected onto [[help::glossary::GEOMETRY|geometry]]: blockMesh then
moves it onto the surface before it builds the blocks.

## block
title: Block
tip: A hexahedron of eight points that blockMesh fills with cells

A block is written as `hex`, followed by its eight points, an optional
[[help::glossary::CELL_ZONE|region]] name, the
[[help::glossary::CELL_COUNT|cell counts]] in its three directions and its
[[help::glossary::GRADING|grading]].

The order of the points sets the block's directions. Points 0 to 3 are the bottom face
and 4 to 7 the top face, each going round the same way. The first direction runs from point 0
to 1, the second from 0 to 3, the third from 0 to 4. The three directions must form a
right-handed system. A block whose faces point inwards is inside out, and blockMesh stops
on it.

Blocks that touch must share their points. Faces on top of each other with different
points are not joined: they stay two faces of the boundary.

## block_direction
title: Block direction
tip: One of the three directions of a block, set by the order of its points

Each block has three directions of its own: from its point 0 to point 1, from 0 to 3
and from 0 to 4. They need not line up with x, y and z, and neighbouring blocks may
number them differently.

[[help::glossary::CELL_COUNT|Cell counts]] and
[[help::glossary::GRADING|grading]] belong to a direction. Neighbouring blocks must
agree along every edge they share, so a change runs on through all the blocks
connected along that direction.

## edge
title: Edge
tip: The line between two points of a block: straight unless it has a shape

Every block has twelve edges, four in each of its
[[help::glossary::BLOCK_DIRECTION|directions]]. An edge is straight unless the
`edges` list gives it a shape between the same two points: `arc`, `spline`, `polyLine`,
`BSpline`, or `project` onto [[help::glossary::GEOMETRY|geometry]].

An arc is given by a point it passes through, or by its angle and the axis of its
circle. Where that axis is not at right angles to the line between the end points, the
arc becomes part of a helix.

The shape applies wherever the two points are joined, in every block that shares the edge.

## face
title: Face
tip: Four points of a block; on the boundary it belongs to a patch

A face is one side of a block. Faces between two blocks lie inside the mesh. Faces with
a block on one side only form the boundary, and each of them belongs to a
[[help::glossary::PATCH|patch]]. Faces that no patch names go to the
[[help::glossary::DEFAULT_PATCH|default patch]].

A face can also be projected onto [[help::glossary::GEOMETRY|geometry]], so that its
inner points lie on a curved surface.

## cell_count
title: Cell count
tip: How many cells a block has in one direction

Every block has three cell counts, one per
[[help::glossary::BLOCK_DIRECTION|direction]]. All blocks that share an edge must
have the same count along it, or the cells would not meet.

How the cells are spread along the edge is set by its
[[help::glossary::GRADING|grading]].

## grading
title: Grading
tip: How the cells are spread along an edge: even, or growing toward one end

Without grading, all cells along an edge are the same size. Grading makes them grow or
shrink from one end to the other, so that cells can be small where the flow changes
quickly, such as near a wall, and larger elsewhere.

The grading of each edge is one [[help::glossary::EXPANSION_RATIO|expansion ratio]],
or a list of [[help::glossary::GRADING_SEGMENT|segments]] that each have their own.
A block writes its grading as
[[help::glossary::SIMPLE_EDGE_GRADING|simpleGrading or edgeGrading]].

## expansion_ratio
title: Expansion ratio
tip: The size of the last cell along an edge over the size of the first

An expansion ratio of 1 gives cells of even size. A ratio of 5 makes the last cell five
times as long as the first, and a ratio of 0.2 does the opposite. The cells in between grow
by the same factor from one to the next.

"First" and "last" follow the edge's
[[help::glossary::BLOCK_DIRECTION|block direction]]: from point 0 toward point 1,
3 or 4.

In the dictionary the ratio must be a positive number. In gui4blockMesh you can type a
negative number for the inverse: -5 is written as 0.2.

## grading_segment
title: Grading segment
tip: A part of an edge with its own share of the length, of the cells and its own ratio

A segment is written as three numbers: its share of the length, its share of the cells
and its [[help::glossary::EXPANSION_RATIO|expansion ratio]]. Segments let one edge
have small cells at both ends and a uniform core, for example.

blockMesh scales the length shares and the cell shares so that each adds up to 1. The
number of cells in a segment is its share of the cells, rounded. The segment with the
largest share gets whatever is left over from the rounding.

If the edge has fewer cells than segments, blockMesh ignores the segments and spreads
the cells evenly.

## simple_edge_grading
title: simpleGrading and edgeGrading
tip: The two ways a block writes its grading: one per direction, or one per edge

`simpleGrading` gives three gradings, one for each
[[help::glossary::BLOCK_DIRECTION|direction]], and every edge in that direction
gets it. `edgeGrading` gives twelve, one per edge: first the four edges of the first
direction (points 0–1, 3–2, 7–6, 4–5), then the second (0–3, 1–2, 5–6, 4–7), then the third
(0–4, 1–5, 2–6, 3–7).

A dictionary keeps the form it was read with. Once you change a block's grading,
gui4blockMesh writes `simpleGrading` if the four edges of each direction agree, and
`edgeGrading` if they don't.

## patch
title: Patch
tip: A named group of boundary faces with a type

A patch collects [[help::glossary::FACE|boundary faces]] under a name, so that the
boundary conditions of a case can refer to it. Each patch has a
[[help::glossary::PATCH_TYPE|type]] and can belong to groups (`inGroups`).

Patches are written in the `boundary` list, each with its type and faces. The older
`patches` list is still read, but OpenFOAM 14 says it is deprecated.

## patch_type
title: Patch type
tip: What kind of boundary a patch is: patch, wall, empty, symmetryPlane, cyclic, …

The type tells OpenFOAM what a patch is, beyond its boundary conditions:

`patch` is a plain boundary such as an inlet or outlet. `wall` is a solid wall, which
wall functions and wall distances look for. `empty` marks the faces a 2D case does not
solve in. `symmetryPlane` and `symmetry` are mirror planes, the first flat. `wedge` is one
side of a thin slice of an axisymmetric case.

`cyclic` and `cyclicSlip` join two patches into one periodic boundary.
[[help::glossary::COUPLED_PATCH|Mapped]] types take values from another patch or region.

## default_patch
title: Default patch
tip: Where blockMesh puts the boundary faces that no patch names

Boundary faces that no [[help::glossary::PATCH|patch]] lists go into one more patch,
the default patch. Unless the `defaultPatch` entry says otherwise, it is named
`defaultFaces` and has the type `empty`.

OpenFOAM 14 warns when faces end up there and the dictionary gives the default patch no
type. A later version will stop on it. Give every face a patch, or set the type: `patch`
for a background mesh for snappyHexMesh, `empty` for the front and back of a 2D mesh.

## cell_zone
title: Region (cell zone)
tip: Region: a named group of blocks whose cells form a cell zone

In gui4blockMesh a region is a name given to blocks. blockMesh puts their cells into a
cell zone of that name, which solvers and utilities can use, for example for a porous
zone or a rotating part.

It is not a [[help::glossary::MESH_REGION|mesh region]]: all blocks still form a
single mesh. A block has at most one region; blocks without one belong to no cell zone.

## mesh_region
title: Mesh region
tip: A separate mesh of a multi-region case, with its own blockMeshDict

Multi-region cases, such as a fluid and a solid that exchange heat, have one mesh per
region. Each region's blockMeshDict lies in `system/<region>/`, and blockMesh builds it
with `-region <region>`.

gui4blockMesh opens one blockMeshDict at a time. A
[[help::glossary::CELL_ZONE|region]] in gui4blockMesh, the name given to blocks, is a
cell zone inside one mesh.

## scale
title: Scale
tip: The factor every point is multiplied by: convertToMeters, scale or units

The dictionary can give its points in any unit and name one factor that turns them into
metres: `convertToMeters` or `scale` (the same thing), or `units`. Only one of the three
may be given.

gui4blockMesh keeps all lengths in metres and shows them in the display unit of the
preferences. On export it writes the keyword the dictionary had, unless you choose another
one in the export dialog.

## geometry
title: Geometry
tip: Surfaces that points, edges and faces can be projected onto

The `geometry` entry names surfaces: simple shapes such as a box, sphere, cylinder or
plane, or surface files such as STL and OBJ. A [[help::glossary::POINT|point]],
[[help::glossary::EDGE|edge]] or [[help::glossary::FACE|face]] marked as
projected is moved onto them when blockMesh builds the mesh. An edge can also follow the
line where two surfaces meet.

Only the projected elements follow the surface. Everything else stays where the points
put it.

## coupled_patch
title: Coupled patch
tip: A patch that takes values from another patch: cyclic, mapped, or a non-conformal couple

Coupled patches join two parts of the boundary. `cyclic` patches pair their faces one to
one, with a transform such as a rotation or a shift between them. Mapped patches
(`mapped`, `mappedWall`, `mappedInternal`, `mappedExtrudedWall`) take values from another
patch or region, also across a mesh region boundary.

Where the faces of the two sides do not match, OpenFOAM 14 joins them after blockMesh with
createNonConformalCouples. gui4blockMesh writes its dictionary beside the blockMeshDict.

## relation
title: Relation
tip: A rule between points and edges that every edit keeps true, as in a CAD sketch

A relation ties points and edges together: parallel, perpendicular, equal length,
tangent, concentric and others. The first element you pick is the
reference, which stays; the others follow it. Every edit keeps all relations true, or
is refused with the reason.

Relations are not part of OpenFOAM. gui4blockMesh writes them into the blockMeshDict as
comments, so they come back when you open the file again.

## lock
title: Lock
tip: Holds an element in place, in all directions or along chosen axes

A locked point, edge or face does not move, not by your own edits and not through a
[[help::glossary::RELATION|relation]]. A lock can hold all directions or only
some axes.

## anchor
title: Anchor
tip: A point that relations never move; only you do

Relations move followers to keep themselves true, but never an anchored point. Points you
type in or snap to something are anchored by themselves, so that a relation does not pull
them away from where you put them; the Editing page of the
[[help::preferences::WINDOW|Preferences]] can turn that off.

Unlike a [[help::glossary::LOCK|lock]], an anchor does not stop your own edits.

## degrees_of_freedom
title: Degrees of freedom
tip: How far points can still move without breaking a relation or a lock

Each point can move in three directions. Every
[[help::glossary::RELATION|relation]] and [[help::glossary::LOCK|lock]] takes some of
them away. What is left is shown as the degrees of freedom.

A part is fully defined when a chain of relations leads from it back to a lock or an
[[help::glossary::ANCHOR|anchored]] point.

## implied_element
title: Implied element
tip: An edge, face or block whose points are all selected; drawn dashed or cross-hatched

Selecting all the points of a face also selects the face, as an implied element. The same
holds for edges and blocks. Implied edges are drawn dashed, and implied faces
cross-hatched. Tools that work on everything selected include implied
elements. Tools that work on one kind, such as assigning a patch or extruding, use only
what you picked yourself.

Implied elements can be turned into properly selected ones.

## stack
title: Stack
tip: Elements that lie exactly on top of each other, marked with a small ring

Where several points, edges or faces lie in the same place, a click cannot tell which is
meant. A small ring marks the place. Rest the pointer on it to choose one.

Stacks are normal at an interface, where two blocks have faces of their own on top of
each other. Elsewhere they often show points that should be merged.

## report
title: Report
tip: A finding of the checks: an error, a warning or a note

The model is checked as you edit. An error is something blockMesh would stop on. A
warning is something blockMesh accepts but that usually gives a poor or unintended mesh,
such as cells that grow too fast. A note is information only.

Click a report to select its element and bring it into view.

## template
title: Template
tip: A ready-made mesh such as a channel or an O-grid, filled in with your sizes

A template builds a complete set of blocks with patches from a few sizes that you type in:
a box, a channel, O-grids or an axisymmetric wedge. The result is an ordinary mesh
that you can then edit like any other.

## non_orthogonality
title: Non-orthogonality
tip: The angle between a face and the line joining the centres of its two cells; best near 0°

Where two cells meet, the line between their centres should cross their common face at a right
angle. The non-orthogonality is how far the line leans away from that. At 0° the solver's
gradients across the face are at their most accurate; above 70° most cases need extra
correctors or become unstable, and above 90° checkMesh fails the mesh.

It comes from sheared blocks, from curved edges that bend one side of a block only, and from
neighbours of very different shape. Move the corners so that the block's edges meet nearer to
right angles.

## skewness
title: Skewness
tip: How far the line joining two cells misses the centre of their face; best near 0

The solver takes the value on a face from the line between the centres of its two cells. The
skewness is how far that line passes beside the centre of the face, measured against the size
of the face there. checkMesh fails a mesh with a skewness over 4.

It comes from cells whose sizes or directions change abruptly from one to the next, such as at
a sharp bend with few cells.

## aspect_ratio
title: Aspect ratio
tip: How much longer a cell is than it is thin

A cube has an aspect ratio of 1. Long, thin cells are fine where the flow runs along them, as in a
boundary layer, but slow the solver down elsewhere. checkMesh fails a mesh with an aspect ratio
over 1000. In a two-dimensional case only the two solved directions count.

Change it with the [[help::glossary::CELL_COUNT|cell counts]] and the
[[help::glossary::GRADING|grading]] of the block.
