"""Models the outfits of the modular dwarf (male_v3) from his own body, no Tripo: whole ones, from
the neck to the feet, each one piece (OUTFITS), and two hats. Headless:

    blender -b --factory-startup -P tools/blender/make_clothes.py                 # build, render
    blender -b --factory-startup -P tools/blender/make_clothes.py -- --finish     # also godot/models/parts/
    godot --headless --path godot --import

A garment is the skin under it, cut straight at its hems, pushed out along its normals, smoothed
(no briefs, toes or navel showing through) and kept clear of the skin, then given a thickness and
the body's weights, so the base's clips drive it. Boots are remeshed first, which closes the toes
into one shape. Hats are rigid. Each material is a colour zone of the piece's sidecar (README,
Catalogue contract), without a texture.
"""

import json
import math
import os
import sys

import bmesh
import bpy
import numpy as np
from mathutils import Matrix, Vector, geometry
from mathutils.bvhtree import BVHTree
from mathutils.kdtree import KDTree

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import fit_pieces as F  # noqa: E402
from base_masks import neck_line  # noqa: E402

RENDER = os.path.join(F.ROOT, "out", "clothes.png")
AXIS = Vector((-0.03, 0, 0))  # the trunk's, at the belt
# The vest's armholes: a ball round the top of the (left) arm, then a sleeve along it to the hand (the
# points from the shoulder to the elbow, the wrist and past it).
ARMHOLE = 0.104
SLEEVE = 0.088
ARM = [Vector((-0.095, 0.222, 0.546)), Vector((-0.092, 0.262, 0.515)), Vector((-0.034, 0.353, 0.434)), Vector((0.02, 0.45, 0.37))]
# The (left) armpit's fold, and how far about it the cloth is drawn smooth (`relax`).
ARMPIT = (Vector((-0.135, 0.178, 0.495)), Vector((-0.045, 0.178, 0.490)))
ARMPIT_ROOM = 0.060
ARM_BONES = ("Upperarm", "Elbow", "Forearm", "Hand")
NECK_BONES = ("NeckTwist", "Head", "Jaw", "Mouth", "Lip", "Cheek")
BELT_OUT = 0.018
BUCKLE, BUCKLE_BAR = (0.062, 0.048), 0.011  # across and high, and how wide its bar is
HEM, HEM_CUT = 0.340, 0.374  # the vest's hem, and where the strip that makes it begins
SOLE = 0.020  # a boot's sole, how thick and how far out
SOLE_OUT = 0.006
TOES = 0.045  # a boot closes over the foot ahead of this
HAIR_ROOM = 0.030  # hats off the skull: the hair at the back of the head stays under them
# Zones: material -> (label, palette, colour it starts with).
ZONES = {
    "cloth": ("Trousers", "workwear", "#4b5058"),
    "shirt": ("Shirt", "workwear", "#b3a68c"),
    "vest": ("Vest", "leather", "#7d5234"),
    "belt": ("Belt", "leather", "#3a2a22"),
    "buckle": ("Buckle", "metal", "#c9a55a"),
    "leather": ("Leather", "leather", "#553623"),
    "cuff": ("Cuffs", "leather", "#a8744a"),
    "sole": ("Soles", "leather", "#3a2a22"),
    "coat": ("Coat", "cloth", "#4a6fa8"),
    "knit": ("Wool", "cloth", "#3f7f6e"),
    "rib": ("Ribs", "cloth", "#c8b9a0"),
    "pouch": ("Pouches", "leather", "#a8744a"),
    "fur": ("Fur", "hair", "#e9e4da"),
    "wool": ("Wool", "cloth", "#6e9d4f"),
    "rim": ("Rim", "cloth", "#c8b9a0"),
    "iron": ("Iron", "metal", "#9aa0a8"),
    "band": ("Band", "metal", "#c9a55a"),
    "horn": ("Horns", "hair", "#e9e4da"),
}


def material(name):
    m = bpy.data.materials.get(name)
    if m is None:
        m = bpy.data.materials.new(name)
        c = ZONES[name][2]
        rgb = [int(c[i:i + 2], 16) / 255 for i in (1, 3, 5)]
        lin = [v / 12.92 if v <= 0.04045 else ((v + 0.055) / 1.055) ** 2.4 for v in rgb]
        m.use_nodes = True
        m.node_tree.nodes["Principled BSDF"].inputs["Base Color"].default_value = (*lin, 1)
        m.node_tree.nodes["Principled BSDF"].inputs["Roughness"].default_value = 0.9
        m.diffuse_color = (*lin, 1)
    return m


class Body:
    """The body in the bind pose: its welded surface, its regions."""

    def __init__(self, obj, region):
        self.obj = obj
        self.region = region
        self.bvh = F.body_bvh(obj)

    def skin(self, regions, cuts=()):
        """A bmesh of the skin of `regions`, cut by the planes `cuts` ((point, normal): what is on
        the normal's side goes)."""
        bm = bmesh.new()
        bm.from_mesh(self.obj.data)
        bm.verts.ensure_lookup_table()
        keep = bm.verts.layers.int.new("keep")
        for v in bm.verts:
            v[keep] = int(self.region[v.index] in regions)
        bmesh.ops.remove_doubles(bm, verts=bm.verts, dist=1e-5)
        bmesh.ops.delete(bm, geom=[f for f in bm.faces if not all(v[keep] for v in f.verts)], context="FACES")
        for point, normal in cuts:
            bmesh.ops.bisect_plane(bm, geom=bm.verts[:] + bm.edges[:] + bm.faces[:], plane_co=point,
                                   plane_no=normal, clear_outer=True)
        bmesh.ops.delete(bm, geom=[v for v in bm.verts if not v.link_faces], context="VERTS")
        bm.normal_update()
        return bm

    def clear(self, bm, out, verts=None, skin=None):
        """Moves the vertices nearer the skin (or the part of it in the tree `skin`) than `out` to it."""
        for v in verts or bm.verts:
            at, normal, _, _ = (skin or self.bvh).find_nearest(v.co)
            if at is not None and (v.co - at).dot(normal) < out:
                v.co = at + normal * out


def largest(bm, count=1):
    """Keeps the `count` largest connected pieces."""
    left, pieces = set(bm.faces), []
    while left:
        todo, piece = [left.pop()], []
        while todo:
            f = todo.pop()
            piece.append(f)
            for e in f.edges:
                for g in e.link_faces:
                    if g in left:
                        left.discard(g)
                        todo.append(g)
        pieces.append(piece)
    pieces.sort(key=len)
    bmesh.ops.delete(bm, geom=[f for p in pieces[:-count] for f in p], context="FACES")


def garment(body, bm, out, passes=10, flat_hems=True, skin=None):
    """The skin `bm` pushed `out` metres (model units) and smoothed, clear of the skin (of `skin` alone if given)."""
    for v in bm.verts:
        v.co += v.normal * out
    for _ in range(passes):
        bmesh.ops.smooth_vert(bm, verts=[v for v in bm.verts if not v.is_boundary], factor=0.5,
                              use_axis_x=True, use_axis_y=True, use_axis_z=True)
        if flat_hems:  # a hem's vertices slide along it
            rim = {v: [e.other_vert(v) for e in v.link_edges if e.is_boundary] for v in bm.verts if v.is_boundary}
            new = {v: v.co.lerp((n[0].co + n[1].co) / 2, 0.4) for v, n in rim.items() if len(n) == 2}
            for v, co in new.items():
                v.co = co
        body.clear(bm, out, skin=skin)
    bm.normal_update()


def in_armpit(p):
    """1 in an armpit's fold, 0 from ARMPIT_ROOM off."""
    p, (a, b) = Vector((p.x, abs(p.y), p.z)), ARMPIT
    t = min(max((p - a).dot(b - a) / (b - a).length_squared, 0.0), 1.0)
    return 1.0 - smoothstep(0.4 * ARMPIT_ROOM, ARMPIT_ROOM, (p - a.lerp(b, t)).length)


def relax(bm, where, passes=30):
    """Draws the cloth smooth across the armpits, `where(point)` from 0 to 1. There `garment` keeps a point clear
    of the arm and the next clear of the flank, and a raised arm would unfold them into teeth; no skin shows
    there, so none need be cleared."""
    much = {v: where(v.co) for v in bm.verts}
    much = {v: m for v, m in much.items() if m > 0}
    for _ in range(passes):
        new = {}
        for v, m in much.items():
            near = [e.other_vert(v) for e in v.link_edges if e.is_boundary or not v.is_boundary]
            if near:
                new[v] = v.co.lerp(sum((n.co for n in near), Vector()) / len(near), 0.5 * m)
        for v, co in new.items():
            v.co = co
    bm.normal_update()


def thicken(obj, thickness):
    m = obj.modifiers.new("thick", "SOLIDIFY")
    m.thickness = thickness
    m.offset = -1.0
    F.select_only(obj)
    bpy.ops.object.modifier_apply(modifier=m.name)


def finish_mesh(name, bm, paint, thickness=0.004):
    """An object of `bm`, `paint(face centre) -> material name` per face."""
    obj = F.new_object(name, bm)
    thicken(obj, thickness) if thickness else None
    slots = {}
    for p in obj.data.polygons:
        mat = paint(p.center)
        if mat not in slots:
            slots[mat] = len(obj.data.materials)
            obj.data.materials.append(material(mat))
        p.material_index = slots[mat]
        p.use_smooth = True
    return obj


def join(name, objs):
    F.select_only(objs[0])
    for o in objs:
        o.select_set(True)
    bpy.context.view_layer.objects.active = objs[0]
    bpy.ops.object.join()
    objs[0].name = name
    return objs[0]


def solid(name, mat, make, matrix=None, smooth=True):
    """An object of one material: `make(bm)` adds bmesh primitives."""
    bm = bmesh.new()
    make(bm)
    if matrix is not None:
        bmesh.ops.transform(bm, matrix=matrix, verts=bm.verts)
    obj = F.new_object(name, bm)
    obj.data.materials.append(material(mat))
    for p in obj.data.polygons:
        p.use_smooth = smooth
    return obj


def girth(body, z, sides=36, smooth=4):
    """How far the trunk's skin is from its axis at height `z`, all round, the hollows filled."""
    out = []
    for i in range(sides):
        d = Vector((math.cos(math.tau * i / sides), math.sin(math.tau * i / sides), 0))
        hit = body.bvh.ray_cast(AXIS + d * 0.235 + Vector((0, 0, z)), -d)[0]
        out.append((hit - AXIS - Vector((0, 0, z))).length if hit else 0.0)
    for _ in range(smooth):
        out = [max(r, (out[i - 1] + out[(i + 1) % sides]) / 2) for i, r in enumerate(out)]
    return out


def band(body, low, high, out, mat, name, thick=0.006):
    """A belt: an even ring round the trunk between two heights."""
    bm = bmesh.new()
    far = [max(r) for r in zip(*(girth(body, low + (high - low) * k / 3) for k in range(4)))]
    n = len(far)
    rows = [[bm.verts.new(AXIS + Vector((math.cos(math.tau * i / n), math.sin(math.tau * i / n), 0)) * (far[i] + o)
                          + Vector((0, 0, z))) for i in range(n)]
            for z, o in ((low, out - thick), (low, out), (high, out), (high, out - thick))]
    for a, b in zip(rows, rows[1:]):
        for i in range(n):
            bm.faces.new((a[i], a[(i + 1) % n], b[(i + 1) % n], b[i]))
    obj = finish_mesh(name, bm, lambda c: mat, 0.0)
    for p in obj.data.polygons:
        p.use_smooth = abs(p.normal.z) < 0.5
    return obj


def buckle(body, z, out):
    """A frame with round corners, the belt showing through it, and its prong; its middle `out` off the skin."""
    front = body.bvh.ray_cast(Vector((1, 0, z)), Vector((-1, 0, 0)))[0].x + out

    def outline(wide, high, corner, steps=4):
        for k in range(4):
            mid = Vector(((1, -1, -1, 1)[k] * (wide / 2 - corner), (1, 1, -1, -1)[k] * (high / 2 - corner)))
            for s in range(steps + 1):
                a = math.tau / 4 * (k + s / steps)
                yield mid + corner * Vector((math.cos(a), math.sin(a)))

    def make(bm):
        w, h = BUCKLE
        # Round the bar: the back, the outer face, the front, the hole's side.
        rings = [[bm.verts.new((x, p.x, p.y)) for p in outline(w - 2 * inset, h - 2 * inset, corner)]
                 for x, inset, corner in ((-0.005, 0.0, 0.012), (0.003, 0.0, 0.012), (0.006, 0.003, 0.010),
                                          (0.006, BUCKLE_BAR - 0.003, 0.005), (0.003, BUCKLE_BAR, 0.003), (-0.005, BUCKLE_BAR, 0.003))]
        for a, b in zip(rings, rings[1:]):
            for i in range(len(a)):
                j = (i + 1) % len(a)
                bm.faces.new((a[i], a[j], b[j], b[i]))
        prong = bmesh.ops.create_cube(bm, size=1)["verts"]
        bmesh.ops.transform(bm, verts=prong, matrix=Matrix.Translation((0.004, 0.003, 0)) @ Matrix.Diagonal((0.007, w - 0.010, 0.006, 1)))
        bmesh.ops.recalc_face_normals(bm, faces=bm.faces)

    return solid("buckle", "buckle", make, Matrix.Translation((front, 0, z)), smooth=False)


# --- The pieces -------------------------------------------------------------------------------------


def trousers(body):
    bm = body.skin(("hips", "thighs", "shins", "torso"), [((0, 0, 0.328), (0, 0, 1)), ((0, 0, 0.078), (0, 0, -1))])
    largest(bm)
    garment(body, bm, 0.006, passes=14)
    return finish_mesh("trousers", bm, lambda c: "cloth")


TURN_UP = (0.074, 0.102)  # rolled-up trousers' turn-up, over the top of the low boots
TURN_UP_OUT = 0.011
LEG = Vector((-0.045, 0.108))  # the (left) leg's middle, x and y
FULL = 0.22  # his thighs are so much fuller in them, or a bent leg reads as a stick under his belly
KNEE, KNEE_FOLD = 0.160, 0.045  # how high his knee is, and how far above and below it the cloth folds
GROIN, GROIN_RISE, GROIN_FOLD = 0.209, 0.62, 0.045  # the crease between trunk and thigh: at the crotch, how it rises outwards


def rolled_trousers(body):
    """Trousers rolled up over low boots: his shin shows, and so does his knee when it bends."""
    bm = body.skin(("hips", "thighs", "shins", "torso"), [((0, 0, 0.328), (0, 0, 1)), ((0, 0, TURN_UP[0]), (0, 0, -1))])
    largest(bm)
    garment(body, bm, 0.006, passes=14)
    for v in bm.verts:
        x, y, z = v.co
        side = 1 if y > 0 else -1
        much = FULL * (0.35 + 0.65 * min(max((z - 0.072) / 0.06, 0.0), 1.0)) * min(max((0.335 - z) / 0.08, 0.0), 1.0)
        v.co.x = LEG.x + (x - LEG.x) * (1.0 + much)
        v.co.y = LEG.y * side + (y - LEG.y * side) * (1.0 + much * min(abs(y) / 0.05, 1.0))
    for z in (TURN_UP[1], TURN_UP[1] + 0.0015):
        bmesh.ops.bisect_plane(bm, geom=bm.verts[:] + bm.edges[:] + bm.faces[:], plane_co=(0, 0, z), plane_no=(0, 0, 1))
    bm.normal_update()
    for v in bm.verts:
        flat = Vector((v.normal.x, v.normal.y, 0))
        if v.co.z < TURN_UP[1] + 0.0005 and flat.length > 0.1:
            v.co += flat.normalized() * TURN_UP_OUT
    bm.normal_update()
    return finish_mesh("trousers", bm, lambda c: "cloth", 0.007)


def leg_weights(obj):
    """What holds rolled trousers: the hips, the thigh from a crease at the groin, the shin from the knee. The skin's own
    weights spread each over so much that a raised leg lost its round and its knee."""
    for g in obj.vertex_groups:
        g.remove(range(len(obj.data.vertices)))

    def put(name, i, w):
        if w > 1e-3:
            (obj.vertex_groups.get(name) or obj.vertex_groups.new(name=name)).add([i], w, "REPLACE")
    for v in obj.data.vertices:
        out, z = abs(v.co.y), v.co.z
        crease = GROIN + out * GROIN_RISE
        thigh = (1.0 - smoothstep(crease - GROIN_FOLD, crease + GROIN_FOLD, z)) * smoothstep(-0.02, 0.055, out + max(0.0, 0.20 - z))
        shin = 1.0 - smoothstep(KNEE - KNEE_FOLD, KNEE + KNEE_FOLD, z)
        side = "L_" if v.co.y > 0 else "R_"
        put("Hip", v.index, 1.0 - thigh)
        put(side + "Thigh", v.index, thigh * (1.0 - shin))
        put(side + "Calf", v.index, thigh * shin)


def low_boots(body):
    return join("boots", [shod(body, "boots", 0.088, 0.120), socks(body, 0.082)])


def belt(body):
    """Over the shirt, at the trousers' waist."""
    return join("belt", [band(body, 0.318, 0.350, BELT_OUT, "belt", "belt"), buckle(body, 0.334, 0.024)])


def tool_belt(body):
    """A belt with a pouch on each hip and a third behind."""
    parts = [belt(body)]
    for deg, size in ((62, (0.040, 0.066, 0.070)), (-62, (0.040, 0.066, 0.070)), (160, (0.036, 0.080, 0.058))):
        a = math.radians(deg)
        far = girth(body, 0.32)[round(deg / 10) % 36]
        d = Vector((math.cos(a), math.sin(a), 0))
        for mat, dz, grow in (("pouch", -0.020, 1.0), ("belt", 0.016, 1.12)):
            cut = (size[0] * grow, size[1] * grow, size[2] if mat == "pouch" else 0.026)
            o = box("pouch", mat, (0, 0, 0), cut, 0.010)
            o.data.transform(Matrix.Translation(AXIS + d * (far + 0.032) + Vector((0, 0, 0.318 + dz))) @ Matrix.Rotation(a, 4, "Z"))
            parts.append(o)
    return join("tool_belt", parts)


def foot(body, top, out, voxel, passes):
    """The foot in one shape, its toes closed, cut at `top`: a bmesh, `out` off the skin."""
    bm = body.skin(("feet", "shins"), [((0, 0, top + 0.001), (0, 0, 1))])
    for v in bm.verts:
        v.co += v.normal * out * 2
    bmesh.ops.holes_fill(bm, edges=[e for e in bm.edges if e.is_boundary], sides=0)
    for side in (1, -1):  # a cap over the toes, stretched from tip to tip
        toes = [v.co.copy() for v in bm.verts if v.co.y * side > 0 and v.co.x > TOES]
        cap = bmesh.ops.convex_hull(bm, input=[bm.verts.new(co) for co in toes])
        bmesh.ops.delete(bm, geom=[v for v in cap["geom_interior"] if isinstance(v, bmesh.types.BMVert)], context="VERTS")
    obj = F.new_object("foot", bm)
    F.select_only(obj)
    m = obj.modifiers.new("remesh", "REMESH")
    m.mode, m.voxel_size = "VOXEL", voxel
    bpy.ops.object.modifier_apply(modifier=m.name)
    bm = bmesh.new()
    bm.from_mesh(obj.data)
    bpy.data.objects.remove(obj)
    for _ in range(passes):
        bmesh.ops.smooth_vert(bm, verts=bm.verts, factor=0.5, use_axis_x=True, use_axis_y=True, use_axis_z=True)
        body.clear(bm, out, [v for v in bm.verts if v.co.z > 0.01])
    bmesh.ops.bisect_plane(bm, geom=bm.verts[:] + bm.edges[:] + bm.faces[:], plane_co=(0, 0, top),
                           plane_no=(0, 0, 1), clear_outer=True)
    return bm


def shod(body, name, top, cuff):
    """Boots or shoes up to `top`: a sole that stands out, a cuff above `cuff`."""
    bm = foot(body, top, 0.008, 0.013, 16)
    for z in (0.018, cuff):
        bmesh.ops.bisect_plane(bm, geom=bm.verts[:] + bm.edges[:] + bm.faces[:], plane_co=(0, 0, z), plane_no=(0, 0, 1))
    bm.normal_update()
    for v in bm.verts:
        flat = Vector((v.normal.x, v.normal.y, 0))
        if v.co.z > cuff - 0.001:  # turned down
            v.co += flat.normalized() * 0.007 if flat.length > 0.1 else Vector()
        elif v.co.z < 0.0185:  # inside the sole
            v.co.z = max(v.co.z, 0.004)
    soles = [sole([v.co for v in bm.verts if v.co.y * side > 0 and v.co.z < 0.045]) for side in (1, -1)]
    return join(name, [finish_mesh(name, bm, lambda c: "cuff" if c.z > cuff else "leather", 0.0)] + soles)


def sole(over):
    """A sole under the points `over` of a boot: their outline a little larger, its edge upright; cut
    across, so it bends with the toes."""
    flat = [Vector((p.x, p.y)) for p in over]
    rim = [flat[i] for i in geometry.convex_hull_2d(flat)]
    mid = sum(rim, Vector((0, 0))) / len(rim)
    rows = []
    for z, out in ((0.0, SOLE_OUT - 0.002), (0.003, SOLE_OUT), (SOLE - 0.003, SOLE_OUT), (SOLE, SOLE_OUT - 0.002)):
        rows.append([Vector((*(p + (p - mid).normalized() * out), z)) for p in rim])

    def make(bm):
        rings = [[bm.verts.new(p) for p in row] for row in rows]
        n = len(rim)
        for a, b in zip(rings, rings[1:]):
            for i in range(n):
                bm.faces.new((a[i], a[(i + 1) % n], b[(i + 1) % n], b[i]))
        bm.faces.new(rings[0][::-1])
        bm.faces.new(rings[-1])
        for k in range(1, 8):
            x = mid.x - 0.10 + 0.20 * k / 7
            bmesh.ops.bisect_plane(bm, geom=bm.verts[:] + bm.edges[:] + bm.faces[:], plane_co=(x, 0, 0), plane_no=(1, 0, 0))
        bmesh.ops.recalc_face_normals(bm, faces=bm.faces)
    return solid("sole", "sole", make, smooth=False)


def boots(body):
    return shod(body, "boots", 0.134, 0.108)


def socks(body, top):
    """A low opening gaped round the ankle when the foot bent: thick socks fill it, up to `top`."""
    bm = foot(body, top, 0.008, 0.013, 16)
    bmesh.ops.holes_fill(bm, edges=[e for e in bm.edges if e.is_boundary], sides=0)
    lids = [f for f in bm.faces if f.normal.z > 0.99 and abs(f.calc_center_median().z - top) < 1e-4 and len(f.verts) > 4]
    for f in lids:
        f.normal_update()
    bmesh.ops.poke(bm, faces=lids)
    bmesh.ops.delete(bm, geom=[f for f in bm.faces if min(v.co.z for v in f.verts) < top - 0.0005], context="FACES")
    bmesh.ops.delete(bm, geom=[v for v in bm.verts if not v.link_faces], context="VERTS")
    bm.normal_update()
    return finish_mesh("socks", bm, lambda c: "cloth", 0.0)


def shoes(body):
    return join("shoes", [shod(body, "shoes", 0.086, 0.074), socks(body, 0.079)])


def tucked_gloves(body):
    """Leather gloves without a cuff, for a thick sleeve over them: a flared one goes in and out of it."""
    halves = []
    for side in (1, -1):
        at, along = on_forearm(0.325, side)
        bm = body.skin(("hands", "forearms"), [(at, -along)])
        largest(bm)
        garment(body, bm, 0.005, passes=3)
        halves.append(finish_mesh("glove", bm, lambda c: "leather", 0.003))
    return join("gloves", halves)


FOREARM = (Vector((-0.034, 0.353, 0.433)), Vector((0.41, 0.69, -0.60)).normalized())  # wrist, and its way there


def on_forearm(y, side=1):
    """The point of a forearm's axis `y` out from the middle, and the axis's direction, to the hand."""
    wrist, d = FOREARM
    at = wrist + d * ((y - wrist.y) / d.y)
    return Vector((at.x, side * at.y, at.z)), Vector((d.x, side * d.y, d.z))


def sleeve_left(p, y):
    """Over 0 where a long sleeve that ends `y` out is still there: cut square to the forearm, which slants
    47 degrees; cut aslant, its end and its cuff part ways when the forearm turns."""
    if abs(p.y) < 0.2:
        return 1.0
    at, d = on_forearm(y, 1 if p.y > 0 else -1)
    return (at - p).dot(d)


def cuffs(body, mat, y, grow, thick, lumps=0.0, wide=1.0):
    """A ring round each wrist, `y` out from the middle, following its outline `grow` off the skin,
    `thick` (`wide` times that along the arm); it moves with the arm above the wrist (`hold_as_one`)."""
    out = []
    n, m = 28, 8
    for side in (1, -1):
        at, along = on_forearm(y, side)
        cut = body.skin(("hands", "forearms"), [(at - along * 0.008, -along), (at + along * 0.008, along)])
        largest(cut)
        c = sum((v.co for v in cut.verts), Vector()) / len(cut.verts)
        c += along * (at - c).dot(along)
        cut.free()
        across = along.cross(Vector((0, 0, 1))).normalized()
        up = across.cross(along)
        ways = [across * math.cos(math.tau * i / n) + up * math.sin(math.tau * i / n) for i in range(n)]
        far = []
        for d in ways:
            hit = body.bvh.ray_cast(c, d, 0.12)[0]
            far.append((hit - c).length if hit else None)
        known = [r for r in far if r is not None]
        far = [r if r is not None else sum(known) / len(known) for r in far]
        for _ in range(3):
            far = [(far[i - 1] + 2 * far[i] + far[(i + 1) % n]) / 4 for i in range(n)]
        bm = bmesh.new()
        pts = []
        for i, d in enumerate(ways):
            r = thick * (1.0 + lumps * math.sin(i * 2.4))
            pts.append([bm.verts.new(c + d * (far[i] + grow + r * math.cos(math.tau * k / m))
                                     + along * (r * wide * math.sin(math.tau * k / m))) for k in range(m)])
        for i in range(n):
            for k in range(m):
                bm.faces.new((pts[i][k], pts[i][(k + 1) % m], pts[(i + 1) % n][(k + 1) % m], pts[(i + 1) % n][k]))
        bmesh.ops.recalc_face_normals(bm, faces=bm.faces[:])
        out.append(finish_mesh("cuff", bm, lambda p: mat, 0.0))
    return join("cuffs", out)


def fur_cuffs(body):
    """A fur ring round the end of each of the coat's sleeves, over the glove."""
    return cuffs(body, "fur", 0.345, 0.008, 0.020, lumps=0.08)


def shirt_cuffs(body):
    """The turned-up end of a shirt's sleeves."""
    return cuffs(body, "shirt", 0.340, 0.006, 0.009, wide=1.6)


def shirt_mesh(body, out, mat, hem, name, wrist=0.345, passes=8, paint=None, seams=(),
               line=None, shown=None, pressed=None, neck=0.0):
    bm = body.skin(("head", "torso", "upper_arms", "forearms", "hips", "thighs"), [
        ((0, 0, hem), (0, 0, -1)), ((0, 0, 0.672), (0, 0, 1))]
        + ([] if wrist > 0.3 else [((0, wrist, 0), (0, 1, 0)), ((0, -wrist, 0), (0, -1, 0))]))
    if wrist > 0.3:
        cut_where(bm, lambda p: sleeve_left(p, wrist))
    cut_where(bm, lambda p: below_neck(p) + 0.014)
    largest(bm)
    garment(body, bm, out, passes=passes)
    skin = body.skin(("forearms",))  # in sight at the wrist: the armpit's smoothing must not uncover it
    arm = BVHTree.FromBMesh(skin)
    skin.free()
    relax(bm, lambda p: in_armpit(p) * smoothstep(
        0.010, 0.035, arm.find_nearest(p)[3] - body.bvh.find_nearest(p)[3]))
    if pressed:
        press(body, bm, pressed)
    for point, normal in seams:  # where the paint changes
        bmesh.ops.bisect_plane(bm, geom=bm.verts[:] + bm.edges[:] + bm.faces[:], plane_co=point, plane_no=normal)
    if line:
        split_where(bm, line)
    if neck:  # a rib as wide all round, along the cloth
        rim = [v.co.copy() for v in bm.verts if v.is_boundary and v.co.z > 0.5 and abs(v.co.y) < 0.2]
        tree = KDTree(len(rim))
        for i, p in enumerate(rim):
            tree.insert(p, i)
        tree.balance()
        rib = lambda p: neck - tree.find(p)[2] if p.z > 0.5 else -1.0
        split_where(bm, rib)
        rest, paint = paint, lambda c: "rib" if rib(c) > 0 else rest(c)
    if shown:
        cut_where(bm, shown)
    return finish_mesh(name, bm, paint or (lambda c: mat))


def tshirt(body):
    return shirt_mesh(body, 0.007, "shirt", 0.328, "tshirt", wrist=0.230, pressed=under_braces)


def brace_y(turn):
    """How far from his middle a brace runs, `turn` degrees from ahead over the shoulder: wider apart
    up there, outside the collar."""
    return 0.078 + 0.050 * smoothstep(0, 75, turn) * (1.0 - smoothstep(105, 228, turn))


def under_braces(p):
    """1 under the braces, 0 from 4 cm beside them and by the armpits."""
    turn = math.degrees(math.atan2(p.z - 0.48, p.x + 0.03))
    if turn < -90:
        turn += 360
    return (1.0 - smoothstep(0.024, 0.040, abs(abs(p.y) - brace_y(turn)))) * (1.0 - in_armpit(p))


def press(body, bm, where, passes=24):
    """Smooths the cloth `where` a band is pulled over it, no nearer the skin: its bumps showed along
    the band's edge. Cut finer first: big flat faces make a broken line."""
    edges = [e for e in bm.edges if max(where(v.co) for v in e.verts) > 0.3 and e.calc_length() > 0.012]
    bmesh.ops.subdivide_edges(bm, edges=edges, cuts=1, use_grid_fill=True)
    bmesh.ops.triangulate(bm, faces=[f for f in bm.faces if len(f.verts) > 3], quad_method="SHORT_EDGE")
    share = {v: where(v.co) for v in bm.verts if not v.is_boundary}
    share = {v: s for v, s in share.items() if s > 0}
    for i in range(2 * passes):  # in, then out again: he does not get thinner
        by = 0.5 if i % 2 == 0 else -0.52
        new = {v: v.co.lerp(sum((e.other_vert(v).co for e in v.link_edges), Vector()) / len(v.link_edges), by * s)
               for v, s in share.items()}
        for v, co in new.items():
            v.co = co
        if i % 2 and i < 2 * passes - 6:  # the last few round off what this leaves
            for v in share:
                at, normal, _, _ = body.bvh.find_nearest(v.co)
                v.co += normal * max(0.006 - (v.co - at).dot(normal), 0.0)
    bm.normal_update()


BRACE = 0.0055  # how far the braces stand off the shirt


def braces(body):
    """Two bands over the shoulders, from the belt in front to the belt behind."""
    out = []
    shirt = tshirt(body)  # they lie on it
    trunk = BVHTree.FromPolygons([v.co for v in shirt.data.vertices], [p.vertices[:] for p in shirt.data.polygons])
    bpy.data.objects.remove(shirt)
    for side in (1, -1):
        # Each band is drawn over him as seen from the side: how far the shirt is from a point in his
        # chest, all round. Cut out of the skin, it wavered with it.
        n = 128
        turns = [-48 + 276 * i / n for i in range(n + 1)]  # degrees, from ahead over the shoulder to behind
        dirs = [Vector((math.cos(a), 0, math.sin(a))) for a in map(math.radians, turns)]
        mids = [Vector((-0.03, side * brace_y(t), 0.48)) for t in turns]
        lines, cloth = [], []
        for off in (-0.014, 0.0, 0.014):  # each edge and the middle on its own: the band bends round his back
            # From outside in: the shirt has an inner face too.
            hits = [trunk.ray_cast(mid + Vector((0, off, 0)) + d * 0.4, -d)[3] for d, mid in zip(dirs, mids)]
            known = [i for i, h in enumerate(hits) if h and h < 0.4]  # off the shirt's edge (collar, hem): from either side
            on = np.interp(range(n + 1), known, [0.4 - hits[i] for i in known])
            soft = on.copy()
            for _ in range(4):
                soft[1:-1] = (soft[:-2] + 2 * soft[1:-1] + soft[2:]) / 4
            line = [mid + d * r + Vector((0, off, 0)) for d, r, mid in zip(dirs, np.maximum(soft, on - 0.001), mids)]
            # As thick everywhere, square to the cloth: along the spokes its side showed from 1 to 15 mm of it.
            along = [line[min(i + 2, n)] - line[max(i - 2, 0)] for i in range(n + 1)]
            up = [Vector((a.z, 0, -a.x)).normalized() for a in along]
            up = [u if u.dot(d) > 0 else -u for u, d in zip(up, dirs)]
            lines.append([p + u * BRACE for p, u in zip(line, up)])
            cloth.append([p - u * 0.006 for p, u in zip(line, up)])
        bm = bmesh.new()
        # The band, and its two sides down into the shirt: no daylight under it.
        across = [[bm.verts.new(p) for p in line] for line in (cloth[0], *lines, cloth[2])]
        for a, b in zip(across, across[1:]):
            for i in range(n):
                bm.faces.new((a[i], b[i], b[i + 1], a[i + 1]))
        bmesh.ops.bisect_plane(bm, geom=bm.verts[:] + bm.edges[:] + bm.faces[:], plane_co=(0, 0, 0.335),
                               plane_no=(0, 0, -1), clear_outer=True)
        bm.normal_update()
        if sum((f.normal.dot(f.calc_center_median() - Vector((-0.03, side * 0.078, 0.48))) for f in bm.faces)) < 0:
            bmesh.ops.reverse_faces(bm, faces=bm.faces[:])
        out.append(finish_mesh("braces", bm, lambda c: "belt", 0.0))
    return join("braces", out)


def from_armhole(p):
    """How far `p` is from the nearer armhole's edge: positive on the trunk, negative towards the arm."""
    p = Vector((p.x, abs(p.y), p.z))
    best, before = math.inf, 0.0
    for a, b in zip(ARM, ARM[1:]):
        t = min(max((p - a).dot(b - a) / (b - a).length_squared, 0.0), 1.0)
        along = before + t * (b - a).length
        off = (p - a.lerp(b, t)).length - max(ARMHOLE - 0.2 * along, SLEEVE)
        best = min(best, off)
        before += (b - a).length
    return best


def before_shoulder(p):
    """1 on the front of the shoulder, where the sleeve swells when the arm comes forward; 0 well off it. The
    vest's edge goes with the arm there: left behind, a pointed end of it stuck out of the sleeve."""
    return smoothstep(-0.13, -0.03, p.x) * smoothstep(0.43, 0.52, p.z)


def behind_shoulder(p):
    """The same at the back: there the sleeve of an arm hanging or swung back bulged over the edge, in a step."""
    return (1.0 - smoothstep(-0.15, -0.09, p.x)) * smoothstep(0.43, 0.52, p.z)


def split_where(bm, field):
    """Cuts the faces along `field(point)` = 0; each vertex's value."""
    at = {v: field(v.co) for v in bm.verts}
    for v, d in at.items():
        if abs(d) < 1e-4:
            at[v] = 0.0
    for e in bm.edges[:]:
        a, b = e.verts
        if at[a] * at[b] < 0:
            _, new = bmesh.utils.edge_split(e, a, at[a] / (at[a] - at[b]))
            at[new] = 0.0
    bmesh.ops.connect_verts(bm, verts=[v for v, d in at.items() if d == 0.0])
    return at


def cut_where(bm, field):
    """Cuts away what has `field(point)` under 0, along a clean edge."""
    at = split_where(bm, field)
    bmesh.ops.delete(bm, geom=[f for f in bm.faces if min(at[v] for v in f.verts) < 0], context="FACES")
    bmesh.ops.delete(bm, geom=[v for v in bm.verts if not v.link_faces], context="VERTS")


def below_neck(p):
    """How far `p` is under the neck's line (base_masks.py), down to which the skin shows."""
    return float(neck_line(p.x, p.y)) - p.z


def in_front_opening(p):
    """How far `p` is from the vest's opening, down the front and wider at the neck: under 0 in it."""
    return abs(p.y) - (0.02 + 0.16 * max(p.z - 0.36, 0)) if p.x > 0 else 1.0


def vest_skin(body):
    """The skin the vest covers."""
    bm = body.skin(("head", "torso", "hips", "thighs", "upper_arms"), [((0, 0, 0.343), (0, 0, -1)),
                                                               ((0, 0, 0.655), (0, 0, 1))])
    cut_where(bm, from_armhole)
    cut_where(bm, lambda p: below_neck(p) + 0.002)
    cut_where(bm, in_front_opening)
    largest(bm)
    return bm


def vest(body):
    """Open down the front, wider at the neck; its hem over the belt."""
    bm = vest_skin(body)
    # Clear of the trunk alone: in the armpit the arm would push its edge to and fro.
    garment(body, bm, 0.020, passes=14, skin=BVHTree.FromBMesh(bm))
    relax(bm, lambda p: (1.0 - smoothstep(0.01, 0.05, from_armhole(p))) * (1.0 - smoothstep(0.50, 0.56, p.z)))
    over = [max(r) + BELT_OUT + 0.009 for r in zip(*(girth(body, z) for z in (0.329, 0.340, 0.350)))]

    def outside(v, much):
        """Moves `v` out to where the belt is cleared, `much` (0 to 1) of the way."""
        off = Vector((v.co.x - AXIS.x, v.co.y, 0))
        i = math.atan2(off.y, off.x) / math.tau * len(over) % len(over)
        need = over[int(i)] + (over[(int(i) + 1) % len(over)] - over[int(i)]) * (i % 1)
        if off.length < need:
            v.co += off.normalized() * (need - off.length) * much

    for v in bm.verts:
        outside(v, 1.0 - smoothstep(0.352, 0.40, v.co.z))
    # Its hem is a plain strip hung from an even cut: the skin's own small triangles there would crumple.
    cut_where(bm, lambda p: p.z - HEM_CUT)
    bmesh.ops.remove_doubles(bm, verts=[v for v in bm.verts if v.co.z < HEM_CUT + 1e-3], dist=0.004)
    edges = [e for e in bm.edges if e.is_boundary and max(v.co.z for v in e.verts) < HEM_CUT + 1e-3]
    # The cut runs evenly round him: where it doubled back on itself the strip hung in a fold.
    rim = {}
    for e in edges:
        for v in e.verts:
            rim.setdefault(v, []).append(e.other_vert(v))
    for _ in range(12):
        new = {v: v.co.lerp((n[0].co + n[1].co) / 2, 0.5) for v, n in rim.items() if len(n) == 2}
        for v, co in new.items():
            v.co = co
            outside(v, 1.0 - smoothstep(0.352, 0.40, v.co.z))
    for z in (0.5 * (HEM_CUT + HEM), HEM):
        out = bmesh.ops.extrude_edge_only(bm, edges=edges)["geom"]
        edges = [g for g in out if isinstance(g, bmesh.types.BMEdge)]
        for v in (g for g in out if isinstance(g, bmesh.types.BMVert)):
            v.co.z = z
            outside(v, 1.0)
    # Next to the strip the cut left slivers, which caught the light behind.
    for _ in range(12):
        bmesh.ops.smooth_vert(bm, verts=[v for v in bm.verts if HEM + 0.001 < v.co.z < 0.43 and not v.is_boundary], factor=0.5,
                              use_axis_x=True, use_axis_y=True, use_axis_z=False)
        for v in bm.verts:
            if v.co.z < 0.43:
                outside(v, 1.0 - smoothstep(0.352, 0.40, v.co.z))
    bm.normal_update()
    return finish_mesh("vest", bm, lambda c: "vest", 0.005)


def vest_shirt(body):
    """The shirt worn under the vest: none of it where the vest hides it, so none comes through."""
    def shown(p):
        return max(0.048 - from_armhole(p), 0.028 - min(in_front_opening(p), p.z - 0.343, 0.655 - p.z, below_neck(p)))
    shirt = shirt_mesh(body, 0.009, "shirt", 0.328, "shirt", shown=shown)
    for v in shirt.data.vertices:
        off, out = from_armhole(v.co), abs(v.co.y)
        # Deeper under the vest's sides and in the armpit, where an arm brought across lifts it.
        under = (smoothstep(-0.020, 0.0, off) * (1.0 - smoothstep(0.475, 0.505, v.co.z))
                 * smoothstep(0.02, 0.05, in_front_opening(v.co))
                 * max(1.0 - smoothstep(0.155, 0.175, out), smoothstep(0.0, 0.01, off)))
        # Wider about the elbow, or the skin comes through where the arm bends.
        elbow = smoothstep(0.165, 0.185, out) * (1.0 - smoothstep(0.27, 0.30, out)) * (1.0 - smoothstep(-0.01, 0.0, off))
        v.co += body.bvh.find_nearest(v.co)[1] * (0.009 * elbow - 0.014 * under)
    return shirt


def torus(name, mat, centre, rx, ry, thick, dip=0.0, lumps=0.0):
    """A thick ring round the neck, `dip` lower in front."""
    bm = bmesh.new()
    n, m = 88, 14
    pts = []
    for i in range(n):
        a = math.tau * i / n
        d = Vector((math.cos(a), math.sin(a), 0))
        mid = Vector(centre) + Vector((d.x * rx, d.y * ry, -dip * max(d.x, 0)))
        r = thick * (1.0 + lumps * math.sin(a * 11))
        pts.append([bm.verts.new(mid + (d * math.cos(math.tau * j / m) + Vector((0, 0, 1)) * math.sin(math.tau * j / m)) * r)
                    for j in range(m)])
    for i in range(n):
        for j in range(m):
            bm.faces.new((pts[i][j], pts[(i + 1) % n][j], pts[(i + 1) % n][(j + 1) % m], pts[i][(j + 1) % m]))
    return finish_mesh(name, bm, lambda c: mat, 0.0)


NECK_RIB = 0.024  # the jumper is ribbed this far from the edge of its neck


def jumper(body):
    """A thick knit, ribbed at the hem, the cuffs and the rolled neck."""
    # The neck's rib is the knit's own: a ring laid there sank in it and showed in shreds.
    return shirt_mesh(body, 0.015, "knit", 0.292, "jumper", wrist=0.345, passes=14, neck=NECK_RIB,
                      seams=(((0, 0, 0.325), (0, 0, 1)), on_forearm(0.318), on_forearm(0.318, -1)),
                      paint=lambda c: "rib" if c.z < 0.325 and abs(c.y) < 0.2 or sleeve_left(c, 0.318) < 0
                      else "knit")


def coat(body):
    """Down to mid-thigh, its skirt hung straight from the belt so the legs move under it."""
    base = shirt_mesh(body, 0.012, "coat", 0.328, "coat", wrist=0.35)
    skirt = bmesh.new()
    rings, sides = 5, 72
    c = AXIS
    layers = []
    for k in range(rings):
        t = k / (rings - 1)
        z = 0.335 - t * 0.120
        out = []
        for i in range(sides + 1):
            a = math.radians(14) + (math.tau - math.radians(28)) * i / sides  # open in front
            d = Vector((math.cos(a), math.sin(a), 0))
            far = 0.0
            for zz in (0.335, 0.30, 0.27, 0.24, 0.21, 0.185):
                if zz >= z - 0.01:
                    hit = body.bvh.ray_cast(c + d * 0.235 + Vector((0, 0, zz)), -d)[0]
                    far = max(far, (hit - c - Vector((0, 0, zz))).length if hit else 0.0)
            out.append((d, far))
        fars = [f for _, f in out]
        for _ in range(4):  # it hangs over the dip between the legs, evenly
            fars = [max(f, sum(fars[max(i - 2, 0):i + 3]) / len(fars[max(i - 2, 0):i + 3])) for i, f in enumerate(fars)]
        layers.append([skirt.verts.new(c + d * (f + 0.014 + 0.016 * t) + Vector((0, 0, z)))
                       for (d, _), f in zip(out, fars)])
    for a, b in zip(layers, layers[1:]):
        for i in range(sides):
            skirt.faces.new((a[i], b[i], b[i + 1], a[i + 1]))
    skirt.normal_update()
    tail = finish_mesh("skirt", skirt, lambda p: "fur" if p.z < 0.240 else "coat", 0.005)
    fur = torus("collar", "fur", (-0.075, 0, 0.662), 0.135, 0.150, 0.040, dip=0.045, lumps=0.10)
    return join("coat", [base, tail, fur, band(body, 0.322, 0.360, 0.024, "belt", "belt"),
                         buckle(body, 0.341, 0.026)])


def skull(body, low, out, passes=12):
    """The top of the head above `low`, bald, pushed out."""
    bm = body.skin(("head",), [((0, 0, low), (0, 0, -1))])
    largest(bm)
    garment(body, bm, out, passes=passes)
    return bm


def cap(body):
    bm = skull(body, 0.852, HAIR_ROOM)
    top = max(v.co.z for v in bm.verts)
    for v in bm.verts:  # drawn up and back into a soft point
        t = max((v.co.z - 0.90) / (top - 0.90), 0.0)
        v.co.z += 0.075 * t * t
        v.co.x -= 0.035 * t * t
    wool = finish_mesh("cap", bm, lambda c: "wool", 0.005)
    rim = hoop("rim", "rim", wool, 0.847, 0.886, 0.012)
    tip = max((v.co for v in wool.data.vertices), key=lambda c: c.z).copy()
    ball = solid("pompom", "rim", lambda bm: bmesh.ops.create_icosphere(bm, subdivisions=2, radius=0.03),
                 Matrix.Translation(tip + Vector((0, 0, 0.012))))
    return join("knit_cap", [wool, rim, ball])


def hoop(name, mat, shell, low, high, out, sides=72):
    """An even, rounded band round the hat `shell` from `low` to `high`: cut from the skin, its edge broke
    into steps over the brow."""
    tree = BVHTree.FromPolygons([v.co for v in shell.data.vertices], [p.vertices[:] for p in shell.data.polygons])
    dirs = [Vector((math.cos(math.tau * i / sides), math.sin(math.tau * i / sides), 0)) for i in range(sides)]
    levels = np.linspace(low + 0.004, high, 5)
    far = np.zeros((len(levels), sides))
    for k, z in enumerate(levels):
        for i, d in enumerate(dirs):
            hit = tree.ray_cast(Vector((AXIS.x, 0, z)) + d * 0.4, -d)[3]
            # Under the hat's own edge the ray goes through to its far side.
            far[k, i] = 0.4 - hit if hit and hit < 0.35 else np.nan
    far = np.where(np.isnan(far), np.nanmax(far, 0), far)
    for _ in range(4):
        far = (np.roll(far, 1, 1) + 2 * far + np.roll(far, -1, 1)) / 4
    bm = bmesh.new()
    rows = []
    # Its section, from inside at the foot round to inside at the top: (share of the height, how far out).
    for t, o in ((0.12, -0.008), (0.0, -0.002), (0.0, 0.4 * out), (0.14, 0.9 * out), (0.5, out), (0.86, 0.9 * out),
                 (1.0, 0.4 * out), (1.0, -0.002), (0.88, -0.008)):
        z = low + (high - low) * t
        r = [np.interp(z, levels, far[:, i]) + o for i in range(sides)]
        rows.append([bm.verts.new(Vector((AXIS.x, 0, z)) + d * q) for d, q in zip(dirs, r)])
    for a, b in zip(rows, rows[1:]):
        for i in range(sides):
            bm.faces.new((a[i], a[(i + 1) % sides], b[(i + 1) % sides], b[i]))
    bmesh.ops.recalc_face_normals(bm, faces=bm.faces)
    bm.normal_update()
    if sum(f.normal.dot(f.calc_center_median() - Vector((AXIS.x, 0, (low + high) / 2))) for f in bm.faces) < 0:
        bmesh.ops.reverse_faces(bm, faces=bm.faces[:])
    return finish_mesh(name, bm, lambda c: mat, 0.0)


def horned(body):
    shell = finish_mesh("shell", skull(body, 0.854, HAIR_ROOM), lambda c: "iron", 0.005)
    parts = [shell, hoop("band", "band", shell, 0.849, 0.876, 0.008)]
    # A ridge over the top, front to back.
    crest = bmesh.new()
    prev = None
    for k in range(17):
        a = math.radians(-78 + 156 * k / 16)
        d = Vector((math.sin(a), 0, math.cos(a)))
        o = Vector((-0.02, 0, 0.84))
        hit = body.bvh.ray_cast(o + d * 0.4, -d)[0]
        at = hit + d * (HAIR_ROOM + 0.010)
        row = [crest.verts.new(at + Vector((0, s * 0.013, 0)) - d * (0.0 if s in (-0.6, 0.6) else 0.012)) for s in (-1, -0.6, 0.6, 1)]
        if prev:
            for i in range(3):
                crest.faces.new((prev[i], prev[i + 1], row[i + 1], row[i]))
        prev = row
    parts.append(finish_mesh("crest", crest, lambda c: "band", 0.0))
    for side in (1, -1):
        bm = bmesh.new()
        rows, n = 9, 9
        last = None
        for k in range(rows):
            t = k / (rows - 1)
            a = math.radians(100) * t
            mid = Vector((-0.03 + 0.02 * t, side * (0.132 + 0.085 * math.sin(a)), 0.892 + 0.095 * (1 - math.cos(a))))
            along = Vector((0, side * math.cos(a), math.sin(a)))
            up = Vector((0, -side * math.sin(a), math.cos(a)))
            r = 0.029 * (1 - t) ** 0.7 + 0.002
            row = [bm.verts.new(mid + (Vector((1, 0, 0)) * math.cos(math.tau * i / n) + up * math.sin(math.tau * i / n)) * r)
                   for i in range(n)]
            if last:
                for i in range(n):
                    bm.faces.new((last[i], last[(i + 1) % n], row[(i + 1) % n], row[i]))
            last = row
        bm.faces.new(last)
        bmesh.ops.recalc_face_normals(bm, faces=bm.faces)
        parts.append(finish_mesh("horn", bm, lambda c: "horn", 0.0))
    return join("horned_helm", parts)


def box(name, mat, at, size, bevel):
    bm = bmesh.new()
    bmesh.ops.create_cube(bm, size=1)
    bmesh.ops.transform(bm, matrix=Matrix.Diagonal((*size, 1)), verts=bm.verts)
    bmesh.ops.bevel(bm, geom=bm.edges[:], offset=bevel, segments=3, profile=0.6, affect="EDGES")
    bmesh.ops.translate(bm, vec=at, verts=bm.verts)
    o = F.new_object(name, bm)
    o.data.materials.append(material(mat))
    for p in o.data.polygons:
        p.use_smooth = True
    return o


# An outfit is one piece from the neck to the feet: id -> (name, its parts, the skin under it).
OUTFITS = {
    "miner": ("Miner's outfit", (rolled_trousers, low_boots, vest_shirt, shirt_cuffs, vest, belt),
              ["torso", "upper_arms", "hips", "thighs", "shins", "feet"]),
    "craftsman": ("Craftsman's outfit", (rolled_trousers, low_boots, tshirt, braces, tool_belt),
                  ["torso", "hips", "thighs", "shins", "feet"]),
    "winter": ("Fur-lined coat", (trousers, boots, tucked_gloves, coat, fur_cuffs),
               ["torso", "upper_arms", "hands", "hips", "thighs", "shins", "feet"]),
    "homespun": ("Thick jumper", (trousers, shoes, jumper), ["torso", "upper_arms", "hips", "thighs", "shins", "feet"]),
}
# The slots an outfit takes the place of.
WHOLE = ["top", "bottom", "footwear", "gloves"]
HATS = {"knit_cap": ("Knitted cap", cap), "horned_helm": ("Horned helmet", horned)}
# Parts whose hem, belt and skirt sway together (fit_pieces.skin_to's blend).
SWAY = (vest_shirt, tshirt, jumper, coat, belt, tool_belt, vest, braces)
# How much of a leg's swing the coat's skirt takes: all of it rolls the front up to the belt.
SKIRT_PULL = 0.5
SLIMMER, SLIMMER_OUTSIDE, FLARE = 0.022, 0.060, 0.016  # see slim_under and flare


def slim_under(obj, much):
    """Under the coat the thighs are slimmer: a raised knee came through its front."""
    for v in obj.data.vertices:
        side = 1 if v.co.y > 0 else -1
        off = Vector((v.co.x - AXIS.x, v.co.y - side * 0.075, 0))
        ease = smoothstep(0.12, 0.18, v.co.z) * (1.0 - smoothstep(0.28, 0.32, v.co.z))
        ease *= smoothstep(-0.04, 0.03, off.x + abs(off.y) * 0.5)
        if off.length > 1e-4:
            v.co -= off.normalized() * min((much + (SLIMMER_OUTSIDE - much) * smoothstep(0.0, 0.05, side * off.y)) * ease, off.length * 0.65)


def flare(obj, much):
    """The coat's skirt hangs clear of the thighs in front and at the sides."""
    for v in obj.data.vertices:
        off = Vector((v.co.x - AXIS.x, v.co.y, 0))
        if v.co.z < 0.32 and abs(v.co.y) < 0.24 and off.length > 1e-4:
            v.co += off.normalized() * much * (1.0 - smoothstep(0.20, 0.32, v.co.z)) * smoothstep(-0.10, 0.0, v.co.x)


def outfit(body, obj, arm, parts):
    """The parts, each with the body's weights, as one mesh."""
    made = []
    for make in parts:
        o = make(body)
        F.skin_to(o, obj, arm, smooth_below=0.40 if make in SWAY else None)
        steady(o, make is vest, SKIRT_PULL if make is coat else 1.0, 0.030 if make is trousers and jumper not in parts else 0.0)
        if make is rolled_trousers:
            leg_weights(o)
        if make is vest:
            even_out(o, lambda p: from_armhole(p) < 0.03, passes=4)  # no farther: the hips' share would come up
            # And more from the armpit up, or the edge breaks into steps under a raised arm.
            even_out(o, lambda p: from_armhole(p) < 0.03 and p.z > 0.44, passes=16)
            even_rims(o)
            for way, where in RAISED:
                fair_armholes(o, arm, way, where)
            ease_fold(o, arm)
        if make is vest_shirt:
            even_out(o, lambda p: abs(from_armhole(p)) < 0.06 and abs(p.y) < 0.225)  # short of the elbow
        elif make in (tshirt, jumper, coat):
            even_out(o, in_armpit)
            if make is coat:  # its skirt passes from one leg to the other by degrees, or its hem has a step behind
                even_out(o, lambda p: p.z < 0.325 and abs(p.y) < 0.2, passes=30, stepless=True)
            if make is jumper:  # as the coat's
                even_out(o, lambda p: p.z < 0.345 and abs(p.y) < 0.2, passes=60, stepless=True)
            if make is tshirt:
                hold_back(o)
                # cut finer under the braces: more passes to go as far
                even_out(o, under_braces, passes=28, stepless=True)
        elif make is braces:
            lie_on(o, made[parts.index(tshirt)])
            even_out(o, lambda p: True, passes=3, stepless=True)  # no more, or they part from the shirt
        if make in (vest_shirt, shirt_cuffs, coat, fur_cuffs):
            off_the_hand(o)
        if make in (fur_cuffs, shirt_cuffs):
            hold_as_one(o)
        if make is tool_belt:
            stiffen(o)
        if coat in parts and make is trousers:
            slim_under(o, SLIMMER)
        if make is coat:
            flare(o, FLARE)
        made.append(o)
    for make in (belt, tool_belt):
        # Not the rolled ones: a raised thigh comes before the belt, round, and this laid it flat.
        if make in parts and coat not in parts and rolled_trousers not in parts:
            keep_under(made[0], made[parts.index(make)], arm)
    if vest in parts:
        move_with(made[parts.index(vest_shirt)], made[parts.index(vest)])
        # And before the shoulder, where an arm across the chest would open a hole in the fold.
        even_out(made[parts.index(vest_shirt)],
                 lambda p: in_armpit(p) > 0 or abs(from_armhole(p)) < 0.035 and p.x > -0.08 and p.z > 0.5)
        go_with_edge(made[parts.index(vest_shirt)], made[parts.index(vest)])
        close_edge(made[parts.index(vest)], made[parts.index(vest_shirt)])
        thin_fold(made[parts.index(vest)])
        tuck_in(made[parts.index(vest_shirt)], made[parts.index(vest)], arm)
    return join("outfit", made)


# The upper arm's ways (left; ahead, out, up) that open the armholes, and which part of the edge each shows:
# hanging, its back, under the shoulder; raised, its lower end (after the other, which would undo it); a load
# in both arms, its front, and that hanging again.
RAISED = ((Vector((0.0, 0.35, -0.94)), lambda p: (1.0 - smoothstep(-0.14, -0.11, p.x)) * smoothstep(0.42, 0.46, p.z)
           * (1.0 - smoothstep(0.57, 0.63, p.z))),
          (Vector((0.75, 0.45, 0.35)), lambda p: 1.0 - smoothstep(0.50, 0.55, p.z)),
          (Vector((0.65, 0.15, -0.75)), lambda p: smoothstep(-0.11, -0.07, p.x) * smoothstep(0.47, 0.51, p.z)),
          (Vector((0.10, 0.35, -0.94)), lambda p: smoothstep(-0.11, -0.07, p.x) * smoothstep(0.47, 0.51, p.z)))


def arms_held(obj, arm, way):
    """Each vertex's own matrix with both upper arms held `way`, from its weights; `way` None: at rest."""
    names = {g.index: g.name for g in obj.vertex_groups}
    turn = {}
    for side, sign in (("L_", 1), ("R_", -1)):
        a, b = (arm.data.bones[side + n].head_local for n in ("Upperarm", "Forearm"))
        to = Vector((way.x, sign * way.y, way.z)) if way else b - a
        turn[side] = (Matrix.Translation(a) @ (b - a).rotation_difference(to).to_matrix().to_4x4()
                      @ Matrix.Translation(-a))
    out = []
    for v in obj.data.vertices:
        m, whole = Matrix(((0,) * 4,) * 4), sum(e.weight for e in v.groups)
        for e in v.groups:
            name = names[e.group]
            m += (turn[name[:2]] if any(b in name for b in ARM_BONES) else Matrix.Identity(4)) * (e.weight / whole)
        out.append(m)
    return out


def tuck_in(under, over, arm, deep=0.0055, most=0.005):
    """Sinks `under` `deep` below the outer face of `over` wherever that covers it, at rest and in each of the
    RAISED poses: the edge that shows is then `over`'s own, not where the one comes through the other. A point moves `most`
    at the most: farther, it would come out elsewhere in another pose."""
    rest = [v.co.copy() for v in under.data.vertices]
    half = len(over.data.vertices) // 2
    faces = [p.vertices[:] for p in over.data.polygons if max(p.vertices) < half]
    for way in [w for w, _ in RAISED] * 2 + [None]:
        held = arms_held(over, arm, way)
        tree = BVHTree.FromPolygons([held[i] @ over.data.vertices[i].co for i in range(half)], faces)
        for v, m in zip(under.data.vertices, arms_held(under, arm, way)):
            p = m @ v.co
            at, normal, _, far = tree.find_nearest(p)
            out = (p - at).dot(normal)
            if far < 0.03 and out > -deep and far - abs(out) < 0.0015:  # right under a face, not off the edge
                v.co -= m.to_3x3().inverted_safe() @ (normal * (out + deep))
                gone = v.co - rest[v.index]
                if gone.length > most:
                    v.co = rest[v.index] + gone * (most / gone.length)


def armhole_rims(obj):
    """The vest's armhole edges, on its outer face: each vertex's neighbours along them."""
    verts, half, rim = obj.data.vertices, len(obj.data.vertices) // 2, {}
    for p in obj.data.polygons:  # the faces across the thickness
        outer = [i for i in p.vertices if i < half]
        if len(outer) == 2 and len(p.vertices) == 4 and max(from_armhole(verts[i].co) for i in outer) < 0.012:
            for i, j in (outer, outer[::-1]):
                rim.setdefault(i, set()).add(j)
    return rim


def even_rims(obj, passes=40):
    """Evens the weights along the armholes' edges, so that these move as one curve, without teeth."""
    half, rim = len(obj.data.vertices) // 2, armhole_rims(obj)
    weights = {i: {e.group: e.weight for e in obj.data.vertices[i].groups} for i in rim}
    for _ in range(passes):
        new = {}
        for i, ends in rim.items():
            mix = {g: w / 2 for g, w in weights[i].items()}
            for j in ends:
                for g, w in weights[j].items():
                    mix[g] = mix.get(g, 0.0) + w / 2 / len(ends)
            new[i] = mix
        weights = new
    for i, mix in weights.items():
        mix = four_bones(mix)
        for g in obj.vertex_groups:
            g.add([i, i + half], mix.get(g.index, 0.0), "REPLACE")


def fair_armholes(obj, arm, way, where, passes=40, spread=6):
    """Draws the vest's armhole edges into an even curve as they are with the upper arms held `way`, not at
    rest, where the armpit folds them out of sight: smoothed in that pose, then brought back. `where(point)`,
    0 to 1, says how much; the cloth next to the edge follows."""
    verts, half = obj.data.vertices, len(obj.data.vertices) // 2  # the outer face, then the inner (thicken)
    near = {i: set() for i in range(half)}
    for e in obj.data.edges:
        a, b = e.vertices
        if max(a, b) < half:
            near[a].add(b)
            near[b].add(a)
    rim = armhole_rims(obj)
    pose = arms_held(obj, arm, way)
    at = {i: pose[i] @ verts[i].co for i in rim}
    was = dict(at)
    much = {i: where(verts[i].co) for i in rim}
    for _ in range(passes):
        at = {i: p.lerp(sum((at[j] for j in rim[i]), Vector()) / 2, 0.5 * much[i]) if len(rim[i]) == 2 else p
              for i, p in at.items()}
    move = {i: at[i] - was[i] for i in rim}
    for _ in range(spread):  # the cloth beside it
        new = {}
        for i in range(half):
            if i not in rim:
                new[i] = sum((move.get(j, Vector()) for j in near[i]), Vector()) / max(len(near[i]), 1)
        move.update(new)
    for i, d in move.items():
        if d.length > 1e-5:
            back = pose[i].to_3x3().inverted_safe() @ d
            verts[i].co += back
            verts[i + half].co += back
    F.log(f"armholes: edge moved up to {max(d.length for d in move.values()) * 1000:.0f} mm, arm held {tuple(way)}")


def ease_fold(obj, arm, passes=25):
    """Draws the vest's front beside the armhole smooth with the arms hanging: a dent showed there, dark."""
    verts, half, rim = obj.data.vertices, len(obj.data.vertices) // 2, armhole_rims(obj)
    pose = arms_held(obj, arm, RAISED[0][0])
    at = [pose[i] @ verts[i].co for i in range(half)]
    was = [p.copy() for p in at]
    near = [[] for _ in at]
    for e in obj.data.edges:
        a, b = e.vertices
        if max(a, b) < half:
            near[a].append(b)
            near[b].append(a)
    much = [0.0 if i in rim else 0.5 * smoothstep(-0.11, -0.07, v.co.x) * smoothstep(0.42, 0.48, v.co.z)
            * (1.0 - smoothstep(0.555, 0.6, v.co.z)) * (1.0 - smoothstep(0.03, 0.06, from_armhole(v.co))) for i, v in enumerate(verts[:half])]
    for _ in range(passes):
        at = [p.lerp(sum((at[j] for j in near[i]), Vector()) / len(near[i]), much[i]) if much[i] > 0 else p
              for i, p in enumerate(at)]
    for i, p in enumerate(at):
        if much[i] > 0:
            back = pose[i].to_3x3().inverted_safe() @ (p - was[i])
            verts[i].co += back
            verts[i + half].co += back


def keep_under(obj, over, arm, passes=8):
    """Seated, the thighs' round came up over the belt: what of the trousers would rise past the lower edge of
    `over` as he eats takes more of the hips' weights instead, by degrees."""
    arm.data.pose_position = "POSE"
    for t in arm.animation_data.nla_tracks:
        t.mute = True
    action = bpy.data.actions["eat"]
    arm.animation_data.action, arm.animation_data.action_slot = action, action.slots[0]
    bpy.context.scene.frame_set(round(sum(action.frame_range) / 2))
    bones = {b.name: b.matrix @ b.bone.matrix_local.inverted() for b in arm.pose.bones}
    arm.animation_data.action = None
    arm.data.pose_position = "REST"
    bpy.context.view_layer.update()
    names = {g.index: g.name for g in obj.vertex_groups}
    hip = obj.vertex_groups["Hip"].index
    back = bones["Hip"].inverted()

    def held(co, weights):  # as he sits, seen from his hips
        return back @ sum((bones[names[g]] @ co * w for g, w in weights.items()), Vector())

    low = min(v.co.z for v in over.data.vertices if (v.co - AXIS).to_2d().length > 0.1 and v.co.z > 0.31)
    verts, near = obj.data.vertices, [[] for _ in obj.data.vertices]
    for e in obj.data.edges:
        a, b = e.vertices
        near[a].append(b)
        near[b].append(a)
    weights = [{e.group: e.weight for e in v.groups} for v in verts]
    ease = [0.0] * len(verts)
    for _ in range(passes):
        for v in verts:
            if 0.12 < v.co.z < low and ease[v.index] < 1:
                mix = {g: w * (1 - ease[v.index]) for g, w in weights[v.index].items()}
                mix[hip] = mix.get(hip, 0.0) + ease[v.index]
                if held(v.co, mix).z > low - 0.004:
                    ease[v.index] = min(ease[v.index] + 0.15, 1.0)
        ease = [max(e, 0.5 * e + 0.5 * sum(ease[j] for j in n) / len(n)) if n else e for e, n in zip(ease, near)]
    F.log(f"trousers: {sum(e > 0.3 for e in ease)} points held under the belt")
    for v, e in zip(verts, ease):
        if e > 1e-3:
            mix = {g: w * (1 - e) for g, w in weights[v.index].items()}
            mix[hip] = mix.get(hip, 0.0) + e
            for g, w in mix.items():
                obj.vertex_groups[g].add([v.index], w, "REPLACE")
    F.select_only(obj)
    bpy.ops.object.vertex_group_limit_total(limit=4)
    bpy.ops.object.vertex_group_normalize_all(lock_active=False)


def stiffen(obj):
    """What hangs on the belt keeps its shape: each piece takes the belt's own weights where it hangs (a
    thigh's pull on its lower end drew a pouch out to a point)."""
    verts, near = obj.data.vertices, [[] for _ in obj.data.vertices]
    for e in obj.data.edges:
        a, b = e.vertices
        near[a].append(b)
        near[b].append(a)
    left, pieces = set(range(len(verts))), []
    while left:
        piece, todo = set(), [left.pop()]
        while todo:
            i = todo.pop()
            piece.add(i)
            todo += [j for j in near[i] if j in left]
            left.difference_update(near[i])
        pieces.append(piece)
    pieces.sort(key=lambda q: min(verts[i].co.y for i in q) - max(verts[i].co.y for i in q))  # the belt is the widest
    belt_ = pieces[0]
    for piece in pieces[1:]:
        mid = sum((verts[i].co for i in piece), Vector()) / len(piece)
        way = (mid - AXIS).to_2d().normalized()
        close = sorted(belt_, key=lambda i: -(verts[i].co - AXIS).to_2d().normalized().dot(way))[:8]
        mix = {}
        for i in close:
            for e in verts[i].groups:
                mix[e.group] = mix.get(e.group, 0.0) + e.weight / len(close)
        mix = four_bones(mix)
        for g in obj.vertex_groups:
            g.add(list(piece), mix.get(g.index, 0.0), "REPLACE")


def hold_as_one(obj):
    """Each side of `obj` moves in one piece with the arm above the wrist: the mean of its vertices'
    weights, the hand's and fingers' left out."""
    names = {g.index: g.name for g in obj.vertex_groups}
    for side, sign in (("L_", 1), ("R_", -1)):
        own = [v.index for v in obj.data.vertices if v.co.y * sign > 0]
        total = {}
        for i in own:
            for e in obj.data.vertices[i].groups:
                if names[e.group].startswith((side + "Upperarm", side + "Forearm")):
                    total[e.group] = total.get(e.group, 0.0) + e.weight
        whole = sum(total.values())
        for g in obj.vertex_groups:
            g.remove(own)
        for g, w in total.items():
            obj.vertex_groups[g].add(own, w / whole, "REPLACE")


# The chin is the nearest skin to some of a collar, which went with it as he spoke.
FACE_BONES = ("Jaw", "Mouth", "Lip", "Cheek")


def steady(obj, armholes, pull=1.0, lower=0.0):
    """Damps what the limbs do to the trunk's clothes, by place alone, so that every layer there moves alike and
    none comes through another: the thighs' pull (times `pull`) fades out from the hips to the belt, which stays even
    (`lower` than that for what is worn under it: seated, it came out through the belt); with
    `armholes` the arms' share fades out just inside them, whatever skin is nearest (in the armpit the arm's
    and the flank's alternate, and would tear the edge into teeth), and a turned head pulls on nothing."""
    names = {g.index: g.name for g in obj.vertex_groups}

    def group(name):
        return (obj.vertex_groups.get(name) or obj.vertex_groups.new(name=name)).index

    for v in obj.data.vertices:
        old = {e.group: e.weight for e in v.groups if e.weight > 0}
        arm = {g: w for g, w in old.items() if any(b in names.get(g, "") for b in ARM_BONES)}
        legs = pull * (1.0 - smoothstep(0.255 - lower, 0.325 - lower, v.co.z))
        rest = {g: w * (legs if "Thigh" in names.get(g, "") else pull if "Calf" in names.get(g, "") else 1.0) for g, w in old.items() if g not in arm}
        neck = [g for g in rest if names.get(g, "").startswith(NECK_BONES if armholes else FACE_BONES)]
        if neck:
            rest[group("Spine02")] = rest.get(group("Spine02"), 0.0) + sum(rest.pop(g) for g in neck)
        share = sum(arm.values())
        lost = max(1.0 - share - sum(rest.values()), 0.0)  # what a thigh lets go is the hips'
        if lost > 1e-4:
            rest[group("Hip")] = rest.get(group("Hip"), 0.0) + lost
        want = share
        if armholes and v.co.z > 0.36:
            under = 1.0 - smoothstep(0.46, 0.54, v.co.z)  # the lower end too, or it hung in a point under a raised arm
            want = 1.0 - smoothstep(-0.07, 0.03, from_armhole(v.co) - max(
                0.030 * before_shoulder(v.co), 0.035 * behind_shoulder(v.co), 0.030 * under))
            want *= smoothstep(0.36, 0.42, v.co.z)
        elif armholes and from_armhole(v.co) > 0:
            want = 0.0
        if abs(want - share) < 1e-4 and lost <= 1e-4 and not neck:
            continue
        if want > 0 and (armholes or not arm):  # one bone all along the vest's edge
            arm = {group(("L_" if v.co.y > 0 else "R_") + "Upperarm"): 1.0}
        if want < 1 and sum(rest.values()) < 1e-3:
            rest = {group("Spine02"): 1.0}
        new = {}
        for part, much in ((arm, want), (rest, 1.0 - want)):
            whole = sum(part.values())
            for g, w in part.items():
                new[g] = new.get(g, 0.0) + (w / whole * much if whole > 0 else 0.0)
        for g in set(old) | set(new):
            obj.vertex_groups[g].add([v.index], new.get(g, 0.0), "REPLACE")
    F.select_only(obj)
    bpy.ops.object.vertex_group_limit_total(limit=4)
    bpy.ops.object.vertex_group_normalize_all(lock_active=False)


def off_the_hand(obj):
    """Gives the forearm what the hand pulls on: a sleeve's end and its cuff stay together, and on the arm,
    when the wrist bends."""
    names = {g.index: g.name for g in obj.vertex_groups}
    for v in obj.data.vertices:
        for g, w in [(e.group, e.weight) for e in v.groups]:
            side, part = names[g][:2], names[g][2:]
            if side in ("L_", "R_") and part.startswith(("Hand", "Thumb", "Index", "Mid", "Ring", "Pinky")):
                fore = side + "ForearmTwist02"
                own = obj.vertex_groups.get(fore) or obj.vertex_groups.new(name=fore)
                own.add([v.index], w, "ADD")
                obj.vertex_groups[g].remove([v.index])


def four_bones(weights):
    """The four strongest of `weights`, each less the fifth: a bone comes and goes by degrees along the
    cloth, where the plain cut to four left a step."""
    ranked = sorted(weights.items(), key=lambda gw: -gw[1])
    fifth = ranked[4][1] if len(ranked) > 4 else 0.0
    left = {g: (w - fifth if k < 4 else 0.0) for k, (g, w) in enumerate(ranked)}
    whole = sum(left.values())
    return {g: w / whole for g, w in left.items()} if whole > 1e-6 else weights


def even_out(obj, where, passes=8, stepless=False):
    """Blends the weights of the vertices `where` with their neighbours' along the cloth."""
    near = {v.index: [] for v in obj.data.vertices}
    for e in obj.data.edges:
        a, b = e.vertices
        near[a].append(b)
        near[b].append(a)
    weights = [{e.group: e.weight for e in v.groups} for v in obj.data.vertices]
    soft = [v.index for v in obj.data.vertices if where(v.co) and near[v.index]]
    for _ in range(passes):
        new = {}
        for i in soft:
            mix = {g: w / 2 for g, w in weights[i].items()}
            for n in near[i]:
                for g, w in weights[n].items():
                    mix[g] = mix.get(g, 0.0) + w / 2 / len(near[i])
            new[i] = mix
        for i, mix in new.items():
            weights[i] = mix
    for i in soft:
        for g, w in (four_bones(weights[i]) if stepless else weights[i]).items():
            obj.vertex_groups[g].add([i], w, "REPLACE")
    F.select_only(obj)
    bpy.ops.object.vertex_group_limit_total(limit=4)
    bpy.ops.object.vertex_group_normalize_all(lock_active=False)


def move_with(under, over):
    """Gives `under` the weights of `over` where that covers it, passing to its own a little way out."""
    tree = BVHTree.FromPolygons([v.co for v in over.data.vertices], [p.vertices[:] for p in over.data.polygons])
    for v in under.data.vertices:
        at, _, face, far = tree.find_nearest(v.co)
        # Not the sleeve, which only hangs against the flank.
        much = (1.0 - smoothstep(0.018, 0.032, far)) * smoothstep(-0.02, 0.0, from_armhole(v.co))
        if much <= 0:
            continue
        ids = over.data.polygons[face].vertices[:]
        near = [1.0 / max((over.data.vertices[i].co - at).length, 1e-5) for i in ids]
        new = {under.vertex_groups[e.group].name: e.weight * (1.0 - much) for e in v.groups}
        for i, n in zip(ids, near):
            for e in over.data.vertices[i].groups:
                name = over.vertex_groups[e.group].name
                new[name] = new.get(name, 0.0) + e.weight * n / sum(near) * much
        for name, w in new.items():
            (under.vertex_groups.get(name) or under.vertex_groups.new(name=name)).add([v.index], w, "REPLACE")
    F.select_only(under)
    bpy.ops.object.vertex_group_limit_total(limit=4)
    bpy.ops.object.vertex_group_normalize_all(lock_active=False)


FROM_EDGE = 0.035  # how far out from the vest's edge: see go_with_edge


def go_with_edge(under, over):
    """Before the shoulder the shirt goes with the vest's edge, and with the arm by degrees from there: as he eats
    the sleeve came up over the edge."""
    tree = BVHTree.FromPolygons([v.co for v in over.data.vertices], [p.vertices[:] for p in over.data.polygons])
    for v in under.data.vertices:
        much = (smoothstep(-FROM_EDGE, 0.0, from_armhole(v.co)) * smoothstep(-0.10, -0.06, v.co.x)
                * smoothstep(0.50, 0.55, v.co.z))
        if much <= 0:
            continue
        at, _, face, far = tree.find_nearest(v.co)
        if far > 0.06:
            continue
        ids = over.data.polygons[face].vertices[:]
        near = [1.0 / max((over.data.vertices[i].co - at).length, 1e-4) for i in ids]
        mix = {under.vertex_groups[e.group].name: e.weight * (1 - much) for e in v.groups}
        for i, n in zip(ids, near):
            for e in over.data.vertices[i].groups:
                name = over.vertex_groups[e.group].name
                mix[name] = mix.get(name, 0.0) + e.weight * n / sum(near) * much
        for name, w in mix.items():
            (under.vertex_groups.get(name) or under.vertex_groups.new(name=name)).add([v.index], w, "REPLACE")
    F.select_only(under)
    bpy.ops.object.vertex_group_limit_total(limit=4)
    bpy.ops.object.vertex_group_normalize_all(lock_active=False)


EDGE_OFF = 0.002  # see close_edge


def close_edge(over, under):
    """Brings the vest's edge before the shoulder down on the shirt: it stood off it, and gaped as he eats."""
    tree = BVHTree.FromPolygons([v.co for v in under.data.vertices], [p.vertices[:] for p in under.data.polygons])
    half = len(over.data.vertices) // 2
    for i in range(half):
        a, b = over.data.vertices[i], over.data.vertices[i + half]
        much = ((1.0 - smoothstep(0.012, 0.050, from_armhole(a.co))) * smoothstep(-0.09, -0.04, a.co.x)
                * smoothstep(0.50, 0.55, a.co.z))
        at, normal, _, far = tree.find_nearest(a.co)
        off = (a.co - at).dot(normal)
        if much > 0 and far < 0.03 and off > EDGE_OFF:
            move = normal * (off - EDGE_OFF) * much
            a.co -= move
            b.co -= move


def thin_fold(over, left=0.0008):
    """Where the vest folds before the armpit its lining goes flat against it: it came out through the fold."""
    bm = bmesh.new()
    bm.from_mesh(over.data)
    half = len(over.data.vertices) // 2
    bmesh.ops.delete(bm, geom=[f for f in bm.faces if max(v.index for v in f.verts) >= half], context="FACES")
    bm.normal_update()
    bm.verts.ensure_lookup_table()
    for i in range(half):
        a, b = over.data.vertices[i], over.data.vertices[i + half]
        much = ((1.0 - smoothstep(0.03, 0.06, from_armhole(a.co))) * smoothstep(-0.11, -0.07, a.co.x)
                * smoothstep(0.48, 0.52, a.co.z) * (1.0 - smoothstep(0.61, 0.64, a.co.z)))
        if much > 0:
            b.co = b.co.lerp(a.co - bm.verts[i].normal * left, much)
    bm.free()


def hold_back(obj):
    """Behind, the shirt under the braces goes with his back, not with a raised arm, and with the shoulder blade
    by degrees: they bent in a kink there."""
    group = {g.name: g.index for g in obj.vertex_groups}
    for v in obj.data.vertices:
        p, side = v.co, "L_" if v.co.y > 0 else "R_"
        turn = math.degrees(math.atan2(p.z - 0.48, p.x + 0.03)) % 360
        much = (1.0 - smoothstep(0.025, 0.080, abs(abs(p.y) - brace_y(turn)))) * smoothstep(0.05, 0.11, -p.x)
        if much <= 0 or p.z < 0.36:
            continue
        w, freed = {e.group: e.weight for e in v.groups}, 0.0
        for name, most in ((side + "Upperarm", 0.0), (side + "Clavicle", 0.65 * smoothstep(0.42, 0.74, p.z))):
            g = group.get(name)
            if w.get(g, 0.0) > most:
                freed += much * (w[g] - most)
                w[g] -= much * (w[g] - most)
        high = smoothstep(0.42, 0.62, p.z)
        for name, share in (("Spine01", 1.0 - high), ("Spine02", high)):
            w[group[name]] = w.get(group[name], 0.0) + freed * share
        for g, x in w.items():
            obj.vertex_groups[g].add([v.index], x, "REPLACE")


def lie_on(obj, cloth):
    """Gives `obj` the weights of `cloth` at its nearest point: it stays on it however he moves."""
    tree = BVHTree.FromPolygons([v.co for v in cloth.data.vertices], [p.vertices[:] for p in cloth.data.polygons])
    for v in obj.data.vertices:
        at, _, face, _ = tree.find_nearest(v.co)
        ids = cloth.data.polygons[face].vertices[:]
        near = [1.0 / max((cloth.data.vertices[i].co - at).length, 1e-4) for i in ids]
        new = {}
        for i, n in zip(ids, near):
            for e in cloth.data.vertices[i].groups:
                name = cloth.vertex_groups[e.group].name
                new[name] = new.get(name, 0.0) + e.weight * n / sum(near)
        for g in obj.vertex_groups:
            g.add([v.index], new.get(g.name, 0.0), "REPLACE")


def smoothstep(a, b, x):
    t = min(max((x - a) / (b - a), 0.0), 1.0)
    return t * t * (3 - 2 * t)


# check_layers: a shirt point this far out through the vest (model units) counts; at most so many on a frame.
THROUGH = 0.012
MOST_THROUGH = 4


def check_layers(obj, body, arm):
    """Fails if the shirt comes through the vest in a clip: each shirt point the vest covers at rest is kept
    against the vest's face over it, a few frames a clip."""
    mats = [m.name for m in obj.data.materials]
    faces = {m: [p.vertices[:] for p in obj.data.polygons if mats[p.material_index] == m] for m in ("shirt", "vest")}
    rest = [v.co.copy() for v in obj.data.vertices]
    over = BVHTree.FromPolygons(rest, faces["vest"])

    def above(co, i, f):
        a, b, c = (co[k] for k in faces["vest"][f][:3])
        return (co[i] - (a + b + c) / 3).dot((b - a).cross(c - a).normalized())
    pairs = []
    for i in {i for f in faces["shirt"] for i in f}:
        if from_armhole(rest[i]) < 0:  # the sleeve hangs against the flank, and leaves it with the arm
            continue
        normal = body.bvh.find_nearest(rest[i])[1]
        f = over.ray_cast(rest[i] + normal * 1e-4, normal, 0.024)[2]
        if f is not None:
            pairs.append((i, f, -1 if above(rest, i, f) > 0 else 1))
    arm.data.pose_position = "POSE"
    for t in arm.animation_data.nla_tracks:
        t.mute = True
    worst = (0, "", 0)
    for action in bpy.data.actions:
        arm.animation_data.action = action
        arm.animation_data.action_slot = action.slots[0]
        f0, f1 = map(round, action.frame_range)
        for f in range(f0, f1 + 1, max((f1 - f0) // 6, 1)):
            bpy.context.scene.frame_set(f)
            co = [v.co.copy() for v in obj.evaluated_get(bpy.context.evaluated_depsgraph_get()).data.vertices]
            worst = max(worst, (sum(above(co, i, g) * s > THROUGH for i, g, s in pairs), action.name, f))
    arm.animation_data.action = None
    arm.data.pose_position = "REST"
    bpy.context.view_layer.update()
    F.log(f"{obj.name}: at most {worst[0]} of {len(pairs)} shirt points through the vest ({worst[1]}, frame {worst[2]})")
    if worst[0] > MOST_THROUGH:
        sys.exit(f"make_clothes: the shirt comes through the vest in {worst[1]}")


def render(objs, body, path):
    """The pieces on the body, three ways: a working dwarf, a cold one, the parts alone."""
    scene = bpy.context.scene
    scene.render.engine = "BLENDER_WORKBENCH"
    scene.display.shading.light = "STUDIO"
    scene.display.shading.color_type = "MATERIAL"
    scene.display.shading.show_cavity = True
    scene.view_settings.exposure = 1.2
    scene.display.shading.show_specular_highlight = False
    scene.render.resolution_x, scene.render.resolution_y = 2200, 860
    skin = bpy.data.materials.new("skin")
    skin.diffuse_color = (0.55, 0.28, 0.18, 1)
    body.data.materials.clear()
    body.data.materials.append(skin)
    sets = [("miner", "horned_helm"), ("craftsman",), ("winter", "knit_cap"), ("homespun",), ()]
    for o in list(objs.values()) + [body]:
        o.hide_render = True
    for k, worn in enumerate(sets * 2):
        for o in [body] + [objs[i] for i in worn]:
            c = o.copy()
            c.modifiers.clear()
            c.parent = None
            c.hide_render = False
            c.matrix_world = Matrix.Translation(((k % 5) * 1.15, 0, 1.1 * (k < 5))) @ Matrix.Rotation(
                math.radians(-65 if k < 5 else 120), 4, "Z")
            bpy.context.scene.collection.objects.link(c)
    cam = bpy.data.objects.new("cam", bpy.data.cameras.new("cam"))
    cam.data.type, cam.data.ortho_scale = "ORTHO", 6.0
    scene.collection.objects.link(cam)
    cam.location, cam.rotation_euler = (2.3, -8, 2.0), (math.radians(83), 0, 0)
    scene.camera = cam
    os.makedirs(os.path.dirname(path), exist_ok=True)
    scene.render.filepath = path
    bpy.ops.render.render(write_still=True)


def sidecar(obj, slot, id_, name, fields, args):
    mats = list(dict.fromkeys(m.name for m in obj.data.materials))
    F.log(f"{id_}: {sum(len(p.vertices) - 2 for p in obj.data.polygons)} triangles, {', '.join(mats)}")
    if "--finish" in args:
        F.write_sidecar(f"{slot}/{id_}.json", {
            "name": name, "slot": slot, **fields,
            "colours": [{"id": m, "label": ZONES[m][0], "material": m, "palette": ZONES[m][1], "default": ZONES[m][2]}
                        for m in mats]})


def main():
    args = sys.argv[sys.argv.index("--") + 1:] if "--" in sys.argv else []
    arm, obj, region = F.load_base()
    body = Body(obj, region)
    scale = json.load(open(F.CLIPS_JSON))["height_m"] / F.model_height(obj)
    made = {}
    for id_, (name, parts, covers) in OUTFITS.items():
        o = made[id_] = outfit(body, obj, arm, parts)
        o.name = o.data.name = id_
        if vest in parts:
            check_layers(o, body, arm)
        fields = {"mode": "skinned", "bases": ["male_v3"], "covers": covers, "conflicts": WHOLE}
        if "--finish" in args:
            F.export_glb([arm, o], os.path.join(F.PARTS, "outfit", id_ + ".glb"), skins=True)
        sidecar(o, "outfit", id_, name, fields, args)
    for id_, (name, make) in HATS.items():
        o = made[id_] = make(body)
        o.name = o.data.name = id_
        if "--finish" in args:
            c = o.copy()
            c.data = o.data.copy()
            bpy.context.scene.collection.objects.link(c)
            joint = arm.data.bones["Head"].head_local
            c.data.transform(Matrix.Rotation(-math.pi / 2, 4, "Z") @ Matrix.Scale(scale, 4) @ Matrix.Translation(-joint))
            F.export_glb([c], os.path.join(F.PARTS, "headwear", id_ + ".glb"), skins=False)
            bpy.data.objects.remove(c)
        sidecar(o, "headwear", id_, name, {"mode": "rigid", "bone": "Head", "bases": ["male_v3"],
                                           "covers": ["hair_top", "hair_sides"]}, args)
    render(made, obj, RENDER)


if __name__ == "__main__":
    main()
