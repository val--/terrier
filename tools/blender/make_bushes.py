"""The bushes of the meadow (crates/gd/src/wild.rs), modelled here from plain shapes (no download): crates/gd/src/bushes.txt. Headless:

    blender -b --factory-startup -P tools/blender/make_bushes.py -- --out crates/gd/src/bushes.txt

Each is a mound of a few rounded masses, covered with folded leaves over a dark heart. A text and not a .glb: the game lays them in the mesh of
their chunk, with the grass, so that a bush costs no draw of its own. How much of the sky each corner sees is worked out here (`sky`) and kept as
its light; the greens are the game's. No leaf is over HIGH nor further than WIDE from the middle: a bush stays in its block, turned any way.
The same each time (SEED).

The file: `bush`, then its triangles `t`, three corners of seven whole numbers: x, y (up), z in millimetres, the normal in hundredths, the light in
hundredths; then `b`, where a berry or a blossom goes, x, y, z in millimetres and its bunch's number.
"""

import argparse
import math
import random
import sys

import bmesh
from mathutils import Vector
from mathutils.bvhtree import BVHTree

SEED = 11
HIGH = 0.385
WIDE = 0.40
UP = Vector((0, 0, 1))
# The masses of each bush: x, y, z of the middle, radius, how high for its width.
BUSHES = (
    ((0.0, 0.0, 0.13, 0.215, 0.95), (0.17, 0.05, 0.08, 0.15, 0.95), (-0.12, 0.14, 0.08, 0.155, 0.9), (-0.08, -0.16, 0.07, 0.15, 0.9)),
    ((-0.07, 0.02, 0.14, 0.20, 1.0), (0.13, -0.05, 0.11, 0.18, 0.9), (0.02, 0.18, 0.06, 0.14, 0.9), (-0.14, -0.14, 0.06, 0.135, 0.9)),
    ((0.03, 0.04, 0.12, 0.22, 0.9), (-0.17, 0.02, 0.08, 0.155, 1.0), (0.08, -0.17, 0.08, 0.15, 1.0), (0.17, 0.14, 0.05, 0.125, 0.9)),
)
LEAVES_A_AREA = 205.0  # per square metre of a mass
BUNCHES = 7


def over(masses, p, but=None, grown=1.0):
    """Whether `p` is inside one of the masses, `but` left out."""
    return any(k != but and ((p.x - x) ** 2 + (p.y - y) ** 2 + ((p.z - z) / tall) ** 2) < (r * grown) ** 2
               for k, (x, y, z, r, tall) in enumerate(masses))


def spots(rng, mass, count):
    """`count` places spread evenly over a mass, and the way out at each."""
    x, y, z, r, tall = mass
    turn = rng.uniform(0, math.tau)
    for k in range(count):
        h = 1 - 2 * (k + 0.5) / count
        a = turn + 2.39996 * k + rng.uniform(-0.25, 0.25)
        flat = math.sqrt(1 - h * h)
        d = Vector((flat * math.cos(a), flat * math.sin(a), h))
        yield Vector((x + d.x * r, y + d.y * r, z + d.z * r * tall)), Vector((d.x, d.y, d.z / tall)).normalized()


def leaf(rng, at, out):
    """A leaf folded along its middle: it lies on the mass as a tile, its tip lifted and hanging outwards. Its two triangles, and its tip."""
    down = (-UP + out * out.z)
    if down.length < 0.25:
        a = rng.uniform(0, math.tau)
        down = Vector((math.cos(a), math.sin(a), 0))
    down = (down.normalized() + out.cross(down.normalized()) * rng.uniform(-0.75, 0.75)).normalized()
    along = (down + out * rng.uniform(0.35, 0.75)).normalized()
    side = along.cross(out).normalized()
    face = side.cross(along).normalized()
    if face.dot(out) < 0:
        face = -face
    size = rng.uniform(0.85, 1.2)
    long, wide = 0.125 * size, 0.046 * size
    root = at - along * long * 0.4 - out * 0.004
    tip = root + along * long - face * long * 0.10
    mid = root + along * long * 0.42
    left, right = mid + side * wide + face * 0.016, mid - side * wide + face * 0.016
    return (root, left, tip), (root, tip, right)


def turned(t, out):
    a, b, c = t
    return t if (b - a).cross(c - a).dot(out) >= 0 else (a, c, b)


def bush(rng, masses):
    """Its triangles, as (corners, normals, how far each is from the heart), and the places of its berries."""
    made = []
    for k, mass in enumerate(masses):
        bm = bmesh.new()
        bmesh.ops.create_icosphere(bm, subdivisions=1, radius=1.0)
        x, y, z, r, tall = mass
        for f in bm.faces:
            corners = [Vector((x + v.co.x * r * 0.9, y + v.co.y * r * 0.9, max(0.0, z + v.co.z * r * tall * 0.9))) for v in f.verts]
            if max(c.z for c in corners) < 0.01 or all(over(masses, c, k, 0.9) for c in corners):
                continue
            made.append((corners, [v.co.normalized() for v in f.verts], (0.0, 0.0, 0.0)))
        bm.free()
        for at, out in spots(rng, mass, round(LEAVES_A_AREA * 4 * math.pi * r * r)):
            if at.z < 0.03 or over(masses, at, k, 0.97):
                continue
            for t in leaf(rng, at, out):
                t = turned(t, out)
                flat = (t[1] - t[0]).cross(t[2] - t[0]).normalized()
                # Between the leaf's own and the mass's: the leaves tell apart, and the whole is round.
                normal = (flat * 0.55 + out * 0.45).normalized()
                root = at - out * 0.004
                far = [min(1.0, max(0.0, (c - root).dot(out) / 0.05 + 0.3)) for c in t]
                made.append(([c.copy() for c in t], [normal] * 3, far))  # scaled below, each corner once
    top = max(c.z for t in made for c in t[0])
    wide = max(math.hypot(c.x, c.y) for t in made for c in t[0])
    for t in made:
        for c in t[0]:
            c.x *= WIDE / wide
            c.y *= WIDE / wide
            c.z = max(0.0, c.z) * HIGH / top
    return made


def sky(tree, p, normal):
    """How much of the sky `p` sees, 0 to 1."""
    seen = whole = 0.0
    for k in range(64):
        h = (k + 0.5) / 64
        a = 2.39996 * k
        flat = math.sqrt(1 - h * h)
        d = Vector((flat * math.cos(a), flat * math.sin(a), h))
        weight = 0.35 + max(0.0, d.dot(normal))
        whole += weight
        if tree.ray_cast(p + normal * 0.006 + d * 0.004, d, 0.22)[0] is None:
            seen += weight
    return seen / whole


def berries(rng, made, tree):
    """Bunches of three where the bush shows them best: on its upper half and all round."""
    turn = rng.uniform(0, math.tau)
    for k in range(BUNCHES):
        high = k >= BUNCHES - 2  # the last ones on its top
        a = turn + math.tau * (k / 2 if high else k / (BUNCHES - 2)) + rng.uniform(-0.2, 0.2)
        tilt = rng.uniform(0.95, 1.2) if high else rng.uniform(0.35, 0.65)
        d = Vector((math.cos(a) * math.cos(tilt), math.sin(a) * math.cos(tilt), math.sin(tilt)))
        hit, normal, _, _ = tree.ray_cast(Vector((0, 0, 0.1)) + d, -d)
        if hit is None:
            continue
        side = d.cross(UP).normalized()
        up = side.cross(d).normalized()
        for n, (s, u) in enumerate(((-0.034, 0.016), (0.034, 0.020), (0.002, -0.036))):
            p = hit + side * s + up * u
            again = tree.ray_cast(p + d * 0.3, -d)[0]
            p = (again if again is not None and (again - p).length < 0.05 else p) + d * 0.020
            p.z = min(p.z, HIGH - 0.018)  # its blossom stands over it
            yield p, k


p = argparse.ArgumentParser()
p.add_argument("--out", required=True)
args = p.parse_args(sys.argv[sys.argv.index("--") + 1:])
lines = []
for n, masses in enumerate(BUSHES):
    rng = random.Random(SEED + n)
    made = bush(rng, masses)
    points = [c for t in made for c in t[0]]
    tree = BVHTree.FromPolygons(points, [(i, i + 1, i + 2) for i in range(0, len(points), 3)])
    lines.append("bush")
    for corners, normals, far in made:
        numbers = []
        for c, m, f in zip(corners, normals, far):
            light = (0.34 + 0.50 * sky(tree, c, m) + 0.26 * c.z / HIGH) * (0.72 + 0.28 * f)
            # Blender's (x, y, z) is the game's (x, z, -y).
            numbers += [c.x * 1000, c.z * 1000, -c.y * 1000, m.x * 100, m.z * 100, -m.y * 100, light * 100]
        lines.append("t " + " ".join(str(round(v)) for v in numbers))
    hung = list(berries(rng, made, tree))
    lines += [f"b {c.x * 1000:.0f} {c.z * 1000:.0f} {-c.y * 1000:.0f} {k}" for c, k in hung]
    print(f"bush {n}: {len(made)} triangles, {len(hung)} berries")
with open(args.out, "w", encoding="utf-8", newline="\n") as f:
    f.write("\n".join(lines) + "\n")
