# Tutorials

_Last changed: 2026-12-25_

Eight meshes from start to finish. Each ends in a dictionary that blockMesh of OpenFOAM 14
turns into a mesh checkMesh accepts. Do the first one first; after it, take them in any order.

| | Tutorial | Time | You learn |
|---|---|---|---|
| 1 | [A backward-facing step](1-backward-step.md) | 20 min | Blocks, extruding, cells toward the walls, patches, changing a step |
| 2 | [A pipe bend with wall layers](2-pipe-bend.md) | 20 min | Templates, O-grids, the first cell at a wall, Revolve |
| 3 | [Flow past a cylinder](3-cylinder.md) | 25 min | Points and faces, arcs from a revolved point, a ring of blocks |
| 4 | [An aerofoil in a C-grid](4-aerofoil.md) | 40 min | Splines, mirroring, grading edge by edge |
| 5 | [A nozzle with variables](5-nozzle.md) | 30 min | Variables and expressions, axisymmetric wedges, one mesh for many sizes |
| 6 | [Repairing a dictionary](6-repair.md) | 15 min | Reading the reports, putting a file right |
| 7 | [A CAD part](7-cad-part.md) | 30 min | Importing a STEP file, projecting edges onto it |
| 8 | [A small turbine](8-turbine.md) | 2 h | Relations, tangents, patterns, regions, non-conformal couples |

The finished cases are in [`docs/user/examples`](../../examples). Each keeps its steps, so you
can open one, click through the list on the left and compare.

## What they all assume

- **The keys** are those of the default keymap; every command is also in the menus.
  [Getting started](../getting-started.md) explains the view and the mouse.
- **A new case:** `Ctrl+N`, go to a new folder with a `system` folder in it, and Create.
- **Units:** Edit > Preferences… (`Ctrl+Comma`), page General: set **Display unit** and
  **Write-back unit** to the unit the tutorial names, right after making the dictionary.
- **A point at a place:** `Alt+V`, then type x, y and z into the step's dialog on the right,
  `Enter` or `Tab` after each. The tutorials write this as "make the point 17 0 −100".
- **Picking:** `0` to `4` choose what a click finds: anything, points, lines, faces, blocks.
  `Shift` and click adds to the picks. The tutorials write "pick the face" for `3` and a click.
- **A value applies when you leave its field.** The editors of blocks, faces and edges and the
  dialogs with an Apply button wait for that button.
- **A wrong turn:** `Ctrl+Z`, or click the step on the left and type another value.
