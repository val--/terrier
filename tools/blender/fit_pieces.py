"""Fits the B2 pieces (tunic A with its belt, beard B, helmet B) to the male_v3 base and writes
them into the creator's catalogue (docs/creator.md "Catalogue contract"). Headless:

    blender -b --factory-startup -P tools/blender/fit_pieces.py                 # fit, check, write the retexture input
    blender -b --factory-startup -P tools/blender/fit_pieces.py -- --finish     # also write the catalogue GLBs
    blender -b --factory-startup -P tools/blender/fit_pieces.py -- --beard      # also write the beard alone

Reads the built base (godot/models/bases/male_v3/male_v3.glb, with its clips) and Tripo's
downloads under assets/characters/pieces/<id>/source/ (left untouched).

- Tunic A (skinned): Tripo's garment, scaled and placed over the torso in the bind pose, then
  pushed out only where the body would come within TUNIC_CLEAR of it (each push spread over
  PUSH_RADIUS so the cloth keeps its shape and its two faces move together). Its weights come
  from the body (nearest face), blended over SKIRT_BLEND on the skirt so its faces and the slits'
  edges move together. The belt is the tunic's own belt band lifted off it and thickened, with a
  buckle frame; both take their weights from the tunic. The texture comes from the retexture
  pass (`tripo model texture` on body + tunic + belt + buckle, guided by guide-tunic-a.png):
  --finish takes the tunic, belt and buckle images of
  assets/characters/pieces/tunic-a/retexture/model.glb (same triangles and UVs, checked), grows
  their islands into the gutters, and writes the three as one mesh, a surface and colour zone
  per material.
- Helmet B (rigid, on Head) and beard B (skinned to follow the face: face_rig.follow_face): the helmet level and sized so it rests on the skull
  with its brim just above the brows (ears free), then set HELMET_BACK behind and HELMET_LIFT
  above that rest so the brim leaves the eyebrows visible; the beard scaled and slid back onto
  the jaw below the nose, its top narrowed to the face (narrow_top) and its rim and inside
  seated on the skin (seat_on_face); the two checked apart; their own Tripo textures, and a colour-zone mask each (hat and lamp; the beard's
  hair, not the lips painted in its mouth recess).
- Checks, every clip, every other frame: tunic, belt and buckle vertices inside the body's
  regions the tunic does not cover; beard and helmet vertices inside the body, and body
  vertices inside them, by piece and body region; then each face pose (face.json) on the bind
  pose. Fails when a contact in idle, walk or a face pose (on screen most of the time) goes
  deeper than MAX_STILL_DEPTH; the other clips' contacts are reported.
"""

import json
import math
import os
import re
import sys

import bmesh
import bpy
import numpy as np
from mathutils import Matrix, Vector
from mathutils.bvhtree import BVHTree
from mathutils.kdtree import KDTree

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from base_masks import REGIONS, grow, hsv, region_of, save_png, triangle_texels  # noqa: E402
import face_rig  # noqa: E402

ROOT = os.path.normpath(os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", ".."))
BASE_GLB = os.path.join(ROOT, "godot/models/bases/male_v3/male_v3.glb")
PIECES = os.path.join(ROOT, "assets/characters/pieces")
PARTS = os.path.join(ROOT, "godot/models/parts")
PREVIEW = os.path.join(ROOT, "out/fit-pieces/fit_pieces.blend")  # the fitted scene, to look at
FACE_JSON = os.path.join(ROOT, "godot/models/bases/male_v3/face.json")  # the face rig's poses (face_rig.py)
CLIPS_JSON = os.path.join(ROOT, "godot/models/bases/male_v3/clips.json")  # height_m: model to metres
RETEXTURE = os.path.join(PIECES, "tunic-a/retexture/model.glb")
BLEED = 16  # texels the retextured islands are grown into their gutters
MASK_SIZE = 1024

# Tunic, model units (male_v3: 0.951 tall, crotch 0.230, knees 0.173, shoulders' top 0.665).
TUNIC_TOP = 0.668  # top of the shoulder straps
TUNIC_HEM = 0.175  # the hem (just above the knees, as in guide-tunic-a.png)
TUNIC_DEPTH = 1.15  # front-to-back scale over the height's (the garment is flatter than him)
TUNIC_WIDTH = 0.9  # side-to-side: narrower, so his hanging hands stay outside the skirt
TUNIC_CLEAR = 0.006  # the cloth's inside stays this far off the skin in the bind pose
PUSH_RADIUS = 0.06  # a push spreads this far, fading out
# Regions the tunic hides: not the torso, whose shoulder tips and upper back show past its
# straps and neckline (hidden, they would be holes).
COVERS = ("hips",)
SKIRT_TOP = 0.26  # below this the weights are smoothed (the skirt)
SKIRT_BLEND = 0.05  # over this distance
BELT_SPAN = (0.30, 0.445)  # Tripo's belt relief on the tunic, in fractions of the tunic's height
BELT_OUT = 0.0015  # the belt's inside, off the tunic's own belt band
BELT_THICK = 0.005
BUCKLE = (0.07, 0.085, 0.012)  # width, height, depth of the buckle frame

# Head pieces.
HELMET_SCALE = 0.42  # Tripo's unit helmet: resting on the skull, its brim comes just above the brows
HELMET_TILT = 0  # degrees forward: level, the lamp looking ahead, the back brim as low as the front
HELMET_BRIM_MIN = 0.83  # the brim must clear the brows (their top at 0.825) so the eyes show
# Resting on the skull its brim hid most of the eyebrows from the creator's three-quarter view
# (10 to 34 % of their pixels showed): set back from the cranium's centre and lifted off its rest.
HELMET_BACK, HELMET_LIFT = 0.010, 0.005
HEAD_CLEAR = 0.003
BEARD_TOP, BEARD_BOTTOM = 0.79, 0.50  # sideburn tips to the beard's point (fit-b)
BEARD_BELOW_NOSE = 0.72  # body vertices above this (the nose, eyes) do not stop the beard
BEARD_PUSH_RADIUS = 0.03
# Seating a beard on the face (seat_on_face): its rim and the inside facing the skin, where they
# stand off the cheeks, jaw and upper lip (the skin there: above SEAT_JAW_Z, in front of
# SEAT_BACK_X) by less than SEAT_GAP_MAX, are drawn onto the skin to HEAD_CLEAR; the rest of the
# beard follows within SEAT_RADIUS, fading out. The bottom hanging over the chest, and the skin
# under the jaw (facing down), are left alone.
SEAT_GAP_MAX, SEAT_RADIUS = 0.04, 0.02
SEAT_JAW_Z, SEAT_BACK_X = 0.68, -0.06  # lower, under the chin, the seated beard met the chest in idle
SEAT_FACING = 0.3  # the inside: normals at least this much towards the skin
# The square beard's top corners stood 5 to 7 cm out past the jaw (z 0.64 to 0.70), a shelf with
# air and skin under it seen from three-quarters: from NARROW_FROM up to NARROW_TO its half-width
# is eased from its own towards the face's (head, in front of the ears) plus NARROW_MARGIN, by
# scaling across (y), so its sides slope in onto the cheeks; it is never widened.
NARROW_FROM, NARROW_TO, NARROW_MARGIN = 0.62, 0.71, 0.015
# Then it is drawn onto the face (hug_face): the moustache's wings stood 4 to 7 cm off the lip, a hole under
# the nose, and the sideburns off the cheeks. From the front (x) and, above HUG_JAW, from each side (y), it goes
# back by the gap behind it, at most HUG_MOST (front, sides), evened out so that no lock tears off the next;
# what stands out in front of HUG_FROM is then thinned by HUG_THICK. HUG_FRONT: the half-widths between which
# the front's pull fades. Under HUG_JAW it hangs from the jaw: the gap there is the jaw's.
HUG_MOST = (0.045, 0.025)
HUG_FROM, HUG_THICK = 0.15, 0.85
HUG_FRONT = (0.08, 0.17)
HUG_JAW = 0.70
HUG_CELL, HUG_SMOOTH = 0.005, 60  # the grid the pull is worked out on, and how often it is averaged
# The lips painted in the beard's mouth recess (fitted, model units): kept out of the hair zone.
LIP_Z, LIP_HALF_WIDTH, LIP_X_MAX = (0.672, 0.70), 0.045, 0.215
# The headlamp: faces this near the helmet's front, this far above its brim (clear of the brim's
# front edge), this near the middle.
LAMP_DEPTH, LAMP_ABOVE, LAMP_HALF_WIDTH = 0.03, 0.04, 0.06

STILL_CLIPS = ("idle", "walk")  # on screen most of the time: the gate
# Deepest contact allowed in them; the other clips are reported. Measured 23 mm: a corner of
# the hem inside the forward thigh at walk frame 26 (9 vertices, hidden by the leg).
MAX_STILL_DEPTH = 0.025


def log(*parts):
    print("fit_pieces:", *parts, flush=True)


def load_base():
    bpy.ops.wm.read_factory_settings(use_empty=True)
    bpy.ops.import_scene.gltf(filepath=BASE_GLB, disable_bone_shape=True)
    arm = next(o for o in bpy.data.objects if o.type == "ARMATURE")
    body = next(o for o in bpy.data.objects if o.type == "MESH" and o.vertex_groups)
    pick = next((o for o in bpy.data.objects if o.name.startswith("Pickaxe")), None)
    if pick:
        bpy.data.objects.remove(pick)
    arm.data.pose_position = "REST"
    bpy.context.view_layer.update()
    names = {g.index: g.name for g in body.vertex_groups}
    region = []
    for v in body.data.vertices:
        g = max(v.groups, key=lambda e: e.weight)
        region.append(REGIONS[region_of(names[g.group]) - 1])
    return arm, body, region


def import_piece(pid, name):
    path = os.path.join(PIECES, pid, "source/01-image-to-model/model.glb")
    before = set(bpy.data.objects)
    bpy.ops.import_scene.gltf(filepath=path)
    new = [o for o in bpy.data.objects if o not in before]
    mesh = next(o for o in new if o.type == "MESH")
    for o in new:
        if o is not mesh:
            bpy.data.objects.remove(o)
    mesh.data.transform(mesh.matrix_world)
    mesh.parent = None
    mesh.matrix_world = Matrix()
    bm = bmesh.new()
    bm.from_mesh(mesh.data)
    bmesh.ops.remove_doubles(bm, verts=bm.verts, dist=1e-5)  # UVs stay per corner
    bm.to_mesh(mesh.data)
    bm.free()
    mesh.name = mesh.data.name = name
    return mesh


def bbox(points):
    lo = Vector((min(p.x for p in points), min(p.y for p in points), min(p.z for p in points)))
    hi = Vector((max(p.x for p in points), max(p.y for p in points), max(p.z for p in points)))
    return lo, hi


def body_bvh(body):
    """BVH of the body in the bind pose."""
    me = body.data
    return BVHTree.FromPolygons([v.co for v in me.vertices], [p.vertices[:] for p in me.polygons])


def signed(bvh, p):
    """Distance from `p` to the surface, negative behind it (inside), with the nearest point and
    its normal."""
    loc, normal, _, _ = bvh.find_nearest(p)
    if loc is None:
        return math.inf, None, None
    d = p - loc
    return math.copysign(d.length, d.dot(normal)), loc, normal


RAYS = (Vector((0.31, 0.22, 1.0)).normalized(), Vector((-0.27, 0.41, -1.0)).normalized())


def inside(bvh, p):
    """Whether `p` is inside the closed surface in `bvh`: an odd number of crossings along both
    of two rays (one ray through a gap of a nearly closed mesh cannot fool it)."""
    for ray in RAYS:
        crossings, at = 0, p
        while True:
            hit = bvh.ray_cast(at, ray)[0]
            if hit is None:
                break
            crossings += 1
            at = hit + ray * 1e-5
        if crossings % 2 == 0:
            return False
    return True


# --- Tunic ----------------------------------------------------------------------------------------


def fit_tunic(body):
    t = import_piece("tunic-a", "Tunic")
    t.data.materials[0].name = "tunic"  # the colour zone's material (docs/creator.md, Catalogue contract)
    lo, hi = bbox([v.co for v in t.data.vertices])
    s = (TUNIC_TOP - TUNIC_HEM) / (hi.z - lo.z)
    torso = [v.co for v in body.data.vertices if 0.3 < v.co.z < 0.5]
    blo, bhi = bbox(torso)
    centre = Vector(((blo.x + bhi.x) / 2, 0.0, 0.0))
    m = (Matrix.Translation(Vector((centre.x, 0.0, TUNIC_HEM)))
         @ Matrix.Diagonal((s * TUNIC_DEPTH, s * TUNIC_WIDTH, s, 1.0))
         @ Matrix.Translation(-Vector(((lo.x + hi.x) / 2, (lo.y + hi.y) / 2, lo.z))))
    t.data.transform(m)
    log(f"tunic: scaled {s:.4f} (x {s * TUNIC_DEPTH:.4f}, y {s * TUNIC_WIDTH:.4f}), hem at {TUNIC_HEM}, top at {TUNIC_TOP}")
    bvh = body_bvh(body)
    n, most = push_out(t, bvh, TUNIC_CLEAR, PUSH_RADIUS)
    log(f"tunic: pushed {n} vertices out (at most {most * 1000:.0f} mm) to clear the skin by {TUNIC_CLEAR}")
    return t


def push_out(obj, bvh, clear, radius, rounds=6):
    """Moves `obj`'s vertices out of the body: each vertex nearer than `clear` (or inside) wants
    to go out along the body's normal to `clear`; every vertex then takes the largest such push
    within `radius`, faded smoothly with distance, so the piece moves as a whole (both faces of
    the cloth together) instead of taking the body's shape. Returns the number of vertices moved
    and the largest move."""
    verts = obj.data.vertices
    start = [v.co.copy() for v in verts]
    for _ in range(rounds):
        want = {}
        for v in verts:
            d, loc, normal = signed(bvh, v.co)
            if d < clear:
                want[v.index] = normal * (clear - d)
        if not want:
            break
        kd = KDTree(len(want))
        for i in want:
            kd.insert(verts[i].co, i)
        kd.balance()
        moves = []
        for v in verts:
            best = Vector()
            for co, i, dist in kd.find_range(v.co, radius):
                f = 1.0 - dist / radius
                push = want[i] * (f * f * (3 - 2 * f))
                if push.length > best.length:
                    best = push
            moves.append(best)
        for v, mv in zip(verts, moves):
            v.co += mv
    shifts = [(v.co - c).length for v, c in zip(verts, start)]
    return sum(1 for d in shifts if d > 1e-5), max(shifts)


def build_belt(tunic):
    """The belt: the tunic's outer face over its own belt relief (BELT_SPAN), lifted BELT_OUT off
    it and given BELT_THICK, with a buckle frame on its front; two objects of their own (their
    own colours and texture islands)."""
    z0, z1 = (TUNIC_HEM + f * (TUNIC_TOP - TUNIC_HEM) for f in BELT_SPAN)
    z = (z0 + z1) / 2
    bm = bmesh.new()
    bm.from_mesh(tunic.data)
    bmesh.ops.bisect_plane(bm, geom=bm.verts[:] + bm.edges[:] + bm.faces[:], plane_co=(0, 0, z0),
                           plane_no=(0, 0, 1), clear_inner=True)
    bmesh.ops.bisect_plane(bm, geom=bm.verts[:] + bm.edges[:] + bm.faces[:], plane_co=(0, 0, z1),
                           plane_no=(0, 0, 1), clear_outer=True)
    xs = [v.co.x for v in bm.verts]
    cx = (min(xs) + max(xs)) / 2
    inner = []
    for f in bm.faces:
        c = f.calc_center_median()
        if f.normal.x * (c.x - cx) + f.normal.y * c.y < 0:
            inner.append(f)
    bmesh.ops.delete(bm, geom=inner, context="FACES")
    bm.normal_update()
    for v in bm.verts:
        v.co += v.normal * BELT_OUT
    belt = new_object("Belt", bm)
    solid = belt.modifiers.new("thickness", "SOLIDIFY")
    solid.thickness = BELT_THICK
    solid.offset = 1.0
    select_only(belt)
    bpy.ops.object.modifier_apply(modifier=solid.name)
    bpy.ops.object.shade_smooth_by_angle(angle=math.radians(50))
    # Buckle: a square frame of four bars on the front of the band.
    front = max(v.co.x for v in belt.data.vertices if abs(v.co.y) < BUCKLE[0] / 2)
    w, h, d = BUCKLE
    bar = 0.012
    bm = bmesh.new()
    for (ya, yb, za, zb) in ((-w / 2, w / 2, h / 2 - bar, h / 2), (-w / 2, w / 2, -h / 2, -h / 2 + bar),
                             (-w / 2, -w / 2 + bar, -h / 2, h / 2), (w / 2 - bar, w / 2, -h / 2, h / 2)):
        box = bmesh.ops.create_cube(bm, size=1.0)["verts"]
        bmesh.ops.transform(bm, verts=box, matrix=Matrix.Translation(
            Vector((front + d / 2 - 0.002, (ya + yb) / 2, z + (za + zb) / 2)))
            @ Matrix.Diagonal((d, yb - ya, zb - za, 1.0)))
    buckle = new_object("Buckle", bm)
    for o in (belt, buckle):
        uv_unwrap(o)
        o.data.materials.append(bpy.data.materials.new(o.name.lower()))
    log(f"belt: band at z {z0:.3f}..{z1:.3f}, {len(belt.data.polygons)} faces; buckle {w}x{h}")
    return belt, buckle


def new_object(name, bm):
    me = bpy.data.meshes.new(name)
    bm.to_mesh(me)
    bm.free()
    obj = bpy.data.objects.new(name, me)
    bpy.context.scene.collection.objects.link(obj)
    return obj


def uv_unwrap(obj):
    select_only(obj)
    bpy.ops.object.mode_set(mode="EDIT")
    bpy.ops.mesh.select_all(action="SELECT")
    bpy.ops.uv.smart_project(angle_limit=math.radians(66), island_margin=0.02)
    bpy.ops.object.mode_set(mode="OBJECT")


def attach(obj, arm, bone):
    """Parents `obj` rigidly to `bone`, keeping where it is in the bind pose."""
    world = obj.matrix_world.copy()
    obj.parent = arm
    obj.parent_type = "BONE"
    obj.parent_bone = bone
    bpy.context.view_layer.update()
    obj.matrix_world = world


def select_only(obj):
    for o in bpy.context.scene.objects:
        o.select_set(o is obj)
    bpy.context.view_layer.objects.active = obj


def skin_to(obj, source, arm, smooth_below=None):
    """Weights from `source` (nearest face, interpolated), at most 4 per vertex. Under
    `smooth_below` (the skirt) each vertex then takes the distance-weighted mean of its
    neighbours' within SKIRT_BLEND, more so the lower it is, so the skirt's inner and outer faces
    and the two sides of a slit move together and the legs' weights blend across it."""
    select_only(obj)
    obj.vertex_groups.clear()
    for g in source.vertex_groups:
        obj.vertex_groups.new(name=g.name)
    dt = obj.modifiers.new("weights", "DATA_TRANSFER")
    dt.object = source
    dt.use_vert_data = True
    dt.data_types_verts = {"VGROUP_WEIGHTS"}
    dt.vert_mapping = "POLYINTERP_NEAREST"
    dt.layers_vgroup_select_src = "ALL"
    dt.layers_vgroup_select_dst = "NAME"
    bpy.ops.object.modifier_apply(modifier=dt.name)
    if smooth_below is not None:
        verts = obj.data.vertices
        w = np.zeros((len(verts), len(obj.vertex_groups)))
        for v in verts:
            for e in v.groups:
                w[v.index, e.group] = e.weight
        kd = KDTree(len(verts))
        for v in verts:
            kd.insert(v.co, v.index)
        kd.balance()
        for _ in range(3):
            new = w.copy()
            for v in verts:
                if v.co.z >= smooth_below:
                    continue
                near = kd.find_range(v.co, SKIRT_BLEND)
                f = np.array([1.0 - d / SKIRT_BLEND for _, _, d in near])
                mean = (w[[i for _, i, _ in near]] * f[:, None]).sum(0) / f.sum()
                t = min(1.0, (smooth_below - v.co.z) / 0.03)  # eases in below the waist
                new[v.index] = (1 - t) * w[v.index] + t * mean
            w = new
        for g in obj.vertex_groups:
            col = w[:, g.index]
            for i in np.nonzero(col > 1e-4)[0]:
                g.add([int(i)], float(col[i]), "REPLACE")
            for i in np.nonzero(col <= 1e-4)[0]:
                g.remove([int(i)])
    bpy.ops.object.vertex_group_limit_total(limit=4)
    bpy.ops.object.vertex_group_normalize_all(lock_active=False)
    used = {e.group for v in obj.data.vertices for e in v.groups if e.weight > 0}
    for g in [g for g in obj.vertex_groups if g.index not in used]:
        obj.vertex_groups.remove(g)
    obj.parent = arm
    mod = obj.modifiers.new("Armature", "ARMATURE")
    mod.object = arm


# --- Head pieces -----------------------------------------------------------------------------------


def head_points(body, region, below=None):
    pts = [v.co.copy() for v, r in zip(body.data.vertices, region) if r == "head"]
    return [p for p in pts if below is None or p.z < below]


def fit_helmet(body, region):
    """Sizes the helmet by HELMET_SCALE, tips it HELMET_TILT forward, centres it fore and aft on the
    cranium less HELMET_BACK, lowers it until a head vertex comes within HEAD_CLEAR of its shell
    and lifts it HELMET_LIFT. Fails if the brim then hides the brows."""
    h = import_piece("helmet-b", "Helmet")
    lo, hi = bbox([v.co for v in h.data.vertices])
    shape = (Matrix.Rotation(math.radians(HELMET_TILT), 4, "Y") @ Matrix.Scale(HELMET_SCALE, 4)
             @ Matrix.Translation(-Vector(((lo.x + hi.x) / 2, (lo.y + hi.y) / 2, lo.z))))
    h.data.transform(shape)
    pts = [v.co.copy() for v in h.data.vertices]
    bvh = BVHTree.FromPolygons(pts, [p.vertices[:] for p in h.data.polygons])
    reach = 0.25 * HELMET_SCALE * (hi.x - lo.x)
    head = head_points(body, region)
    skull = [p for p in head if p.z > 0.84]
    cx = (min(p.x for p in skull) + max(p.x for p in skull)) / 2
    cx -= HELMET_BACK
    z = first_contact(bvh, [p for p in head if p.z > 0.70], lambda z: Vector((cx, 0.0, z)), 1.0, 0.6)
    z += HELMET_LIFT
    h.data.transform(Matrix.Translation(Vector((cx, 0.0, z))))
    front = min(v.co.z for v in h.data.vertices if v.co.x > cx + reach)
    back = min(v.co.z for v in h.data.vertices if v.co.x < cx - reach)
    log(f"helmet: scale {HELMET_SCALE}, tipped {HELMET_TILT} deg forward, {HELMET_BACK * 1000:.0f} mm "
        f"behind the cranium's centre, {HELMET_LIFT * 1000:.0f} mm above its rest on the skull, its brim "
        f"at {front:.3f} in front, {back:.3f} behind")
    if front < HELMET_BRIM_MIN:
        sys.exit(f"fit_pieces: FAILED: the helmet's brim comes down to {front:.3f}, over the brows")
    return h


def fit_beard(body, region):
    """Scales the beard to BEARD_TOP..BEARD_BOTTOM and slides it back from in front of the face
    until the jaw or chest comes within HEAD_CLEAR of it (the nose and above do not stop it: its
    sideburns pass beside the cheeks to the ears), brings its top corners in onto the cheeks
    (narrow_top), seats its rim and inside on the cheeks, jaw and
    upper lip (seat_on_face: it stood off them, air showing under its top edge), then pushes it
    out of the face where it is nearer than HEAD_CLEAR."""
    b = import_piece("beard-b", "Beard")
    lo, hi = bbox([v.co for v in b.data.vertices])
    s = (BEARD_TOP - BEARD_BOTTOM) / (hi.z - lo.z)
    b.data.transform(Matrix.Translation(Vector((0.0, 0.0, BEARD_BOTTOM))) @ Matrix.Scale(s, 4)
                     @ Matrix.Translation(-Vector((hi.x, (lo.y + hi.y) / 2, lo.z))))
    bvh = BVHTree.FromPolygons([v.co for v in b.data.vertices], [p.vertices[:] for p in b.data.polygons])
    near = [v.co.copy() for v in body.data.vertices
            if BEARD_BOTTOM - 0.05 < v.co.z < BEARD_BELOW_NOSE and abs(v.co.y) < 0.2]
    x = first_contact(bvh, near, lambda x: Vector((x, 0.0, 0.0)), 0.6, -0.2)
    b.data.transform(Matrix.Translation(Vector((x, 0.0, 0.0))))
    bvh_body = body_bvh(body)
    wide, narrow, face = narrow_top(b, body, region)
    log(f"beard: top corners brought in onto the cheeks: half-width over the jaw at most "
        f"{wide:.3f} before, {narrow:.3f} after (the face's {face:.3f})")
    lips = {p.index for p in b.data.polygons if abs(p.center.y) < LIP_HALF_WIDTH
            and LIP_Z[0] < p.center.z < LIP_Z[1] and p.center.x < LIP_X_MAX and p.normal.x > 0.3
            and p.normal.z < 0.6}  # not the top of the beard under them
    b["lips"] = sorted(lips)
    log(f"beard: drawn onto the face by at most {hug_face(b, bvh_body) * 1000:.0f} mm")
    seated, before, after = seat_on_face(b, bvh_body)
    n, most = push_out(b, bvh_body, HEAD_CLEAR, BEARD_PUSH_RADIUS)
    log(f"beard: {face_out(b)} faces beside the sideburns turned out")
    lo, hi = bbox([v.co for v in b.data.vertices])
    log(f"beard: scale {s:.3f}: front at {hi.x:.3f}, back at {lo.x:.3f}; {seated} vertices seated on "
        f"the face (gap at most {before * 1000:.0f} mm before, {after * 1000:.0f} after); "
        f"{n} vertices pushed off the face (at most {most * 1000:.0f} mm)")
    return b


def face_out(obj):
    """Turns out the faces beside the sideburns that show their back (a tuck in Tripo's shell, seen as a
    dark hole), and paints them from the nearest hair facing out."""
    me = obj.data
    turned = set()
    for _ in range(3):
        tree = BVHTree.FromPolygons([v.co for v in me.vertices], [p.vertices[:] for p in me.polygons])
        seen = set()
        for side in (1, -1):
            for ahead in (0.0, 0.4, 0.9):
                d = Vector((-ahead, -side, 0.0)).normalized()
                for z in np.arange(0.66, 0.76, 0.0025):
                    for x in np.arange(0.0, 0.14, 0.0025):
                        _, n, i, _ = tree.ray_cast(Vector((x, side * 0.11, z)) - d * 0.3, d)
                        if i is not None and n.dot(d) > 0:
                            seen.add(i)
        seen -= turned
        if not seen:
            break
        turned |= seen
        for i in seen:
            me.polygons[i].flip()
        me.update()
    out = [p for p in me.polygons if p.index not in turned and p.normal.y * p.center.y > 0]
    kd = KDTree(len(out))
    for k, p in enumerate(out):
        kd.insert(p.center, k)
    kd.balance()
    uv = me.uv_layers.active.data
    for i in turned:
        if abs(me.polygons[i].center.y) > LIP_HALF_WIDTH:
            like = out[kd.find(me.polygons[i].center)[1]]
            for loop, other in zip(me.polygons[i].loop_indices, like.loop_indices):
                uv[loop].uv = uv[other].uv[:]
    return len(turned)


def hug_face(obj, bvh):
    """See HUG_THICK. Returns the largest move."""
    verts = obj.data.vertices
    own = BVHTree.FromPolygons([v.co for v in verts], [p.vertices[:] for p in obj.data.polygons])
    zs = np.arange(BEARD_BOTTOM - 0.02, BEARD_TOP + 0.03, HUG_CELL)
    moved = [Vector() for _ in verts]
    for axis, side in ((0, 1), (1, 1), (1, -1)):
        us = np.arange(-0.2, 0.3, HUG_CELL)
        into = Vector((-1, 0, 0)) if axis == 0 else Vector((0, -side, 0))

        def at(u, z, far):
            return Vector((far, u, z)) if axis == 0 else Vector((u, side * far, z))

        skin = np.full((len(us), len(zs)), np.nan)
        back = skin.copy()
        for i, u in enumerate(us):
            for k, z in enumerate(zs):
                hit = bvh.ray_cast(at(u, z, 0.5), into, 0.5)[0]
                if hit:
                    skin[i, k] = abs(hit[axis])
                hit = own.ray_cast(at(u, z, 0.0), -into, 0.5)[0]  # from the inside out: its back
                if hit:
                    back[i, k] = abs(hit[axis])
        jaw = int(np.searchsorted(zs, HUG_JAW))
        for k in range(jaw - 1, -1, -1):  # it hangs from the jaw, not back to the neck
            skin[:, k] = np.fmax(skin[:, k], skin[:, k + 1])
        most = HUG_MOST[axis]
        pull = smooth_grid(np.clip(back - skin - HEAD_CLEAR, 0.0, most))
        for n, v in enumerate(verts):
            if axis == 1 and v.co.y * side <= 0:
                continue
            t = min(max((abs(v.co.y) - HUG_FRONT[0]) / (HUG_FRONT[1] - HUG_FRONT[0]), 0.0), 1.0)
            t = t * t * (3 - 2 * t)
            if axis == 1:
                t *= min(max((v.co.z - HUG_JAW + 0.04) / 0.06, 0.0), 1.0)
            much = sample(pull, (v.co[1 - axis] - us[0]) / HUG_CELL, (v.co.z - zs[0]) / HUG_CELL)
            moved[n] += into * (much * (1.0 - t if axis == 0 else t))
    for v, m in zip(verts, moved):
        v.co += m
        v.co.x -= max(v.co.x - HUG_FROM, 0.0) * (1.0 - HUG_THICK)
    obj.data.update()
    return max(m.length for m in moved)


def smooth_grid(g):
    """`g` with its empty (nan) cells filled from their neighbours, averaged HUG_SMOOTH times."""
    g = g.copy()
    while np.isnan(g).any():
        p = np.pad(g, 1, constant_values=np.nan)
        near = np.stack([p[:-2, 1:-1], p[2:, 1:-1], p[1:-1, :-2], p[1:-1, 2:]])
        known = ~np.isnan(near)
        mean = np.where(known, near, 0).sum(0) / np.maximum(known.sum(0), 1)
        g = np.where(np.isnan(g) & known.any(0), mean, g)
    for _ in range(HUG_SMOOTH):
        p = np.pad(g, 1, mode="edge")
        g = (4 * g + p[:-2, 1:-1] + p[2:, 1:-1] + p[1:-1, :-2] + p[1:-1, 2:]) / 8
    return g


def sample(g, i, k):
    """`g` between its cells."""
    i, k = (min(max(a, 0.0), n - 1.001) for a, n in zip((i, k), g.shape))
    a, b = int(i), int(k)
    s, t = i - a, k - b
    return ((g[a, b] * (1 - s) + g[a + 1, b] * s) * (1 - t) + (g[a, b + 1] * (1 - s) + g[a + 1, b + 1] * s) * t)


def seat_on_face(obj, bvh):
    """See SEAT_GAP_MAX. Returns (vertices seated, the largest rim gap before, after), the gap
    measured on the seated vertices."""
    verts = obj.data.vertices
    bm = bmesh.new()
    bm.from_mesh(obj.data)
    rim = {v.index for v in bm.verts if v.is_boundary}
    bm.free()
    obj.data.update()
    seat = {}
    for v in verts:
        loc, normal, _, gap = bvh.find_nearest(v.co)
        if (loc is None or loc.z < SEAT_JAW_Z or loc.x < SEAT_BACK_X or gap > SEAT_GAP_MAX
                or normal.z < -0.3):  # not the jaw's underside
            continue
        towards = (loc - v.co).normalized() if gap > 1e-9 else -normal
        if v.index in rim or v.normal.dot(towards) >= SEAT_FACING:
            seat[v.index] = (loc + normal * HEAD_CLEAR - v.co, gap)
    if not seat:
        return 0, 0.0, 0.0
    kd = KDTree(len(seat))
    for i in seat:
        kd.insert(verts[i].co, i)
    kd.balance()
    moves = []
    for v in verts:
        total, weight = Vector(), 0.0
        nearest = SEAT_RADIUS
        for co, i, dist in kd.find_range(v.co, SEAT_RADIUS):
            w = 1.0 - dist / SEAT_RADIUS
            total += seat[i][0] * w
            weight += w
            nearest = min(nearest, dist)
        if v.index in seat:
            moves.append(seat[v.index][0])
        elif weight:
            f = 1.0 - nearest / SEAT_RADIUS
            moves.append(total / weight * (f * f * (3 - 2 * f)))
        else:
            moves.append(Vector())
    for v, mv in zip(verts, moves):
        v.co += mv
    obj.data.update()
    after = max(bvh.find_nearest(verts[i].co)[3] for i in seat)
    return len(seat), max(g for _, g in seat.values()), after


def narrow_top(obj, body, region):
    """See NARROW_FROM. Returns the largest half-width over the shelf (NARROW_FROM..NARROW_TO)
    before and after, and the face's there."""
    face = [v.co for v, r in zip(body.data.vertices, region) if r == "head" and v.co.x > -0.03]
    verts = obj.data.vertices
    zs = np.arange(NARROW_FROM, NARROW_TO + 0.03, 0.01)

    def half(points, z):
        near = [abs(p.y) for p in points if abs(p.z - z) <= 0.005]
        return max(near) if near else 0.0

    own = [half([v.co for v in verts], z) for z in zs]
    base = own[0]
    scale = []
    for z, w in zip(zs, own):
        t = min(1.0, max(0.0, (z - NARROW_FROM) / (NARROW_TO - NARROW_FROM)))
        t = t * t * (3 - 2 * t)
        target = base + (half(face, z) + NARROW_MARGIN - base) * t
        scale.append(min(1.0, target / w) if w > 0 else 1.0)
    shelf = [i for i, z in enumerate(zs) if z <= NARROW_TO]
    before = max(own[i] for i in shelf)
    for v in verts:
        if v.co.z > NARROW_FROM:
            v.co.y *= float(np.interp(v.co.z, zs, scale))
    obj.data.update()
    after = max(half([v.co for v in verts], zs[i]) for i in shelf)
    return before, after, max(half(face, zs[i]) for i in shelf)


def pieces_clash(a, b):
    """Vertices of either piece inside the other, or nearer it than HEAD_CLEAR."""
    def bvh(o):
        return BVHTree.FromPolygons([v.co for v in o.data.vertices], [p.vertices[:] for p in o.data.polygons])
    n = 0
    for one, other in ((a, b), (b, a)):
        tree = bvh(other)
        n += sum(1 for v in one.data.vertices
                 if tree.find_nearest(v.co)[3] < HEAD_CLEAR or inside(tree, v.co))
    return n


def first_contact(piece_bvh, points, offset, start, stop):
    """Moves a piece (its BVH, at `offset(t)`) from t = `start` towards `stop` and returns the
    last t at which every point is still HEAD_CLEAR away from its surface. Steps of 4 mm, then
    0.5 mm, are under twice HEAD_CLEAR, so no point can cross a surface between two clear steps,
    however thin the shell (10 mm steps let the skull pass through the helmet's crown). The
    distance is unsigned: Tripo's normals are not reliable inside the helmet, and a signed test
    stopped it 25 mm above the skull."""
    def clear(t):
        off = offset(t)
        return all(piece_bvh.find_nearest(p - off)[3] >= HEAD_CLEAR for p in points)
    sign = 1 if stop > start else -1
    t = start
    for step in (0.004, 0.0005):
        while (stop - t) * sign > 0 and clear(t + sign * step):
            t += sign * step
    if not clear(start) or (stop - t) * sign <= 0.0015:
        sys.exit(f"fit_pieces: no contact between {start} and {stop}")
    return t


# --- Checks ------------------------------------------------------------------------------------


def posed_body(body, depsgraph):
    ev = body.evaluated_get(depsgraph)
    me = ev.to_mesh()
    co = [body.matrix_world @ v.co for v in me.vertices]
    polys = [p.vertices[:] for p in me.polygons]
    ev.to_mesh_clear()
    return co, polys


def check_clips(arm, body, region, tunic_parts, head_parts, head_bone="Head", body_in=True, face=None):
    """Every clip, every other frame (idle every 20th): see the module doc. Logs, per kind of
    contact ("Tunic in thighs", "hands in Beard" ...), its most vertices in one frame and its
    deepest one, over all clips and over STILL_CLIPS; returns the deepest in STILL_CLIPS.
    `body_in=False` skips the body-in-head-piece test, which needs closed head pieces (an open
    shell, such as hair, counts the head under it as inside). `tunic_parts` are skinned pieces
    over the body; `head_parts` pieces on the head, rigid on `head_bone` or skinned to follow the
    face (face_rig.follow_face). With `face` (the base's face JSON, face_rig.load), each
    of its poses at full (the expressions, blink, the jaw at its widest with the talk corners)
    is checked too, on the bind pose, and counts with STILL_CLIPS: the face is on screen
    whatever the clip."""
    worst = {}  # (kind, "all" | "still") -> [most vertices, clip, frame, deepest, clip, frame]
    arm.data.pose_position = "POSE"
    rest_head = arm.data.bones[head_bone].matrix_local
    aw = arm.matrix_world

    def note(found, clip, frame):
        for key, depths in found.items():
            for scope in ("all", "still") if clip in STILL_CLIPS or clip.startswith("face ") else ("all",):
                w = worst.setdefault((key, scope), [0, "", 0, 0.0, "", 0])
                if len(depths) > w[0]:
                    w[0:3] = [len(depths), clip, frame]
                if max(depths) > w[3]:
                    w[3:6] = [max(depths), clip, frame]

    def frames():
        """(clip, frame) for each pose checked, the armature posed."""
        for action in bpy.data.actions:
            clip = action.name.split(".")[0]
            if clip not in ("idle", "walk", "dig", "climb_up", "climb_down", "ramp_up", "ramp_down", "run"):
                continue
            arm.animation_data.action = action
            if getattr(action, "slots", None):
                arm.animation_data.action_slot = action.slots[0]
            f0, f1 = map(round, action.frame_range)
            step = 2 if clip != "idle" else 20
            for f in range(f0, f1 + 1, step):
                bpy.context.scene.frame_set(f)
                yield clip, f - f0
            log(f"{clip}: checked frames {f0}-{f1} every {step}")
        if face is None:
            return
        arm.animation_data.action = None
        for pb in arm.pose.bones:
            pb.matrix_basis = Matrix()
        for name in (*face["expressions"], "blink", "talk"):
            amounts = {"talk_jaw": 1.0, "talk_corners": 1.0} if name == "talk" else {name: 1.0}
            face_rig.apply_pose(arm, face, amounts)
            yield f"face {name}", 0
        face_rig.apply_pose(arm, face, {})
        log(f"face: checked {len(face['expressions']) + 2} poses")

    for clip, frame in frames():
        dg = bpy.context.evaluated_depsgraph_get()
        co, polys = posed_body(body, dg)
        bvh_all = BVHTree.FromPolygons(co, polys)
        found = {}

        for part in tunic_parts:  # only uncovered regions count: the covered ones are hidden
            ev = part.evaluated_get(dg)
            for v in ev.to_mesh().vertices:
                p = part.matrix_world @ v.co
                loc, normal, fi, dist = bvh_all.find_nearest(p)
                where = region[polys[fi][0]]
                if where not in COVERS and dist > 0.002 and inside(bvh_all, p):
                    found.setdefault(f"{part.name} in {where}", []).append(dist)
            ev.to_mesh_clear()
        # Rest (world) to posed (world), carried by the head bone.
        pose = aw @ arm.pose.bones[head_bone].matrix @ rest_head.inverted() @ aw.inverted()
        for part in head_parts:
            if part.parent_type == "BONE":
                pts = [pose @ v.co for v in part.data.vertices]
            else:  # skinned to follow the face (face_rig.follow_face)
                ev = part.evaluated_get(dg)
                pts = [part.matrix_world @ v.co for v in ev.to_mesh().vertices]
                ev.to_mesh_clear()
            bvh_p = BVHTree.FromPolygons(pts, [p.vertices[:] for p in part.data.polygons])
            for p in pts:
                loc, normal, fi, dist = bvh_all.find_nearest(p)
                if dist > 0.002 and inside(bvh_all, p):
                    found.setdefault(f"{part.name} in {region[polys[fi][0]]}", []).append(dist)
            centre = sum(pts, Vector()) / len(pts)
            for i, p in enumerate(co if body_in else ()):
                if (p - centre).length < 0.4:
                    d = bvh_p.find_nearest(p)[3]
                    if d > 0.002 and inside(bvh_p, p):
                        found.setdefault(f"{region[i]} in {part.name}", []).append(d)
        note(found, clip, frame)
    arm.data.pose_position = "REST"
    bpy.context.view_layer.update()
    still = " and ".join(STILL_CLIPS) + (", and the face poses" if face else "")
    for scope, title in (("all", "every clip" + (" and face pose" if face else "")), ("still", still)):
        log(f"contacts, {title}:")
        rows = sorted(((k, w) for (k, sc), w in worst.items() if sc == scope), key=lambda e: -e[1][3])
        for key, (n, c, f, d, dc, df) in rows:
            log(f"  {key}: up to {n} vertices ({c} frame {f}), {d * 1000:.0f} mm deep ({dc} frame {df})")
        if not rows:
            log("  none")
    return max((w[3] for (k, sc), w in worst.items() if sc == "still"), default=0.0)


def main():
    args = sys.argv[sys.argv.index("--") + 1:] if "--" in sys.argv else []
    arm, body, region = load_base()
    tunic = fit_tunic(body)
    belt, buckle = build_belt(tunic)
    helmet = fit_helmet(body, region)
    beard = fit_beard(body, region)
    clash = pieces_clash(helmet, beard)
    if clash:
        sys.exit(f"fit_pieces: FAILED: helmet and beard go into each other ({clash} vertices)")
    log("helmet and beard: apart (the beard moves with the face only below the brows, far under the brim)")
    skin_to(tunic, body, arm, SKIRT_TOP)
    for o in (belt, buckle):  # they move with the tunic under them
        skin_to(o, tunic, arm)
    out = os.path.join(PIECES, "tunic-a/fitted")
    os.makedirs(out, exist_ok=True)
    export_static([body, tunic, belt, buckle], os.path.join(out, "body_tunic_belt.glb"))
    attach(helmet, arm, "Head")
    face_rig.follow_face(beard, body, arm, face_rig.BEARD_BONES)
    os.makedirs(os.path.dirname(PREVIEW), exist_ok=True)
    bpy.ops.wm.save_as_mainfile(filepath=PREVIEW, copy=True)
    log("wrote", os.path.relpath(PREVIEW, ROOT))
    face = face_rig.load(FACE_JSON)
    worn = [] if "--beard" in args else [tunic, belt, buckle]  # written alone, the beard is checked alone
    if check_clips(arm, body, region, worn, [helmet, beard], face=face) > MAX_STILL_DEPTH:
        sys.exit("fit_pieces: FAILED: pieces go through the body (see above)")
    log("checks OK")
    if "--finish" in args:
        finish(arm, body, tunic, belt, buckle, helmet, beard)
    elif "--beard" in args:
        finish_beard(arm, beard)


def export_static(objs, path):
    """The objects as static meshes in the bind pose (no skeleton), for `tripo model texture`."""
    copies = []
    for o in objs:
        c = o.copy()
        c.data = o.data.copy()
        c.parent = None
        c.modifiers.clear()
        c.vertex_groups.clear()
        bpy.context.scene.collection.objects.link(c)
        copies.append(c)
    for c in copies:
        c.select_set(True)
    for o in bpy.context.scene.objects:
        o.select_set(o in copies)
    bpy.ops.export_scene.gltf(filepath=path, export_format="GLB", use_selection=True,
                              export_animations=False, export_skins=False, export_yup=True,
                              export_apply=False, export_materials="EXPORT")
    for c in copies:
        bpy.data.objects.remove(c)
    log("wrote", os.path.relpath(path, ROOT))


# --- Catalogue ---------------------------------------------------------------------------------


def finish(arm, body, tunic, belt, buckle, helmet, beard):
    """Writes the three pieces into godot/models/parts/ (docs/creator.md, Catalogue contract)."""
    retextured = retexture_images([tunic, belt, buckle])
    for o in (tunic, belt, buckle):
        use_texture(o, retextured[o.name])
    # One mesh, a surface per material: the creator tints a skinned piece mesh by mesh, each
    # needing every zone of the piece.
    for o in bpy.context.scene.objects:
        o.select_set(o in (tunic, belt, buckle))
    bpy.context.view_layer.objects.active = tunic
    bpy.ops.object.join()
    export_glb([arm, tunic], os.path.join(PARTS, "top/tunic_a.glb"), skins=True)
    write_sidecar("top/tunic_a.json", {
        "name": "Belted tunic", "slot": "top", "mode": "skinned", "bases": ["male_v3"],
        "colours": [
            {"id": "cloth", "label": "Tunic", "material": "tunic", "palette": "cloth"},
            {"id": "belt", "label": "Belt", "material": "belt", "palette": "leather"},
            {"id": "buckle", "label": "Buckle", "material": "buckle", "palette": "metal"},
        ],
        "covers": list(COVERS),
    })
    scale = json.load(open(CLIPS_JSON))["height_m"] / model_height(body)
    joint = arm.data.bones["Head"].head_local
    front = max(v.co.x for v in helmet.data.vertices)
    above = min(v.co.z for v in helmet.data.vertices) + LAMP_ABOVE
    lamp = lambda f: f.center.x > front - LAMP_DEPTH and f.center.z > above and abs(f.center.y) < LAMP_HALF_WIDTH
    paint = lambda hue, sat, val: (sat > 0.3) & (val > 0.15)  # not the lamp's glass or the slots
    write_rigid(helmet, "headwear/helmet_b", scale, joint, mask={
        "r": (lambda f: not lamp(f), paint),
        "g": (lamp, paint),
    })
    write_sidecar("headwear/helmet_b.json", {
        "name": "Hard hat with lamp", "slot": "headwear", "mode": "rigid", "bone": "Head",
        "bases": ["male_v3"], "mask": "helmet_b_mask.png",
        "colours": [
            {"id": "shell", "label": "Hat", "channel": "r", "palette": "workwear"},
            {"id": "lamp", "label": "Lamp", "channel": "g", "palette": "metal"},
        ],
        "covers": ["hair_top", "hair_sides"],  # docs/creator.md, Head layers: hair below the brim shows
    })
    finish_beard(arm, beard)


def finish_beard(arm, beard):
    lips = set(beard["lips"])
    write_skinned(arm, beard, "beard/beard_b", mask={"r": (lambda f: f.index not in lips, None)})
    write_sidecar("beard/beard_b.json", {
        "name": "Square beard", "slot": "beard", "mode": "skinned",
        "bases": ["male_v3"], "mask": "beard_b_mask.png",
        "colours": [{"id": "hair", "label": "Beard", "channel": "r", "shared": "beard"}],
    })


def model_height(body):
    zs = [v.co.z for v in body.data.vertices]
    return max(zs) - min(zs)


def retexture_images(objs):
    """The retexture pass's image for each of `objs`, its islands grown BLEED texels into the
    black gutters Tripo leaves. Tripo kept our triangles and UVs (normalising only the
    positions, which are not used): checked here, the UVs of every triangle's corners."""
    before = set(bpy.data.objects)
    bpy.ops.import_scene.gltf(filepath=RETEXTURE)
    new = [o for o in bpy.data.objects if o not in before]
    out = {}
    for o in objs:
        # Our export named the copies "Tunic.001" ...; Tripo's GLB calls them "Tunic_001".
        src = next((n for n in new if n.type == "MESH" and re.split(r"[._]", n.name)[0] == o.name), None)
        if src is None:
            sys.exit(f"fit_pieces: no {o.name} in {os.path.relpath(RETEXTURE, ROOT)}")
        if uv_corners(o) != uv_corners(src):
            sys.exit(f"fit_pieces: {o.name}: the retexture's faces or UVs differ from ours")
        node = next(n for n in src.data.materials[0].node_tree.nodes if n.type == "TEX_IMAGE")
        img = node.image
        w, h = img.size
        px = np.array(img.pixels[:], dtype=np.float32).reshape(h, w, 4)
        if w != h:
            sys.exit(f"fit_pieces: {o.name}: texture {w}x{h} is not square")
        covered = uv_coverage(o, w)
        px[..., :3] = grow(px[..., :3], covered, BLEED)
        bled = bpy.data.images.new(f"{o.name.lower()}_a", w, h, alpha=False)
        bled.pixels = px.ravel()
        bled.pack()
        out[o.name] = bled
        log(f"{o.name}: retextured {w}x{h}, {covered.mean() * 100:.0f} % of it in islands, grown {BLEED} texels")
    for n in new:
        bpy.data.objects.remove(n)
    return out


def uv_corners(obj):
    """Each triangle's corner UVs (to 1e-4), sorted: Tripo reorders them (and the GLB it gets
    holds triangles)."""
    me = obj.data
    me.calc_loop_triangles()
    uv = me.uv_layers.active.data
    return sorted(tuple(sorted(tuple(round(c, 4) for c in uv[i].uv) for i in t.loops))
                  for t in me.loop_triangles)


def uv_coverage(obj, size, keep=None):
    """Texels of a size x size grid inside `obj`'s UV triangles (of the faces `keep` accepts)."""
    me = obj.data
    me.calc_loop_triangles()
    uv = me.uv_layers.active.data
    out = np.zeros((size, size), dtype=bool)
    for tri in me.loop_triangles:
        if keep and not keep(me.polygons[tri.polygon_index]):
            continue
        texels = triangle_texels([uv[i].uv[:] for i in tri.loops], size)
        if texels is not None:
            area, inside, _, _ = texels
            out[area] |= inside
    return out


def use_texture(obj, image):
    """`obj`'s one material, named as before (its colour zone), shows `image`."""
    m = obj.data.materials[0]
    nodes = m.node_tree.nodes
    bsdf = next(n for n in nodes if n.type == "BSDF_PRINCIPLED")
    tex = nodes.new("ShaderNodeTexImage")
    tex.image = image
    m.node_tree.links.new(tex.outputs["Color"], bsdf.inputs["Base Color"])
    bsdf.inputs["Roughness"].default_value = 0.85
    bsdf.inputs["Metallic"].default_value = 0.0


def write_rigid(obj, stem, scale, joint, mask, image_format="AUTO"):
    """`obj` (in the base's bind pose, model units) as a rigid piece about `joint`: turned so the
    model's forward (+X) becomes -Y (Godot's +Z after the glTF export) and scaled to metres
    (docs/creator.md, Catalogue contract; as build_creator_placeholders.py), its one material named after
    the piece, and its mask (write_mask)."""
    c = obj.copy()
    c.data = obj.data.copy()
    c.parent = None
    c.matrix_world = Matrix()
    bpy.context.scene.collection.objects.link(c)
    c.data.transform(Matrix.Rotation(-math.pi / 2, 4, "Z") @ Matrix.Scale(scale, 4) @ Matrix.Translation(-joint))
    name = os.path.basename(stem)
    c.name = c.data.name = c.data.materials[0].name = name
    write_mask(obj, stem, mask)
    export_glb([c], os.path.join(PARTS, f"{stem}.glb"), skins=False, image_format=image_format)
    bpy.data.objects.remove(c)


def write_skinned(arm, obj, stem, mask, image_format="AUTO"):
    """`obj` skinned to `arm` (docs/creator.md, Catalogue contract: the base's armature, model units, at
    the origin), its one material named after the piece, and its mask (write_mask)."""
    name = os.path.basename(stem)
    obj.name = obj.data.name = obj.data.materials[0].name = name
    write_mask(obj, stem, mask)
    export_glb([arm, obj], os.path.join(PARTS, f"{stem}.glb"), skins=True, image_format=image_format)


def write_mask(obj, stem, mask):
    """`mask`: channel -> (face test on `obj`'s faces, test on its texture's (hue, saturation,
    value) arrays or None), written as <stem>_mask.png in the texture's UV space."""
    name = os.path.basename(stem)
    image = next(n for n in obj.data.materials[0].node_tree.nodes if n.type == "TEX_IMAGE").image
    w, h = image.size
    px = np.array(image.pixels[:], dtype=np.float32).reshape(h, w, 4)[..., :3]
    pick = ((np.arange(MASK_SIZE) + 0.5) * h / MASK_SIZE).astype(int)  # nearest texel
    hue, sat, val = hsv(px[np.ix_(pick, pick)])
    rgb = np.zeros((MASK_SIZE, MASK_SIZE, 3), dtype=np.float32)
    for ch, (face_test, texel_test) in mask.items():
        on = uv_coverage(obj, MASK_SIZE, keep=face_test)
        if texel_test:
            on &= texel_test(hue, sat, val)
        rgb[..., "rgb".index(ch)] = on
        log(f"{name}: mask {ch} on {on.mean() * 100:.1f} % of the texels")
    rgb = grow(rgb, uv_coverage(obj, MASK_SIZE), 4)  # past the islands' edges, for filtering
    os.makedirs(os.path.dirname(os.path.join(PARTS, stem)), exist_ok=True)
    save_png(os.path.join(PARTS, f"{stem}_mask.png"), rgb)


def export_glb(objs, path, skins, image_format="AUTO"):
    """As build_creator_placeholders.export: no animations, rest-pose armature, 4 influences.
    `image_format`: the glTF exporter's (AUTO keeps a JPEG a JPEG; an edited, packed image goes
    out as PNG unless this says JPEG)."""
    for o in bpy.context.scene.objects:
        o.select_set(o in objs)
    bpy.context.view_layer.objects.active = objs[0]
    os.makedirs(os.path.dirname(path), exist_ok=True)
    bpy.ops.export_scene.gltf(
        filepath=path, export_format="GLB", use_selection=True, export_animations=False,
        export_skins=skins, export_def_bones=False, export_rest_position_armature=True,
        export_reset_pose_bones=True, export_influence_nb=4, export_materials="EXPORT",
        export_yup=True, export_apply=False, export_cameras=False, export_lights=False,
        export_extras=False, export_image_format=image_format)
    log("wrote", os.path.relpath(path, ROOT))


def write_sidecar(rel, fields):
    path = os.path.join(PARTS, rel)
    with open(path, "w") as f:
        json.dump({"format": 1, **fields}, f, indent=2)
        f.write("\n")
    log("wrote", os.path.relpath(path, ROOT))


if __name__ == "__main__":
    main()
