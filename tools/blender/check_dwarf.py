"""Checks a built dwarf base against Tripo's source GLB, headless (bases in dwarf_bases.py; without
`--base`, the game's miner, godot/models/dwarf.glb):

    blender -b --factory-startup -P tools/blender/check_dwarf.py
    blender -b --factory-startup -P tools/blender/check_dwarf.py -- --base male_v3

- mesh, UVs, skin weights and texture are the source's (the face rig's weights counted as Head);
- `idle` keeps every joint where the source puts it, at every frame, except the
  right forearm and its children when the build corrected them (only on a base whose right-hand
  joints Tripo misplaced, see build_dwarf.fix_right_forearm) and the feet on a base with
  `floor_feet` (build_dwarf.floor_feet), whose `idle`, and the gaits, must then keep every foot
  vertex within MAX_FOOT_SINK of the floor;
- on a base with `idle_still`, idle's legs are the build's: the feet stay within MAX_SLIDE;
- the right hand mesh now mirrors the left one: printed per clip as the hands' distance out from
  the body and behind the chest, in the chest's frame (before and after);
- `dig` exists, loops (first and last frame equal) and matches godot/models/dwarf_clips.json;
- the pickaxe does not go into the body: per dig frame, the pickaxe vertices inside the skinned
  mesh (the handle where the fist holds it excepted). Printed, and a failure above MAX_INSIDE;
- `climb_up` and `climb_down` match dwarf_clips.json (length, root path from (0, 0) to one block
  over and one up or down), start and end on the idle pose (so blends in and out are clean),
  keep each hand and foot still in the world (pose plus root path) over the spans the JSON says
  are planted, and stay out of the step they climb: per frame, the body vertices more than
  1 cm inside the ground, printed, and a failure above MAX_IN_GROUND;
- on a base with `ladder` (dwarf_bases.py; on any other the GLB and JSON must have none),
  `ladder` matches dwarf_clips.json, loops, keeps each fist and foot still in the world over its
  planted spans while carried up `loop_rise_m` a loop, puts each planted sole on a rung's top,
  and keeps the body out of the game's ladder and its wall (`check_ladder`);
- on a base with `carry`, the haulers' poses keep the item out of the body and the forearms and
  hands out of the rest of it, and the item CARRY_CLEAR from the head, helmet and beard
  (`check_carries`);
- on a base that holds the handle in its open palm (dwarf_bases.py `grip` "palm"): through `dig`
  the hands' fingers wrap the handle and the thumbs close over it (`check_dig_grip`; both hands on a
  base with `dig`);
- on a base with `eat` and `sleep`: he sits on the floor, both hands on his loaf, and sleeps
  curled up (`check_rests`);
- on a base whose fingers curl (`finger_curl`): while `climb_up` holds the ledge every
  fingertip rests on its top, near its edge.
- on a base with a face rig (dwarf_bases.py `face`), `check_face`: its bones on Head and the
  base's own unchanged; at most 4 weights a vertex, no side's face bone on the other side, the
  chin on the jaw and the upper lip off it; no pose of face.json folds a triangle over; the jaw
  opens the mouth; the blink hides the eyeballs from the front (and the open eyes show them).
Exits with code 1 on the first failed check.
"""

import json
import math
import os
import sys

import bpy
from mathutils import Matrix, Vector
from mathutils.bvhtree import BVHTree

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import build_dwarf  # noqa: E402  (its settings for the same --base)
import face_rig  # noqa: E402

ROOT = os.path.normpath(os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", ".."))
BASE = build_dwarf.BASE
SOURCE = build_dwarf.SOURCE
BUILT = build_dwarf.OUT_GLB
CLIPS_JSON = build_dwarf.OUT_CLIPS
FPS = 30
MAX_INSIDE = 0  # pickaxe vertices allowed inside the body on any dig frame
GRIP = 0.07  # model units around the fist where the handle is meant to be inside the hand
MAX_SLIDE = 0.002  # model units a planted hand or foot may drift (2 mm)
MAX_POSE_GAP = 0.002  # model units between a climb's first or last frame and idle's first
DEBUG = bool(os.environ.get("CLIMB_DEBUG"))  # name the bones whose vertices go inside the step
MAX_IN_GROUND = 40  # body vertices more than 1 cm inside the step on any climb frame
MAX_IN_LADDER = 40  # body vertices more than 1 cm inside a rail, rung or the wall on a ladder frame
MAX_FOOT_SINK = 0.006  # model units a foot vertex may go under the floor, standing or walking (floor_feet)
# Model units from a curled finger's last joint to the handle's axis: 32 mm at most on male_v3's
# closed hand, 52 mm with the hand open as in idle.
MAX_GRIP_GAP = 0.04
# Degrees each curled finger turns round the handle seen down it (joints and tip): 94 to 113 on
# male_v3's wrapped grip, -58 to 301 on its earlier fist with the handle through the fingers;
# the thumb the other way, 96.
MIN_WRAP = 80
MIN_THUMB_WRAP = 45
LEDGE_TIP = (-0.02, 0.04)  # a fingertip holding the ledge: this far below / above its top
REST_GAP = 0.012  # model units: sat, his seat and heels from the floor
LOAF_APART = 0.22  # model units between his middle fingers' middles, a loaf in both hands
CURLED_UP = 115  # degrees: a sleeper's knee, 180 being a straight leg
CURLED = ("Index", "Mid", "Ring", "Pinky")
CARRY_DEPTH = 0.01  # model units a carried item or an arm may sink into the body (cloth, beard)
CARRY_FIST = 0.06  # model units round the holding fist where the item is meant to touch it
CARRY_CLEAR = 0.02  # metres (game size) a carried item keeps from the head, helmet and beard


def forearm_whole(weights):
    """`weights` (bone -> weight) with each side's forearm, its twist bones and hand as one."""
    out = {}
    for name, w in weights.items():
        key = name[:2] + "Forearm" if name[2:] in ("Forearm", "ForearmTwist01", "ForearmTwist02", "Hand") else name
        out[key] = out.get(key, 0.0) + w
    return out


def fail(msg):
    print("check_dwarf: FAILED:", msg, flush=True)
    sys.exit(1)


def load(path, tag):
    before = set(bpy.data.objects)
    actions_before = set(bpy.data.actions)
    bpy.ops.import_scene.gltf(filepath=path, disable_bone_shape=True)
    new = set(bpy.data.objects) - before
    arm = next(o for o in new if o.type == "ARMATURE")
    mesh = next(o for o in new if o.type == "MESH" and o.vertex_groups)
    actions = {a.name.split(".")[0]: a for a in set(bpy.data.actions) - actions_before}
    for o in new:
        o.name = f"{tag}_{o.name}"
    return arm, mesh, actions


def set_action(arm, action):
    arm.animation_data.action = action
    if getattr(action, "slots", None):
        arm.animation_data.action_slot = action.slots[0]


def below(arm, name):
    out = set()
    stack = [arm.data.bones[name]]
    while stack:
        b = stack.pop()
        out.add(b.name)
        stack.extend(b.children)
    return out


def hand_offsets(arm, mesh, hand_verts):
    """Per side: (out from the body's mid-plane, behind the chest) of the hand mesh centroid,
    in the chest bone's frame, metres."""
    dg = bpy.context.evaluated_depsgraph_get()
    ev = mesh.evaluated_get(dg)
    co = ev.data.vertices
    chest = arm.matrix_world @ arm.pose.bones["Spine02"].matrix
    inv = chest.inverted()
    # Chest frame axes in armature space at rest: find which local axis is "left" and "forward".
    out = {}
    for side, idx in hand_verts.items():
        c = sum((mesh.matrix_world @ co[i].co for i in idx), Vector()) / len(idx)
        local = inv @ c
        out[side] = local
    return out


def right_hand_misplaced(arm, mesh):
    """As build_dwarf.fix_right_forearm decides it, on the source rig."""
    bones = arm.data.bones
    zs = [v.co.z for v in mesh.data.vertices]
    off = (bones["R_Hand"].head_local - build_dwarf.mirror(bones["L_Hand"].head_local)).length
    return off / (max(zs) - min(zs)) > build_dwarf.MISPLACED_HAND


def main():
    print(f"check_dwarf: base {build_dwarf.BASE_ID}: {os.path.relpath(BUILT, ROOT)}", flush=True)
    bpy.ops.wm.read_factory_settings(use_empty=True)
    bpy.context.scene.render.fps = FPS
    src_arm, src_mesh, src_actions = load(SOURCE, "src")
    out_arm, out_mesh, out_actions = load(BUILT, "out")

    # Mesh, UVs, weights, texture.
    a, b = src_mesh.data, out_mesh.data
    if len(a.vertices) != len(b.vertices) or len(a.polygons) != len(b.polygons):
        fail(f"mesh size changed: {len(a.vertices)}/{len(a.polygons)} -> {len(b.vertices)}/{len(b.polygons)}")
    worst = max((va.co - vb.co).length for va, vb in zip(a.vertices, b.vertices))
    if worst > 1e-4:
        fail(f"rest vertices moved by up to {worst} m")
    names_a = {g.index: g.name for g in src_mesh.vertex_groups}
    names_b = {g.index: g.name for g in out_mesh.vertex_groups}
    wdiff, whole_jaw = 0.0, 0
    for va, vb in zip(a.vertices, b.vertices):
        if any(names_b[g.group] == "Jaw" and g.weight > 0.999 for g in vb.groups):
            whole_jaw += 1  # the chin and lower lip are wholly the jaw's (face_rig.weight_face)
            continue
        wa = {names_a[g.group]: g.weight for g in va.groups if g.weight > 0}
        wb = {}
        for g in vb.groups:  # the face rig's shares are the source's Head (check_face)
            if g.weight > 0:
                name = "Head" if names_b[g.group] in face_rig.FACE_BONES else names_b[g.group]
                wb[name] = wb.get(name, 0.0) + g.weight
        if BASE.get("forearm_twist"):  # shared along each forearm: the whole of it is kept
            wa, wb = forearm_whole(wa), forearm_whole(wb)
        for k in set(wa) | set(wb):
            wdiff = max(wdiff, abs(wa.get(k, 0) - wb.get(k, 0)))
    if wdiff > 1e-3:
        fail(f"skin weights changed by up to {wdiff}")
    uva, uvb = a.uv_layers[0].data, b.uv_layers[0].data
    uvdiff = max((x.uv - y.uv).length for x, y in zip(uva, uvb))
    if uvdiff > 1e-5:
        fail(f"UVs changed by up to {uvdiff}")
    ia = next(i for i in bpy.data.images if i.users and i.name.startswith("Color") and i.size[0])
    sizes = sorted({tuple(i.size) for i in bpy.data.images if i.size[0]})
    print(f"check_dwarf: mesh {len(b.vertices)} vertices, {len(b.polygons)} faces, rest and UVs identical, "
          f"weights within {wdiff:.1e}{f' ({whole_jaw} vertices wholly on the jaw left out)' if whole_jaw else ''}, "
          f"textures {sizes}")

    # Hand vertices from the source rest pose: the hand region on each side.
    hand_verts = {"L": [], "R": []}
    region = BASE["check_hands"]
    for v in a.vertices:
        p = src_mesh.matrix_world @ v.co
        if abs(p.y) > region["abs_y_above"] and p.z < region["z_below"]:
            hand_verts["L" if p.y > 0 else "R"].append(v.index)

    corrected = right_hand_misplaced(src_arm, src_mesh)
    skip = below(src_arm, "R_Forearm") if corrected else set()
    if BASE.get("floor_feet"):
        skip |= below(src_arm, "L_Foot") | below(src_arm, "R_Foot")
        feet = build_dwarf.foot_vertices(out_mesh)
        for clip in ("idle", "walk", "run", "ramp_down"):
            set_action(out_arm, out_actions[clip])
            f0, f1 = map(round, out_actions[clip].frame_range)
            low = (0.0, 0)
            for f in range(f0, f1 + 1):
                bpy.context.scene.frame_set(f)
                ev = out_mesh.evaluated_get(bpy.context.evaluated_depsgraph_get())
                z = min((out_mesh.matrix_world @ ev.data.vertices[i].co).z for idx in feet.values() for i in idx)
                low = min(low, (z, f))
            print(f"check_dwarf: {clip}: lowest foot vertex {-low[0] * 1000:.1f} mm under the floor (frame {low[1]})")
            if -low[0] > MAX_FOOT_SINK:
                fail(f"{clip}: a foot goes {-low[0] * 1000:.0f} mm under the floor on frame {low[1]}")
    if BASE.get("arms_out"):  # build_dwarf.arms_out swings the arms in idle
        skip |= below(src_arm, "L_Upperarm") | below(src_arm, "R_Upperarm")
    for clip in ("idle",):
        if clip not in out_actions:
            fail(f"no {clip} clip in the built GLB")
        sa, oa = src_actions[clip], out_actions[clip]
        if tuple(map(round, sa.frame_range)) != tuple(map(round, oa.frame_range)):
            fail(f"{clip}: frame range {tuple(sa.frame_range)} -> {tuple(oa.frame_range)}")
        set_action(src_arm, sa)
        set_action(out_arm, oa)
        f0, f1 = map(round, sa.frame_range)
        worst, worst_bone = 0.0, ""
        still = clip == "idle" and BASE.get("idle_still")
        legs = below(src_arm, "L_Thigh") | below(src_arm, "R_Thigh") if still else set()
        stood, slid = {}, 0.0
        sums = {"src": {"L": Vector(), "R": Vector()}, "out": {"L": Vector(), "R": Vector()}}
        frames = range(f0, f1 + 1)
        for f in frames:
            bpy.context.scene.frame_set(f)
            for pb in src_arm.pose.bones:
                if still and pb.name in ("L_Foot", "R_Foot", "L_ToeBase", "R_ToeBase"):
                    at = out_arm.pose.bones[pb.name].head.copy()
                    slid = max(slid, (at - stood.setdefault(pb.name, at)).length)
                if pb.name in skip or pb.name in legs:
                    continue
                d = (src_arm.matrix_world @ pb.head - out_arm.matrix_world @ out_arm.pose.bones[pb.name].head).length
                if d > worst:
                    worst, worst_bone = d, pb.name
            for tag, arm, mesh in (("src", src_arm, src_mesh), ("out", out_arm, out_mesh)):
                for side, local in hand_offsets(arm, mesh, hand_verts).items():
                    sums[tag][side] += local
        if worst > 1e-4:
            fail(f"{clip}: joint {worst_bone} moved by {worst:.5f} m")
        if slid > MAX_SLIDE:
            fail(f"idle: a foot slides {slid * 1000:.0f} mm")
        print(f"check_dwarf: {clip}: {len(frames)} frames, every joint"
              f"{f' outside the legs (feet still within {slid * 1000:.1f} mm)' if still else ''}"
              f"{' outside the right forearm' if corrected else ''}"
              f"{' outside the feet' if BASE.get('floor_feet') else ''}"
              f"{' outside the arms' if BASE.get('arms_out') else ''} within {worst:.1e} m")
        for tag in ("src", "out"):
            l, r = sums[tag]["L"] / len(frames), sums[tag]["R"] / len(frames)
            print(f"check_dwarf: {clip} {tag}: mean hand centre in chest frame  L {tuple(round(x, 3) for x in l)}  R {tuple(round(x, 3) for x in r)}")

    # The dig clip.
    info = json.load(open(CLIPS_JSON))["dig"]
    dig = out_actions.get("dig")
    if dig is None:
        fail("no dig clip in the built GLB")
    f0, f1 = map(round, dig.frame_range)
    length = (f1 - f0) / FPS
    if abs(length - info["length"]) > 1e-4:
        fail(f"dig is {length} s long, dwarf_clips.json says {info['length']}")
    set_action(out_arm, dig)

    def pose():
        return {pb.name: (out_arm.matrix_world @ pb.head).copy() for pb in out_arm.pose.bones}
    bpy.context.scene.frame_set(f0)
    first = pose()
    bpy.context.scene.frame_set(f1)
    last = pose()
    gap = max((first[k] - last[k]).length for k in first)
    if gap > 1e-4:
        fail(f"dig does not loop: first and last frames differ by {gap} m")
    print(f"check_dwarf: dig {length:.3f} s, loops (gap {gap:.1e} m), impact at {info['impact']:.3f} s")

    pick = next((o for o in bpy.data.objects if o.name.startswith("out_Pickaxe")), None)
    if pick is None:
        fail("no Pickaxe object in the built GLB")
    inside_per_frame = []
    for f in range(f0, f1):
        bpy.context.scene.frame_set(f)
        dg = bpy.context.evaluated_depsgraph_get()
        body = out_mesh.evaluated_get(dg)
        bvh = BVHTree.FromObject(body, dg)
        to_body = body.matrix_world.inverted()
        grips = [pick.matrix_world.translation]
        if "dig" in BASE:  # where each hand is on the handle: the right one slides
            tool = out_arm.matrix_world @ out_arm.pose.bones["R_Tool"].matrix
            hand = tool.inverted() @ (out_arm.matrix_world @ out_arm.pose.bones["R_Mid1"].head)
            grips += [tool @ Vector((0, -BASE["dig"]["left"], 0)), tool @ Vector((0, hand.y, 0))]
        n = 0
        for v in pick.data.vertices:
            w = pick.matrix_world @ v.co
            if min((w - grip).length for grip in grips) < GRIP:
                continue
            p = to_body @ w
            loc, normal, _, _ = bvh.find_nearest(p)
            if loc is not None and (p - loc).dot(normal) < 0:
                n += 1
        inside_per_frame.append(n)
    print(f"check_dwarf: dig pickaxe vertices inside the body per frame: {inside_per_frame}")
    if max(inside_per_frame) > MAX_INSIDE:
        fail(f"the pickaxe goes into the body ({max(inside_per_frame)} vertices on frame "
             f"{f0 + inside_per_frame.index(max(inside_per_frame))})")

    if BASE["grip"]["from"] == "palm":
        check_dig_grip(out_arm, dig)
        if "dig" in BASE:
            check_dig_grip(out_arm, dig, "L")
    check_rests(out_arm, out_mesh, out_actions)
    check_climbs(out_arm, out_mesh, out_actions)
    check_ramp_walks(out_arm, out_mesh, out_actions)
    check_ladder(out_arm, out_mesh, out_actions)
    check_carries(out_arm, out_mesh, out_actions)
    if "face" in BASE:
        check_face(src_arm, out_arm, out_mesh)


def check_carries(arm, mesh, actions):
    """The carry poses (build_dwarf.make_carries) on a base with `carry`: each item, sampled on its
    surface on its carry bone (the stone's box, the log's cylinder), has no point more than
    CARRY_DEPTH inside the body away from the fist that holds it (within CARRY_FIST), and no
    right forearm or hand vertex (the arm the pose moves) goes more than CARRY_DEPTH inside the
    rest of the body (torso, beard, head, legs). And the item keeps CARRY_CLEAR from the head
    (the vertices skinned mostly to Head or the face rig: face, helmet, beard), measured both
    ways: from each head vertex to the item's exact shape, from each item point to the head's
    faces."""
    if "carry" not in BASE:
        return
    height = max(v.co.z for v in mesh.data.vertices) - min(v.co.z for v in mesh.data.vertices)
    b = height / json.load(open(CLIPS_JSON))["height_m"]
    rest = arm.data.bones
    hold = build_dwarf.right_hold(arm)
    fist = rest[build_dwarf.TOOL_PARENT].matrix_local.inverted() @ hold
    names = {g.index: g.name for g in mesh.vertex_groups}
    limb = [names[max(v.groups, key=lambda e: e.weight).group] if len(v.groups) else "" for v in mesh.data.vertices]
    is_arm = [any(k in n for k in ("Forearm", "Hand", "Upperarm", "Clavicle")) for n in limb]
    is_head = [n == "Head" or n in face_rig.FACE_BONES for n in limb]
    hands = [i for i, n in enumerate(limb) if n.startswith("R_") and ("Forearm" in n or "Hand" in n)]
    rings = [(math.cos(2 * math.pi * k / 12), math.sin(2 * math.pi * k / 12)) for k in range(12)]
    for kind, bone in (("stone", "Carry_Stone"), ("log", "Carry_Log")):
        action = actions.get("carry_" + kind)
        if action is None or bone not in arm.pose.bones:
            fail(f"no carry_{kind} clip or {bone} bone in the built GLB")
        set_action(arm, action)
        bpy.context.scene.frame_set(round(action.frame_range[0]))
        # The bone's place; its axes are CARRY_AXES by build (the import may turn bone axes).
        at = Matrix.Translation(arm.matrix_world @ arm.pose.bones[bone].head) @ build_dwarf.CARRY_AXES.to_4x4()
        if kind == "stone":
            d, w, h = (v * b / 2 for v in build_dwarf.STONE_M)
            steps = [i / 4 - 1 for i in range(9)]
            pts = [Vector((x * d, y * h, z * w)) for x in steps for y in steps for z in steps
                   if max(abs(x), abs(y), abs(z)) == 1]
        else:
            r, half = build_dwarf.LOG_RADIUS_M * b, build_dwarf.LOG_LENGTH_M * b / 2
            pts = [Vector((half * (i / 6 - 1), r * c, r * s)) for i in range(13) for c, s in rings]
        grip = arm.matrix_world @ (arm.pose.bones[build_dwarf.TOOL_PARENT].matrix @ fist)
        dg = bpy.context.evaluated_depsgraph_get()
        ev = mesh.evaluated_get(dg)
        co = [mesh.matrix_world @ v.co for v in ev.data.vertices]
        whole = BVHTree.FromPolygons(co, [p.vertices[:] for p in mesh.data.polygons])
        body = BVHTree.FromPolygons(co, [p.vertices[:] for p in mesh.data.polygons
                                         if not any(is_arm[i] for i in p.vertices)])

        def inside(tree, p):
            """More than CARRY_DEPTH from the surface, which faces away along at least 5 of 6
            axis rays from `p` (the nearest face's normal alone misleads far from it)."""
            loc, _, _, dist = tree.find_nearest(p)
            if loc is None or dist < CARRY_DEPTH:
                return False
            exits = 0
            for ray in (Vector((1, 0, 0)), Vector((-1, 0, 0)), Vector((0, 1, 0)), Vector((0, -1, 0)),
                        Vector((0, 0, 1)), Vector((0, 0, -1))):
                hit, normal, _, _ = tree.ray_cast(p, ray)
                exits += hit is not None and normal.dot(ray) > 0
            return exits >= 5
        item = sum(inside(whole, at @ p) for p in pts if (at @ p - grip).length > CARRY_FIST)
        arms = sum(inside(body, co[i]) for i in hands)
        print(f"check_dwarf: carry_{kind}: {item} of {len(pts)} item points and {arms} forearm or hand "
              f"vertices more than {CARRY_DEPTH * 1000:.0f} mm inside the body")
        if item or arms:
            fail(f"carry_{kind}: the {kind if item else 'arms'} go into the body")
        to_item = at.inverted()

        def off_item(v):
            """Distance from `v` (item frame) to the item: the box, or the log's cylinder."""
            if kind == "stone":
                return Vector((max(abs(v.x) - d, 0), max(abs(v.y) - h, 0), max(abs(v.z) - w, 0))).length
            return math.hypot(max(abs(v.x) - half, 0), max(Vector((v.y, v.z)).length - r, 0))
        head = BVHTree.FromPolygons(co, [p.vertices[:] for p in mesh.data.polygons
                                         if all(is_head[i] for i in p.vertices)])
        near = min(min(off_item(to_item @ co[i]) for i, x in enumerate(is_head) if x),
                   min(head.find_nearest(at @ p)[3] for p in pts))
        print(f"check_dwarf: carry_{kind}: {near / b * 100:.1f} cm from the head, helmet or beard")
        if near < CARRY_CLEAR * b:
            fail(f"carry_{kind}: the {kind} comes within {CARRY_CLEAR * 100:.0f} cm of the head")


def check_face(src_arm, arm, mesh):
    """The face rig (face_rig.py, docs/dwarves.md "Face rig"): its bones on Head, the base's own bones
    unchanged; at most MAX_INFLUENCES weights a vertex, no side's bone on the other side, the
    chin on the jaw and the upper lip off it; each pose of face.json at full on the bind pose
    folds no triangle over; the jaw opens the mouth; `blink` hides the eyeballs from the front."""
    face = face_rig.load(os.path.join(ROOT, BASE["face"]["out"]))
    spec = BASE["face"]
    bones = arm.data.bones
    for name in face_rig.FACE_BONES:
        b = bones.get(name)
        if b is None or b.parent is None or b.parent.name != face_rig.PARENT or not b.use_deform:
            fail(f"face: bone {name} missing, not a deforming child of {face_rig.PARENT}")
    # (Their order is face_rig.add_bones' to keep: it fails the build otherwise.)
    missing = [b.name for b in src_arm.data.bones if b.name not in bones]
    if missing:
        fail(f"face: the source's bones {missing} are missing")
    moved = max((bones[b.name].head_local - b.head_local).length for b in src_arm.data.bones)
    if moved > 1e-5:
        fail(f"face: a base bone's rest moved by {moved}")
    names = {g.index: g.name for g in mesh.vertex_groups}
    jaw, most, leaks = {}, 0, 0
    for v in mesh.data.vertices:
        ws = [(names[g.group], g.weight) for g in v.groups if g.weight > 1e-4]
        most = max(most, len(ws))
        for n, w in ws:
            if (n.startswith("L_") and v.co.y < -0.002) or (n.startswith("R_") and v.co.y > 0.002):
                if n in face_rig.FACE_BONES:
                    leaks += 1
        jaw[v.index] = sum(w for n, w in ws if n == "Jaw")
    if most > face_rig.MAX_INFLUENCES:
        fail(f"face: a vertex has {most} weights (at most {face_rig.MAX_INFLUENCES})")
    if leaks:
        fail(f"face: {leaks} weights of a side's face bone on the other side")
    front = lambda v: v.normal.x > 0.3
    crease = spec["mouth_z"][0]  # the lips' crease at the middle
    near_chin = [v for v in mesh.data.vertices if abs(v.co.y) < 0.015 and crease - 0.04 < v.co.z < crease - 0.015
                 and v.co.x > 0.06 and front(v)]
    lip = [v for v in mesh.data.vertices if abs(v.co.y) < 0.012 and crease + 0.004 < v.co.z < crease + 0.012
           and v.co.x > 0.08 and front(v)]
    if not near_chin or not lip:
        fail(f"face: no chin ({len(near_chin)}) or upper lip ({len(lip)}) vertices found")
    lo_chin = min(jaw[v.index] for v in near_chin)
    hi_lip = max(jaw[v.index] for v in lip)
    if lo_chin < 0.99 or hi_lip > 0.0:
        fail(f"face: chin on the jaw at least {lo_chin:.3f} (needs 0.99), upper lip at most {hi_lip:.3f} (needs 0)")
    print(f"check_dwarf: face: {len(face_rig.FACE_BONES)} bones on {face_rig.PARENT}, at most {most} weights "
          f"a vertex, no side leaks, chin {lo_chin:.3f} on the jaw ({len(near_chin)} vertices), upper lip "
          f"{hi_lip:.3f} ({len(lip)} vertices)", flush=True)

    arm.animation_data.action = None
    for pb in arm.pose.bones:
        pb.matrix_basis = Matrix()

    def posed(amounts):
        face_rig.apply_pose(arm, face, amounts)
        dg = bpy.context.evaluated_depsgraph_get()
        ev = mesh.evaluated_get(dg)
        me = ev.to_mesh()
        co = [mesh.matrix_world @ v.co for v in me.vertices]
        ev.to_mesh_clear()
        return co

    mesh.data.calc_loop_triangles()
    tris = [t.vertices[:] for t in mesh.data.loop_triangles]
    rest = posed({})
    (cy, cz), (hy, hz) = spec["eye"]["opening_centre"], spec["eye"]["opening_half"]
    eye = [((abs(c.y) - cy) / hy) ** 2 + ((c.z - cz) / hz) ** 2 <= 1.0 for c in rest]  # in an eye's opening

    def normal(co, t):
        return (co[t[1]] - co[t[0]]).cross(co[t[2]] - co[t[0]])

    poses = {n: {n: 1.0} for n in face["expressions"] if n != "neutral"}
    poses["blink"] = {"blink": 1.0}
    poses["talk"] = {"talk_jaw": 1.0, "talk_corners": 1.0}
    for name, amounts in poses.items():
        co = posed(amounts)
        moving = [t for t in tris if any((co[i] - rest[i]).length > 1e-6 for i in t)]
        folded, under = 0, 0
        for t in moving:
            n0, n1 = normal(rest, t), normal(co, t)
            if n0.length > 1e-12 and n1.length > 1e-12 and n0.dot(n1) <= 0:
                if name == "blink" and any(eye[i] for i in t):
                    under += 1  # the eye's own surface and the lids' edges, folded under the closed lids
                else:
                    folded += 1
        moved = max((co[i] - rest[i]).length for i in range(len(co)))
        print(f"check_dwarf: face {name}: {len(moving)} triangles move (up to {moved * 1000:.1f} mm), "
              f"{folded} folded over{f', {under} of the eyes and lid edges folded under the closed lids' if under else ''}", flush=True)
        if folded:
            fail(f"face {name}: {folded} triangles fold over")
        if name == "talk":
            gap = mouth_gap(co, mesh, spec) - mouth_gap(rest, mesh, spec)
            print(f"check_dwarf: face talk: the mouth opens {gap * 1000:.1f} mm at the middle", flush=True)
            if gap < 0.002:
                fail(f"face talk: the jaw opens the mouth only {gap * 1000:.1f} mm")
        if name == "blink":
            seen = eyeball_seen(co, tris, mesh, spec)
            print(f"check_dwarf: face blink: {seen} rays from the front through the eyes' openings hit an eyeball", flush=True)
            if seen:
                fail(f"face blink: {seen} rays from the front still see an eyeball")
    open_seen = eyeball_seen(rest, tris, mesh, spec)
    if not open_seen:
        fail("face: the open eyes' rays see no eyeball: the blink test proves nothing")
    face_rig.apply_pose(arm, face, {})


def mouth_gap(co, mesh, spec):
    """Distance between the lips at the middle: the vertices nearest the crease just above and
    just below it, at y = 0, in front."""
    crease = spec["mouth_z"][0]
    up = min((v.index for v in mesh.data.vertices if abs(v.co.y) < 0.006 and v.co.x > 0.08 and v.co.z > crease),
             key=lambda i: mesh.data.vertices[i].co.z)
    low = max((v.index for v in mesh.data.vertices if abs(v.co.y) < 0.006 and v.co.x > 0.08 and v.co.z < crease),
              key=lambda i: mesh.data.vertices[i].co.z)
    return (co[up] - co[low]).length


def eyeball_seen(co, tris, mesh, spec):
    """Rays from the front on a grid over each eye's opening (and a little past it): how many
    first hit a triangle whose vertices are mostly the eyeball's (Eyeball weight over 0.5)."""
    names = {g.index: g.name for g in mesh.vertex_groups}
    ball = [sum(g.weight for g in v.groups if names[g.group].endswith("_Eyeball")) for v in mesh.data.vertices]
    bvh = BVHTree.FromPolygons(co, tris)
    (cy, cz), (hy, hz) = spec["eye"]["opening_centre"], spec["eye"]["opening_half"]
    seen = 0
    for side in (1, -1):
        for i in range(-12, 13):
            for j in range(-12, 13):
                y, z = cy + 1.2 * hy * i / 12, cz + 1.2 * hz * j / 12
                hit = bvh.ray_cast(Vector((1.0, side * y, z)), Vector((-1.0, 0.0, 0.0)))
                if hit[2] is not None and sum(ball[k] for k in tris[hit[2]]) / 3 > 0.5:
                    seen += 1
    return seen


def check_rests(arm, mesh, actions):
    """`eat` and `sleep`: they loop; sat, he rests on the floor, his seat and heels within REST_GAP of it
    all along, and his hands stay LOAF_APART apart or less, on the loaf between them; asleep, his
    knees are drawn in (each hip, knee and ankle bent past CURLED_UP degrees)."""
    if "eat" not in BASE:
        return
    names = {g.index: g.name for g in mesh.vertex_groups}
    part = [names[max(v.groups, key=lambda e: e.weight).group] for v in mesh.data.vertices]
    for clip in ("eat", "sleep"):
        action = actions.get(clip)
        if action is None or "Eat_Loaf" not in arm.pose.bones:
            fail(f"no {clip} clip or Eat_Loaf bone in the built GLB")
        set_action(arm, action)
        f0, f1 = map(round, action.frame_range)
        ends, worst, apart, bend = [], 0.0, 0.0, 0.0
        for f in range(f0, f1 + 1):
            bpy.context.scene.frame_set(f)
            at = {p.name: (arm.matrix_world @ p.head).copy() for p in arm.pose.bones}
            if f in (f0, f1):
                ends.append(at)
            if clip == "eat":
                if (f - f0) % 6 == 0:
                    ev = mesh.evaluated_get(bpy.context.evaluated_depsgraph_get())
                    z = [(mesh.matrix_world @ v.co).z for v in ev.data.vertices]
                    for of in (("Thigh", "Pelvis", "Waist", "Hip"), ("L_Foot",), ("R_Foot",)):
                        worst = max(worst, abs(min(h for h, n in zip(z, part) if any(k in n for k in of))))
                apart = max(apart, (at["L_Mid2"] - at["R_Mid2"]).length)
            else:
                for s in "LR":
                    hip, knee, ankle = (at[f"{s}_{n}"] for n in ("Thigh", "Calf", "Foot"))
                    bend = max(bend, math.degrees((hip - knee).angle(ankle - knee)))
        gap = max((ends[0][k] - ends[1][k]).length for k in ends[0])
        print(f"check_dwarf: {clip}: {f1 - f0} frames, loop gap {gap * 1000:.2f} mm" + (
            f", seat and heels within {worst * 1000:.0f} mm of the floor, hands at most {apart * 1000:.0f} mm apart"
            if clip == "eat" else f", knees bent to {bend:.0f} deg or less"))
        if gap > MAX_POSE_GAP:
            fail(f"{clip}: does not loop")
        if worst > REST_GAP or apart > LOAF_APART:
            fail(f"{clip}: he does not sit on the floor with both hands on the loaf")
        if bend > CURLED_UP:
            fail(f"{clip}: his legs are not drawn in")


def check_dig_grip(arm, dig, side="R"):
    """Every frame of `dig`, for hand `side`: each curled finger's last joint (3) is within MAX_GRIP_GAP of the
    handle's axis (R_Tool's Y, from its knob to its head), and the hand wraps the handle: seen
    down the handle, each curled finger (its joints and tip) turns MIN_WRAP or more round it, all
    the same way, and the thumb MIN_THUMB_WRAP or more the other way (it closes over the front).
    A fist with the handle pushed through its fingers turns them every which way."""
    f0, f1 = map(round, dig.frame_range)
    set_action(arm, dig)
    worst = (0.0, "", 0)
    least = (math.inf, 0.0, "", 0)  # (turn / needed, turn, finger, frame)
    for f in range(f0, f1 + 1):
        bpy.context.scene.frame_set(f)
        tool = arm.matrix_world @ arm.pose.bones["R_Tool"].matrix
        o, y = tool.translation, tool.col[1].to_3d().normalized()
        for finger in CURLED:
            p = arm.matrix_world @ arm.pose.bones[f"{side}_{finger}3"].head
            t = max(-build_dwarf.HANDLE_BELOW, min(build_dwarf.HANDLE_ABOVE, (p - o).dot(y)))
            d = (p - (o + y * t)).length
            if d > worst[0]:
                worst = (d, finger, f)
        for finger in CURLED + ("Thumb",):
            pb = arm.pose.bones
            pts = [pb[f"{side}_{finger}{k}"].head for k in (1, 2, 3)] + [pb[f"{side}_{finger}3"].tail]
            pts = [arm.matrix_world @ q - o for q in pts]
            pts = [q - q.dot(y) * y for q in pts]
            turn = sum(math.degrees(a.angle(b)) * (1 if a.cross(b).dot(y) > 0 else -1)
                       for a, b in zip(pts, pts[1:]))
            if side == "L":
                turn = -turn  # its mirror image
            want = -MIN_THUMB_WRAP if finger == "Thumb" else MIN_WRAP
            if turn / want < least[0]:
                least = (turn / want, turn, finger, f)
            if turn / want < 1:
                fail(f"dig: {finger} turns {turn:.0f} deg round the handle on frame {f} (needs "
                     f"{want:.0f}): the hand does not wrap it")
    print(f"check_dwarf: dig grip, {side} hand: every curled finger's last joint within {worst[0] * 1000:.1f} mm "
          f"of the handle's axis (worst {worst[1]}, frame {worst[2]}); the fingers wrap it, the "
          f"thumb over it (least: {least[2]} {abs(least[1]):.0f} deg, frame {least[3]})")
    if worst[0] > MAX_GRIP_GAP:
        fail(f"dig: the {side} hand is open on the handle ({worst[1]} {worst[0] * 1000:.0f} mm away on frame {worst[2]})")


def check_ramp_walks(arm, mesh, actions):
    """The ramp walk cycles loop, and each planted foot (ankle within 2 mm of its lowest) slides
    back at one steady speed, the ground speed in dwarf_clips.json, without rising or drifting
    sideways: moved by that speed, as the game moves the dwarf, it stays put."""
    clips = json.load(open(CLIPS_JSON))
    height = max(v.co.z for v in mesh.data.vertices) - min(v.co.z for v in mesh.data.vertices)
    for name in ("walk", "run", "ramp_up", "ramp_down"):
        action = actions.get(name)
        if action is None:
            fail(f"no {name} clip in the built GLB")
        set_action(arm, action)
        f0, f1 = map(round, action.frame_range)
        heads = []
        for f in range(f0, f1 + 1):
            bpy.context.scene.frame_set(f)
            heads.append({p.name: (arm.matrix_world @ p.head).copy() for p in arm.pose.bones})
        gap = max((heads[0][k] - heads[-1][k]).length for k in heads[0])
        speed = clips[name]["ground_speed_heights_per_second"] * height / FPS  # model units per frame
        worst = 0.0
        planted_frames = 0
        for foot in ("L_Foot", "R_Foot"):
            low = min(h[foot].z for h in heads)
            for f in range(len(heads) - 1):
                a, c = heads[f][foot], heads[f + 1][foot]
                if a.z < low + 0.002 and c.z < low + 0.002:
                    planted_frames += 1
                    slip = (c + Vector((speed, 0, 0)) - a).length  # moved with the dwarf
                    worst = max(worst, slip)
        print(f"check_dwarf: {name}: {f1 - f0} frames, loop gap {gap * 1000:.2f} mm, "
              f"{planted_frames} planted foot-frames, worst slip {worst * 1000:.2f} mm per frame "
              f"at {clips[name]['ground_speed_heights_per_second']} heights/s")
        if gap > MAX_POSE_GAP:
            fail(f"{name}: does not loop ({gap * 1000:.1f} mm between its first and last frame)")
        if planted_frames < 8 or worst > MAX_SLIDE:
            fail(f"{name}: a planted foot slips {worst * 1000:.1f} mm in a frame")


def check_ladder(arm, mesh, actions):
    """The ladder loop (build_dwarf.ladder_keys): matches dwarf_clips.json, loops, keeps each fist
    and foot still in the world over its planted span while he rises `loop_rise_m` a loop, puts
    each planted foot's sole on a rung's top, and keeps the body out of the ladder and its wall:
    per frame, the body vertices more than 1 cm inside a rail, a rung or the wall (printed;
    a failure above MAX_IN_LADDER). A hand with fingers wraps its rail: not counted there."""
    clips = json.load(open(CLIPS_JSON))
    info, action = clips.get("ladder"), actions.get("ladder")
    if not BASE["ladder"]:
        if info is not None or action is not None:
            fail("ladder: dwarf_bases.py declares no ladder clip for this base, but the built GLB "
                 "or clips JSON has one: rebuild with tools/blender/build_dwarf.py")
        print("check_dwarf: ladder: none, as dwarf_bases.py declares", flush=True)
        return
    if info is None or action is None:
        fail("no ladder clip in the built GLB or dwarf_clips.json: run tools/blender/build_dwarf.py")
    height = max(v.co.z for v in mesh.data.vertices) - min(v.co.z for v in mesh.data.vertices)
    b = height / clips["drawn_m"]
    f0, f1 = map(round, action.frame_range)
    n = f1 - f0
    if abs(n / FPS - info["length"]) > 1e-4:
        fail(f"ladder: {n} frames, dwarf_clips.json says {info['length']} s")
    rise = info["loop_rise_m"] * b
    front = info["front_m"] * b
    rest = arm.data.bones
    left, right = build_dwarf.LEFT_TOOL_PARENT, build_dwarf.TOOL_PARENT
    hold = build_dwarf.right_hold(arm)
    fist_l = rest[left].matrix_local.inverted() @ build_dwarf.mirror(hold)
    hold_r = rest[right].matrix_local.inverted() @ hold
    set_action(arm, actions["idle"])  # the pose the clips are built from (build_dwarf.base_pose)
    bpy.context.scene.frame_set(round(actions["idle"].frame_range[0]))
    sole = {s: (arm.matrix_world @ arm.pose.bones[s + "_Foot"].head).z for s in "LR"}  # ankle over the sole
    set_action(arm, action)
    # On a base with fingers: the vertices of its hands, which close round the rails.
    names = {g.index: g.name for g in mesh.vertex_groups}
    finger = tuple(p + q for p in ("L_", "R_") for q in ("Hand", "Index", "Mid", "Ring", "Pinky", "Thumb"))
    hands = {v.index for v in mesh.data.vertices if BASE["finger_curl"] and v.groups
             and names[max(v.groups, key=lambda e: e.weight).group].startswith(finger)}
    track, heads, inside, where = [], [], [], {}
    for f in range(f0, f1 + 1):
        bpy.context.scene.frame_set(f)
        pb = arm.pose.bones
        up = Vector((0, 0, rise * (f - f0) / n))  # the view moves him up the ladder
        track.append({
            "hand_L": arm.matrix_world @ (pb[left].matrix @ fist_l) + up,
            "hand_R": arm.matrix_world @ (pb[right].matrix @ hold_r) + up,
            "foot_L": arm.matrix_world @ pb["L_Foot"].head + up,
            "foot_R": arm.matrix_world @ pb["R_Foot"].head + up,
        })
        heads.append({p.name: (arm.matrix_world @ p.head).copy() for p in pb})
        boxes = build_dwarf.ladder_boxes(b, front, rise * (f - f0) / n)
        ev = mesh.evaluated_get(bpy.context.evaluated_depsgraph_get())
        count = 0
        for v in ev.data.vertices:
            p = mesh.matrix_world @ v.co
            for kind, lo, hi in boxes:
                if kind == "rail" and v.index in hands:
                    continue  # fingers wrap it
                if all(lo[i] + 0.01 < p[i] < hi[i] - 0.01 for i in range(3)):
                    count += 1
                    where[kind] = where.get(kind, 0) + 1
                    break
        inside.append(count)
    gap = max((heads[0][k] - heads[-1][k]).length for k in heads[0])
    slides = []
    for ch, spans in info["planted"].items():
        for a, c in spans:
            d = max((track[f][ch] - track[a][ch]).length for f in range(a, c + 1))
            slides.append((d, ch, a, c))
    worst = max(slides)
    treads = []
    for ch, spans in info["planted"].items():
        if ch.startswith("foot"):
            for a, _ in spans:
                z = (track[a][ch].z - sole[ch[-1]]) / b  # the sole's height, metres over the floor
                rung = build_dwarf.LADDER_RUNG_M
                top = (z - build_dwarf.LADDER_RUNG_THICK_M / 2) % rung - rung / 2
                treads.append(abs(top))
    print(f"check_dwarf: ladder: {n} frames, loop gap {gap * 1000:.2f} mm, {len(slides)} planted spans, "
          f"worst drift {worst[0] * 1000:.2f} mm ({worst[1]} frames {worst[2]}-{worst[3]}), "
          f"planted soles within {max(treads) * 1000:.1f} mm of a rung's top")
    print(f"check_dwarf: ladder: body vertices inside the ladder or its wall per frame: {inside} {where}")
    if gap > MAX_POSE_GAP:
        fail(f"ladder: does not loop ({gap * 1000:.1f} mm between its first and last frame)")
    if worst[0] > MAX_SLIDE:
        fail(f"ladder: {worst[1]} slides {worst[0] * 1000:.1f} mm over frames {worst[2]}-{worst[3]}")
    if max(treads) > 0.005:
        fail(f"ladder: a planted foot is {max(treads) * 1000:.0f} mm off a rung's top")
    if max(inside) > MAX_IN_LADDER:
        fail(f"ladder: {max(inside)} body vertices inside the ladder on frame {inside.index(max(inside))}")


def check_climbs(arm, mesh, actions):
    clips = json.load(open(CLIPS_JSON))
    height = max(v.co.z for v in mesh.data.vertices) - min(v.co.z for v in mesh.data.vertices)
    b = height / clips["drawn_m"]
    rest = arm.data.bones
    # What the hands hold on to (build_dwarf.right_hold), in their carriers' rest frames.
    left, right = build_dwarf.LEFT_TOOL_PARENT, build_dwarf.TOOL_PARENT
    hold = build_dwarf.right_hold(arm)
    fist_l = rest[left].matrix_local.inverted() @ build_dwarf.mirror(hold)
    hold_r = rest[right].matrix_local.inverted() @ hold

    def joints():
        pb = arm.pose.bones
        return {
            "hand_L": arm.matrix_world @ (pb[left].matrix @ fist_l),
            "hand_R": arm.matrix_world @ (pb[right].matrix @ hold_r),
            "foot_L": arm.matrix_world @ pb["L_Foot"].head,
            "foot_R": arm.matrix_world @ pb["R_Foot"].head,
        }

    def all_heads():
        return {p.name: (arm.matrix_world @ p.head).copy() for p in arm.pose.bones}

    set_action(arm, actions["idle"])
    bpy.context.scene.frame_set(round(actions["idle"].frame_range[0]))
    idle = all_heads()
    for name, rise in (("climb_up", 1), ("climb_down", -1)):
        info, action = clips[name], actions.get(name)
        if action is None:
            fail(f"no {name} clip in the built GLB")
        f0, f1 = map(round, action.frame_range)
        root = info["root"]
        if abs((f1 - f0) / FPS - info["length"]) > 1e-4 or len(root) != f1 - f0 + 1:
            fail(f"{name}: {f1 - f0} frames, dwarf_clips.json says {info['length']} s and {len(root)} root samples")
        if root[0] != [0, 0] or abs(root[-1][0] - 1) > 1e-4 or abs(root[-1][1] - rise) > 1e-4:
            fail(f"{name}: root path goes from {root[0]} to {root[-1]}, not one block over and {rise:+d} up")
        set_action(arm, action)
        gaps = []
        for f in (f0, f1):
            bpy.context.scene.frame_set(f)
            now = all_heads()
            gaps.append(max((now[k] - idle[k]).length for k in idle))
        if max(gaps) > MAX_POSE_GAP:
            fail(f"{name}: first / last frame are {gaps[0]:.4f} / {gaps[1]:.4f} from idle's first pose")
        track, inside = [], []
        for f in range(f0, f1 + 1):
            bpy.context.scene.frame_set(f)
            shift = Vector((root[f - f0][0] * b, 0, root[f - f0][1] * b))
            track.append({k: v + shift for k, v in joints().items()})
            dg = bpy.context.evaluated_depsgraph_get()
            ev = mesh.evaluated_get(dg)
            n, where = 0, {}
            for v, rest in zip(ev.data.vertices, mesh.data.vertices):
                p = mesh.matrix_world @ v.co + shift
                ground = (b if p.x > b / 2 else 0.0) if rise > 0 else (-b if p.x > b / 2 else 0.0)
                hit = p.z < ground - 0.01 and not (b / 2 - 0.01 < p.x < b / 2 + 0.01 and p.z > ground - 0.03)
                n += hit
                if hit and DEBUG:
                    g = max(rest.groups, key=lambda e: e.weight, default=None)
                    key = mesh.vertex_groups[g.group].name if g else "-"
                    where[key] = where.get(key, 0) + 1
            if where:
                print(f"check_dwarf:   {name} f{f - f0}: {where}")
            inside.append(n)
        slides = []
        for ch, spans in info["planted"].items():
            for a, c in spans:
                d = max((track[f][ch] - track[a][ch]).length for f in range(a, c + 1))
                slides.append((d, ch, a, c))
        worst = max(slides)
        print(f"check_dwarf: {name}: {f1 - f0} frames, starts and ends within {max(gaps) * 1000:.2f} mm of idle, "
              f"{len(slides)} planted spans, worst drift {worst[0] * 1000:.2f} mm ({worst[1]} frames {worst[2]}-{worst[3]})")
        print(f"check_dwarf: {name}: body vertices inside the step per frame: {inside}")
        if worst[0] > MAX_SLIDE:
            fail(f"{name}: {worst[1]} slides {worst[0] * 1000:.1f} mm over frames {worst[2]}-{worst[3]}")
        if max(inside) > MAX_IN_GROUND:
            fail(f"{name}: {max(inside)} body vertices inside the step on frame {inside.index(max(inside))}")
        if name == "climb_up" and BASE["finger_curl"]:
            check_ledge_grip(arm, action, info, b)


def check_ledge_grip(arm, action, info, b):
    """While both hands are planted on the ledge in `climb_up`, every fingertip (joint 3, root
    path added) is on the ledge's top: within LEDGE_TIP of its height, and over the step (past
    its edge at b/2, less 1 cm)."""
    f0 = round(action.frame_range[0])
    spans = [s for s in info["planted"]["hand_L"] if s in info["planted"]["hand_R"]]
    hold = max(spans, key=lambda s: s[1] - s[0])
    set_action(arm, action)
    low, high, back = 1e9, -1e9, 1e9
    for f in range(hold[0], hold[1] + 1):
        bpy.context.scene.frame_set(f0 + f)
        shift = Vector((info["root"][f][0] * b, 0, info["root"][f][1] * b))
        for side in "LR":
            for finger in CURLED:
                p = arm.matrix_world @ arm.pose.bones[f"{side}_{finger}3"].head + shift
                low, high, back = min(low, p.z - b), max(high, p.z - b), min(back, p.x - b / 2)
    print(f"check_dwarf: climb_up ledge grip, frames {hold[0]}-{hold[1]}: fingertips {low * 1000:.0f} to "
          f"{high * 1000:.0f} mm from the ledge's top, at least {back * 1000:.0f} mm past its edge")
    if low < LEDGE_TIP[0] or high > LEDGE_TIP[1] or back < -0.01:
        fail("climb_up: the fingers do not rest on the ledge while the hands hold it")


main()
print("check_dwarf: OK", flush=True)
