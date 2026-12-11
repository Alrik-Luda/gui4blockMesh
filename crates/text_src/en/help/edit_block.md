# Block editor

Tips, hints and documentation of the block editor.

## ratio
tip: Expansion ratio: the last cell over the first. A negative number is taken as the inverse: -2 gives 0.5
hint: The ratio is for the whole edge, not from one cell to the next: with 20 cells, a ratio of 10 makes each cell about 13 % longer than the one before. The line below the row shows the first and last cell size.

## cells_belong_to_direction
title: Cell count of an edge (shown only)
tip: The cell count belongs to the block's direction: set it in the block editor

## edge_by_edge
tip: The four edges are graded differently; kept as it is unless you choose one ratio or segments, or switch on edge grading

## segment_length
tip: Share of the length (blockMesh scales the shares to add up to 1)
hint: Shares of 1, 2 and 1 give a quarter, a half and a quarter of the length, the same as 0.25, 0.5 and 0.25.

## segment_cells
tip: Share of the cells (scaled like the lengths, then rounded)
hint: Shares of 1, 3 and 1 on 50 cells give 10, 30 and 10 cells. The segment with the largest share takes what the rounding leaves over.

## segment_no_cells
tip: blockMesh cannot place a segment without cells: give it a larger cell share or more cells
hint: With fewer cells than segments, blockMesh ignores the segments and spreads the cells evenly.

## segment_remove
title: 🗑 (a segment)
tip: Remove this segment

## segment_add
tip: Add a segment after the last, like it

## preset_start
tip: Small cells at the start, growing into a uniform core
hint: Type the first cell size to the left before you click. The start is the end at the block's point 0. Half of the cells grow from the first cell size to the size of the core, so the step into the core is smooth.

## preset_both
tip: Small cells at both ends, a uniform core in between
hint: Type the first cell size to the left before you click. Each end gets 30 % of the cells, growing from the first cell size to the size of the core, so the step into the core is smooth.

## preset_end
tip: Small cells at the end, growing out of a uniform core
hint: Type the first cell size to the left before you click. The end is the one away from the block's point 0. Half of the cells grow from the first cell size to the size of the core, so the step into the core is smooth.

## depth
tip: How far the extrusion reaches out of the faces
hint: Shown for blocks just made by extruding, while their faces stay picked. A new depth moves the outer faces of the extrusion as soon as you leave the field, without Apply.

## region
tip: The block's region, written as its cell zone; empty for none
hint: Blocks with the same region name end up in one cell zone. The name must be a single word.

## region_pick
title: Region list
tip: Choose an existing region

## edge_grading
tip: Grade each of the four edges of a direction on its own (edgeGrading); each edge carries over to the blocks sharing it
hint: Each direction then shows its four edges, named by their points, each with a row of its own. The cell count stays with the direction.

## steep_grading
tip: Neighbouring cells differ in size by more than {factor}: more cells or smaller ratios smooth it
hint: Cells that change size quickly from one to the next cost accuracy in most solvers. The checks report it as a note.

## window
title: Block editor
tip: Cell counts and grading of the picked block, in the Element section

The block editor, in the Element section of the [[help::side_panel::WINDOW|side panel]],
sets how a picked [[help::glossary::BLOCK|block]] is divided into cells:
the [[help::glossary::CELL_COUNT|cell count]] and the
[[help::glossary::GRADING|grading]] in each of its three
[[help::glossary::BLOCK_DIRECTION|directions]], x1, x2 and x3. It shows whenever one block
is picked;
[[help::command::create::EDIT_BLOCK]] and [[help::command::mesh::EDIT_ELEMENT]] pick the
selected block and bring the section into view. The picked block shows which way its
directions run. Its [[help::glossary::CELL_ZONE|region]] is set above the editor, in the
Element section, and applies at once.

Each direction is one row. With **one ratio**, a single
[[help::glossary::EXPANSION_RATIO|expansion ratio]] grades the whole direction. With
**segments**, the direction is cut into [[help::glossary::GRADING_SEGMENT|segments]], each
with its share of the length, its share of the cells and its own ratio. Under each row the
editor shows what blockMesh will make of it: how long the direction is, the first and last
cell size, and the cells of each segment.

To refine toward a wall, choose segments, type the first cell size after "refine with
first cell", and click start, end or both. The editor lays out segments that begin with
that size at the chosen ends and grow smoothly into a core of even cells. Start is the end
at the block's point 0. When neighbouring cells differ in size by more than the checks
allow, the row says how steep the steepest step is.

Cell counts and gradings belong to edges, and every block that shares an edge must agree
on it. A change therefore carries over to all the blocks connected along that direction;
the editor says how many follow. If two directions of this block are linked through its
neighbours, they need the same count and grading, and the editor tells you when they
don't.

**Edge grading** shows the four edges of each direction one by one, for a block whose edges
are graded differently ([[help::glossary::SIMPLE_EDGE_GRADING|edgeGrading]]). A direction
whose edges differ shows "edge by edge" and is kept as it is until you give it one ratio or
segments again.

Nothing changes in the mesh while you edit: the view previews the edit, and Apply and
Cancel appear below. Apply makes all of it a single step to undo. Cancel, [[help::command::tool::SELECT]], or picking
another element leaves the mesh as it was. Right after
[[help::command::create::EXTRUDE]], the editor also shows the depth of the extrusion, as
long as the new faces stay picked. A new depth takes effect as soon as you leave the field,
as a step of its own.

## preview
tip: Shows the cell counts and grading as edited in the view before Apply, with the cell divisions drawn
hint: Nothing changes until Apply; Cancel or clearing the box shows the mesh as it is again. The same box is in the face editor.
