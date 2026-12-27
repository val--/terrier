"""Four more trees for props.gd, modelled here from plain shapes (no download): godot/models/tree_c.glb, a
broad oak of several lumps of leaves; tree_d.glb, a slender birch with a pale trunk; tree_e.glb, a slim
spruce of five tiers; tree_f.glb, a pine, flat clumps on a bare leaning trunk. Headless:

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
OAK = ("5aa648", "4a913e")
BIRCH = ("78bd55", "66a948")
SPRUCE = ("4f9468", "42835a", "38724d")
PINE = ("568f52", "467d47")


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


def lump(bm, rng, at, size, rough=0.13, detail=2, shades=2):
    """A rounded lump of leaves in flat facets at `at`, `size` its half-extents, its underside flatter; its
    lower facets and a few others take the darker green."""
    made = bmesh.ops.create_icosphere(bm, subdivisions=detail, radius=1.0)["verts"]
    turn = rng.uniform(0, math.tau)
    push = [Vector((rng.gauss(0, 1), rng.gauss(0, 1), rng.gauss(0, 1))).normalized() for _ in range(5)]
    for v in made:
        d = v.co.normalized()
        r = 1 + rough * sum(max(0.0, d.dot(p)) ** 3 for p in push) - rough + rng.uniform(-0.4, 0.4) * rough
        x, y, z = d * r
        x, y = x * math.cos(turn) - y * math.sin(turn), x * math.sin(turn) + y * math.cos(turn)
        if z < 0:
            z *= 0.72
        v.co = Vector((at[0] + x * size[0], at[1] + y * size[1], at[2] + z * size[2]))
    for f in {f for v in made for f in v.link_faces}:
        f.normal_update()
        dark = f.normal.z < -0.05 or f.normal.dot(push[0]) > 0.72
        f.material_index = min(shades - 1, int(dark))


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


def oak():
    rng = random.Random(SEED)
    bm = bmesh.new()
    lump(bm, rng, (0.0, 0.0, 2.72), (0.86, 0.86, 0.80))
    for k in range(5):
        a = math.tau * k / 5 + rng.uniform(-0.2, 0.2)
        out = rng.uniform(0.62, 0.74)
        s = rng.uniform(0.52, 0.64)
        lump(bm, rng, (out * math.cos(a), out * math.sin(a), 2.22 + 0.22 * (k % 2)), (s, s, s * 0.80))
    return (trunk([(0, 0, 0, .15), (.01, 0, .25, .115), (0, .02, 1.1, .10), (0, 0, 2.4, .08)]), [BARK], bm, OAK)


def birch():
    rng = random.Random(SEED + 1)
    bm = bmesh.new()
    # One tall oval, with two low shoulders: balls on top of each other read as a pile.
    for at, size in (((0.0, 0.0, 2.72), (0.64, 0.62, 0.84)), ((0.36, -0.14, 2.30), (0.40, 0.38, 0.44)),
                     ((-0.32, 0.22, 2.46), (0.42, 0.40, 0.50))):
        lump(bm, rng, at, size, 0.12)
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
    for at, size in (((0.10, 0.05, 3.10), (0.80, 0.76, 0.40)), ((-0.56, 0.16, 2.56), (0.60, 0.56, 0.28)),
                     ((0.60, -0.36, 2.38), (0.58, 0.54, 0.27)), ((0.16, 0.66, 2.32), (0.50, 0.48, 0.24))):
        lump(bm, rng, at, size, 0.12)
    wood = trunk([(0, 0, 0, .14), (.01, 0, .25, .105), (.05, .02, 1.2, .09), (.02, .03, 2.1, .08), (.08, .05, 3.0, .055)])
    # A bough to each lower clump.
    for x, y, z in ((-0.5, 0.15, 2.5), (0.54, -0.32, 2.32), (0.15, 0.6, 2.26)):
        root = Vector((.03, .02, z - 0.42))
        way = Vector((x, y, z)) - root
        side = way.cross(Vector((0, 0, 1))).normalized() * 0.045
        up = side.cross(way).normalized() * 0.045
        a = [wood.verts.new(root + o) for o in (side, up, -side, -up)]
        tip = wood.verts.new(root + way)
        for i in range(4):
            wood.faces.new((a[i], a[(i + 1) % 4], tip))
    return wood, [PINE_BARK], bm, PINE


def save(name, out, made):
    wood, barks, crown, greens = made
    for o in list(bpy.context.scene.objects):
        bpy.data.objects.remove(o)
    # The top at HEIGHT to the millimetre: the game scales a tree by it.
    top = max(v.co.z for v in crown.verts)
    base = min(v.co.z for v in crown.verts)
    for v in crown.verts:
        v.co.z = base + (v.co.z - base) * (HEIGHT - base) / (top - base)
    for part, bm, colours in (("trunk", wood, barks), ("crown", crown, greens)):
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
for name, make in (("tree_c", oak), ("tree_d", birch), ("tree_e", spruce), ("tree_f", pine)):
    save(name, a.out, make())
