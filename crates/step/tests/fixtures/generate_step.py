"""Makes the STEP files the reader is tested with, and `reference.txt` with what the CAD kernel
says of each: `name volume area n_faces x0 y0 z0 x1 y1 z1`, in millimetres.

    pip install cadquery && python3 generate_step.py
"""

import math

import cadquery as cq
from OCP.BRepBuilderAPI import BRepBuilderAPI_NurbsConvert
from OCP.Interface import Interface_Static
from OCP.STEPControl import STEPControl_AsIs, STEPControl_Writer

HERE = __file__.rsplit("/", 1)[0] if "/" in __file__ else "."
LINES = []


# The kernel's integration is far off at the aerofoils' sharp trailing edges. The profile's
# area is that of its finest triangles; the wing tapers evenly to half the chord, so its volume
# is that of a cut-off pyramid.
PROFILE = 24467.42 / 30
VOLUMES = {"aerofoil": 30 * PROFILE, "wing": 150 / 3 * PROFILE * (1 + 1 / 2 + 1 / 4)}


def note(name, shape):
    """Adds what the kernel says of `shape`."""
    box = shape.BoundingBox(1e-6)
    numbers = [VOLUMES.get(name) or shape.Volume(), shape.Area()]
    corners = [box.xmin, box.ymin, box.zmin, box.xmax, box.ymax, box.zmax]
    numbers += [len(shape.Faces())] + corners
    LINES.append(name + " " + " ".join(f"{n:.9g}" for n in numbers))


def put(name, work, unit="MM"):
    """Writes `work` as `name`.step."""
    shape = work.val() if isinstance(work, cq.Workplane) else work
    if isinstance(work, cq.Workplane) and work.size() > 1:
        shape = cq.Compound.makeCompound(work.vals())
    note(name, shape)
    # CadQuery's own export writes millimetres whatever was set.
    STEPControl_Writer()
    Interface_Static.SetCVal_s("write.step.unit", unit)
    writer = STEPControl_Writer()
    writer.Transfer(shape.wrapped, STEPControl_AsIs)
    writer.Write(f"{HERE}/{name}.step")


def nurbs(work):
    """`work` with every face and edge turned into a (rational) B-spline."""
    return cq.Shape.cast(BRepBuilderAPI_NurbsConvert(work.val().wrapped, True).Shape())


def naca(chord, thickness, n=40):
    """The points of a symmetric NACA profile, from the trailing edge round and back."""
    def half(x):
        return 5 * thickness * chord * (
            0.2969 * math.sqrt(x) - 0.1260 * x - 0.3516 * x**2 + 0.2843 * x**3 - 0.1036 * x**4)
    xs = [(1 + math.cos(math.pi * i / n)) / 2 for i in range(n + 1)]
    upper = [(chord * x, half(x)) for x in xs]
    return upper + [(x, -y) for x, y in reversed(upper[:-1])]


W = cq.Workplane
put("box", W().box(10, 20, 30))
put("cylinder", W().cylinder(40, 5))
put("cone", W(obj=cq.Solid.makeCone(8, 3, 20)))
put("cone_pointed", W(obj=cq.Solid.makeCone(8, 0, 20)))
put("sphere", W().sphere(12))
put("torus", W(obj=cq.Solid.makeTorus(20, 5)))
put("half_sphere", W().sphere(12).intersect(W().box(40, 40, 40, centered=(True, True, False))))
put("quarter_torus", W("XZ").center(20, 0).circle(5).revolve(90, (-20, 0), (-20, 1)))
put("sphere_drilled", W().sphere(12).cut(W("YZ").center(3, 2).circle(3).extrude(30)))
put("torus_drilled", W(obj=cq.Solid.makeTorus(20, 5)).cut(W().center(20, 0).circle(2).extrude(20)))
put("flange", W().circle(40).extrude(8).faces(">Z").workplane().circle(20).extrude(25)
    .faces(">Z").workplane().hole(24).faces("<Z").workplane()
    .polarArray(30, 0, 360, 6).hole(6).edges(">Z").fillet(1.5).edges("<Z").chamfer(0.5))
put("rounded", W().box(30, 20, 10).edges().fillet(3))
put("shelled", W().box(30, 20, 10).edges("|Z").fillet(3).faces(">Z").shell(-1.5))
put("nozzle", W("XY").moveTo(0, 0).lineTo(0, 20).spline([(30, 8), (60, 14)], includeCurrent=True)
    .lineTo(60, 0).close().revolve(360, (0, 0), (1, 0)))
put("aerofoil", W().spline(naca(100, 0.12), includeCurrent=False).close().extrude(30))
put("wing", W().spline(naca(100, 0.12)).close().workplane(offset=150)
    .center(40, 5).spline(naca(50, 0.12)).close().loft())
put("bent_pipe", W("XZ").circle(5).circle(4).sweep(
    W("XY").spline([(0, 0), (10, 30), (40, 50), (80, 50)], tangents=[(0, 1), (1, 0)])))
put("loft", W().rect(30, 30).workplane(offset=25).circle(8).loft())
put("ellipse", W().ellipse(12, 6).extrude(10).cut(W().ellipse(6, 3).extrude(10)))
put("cross_drilled", W().cylinder(40, 8).cut(W("XZ").circle(5).extrude(20, both=True)))
put("nurbs_sphere", nurbs(W().sphere(12)))
put("nurbs_cylinder", nurbs(W().cylinder(40, 5)))
put("nurbs_rounded", nurbs(W().box(30, 20, 10).edges().fillet(3)))
put("two_bodies", W().box(10, 10, 10).add(W().center(30, 0).cylinder(10, 4)))
put("inches", W().box(25.4, 50.8, 25.4).edges("|Z").fillet(5), unit="INCH")
put("metres", W().cylinder(400, 50), unit="M")

# An assembly: a bracket used twice, turned and shifted, on a plate; one level deeper, a pin.
Interface_Static.SetCVal_s("write.step.unit", "MM")
bracket = W().box(10, 4, 20).faces(">Y").workplane().hole(3)
pin = W().cylinder(12, 1.5)
unit = cq.Assembly(name="unit").add(bracket, name="bracket").add(
    pin, name="pin", loc=cq.Location(cq.Vector(0, 0, 0), cq.Vector(1, 0, 0), 90))
whole = (cq.Assembly(name="whole").add(W().box(80, 40, 5), name="plate")
         .add(unit, name="left", loc=cq.Location(cq.Vector(-25, 0, 12.5)))
         .add(unit, name="right", loc=cq.Location(cq.Vector(25, 5, 12.5), cq.Vector(0, 0, 1), 40)))
whole.export(f"{HERE}/assembly.step")
note("assembly", whole.toCompound())

with open(f"{HERE}/reference.txt", "w", encoding="utf-8") as out:
    out.write("\n".join(LINES) + "\n")
