# Changelog

_Last changed: 2026-12-11_

All notable changes, newest first. Versions follow [semantic versioning](https://semver.org);
before 1.0, minor versions may change behaviour.

## [0.3.0] - 2026-12-11

- Side panel on the right: the legend, the tools in rows by family (Select, Transform
  mode, Transform, Pattern, Assign, with the selection mode), the open dialog, and
  Relations and locks. View > Side panel switches it off; dialogs then float as before.
- Element section in the side panel: the one picked point, edge, face or block with its
  values to type in, such as a point's position or a block's point 0 and its lengths along
  x1, x2 and x3, and with what it is made of and part of as lists you can click through.
- The Element section takes over Edit block, Edit face and Edit edge: their cell counts,
  grading, patch and edge shape are edited there. Changes there are previewed in the view
  and wait for Apply; Cancel, Esc or picking another element drops them.
- Every dialog in the side panel has the same frame, a title over a line and no close
  button, and sits above the Element section. Tool options close with their tool; the
  other dialogs with Cancel or Close.
- Grading preview before Apply, and resizable windows.
- Right-click menus for blocks, the up axis and the units; interface scale in Preferences.
- Lengths always name their unit; metres are the default unless the dictionary or your
  preferences say otherwise.
- Relations in labelled rows, with In plane, face Tangent and Collinear, Length and
  Radius; relation badges in the Relations window.
- Transform mode row: Geometry or Pivot. While the pivot is edited only Move is available.
- Origin and world axes in the view, each switched under Display.
- Replicate is now called Pattern, and every tool has one name across menus, panel and
  help.
- A new tutorial: a small turbine in a pipe, built with relations.
- Corrected: box selection missed blocks partly hidden behind others in Surface mode.
- Corrected: extruding faces with curved edges straightened them, curved edges did not
  lie in their plane, and thin curved faces or deep scenes could be drawn wrongly.

## [0.2.0] - 2026-12-02

- Built-in help: a tip on every control, a longer hint when the pointer rests on it, and
  the full text in the Help window (`F1` on what is under the pointer, or Help >
  Contents), with a glossary and an explanation of every report.
- Unexported work is autosaved every few minutes and when you close the dictionary, open
  another or quit; the next time the dictionary is opened, it offers to restore the work
  or discard it. Closing or quitting no longer loses unexported changes.
- User documentation: a new "Create a basic mesh" workflow, pictures of every tool and
  workflow step, and the Tools, Reference, Glossary and Reports pages, made from the
  built-in help so that they say what the program says.
- Every text of the interface comes from one place, as a start for other languages.
- Corrected: the help said that dragging the point of an arc or spline bends the curve.
  The drag slides the point along the curve; to reshape it, move the point with the move
  tool.

## [0.1.0] - 2026-11-30

The first public release, for Linux and Windows.

- Start a new dictionary, empty or from a template.
- Read OpenFOAM 14 `blockMeshDict` files, case folders and region dictionaries, with
  macros and geometry files (STL, OBJ).
- View in 3D and in a quad view, in Skeleton, Surface and X-ray modes, with cell divisions,
  patch and region colours and the projection preview.
- Edit: create, extrude, move, rotate, scale, delete; cell counts and grading; edge shapes;
  relations, locks and anchored points; replicate, merge, subdivide, join, split,
  templates and vertex reordering.
- Patches, groups and regions; coupled and mapped patches; non-conformal couples.
- Checks while editing, with the errors blockMesh would stop on.
- Export with a check, a backup of the replaced file and a safe replace.
- Preferences with units, themes and keymaps (gui4blockMesh, Blender, ParaView, own keys).

See [capabilities](docs/capabilities.md) for what is coming.
