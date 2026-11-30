# gui4blockMesh

_Last changed: 2026-11-30_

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
| Linux (64-bit, glibc 2.35 or newer, X11 or Wayland) | [gui4blockMesh-linux-x86_64.tar.gz](https://github.com/Alrik-Luda/gui4blockMesh/releases/latest/download/gui4blockMesh-linux-x86_64.tar.gz) |

These links always point to the newest release. Older versions, release notes and
checksums are on the [releases page](https://github.com/Alrik-Luda/gui4blockMesh/releases).
Unpack the archive and start the program; there is nothing to install.
[Getting started](docs/user/getting-started.md) explains the first steps.

## What it does

- **Reads** OpenFOAM 14 dictionaries, including macros (`$variables`, `#calc`, `#include`),
  region dictionaries and the case's geometry files (STL, OBJ).
- **Shows** blocks, curved edges, patches, cell divisions and projections onto geometry,
  in 3D or in a quad view.
- **Edits** with create, extrude, move, rotate, scale, subdivide, join, split, mirror and
  pattern tools, edge shapes (arcs, splines), grading, patches, regions, coupled patches,
  and CAD-like relations between edges.
- **Checks** the mesh as you work, with the errors blockMesh would stop on and warnings
  about poor cells.
- **Writes** a clean dictionary, keeping a backup of the file it replaces.

What works today, what is coming and what is not planned:
[capabilities](docs/capabilities.md).

## Documentation

- [Getting started](docs/user/getting-started.md): installing, opening, exporting
- [Workflows](docs/user/workflows.md): step-by-step ways to build common meshes
- [Tools](docs/user/tools.md): every tool and window explained
- [Keys and menus](docs/user/keys.md): all commands with their keys
- [Coupled patches](docs/coupled-patches.md): cyclic and mapped patches in OpenFOAM 14
- [Building from source and contributing](docs/development.md)

## Licence

GPL-3.0-only (see [`LICENSE`](LICENSE)). The dictionaries and meshes you create with the
program belong to you; the licence covers the program, not its output.

## Trademarks

OpenFOAM® is a registered trademark of the OpenFOAM Foundation. This project is
independent, is not affiliated with or endorsed by the OpenFOAM Foundation or any OpenFOAM
distributor, and only writes files in a compatible syntax. The name "gui4blockMesh" may be
used to refer to this project; modified distributions should use a different name.
