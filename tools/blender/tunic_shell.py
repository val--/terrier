"""Builds tunic A (sleeveless, belted, mid-thigh, side slits) as a shell over the male_v3 body,
for the Tripo retexture test (assets/concept/dwarf-variants/TRIPO-MODULARITE.md, path 1).
Headless:

    blender -b --factory-startup -P tools/blender/tunic_shell.py

Reads male_v3's rigged source (left untouched) and writes, in assets/characters/pieces/tunic-a/:
- body_plus_tunic.glb: the body and the tunic as two static meshes in the bind pose (A-pose), no
  skeleton, each with its own UVs and material: the input of `tripo model texture`;
- tunic_skinned.glb: the armature, the body and the tunic, the tunic weighted from the body
  (Data Transfer, nearest face, at most 4 bones per vertex), for the creator later.

The shell is the body's own surface between the neck and the top of the legs, without the arms
(so the armholes follow the shoulders), pushed out along the normals; below it, a skirt carried
down to mid-thigh, wide enough to clear the legs, open at the sides (slits); a band at the waist
stands out a little further (the belt, which the texture paints).
"""

import math
import os

import bmesh
import bpy
from mathutils import Vector
from mathutils.bvhtree import BVHTree

ROOT = os.path.normpath(os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", ".."))
SOURCE = os.path.join(ROOT, "assets/characters/dwarf-male-v3/source/04-retarget/model.glb")
OUT = os.path.join(ROOT, "assets/characters/pieces/tunic-a")

# Model units (male_v3 is 0.951 tall, the crotch at 0.230, the knees at 0.173).
NECK_Z = 0.655  # the neckline: body faces above it are left out
LEGS_Z = 0.245  # the body's surface stops here, just above the crotch; the skirt starts here
HEM_Z = 0.175  # the hem, at mid-thigh in the guide image (just above the knees here)
OFFSET = 0.007  # the shell stands this far out of the skin
THICKNESS = 0.004  # cloth thickness (inwards from the shell)
BELT_Z, BELT_HALF, BELT_OUT = 0.36, 0.013, 0.005  # the belt band, its half height, its extra
SMOOTH_PASSES = 12  # smoothing passes over the shell, each followed by a push out of the skin
SKIRT_RINGS = 4
SKIRT_SIDES = 48  # vertices round each skirt ring  # rings below the body's surface
SKIRT_CLEAR = 0.012  # skirt radius beyond the legs' outermost point in its direction
SKIRT_FLARE = 0.08  # the hem is this much wider than the top of the skirt, at least
SLIT_HALF_DEG = 9.0  # each side slit's half width, about the hips' centre
SLIT_UP = 0.5  # the slits run up this share of the skirt's height
LEFT_OUT = ("Upperarm", "Forearm", "Hand", "Thumb", "Index", "Mid", "Ring", "Pinky",
            "Head", "NeckTwist")


def log(*parts):
    print("tunic_shell:", *parts, flush=True)


def dominant(mesh):
    names = {g.index: g.name for g in mesh.vertex_groups}
    out = {}
    for v in mesh.data.vertices:
        g = max(v.groups, key=lambda e: e.weight, default=None)
        out[v.index] = names[g.group] if g else ""
    return out


def build_shell(body):
    dom = dominant(body)
    me = body.data.copy()
    me.name = "Tunic"
    bm = bmesh.new()
    bm.from_mesh(me)
    bm.verts.ensure_lookup_table()
    out_layer = bm.verts.layers.int.new("left_out")
    for v in bm.verts:
        v[out_layer] = int(any(k in dom[v.index] for k in LEFT_OUT))
    # The glTF import splits the surface at every UV seam: weld it back into one surface.
    bmesh.ops.remove_doubles(bm, verts=bm.verts, dist=1e-5)
    # Torso: cut straight at the neckline and the top of the legs, then drop the arms and head.
    for z, keep_above in ((NECK_Z, False), (LEGS_Z, True)):
        geom = bm.verts[:] + bm.edges[:] + bm.faces[:]
        bmesh.ops.bisect_plane(bm, geom=geom, plane_co=(0, 0, z), plane_no=(0, 0, 1),
                               clear_inner=keep_above, clear_outer=not keep_above)
    bmesh.ops.delete(bm, geom=[f for f in bm.faces if any(v[out_layer] for v in f.verts)],
                     context="FACES")
    pieces = _pieces(bm)
    bmesh.ops.delete(bm, geom=[f for p in pieces[:-1] for f in p], context="FACES")
    bmesh.ops.delete(bm, geom=[v for v in bm.verts if not v.link_faces], context="VERTS")
    # Out along the normals, then smoothed (no bulge of the briefs, no jagged armholes) and kept
    # OFFSET clear of the skin.
    bvh = BVHTree.FromPolygons([v.co for v in body.data.vertices],
                               [p.vertices[:] for p in body.data.polygons])
    bm.normal_update()
    for v in bm.verts:
        v.co += v.normal * OFFSET
    inner = [v for v in bm.verts if not v.is_boundary]
    edge = [v for v in bm.verts if v.is_boundary and v.co.z > LEGS_Z + 1e-4]
    for _ in range(SMOOTH_PASSES):
        bmesh.ops.smooth_vert(bm, verts=inner, factor=0.5, use_axis_x=True, use_axis_y=True,
                              use_axis_z=True)
        _smooth_rims(edge)
        for v in bm.verts:
            loc, normal, _, _ = bvh.find_nearest(v.co)
            if loc is not None and (v.co - loc).dot(normal) < OFFSET:
                v.co = loc + normal * OFFSET
    bm.normal_update()
    for v in bm.verts:
        if abs(v.co.z - BELT_Z) < BELT_HALF:
            v.co += Vector((v.normal.x, v.normal.y, 0)).normalized() * BELT_OUT
    # The skirt hangs from the bottom boundary (the cut at LEGS_Z).
    loops = _loops([e for e in bm.edges if e.is_boundary])
    bottom = min(loops, key=lambda lp: sum(v.co.z for v in lp) / len(lp))
    _skirt(bm, bottom, body, dom)
    bm.to_mesh(me)
    bm.free()
    tunic = bpy.data.objects.new("Tunic", me)
    bpy.context.scene.collection.objects.link(tunic)
    tunic.vertex_groups.clear()
    log(f"shell: {len(me.vertices)} vertices, {len(me.polygons)} faces, {len(pieces) - 1} stray "
        f"pieces dropped, {len(loops)} openings")
    return tunic


def _pieces(bm):
    """Face sets of the connected pieces, smallest first."""
    seen, pieces = set(), []
    for f in bm.faces:
        if f in seen:
            continue
        stack, piece = [f], []
        seen.add(f)
        while stack:
            g = stack.pop()
            piece.append(g)
            for e in g.edges:
                for h in e.link_faces:
                    if h not in seen:
                        seen.add(h)
                        stack.append(h)
        pieces.append(piece)
    return sorted(pieces, key=len)


def _smooth_rims(verts):
    """One pass of smoothing along the open edges (neckline, armholes): each rim vertex moves
    half way to the middle of its two rim neighbours."""
    new = {}
    for v in verts:
        nb = [e.other_vert(v) for e in v.link_edges if e.is_boundary]
        if len(nb) == 2:
            new[v] = v.co.lerp((nb[0].co + nb[1].co) / 2, 0.5)
    for v, co in new.items():
        v.co = co


def _loops(edges):
    """Boundary edges grouped into ordered vertex loops."""
    nxt = {}
    for e in edges:
        a, b = e.verts
        nxt.setdefault(a, []).append(b)
        nxt.setdefault(b, []).append(a)
    loops, used = [], set()
    for start in nxt:
        if start in used:
            continue
        loop, prev, cur = [start], None, start
        used.add(start)
        while True:
            options = [v for v in nxt[cur] if v is not prev and v not in used]
            if not options:
                break
            prev, cur = cur, options[0]
            used.add(cur)
            loop.append(cur)
        loops.append(loop)
    return loops


def _skirt(bm, loop, body, dom):
    centre = sum((v.co for v in loop), Vector()) / len(loop)
    legs = [body.data.vertices[i].co for i, n in dom.items()
            if ("Thigh" in n or "Calf" in n or n == "Pelvis") and HEM_Z - 0.01 < body.data.vertices[i].co.z < LEGS_Z + 0.01]

    def angle(p):
        return math.atan2(p.y - centre.y, p.x - centre.x)

    def need(a):
        r = 0.0
        for p in legs:
            d = (angle(p) - a + math.pi) % (2 * math.pi) - math.pi
            if abs(d) < math.radians(12):
                r = max(r, math.hypot(p.x - centre.x, p.y - centre.y))
        return r + OFFSET + SKIRT_CLEAR

    # Regular rings (SKIRT_SIDES around) from just under the cut down to the hem, bridged to the
    # cut's own uneven loop. Radius per direction: at the top the loop's (its farthest vertex
    # near that direction), at the hem that flared and clear of the legs, smoothed round so the
    # skirt hangs in an even curve.
    angles = [2 * math.pi * i / SKIRT_SIDES - math.pi for i in range(SKIRT_SIDES)]

    def top_radius(a):
        near = [math.hypot(v.co.x - centre.x, v.co.y - centre.y) for v in loop
                if abs((angle(v.co) - a + math.pi) % (2 * math.pi) - math.pi) < math.pi / SKIRT_SIDES * 1.5]
        return max(near) if near else None

    tops = [top_radius(a) for a in angles]
    for i, r in enumerate(tops):  # a direction with no loop vertex: its neighbours' mean
        if r is None:
            tops[i] = next(tops[(i + k) % SKIRT_SIDES] for k in range(1, SKIRT_SIDES) if tops[(i + k) % SKIRT_SIDES])
    needs = [need(a) for a in angles]
    hem = [max(r * (1 + SKIRT_FLARE), n) for r, n in zip(tops, needs)]
    n = SKIRT_SIDES
    for _ in range(10):
        tops = [(tops[i - 1] + 2 * tops[i] + tops[(i + 1) % n]) / 4 for i in range(n)]
        hem = [max(needs[i], (hem[i - 1] + 2 * hem[i] + hem[(i + 1) % n]) / 4) for i in range(n)]
    rings = []
    for k in range(SKIRT_RINGS + 1):
        t = k / SKIRT_RINGS
        z = LEGS_Z - 0.004 + (HEM_Z - LEGS_Z + 0.004) * t
        ring = []
        for a, r0, r1 in zip(angles, tops, hem):
            r = r0 + (r1 - r0) * math.sin(t * math.pi / 2)
            ring.append(bm.verts.new((centre.x + r * math.cos(a), centre.y + r * math.sin(a), z)))
        rings.append(ring)
    top_edges = [bm.edges.new((rings[0][i], rings[0][(i + 1) % n])) for i in range(n)]
    loop_edges = [e for e in bm.edges if e.is_boundary and all(v in set(loop) for v in e.verts)]
    bmesh.ops.bridge_loops(bm, edges=loop_edges + top_edges)
    slit_top = LEGS_Z + (HEM_Z - LEGS_Z) * (1 - SLIT_UP)
    made = 0
    for upper, lower in zip(rings, rings[1:]):
        for i in range(n):
            j = (i + 1) % n
            quad = (upper[i], upper[j], lower[j], lower[i])
            mid = sum((v.co for v in quad), Vector()) / 4
            side = abs(abs(math.degrees(angle(mid))) - 90.0)
            if side < SLIT_HALF_DEG and mid.z < slit_top:
                continue  # side slit
            bm.faces.new(quad)
            made += 1
    bm.normal_update()
    # Face the skirt outwards like the shell above it.
    out = [f for f in bm.faces if f.verts[0] in set(v for r in rings for v in r)]
    inward = sum(1 for f in out if f.normal.dot(f.calc_center_median() - Vector((centre.x, centre.y, f.calc_center_median().z))) < 0)
    if inward > len(out) / 2:
        bmesh.ops.reverse_faces(bm, faces=out)
    log(f"skirt: {made} faces from z {LEGS_Z} to {HEM_Z}, slits {2 * SLIT_HALF_DEG:.0f} deg wide")


def finish(tunic, body, arm):
    bpy.context.view_layer.objects.active = tunic
    for o in bpy.context.scene.objects:
        o.select_set(o is tunic)
    solid = tunic.modifiers.new("cloth", "SOLIDIFY")
    solid.thickness = THICKNESS
    solid.offset = -1.0
    solid.use_rim = True
    bpy.ops.object.modifier_apply(modifier=solid.name)
    bpy.ops.object.mode_set(mode="EDIT")
    bpy.ops.mesh.select_all(action="SELECT")
    bpy.ops.uv.smart_project(angle_limit=math.radians(66), island_margin=0.01)
    bpy.ops.object.mode_set(mode="OBJECT")
    for p in tunic.data.polygons:
        p.use_smooth = True
    mat = bpy.data.materials.new("tunic")
    mat.diffuse_color = (0.55, 0.25, 0.25, 1.0)
    tunic.data.materials.clear()
    tunic.data.materials.append(mat)
    # Weights from the body.
    for g in body.vertex_groups:
        tunic.vertex_groups.new(name=g.name)
    dt = tunic.modifiers.new("weights", "DATA_TRANSFER")
    dt.object = body
    dt.use_vert_data = True
    dt.data_types_verts = {"VGROUP_WEIGHTS"}
    dt.vert_mapping = "POLYINTERP_NEAREST"
    dt.layers_vgroup_select_src = "ALL"
    dt.layers_vgroup_select_dst = "NAME"
    bpy.ops.object.modifier_apply(modifier=dt.name)
    bpy.ops.object.vertex_group_limit_total(limit=4)
    bpy.ops.object.vertex_group_normalize_all(lock_active=False)
    tunic.parent = arm
    mod = tunic.modifiers.new("Armature", "ARMATURE")
    mod.object = arm
    log(f"tunic: {len(tunic.data.vertices)} vertices, {len(tunic.data.polygons)} faces after "
        f"solidify, weighted from the body")


def export(objs, path, skins):
    for o in bpy.context.scene.objects:
        o.select_set(o in objs)
    bpy.ops.export_scene.gltf(
        filepath=path, export_format="GLB", use_selection=True, export_animations=False,
        export_skins=skins, export_yup=True, export_apply=False, export_cameras=False,
        export_lights=False, export_extras=False, export_materials="EXPORT")
    log("wrote", os.path.relpath(path, ROOT))


def main():
    bpy.ops.wm.read_factory_settings(use_empty=True)
    bpy.ops.import_scene.gltf(filepath=SOURCE, disable_bone_shape=True)
    arm = next(o for o in bpy.data.objects if o.type == "ARMATURE")
    body = next(o for o in bpy.data.objects if o.type == "MESH")
    body.name = "Body"
    for a in list(bpy.data.actions):
        bpy.data.actions.remove(a)
    arm.animation_data_clear()
    arm.data.pose_position = "REST"
    tunic = build_shell(body)
    finish(tunic, body, arm)
    os.makedirs(OUT, exist_ok=True)
    export([arm, body, tunic], os.path.join(OUT, "tunic_skinned.glb"), True)
    # Static copy for Tripo: both meshes in the bind pose, no skeleton.
    statics = []
    for o in (body, tunic):
        c = o.copy()
        c.data = o.data.copy()
        c.parent = None
        c.modifiers.clear()
        c.vertex_groups.clear()
        c.name = o.name
        bpy.context.scene.collection.objects.link(c)
        statics.append(c)
    for o in (arm, body, tunic):
        bpy.data.objects.remove(o)
    for c, name in zip(statics, ("Body", "Tunic")):
        c.name = name
    export(statics, os.path.join(OUT, "body_plus_tunic.glb"), False)


if __name__ == "__main__":
    main()
