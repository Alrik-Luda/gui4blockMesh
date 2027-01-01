# gui4blockMesh

_Last changed: 2026-12-27_

A graphical editor for OpenFOAM `blockMeshDict` files. Open an existing dictionary or start
from a template, build and shape blocks with the mouse, set cell counts, grading and
patches, see every problem before blockMesh does, and export a dictionary that OpenFOAM 14
(Foundation) meshes as you saw it.

gui4blockMesh only reads and writes dictionaries. It does not run blockMesh or any other
OpenFOAM program, and it does not need OpenFOAM to be installed.

## Download

| System | Download |
|---|---|
| Windows 10 and 11 (64-bit) | [gui4blockMesh-windows-x86_64.zip](https://github.com/Alrik-Luda/gui4blockMesh/releases/latest/download/gui4blockMesh-windows-x86_64.zip) |
| macOS 11 or newer (Apple Silicon and Intel), from 0.4.0 on | [gui4blockMesh-macos-universal.zip](https://github.com/Alrik-Luda/gui4blockMesh/releases/latest/download/gui4blockMesh-macos-universal.zip) |
| Linux (64-bit, glibc 2.35 or newer, X11 or Wayland) | [gui4blockMesh-linux-x86_64.tar.gz](https://github.com/Alrik-Luda/gui4blockMesh/releases/latest/download/gui4blockMesh-linux-x86_64.tar.gz) |

These links always point to the newest release. Older versions, release notes and
checksums are on the [releases page](https://github.com/Alrik-Luda/gui4blockMesh/releases).
Unpack the archive and start the program; there is nothing to install. The programs are not
signed, so Windows asks once before the first start. macOS refuses to start the app until it
is cleared once: move `gui4blockMesh.app` to Applications and run, in a terminal,

```sh
xattr -dr com.apple.quarantine /Applications/gui4blockMesh.app
```

[Getting started](docs/user/en/getting-started.md) explains the first steps.

## What it does

- **Reads** OpenFOAM 14 dictionaries, including macros (`$variables`, `#calc`, `#include`),
  region dictionaries and the case's geometry files (STL, OBJ), and imports STEP files.
- **Shows** blocks, curved edges, patches, cell divisions and projections onto geometry,
  in 3D or in a quad view.
- **Edits** with create, extrude, move, rotate, scale, subdivide, join, split, mirror and
  pattern tools, edge shapes (arcs, splines), grading, patches, regions, coupled patches,
  and CAD-like relations between edges.
- **Remembers** every edit as a step: click one to change its values, suppress it or bring it
  back, and the steps that build on it follow. The steps are kept in the dictionary.
- **Checks** the mesh as you work, with the errors blockMesh would stop on and warnings
  about poor cells, and shows the mesh quality `checkMesh` would report.
- **Writes** a clean dictionary, keeping a backup of the file it replaces, and keeps
  unexported work safe with an autosave.
- **Explains** itself: a tip on every control, a longer hint when the pointer rests on it,
  the full text with `F1`, and an explanation of every report.

What works today, what is coming and what is not planned:
[capabilities](docs/capabilities.md).

## Documentation

- [Getting started](docs/user/en/getting-started.md): installing, opening, exporting
- [Workflows](docs/user/en/workflows.md): step-by-step ways to build common meshes
- [Tutorials](docs/user/en/tutorials/README.md): eight meshes from start to finish, from a
  channel with a step to a small turbine
- [Tools](docs/user/en/tools.md): every tool and window, with its commands
- [Reference](docs/user/en/reference.md): the full text of every window and command
- [Glossary](docs/user/en/glossary.md): the words of blockMesh and of the program
- [Reports](docs/user/en/reports.md): what each report means and how to fix it
- [Keys and menus](docs/user/en/keys.md): all commands with their keys
- Auf Deutsch: [Erste Schritte](docs/user/de/getting-started.md),
  [Arbeitsabläufe](docs/user/de/workflows.md), [Tutorials](docs/user/de/tutorials/README.md),
  [Werkzeuge](docs/user/de/tools.md), [Referenz](docs/user/de/reference.md),
  [Glossar](docs/user/de/glossary.md), [Meldungen](docs/user/de/reports.md),
  [Tasten und Menüs](docs/user/de/keys.md)
- [Coupled patches](docs/coupled-patches.md): cyclic and mapped patches in OpenFOAM 14
- [Building from source and contributing](docs/development.md)

## Licence

GPL-3.0-only (see [`LICENSE`](LICENSE)). The dictionaries and meshes you create with the
program belong to you; the licence covers the program, not its output. The licences of the
libraries inside the program are in `THIRD-PARTY-LICENSES.txt` in each download.

## Trademarks

OpenFOAM® is a registered trademark of the OpenFOAM Foundation. This project is
independent, is not affiliated with or endorsed by the OpenFOAM Foundation or any OpenFOAM
distributor, and only writes files in a compatible syntax. The name "gui4blockMesh" may be
used to refer to this project; modified distributions should use a different name.
