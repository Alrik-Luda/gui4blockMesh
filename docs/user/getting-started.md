# Getting started

_Last changed: 2026-11-30_

## Installing

There is nothing to install: unpack the archive and start the program.

**Windows:** unzip `gui4blockMesh-windows-x86_64.zip` and double-click `gui4blockMesh.exe`.
The program is not signed, so Windows SmartScreen may warn about it the first time; choose
"More info", then "Run anyway". The program draws with DirectX 12, or OpenGL where that is
not available.

**Linux:** unpack and start it from a terminal:

```sh
tar -xzf gui4blockMesh-linux-x86_64.tar.gz
./gui4blockMesh
```

It needs X11 or Wayland, and graphics drivers with Vulkan or OpenGL (Mesa provides both).

`gui4blockMesh path/to/blockMeshDict` opens a dictionary directly; `--version` prints the
version.

## The first start

The welcome screen offers to open a dictionary, open a case folder, or start a new one,
empty or from a template; it also lists the dictionaries you opened recently.

- **Open a dictionary** (`Ctrl+O`): any `blockMeshDict`.
- **Open a case folder** (`Ctrl+Shift+O`): choose the folder that holds `system/`. The
  program finds `system/blockMeshDict`, the region dictionaries `system/<region>/blockMeshDict`
  and the older `constant/polyMesh/blockMeshDict`, and asks which one if there are several.
- **New blockMeshDict** (`Ctrl+N`): an empty dictionary, written where you choose (for
  example `system/blockMeshDict` of a new case folder) and opened at once. Build it with
  Mesh > Create; the reports remind you until it has its first block, which blockMesh needs.
- **New from a template**: a box, channel, O-grid, pipe or wedge, written where you choose
  and opened at once.

Macros (`$variables`, `#calc`, `#include`) are evaluated when a file is read. Geometry files
the dictionary names are read from the case's `constant/geometry` folder (or
`constant/triSurface`, where OpenFOAM 14 still looks for them in older cases).

## Finding your way around

| Mouse | Does |
|---|---|
| Right drag | Orbit around the point under the cursor |
| Middle drag | Pan |
| Wheel | Zoom toward the cursor |
| `Shift` + wheel | Fly along the view |
| `Shift` with any of these | Finer movement |
| Left click | Select (`Shift` + click adds or removes) |

`F` fits the view to the selection, `Shift+F` to everything, `Space` switches to a quad view
(top, front, right and 3D). The view cube in the corner turns the view to a face, edge or
corner. Blender and ParaView users can switch the mouse and keys to what they know in
Edit > Preferences > Navigation and Keys.

`F5`, `F6` and `F7` switch between Skeleton (points and lines), Surface (faces in patch
colours) and X-ray (see-through). `F4` shows the cell divisions as blockMesh will make them.

## Reports

Problems appear in the reports panel (`F9`) as errors, warnings and notes, while you work:
errors are what blockMesh would stop on, warnings point at poor cells or doubtful settings.
Click a report to select and show the element it names.

## Exporting

`Ctrl+E` checks the model and shows a summary before writing. By default the opened file is
replaced; its previous version is kept as `blockMeshDict.gui4blockMesh.bak` beside it.

Then mesh the case in OpenFOAM 14 as usual:

```sh
blockMesh -case path/to/case
```

Good to know about the exported file:

- Macros are written as plain numbers. Comments in the original file are not kept; the
  export dialog warns when there were any.
- Loose geometry (edges and faces that belong to no block), relations and anchored points
  are kept as `// gui4blockMesh ...` comment lines, which blockMesh ignores and
  gui4blockMesh reads back.

## Where settings are kept

Preferences (`Ctrl+,`), recent files, remembered views and per-project settings live in
`~/.gui4blockMesh` on Linux and `%USERPROFILE%\.gui4blockMesh` on Windows. If the program
crashes, a report is written to its `crash-reports` folder; please attach it when you
[report the problem](https://github.com/Alrik-Luda/gui4blockMesh/issues).

## Next

- [Workflows](workflows.md): step by step through common tasks
- [Tools](tools.md): every tool and window
- [Keys and menus](keys.md)
