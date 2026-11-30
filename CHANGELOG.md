# Changelog

_Last changed: 2026-11-30_

All notable changes, newest first. Versions follow [semantic versioning](https://semver.org);
before 1.0, minor versions may change behaviour.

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
