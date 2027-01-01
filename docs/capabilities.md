# Capabilities

_Last changed: 2026-12-25_

What gui4blockMesh does today, what is coming and what is not planned. Dictionaries follow
OpenFOAM 14 (Foundation).

✅ Available · 🔜 Coming · ⛔ Not planned

## Platforms

| | Status | Notes |
|---|---|---|
| Linux (x86-64) | ✅ | X11 or Wayland |
| Windows 10 and 11 (x86-64) | ✅ | DirectX 12, or OpenGL |
| macOS 11 or newer (Apple Silicon and Intel) | ✅ | Built as a universal, unsigned app for each release from 0.4.0 on; reported working by a Mac user (23 Dec 2026); OpenGL |
| Running without a dedicated graphics card | ✅ | Built-in graphics are enough |

## Reading and writing

| | Status | Notes |
|---|---|---|
| Open a `blockMeshDict`, a case folder, region dictionaries | ✅ | |
| Macros `$variables`, `#include`, `#calc`, `#neg` | ✅ | Variables and their `#calc` uses are kept; the rest is evaluated |
| openfoam.com `#eval` and `${{ }}` | ✅ | Evaluated, written as numbers |
| `#codeStream`, `#codeBlock` | ⛔ | Reported, not run |
| Export with check, backup and safe replace | ✅ | |
| Units and significant digits on export | ✅ | |
| Variables written back, used by coordinates, cell counts and dimensions; every number field takes them | ✅ | Meshed with OpenFOAM 14, also after changing a variable in the file; an export option writes numbers only |
| Export with variables or numbers only, as a preference and per export | ✅ | |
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
| Cells inside blocks: the worst ones outlined, by the Mesh quality dialog | ✅ |
| Colour-blind palettes, own patch colours, line and point sizes | 🔜 |

## Editing

| | Status |
|---|---|
| Undo and redo with history | ✅ |
| Steps of every edit and of an opened file, as a tree or a list: change their values, suppress, hide | ✅ |
| Click and box selection with filters | ✅ |
| Lasso selection | 🔜 |
| Move, rotate, scale with locks, snapping and typed values | ✅ |
| Create vertices, edges, faces, blocks; extrude | ✅ |
| Cell counts and grading, multi-grading, wall refinement, with a preview before Apply | ✅ |
| Typed positions, block lengths and cell counts of the picked element | ✅ |
| Edge shapes: arc, spline, poly-line, B-spline, projection | ✅ |
| Relations, locks and anchored points | ✅ |
| Pattern (mirror, linear, polar), merge, subdivide, join, split, templates, reorder | ✅ |
| Templates in groups (building blocks, benchmark cases, applications, techniques) with a turning preview of the mesh on hover | ✅ |
| Templates: pipe bend, T-junction of square ducts; benchmarks: lid-driven cavity, backward-facing step, flat plate, DFG cylinder in a channel, NACA 0012 C-grid | ✅ |
| Benchmarks, second set: square cylinder, wall-mounted cube, bump in channel, planar and conical diffuser, FDA nozzle, dam break, Sod shock tube, forward-facing step at Mach 3 | ✅ |
| Building blocks: annulus, reducer, duct with rounded corners, sphere, torus; techniques: boundary-layer channel, curved edges, periodic channel; applications: Venturi tube, orifice plate, Laval nozzle, labyrinth seal, rib-roughened channel, wind tunnel with a model | ✅ |
| Turbomachinery benchmarks: one blade passage of NASA Rotor 37 and of NASA Rotor 67 (H-grid, cyclic sides, no tip gap) | ✅ |
| More templates (7 planned, listed greyed in the window); the rotors with their tip gap | 🔜 |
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
| Import STEP files with assemblies, STL and OBJ files, in their unit | ✅ | STEP is converted to triangles, as finely as asked |
| Geometry: curves (`projectCurve`), other searchable types | 🔜 | Kept in the dictionary, not shown |
| Projecting points and faces from the GUI | 🔜 | Edges can be projected today |

## Checks

| | Status |
|---|---|
| Errors blockMesh would stop on, before export | ✅ |
| Cell quality warnings (growth, size jumps, twisted blocks) | ✅ |
| Mesh quality as checkMesh reports it: non-orthogonality, skewness, aspect ratio, volumes, while you edit | ✅ |
| Checks of coupled patches as OpenFOAM 14 does them | ✅ |
| Cyclic pairs that do not match cell by cell, wedges that are not flat, pairs to merge that lie apart | ✅ |
| Blocks that overlap | 🔜 |

## Interface

| | Status |
|---|---|
| Preferences, themes with high contrast, units | ✅ |
| Keymaps: gui4blockMesh, Blender, ParaView, own keys | ✅ |
| German interface: menus, help, reports and status bar | ✅ |
| German user documentation: generated pages (tools, reference, glossary, reports, keys) | ✅ |
| German pictures and hand-written pages (getting started, workflows) | ✅ |
| Built-in help: a tip on every control, a longer hint, the Help window (`F1`), a glossary and an explanation of every report | ✅ |
| Side panel: legend, tools, the picked element with its values and hierarchy, dialogs, relations | ✅ |
| Right-click menus for blocks, the up axis and units; interface scale | ✅ |
| Inventory: every element, by type or as a tree | ✅ |
| Hide and show single elements from the inventory | 🔜 |
| Warnings that clear when their cause is fixed, or are dismissed by hand | ✅ |
| Variables and expressions of the dictionary as an editable list, kept on writing | ✅ |
| Tutorials in English and German, with their finished cases | ✅ |
| Relations for CFD: face area (fixed, equal, ratio) and length ratio | ✅ |
| Relations for CFD: wall spacing, wedge and periodic pairs | 🔜 |

## Not planned

| | Why |
|---|---|
| Running blockMesh or other OpenFOAM programs from the GUI | gui4blockMesh writes dictionaries; meshing stays in OpenFOAM |
| Editing meshes read from `constant/polyMesh` | They are not built from blocks |
| Point meshing | The focus is volume and surface meshes for CFD |
| Running `#codeStream` and `#codeBlock` | They need OpenFOAM's compiler setup |
