# Inventory

Tips and documentation of the side panel's Inventory section.

## window
title: Inventory
tip: Every element of the model, by type or as a tree, and what is not in any block

The Inventory section at the bottom of the side panel lists the whole model, so that no
element goes missing. It starts collapsed; click its heading to open it. Its first line counts the points, edges, faces and blocks; if some of
them are in no block, a second line says how many. blockMesh meshes blocks only, so a
point, edge or face that is in no block is either the start of something not finished yet
(a face not extruded yet) or left over.

By type lists the points, edges, faces, blocks, patches and regions, each in a folding list.
Elements in no block are marked, and the heading of their list counts them.

By hierarchy shows the model as a tree: each region holds its blocks, a block its faces, a
face its edges and an edge its two points. Patches hold their faces in the same way. Not in
a block holds the points, edges and faces that are in no block.

Resting the pointer on an entry lights it up in the view, clicking it picks it (the Element
section above then shows it), and Shift and click adds it to the picked elements or takes it
out. Picked elements are highlighted in the lists. The section scrolls on its own when the
lists are long.

## by_type
tip: List every element by its type: points, edges, faces, blocks, patches, regions

## by_hierarchy
tip: Show the model as a tree: regions hold blocks, blocks faces, faces edges, edges points
