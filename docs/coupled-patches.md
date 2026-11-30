# Coupled and mapped patches: OpenFOAM 14 (Foundation) reference, with ESI notes

_Last changed: 2026-11-30_

> Developer note to self. Written 2026-10-28 from the OpenFOAM 14 sources and tutorials of
> that day; the "What gui4blockMesh does" section follows the program.

gui4blockMesh reads, writes and checks the
**OpenFOAM 14 (Foundation)** syntax only. The ESI OpenFOAM (openfoam.com) syntax is recorded
in the last section for a later ESI dialect. It is not written, and it is never converted
silently.

## Sources

The facts below come from the OpenFOAM 14 source (github.com/OpenFOAM/OpenFOAM-14) and its tutorials:

| Topic | Source files |
|---|---|
| Cyclic | `cyclicPolyPatch.C`, `cyclicTransform.C/H`, `coupledPolyPatch.C` |
| Mapped | `mappedPatchBaseBase.C`, `mappedPatchBase.C`, `mappedInternalPatchBase.C`, `mappedExtrudedPatchBase.C` |
| blockMesh | `blockMesh.C`, `blockMeshTopology.C` |
| Non-conformal coupling | `createNonConformalCouples.C`, `etc/caseDicts/annotated/createNonConformalCouplesDict` |

The ESI facts come from api.openfoam.com (v2506): `coupledPolyPatch.C`,
`cyclicPolyPatch.C` and `mappedPatchBase.H`.

## Patch types that blockMesh can build from a blockMeshDict (OpenFOAM 14)

| Type | Keywords (beside `type`, `faces`, `inGroups`) | Notes |
|---|---|---|
| `cyclic` | `neighbourPatch` (or `coupleGroup`); the transform keywords; `matchTolerance` (default 1e-4) | Faces are coupled one to one. The neighbour must be cyclic too (`refCast`). If the neighbour names a third patch, OpenFOAM only warns. |
| `cyclicSlip` | as `cyclic` | A cyclic whose points slide along the interface when the mesh moves. |
| `mapped` | `neighbourRegion` (default: this mesh), `neighbourPatch` (or `coupleGroup`, or `samePatch yes`), the transform keywords, `method` (`matching`, `nearest`, `intersection`, `inverseDistance`; omitted: conformal patches with an octree search), `matchTolerance`, `moveUpdate` (`always`, `detect`, `never`) | No transform given means automatic (`specified` in the source). |
| `mappedWall` | as `mapped` | A wall. No transform given means none (`defaultNone`). |
| `mappedInternal` | `neighbourRegion`; `offsetMode` (`normal` or `direction`; inferred when only one of the next two is given); `distance` (normal mode) or `offset` (direction mode) | Takes values from the cells at the offset. The normals point out of the mesh, so sampling inside needs a negative distance. |
| `mappedExtrudedWall` | `neighbourRegion`, `neighbourPatch`, `isExtrudedRegion` (required) | No transform allowed. Used for films and thermal baffles. |

Older spellings that OpenFOAM 14 still reads:

| Older spelling | Current keyword |
|---|---|
| `transform` | `transformType` |
| `separationVector` | `separation` |
| `sampleRegion` | `neighbourRegion` |
| `samplePatch` | `neighbourPatch` |
| `sampleMode` | `method` (the values differ, see the ESI section) |
| `reMapAfterMove` | `moveUpdate` |

gui4blockMesh reads all of these, notes them, and writes the current keyword.

Not buildable by blockMesh: `nonConformalCyclic`, `nonConformalError` and
`nonConformalMappedWall` (createNonConformalCouples creates them), and `processor` and
`processorCyclic` (decomposePar creates them). gui4blockMesh warns on them and keeps the
entry as written.

`cyclicAMI`, `cyclicACMI`, `cyclicPeriodicAMI` and `cyclicRepeatAMI` are **not in OpenFOAM
14**: they were removed after OpenFOAM 10. Non-conformal coupling replaces them: give both
sides type `patch` (or `wall`), then run createNonConformalCouples after blockMesh.

### The transform (`cyclicTransform`)

| Keyword | Meaning |
|---|---|
| `transformType` | `unspecified` (the default for cyclic and mapped: worked out from the geometry), `none`, `rotational` or `translational` |
| `rotationAxis` | Required when rotational. Normalised by OpenFOAM. |
| `rotationCentre` | Required when rotational. It is a length. |
| `rotationAngle` | Optional, in degrees unless a unit is given (`[rad]`). |
| `separation` | Optional when translational. It is a length: the shift that carries the neighbour onto this patch, so the neighbour's separation is the opposite. |

A rotational transform is complete once its angle is known, and a translational one once
its separation is known. OpenFOAM works out whatever is missing from the geometry: the
axis, centre and angle when the type is unspecified, and only the angle when the axis and
centre are given. It then checks that the neighbour's area-weighted centre, carried over by
the transform, lands on this side's centre. The allowed distance is the patch length scale
(the square root of the summed face areas) times `matchTolerance`.

The two sides must agree. A side whose transform is not complete takes the inverse of the
neighbour's: the angle negated, or the separation negated. A side that disagrees is fatal:
"incompatible transforms". The axes must be parallel, and the centres must not differ along
the axis. The angles must be opposite and the separations opposite.

### Units

blockMesh calls `units::setLength(scaleFactor)` before it builds the patches. The lengths
in patch entries are therefore in the dictionary's units, scaled like the vertices:
`rotationCentre`, `separation`, `offset` and `distance`. Two tutorials show this:

- mixerSRF has `scale 0.1` and `rotationCentre (0 1 0)`, a centre at 0.1 m.
- pitzDailyLESDevelopedInlet has `units [mm]` and `offset (49.5 0 0)`.

gui4blockMesh keeps these lengths in metres and writes them in dictionary units. A unit
written after the value (`(1 0 0) [mm]`) takes precedence.

### blockMesh specifics

- Coupled patches go in the `boundary` list. The deprecated `patches` list with a `cyclic`
  is refused by OpenFOAM 14 ("Old-style cyclic definition"). gui4blockMesh splits such an
  entry the way older releases did: the first half of the faces becomes `<name>_half0`, the
  second half `<name>_half1`, and each names the other.
- `mergePatchPairs` (with `mergeTolerance`, default 1e-4) stitches non-conforming patch
  pairs into one mesh. It is a different tool from coupling.

## What gui4blockMesh does with them

- **Model.** `PatchType` has `Cyclic`, `CyclicSlip`, `Mapped`, `MappedWall`,
  `MappedInternal` and `MappedExtrudedWall`, with `CoupleTransform` (Automatic, None,
  Rotational, Translational), `MappedCoupling` and `MappedOffset`. Entries that are not
  modelled stay as written: `matchTolerance`, `coupleGroup`, `method` and `moveUpdate`.
  They are dropped when the patch's type word changes.
- **Checks.** These are what OpenFOAM 14 stops on, following `cyclicTransform` step by step
  in boundary order:
  - a neighbour that is missing, the patch itself, or not cyclic;
  - different numbers of mesh faces on the two sides;
  - incompatible transforms;
  - a transform that does not carry one side onto the other.

  The geometry used is the patch's block faces, oriented out of their blocks. On flat faces
  this gives the exact sum over the cells; curved faces are taken with straight edges, and
  that holds equally for both sides of a transformed pair.

  Mapped patches are also checked: the partner must exist in this mesh, a note appears when
  face counts differ without `method`, and a warning appears when `mappedInternal` samples
  at its own faces.
- **Editor.** The patch editor offers these types with their fields. "Work out from the
  geometry" fills in the transform OpenFOAM would find. "Couple both sides" (on by default)
  gives the neighbour the matching type with the inverse transform, and frees a former
  partner.
- **Split.** Split makes its coincident pair as one of five choices: uncoupled `patch`, a
  `cyclic` with `transformType none` (for fan or baffle jumps), a non-conformal couple,
  `mappedWall`s (a thermal baffle) or `wall`s.

## Non-conformal couples (createNonConformalCouplesDict)

OpenFOAM 14 couples patches that need not match face for face in a separate step after
blockMesh. This is how sliding and rotating interfaces are built (the impeller tutorial),
and it replaces AMI:

1. blockMesh builds the two original patches as plain `patch` or `wall`. The tutorials put
   them in a group `nonCouple`.
2. `createNonConformalCouples` reads `system/createNonConformalCouplesDict`. It can also take
   the two patch names as arguments when there is a single couple without a transform.
3. For each couple `<name>` it adds two `nonConformalCyclic` patches, `<name>_on_<patch1>` and
   `<name>_on_<patch2>`, together with the `nonConformalError` patches they need.
4. The fields get the conditions of these patches through
   `#includeEtc "caseDicts/setConstraintTypes"`, as long as the dictionary says `fields no;`.

The dictionary (`etc/caseDicts/annotated/createNonConformalCouplesDict` in OpenFOAM 14):

```
fields  no;
nonConformalCouples
{
    <name>
    {
        patches         (<owner> <neighbour>);  // or owner { region; patch; patchFields }
                                                //    neighbour { ... }
        region          <region>;               // optional
        regions         (<region1> <region2>);  // for a nonConformalMappedWall
        transform       rotational;             // or transformType: none (default),
                                                // rotational, translational
        rotationAxis    (-1 0 0);
        rotationCentre  (0 0 0);
        rotationAngle   30;
        separation      (0 2 0);
        moveUpdate      always;                 // detect, never
    }
}
```

The transform's default is none (`cyclicTransform(dict, true)`). Its lengths are metres,
because the utility works on the mesh that blockMesh has already scaled.

What gui4blockMesh does with couples:

- **Reading.** The dictionary is read when its blockMeshDict is opened, from beside that
  dictionary (for a case, `system/`). Plain couples (`patches` and the transform) are
  modelled. Everything else is kept as written: couples between regions, couples with
  `owner` and `neighbour` dictionaries, other keywords, and top-level entries such as
  `fields yes;`.
- **Exporting.** The export writes the dictionary beside the blockMeshDict, keeping a
  backup of a file it replaces. The export dialog names the file. When no couples are left
  and no file was read, nothing is written.
- **The Non-conformal couples window** (Mesh > Non-conformal couples…). It lists the couples
  and edits one at a time: name, owner, neighbour and transform, with "Work out from the
  geometry". Each change is one undo step.
- **Split.** Split's "Non-conformal couple" choice makes the pair as plain patches and adds
  their couple.
- **Legend.** It shows "non-conformal with <patch>".
- **Renaming.** Renaming a patch carries the new name into its couples.
- **Checks.** These are errors:
  - a couple names a patch that does not exist;
  - a couple joins a patch to itself;
  - a couple's name is not a word, or is used twice;
  - a rotational transform has a zero axis.

  A warning appears when an original patch already has a coupled type. One note reminds you
  to run the utility and to include the constraint types.

## ESI OpenFOAM (openfoam.com) syntax, for a later ESI dialect

| Topic | ESI OpenFOAM | OpenFOAM 14 (Foundation) |
|---|---|---|
| Transform keyword | `transform` | `transformType` (still reads `transform`) |
| Transform values | `unknown`, `rotational`, `translational`, `coincidentFullMatch`, `noOrdering` | `unspecified`, `none`, `rotational`, `translational` |
| Separation keyword | `separationVector` | `separation` |
| `matchTolerance` | always written | written only if it is not 1e-4 |
| Cyclic rotation angle | no `rotationAngle`; the angle comes from the geometry | `rotationAngle` optional |
| AMI types | `cyclicAMI`, `cyclicACMI`, `cyclicPeriodicAMI` | not present; non-conformal coupling instead |
| Mapped patch type | `mappedPatch` | `mapped` (patch to patch) and `mappedInternal` (cells to patch) |
| Mapped keywords | `sampleMode`, `sampleRegion`, `samplePatch` | `method`, `neighbourRegion`, `neighbourPatch` |
| `sampleMode` / `method` values | `nearestCell`, `nearestOnlyCell`, `nearestPatchFace`, `nearestPatchFaceAMI`, `nearestPatchPoint`, `nearestFace` | `matching`, `nearest`, `intersection`, `inverseDistance` |
| Offset of a mapped patch | `offsetMode` (`uniform`, `nonuniform`, `normal`), `offset`, `distance` | only `mappedInternal` has an offset: `offsetMode` (`normal`, `direction`), `distance`, `offset` |
| Other mapped keywords | `sampleWorld`, `sampleDatabase` | none |
| Mapped walls | `mappedWall` | `mappedWall` and `mappedExtrudedWall` |
| Non-matching interfaces | AMI patch types | `createNonConformalCouples` after blockMesh |

ESI also builds cyclicAMI patches directly from a blockMeshDict. Their keywords (to be
confirmed from the ESI source when that dialect is built) include `neighbourPatch`, the
transform keywords above, `AMIMethod`, `requireMatch`, `lowWeightCorrection` and
`periodicPatch`.

### What the OpenFOAM 14 reader does with ESI syntax today

| ESI syntax | Result |
|---|---|
| `transform coincidentFullMatch` | Read as none, with a warning. |
| `transform unknown` or `noOrdering` | Read as automatic, with a warning. |
| `mappedPatch` and the AMI types | Kept as written (type and entries), with a warning that names the OpenFOAM 14 replacement. |
| `sampleMode`, `offsetMode uniform` or `offsetMode nonuniform` on a mapped patch | Warning; kept as written. |
