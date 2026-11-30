"""Generates the master blockMeshDict fixture so vertex indices cannot drift by hand."""
import sys

HEADER = '''/*--------------------------------*- C++ -*----------------------------------*\\
  =========                 |
  \\\\      /  F ield         | OpenFOAM: The Open Source CFD Toolbox
   \\\\    /   O peration     | Website:  https://openfoam.org
    \\\\  /    A nd           | Version:  14
     \\\\/     M anipulation  |
\\*---------------------------------------------------------------------------*/
FoamFile
{
    format      ascii;
    class       dictionary;
    location    "system";
    object      blockMeshDict;
}
// * * * * * * * * * * * * * * * * * * * * * * * * * * * * * * * * * * * * * //
'''

class Mesh:
    def __init__(self):
        self.vert_lines = []   # (text)
        self.n = 0
        self.block_lines = []
        self.edge_lines = []
        self.face_lines = []
        self.patch_blocks = []

    def v(self, x, y, z, name=None, proj=None):
        pos = f"({x:g} {y:g} {z:g})"
        text = f"project {pos} ({proj})" if proj else pos
        if name:
            text = f"name {name} {text}"
        self.vert_lines.append(text)
        label = name if name else str(self.n)
        self.n += 1
        return label

    def vc(self, comment):
        self.vert_lines.append(f"\n    // {comment}")

    def cube(self, x0, y0, z0, dx=1, dy=1, dz=1, **kw):
        c = [(0,0,0),(1,0,0),(1,1,0),(0,1,0),(0,0,1),(1,0,1),(1,1,1),(0,1,1)]
        return [self.v(x0+a*dx, y0+b*dy, z0+cc*dz, **kw) for a,b,cc in c]

def faces_of(h):
    """Outward-facing quad faces of a hex given its 8 labels, in cellModel order."""
    idx = [(0,4,7,3),(1,2,6,5),(0,1,5,4),(3,7,6,2),(0,3,2,1),(4,5,6,7)]
    return [tuple(h[i] for i in f) for f in idx]

def fmt(face):
    return "(" + " ".join(face) + ")"

m = Mesh()
edges = []
faces = []
blocks = []
patches = []  # (name, dict-lines)

def block(text):
    blocks.append(text)

# ---------------- Region A: single block, zone, name, simpleGrading ----------------
m.vc("Region A: named block + zone + new-style density + simpleGrading")
A = m.cube(0, 0, 0)
block("// Region A: 'name', zone name, (nx ny nz) density, simpleGrading\n"
      f"    name blkA hex ({' '.join(A)}) zoneA (12 8 6) simpleGrading (1 2 0.5)")
fA = faces_of(A)
patches.append(("inlet", ["type patch;", f"faces ({fmt(fA[0])});"]))
patches.append(("outlet", ["type patch;", f"faces ({fmt(fA[1])});"]))
patches.append(("sideWalls", ["type wall;", "faces ((blkA 2) (blkA 3));   // (block face-index) form"]))
patches.append(("symPlane", ["type symmetryPlane;", f"faces ({fmt(fA[4])});"]))
patches.append(("symOther", ["type symmetry;", f"faces ({fmt(fA[5])});"]))

# ---------------- Region B: two blocks, edgeGrading, multi-grading, cyclic, empty ----------------
m.vc("Region B: two blocks sharing a face (2D-style, one cell in z)")
col = {}
for xi, x in enumerate((3, 4, 5)):
    col[xi] = [m.v(x,0,0), m.v(x,1,0), m.v(x,0,1), m.v(x,1,1)]  # (y0z0, y1z0, y0z1, y1z1)
def hexB(xa, xb):
    a, b = col[xa], col[xb]
    return [a[0], b[0], b[1], a[1], a[2], b[2], b[3], a[3]]
B1, B2 = hexB(0, 1), hexB(1, 2)
block("// Region B1: edgeGrading with 12 ratios. Only the x edges differ: the y and z edges\n"
      "    // lie on the face shared with B2 or on the cyclic patch, where the grading must match.\n"
      f"    hex ({' '.join(B1)}) (20 10 1)\n        edgeGrading (1 1 2 2  1 1 1 1  1 1 1 1)")
block("// Region B2: simpleGrading with multi-grading in x (fraction cells expansion);\n"
      "    // x is the one direction B2 does not share with B1\n"
      f"    hex ({' '.join(B2)}) (30 10 1)\n"
      "        simpleGrading\n        (\n            (\n"
      "                (0.2 0.3 4)\n                (0.6 0.4 1)\n                (0.2 0.3 0.25)\n            )\n            1\n            1\n        )")
fB1, fB2 = faces_of(B1), faces_of(B2)
patches.append(("left", ["type cyclic;", "neighbourPatch right;", f"faces ({fmt(fB1[0])});"]))
patches.append(("right", ["type cyclic;", "neighbourPatch left;", f"faces ({fmt(fB2[1])});"]))
patches.append(("frontAndBack", ["type empty;", "faces", "(", *[f"    {fmt(f)}" for f in (fB1[4], fB1[5], fB2[4], fB2[5])], ");"]))

# ---------------- Region C: every curved-edge type ----------------
m.vc("Region C: every edge type")
C = m.cube(7, 0, 0)
block("// Region C: block whose edges use line, arc (3 forms), spline, polyLine, BSpline\n"
      f"    hex ({' '.join(C)}) (10 10 10) simpleGrading (1 1 1)")
edges.append("// Region C: arc through a third point")
edges.append(f"arc {C[0]} {C[1]} (7.5 -0.1 0)")
edges.append("// arc from angle (degrees) and axis")
edges.append(f"arc {C[3]} {C[2]} 25 (0 0 1)")
edges.append("// spline (Catmull-Rom) through interior points")
edges.append(f"spline {C[4]} {C[5]} ((7.25 0.05 1) (7.5 -0.05 1) (7.75 0.05 1))")
edges.append("// polyLine through interior points")
edges.append(f"polyLine {C[7]} {C[6]} ((7.3 1.05 1) (7.7 0.95 1))")
edges.append("// BSpline")
edges.append(f"BSpline {C[0]} {C[4]} ((7.05 0 0.3) (6.95 0 0.7))")
edges.append("// explicit straight line (the default for unlisted edges)")
edges.append(f"line {C[1]} {C[5]}")
edges.append(f"arc {C[3]} {C[7]} (6.95 1 0.5)")

# ---------------- Region D: collapsed (prism) block ----------------
m.vc("Region D: collapsed block, 6 distinct vertices")
d = [m.v(10,0,0), m.v(11,0,0), m.v(11,1,0), m.v(10,1,0), m.v(10,0.5,1), m.v(11,0.5,1)]
block("// Region D: collapsed hex (prism): vertices 6 and 7 repeat 5 and 4\n"
      f"    hex ({d[0]} {d[1]} {d[2]} {d[3]} {d[4]} {d[5]} {d[5]} {d[4]}) (8 8 8) simpleGrading (1 1 1)")

# ---------------- Region E: projection onto a sphere ----------------
m.vc("Region E: vertices, edges and faces projected onto a sphere")
E = []
for a,b,c in [(-1,-1,-1),(1,-1,-1),(1,1,-1),(-1,1,-1),(-1,-1,1),(1,-1,1),(1,1,1),(-1,1,1)]:
    E.append(m.v(12+0.5*a, 0.5*b, 0.5*c, proj="projSphere"))
block("// Region E: cube pushed onto the sphere 'projSphere'\n"
      f"    hex ({' '.join(E)}) (10 10 10) simpleGrading (1 1 1)")
edges.append("// Region E: project edges onto a searchable surface")
for i,j in [(0,1),(3,2),(4,5),(7,6),(0,3),(1,2),(4,7),(5,6),(0,4),(1,5),(2,6),(3,7)]:
    edges.append(f"project {E[i]} {E[j]} (projSphere)")
faces.append("// Region E: project faces onto a searchable surface")
for f in faces_of(E):
    faces.append(f"project {fmt(f)} projSphere")
patches.append(("sphereWalls", ["type wall;", "faces", "(", *[f"    {fmt(f)}" for f in faces_of(E)], ");"]))

# ---------------- Region E2: named vertices projected onto a cylinder ----------------
m.vc("Region E2: named vertices, projection onto a cylinder")
E2 = []
for k,(a,b,c) in enumerate([(-1,-0.1,-1),(1,-0.1,-1),(1,0.9,-1),(-1,0.9,-1),(-1,-0.1,1),(1,-0.1,1),(1,0.9,1),(-1,0.9,1)]):
    E2.append(m.v(16+a, b, c, name=f"cv{k}", proj="projCylinder"))
block("// Region E2: block using vertex names instead of numbers\n"
      f"    name cylBlock hex ({' '.join(E2)}) (8 8 8) simpleGrading (1 1 1)")
edges.append("// Region E2: named vertices in edges")
for i,j in [(0,1),(3,2),(4,5),(7,6),(0,4),(1,5),(2,6),(3,7)]:
    edges.append(f"project {E2[i]} {E2[j]} (projCylinder)")
faces.append("// Region E2: only the four curved sides are projected (caps are flat)")
fE2 = faces_of(E2)
for f in (fE2[0], fE2[1], fE2[4], fE2[5]):
    faces.append(f"project {fmt(f)} projCylinder")
patches.append(("cylSides", ["type wall;", "faces", "(", *[f"    {fmt(f)}" for f in (fE2[0], fE2[1], fE2[4], fE2[5])], ");"]))

# ---------------- Region E3: projection onto a box ----------------
m.vc("Region E3: vertices projected onto a searchable box")
E3 = []
for a,b,c in [(0,0,0),(1,0,0),(1,1,0),(0,1,0),(0,0,1),(1,0,1),(1,1,1),(0,1,1)]:
    E3.append(m.v(20+a+(0.1 if a else -0.1), b+(0.1 if b else -0.1), c+(0.1 if c else -0.1), proj="projBox"))
block("// Region E3: corners nudged outside the box and projected back onto it\n"
      f"    hex ({' '.join(E3)}) (5 5 5) simpleGrading (1 1 1)")

# ---------------- Region E4: projection onto a plate ----------------
m.vc("Region E4: face vertices projected onto a plate")
E4 = []
cs = [(0,0,0),(1,0,0),(1,1,0),(0,1,0),(0,0,1),(1,0,1),(1,1,1),(0,1,1)]
for a,b,c in cs:
    if a == 0:
        E4.append(m.v(24.1, b, c, proj="projPlate"))
    else:
        E4.append(m.v(24+a, b, c))
block("// Region E4: the x- face lies on the plate after projection\n"
      f"    hex ({' '.join(E4)}) (5 5 5) simpleGrading (1 1 1)")

# ---------------- Region F: swept faces (torus and sphere), from the v14 sweep tutorial ----------------
m.vc("Region F: quarter torus (swept faces)")
tv = [(3,0,0),(4,-1,0),(5,0,0),(4,1,0),(6,0,3),(6,-1,2),(6,0,1),(6,1,2)]
T = [m.v(28+x,y,z) for x,y,z in tv]
m.vc("Region F: sphere block (swept faces)")
sv = [(7,-1,0),(7,1,0),(7,1,2),(7,-1,2),(9,-1,0),(9,1,0),(9,1,2),(9,-1,2)]
S = [m.v(28+x+1,y,z) for x,y,z in sv]
block("// Region F: zone names; torus block\n"
      f"    hex ({' '.join(T)}) torus (6 6 12) simpleGrading (1 1 1)")
block(f"    hex ({' '.join(S)}) sphereBlock (10 10 10) simpleGrading (1 1 1)")
def Tt(i): return T[i-8]
def Ss(i): return S[i-16]
edges.append("// Region F: torus arcs with angle and axis")
for (a,b,ax) in [(8,9,"0 0 1"),(9,10,"0 0 1"),(10,11,"0 0 1"),(11,8,"0 0 1"),
                 (12,13,"1 0 0"),(13,14,"1 0 0"),(14,15,"1 0 0"),(15,12,"1 0 0"),
                 (8,12,"0 1 0"),(9,13,"0 1 0"),(10,14,"0 1 0"),(11,15,"0 1 0")]:
    edges.append(f"arc {Tt(a)} {Tt(b)} 90 ({ax})")
edges.append("// Region F: sphere arcs")
for (a,b,ax) in [(16,17,"1 0 -1"),(17,18,"1 1 0"),(18,19,"1 0 1"),(19,16,"1 -1 0"),
                 (20,21,"1 0 1"),(21,22,"1 -1 0"),(22,23,"1 0 -1"),(23,20,"1 1 0"),
                 (16,20,"0 -1 1"),(17,21,"0 -1 -1"),(18,22,"0 1 -1"),(19,23,"0 1 1")]:
    edges.append(f"arc {Ss(a)} {Ss(b)} 70.52877936550932 ({ax})")
faces.append("// Region F: sweep <face> <rotation fraction>")
for q in [(8,9,13,12),(9,10,14,13),(10,11,15,14),(11,8,12,15)]:
    faces.append("sweep (" + " ".join(Tt(i) for i in q) + ") 1")
for q in [(16,17,18,19),(16,17,21,20),(17,18,22,21),(18,19,23,22),(19,16,20,23),(20,21,22,23)]:
    faces.append("sweep (" + " ".join(Ss(i) for i in q) + ") 1")

# ---------------- Region H: mergePatchPairs ----------------
m.vc("Region H: non-conforming blocks joined by mergePatchPairs")
H1 = m.cube(44, 0, 0)
H2 = m.cube(45, 0, 0)
block("// Region H: two blocks with different cell counts on the shared plane\n"
      f"    hex ({' '.join(H1)}) (6 6 6) simpleGrading (1 1 1)")
block(f"    hex ({' '.join(H2)}) (4 4 4) simpleGrading (1 1 1)")
patches.append(("mergeMaster", ["type patch;", f"faces ({fmt(faces_of(H1)[1])});"]))
patches.append(("mergeSlave", ["type patch;", f"faces ({fmt(faces_of(H2)[0])});"]))

# ---------------- assemble ----------------
def indent_block(lines, n=4):
    return "\n".join((" " * n + l) if l.strip() else l for l in lines)

out = [HEADER]
out.append("""// MASTER TEST FILE for gui4blockMesh. Exercises every blockMeshDict syntax option
// of OpenFOAM 14 that can coexist in one dictionary. Mutually exclusive options
// (scale / convertToMeters / units, legacy patches, macros, external geometry
// files) live in the variant_*.blockMeshDict files next to this one.
// Regions are disjoint blocks laid out along +x, one feature each.
""")
out.append("verbose yes;\n\ncheckBlockFaceOrientation yes;\n")
out.append("""geometry
{
    // long type names and short aliases both work
    projSphere
    {
        type    sphere;
        centre  (12 0 0);
        radius  1;
    }

    projCylinder
    {
        type    searchableCylinder;
        point1  (16 -2 0);
        point2  (16 3 0);
        radius  0.7;
    }

    projBox
    {
        type    box;
        min     (20 0 0);
        max     (21 1 1);
    }

    projPlate
    {
        type    plate;
        origin  (24 -1 -1);
        span    (0 3 3);
    }
}
""")
out.append("vertices\n(" + "\n".join(("    " + l) if not l.startswith("\n") else l.replace("\n    //", "\n    //") for l in m.vert_lines) + "\n);\n")
def norm_block(b):
    lines = b.split("\n")
    return "\n".join(("    " + l.strip()) if i == 0 or l.strip().startswith(("//", "hex", "name")) else l[4:] if l.startswith("            ") else l for i, l in enumerate(lines))
out.append("blocks\n(\n" + "\n\n".join("    " + norm_block(b).lstrip() for b in blocks) + "\n);\n")
out.append("edges\n(\n" + "\n".join("    " + e for e in edges) + "\n);\n")
out.append("faces\n(\n" + "\n".join("    " + f for f in faces) + "\n);\n")
out.append("""defaultPatch
{
    name    defaultWalls;
    type    wall;
}
""")
bnd = ["boundary", "("]
for name, lines in patches:
    bnd.append(f"    {name}")
    bnd.append("    {")
    for l in lines:
        bnd.append("        " + l)
    bnd.append("    }")
bnd.append(");\n")
out.append("\n".join(bnd))
out.append("""mergePatchPairs
(
    (mergeMaster mergeSlave)
);
""")
out.append("// ************************************************************************* //\n")
text = "\n".join(out)
# tidy the comment-inside-block indentation of multi-line block entries
open(sys.argv[1], "w").write(text)
print("wrote", sys.argv[1], len(text.splitlines()), "lines;", m.n, "vertices")
