# Getting started

_Last changed: 2026-12-25_

## Installing

There is nothing to install: unpack the archive and start the program.

**Windows:** unzip `gui4blockMesh-windows-x86_64.zip` and double-click `gui4blockMesh.exe`.
The program is not signed, so Windows SmartScreen may warn about it the first time; choose
"More info", then "Run anyway". The program draws with DirectX 12, or OpenGL where that is
not available.

**macOS** (11 or newer, Apple Silicon or Intel): unzip `gui4blockMesh-macos-universal.zip`
and move `gui4blockMesh.app` to the Applications folder. The app is not signed, so macOS
refuses the first start; open System Settings > Privacy & Security and choose "Open Anyway"
next to the note about gui4blockMesh. Or, in a terminal, once:
`xattr -dr com.apple.quarantine /Applications/gui4blockMesh.app`. The keys the program
shows as `Ctrl` and `Alt` here are `Cmd` and `Option` on a Mac.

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

![The welcome screen](../images/tools/files-start-screen.png)

- **Open a dictionary** (`Ctrl+O`): any `blockMeshDict`.
- **Open a case folder** (`Ctrl+Shift+O`): choose the folder that holds `system/`. The
  program finds `system/blockMeshDict`, the region dictionaries `system/<region>/blockMeshDict`
  and the older `constant/polyMesh/blockMeshDict`, and asks which one if there are several.

  ![Choosing among the dictionaries of a case](../images/tools/files-case-choice.png)
- **New blockMeshDict** (`Ctrl+N`): an empty dictionary, written where you choose (for
  example `system/blockMeshDict` of a new case folder) and opened at once. Build it with
  Mesh > Create; the reports remind you until it has its first block, which blockMesh needs.
  [Create a basic mesh](workflows.md#create-a-basic-mesh) goes on from there.
- **New from a template**: a box, channel, O-grid or wedge, written where you choose
  and opened at once.

Macros (`$variables`, `#calc`, `#include`) are evaluated when a file is read. Geometry files
the dictionary names are read from the case's `constant/geometry` folder (or
`constant/triSurface`, where OpenFOAM 14 still looks for them in older cases).

## Finding your way around

![A dictionary opened, with a point under the cursor](../images/tools/view-opened.png)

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

![The quad view](../images/tools/view-quad.png)

![The Navigation tab of the preferences](../images/tools/preferences-navigation.png)

![The Keys tab of the preferences](../images/tools/preferences-keys.png)

`F5`, `F6` and `F7` switch between Skeleton (points and lines), Surface (faces in patch
colours) and X-ray (see-through). `F4` shows the cell divisions as blockMesh will make them.

![Skeleton](../images/tools/view-skeleton.png)

![X-ray](../images/tools/view-xray.png)

## Steps

The panel on the left lists every edit as a step, as a tree that shows which step builds on
which, or as a plain list. Click a step to change its values; the steps after it are carried out
again. Right-click it to suppress it, bring it back, or hide what it made.

![A pattern of blocks and the steps it was made with](../images/tools/step-tree.png)

What was in an opened file is there too, folded away by kind: suppress a single block to see the
mesh without it, or type another place for a vertex.

![An opened dictionary with one block suppressed](../images/tools/step-tree-opened.png)

## Reports

Problems appear in the reports panel (`F9`) as errors, warnings and notes, while you work:
errors are what blockMesh would stop on, warnings point at poor cells or doubtful settings.
Click a report to select and show the element it names.

![An error in the reports panel](../images/tools/reports-panel.png)

## Exporting

`Ctrl+E` checks the model and shows a summary before writing. By default the opened file is
replaced; its previous version is kept as `blockMeshDict.gui4blockMesh.bak` beside it.

![The export dialog](../images/tools/files-export.png)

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
- So are the steps, once you have changed something, and they are there again when you open the
  file. "Leave the program's own comments out" in the export dialog writes a clean file to hand on.

## Unexported work

While a dictionary has changes that are not exported, they are saved aside every few
minutes (Preferences > General, "Autosave every") and when you close it or quit. If the
program ends without exporting, the next time you open that dictionary it offers to restore
the work or discard it.

![Restoring unexported work](../images/tools/files-recovery.png)

## Where settings are kept

Preferences (`Ctrl+,`), recent files, remembered views and per-project settings live in
`~/.gui4blockMesh` on Linux and macOS and `%USERPROFILE%\.gui4blockMesh` on Windows. If the program
crashes, a report is written to its `crash-reports` folder; please attach it when you
[report the problem](https://github.com/Alrik-Luda/gui4blockMesh/issues).

## Next

- [Workflows](workflows.md): step by step through common tasks
- [Tutorials](tutorials/README.md): eight meshes from start to finish, the first in 20 minutes
- [Tools](tools.md): every tool and window, with its commands
- [Reference](reference.md): the full text of every window and command
- [Glossary](glossary.md): the words of blockMesh and of the program
- [Reports](reports.md): what each report means and how to fix it
- [Keys and menus](keys.md)
