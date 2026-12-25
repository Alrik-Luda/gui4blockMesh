#!/usr/bin/env python3
"""Writes rotor37.txt and rotor67.txt, the blade, hub and casing data of the NASA rotor
templates, from published geometry files.

    convert_rotors.py <pyturbo-aero clone> <ParaTurbo clone>

Sources (both NASA reports are US Government works, free for public use):
  Rotor 37: nasa/pyturbo-aero, tutorials/rotor37 (R37_profile01..06.csv, hub_R37.dat,
            shroud_R37.dat; cm, axis x), after Reid & Moore, NASA TP-1337 (1978).
  Rotor 67: CHOSENX-GPU/ParaTurbo (MIT), data/rotor67/rotor67.geomTurbo (m, axis z), after
            Strazisar et al., NASA TP-2879 (1989), Tables I and II.

Output, metres, axis x, cylindrical (x, r, theta): the blade count; the hub and the casing as
(x, r); then each blade section from hub to tip as its two sides, each from the leading edge
to the trailing edge, resampled to POINTS points clustered toward both edges.
"""
import csv
import math
import sys
from pathlib import Path

POINTS = 41


def resample(side):
    """`side` (list of (x, r, theta)) resampled by arc length, cosine-clustered."""
    lengths = [0.0]
    for a, b in zip(side, side[1:]):
        lengths.append(lengths[-1] + math.dist(cart(a), cart(b)))
    total = lengths[-1]
    out = []
    for i in range(POINTS):
        t = 0.5 * (1 - math.cos(math.pi * i / (POINTS - 1))) * total
        j = max(k for k in range(len(lengths)) if lengths[k] <= t) if t < total else len(side) - 2
        j = min(j, len(side) - 2)
        f = (t - lengths[j]) / max(lengths[j + 1] - lengths[j], 1e-30)
        out.append(tuple(side[j][c] + f * (side[j + 1][c] - side[j][c]) for c in range(3)))
    return out


def cart(p):
    x, r, th = p
    return (x, r * math.cos(th), r * math.sin(th))


def write(path, title, blades, hub, shroud, sections):
    with open(path, "w") as f:
        f.write(f"# {title}\n# Written by convert_rotors.py; metres, axis x, (x r theta).\n")
        f.write(f"blades {blades}\n")
        for name, curve in (("hub", hub), ("casing", shroud)):
            f.write(f"{name} {len(curve)}\n")
            for x, r in curve:
                f.write(f"{x:.7g} {r:.7g}\n")
        f.write(f"sections {len(sections)} {POINTS}\n")
        for a, b in sections:
            for side in (resample(a), resample(b)):
                for x, r, th in side:
                    f.write(f"{x:.7g} {r:.7g} {th:.7g}\n")


def rotor37(root):
    folder = Path(root) / "tutorials/rotor37"
    cm = 0.01
    def curve(name):
        rows = [l.split() for l in open(folder / name) if l.strip()]
        return [(float(x) * cm, float(r) * cm) for x, _, r in rows]
    sections = []
    for k in range(1, 7):
        rows = list(csv.reader(open(folder / f"R37_profile0{k}.csv", encoding="utf-8-sig")))[1:]
        loop = [tuple(float(v) * cm for v in row) for row in rows if row][:-1]
        cyl = [(x, math.hypot(y, z), math.atan2(z, y)) for x, y, z in loop]
        le = min(range(len(cyl)), key=lambda i: cyl[i][0])
        te = max(range(len(cyl)), key=lambda i: cyl[i][0])
        n = len(cyl)
        forward = [cyl[(le + i) % n] for i in range((te - le) % n + 1)]
        backward = [cyl[(le - i) % n] for i in range((le - te) % n + 1)]
        sections.append((forward, backward))
    write(Path(__file__).parent / "rotor37.txt",
          "NASA Rotor 37 (Reid & Moore, NASA TP-1337, 1978), via nasa/pyturbo-aero",
          36, curve("hub_R37.dat"), curve("shroud_R37.dat"), sections)


def rotor67(root):
    lines = (Path(root) / "data/rotor67/rotor67.geomTurbo").read_text().split("\n")
    def zr(start):
        i = lines.index("ZR", start)
        n = int(lines[i + 1])
        return [(float(a), float(b)) for a, b in (lines[i + 2 + j].split() for j in range(n))], i
    hub, i = zr(0)
    shroud, _ = zr(i + 1)
    sides = {}
    for name in ("suction", "pressure"):
        i = lines.index(name)
        count = int(lines[i + 2])
        j = i + 3
        found = []
        while len(found) < count:
            if lines[j].strip() == "XYZ":
                n = int(lines[j + 1])
                pts = [tuple(map(float, lines[j + 2 + k].split())) for k in range(n)]
                found.append([(z, math.hypot(x, y), math.atan2(y, x)) for x, y, z in pts])
                j += 2 + n
            else:
                j += 1
        sides[name] = found
    sections = list(zip(sides["suction"], sides["pressure"]))
    write(Path(__file__).parent / "rotor67.txt",
          "NASA Rotor 67 (Strazisar et al., NASA TP-2879, 1989), via CHOSENX-GPU/ParaTurbo",
          22, hub, shroud, sections)


if __name__ == "__main__":
    rotor37(sys.argv[1])
    rotor67(sys.argv[2])
