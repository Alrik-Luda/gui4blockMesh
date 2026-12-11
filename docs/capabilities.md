# Capabilities

_Last changed: 2026-12-11_

What gui4blockMesh does today, what is coming and what is not planned. Dictionaries follow
OpenFOAM 14 (Foundation).

✅ Available · 🔜 Coming · ⛔ Not planned

## Platforms

| | Status | Notes |
|---|---|---|
| Linux (x86-64) | ✅ | X11 or Wayland |
| Windows 10 and 11 (x86-64) | ✅ | DirectX 12, or OpenGL |
| macOS | 🔜 | Not built or tested yet |
| Running without a dedicated graphics card | ✅ | Built-in graphics are enough |

## Reading and writing

| | Status | Notes |
|---|---|---|
| Open a `blockMeshDict`, a case folder, region dictionaries | ✅ | |
| Macros `$variables`, `#include`, `#calc`, `#neg` | ✅ | Evaluated on reading |
| openfoam.com `#eval` and `${{ }}` | ✅ | Evaluated, written as numbers |
| `#codeStream`, `#codeBlock` | ⛔ | Reported, not run |
| Export with check, backup and safe replace | ✅ | |
| Units and significant digits on export | ✅ | |
| Write macros and variables back (with a variable library) | 🔜 | Exported as plain numbers today |
| Keep comments of the original file | 🔜 | Dropped on export today, with a warning |
| Autosave of unexported work, restored on the next opening after a crash | ✅ | |
| Save and reopen work as a project | 🔜 | |
| New empty dictionary (File > New, welcome screen) | ✅ | |
| Read a mesh from `constant/polyMesh` | 🔜 | View only, no editing |
| ESI OpenFOAM (openfoam.com) dialect | 🔜 | |

## Viewing

| | Status |
|---|---|
| 3D view, quad view, orthographic, view cube and view ball | ✅ |
| Skeleton, Surface and X-ray display modes | ✅ |
| Cell divisions with grading, colour by patch or region | ✅ |
| Geometry surfaces and projection preview | ✅ |
| Origin and world axes | ✅ |
| Cells inside blocks | 🔜 |
| Colour-blind palettes, own patch colours, line and point sizes | 🔜 |

## Editing

| | Status |
|---|---|
| Undo and redo with history | ✅ |
| Click and box selection with filters | ✅ |
| Lasso selection | 🔜 |
| Move, rotate, scale with locks, snapping and typed values | ✅ |
| Create vertices, edges, faces, blocks; extrude | ✅ |
| Cell counts and grading, multi-grading, wall refinement, with a preview before Apply | ✅ |
| Typed positions, block lengths and cell counts of the picked element | ✅ |
| Edge shapes: arc, spline, poly-line, B-spline, projection | ✅ |
| Relations, locks and anchored points | ✅ |
| Pattern (mirror, linear, polar), merge, subdivide, join, split, templates, reorder | ✅ |
| 2D editing in a plane | 🔜 |
| Closing loose edges into faces after the fact | 🔜 |

## Patches and geometry

| | Status | Notes |
|---|---|---|
| Patches, groups, regions (cell zones) | ✅ | |
| Coupled and mapped patches (`cyclic`, `mapped…`) | ✅ | |
| Non-conformal couples | ✅ | |
| Boundary conditions per patch type | 🔜 | |
| Geometry: box, sphere, cylinder, plane, STL, OBJ | ✅ | |
| Geometry: STEP files, curves (`projectCurve`), other searchable types | 🔜 | Kept in the dictionary, not shown |
| Projecting points and faces from the GUI | 🔜 | Edges can be projected today |

## Checks

| | Status |
|---|---|
| Errors blockMesh would stop on, before export | ✅ |
| Cell quality warnings (growth, size jumps, twisted blocks) | ✅ |
| Checks of coupled patches as OpenFOAM 14 does them | ✅ |

## Interface

| | Status |
|---|---|
| Preferences, themes with high contrast, units | ✅ |
| Keymaps: gui4blockMesh, Blender, ParaView, own keys | ✅ |
| Languages other than English | 🔜 |
| Built-in help: a tip on every control, a longer hint, the Help window (`F1`), a glossary and an explanation of every report | ✅ |
| Side panel: legend, tools, the picked element with its values and hierarchy, dialogs, relations | ✅ |
| Right-click menus for blocks, the up axis and units; interface scale | ✅ |
| Outliner (every element as a tree) and creation history | 🔜 |

## Not planned

| | Why |
|---|---|
| Running blockMesh or other OpenFOAM programs from the GUI | gui4blockMesh writes dictionaries; meshing stays in OpenFOAM |
| Editing meshes read from `constant/polyMesh` | They are not built from blocks |
| Point meshing | The focus is volume and surface meshes for CFD |
| Running `#codeStream` and `#codeBlock` | They need OpenFOAM's compiler setup |
