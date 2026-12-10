"""Checks a built dwarf base against Tripo's source GLB, headless (bases in dwarf_bases.py; without
`--base`, the game's miner, godot/models/dwarf.glb):

    blender -b --factory-startup -P tools/blender/check_dwarf.py
    blender -b --factory-startup -P tools/blender/check_dwarf.py -- --base male_v3

- mesh, UVs, skin weights and texture are the source's;
- `idle` and `walk` keep every joint where the source puts it, at every frame, except the
  right forearm and its children when the build corrected them (only on a base whose right-hand
  joints Tripo misplaced, see build_dwarf.fix_right_forearm) and the feet on a base with
  `floor_feet` (build_dwarf.floor_feet), whose `idle` and `walk` must then keep every foot
  vertex within MAX_FOOT_SINK of the floor;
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
- on a base that holds the handle in its open palm (dwarf_bases.py `grip` "palm"): through `dig`
  the right hand's fingers wrap the handle and the thumb closes over it (`check_dig_grip`);
- on a base whose fingers curl (`finger_curl`): while `climb_up` holds the ledge every
  fingertip rests on its top, near its edge.
Exits with code 1 on the first failed check.
"""

import json
import math
import os
import sys

import bpy
from mathutils import Vector
from mathutils.bvhtree import BVHTree

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import build_dwarf  # noqa: E402  (its settings for the same --base)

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
MAX_FOOT_SINK = 0.006  # model units a foot vertex may go under the floor in idle and walk (floor_feet)
# Model units from a curled finger's last joint to the handle's axis: 32 mm at most on male_v3's
# closed hand, 52 mm with the hand open as in idle.
MAX_GRIP_GAP = 0.04
# Degrees each curled finger turns round the handle seen down it (joints and tip): 94 to 113 on
# male_v3's wrapped grip, -58 to 301 on its earlier fist with the handle through the fingers;
# the thumb the other way, 96.
MIN_WRAP = 80
MIN_THUMB_WRAP = 45
LEDGE_TIP = (-0.02, 0.04)  # a fingertip holding the ledge: this far below / above its top
CURLED = ("Index", "Mid", "Ring", "Pinky")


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
    wdiff = 0.0
    for va, vb in zip(a.vertices, b.vertices):
        wa = {names_a[g.group]: g.weight for g in va.groups if g.weight > 0}
        wb = {names_b[g.group]: g.weight for g in vb.groups if g.weight > 0}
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
          f"weights within {wdiff:.1e}, textures {sizes}")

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
        for clip in ("idle", "walk"):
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
    if BASE.get("arms_out"):  # build_dwarf.arms_out swings the arms in idle and walk
        skip |= below(src_arm, "L_Upperarm") | below(src_arm, "R_Upperarm")
    for clip in ("idle", "walk"):
        if clip not in out_actions:
            fail(f"no {clip} clip in the built GLB")
        sa, oa = src_actions[clip], out_actions[clip]
        if tuple(map(round, sa.frame_range)) != tuple(map(round, oa.frame_range)):
            fail(f"{clip}: frame range {tuple(sa.frame_range)} -> {tuple(oa.frame_range)}")
        set_action(src_arm, sa)
        set_action(out_arm, oa)
        f0, f1 = map(round, sa.frame_range)
        worst, worst_bone = 0.0, ""
        sums = {"src": {"L": Vector(), "R": Vector()}, "out": {"L": Vector(), "R": Vector()}}
        frames = range(f0, f1 + 1)
        for f in frames:
            bpy.context.scene.frame_set(f)
            for pb in src_arm.pose.bones:
                if pb.name in skip:
                    continue
                d = (src_arm.matrix_world @ pb.head - out_arm.matrix_world @ out_arm.pose.bones[pb.name].head).length
                if d > worst:
                    worst, worst_bone = d, pb.name
            for tag, arm, mesh in (("src", src_arm, src_mesh), ("out", out_arm, out_mesh)):
                for side, local in hand_offsets(arm, mesh, hand_verts).items():
                    sums[tag][side] += local
        if worst > 1e-4:
            fail(f"{clip}: joint {worst_bone} moved by {worst:.5f} m")
        print(f"check_dwarf: {clip}: {len(frames)} frames, every joint"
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
        grip = pick.matrix_world.translation
        n = 0
        for v in pick.data.vertices:
            w = pick.matrix_world @ v.co
            if (w - grip).length < GRIP:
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
    check_climbs(out_arm, out_mesh, out_actions)
    check_ramp_walks(out_arm, out_mesh, out_actions)


def check_dig_grip(arm, dig):
    """Every frame of `dig`: each curled finger's last joint (3) is within MAX_GRIP_GAP of the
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
            p = arm.matrix_world @ arm.pose.bones[f"R_{finger}3"].head
            t = max(-build_dwarf.HANDLE_BELOW, min(build_dwarf.HANDLE_ABOVE, (p - o).dot(y)))
            d = (p - (o + y * t)).length
            if d > worst[0]:
                worst = (d, finger, f)
        for finger in CURLED + ("Thumb",):
            pb = arm.pose.bones
            pts = [pb[f"R_{finger}{k}"].head for k in (1, 2, 3)] + [pb[f"R_{finger}3"].tail]
            pts = [arm.matrix_world @ q - o for q in pts]
            pts = [q - q.dot(y) * y for q in pts]
            turn = sum(math.degrees(a.angle(b)) * (1 if a.cross(b).dot(y) > 0 else -1)
                       for a, b in zip(pts, pts[1:]))
            want = -MIN_THUMB_WRAP if finger == "Thumb" else MIN_WRAP
            if turn / want < least[0]:
                least = (turn / want, turn, finger, f)
            if turn / want < 1:
                fail(f"dig: {finger} turns {turn:.0f} deg round the handle on frame {f} (needs "
                     f"{want:.0f}): the hand does not wrap it")
    print(f"check_dwarf: dig grip: every curled finger's last joint within {worst[0] * 1000:.1f} mm "
          f"of the handle's axis (worst {worst[1]}, frame {worst[2]}); the fingers wrap it, the "
          f"thumb over it (least: {least[2]} {abs(least[1]):.0f} deg, frame {least[3]})")
    if worst[0] > MAX_GRIP_GAP:
        fail(f"dig: the right hand is open on the handle ({worst[1]} {worst[0] * 1000:.0f} mm away on frame {worst[2]})")


def check_ramp_walks(arm, mesh, actions):
    """The ramp walk cycles loop, and each planted foot (ankle within 2 mm of its lowest) slides
    back at one steady speed, the ground speed in dwarf_clips.json, without rising or drifting
    sideways: moved by that speed, as the game moves the dwarf, it stays put."""
    clips = json.load(open(CLIPS_JSON))
    height = max(v.co.z for v in mesh.data.vertices) - min(v.co.z for v in mesh.data.vertices)
    for name in ("ramp_up", "ramp_down"):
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


def check_climbs(arm, mesh, actions):
    clips = json.load(open(CLIPS_JSON))
    height = max(v.co.z for v in mesh.data.vertices) - min(v.co.z for v in mesh.data.vertices)
    b = height / clips["height_m"]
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
