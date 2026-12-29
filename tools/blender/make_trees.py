"""Five of the trees of props.gd, modelled here from plain shapes (no download): godot/models/tree_a.glb, a
round tree; tree_c.glb, a broad oak; tree_d.glb, a slender birch with a pale trunk; tree_e.glb, a slim
spruce of five tiers; tree_f.glb, a pine, four flat storeys well apart. The leafy ones are tufts with ragged rims, laid over each other round a dark
heart (balls of facets read as a pile of balls). Headless:

    blender -b --factory-startup -P tools/blender/make_trees.py -- --out godot/models

They keep what build_tree.py's have, so the game treats them alike: HEIGHT m tall, the foot at the origin,
a trunk under 0.3 m across at its foot, the crown's lowest point at CROWN_BASE (a dwarf walks under it) or
a little higher, inside 1.4 m of the axis; large flat facets in two or three flat greens; two meshes, "trunk"
and "crown", without textures. The same each time (SEED).
"""

import argparse
import math
import random
import sys

import bmesh
import bpy
from mathutils import Vector

HEIGHT = 3.5
CROWN_BASE = 1.7
SEED = 7
BARK = "7a5236"
PINE_BARK = "8a5638"
BIRCH_BARK = "d8d3c4"
BIRCH_MARKS = "57504a"
ROUND = ("66ad4c", "549b43", "3f7d38")
OAK = ("5fa84a", "4c923f", "386f34")
BIRCH = ("84c55c", "6cae4b", "528f40")
SPRUCE = ("4f9468", "42835a", "38724d")
PINE = ("6a9f52", "568a48", "3f6e3a")


def srgb(hex_):
    # glTF base colour factors are linear.
    c = [int(hex_[i:i + 2], 16) / 255 for i in (0, 2, 4)]
    return [x / 12.92 if x <= 0.04045 else ((x + 0.055) / 1.055) ** 2.4 for x in c] + [1.0]


def material(name, hex_):
    m = bpy.data.materials.new(name)
    m.use_nodes = True
    bsdf = m.node_tree.nodes["Principled BSDF"]
    bsdf.inputs["Base Color"].default_value = srgb(hex_)
    bsdf.inputs["Roughness"].default_value = 0.9
    return m


def tuft(bm, rng, at, out, wide, high, lobes=5):
    """A tuft of leaves at `at`, bulging `high` towards `out`: a low dome of facets whose rim, `wide` across from its middle,
    is ragged and hangs a little; closed underneath."""
    at, out = Vector(at), Vector(out).normalized()
    side = out.cross(Vector((0.3, 0.2, 1.0)) if abs(out.z) < 0.9 else Vector((1.0, 0.0, 0.0))).normalized()
    other = out.cross(side)
    turn = rng.uniform(0, math.tau)

    def point(k, across, up, hang=0.0):
        a = turn + math.tau * k / lobes
        return bm.verts.new(at + (side * math.cos(a) + other * math.sin(a)) * wide * across + out * high * up
                            - (out + Vector((0, 0, 0.4))) * wide * hang)

    top = bm.verts.new(at + out * high + side * wide * rng.uniform(-0.12, 0.12))
    ring = [point(k + rng.uniform(-0.1, 0.1), rng.uniform(0.54, 0.66), rng.uniform(0.66, 0.80)) for k in range(lobes)]
    tips = [point(k + rng.uniform(-0.12, 0.12), rng.uniform(0.98, 1.10), rng.uniform(-0.05, 0.05), 0.07) for k in range(lobes)]
    notches = [point(k + 0.5, rng.uniform(0.82, 0.90), rng.uniform(0.12, 0.24), 0.04) for k in range(lobes)]
    under = bm.verts.new(at)

    def face(corners, up, green):
        # Turned by hand: Blender's own guess takes a tuft's hollow side for its outside, and leaves a hole.
        a, b, c = (v.co for v in corners)
        turned = (b - a).cross(c - a).dot(out) * up < 0
        bm.faces.new(corners[::-1] if turned else corners).material_index = green

    for k in range(lobes):
        n = (k + 1) % lobes
        for f in ((top, ring[k], ring[n]), (ring[k], tips[k], notches[k]), (ring[n], notches[k], tips[n])):
            face(f, 1, 0)
        face((ring[k], notches[k], ring[n]), 1, 1)  # between two tips: a little darker
        for f in ((under, notches[k], tips[k]), (under, tips[n], notches[k])):
            face(f, -1, 2)


def heart(bm, at, size, detail):
    """The dark inside of a crown, seen between its tufts."""
    for v in (made := bmesh.ops.create_icosphere(bm, subdivisions=detail, radius=1.0)["verts"]):
        v.co = Vector(at) + Vector((v.co.x * size[0], v.co.y * size[1], v.co.z * size[2]))
    for f in {f for v in made for f in v.link_faces}:
        f.material_index = 2


def leafy(bm, rng, at, size, count, wide, high, lowest=-0.45):
    """`count` tufts spread evenly over an oval at `at`, `size` its half-extents, down to `lowest` of its height."""
    heart(bm, at, [s * 0.97 for s in size], 2 if count > 3 else 1)
    turn = rng.uniform(0, math.tau)
    for k in range(count):
        z = 1.0 - (1.0 - lowest) * (k + 0.35) / count
        a = turn + 2.39996 * k
        flat = math.sqrt(max(0.0, 1.0 - z * z))
        d = Vector((flat * math.cos(a), flat * math.sin(a), z))
        s = rng.uniform(0.88, 1.14)
        tuft(bm, rng, [at[i] + d[i] * size[i] * 0.74 for i in range(3)], (d.x, d.y, d.z + 0.35), wide * s, high * s)


def shade(bm, rng):
    """The greens of the whole crown by its light: the lightest up on it and facing up, the darkest low and under."""
    zs = [v.co.z for v in bm.verts]
    low, tall = min(zs), max(zs) - min(zs)
    for f in bm.faces:
        f.normal_update()
        if f.material_index == 2:
            continue
        light = 0.55 * f.normal.z + 0.75 * (f.calc_center_median().z - low) / tall + rng.uniform(-0.09, 0.09)
        light -= 0.22 * f.material_index
        f.material_index = 0 if light > 0.78 else 1 if light > 0.30 else 2


def trunk(points, sides=7, rng=None, marks=0.0):
    """A trunk along `points` (x, y, z, radius), in facets; `marks`: the share of facets of the second
    material (a birch's)."""
    bm = bmesh.new()
    rings = []
    for k, (x, y, z, r) in enumerate(points):
        rings.append([bm.verts.new((x + r * math.cos(math.tau * (i + k % 2 / 2) / sides),
                                    y + r * math.sin(math.tau * (i + k % 2 / 2) / sides), z)) for i in range(sides)])
    for k in range(len(rings) - 1):
        a, b = rings[k], rings[k + 1]
        for i in range(sides):
            j = (i + 1) % sides
            tris = ((a[i], a[j], b[i]), (a[j], b[j], b[i])) if k % 2 == 0 else ((a[i], b[j], b[i]), (a[i], a[j], b[j]))
            for t in tris:
                bm.faces.new(t).material_index = int(rng is not None and rng.random() < marks)
    bm.faces.new(rings[-1])
    return bm


def tiers(bm, rng, rows, sides=11):
    """A conifer's crown: each row (z of its rim, z of its top, rim radius) a faceted cone hanging over the
    one below, its rim uneven, hollow underneath."""
    for n, (low, high, wide) in enumerate(rows):
        turn = rng.uniform(0, math.tau)
        rim = []
        mid = []
        for i in range(sides):
            a = turn + math.tau * i / sides
            r = wide * rng.uniform(0.88, 1.08)
            rim.append(bm.verts.new((r * math.cos(a), r * math.sin(a), low + rng.uniform(0.0, 0.07))))
            a += math.pi / sides
            r = wide * 0.44 * rng.uniform(0.94, 1.06)  # hollowed, so its rim flares out over the next
            mid.append(bm.verts.new((r * math.cos(a), r * math.sin(a), low + (high - low) * 0.5)))
        top = bm.verts.new((0, 0, high))
        under = bm.verts.new((0, 0, low + 0.22 * (high - low)))
        for i in range(sides):
            j = (i + 1) % sides
            for t, shade in (((rim[i], rim[j], mid[i]), 1), ((mid[i], rim[j], mid[j]), 1),
                             ((mid[i], mid[j], top), 0), ((rim[j], rim[i], under), 2)):
                if shade == 1 and rng.random() < 0.35:
                    shade = 0
                bm.faces.new(t).material_index = shade


def round_tree():
    rng = random.Random(SEED + 4)
    bm = bmesh.new()
    leafy(bm, rng, (0.0, 0.0, 2.58), (1.02, 0.98, 0.84), 11, 0.62, 0.40)
    shade(bm, rng)
    return trunk([(0, 0, 0, .15), (.01, 0, .25, .115), (.03, .01, 1.1, .10), (0, 0, 2.4, .08)]), [BARK], bm, ROUND


def oak():
    rng = random.Random(SEED)
    bm = bmesh.new()
    # One broad mass with a higher crown off its middle: boughs of leaves apart from it left gaps like holes.
    leafy(bm, rng, (0.0, 0.0, 2.42), (1.14, 1.02, 0.56), 11, 0.56, 0.32)
    leafy(bm, rng, (0.14, -0.08, 2.88), (0.70, 0.66, 0.54), 5, 0.52, 0.32, 0.1)
    shade(bm, rng)
    return (trunk([(0, 0, 0, .15), (.01, 0, .25, .115), (0, .02, 1.1, .10), (0, 0, 2.4, .08)]), [BARK], bm, OAK)


def birch():
    rng = random.Random(SEED + 1)
    bm = bmesh.new()
    leafy(bm, rng, (0.0, 0.0, 2.62), (0.58, 0.56, 0.90), 10, 0.42, 0.26, -0.7)
    shade(bm, rng)
    return (trunk([(0, 0, 0, .11), (0, .01, .2, .085), (.02, 0, .55, .08), (.03, .01, .9, .078), (.03, 0, 1.25, .072),
                   (.02, 0, 1.6, .07), (0, 0, 2.3, .06)], 6, rng, 0.14), [BIRCH_BARK, BIRCH_MARKS], bm, BIRCH)


def spruce():
    rng = random.Random(SEED + 2)
    bm = bmesh.new()
    tiers(bm, rng, [(1.70, 2.50, 1.00), (2.10, 2.84, 0.80), (2.48, 3.12, 0.62), (2.82, 3.34, 0.45), (3.10, 3.50, 0.29)])
    return trunk([(0, 0, 0, .14), (0, 0, .2, .11), (0, 0, 2.2, .08)]), [BARK], bm, SPRUCE


def pine():
    rng = random.Random(SEED + 3)
    bm = bmesh.new()
    # Flat storeys well apart, its trunk seen between them: hanging tufts on boughs made a palm of it.
    tiers(bm, rng, [(1.74, 2.12, 1.10), (2.24, 2.60, 0.88), (2.70, 3.04, 0.64), (3.10, 3.50, 0.40)], 9)
    return trunk([(0, 0, 0, .15), (.01, 0, .25, .11), (0, .01, 1.2, .095), (0, 0, 2.2, .08), (0, 0, 3.2, .05)]), [PINE_BARK], bm, PINE


def save(name, out, made):
    wood, barks, crown, greens = made
    for o in list(bpy.context.scene.objects):
        bpy.data.objects.remove(o)
    # The top at HEIGHT to the millimetre: the game scales a tree by it. No leaf under CROWN_BASE.
    top = max(v.co.z for v in crown.verts)
    base = min(v.co.z for v in crown.verts)
    foot = max(base, CROWN_BASE)
    for v in crown.verts:
        v.co.z = foot + (v.co.z - base) * (HEIGHT - foot) / (top - base)
    for part, bm, colours in (("trunk", wood, barks), ("crown", crown, greens)):
        if part == "trunk" or name in ("tree_e", "tree_f"):  # the tufts are turned already
            bmesh.ops.recalc_face_normals(bm, faces=bm.faces)
        bmesh.ops.triangulate(bm, faces=[f for f in bm.faces if len(f.verts) > 3])
        me = bpy.data.meshes.new(part)
        bm.to_mesh(me)
        for k, c in enumerate(colours):
            me.materials.append(material(f"{part}_{k}", c))
        bpy.context.scene.collection.objects.link(bpy.data.objects.new(part, me))
        far = max(math.hypot(v.co.x, v.co.y) for v in me.vertices)
        low, high = min(v.co.z for v in me.vertices), max(v.co.z for v in me.vertices)
        print(f"tree: {name} {part}: {len(me.polygons)} triangles, z {low:.2f} to {high:.2f}, {far:.2f} m from the axis")
        if part == "crown":
            assert low > CROWN_BASE - 0.1 and far <= 1.45, name
    bpy.ops.export_scene.gltf(filepath=f"{out}/{name}.glb", export_format="GLB", export_yup=True, export_texcoords=False,
                              export_normals=True, export_materials="EXPORT", export_animations=False)


p = argparse.ArgumentParser()
p.add_argument("--out", required=True)
a = p.parse_args(sys.argv[sys.argv.index("--") + 1:])
bpy.ops.wm.read_factory_settings(use_empty=True)
for name, make in (("tree_a", round_tree), ("tree_c", oak), ("tree_d", birch), ("tree_e", spruce), ("tree_f", pine)):
    save(name, a.out, make())
