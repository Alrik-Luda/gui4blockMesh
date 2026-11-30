#!/usr/bin/env python3
"""Writes the two geometry files that the external-geometry fixtures need.

Usage (from ``tests/fixtures/``)::

    python3 generate_geometry.py blockMeshDict/geometry

* ``curve2.vtk``: the centre line of the ``extrudedCircle`` pipe in
  ``variant_external_geometry``. It is a straight line from the inlet plane (x = -4, where the
  inlet face is centred at y = 0.5) to the main cylinder (x = -1, where the shared face is
  centred at y = 0.4), extended past both ends so that every projection has a surface to land
  on.
* ``cone.obj``: the ``triSurface`` cone in ``variant_external_sweep_cone``. The dictionary's
  points lie on the cone r = 1 + z / 2 (radius 1 at z = 0, radius 2 at z = 2), so the projected
  edges are straight lines along the cone. The surface is triangulated, open at both ends and
  extended beyond z = 0 and z = 2.

The files are simple on purpose: they exist so that blockMesh can run the fixtures, not to
look like the OpenFOAM tutorial geometry.
"""

import math
import sys
from pathlib import Path

CURVE_X_START = -5.0
CURVE_X_END = 0.0
CURVE_POINT_COUNT = 21

CONE_Z_START = -0.5
CONE_Z_END = 2.5
CONE_RING_COUNT = 13
CONE_SEGMENT_COUNT = 96


def curve_centre_y(x):
    """Height of the pipe centre line: 0.5 at x = -4 and 0.4 at x = -1."""
    return 0.4 + (-x - 1.0) * (0.1 / 3.0)


def cone_radius(z):
    """Radius of the cone surface at height z."""
    return 1.0 + 0.5 * z


def build_curve_vtk():
    """Legacy ASCII VTK poly line, as OpenFOAM's edgeMesh reader expects."""
    points = []
    for index in range(CURVE_POINT_COUNT):
        x = CURVE_X_START + (CURVE_X_END - CURVE_X_START) * index / (CURVE_POINT_COUNT - 1)
        points.append((x, curve_centre_y(x), 0.0))
    lines = [
        "# vtk DataFile Version 2.0",
        "curve2: centre line of the extrudedCircle pipe (gui4blockMesh fixture)",
        "ASCII",
        "DATASET POLYDATA",
        f"POINTS {len(points)} float",
    ]
    lines += [f"{x:.9g} {y:.9g} {z:.9g}" for x, y, z in points]
    lines.append(f"LINES 1 {len(points) + 1}")
    lines.append(" ".join([str(len(points))] + [str(i) for i in range(len(points))]))
    return "\n".join(lines) + "\n"


def build_cone_obj():
    """Triangulated cone frustum with outward-facing triangles."""
    vertex_lines = []
    for ring in range(CONE_RING_COUNT):
        z = CONE_Z_START + (CONE_Z_END - CONE_Z_START) * ring / (CONE_RING_COUNT - 1)
        radius = cone_radius(z)
        for segment in range(CONE_SEGMENT_COUNT):
            angle = 2.0 * math.pi * segment / CONE_SEGMENT_COUNT
            vertex_lines.append(
                f"v {radius * math.cos(angle):.9g} {radius * math.sin(angle):.9g} {z:.9g}"
            )

    def vertex_number(ring, segment):
        """1-based OBJ index of a vertex."""
        return ring * CONE_SEGMENT_COUNT + segment % CONE_SEGMENT_COUNT + 1

    face_lines = []
    for ring in range(CONE_RING_COUNT - 1):
        for segment in range(CONE_SEGMENT_COUNT):
            low_a = vertex_number(ring, segment)
            low_b = vertex_number(ring, segment + 1)
            high_a = vertex_number(ring + 1, segment)
            high_b = vertex_number(ring + 1, segment + 1)
            # Counter-clockwise seen from outside, so the normals point away from the axis.
            face_lines.append(f"f {low_a} {low_b} {high_b}")
            face_lines.append(f"f {low_a} {high_b} {high_a}")
    header = [
        "# cone r = 1 + z/2 for the sweep fixture (gui4blockMesh)",
        "g cone",
    ]
    return "\n".join(header + vertex_lines + face_lines) + "\n"


def main():
    """Writes both files into the folder given on the command line."""
    if len(sys.argv) != 2:
        sys.exit("usage: generate_geometry.py <output folder>")
    folder = Path(sys.argv[1])
    folder.mkdir(parents=True, exist_ok=True)
    (folder / "curve2.vtk").write_text(build_curve_vtk())
    (folder / "cone.obj").write_text(build_cone_obj())


if __name__ == "__main__":
    main()
