# blockMeshDict fixtures

_Last changed: 2026-11-30_

> **History**
> - 2026-10-16: the six fixtures without external geometry mesh identically in OpenFOAM 14
>   before and after a round trip through gui4blockMesh.
> - 2026-10-19: geometry files added for the two external-geometry fixtures; all eight
>   fixtures pass the round trip.
> - 2026-10-20: tutorial dictionaries added that cover cases the reader once got wrong.
> - 2026-10-28: tutorial dictionaries added for the coupled and mapped patch types.

Syntax-coverage fixtures for gui4blockMesh, written for **OpenFOAM 14 (Foundation)**.
Parts are adapted from the OpenFOAM-14 tutorials (`tutorials/mesh/blockMesh/*`,
`tutorials/resources/blockMesh/pitzDaily`), which are GPL-3.0 like this project.

All eight fixtures mesh identically in OpenFOAM 14 before and after a round trip through
gui4blockMesh (checked by the local blockMesh harness). Treat a `blockMesh` failure of the
dictionary as written as a fixture bug, and fix the fixture.

| File | What it covers |
|---|---|
| `master.blockMeshDict` | Everything that can coexist in one dictionary (see below) |
| `variant_units` / `variant_scale` / `variant_convertToMeters` | The three mutually exclusive scaling keywords |
| `variant_legacy_patches` | Deprecated `patches` list and plain `nx ny nz` density |
| `variant_core_and_outer` | A 6 × 10 core and one outer block; mirrored at 45° the copy meets the core with other cell counts (Pattern's resolution) |
| `variant_macros` + `macros_include.dict` | `$var`, `${var}`, `#calc`, `#include` |
| `variant_external_geometry` | Two-surface projection, named vertices, `projectCurve`, `extrudedCircle`, `plate`; needs `curve2.vtk` |
| `variant_external_sweep_cone` | `sweep` faces with a `triSurface` cone; needs `cone.obj` |

## Coverage of `master.blockMeshDict`

| Region | Features |
|---|---|
| A | `name` on a block, zone name, `(nx ny nz)`, `simpleGrading`, patch faces by `(blockName faceIndex)`, patch types `patch`, `wall`, `symmetryPlane`, `symmetry` |
| B | Two blocks sharing a face, `edgeGrading` (12 values), multi-grading `(fraction cells expansion)`, `cyclic` with `neighbourPatch`, `empty` |
| C | Edge types `line`, `arc` (third point and angle+axis forms), `spline`, `polyLine`, `BSpline` |
| D | Collapsed hex `(0 1 2 3 4 5 5 4)` |
| E | Vertex, edge and face `project` onto a `sphere` |
| E2 | Named vertices, projection onto `searchableCylinder` |
| E3, E4 | Vertex projection onto `box` and `plate` |
| F | `sweep` faces (quarter torus, sphere) with arcs |
| H | `mergePatchPairs` with non-conforming blocks |
| top level | `verbose`, `checkBlockFaceOrientation`, `geometry`, `defaultPatch` |

The master file is produced by `../generate_master.py` (`python3 generate_master.py master.blockMeshDict`), which keeps vertex indices consistent; two small indentation fixes were applied by hand afterwards, so regenerate and diff before relying on it.

## Geometry files for the harness

`geometry/` holds the files the two external-geometry fixtures need; the harness copies them
into the case's `constant/geometry/`. They are simple stand-ins written by
`../generate_geometry.py` (`python3 generate_geometry.py blockMeshDict/geometry`), not the
OpenFOAM tutorial geometry:

| File | Used by | Shape |
|---|---|---|
| `curve2.vtk` | `variant_external_geometry` (`extrudedCircle`, radius 0.5) | straight centre line from (-5, 0.533, 0) to (0, 0.367, 0), 21 points; centred on the inlet face at x = -4 and on the shared block face at x = -1 |
| `cone.obj` | `variant_external_sweep_cone` (`triSurface`) | open cone r = 1 + z/2 for z from -0.5 to 2.5, 96 segments, 2304 triangles, normals outward |

## Tutorial dictionaries

`tutorials/` holds unchanged copies of OpenFOAM 14 tutorial dictionaries (GPL-3.0) that cover
cases the reader once got wrong: `aerofoilNACA0012` and `windAroundBuildings` use slash-scoped variables
(`$domain/xMin`, `$!backgroundMesh/xMin`); `rotatingCube` lists a block face in a crossed
order (`s111 s211 s121 s221`) and has coincident points on a non-conformal interface;
`pipeCyclic` and `diffuserIntake` use angles with a unit (`45 [deg]`) in `#calc`;
`helmholtzResonance/` includes `blockMeshDict.caseBlocks` and `.caseBoundary`, which the
tutorial's run script copies from one of the two variants kept next to it.

The coupled and mapped patch types are covered by six more unchanged copies:
`mixerSRF` (rotational `cyclic` with axis and centre, `scale 0.1`), `planarCouette`
(translational `cyclic` without transform keywords), `impeller` (a 30° sector, `cyclic`
without a transform, and `nonCouple` patches for createNonConformalCouples),
`pitzDailyLESDevelopedInlet` (`mappedInternal` with an offset in mm),
`thermalBendingPlate` (from `multiRegion/CHT/thermalBending/system/plate`, `mappedWall` to
another region) and `filmCylinderFluid` (from `multiRegion/film/cylinder/system/fluid`,
`mappedExtrudedWall`).
