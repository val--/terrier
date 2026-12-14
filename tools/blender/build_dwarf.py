"""Builds a dwarf base's GLB and clips JSON from Tripo's rigged, animated download. Headless, never
opens the Blender UI (see README "Dwarf model"):

    blender -b --factory-startup -P tools/blender/build_dwarf.py                    # the game's miner
    blender -b --factory-startup -P tools/blender/build_dwarf.py -- --base male_v3  # another base

The bases, their files and the constants that depend on their bodies are in dwarf_bases.py; the
game's miner (`legacy`) builds godot/models/dwarf.glb and godot/models/dwarf_clips.json. Reads
the base's 04-retarget/model.glb (left untouched), then:
1. corrects Tripo's right forearm keys in `idle` and `walk` when its right-hand joints are
   misplaced (detected, see `fix_right_forearm`), lifts the toes under the floor and, on a base
   with `arms_out`, swings the arms out from the hips (see `floor_feet`, `arms_out`);
2. adds a zero-weight bone `R_Tool` in the right hand's grip and a low-poly pickaxe on it;
3. adds `dig`, a hand-keyed pickaxe strike lasting one sim hit interval and looping;
4. adds `climb_up` and `climb_down`, hand-keyed one-block climbs lasting the sim's climb moves,
   posed by two-bone IK on hand and foot targets around a ledge (see `make_climb`), and the
   ramp walk cycles; on a base with open hands, the right hand's fingers wrap the pickaxe's
   handle through `dig` (see `wrap_curls`) and the hands close on the ledge in `climb_up` (see
   `finger_curls`);
5. exports one GLB with the clips `idle`, `walk`, `dig`, `climb_up`, `climb_down`, `ramp_up`,
   `ramp_down`, and writes the clips JSON: the dig clip's length and impact time, the walk
   clip's ground speed (measured from its feet), and each climb's length, root path and planted
   frames.
"""

import json
import math
import os
import sys

import bmesh
import bpy
from mathutils import Euler, Matrix, Quaternion, Vector
from mathutils.bvhtree import BVHTree

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import dwarf_bases  # noqa: E402
import face_rig  # noqa: E402

ROOT = os.path.normpath(os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", ".."))
BASE_ID, BASE = dwarf_bases.get(sys.argv)
SOURCE = os.path.join(ROOT, BASE["source"])
OUT_GLB = os.path.join(ROOT, BASE["out_glb"])
OUT_CLIPS = os.path.join(ROOT, BASE["out_clips"])

# Tripo's clips are sampled at 30 fps; importing at 30 fps keeps every key on a whole frame, so
# the export resamples nothing.
FPS = 30
# One dig loop = one sim hit interval (DIG_HIT_TICKS / TICKS_PER_SECOND = 6 / 10 s). The view
# checks this against the sim at run time and stretches the clip if they ever differ.
DIG_FRAMES = 18
TOOL_BONE = "R_Tool"
# The bone that carries R_Tool, and its mirror image that carries the left fist.
TOOL_PARENT = BASE["tool_parent"]
LEFT_TOOL_PARENT = "L_" + TOOL_PARENT[2:]
# What the right hand holds on to in the climbs (`right_hold`): the fist R_Tool on a base with
# closed fists; on a base with fingers "R_Hold", a point carried by TOOL_PARENT (the handle sits
# in front of the open palm, not where the hand closes on a ledge). The left hand's is "L_Fist".
RIGHT_HOLD = TOOL_BONE if BASE["grip"]["from"] == "mesh" else "R_Hold"
# A right-hand joint further than this from the mirror image of the left one (model heights)
# means Tripo misplaced the right hand (see `fix_right_forearm`).
MISPLACED_HAND = 0.02

# Model space (Blender, as imported): the dwarf faces +X, +Y is his left, +Z is up; 0.97 tall.
FORWARD = Vector((1, 0, 0))
LEFT = Vector((0, 1, 0))
UP = Vector((0, 0, 1))


def log(*parts):
    print("build_dwarf:", *parts, flush=True)


def import_source():
    bpy.ops.wm.read_factory_settings(use_empty=True)
    scene = bpy.context.scene
    scene.render.fps = FPS
    scene.render.fps_base = 1.0
    bpy.ops.import_scene.gltf(filepath=SOURCE, disable_bone_shape=True)
    arm = next(o for o in bpy.data.objects if o.type == "ARMATURE")
    off = max(abs(a - b) for r0, r1 in zip(arm.matrix_world, Matrix.Identity(4)) for a, b in zip(r0, r1))
    if off > 1e-4:  # Tripo's armature node sits 2e-6 off the origin
        sys.exit("build_dwarf: expected the armature at the origin, unrotated")
    for name in ("idle", "walk"):
        if name not in bpy.data.actions:
            sys.exit(f"build_dwarf: the source has no '{name}' clip")
    return arm


# --- 1. Right forearm -------------------------------------------------------------------------


def mirror(v):
    """Mirror image across the body's symmetry plane."""
    return Vector((v.x, -v.y, v.z))


def right_hand_offset(arm):
    """How far R_Hand's joint is from the mirror image of L_Hand's, in model heights (rest)."""
    bones = arm.data.bones
    return (bones["R_Hand"].head_local - mirror(bones["L_Hand"].head_local)).length / model_height()


def right_hand_misplaced(arm):
    return right_hand_offset(arm) > MISPLACED_HAND


def real_right_wrist(arm):
    """Where the right wrist really is: R_Hand's joint, or when Tripo misplaced it, the mirror of
    the left one (Tripo placed the left hand joints right and the mesh is symmetric to 0.1 mm)."""
    if right_hand_misplaced(arm):
        return mirror(arm.data.bones["L_Hand"].head_local)
    return arm.data.bones["R_Hand"].head_local.copy()


def fix_right_forearm(arm):
    """On the legacy miner, Tripo's auto-rig put every right-hand joint (R_Hand and the finger
    roots) on one point, about 10 cm in front of and inside the real wrist, and skinned the whole
    right hand to R_Forearm (R_Hand holds almost no weight). The retargeter aims R_Forearm at
    R_Hand, so the real forearm mesh ends up rotated away from where the clip means it: out to
    the side and backwards, in idle and in walk (the arm the owner saw sticking out).

    Detected, not assumed: when R_Hand's joint is more than MISPLACED_HAND from the mirror image
    of L_Hand's, every R_Forearm key is rotated by the constant rest-space rotation that takes
    the real wrist direction onto the broken one: the forearm mesh then points where the clip
    aims. A base whose hands mirror each other is left as Tripo animated it."""
    offset = right_hand_offset(arm)
    if offset <= MISPLACED_HAND:
        log(f"right hand joints mirror the left ones (off by {offset:.4f} heights): no forearm correction")
        return False
    bones = arm.data.bones
    elbow = bones["R_Forearm"].head_local
    broken = bones["R_Hand"].head_local - elbow
    real = real_right_wrist(arm) - elbow
    rest = bones["R_Forearm"].matrix_local.to_quaternion()
    correction = rest.inverted() @ real.rotation_difference(broken) @ rest
    log(f"right forearm correction {math.degrees(correction.angle):.1f} deg")
    for action in (bpy.data.actions["idle"], bpy.data.actions["walk"]):
        _apply_local_rotation(action, "R_Forearm", correction)
    return True


# A foot vertex this far under the floor in `idle` or `walk` is lifted by `floor_feet`.
FLOOR_TOL = 0.005
FOOT_BONES = {"L": ("L_Foot", "L_ToeBase"), "R": ("R_Foot", "R_ToeBase")}


def foot_vertices(mesh):
    """Per side, the indices of the vertices weighted most to that foot or its toes."""
    names = {g.index: g.name for g in mesh.vertex_groups}
    out = {"L": [], "R": []}
    for v in mesh.data.vertices:
        g = max(v.groups, key=lambda e: e.weight, default=None)
        for side, bones in FOOT_BONES.items():
            if g is not None and names[g.group] in bones:
                out[side].append(v.index)
    return out


def floor_feet(arm, mesh):
    """Tripo's idle and walk presets put the feet under the floor: on the male v3 base the right
    toes go 25 mm under it in idle and 49 mm in walk, and in walk a heel dips 15 mm as it lands
    (the legacy miner: toes 9 and 22 mm). On a base with `floor_feet`, every frame of both clips
    whose foot goes more than FLOOR_TOL under the floor has that foot pitched about its ankle,
    toes up or heel up, by the smallest whole degree that brings its lowest vertex back to the
    floor (or, if none does within 45, the one that comes closest). The ankle stays where it
    is, so the walk's ground speed does not change."""
    if not BASE.get("floor_feet"):
        return
    feet = foot_vertices(mesh)
    for clip in ("idle", "walk"):
        action = bpy.data.actions[clip]
        set_action(arm, action)
        f0, f1 = (round(f) for f in action.frame_range)
        worst_before, worst_after, turned, most = 0.0, 0.0, 0, 0
        for f in range(f0, f1 + 1):
            bpy.context.scene.frame_set(f)
            ev = mesh.evaluated_get(bpy.context.evaluated_depsgraph_get())
            for side, idx in feet.items():
                pb = arm.pose.bones[FOOT_BONES[side][0]]
                ankle = arm.matrix_world @ pb.head
                pts = [mesh.matrix_world @ ev.data.vertices[i].co for i in idx]
                low = min(p.z for p in pts)
                worst_before = min(worst_before, low)
                if low >= -FLOOR_TOL:
                    worst_after = min(worst_after, low)
                    continue
                toe = arm.matrix_world @ arm.pose.bones[FOOT_BONES[side][1]].head - ankle
                axis = Vector((toe.x, toe.y, 0)).normalized().cross(UP).normalized()  # + lifts the toes
                best = (low, 0)
                for deg in (d * sign for d in range(1, 46) for sign in (1, -1)):
                    q = Quaternion(axis, math.radians(deg))
                    m = min((q @ (p - ankle)).z + ankle.z for p in pts)
                    if m > best[0]:
                        best = (m, deg)
                    if m >= -FLOOR_TOL:
                        break
                worst_after = min(worst_after, best[0])
                if best[1]:
                    _turn_key(action, pb, f, Quaternion(axis, math.radians(best[1])))
                    turned += 1
                    most = max(most, abs(best[1]))
        log(f"{clip}: feet lowest {worst_before * 1000:.0f} mm under the floor; {turned} foot-frames"
            f" pitched (up to {most} deg), now {max(0.0, -worst_after) * 1000:.0f} mm at worst")


def _turn_key(action, pb, frame, world):
    """Turns pose bone `pb`'s rotation key at `frame` by the armature-space rotation `world`
    about its head (the bone is posed at `frame`)."""
    path = f'pose.bones["{pb.name}"].rotation_quaternion'
    curves = sorted((c for c in fcurves(action) if c.data_path == path), key=lambda c: c.array_index)
    if len(curves) != 4:
        sys.exit(f"build_dwarf: {action.name} has no quaternion keys for {pb.name}")
    k = next((i for i, kp in enumerate(curves[0].keyframe_points) if round(kp.co.x) == frame), None)
    if k is None:
        sys.exit(f"build_dwarf: {action.name}/{pb.name} has no key on frame {frame}")
    basis = Quaternion([c.keyframe_points[k].co.y for c in curves])
    above = pb.matrix.to_quaternion() @ basis.inverted()  # parent and rest rotation
    q = above.inverted() @ world @ above @ basis
    for i, c in enumerate(curves):
        kp = c.keyframe_points[k]
        for p in (kp.co, kp.handle_left, kp.handle_right):
            p.y = q[i]
    for c in curves:
        c.update()


def fcurves(action):
    """F-curves of an action, flat or in layered slots (Blender 4.4+)."""
    if getattr(action, "layers", None):
        return [c for layer in action.layers for strip in layer.strips
                for bag in strip.channelbags for c in bag.fcurves]
    return list(action.fcurves)


def _apply_local_rotation(action, bone, rotation, before=False):
    """Composes every rotation key of `bone` with `rotation`: after the key's own rotation (in
    the posed bone's frame), or `before` it (in the bone's rest frame, about its head)."""
    path = f'pose.bones["{bone}"].rotation_quaternion'
    curves = sorted((c for c in fcurves(action) if c.data_path == path), key=lambda c: c.array_index)
    if len(curves) != 4:
        sys.exit(f"build_dwarf: {action.name} has no quaternion keys for {bone}")
    counts = {len(c.keyframe_points) for c in curves}
    if len(counts) != 1:
        sys.exit(f"build_dwarf: {action.name}/{bone}: channels have different key counts")
    for k in range(counts.pop()):
        q = Quaternion([c.keyframe_points[k].co.y for c in curves])
        q = rotation @ q if before else q @ rotation
        for i, c in enumerate(curves):
            for p in (c.keyframe_points[k].co, c.keyframe_points[k].handle_left,
                      c.keyframe_points[k].handle_right):
                p.y = q[i]
    for c in curves:
        c.update()


def arms_out(arm):
    """Swings both upper arms out from the shoulders by the base's `arms_out` degrees through
    `idle` and `walk` (about the forward axis, before the clip's own rotation), so the hanging
    hands clear the hips by a worn tunic and belt instead of resting on the skin. Runs before
    the other clips are built from idle's first frame, so they start and end in the same pose."""
    degrees = BASE.get("arms_out")
    if not degrees:
        return
    for side, sign in (("L", 1), ("R", -1)):
        bone = arm.data.bones[f"{side}_Upperarm"]
        axis = (bone.matrix_local.to_3x3().inverted() @ FORWARD).normalized()
        turn = Quaternion(axis, math.radians(sign * degrees))
        for action in (bpy.data.actions["idle"], bpy.data.actions["walk"]):
            _apply_local_rotation(action, bone.name, turn, before=True)
    log(f"idle and walk: upper arms swung {degrees} deg out from the shoulders")


# --- 2. Tool bone and pickaxe -------------------------------------------------------------------

# The fist grip (`grip` "mesh"), in the rest pose: the handle crosses the fist from the pinky side to the thumb side,
# tilted GRIP_TILT degrees from square towards the fingertips (a hammer grip with the wrist
# turned down a little). `dig` turns R_Tool about its Z axis from there, like a wrist.
GRIP_TILT = 45.0
HANDLE_BELOW = 0.06  # model units of handle under the fist
HANDLE_ABOVE = 0.27  # model units from the fist to the head
WOOD = (0.86, 0.6, 0.33)
STEEL = (0.84, 0.88, 0.94)
BAND = (0.95, 0.72, 0.25)


def grip_frame(arm, mesh):
    """Rest-pose frame of the right hand's grip: origin where the handle goes, Y along the handle
    (towards the head), X the direction the pick's point faces, Z = X x Y. With `grip` from
    "mesh" (a closed fist) the origin is the centre of the fist's vertices and the handle is
    GRIP_TILT from square; from "palm" (an open hand) the handle lies across the palm at the
    fingers' roots, and `wrap_curls` closes the fingers round it."""
    wrist = real_right_wrist(arm)
    elbow = arm.data.bones["R_Forearm"].head_local
    along = (wrist - elbow).normalized()
    grip = BASE["grip"]
    if grip["from"] == "mesh":
        pts = [v.co for v in mesh.data.vertices
               if v.co.y < grip["below_y"] and (v.co - wrist).dot(along) > grip["past_wrist"]]
        if len(pts) < grip["min_vertices"]:
            sys.exit(f"build_dwarf: found only {len(pts)} right fist vertices")
        centre = sum(pts, Vector()) / len(pts)
        log(f"fist at {tuple(round(c, 3) for c in centre)}, {len(pts)} vertices")
        thumb = (FORWARD - FORWARD.dot(along) * along).normalized()  # thumbs forward at rest
        tilt = math.radians(90.0 - GRIP_TILT)
        handle = (math.cos(tilt) * thumb + math.sin(tilt) * along).normalized()
    elif grip["from"] == "palm":
        centre, handle = palm_grip(arm, "R", grip)
    else:
        sys.exit(f"build_dwarf: unknown grip {grip['from']!r}")
    # The point faces the way the head travels in the strike (the arm coming down from overhead
    # turns the handle towards the fingertips' side): square to the handle, on that side.
    point = (along - along.dot(handle) * handle).normalized()
    m = Matrix((point, handle, point.cross(handle))).transposed().to_4x4()
    m.translation = centre
    return m


# --- Finger curl --------------------------------------------------------------------------------

FINGERS = ("Thumb", "Index", "Mid", "Ring", "Pinky")


def palm_normal(arm, side):
    """Rest-pose normal of the hand `side`'s palm, from the fingers' roots; signed to face
    forward (the open hands of the bases with finger bones hang palm forward)."""
    bones = arm.data.bones
    across = bones[f"{side}_Index1"].head_local - bones[f"{side}_Pinky1"].head_local
    along = bones[f"{side}_Mid1"].head_local - bones[f"{side}_Hand"].head_local
    palm = across.cross(along).normalized()
    return -palm if palm.dot(FORWARD) < 0 else palm


def finger_curls(arm, side):
    """{bone: rest-local quaternion} of a full grip for the hand `side` ("L" or "R"), from
    BASE["finger_curl"]: each finger joint bends by its angle about the axis that turns the
    finger's rest direction towards the palm. Empty on a base without finger curl."""
    spec = BASE["finger_curl"]
    if not spec:
        return {}
    bones = arm.data.bones
    head = {n: bones[n].head_local for n in bones.keys()}
    palm = palm_normal(arm, side)
    out = {}
    for finger in FINGERS:
        angles = spec["thumb" if finger == "Thumb" else "fingers"]
        chain = [f"{side}_{finger}{k}" for k in (1, 2, 3)]
        for k, name in enumerate(chain):
            nxt = chain[k + 1] if k + 1 < len(chain) else None
            d = (head[nxt] - head[name]) if nxt else (head[name] - head[chain[k - 1]])
            axis = d.normalized().cross(palm).normalized()
            local = bones[name].matrix_local.to_3x3().inverted() @ axis
            out[name] = Quaternion(local.normalized(), math.radians(angles[k]))
    return out


def right_hold(arm):
    """Rest position of what the right hand holds on to in the climbs (the left one's is its
    mirror image): the fist R_Tool on a base whose fists are modelled closed; on a base with
    fingers, the middle of its curled fingers (finger_curl in full), the mean over the four
    fingers of each one's three joints and tip."""
    bones = arm.data.bones
    if RIGHT_HOLD == TOOL_BONE:
        return bones[TOOL_BONE].head_local
    curls = finger_curls(arm, "R")
    centres = []
    for finger in FINGERS[1:]:
        chain = [bones[f"R_{finger}{k}"] for k in (1, 2, 3)]
        m = chain[0].parent.matrix_local
        pts = []
        for b in chain:
            m = m @ (b.parent.matrix_local.inverted() @ b.matrix_local) @ curls[b.name].to_matrix().to_4x4()
            pts.append(m.translation.copy())
        tip_len = (chain[2].head_local - chain[1].head_local).length * 0.8
        pts.append(pts[-1] + (pts[-1] - pts[-2]).normalized() * tip_len)
        centres.append(sum(pts, Vector()) / len(pts))
    return sum(centres, Vector()) / len(centres)


# Radius of the pickaxe's handle where the hand holds it (`build_pickaxe`: 0.016 at the knob's
# neck to 0.019 under the head).
HANDLE_GRIP_RADIUS = 0.0164
# `wrap_curls`: model units of mean gap the thumb may give up to cross the handle squarely.
THUMB_SQUARE = 0.01


def palm_grip(arm, side, grip):
    """(centre, direction) of a handle held in the open hand `side`, at rest: across the palm in
    front of the four fingers' roots (`out` along the palm's normal from the mean of the roots,
    `forward` towards the fingertips), turned `tilt` degrees from straight across towards the
    fingertips, its head on the thumb's side."""
    bones = arm.data.bones
    palm = palm_normal(arm, side)
    roots = [bones[f"{side}_{f}1"].head_local for f in FINGERS[1:]]
    tips = bones[f"{side}_Mid1"].head_local - bones[f"{side}_Hand"].head_local
    tips = (tips - tips.dot(palm) * palm).normalized()
    across = bones[f"{side}_Index1"].head_local - bones[f"{side}_Pinky1"].head_local
    across = (across - across.dot(palm) * palm - across.dot(tips) * tips).normalized()
    t = math.radians(grip["tilt"])
    centre = sum(roots, Vector()) / len(roots) + palm * grip["out"] + tips * grip["forward"]
    log(f"handle across the {side} palm at {tuple(round(c, 3) for c in centre)}")
    return centre, (math.cos(t) * across + math.sin(t) * tips).normalized()


def wrap_curls(arm, mesh, side, tool):
    """{bone: rest-local quaternion} of the fingers of hand `side` closed round the handle whose
    rest frame is `tool` (Y along the handle), and per finger (swing, joint angles, mean gap).

    Each finger bends in one plane, towards the palm. Of the joint angles (in 3-degree steps up
    to the limits) that keep every segment out of the handle (its radius plus `squeeze` times
    that finger's own radius, measured on the mesh), it takes the one whose three segments come
    closest to it on average, so the finger hugs the handle rather than touching it with its
    tip only. The thumb first swings across the palm about the fingers' direction (opposition,
    in 10-degree steps), then bends the same way; it must end with its tip in front of the
    handle (the side away from the palm), crossing it as squarely as it can: thumb over."""
    grip = BASE["grip"]
    bones = arm.data.bones
    o, y = tool.translation, tool.col[1].to_3d().normalized()

    def off_axis(a, b):
        def d(p):
            v = p - o
            return (v - v.dot(y) * y).length
        return min(d(a.lerp(b, i / 6)) for i in range(7))

    names = {g.index: g.name for g in mesh.vertex_groups}
    radial = {}
    for v in mesh.data.vertices:
        g = max(v.groups, key=lambda e: e.weight, default=None)
        bone = bones.get(names[g.group]) if g else None
        if bone and bone.name.startswith(side + "_") and bone.name[-1] in "23":
            a, d = bone.head_local, (bone.tail_local - bone.head_local).normalized()
            radial.setdefault(bone.name[2:-1], []).append(((v.co - a) - (v.co - a).dot(d) * d).length)
    palm = palm_normal(arm, side)
    tips = bones[f"{side}_Mid1"].head_local - bones[f"{side}_Hand"].head_local
    tips = (tips - tips.dot(palm) * palm).normalized()

    def close(rest, axis, reach, limits, swing, score_of):
        """Best (score, [a1, a2, a3], points) bending `rest` about `axis`, then turning it all
        by `swing` about its root."""
        best = None
        root = rest[0]
        for a1 in range(0, limits[0] + 1, 3):
            q1 = Quaternion(axis, math.radians(a1))
            p1 = [root] + [root + q1 @ (p - root) for p in rest[1:]]
            s1 = [root] + [root + swing @ (p - root) for p in p1[1:]]
            g0 = off_axis(s1[0], s1[1]) - reach
            if g0 < 0:
                break
            for a2 in range(0, limits[1] + 1, 3):
                q2 = Quaternion(axis, math.radians(a2))
                p2 = p1[:2] + [p1[1] + q2 @ (p - p1[1]) for p in p1[2:]]
                s2 = s1[:2] + [root + swing @ (p - root) for p in p2[2:]]
                g1 = off_axis(s2[1], s2[2]) - reach
                if g1 < 0:
                    break
                for a3 in range(0, limits[2] + 1, 3):
                    q3 = Quaternion(axis, math.radians(a3))
                    tip = root + swing @ (p2[2] + q3 @ (p2[3] - p2[2]) - root)
                    g2 = off_axis(s2[2], tip) - reach
                    if g2 < 0:
                        break
                    pts = s2[:3] + [tip]
                    score = score_of((g0 + g1 + g2) / 3, pts)
                    if score is not None and (best is None or score < best[0]):
                        best = (score, [a1, a2, a3], pts)
        return best

    def thumb_score(gap, pts):
        tip = pts[3] - o
        if (tip - tip.dot(y) * y).dot(palm) <= 0:
            return None  # not over the front of the handle
        last = (pts[3] - pts[2]).normalized()
        return gap + THUMB_SQUARE * abs(last.dot(y))

    out, wrapped = {}, {}
    for finger in FINGERS:
        chain = [f"{side}_{finger}{k}" for k in (1, 2, 3)]
        rest = [bones[n].head_local.copy() for n in chain] + [bones[chain[2]].tail_local.copy()]
        reach = HANDLE_GRIP_RADIUS + grip["squeeze"] * sum(radial[finger]) / len(radial[finger])
        axis = (rest[1] - rest[0]).cross(palm).normalized()
        if finger == "Thumb":
            best, swing, turn = None, Quaternion(), 0
            for deg in range(-90, 91, 10):
                q = Quaternion(tips, math.radians(deg))
                b = close(rest, axis, reach, grip["thumb_limits"], q, thumb_score)
                if b is not None and (best is None or b[0] < best[0]):
                    best, swing, turn = b, q, deg
        else:
            swing, turn = Quaternion(), 0
            best = close(rest, axis, reach, grip["finger_limits"], swing, lambda gap, pts: gap)
        if best is None:
            sys.exit(f"build_dwarf: {side}_{finger} finds no way round the handle")
        pts = best[2]
        wrapped[finger] = (turn, best[1], sum(off_axis(pts[i], pts[i + 1]) for i in range(3)) / 3 - reach)
        for k, name in enumerate(chain):
            m = bones[name].matrix_local.to_3x3()
            q = Quaternion((m.inverted() @ axis).normalized(), math.radians(best[1][k]))
            if k == 0:  # the swing turns the whole thumb at its root
                q = (m.inverted() @ swing.to_matrix() @ m).to_quaternion() @ q
            out[name] = q
    return out, wrapped


def curl_fingers(arm, name, m_parent, base, grips, curls):
    """Armature-space matrix of finger bone `name` under its posed parent `m_parent`: its base
    (idle) local pose turned towards the full grip by the hand's grip amount (0 to 1). None if
    `name` is not a finger of a gripping hand."""
    side = name[0]
    if name not in curls.get(side, {}) or not grips.get(side):
        return None
    bone = arm.data.bones[name]
    loc, rot, scale = local_basis(arm, name, base).decompose()
    rot = rot.slerp(curls[side][name], grips[side])
    rest_rel = bone.parent.matrix_local.inverted() @ bone.matrix_local
    return m_parent @ rest_rel @ Matrix.LocRotScale(loc, rot, scale)


def add_tool_bone(arm, frame):
    bpy.context.view_layer.objects.active = arm
    bpy.ops.object.mode_set(mode="EDIT")
    eb = arm.data.edit_bones.new(TOOL_BONE)
    eb.parent = arm.data.edit_bones[TOOL_PARENT]
    eb.use_deform = False
    eb.head = frame.translation
    eb.tail = frame.translation + frame.col[1].to_3d() * 0.05
    eb.align_roll(frame.col[2].to_3d())
    bpy.ops.object.mode_set(mode="OBJECT")
    rest = arm.data.bones[TOOL_BONE].matrix_local.to_3x3()
    error = max((rest.col[i] - frame.col[i].to_3d()).length for i in range(3))
    if error > 1e-3:
        sys.exit(f"build_dwarf: {TOOL_BONE} rest frame is off by {error}")


def _material(name, rgb, rough):
    m = bpy.data.materials.new(name)
    m.use_nodes = True
    bsdf = m.node_tree.nodes["Principled BSDF"]
    bsdf.inputs["Base Color"].default_value = (*rgb, 1.0)
    bsdf.inputs["Roughness"].default_value = rough
    bsdf.inputs["Metallic"].default_value = 0.0
    return m


def build_pickaxe(arm):
    """A chunky low-poly pickaxe in R_Tool's frame (Y up the handle, X towards the point)."""
    bm = bmesh.new()
    wood = _material("pickaxe_wood", WOOD, 0.8)
    steel = _material("pickaxe_steel", STEEL, 0.35)
    band = _material("pickaxe_band", BAND, 0.5)

    def tube(points, radii, sides, mat_index, cap=True):
        rings = []
        for i, (p, r) in enumerate(zip(points, radii)):
            d = (points[min(i + 1, len(points) - 1)] - points[max(i - 1, 0)]).normalized()
            a = d.cross(Vector((0, 0, 1)))
            if a.length < 1e-6:
                a = d.cross(Vector((1, 0, 0)))
            a.normalize()
            b = d.cross(a)
            ring = []
            for k in range(sides):
                t = 2 * math.pi * (k + 0.5) / sides
                ring.append(bm.verts.new(p + r[0] * math.cos(t) * a + r[1] * math.sin(t) * b))
            rings.append(ring)
        for r0, r1 in zip(rings, rings[1:]):
            for k in range(sides):
                f = bm.faces.new((r0[k], r0[(k + 1) % sides], r1[(k + 1) % sides], r1[k]))
                f.material_index = mat_index
        if cap:
            for ring, flip in ((rings[0], True), (rings[-1], False)):
                if len(set(v.co.to_tuple(6) for v in ring)) > 2:
                    f = bm.faces.new(list(reversed(ring)) if flip else ring)
                    f.material_index = mat_index

    # Handle: slightly thicker towards the head, a knob at the end.
    h0, h1 = -HANDLE_BELOW, HANDLE_ABOVE
    tube([Vector((0, h0, 0)), Vector((0, h0 + 0.015, 0)), Vector((0, h1, 0))],
         [(0.021, 0.021), (0.016, 0.016), (0.019, 0.019)], 6, 0)  # see HANDLE_GRIP_RADIUS
    # Brass band under the head.
    tube([Vector((0, h1 - 0.05, 0)), Vector((0, h1 - 0.02, 0))],
         [(0.023, 0.023), (0.023, 0.023)], 6, 2)
    # Head: a socket block, a long curved point (+X) and a short flat chisel (-X), both bending
    # down towards the hand like a crescent.
    y = h1 - 0.005
    tube([Vector((-0.026, y, 0)), Vector((0.026, y, 0))], [(0.03, 0.026), (0.03, 0.026)], 4, 1)
    tube([Vector((0.024, y, 0)), Vector((0.08, y + 0.004, 0)), Vector((0.135, y - 0.012, 0)),
          Vector((0.175, y - 0.04, 0))],
         [(0.024, 0.02), (0.019, 0.016), (0.011, 0.01), (0.002, 0.002)], 4, 1)
    tube([Vector((-0.024, y, 0)), Vector((-0.07, y + 0.002, 0)), Vector((-0.1, y - 0.012, 0))],
         [(0.024, 0.02), (0.02, 0.018), (0.03, 0.006)], 4, 1)
    me = bpy.data.meshes.new("Pickaxe")
    bm.to_mesh(me)
    bm.free()
    for m in (wood, steel, band):
        me.materials.append(m)
    for p in me.polygons:
        p.use_smooth = False
    obj = bpy.data.objects.new("Pickaxe", me)
    bpy.context.scene.collection.objects.link(obj)
    # Parent to the tool bone, placed in its rest frame.
    arm.data.pose_position = "REST"
    bpy.context.view_layer.update()
    obj.parent = arm
    obj.parent_type = "BONE"
    obj.parent_bone = TOOL_BONE
    obj.matrix_parent_inverse = Matrix.Identity(4)
    bpy.context.view_layer.update()
    obj.matrix_world = arm.matrix_world @ arm.data.bones[TOOL_BONE].matrix_local
    bpy.context.view_layer.update()
    arm.data.pose_position = "POSE"
    log(f"pickaxe: {len(me.polygons)} faces, {sum(len(p.vertices) - 2 for p in me.polygons)} triangles")
    return obj


# --- 3. Dig clip ---------------------------------------------------------------------------------

# Each pose, per bone, on top of what its parents did, starting from the first idle frame:
# - a tuple: rotation in degrees about the model's X (forward), Y (left), Z (up) axes, in that
#   order, at the bone's head. Pitch about Y: positive leans a spine bone forward. Yaw about Z:
#   positive turns the front towards the left.
# - AIM: (x, y, z), the model-space direction from the bone's head to the next joint (for
#   R_Forearm: to the fist), reached by the smallest rotation. R_Forearm then rolls about itself
#   to keep the pickaxe swinging in a vertical plane facing forward.
# "wrist" turns the tool in the fist (degrees about R_Tool's Z; + turns the point down towards
# the forearm). Bones not listed keep their idle pose, so the feet stay planted.
AIM = "aim"
POSES = {
    "ready": {  # recovered: fist low at his right front, pick up and forward, clear of the beard
        "Waist": (0, 4, 0), "Spine01": (0, 3, 0), "Spine02": (0, 2, 0),
        "Head": (0, -2, 0),
        "R_Upperarm": (AIM, (0.15, -0.3, -0.95)), "R_Forearm": (AIM, (0.85, -0.35, -0.4)),
        "L_Upperarm": (AIM, (0.25, 0.15, -0.95)), "L_Forearm": (AIM, (0.5, 0.0, -0.85)),
        "wrist": 0,
    },
    "lift": {  # on the way up: the fist goes out by his right ear, outside the beard
        "Waist": (0, -2, -5), "Spine01": (0, -2, -4), "Spine02": (0, -2, -3),
        "NeckTwist01": (0, 2, 5), "Head": (0, 3, 5),
        "R_Upperarm": (AIM, (0.0, -0.8, 0.2)), "R_Forearm": (AIM, (0.05, -0.75, 0.65)),
        "L_Upperarm": (AIM, (0.5, 0.2, -0.85)), "L_Forearm": (AIM, (0.8, -0.05, -0.55)),
        "wrist": 0,
    },
    "raise": {  # fist up by the right of the helmet, pick head up and behind it
        "Waist": (0, -6, -10), "Spine01": (0, -6, -8), "Spine02": (0, -5, -6),
        "NeckTwist01": (0, 4, 10), "Head": (0, 6, 10),
        "R_Clavicle": (-8, 0, 0),
        "R_Upperarm": (AIM, (-0.05, -0.2, 1.0)), "R_Forearm": (AIM, (-0.2, -0.15, 1.0)),
        "L_Upperarm": (AIM, (0.75, 0.2, -0.6)), "L_Forearm": (AIM, (0.95, -0.1, -0.15)),
        "wrist": 0,
    },
    "cocked": {  # the top: further back, the beat before the strike
        "Waist": (0, -12, -14), "Spine01": (0, -10, -10), "Spine02": (0, -8, -8),
        "NeckTwist01": (0, 5, 12), "Head": (0, 7, 12),
        "R_Clavicle": (-10, 0, 0),
        "R_Upperarm": (AIM, (-0.3, -0.2, 0.95)), "R_Forearm": (AIM, (-0.5, -0.15, 0.85)),
        "L_Upperarm": (AIM, (0.8, 0.2, -0.55)), "L_Forearm": (AIM, (0.95, -0.15, -0.05)),
        "wrist": 0,
    },
    "strike": {  # mid swing: the upper arm leads, the forearm and pick trail (elbow flexed)
        "Waist": (0, 4, 0), "Spine01": (0, 4, 0), "Spine02": (0, 3, 0),
        "NeckTwist01": (0, 2, 4), "Head": (0, 2, 4),
        "R_Clavicle": (-6, 0, 0),
        "R_Upperarm": (AIM, (0.87, -0.05, 0.5)), "R_Forearm": (AIM, (0.34, 0.0, 0.94)),
        "L_Upperarm": (AIM, (0.3, 0.2, -0.95)), "L_Forearm": (AIM, (0.4, 0.0, -0.9)),
        "wrist": 0,
    },
    "impact": {
        "Waist": (0, 12, 6), "Spine01": (0, 10, 5), "Spine02": (0, 8, 4),
        "NeckTwist01": (0, 6, -4), "Head": (0, 8, -4),
        "R_Upperarm": (AIM, (0.45, 0.1, -0.9)), "R_Forearm": (AIM, (0.75, 0.15, -0.65)),
        "L_Upperarm": (AIM, (-0.45, 0.2, -0.85)), "L_Forearm": (AIM, (-0.2, 0.05, -1.0)),
        "wrist": 0,
    },
    "follow": {  # the hold on impact: settles a touch deeper
        "Waist": (0, 13, 6), "Spine01": (0, 11, 5), "Spine02": (0, 9, 4),
        "NeckTwist01": (0, 6, -4), "Head": (0, 8, -4),
        "R_Upperarm": (AIM, (0.42, 0.1, -0.92)), "R_Forearm": (AIM, (0.72, 0.15, -0.7)),
        "L_Upperarm": (AIM, (-0.5, 0.2, -0.82)), "L_Forearm": (AIM, (-0.25, 0.05, -1.0)),
        "wrist": 0,
    },
}
# Joint each aimed bone points at.
AIM_AT = {"R_Upperarm": "R_Forearm", "R_Forearm": TOOL_BONE,
          "L_Upperarm": "L_Forearm", "L_Forearm": "L_Hand"}
# (frame, pose, interpolation out of this key). 18 frames = 0.6 s; impact on frame 11.
TIMELINE = [
    (0, "ready", "BEZIER"),
    (3, "lift", "BEZIER"),
    (5, "raise", "BEZIER"),
    (8, "cocked", "LINEAR"),   # strike: 3 frames, accelerating through "strike"
    (10, "strike", "LINEAR"),
    (11, "impact", "LINEAR"),
    (13, "follow", "BEZIER"),  # hold
    (18, "ready", "BEZIER"),
]
IMPACT_FRAME = 11


def bone_order(arm):
    order, stack = [], [b for b in arm.data.bones if b.parent is None]
    while stack:
        b = stack.pop(0)
        order.append(b.name)
        stack.extend(b.children)
    return order


def base_pose(arm):
    """Armature-space matrices of every bone at the first frame of `idle`."""
    set_action(arm, bpy.data.actions["idle"])
    bpy.context.scene.frame_set(1)
    return {pb.name: pb.matrix.copy() for pb in arm.pose.bones}


def set_action(arm, action):
    if arm.animation_data is None:
        arm.animation_data_create()
    arm.animation_data.action = action
    if getattr(action, "slots", None):
        arm.animation_data.action_slot = action.slots[0]


def _rotate_at(m, head, rotation):
    return Matrix.Translation(head) @ rotation.to_matrix().to_4x4() @ Matrix.Translation(-head) @ m


def pose_matrices(arm, base, spec, order, grips=None, curls=None):
    new = {}
    for name in order:
        bone = arm.data.bones[name]
        m = base[name]
        if bone.parent:
            p = bone.parent.name
            m = new[p] @ base[p].inverted() @ m
            curled = curl_fingers(arm, name, new[p], base, grips, curls) if grips else None
            if curled is not None:
                new[name] = curled
                continue
        head = m.translation.copy()
        if name == TOOL_BONE:
            m = m @ Matrix.Rotation(math.radians(spec.get("wrist", 0.0)), 4, "Z")
        elif name in spec and spec[name][0] == AIM:
            carry = m @ base[name].inverted()  # where this bone's base pose has been taken
            at = carry @ base[AIM_AT[name]].translation
            m = _rotate_at(m, head, (at - head).rotation_difference(Vector(spec[name][1])))
            if name == "R_Forearm":
                m = _rotate_at(m, head, _sagittal_roll(m @ base[name].inverted() @ base[TOOL_BONE],
                                                       Vector(spec[name][1]).normalized()))
        elif name in spec:
            rx, ry, rz = (math.radians(a) for a in spec[name])
            m = _rotate_at(m, head, Euler((rx, ry, rz), "XYZ").to_quaternion())
        new[name] = m
    return new


def _sagittal_roll(tool, axis):
    """Roll about `axis` that turns the tool's swing-plane normal (its Z) onto the body's
    left-right axis, so the pick swings in a vertical plane facing forward."""
    z = tool.col[2].to_3d()
    want = -LEFT if z.dot(LEFT) < 0 else LEFT
    a = (z - z.dot(axis) * axis).normalized()
    b = (want - want.dot(axis) * axis).normalized()
    angle = math.atan2(a.cross(b).dot(axis), a.dot(b))
    return Quaternion(axis, angle)


def local_basis(arm, name, pose):
    bone = arm.data.bones[name]
    if bone.parent is None:
        return bone.matrix_local.inverted() @ pose[name]
    parent = bone.parent
    rest_rel = parent.matrix_local.inverted() @ bone.matrix_local
    return rest_rel.inverted() @ pose[parent.name].inverted() @ pose[name]


def add_tool_base(arm, base):
    """`base[TOOL_BONE]`: R_Tool has no keys in idle, its pose there is its rest, riding its
    parent (the fist or the hand)."""
    bones = arm.data.bones
    base[TOOL_BONE] = base[TOOL_PARENT] @ bones[TOOL_PARENT].matrix_local.inverted() @ bones[TOOL_BONE].matrix_local


def make_dig(arm, mesh):
    order = bone_order(arm)
    base = base_pose(arm)
    add_tool_base(arm, base)
    # The right hand holds the handle the whole strike (a base with fingers to curl).
    curls = {"R": {}}
    if BASE["grip"]["from"] == "palm":
        curls["R"], wrapped = wrap_curls(arm, mesh, "R", arm.data.bones[TOOL_BONE].matrix_local)
        for finger, (turn, angles, gap) in wrapped.items():
            log(f"R_{finger} closes on the handle: {f'swung {turn} deg across the palm, ' if turn else ''}"
                f"joints {angles} deg, {gap * 1000:.1f} mm off it on average")
    grips = {"R": 1.0} if curls["R"] else None
    action = bpy.data.actions.new("dig")
    set_action(arm, action)
    prev = {}
    for frame, pose_name, interp in TIMELINE:
        pose = pose_matrices(arm, base, POSES[pose_name], order, grips, curls)
        for name in order:
            pb = arm.pose.bones[name]
            loc, rot, scale = local_basis(arm, name, pose).decompose()
            if name in prev and prev[name].dot(rot) < 0:
                rot = -rot  # keep quaternion keys on one side for clean interpolation
            prev[name] = rot
            pb.rotation_mode = "QUATERNION"
            pb.location, pb.rotation_quaternion, pb.scale = loc, rot, Vector((1, 1, 1))
            for path in ("location", "rotation_quaternion", "scale"):
                pb.keyframe_insert(data_path=path, frame=frame, group=name)
    by_frame = {f: i for f, _, i in TIMELINE}
    for c in fcurves(action):
        for k in c.keyframe_points:
            k.interpolation = by_frame[round(k.co.x)]
            k.handle_left_type = k.handle_right_type = "AUTO_CLAMPED"
        c.update()
    log(f"dig: {DIG_FRAMES} frames ({DIG_FRAMES / FPS:.2f} s), impact at frame {IMPACT_FRAME}"
        f" ({IMPACT_FRAME / FPS:.3f} s)")
    return action


# --- 4. Climb clips --------------------------------------------------------------------------------

# The view scales the model to this height (dwarf_view.gd HEIGHT), so one game block (1 m) is
# model_height() / DWARF_HEIGHT_M model units. Written to dwarf_clips.json, which the view checks.
DWARF_HEIGHT_M = 1.15
# One climb clip = one sim move: CLIMB_UP_TICKS = 20 and CLIMB_DOWN_TICKS = 12 at 10 ticks per
# second (crates/sim/src/path.rs). The view seeks the clip by the move's progress, so a change
# there stretches the clip instead of breaking it.
CLIMB_UP_FRAMES = 60
CLIMB_DOWN_FRAMES = 36
# Ramp walk cycles (loops, in place like `walk`): frames per cycle at 30 fps. The view plays
# them at the rate whose planted foot keeps pace with the sim's ramp moves.
RAMP_UP_FRAMES = 26
RAMP_DOWN_FRAMES = 16
# Limb chains for the IK: root bone -> (middle bone, end joint, target channel, pole channel).
# Hands are placed by what they hold on to (`right_hold`): on the right RIGHT_HOLD (Tripo's
# R_Hand joint is not where the hand is), on the left "L_Fist", its mirror image carried by
# LEFT_TOOL_PARENT (not bones).
CHAINS = {
    "L_Upperarm": ("L_Forearm", "L_Fist", "hand_L", "elbow_L"),
    "R_Upperarm": ("R_Forearm", RIGHT_HOLD, "hand_R", "elbow_R"),
    "L_Thigh": ("L_Calf", "L_Foot", "foot_L", "knee_L"),
    "R_Thigh": ("R_Calf", "R_Foot", "foot_R", "knee_R"),
}
SPINE = ("Waist", "Spine01", "Spine02")


def monotone(keys, x):
    """Value at frame `x` of a scalar key list [(frame, value)], by monotone cubic interpolation
    (Fritsch-Carlson): smooth, never overshooting, flat at the ends and wherever two keys are
    equal, so a planted hand or foot stays exactly put between its keys."""
    xs = [k[0] for k in keys]
    ys = [k[1] for k in keys]
    if x <= xs[0]:
        return ys[0]
    if x >= xs[-1]:
        return ys[-1]
    n = len(xs)
    d = [(ys[i + 1] - ys[i]) / (xs[i + 1] - xs[i]) for i in range(n - 1)]
    m = [0.0] * n
    for i in range(1, n - 1):
        m[i] = 0.0 if d[i - 1] * d[i] <= 0 else (d[i - 1] + d[i]) / 2
    for i in range(n - 1):
        if d[i] == 0:
            m[i] = m[i + 1] = 0.0
    for i in range(n - 1):
        if d[i] != 0:
            a, b = m[i] / d[i], m[i + 1] / d[i]
            if a * a + b * b > 9:
                t = 3 / math.sqrt(a * a + b * b)
                m[i], m[i + 1] = t * a * d[i], t * b * d[i]
    i = max(j for j in range(n - 1) if xs[j] <= x)
    h = xs[i + 1] - xs[i]
    t = (x - xs[i]) / h
    t2, t3 = t * t, t * t * t
    return ((2 * t3 - 3 * t2 + 1) * ys[i] + (t3 - 2 * t2 + t) * h * m[i]
            + (-2 * t3 + 3 * t2) * ys[i + 1] + (t3 - t2) * h * m[i + 1])


def channel(keys, x):
    """`monotone` for scalars or vectors (component by component)."""
    if isinstance(keys[0][1], (int, float)):
        return monotone(keys, x)
    return Vector([monotone([(f, v[c]) for f, v in keys], x) for c in range(len(keys[0][1]))])


def two_bone(s, t, l1, l2, pole):
    """Elbow (or knee) position for a chain of lengths l1, l2 from `s` reaching for `t`, bent
    towards `pole`; and how far short of `t` the end stays when it is out of reach."""
    d = t - s
    dist = d.length
    reach = min(max(dist, abs(l1 - l2) + 1e-4), l1 + l2 - 1e-4)
    u = d / dist
    a = (l1 * l1 - l2 * l2 + reach * reach) / (2 * reach)
    h = math.sqrt(max(l1 * l1 - a * a, 0.0))
    p = pole - pole.dot(u) * u
    p.normalize()
    return s + u * a + p * h, max(0.0, dist - reach)


def base_poles(base):
    """Each limb's bend direction in the base pose: elbow or knee off the line root-to-end."""
    poles = {}
    for root, (mid, end, _, pole) in CHAINS.items():
        s, e, w = (base[n].translation for n in (root, mid, end))
        u = (w - s).normalized()
        p = (e - s) - (e - s).dot(u) * u
        poles[pole] = p.normalized()
    return poles


def climb_pose(arm, base, order, c, curls=None):
    """Armature-space matrices of every bone for one frame of a climb, from the evaluated
    channels `c`: hips offset and lean, spine and head pitch, hand and foot targets with their
    poles, toe pitch, and on a base with `curls` the hands' grip. In the world of the climb (the
    ledge fixed), not yet in place."""
    new, aim_at, short = {}, {}, {}
    grips = {s: c["grip_" + s] for s in "LR" if "grip_" + s in c} if curls else None
    for name in order:
        bone = arm.data.bones[name]
        m = base[name]
        if bone.parent:
            p = bone.parent.name
            m = new[p] @ base[p].inverted() @ m
            curled = curl_fingers(arm, name, new[p], base, grips, curls) if grips else None
            if curled is not None:
                new[name] = curled
                continue
        head = m.translation.copy()
        if name == "Hip":
            m = Matrix.Translation(c["hips"]) @ m
            head = m.translation.copy()
            m = _rotate_at(m, head, Quaternion(LEFT, math.radians(c["lean"])))
        elif name in SPINE:
            m = _rotate_at(m, head, Quaternion(LEFT, math.radians(c["spine"] / len(SPINE))))
        elif name == "Head":
            m = _rotate_at(m, head, Quaternion(LEFT, math.radians(c["head"])))
        elif name in CHAINS:
            mid, end, target, pole = CHAINS[name]
            carry = m @ base[name].inverted()
            l1 = (base[mid].translation - base[name].translation).length
            l2 = (base[end].translation - base[mid].translation).length
            elbow, short[target] = two_bone(head, c[target], l1, l2, c[pole])
            at = carry @ base[mid].translation
            m = _rotate_at(m, head, (at - head).rotation_difference(elbow - head))
            aim_at[mid] = (end, c[target])
        elif name in aim_at:
            end, target = aim_at[name]
            at = m @ base[name].inverted() @ base[end].translation
            m = _rotate_at(m, head, (at - head).rotation_difference(target - head))
        elif name in ("L_Foot", "R_Foot"):
            # Feet keep their base orientation in the world (flat), pitched toes-down by `toe`.
            rot = Quaternion(LEFT, math.radians(c["toe_" + name[0]])).to_matrix() @ base[name].to_3x3()
            m = Matrix.Translation(head) @ rot.to_4x4()
        new[name] = m
        if name == LEFT_TOOL_PARENT:
            new["L_Fist"] = m @ base[name].inverted() @ base["L_Fist"]
        if name == TOOL_PARENT and RIGHT_HOLD != TOOL_BONE:
            new[RIGHT_HOLD] = m @ base[name].inverted() @ base[RIGHT_HOLD]
    return new, short


def make_climb(arm, name, frames, keys_of, root_motion=True):
    """Keys every frame of a climb clip from `keys_of(base, block)`, its channels. The pose is
    built in the climb's world (ledge fixed, hips travelling one block over and one up or down),
    then moved back by the root path R (the hips' horizontal and vertical offset): the clip is
    in place, and the view moves the dwarf along R, synchronised with the clip, so hands and
    feet stay where the world pose put them. Returns R per frame in blocks, and the worst
    distance by which a hand or foot fell short of its target. Without `root_motion` (walk
    cycles) R is zero: the hips' offsets stay in the clip."""
    order = bone_order(arm)
    base = base_pose(arm)
    add_tool_base(arm, base)
    add_left_fist(arm, base)
    curls = {s: finger_curls(arm, s) for s in "LR"}
    curls = curls if curls["R"] else None
    block = model_height() / DWARF_HEIGHT_M
    keys = keys_of(base, block)
    keys.update({k: [(0, v), (frames, v)] for k, v in base_poles(base).items() if k not in keys})
    action = bpy.data.actions.new(name)
    set_action(arm, action)
    roots = {b.name for b in arm.data.bones if b.parent is None}
    root_path, worst = [], {}
    prev = {}
    for f in range(frames + 1):
        c = {k: channel(v, f) for k, v in keys.items()}
        world, short = climb_pose(arm, base, order, c, curls)
        for k, v in short.items():
            if v > worst.get(k, (0.0, 0))[0]:
                worst[k] = (v, f)
        if os.environ.get("CLIMB_DEBUG"):
            sh = world["R_Upperarm"].translation
            th = world["R_Thigh"].translation
            log(f"  {name} f{f}: " + " ".join(f"{k} {v * 1000:.0f}" for k, v in sorted(short.items()))
                + f" | R shoulder {tuple(round(x, 3) for x in sh)} hand_R target {tuple(round(x, 3) for x in c['hand_R'])}"
                + f" | R thigh {tuple(round(x, 3) for x in th)} foot_R {tuple(round(x, 3) for x in c['foot_R'])}")
        r = Vector((c["hips"].x, 0.0, c["hips"].z)) if root_motion else Vector()
        root_path.append([round(r.x / block, 5), round(r.z / block, 5)])
        pose = {n: (m if n in roots else Matrix.Translation(-r) @ m) for n, m in world.items()
                if n not in ("L_Fist", "R_Hold")}
        for bone in order:
            pb = arm.pose.bones[bone]
            loc, rot, scale = local_basis(arm, bone, pose).decompose()
            if bone in prev and prev[bone].dot(rot) < 0:
                rot = -rot
            prev[bone] = rot
            pb.rotation_mode = "QUATERNION"
            pb.location, pb.rotation_quaternion, pb.scale = loc, rot, Vector((1, 1, 1))
            for path in ("location", "rotation_quaternion", "scale"):
                pb.keyframe_insert(data_path=path, frame=f, group=bone)
    for fc in fcurves(action):
        for k in fc.keyframe_points:
            k.interpolation = "LINEAR"
        fc.update()
    misses = ", ".join(f"{k} {v * 1000:.0f} mm (frame {f})" for k, (v, f) in sorted(worst.items()) if v > 0.002)
    log(f"{name}: {frames} frames ({frames / FPS:.2f} s), root ends at {root_path[-1]} blocks;"
        f" out of reach: {misses or 'none'}")
    return root_path


def add_left_fist(arm, base):
    """`base["L_Fist"]`: the mirror image of the right hand's hold point (`right_hold`), carried
    by LEFT_TOOL_PARENT (the left forearm or hand); on a base with fingers also
    `base["R_Hold"]`, the right one, carried by TOOL_PARENT. Not bones; `climb_pose` places them
    with their carriers."""
    rest = arm.data.bones
    hold = right_hold(arm)
    fist = mirror(hold)
    base["L_Fist"] = base[LEFT_TOOL_PARENT] @ rest[LEFT_TOOL_PARENT].matrix_local.inverted() @ Matrix.Translation(fist)
    if RIGHT_HOLD != TOOL_BONE:
        base[RIGHT_HOLD] = (base[TOOL_PARENT] @ rest[TOOL_PARENT].matrix_local.inverted()
                            @ Matrix.Translation(hold))


def _carried(base):
    """Base positions of the joints the key lists place."""
    return {n: base[n].translation.copy() for n in ("Hip", "L_Fist", RIGHT_HOLD, "L_Foot", "R_Foot")}


def climb_up_keys(base, b):
    """Up one block (b model units): step to the wall, crouch, hop and catch the edge, feet
    scrabbling, pull up belly-first and press, right knee onto the edge, stand, step to the
    middle of the upper cell. Model space: +X forward (the wall's face at b/2, its top at b),
    +Y left, +Z up; feet start at the lower cell's centre."""
    # The belly reaches 0.23 in front of the hips: they stay 0.12 or less from the start (the
    # wall's face is at b/2 = 0.42) until the belly is over the edge; the upper body leans over
    # it from the waist (`spine`) so the short arms reach.
    hips = [(0, (0, 0, 0)), (8, (0.07, 0, -0.03)), (14, (0.1, 0, -0.08)), (15, (0.1, 0, -0.075)),
            (20, (0.14, 0, 0.39)),
            (25, (0.14, 0, 0.29)), (29, (0.15, 0, 0.34)), (33, (0.17, 0, 0.46)), (36, (0.2, 0, 0.52)),
            (39, (0.25, 0, 0.58)), (42, (0.3, 0, 0.62)), (44, (0.32, 0, 0.63)), (47, (0.42, 0, 0.72)),
            (53, (0.5, 0, b - 0.03)), (60, (b, 0, b))]
    at = {f: Vector(v) for f, v in hips}
    p = _carried(base)
    wl, fr = p["L_Fist"], p[RIGHT_HOLD]
    def hand(rest, side, f, d=(0, 0, 0)):
        return tuple(rest + at[f] + Vector((d[0], side * d[1], d[2])))
    mid = p["Hip"].y  # Tripo's idle stands 0.086 to the left of the origin
    g = BASE["climb_grab"]
    top = b + g["above_top"]  # fist centre on the ledge, knuckles up so they show over its edge
    def grab(side):
        return (g["forward"], mid + side * g["side"], top)  # wide of the head, so the fists read from behind
    def arm(rest, side):
        return [(0, tuple(rest)), (8, hand(rest, side, 8, (0.02, 0, 0))),
                (14, hand(rest, side, 14, (-0.12, 0.04, 0.05))), (17, (0.28, side * 0.2, 0.8)),
                (20, grab(side)), (44, grab(side)), (49, hand(rest, side, 47, (0.06, 0.02, 0.06))),
                (53, hand(rest, side, 53)), (60, tuple(rest + at[60]))]
    keys = {
        "hips": hips,
        "lean": [(0, 0), (8, 2), (14, 6), (20, 4), (25, 2), (29, 4), (33, 10), (36, 22), (39, 35), (42, 45), (44, 45), (47, 38),
                 (53, 8), (60, 0)],
        "spine": [(0, 0), (14, 6), (18, 20), (20, 35), (25, 32), (29, 34), (36, 32), (39, 28), (42, 15), (47, 10),
                  (53, 0), (60, 0)],
        "head": [(0, 0), (14, -20), (20, -10), (29, -12), (37, 0), (42, 10), (53, 0), (60, 0)],
        "hand_L": arm(wl, 1),
        "hand_R": arm(fr, -1),
        "elbow_L": [(0, None), (14, None), (18, (-0.3, 1, -0.5)), (37, (-0.3, 1, -0.5)), (42, (-1, 0.5, 0.3)),
                    (49, (-1, 0.5, 0.3)), (53, None), (60, None)],
        "elbow_R": [(0, None), (14, None), (18, (-0.3, -1, -0.5)), (37, (-0.3, -1, -0.5)), (42, (-1, -0.5, 0.3)),
                    (49, (-1, -0.5, 0.3)), (53, None), (60, None)],
        "foot_R": [(0, (0, 0, 0)), (3, (0.06, 0, 0.04)), (6, (0.12, 0, 0)), (15, (0.12, 0, 0)),
                   (19, (0.18, 0, 0.2)), (22, (0.26, 0, 0.36)), (25, (0.29, 0, 0.3)), (28, (0.29, 0, 0.4)),
                   (31, (0.28, 0, 0.34)), (36, (0.29, 0, 0.52)), (40, (0.3, 0, 0.74)), (43, (0.34, 0, b + 0.06)), (45, (0.5, 0, b)),
                   (54, (0.5, 0, b)), (56, (0.68, 0, b + 0.05)), (58, (b, 0, b)), (60, (b, 0, b))],
        "foot_L": [(0, (0, 0, 0)), (6, (0, 0, 0)), (9, (0.06, 0, 0.04)), (12, (0.12, 0, 0)), (15, (0.12, 0, 0)),
                   (19, (0.16, 0, 0.18)), (22, (0.24, 0, 0.34)), (25, (0.27, 0, 0.38)), (28, (0.29, 0, 0.3)),
                   (31, (0.28, 0, 0.4)), (36, (0.28, 0, 0.45)), (42, (0.28, 0, 0.6)), (46, (0.32, 0, b + 0.08)),
                   (50, (0.56, 0, b)), (55, (0.56, 0, b)), (57, (0.72, 0, b + 0.05)), (60, (b, 0, b))],
        "toe_L": [(0, 0), (16, 0), (20, 35), (42, 35), (48, 20), (51, 0), (60, 0)],
        "toe_R": [(0, 0), (16, 0), (20, 35), (40, 35), (45, 0), (60, 0)],
    }
    if BASE["finger_curl"]:  # the hands close on the ledge while they hold it
        hold = BASE["climb_grab"]["grip"]  # fingers hooked over the edge, not a fist
        keys["grip_L"] = keys["grip_R"] = [(0, 0.0), (17, 0.0), (20, hold), (44, hold), (48, 0.0), (60, 0.0)]
    return _finish_keys(keys, base, p)


def climb_down_keys(base, b):
    """Down one block: step to the edge, crouch, hop off, arms up for balance, land in a squat
    in the middle of the lower cell, stand. Same space as `climb_up_keys`; the edge at b/2, the
    lower floor at -b."""
    hips = [(0, (0, 0, 0)), (3, (0.05, 0, -0.03)), (8, (0.18, 0, -0.03)), (13, (0.22, 0, -0.09))]
    # Flight from frame 16: a parabola from the push-off to the landing contact at frame 26.
    for f in range(16, 27, 2):
        t = f - 16
        hips.append((f, (0.32 + 0.052 * t, 0, 0.03 + 0.01 * t - 0.0108 * t * t)))
    hips += [(29, (b, 0, -b - 0.14)), (36, (b, 0, -b))]
    at = {f: Vector(v) for f, v in hips}
    p = _carried(base)
    wl, fr = p["L_Fist"], p[RIGHT_HOLD]
    def hand(rest, side, f, d=(0, 0, 0)):
        return tuple(rest + at[f] + Vector((d[0], side * d[1], d[2])))
    def arms(rest, side):
        return [(0, tuple(rest)), (8, hand(rest, side, 8)), (13, hand(rest, side, 13, (-0.14, 0.05, 0.06))),
                (18, hand(rest, side, 18, (0.12, 0.08, 0.22))), (24, hand(rest, side, 24, (0.1, 0.1, 0.25))),
                (29, hand(rest, side, 29, (0.12, 0.04, 0.02))), (36, tuple(rest + at[36]))]
    keys = {
        "hips": hips,
        "lean": [(0, 0), (8, 5), (13, 20), (16, 10), (20, -5), (24, 5), (26, 15), (29, 25), (36, 0)],
        "spine": [(0, 0), (13, 10), (20, -5), (29, 12), (36, 0)],
        "head": [(0, 0), (8, 12), (13, 15), (20, 5), (29, 8), (36, 0)],
        "hand_L": arms(wl, 1),
        "hand_R": arms(fr, -1),
        "elbow_L": [(0, None), (16, None), (19, (-0.5, 1, -0.3)), (24, (-0.5, 1, -0.3)), (30, None), (36, None)],
        "elbow_R": [(0, None), (16, None), (19, (-0.5, -1, -0.3)), (24, (-0.5, -1, -0.3)), (30, None), (36, None)],
        "foot_R": [(0, (0, 0, 0)), (2, (0.1, 0, 0.05)), (5, (0.2, 0, 0)), (14, (0.2, 0, 0)),
                   (16, (0.27, 0, 0.06)), (19, (0.42, 0, 0.08)), (22, (0.6, 0, -0.35)), (25, (b - 0.02, 0, -b)), (36, (b, 0, -b))],
        "foot_L": [(0, (0, 0, 0)), (3, (0, 0, 0)), (5, (0.1, 0, 0.05)), (8, (0.2, 0, 0)), (14, (0.2, 0, 0)),
                   (16, (0.26, 0, 0.07)), (19, (0.4, 0, 0.1)), (22, (0.58, 0, -0.33)), (26, (b, 0, -b)), (36, (b, 0, -b))],
        "toe_L": [(0, 0), (14, 0), (16, 20), (19, 30), (24, 10), (26, 0), (36, 0)],
        "toe_R": [(0, 0), (14, 0), (16, 20), (19, 30), (24, 10), (25, 0), (36, 0)],
    }
    return _finish_keys(keys, base, p)


def ramp_walk_keys(up):
    """One loop of walking up (`up`) or down a ramp, in place on flat ground: the view lifts
    each foot onto the slope under it. Up: torso leant into the slope, long strides, knees
    lifted high, arms pumping with bent elbows, eyes up the slope. Down: weight back, hips low on
    bent knees, shorter steps that never leave the ground together, arms out to the sides for
    balance, eyes on the feet. Each foot is planted (sliding back at one steady speed, the
    ground speed) for `duty` of the loop and swings forward for the rest."""
    n = RAMP_UP_FRAMES if up else RAMP_DOWN_FRAMES
    duty = 0.58 if up else 0.56
    stride = BASE["ramp_stride"]["up" if up else "down"]  # how far a planted foot slides back, model units
    lift = 0.085 if up else 0.035
    drop, bob, sway = (0.045, 0.012, 0.012) if up else (0.07, 0.006, 0.008)

    def foot(phase):
        """Forward offset, height and toe pitch of a foot `phase` (0 to 1) into its loop."""
        if phase < duty:
            return stride / 2 - stride * phase / duty, 0.0, 0.0
        s = (phase - duty) / (1 - duty)
        ease = s * s * s * (s * (6 * s - 15) + 10)
        x = -stride / 2 + stride * ease
        z = lift * math.sin(math.pi * s ** (0.75 if up else 1.0))
        return x, z, (-14.0 if up else -6.0) * math.sin(math.pi * s)

    keys = {k: [] for k in ("hips", "lean", "spine", "head", "hand_L", "hand_R", "foot_L",
                            "foot_R", "toe_L", "toe_R")}
    return keys, n, duty, foot, (drop, bob, sway)


def _ramp_cycle(up):
    def keys_of(base, b):
        keys, n, duty, foot, (drop, bob, sway) = ramp_walk_keys(up)
        p = _carried(base)
        for f in range(n + 1):
            t = f / n
            mid = 2 * math.pi * (t - duty / 2)  # the left foot's mid-stance at 0
            hips = Vector((0.0, sway * math.cos(mid), -drop + bob * math.cos(2 * mid)))
            keys["hips"].append((f, tuple(hips)))
            keys["lean"].append((f, (13.0 + 1.5 * math.cos(2 * mid)) if up else -5.0))
            keys["spine"].append((f, 9.0 if up else -3.0))
            keys["head"].append((f, -7.0 if up else 13.0))
            for side, sign, phase in (("L", 1, t), ("R", -1, (t + 0.5) % 1.0)):
                x, z, toe = foot(phase)
                keys["foot_" + side].append((f, (x, 0.0, z)))
                keys["toe_" + side].append((f, toe))
                # The arm swings against the leg on its side.
                rest = p["L_Fist" if side == "L" else RIGHT_HOLD]
                if up:
                    d = Vector((0.05 - 0.45 * x, sign * 0.01, 0.09 + 0.25 * max(0.0, -x)))
                else:
                    d = Vector((0.03 - 0.12 * x, sign * 0.10, 0.11))
                keys["hand_" + side].append((f, tuple(rest + hips + d)))
        keys["elbow_L"] = [(0, (-1, 0.25, -0.3)), (n, (-1, 0.25, -0.3))] if up else \
            [(0, (-0.2, 1, -0.4)), (n, (-0.2, 1, -0.4))]
        keys["elbow_R"] = [(0, (-1, -0.25, -0.3)), (n, (-1, -0.25, -0.3))] if up else \
            [(0, (-0.2, -1, -0.4)), (n, (-0.2, -1, -0.4))]
        return _finish_keys(keys, base, p)
    return keys_of


def _finish_keys(keys, base, p):
    """Feet keys are offsets from the base ankles: make them positions. `None` poles mean the
    base pose's bend."""
    poles = base_poles(base)
    for side, bone in (("L", "L_Foot"), ("R", "R_Foot")):
        keys["foot_" + side] = [(f, tuple(p[bone] + Vector(v))) for f, v in keys["foot_" + side]]
    for pole in ("elbow_L", "elbow_R"):
        keys[pole] = [(f, tuple(poles[pole] if v is None else Vector(v).normalized())) for f, v in keys[pole]]
    return keys


def planted(keys_of, base, block, frames):
    """Frame ranges where each hand or foot target holds still (equal consecutive keys)."""
    keys = keys_of(base, block)
    out = {}
    for ch in ("hand_L", "hand_R", "foot_L", "foot_R"):
        spans = [[a[0], b[0]] for a, b in zip(keys[ch], keys[ch][1:])
                 if (Vector(a[1]) - Vector(b[1])).length < 1e-9 and b[0] > a[0]]
        out[ch] = spans
    return out


# --- 4b. Gesture clips (a base with a face rig) -------------------------------------------------

# Standing clips for the creator, in place, looping (first frame = last), built from idle's first
# frame like the others: three idles, `talk` (the creator layers the face's talk over it) and
# `listen`. Only on a base with a face rig: they turn the eyeballs, which lead every look (the
# head follows GESTURE_HEAD_LAG frames later). They must read at the game's zoom, where the
# dwarf is about 40 pixels tall: big, asymmetric silhouettes (an elbow out, a hand on the hip,
# the trunk arched or twisted), not small moves.
#
# Channels, per frame by monotone interpolation between keys (`channel`), in the base pose's
# model space (+X forward, +Y left, +Z up; the dwarf stands at y = the hips' y, about 0.08):
# - "hips": the Hip's offset; the feet stay planted (two-bone IK to their base positions);
# - a bone's name: its turn in degrees about the model's X (roll: + lifts its left side), Y
#   (pitch: + forward and down), Z (yaw: + towards his left), on top of what its parents did;
#   "eyes": (pitch, yaw) of both eyeballs;
# - "hand_L", "hand_R": the wrist, carried by the chest (Spine02), reached by two-bone IK with
#   "elbow_L", "elbow_R" (pole directions, carried by the chest);
# - "palm_L", "palm_R": the hand's fingers' direction and palm normal (6 numbers, carried by the
#   chest), interpolated as turns from the base pose's hand; the forearm rolls to take the
#   twist, the hand bends;
# - "grip_L", "grip_R": the fingers' curl towards a fist (0 to 1, `finger_curls`).
# Every idle also breathes (BREATH) so it never freezes.
GESTURE_CHEST = "Spine02"
GESTURE_HEAD_LAG = 3  # frames the head turns after the eyes
GESTURE_ARMS = {"L": ("L_Upperarm", "L_Forearm", "L_Hand"), "R": ("R_Upperarm", "R_Forearm", "R_Hand")}
GESTURE_LEGS = {"L": ("L_Thigh", "L_Calf", "L_Foot"), "R": ("R_Thigh", "R_Calf", "R_Foot")}
# Breathing: the chest's pitch (degrees) and the hips' sway (model units), whole cycles per loop
# (chest, sway), so the loop's seam stays smooth; their turning points never coincide.
BREATH = {"chest": 1.6, "sway": 0.004}
HIP_CLEAR = 0.035  # a fist on the hip: its grip point this far out from the skin (over a belt)
HEAD_CLEAR = 0.012  # the scratching fingers' grip point this far out from the scalp


def base_surface(arm, mesh):
    """BVH of the body in the base pose (idle's first frame), model space."""
    set_action(arm, bpy.data.actions["idle"])
    bpy.context.scene.frame_set(1)
    ev = mesh.evaluated_get(bpy.context.evaluated_depsgraph_get())
    me = ev.to_mesh()
    bvh = BVHTree.FromPolygons([mesh.matrix_world @ v.co for v in me.vertices], [p.vertices[:] for p in me.polygons])
    ev.to_mesh_clear()
    return bvh


def hand_frame(f, n):
    """Rotation whose columns are the fingers' direction, the palm's normal and their cross."""
    f = Vector(f).normalized()
    n = Vector(n)
    n = (n - n.dot(f) * f).normalized()
    return Matrix((f, n, f.cross(n))).transposed()


def base_palms(arm, base):
    """Per side, the base pose's hand: its fingers' direction and palm normal (6 numbers, the
    palm's side as `palm_normal` finds it at rest), and its grip point (`add_left_fist`)
    relative to the wrist."""
    out = {}
    hold = {"L": "L_Fist", "R": RIGHT_HOLD}
    for s in "LR":
        p = {n: base[f"{s}_{n}"].translation for n in ("Hand", "Mid1", "Index1", "Pinky1")}
        along = p["Mid1"] - p["Hand"]
        palm = (p["Index1"] - p["Pinky1"]).cross(along)
        rest = arm.data.bones[f"{s}_Hand"].matrix_local.to_3x3()
        side = base[f"{s}_Hand"].to_3x3() @ rest.inverted() @ palm_normal(arm, s)
        palm = palm if palm.dot(side) > 0 else -palm
        out[s] = (tuple(along.normalized()) + tuple(palm.normalized()), base[hold[s]].translation - p["Hand"])
    return out


def wrist_for(palms, side, grip_at, palm):
    """Wrist position that puts hand `side`'s grip point at `grip_at` with the hand turned to
    `palm` (base pose, model space)."""
    base_palm, grip = palms[side]
    turn = hand_frame(palm[:3], palm[3:]) @ hand_frame(base_palm[:3], base_palm[3:]).transposed()
    return tuple(Vector(grip_at) - turn @ grip)


def gesture_pose(arm, base, order, c, curls, palms):
    """Armature-space matrices of every bone for one frame of a gesture clip, from the evaluated
    channels `c` (see GESTURE_CHEST); `palms` from `base_palms`."""
    new = {}
    grips = {s: c.get("grip_" + s, 0.0) for s in "LR"} if curls else None
    chest = Matrix()
    aim = {}  # forearm or calf -> (end bone, target)
    turned = {}  # hand -> its rotation
    ends = {b[0]: s for s, b in GESTURE_ARMS.items()}
    legs = {b[0]: s for s, b in GESTURE_LEGS.items()}
    for name in order:
        bone = arm.data.bones[name]
        m = base[name]
        if bone.parent:
            p = bone.parent.name
            m = new[p] @ base[p].inverted() @ m
            curled = curl_fingers(arm, name, new[p], base, grips, curls) if grips else None
            if curled is not None:
                new[name] = curled
                continue
        head = m.translation.copy()
        if name == "Hip":
            m = Matrix.Translation(c["hips"]) @ m
            head = m.translation.copy()
        if name in ("L_Eyeball", "R_Eyeball") and "eyes" in c:
            pitch, yaw = c["eyes"]
            m = _rotate_at(m, head, Euler((0.0, math.radians(pitch), math.radians(yaw)), "XYZ").to_quaternion())
        if name in c:
            rx, ry, rz = (math.radians(a) for a in c[name])
            m = _rotate_at(m, head, Euler((rx, ry, rz), "XYZ").to_quaternion())
        if name in ends or name in legs:
            s = ends.get(name) or legs[name]
            mid, end = (GESTURE_ARMS if name in ends else GESTURE_LEGS)[s][1:]
            if name in ends:
                target = chest @ Vector(c["hand_" + s])
                pole = chest.to_3x3() @ Vector(c["elbow_" + s])
            else:
                target = base[end].translation
                pole = c["knee_" + s]
            l1 = (base[mid].translation - base[name].translation).length
            l2 = (base[end].translation - base[mid].translation).length
            elbow, _ = two_bone(head, target, l1, l2, pole)
            at = m @ base[name].inverted() @ base[mid].translation
            m = _rotate_at(m, head, (at - head).rotation_difference(elbow - head))
            aim[mid] = (end, target)
        elif name in aim:
            end, target = aim[name]
            at = m @ base[name].inverted() @ base[end].translation
            m = _rotate_at(m, head, (at - head).rotation_difference(target - head))
            s = name[0]
            if name == GESTURE_ARMS[s][1] and "palm_" + s in c:
                # The hand turned to its palm channel; the forearm rolls about itself to take the
                # twist, so the wrist only bends.
                hand = GESTURE_ARMS[s][2]
                r = Vector(c["palm_" + s])
                turn = Quaternion(r.normalized(), r.length) if r.length > 1e-9 else Quaternion()
                want = chest.to_3x3() @ turn.to_matrix() @ base[hand].to_3x3()
                carried = (m @ base[name].inverted() @ base[hand]).to_3x3()
                axis = (target - head).normalized()
                q = (want @ carried.inverted()).to_quaternion()
                if q.w < 0:
                    q = -q
                m = _rotate_at(m, head, Quaternion(axis, 2 * math.atan2(Vector(q[1:]).dot(axis), q.w)))
                turned[hand] = want
        elif name in turned:
            m = Matrix.Translation(head) @ turned[name].to_4x4()
        elif name in ("L_Foot", "R_Foot"):
            m = Matrix.Translation(head) @ base[name].to_3x3().to_4x4()
        new[name] = m
        if name == GESTURE_CHEST:
            chest = m @ base[name].inverted()
    return new


def _rotation_vector(m):
    q = m.to_quaternion()
    if q.w < 0:
        q = -q
    axis, angle = q.to_axis_angle()
    return axis * angle


def make_gesture(arm, mesh, name, frames, keys_of, breath=None):
    """Keys every frame of gesture clip `name` from `keys_of(base, palms, surface)`, its channel
    keys (see GESTURE_CHEST), every channel looping; `breath` (chest, sway) whole cycles of
    breathing on top (BREATH)."""
    order = bone_order(arm)
    surface = base_surface(arm, mesh)
    base = base_pose(arm)
    add_tool_base(arm, base)
    add_left_fist(arm, base)
    palms = base_palms(arm, base)
    curls = {s: finger_curls(arm, s) for s in "LR"}
    keys = keys_of(base, palms, surface)
    defaults = {"hips": (0.0, 0.0, 0.0)}
    for s, (_, _, hand) in GESTURE_ARMS.items():
        defaults["hand_" + s] = tuple(base[hand].translation)
    defaults.update({k: tuple(v) for k, v in base_poles(base).items()})
    for k, v in defaults.items():
        keys.setdefault(k, [(0, v), (frames, v)])
    for s in "LR":  # palms as turns from the base pose's hand (rotation vectors): no flips between keys
        if "palm_" + s in keys:
            was = hand_frame(palms[s][0][:3], palms[s][0][3:]).transposed()
            keys["palm_" + s] = [(f, tuple(_rotation_vector(hand_frame(v[:3], v[3:]) @ was))) for f, v in keys["palm_" + s]]
    for k, v in keys.items():
        ends = [x if isinstance(x, (int, float)) else tuple(x) for x in (v[0][1], v[-1][1])]
        if v[0][0] != 0 or v[-1][0] != frames or ends[0] != ends[1]:
            sys.exit(f"build_dwarf: {name}: channel {k} does not loop (keys from 0 to {frames}, first = last)")
    action = bpy.data.actions.new(name)
    set_action(arm, action)
    prev = {}
    for f in range(frames + 1):
        c = {k: channel(v, f) for k, v in keys.items()}
        if breath:
            t = 2 * math.pi * f / frames
            chest = BREATH["chest"] * math.sin(breath[0] * t)
            for b in ("Spine01", "Spine02"):
                c[b] = tuple(Vector(c.get(b, (0, 0, 0))) + Vector((0.0, -chest / 2, 0.0)))
            c["hips"] = c["hips"] + Vector((0.0, BREATH["sway"] * math.sin(breath[1] * t + 1.0), 0.0))
        pose = gesture_pose(arm, base, order, c, curls, palms)
        for bone in order:
            pb = arm.pose.bones[bone]
            loc, rot, scale = local_basis(arm, bone, pose).decompose()
            if bone in prev and prev[bone].dot(rot) < 0:
                rot = -rot
            prev[bone] = rot
            pb.rotation_mode = "QUATERNION"
            pb.location, pb.rotation_quaternion, pb.scale = loc, rot, Vector((1, 1, 1))
            for path in ("location", "rotation_quaternion", "scale"):
                pb.keyframe_insert(data_path=path, frame=f, group=bone)
    for fc in fcurves(action):
        for k in fc.keyframe_points:
            k.interpolation = "LINEAR"
        fc.update()
    log(f"{name}: {frames} frames ({frames / FPS:.2f} s)")


def _anchors(base, palms, surface):
    """Points the gesture keys are built on (base pose, model space): per side the shoulder,
    the rest wrist and palm; the fist-on-hip wrist and palm; the head-scratch wrist and palm."""
    a = {"mid": base["Hip"].translation.y}
    hip_z = base["Spine01"].translation.z - 0.03
    for s, sign in (("L", 1), ("R", -1)):
        a["shoulder_" + s] = base[f"{s}_Upperarm"].translation.copy()
        a["wrist_" + s] = tuple(base[f"{s}_Hand"].translation)
        a["palm_" + s] = palms[s][0]
        out = Vector((-0.15, sign, 0.0)).normalized()
        start = Vector((base["Spine01"].translation.x, a["mid"], hip_z))
        hit = surface.ray_cast(start, out)[0]
        if hit is None:
            sys.exit(f"build_dwarf: no hip under the {s} hand")
        palm = (0.25, 0.0, -1.0, 0.0, -sign, 0.0)  # fingers down, palm to the body: a fist on the hip
        a["hip_palm_" + s] = palm
        a["hip_wrist_" + s] = wrist_for(palms, s, hit + out * HIP_CLEAR, palm)
    skull = base["Head"].translation + Vector((0.04, 0.0, 0.09))
    d = Vector((-0.6, 0.7, 0.32)).normalized()  # behind and above the left ear, under a hat's brim
    hit = surface.ray_cast(skull, d)[0]
    if hit is None:
        sys.exit("build_dwarf: no scalp behind the left ear")
    up = (UP - UP.dot(d) * d).normalized()
    fingers = (up - 0.4 * FORWARD).normalized()
    a["scratch_palm"] = tuple(fingers) + tuple(-d)
    a["scratch_wrist"] = wrist_for(palms, "L", hit + d * HEAD_CLEAR, a["scratch_palm"])
    a["scratch_along"] = fingers
    return a


def _lag(keys, frames=GESTURE_HEAD_LAG):
    """The same keys `frames` later (the head after the eyes); the first and last stay put."""
    out = [keys[0]] + [(f + frames, v) for f, v in keys[1:-1]] + [keys[-1]]
    return out


def idle_scratch_keys(base, palms, surface):
    """Scratches behind his left ear: eyes up and away, the head tilts to the hand, the elbow
    goes up and out over the shoulder, weight on the right leg; then a glance to the right."""
    a = _anchors(base, palms, surface)
    log("gestures: scratch wrist at", tuple(round(c, 3) for c in a["scratch_wrist"]), "; fists on the hips, wrists at",
        tuple(round(c, 3) for c in a["hip_wrist_L"]), tuple(round(c, 3) for c in a["hip_wrist_R"]))
    w, sw = a["scratch_wrist"], Vector(a["scratch_wrist"])
    along = a["scratch_along"] * 0.012
    rub = [(26 + 6 * i, tuple(sw + along * (1 if i % 2 else -1))) for i in range(9)]
    rest_l, palm_l = a["wrist_L"], a["palm_L"]
    eyes = [(0, (0, 0)), (12, (-16, 16)), (30, (-12, 20)), (56, (-18, 14)), (80, (-6, 8)),
            (94, (2, -18)), (104, (2, -18)), (110, (0, 0)), (120, (0, 0))]
    head = [(0, (0, 0, 0)), (12, (-7, -8, 12)), (26, (-8, -6, 13)), (80, (-8, -6, 13)),
            (92, (0, 0, -4)), (104, (2, 2, -12)), (110, (0, 0, 0)), (120, (0, 0, 0))]
    return {
        "eyes": eyes,
        "Head": _lag(head),
        "NeckTwist01": _lag([(0, (0, 0, 0)), (12, (-4, 0, 6)), (80, (-4, 0, 6)), (104, (0, 0, -4)), (120, (0, 0, 0))]),
        "hips": [(0, (0, 0, 0)), (14, (0, -0.03, -0.006)), (84, (0, -0.03, -0.006)), (106, (0, 0, 0)), (120, (0, 0, 0))],
        "Waist": [(0, (0, 0, 0)), (14, (3, 0, 4)), (84, (3, 0, 4)), (106, (0, 0, 0)), (120, (0, 0, 0))],
        "Spine01": [(0, (0, 0, 0)), (14, (5, 2, 4)), (84, (5, 2, 4)), (106, (0, 0, 0)), (120, (0, 0, 0))],
        "L_Clavicle": [(0, (0, 0, 0)), (20, (24, 0, 0)), (80, (24, 0, 0)), (94, (0, 0, 0)), (120, (0, 0, 0))],
        "hand_L": [(0, rest_l), (10, tuple(Vector(rest_l) + Vector((0.02, 0.03, -0.01)))),
                   (17, tuple(a["shoulder_L"] + Vector((0.12, 0.05, 0.04)))), (24, w), *rub,
                   (84, tuple(sw + Vector((0.02, 0.04, -0.03)))), (90, tuple(a["shoulder_L"] + Vector((0.12, 0.05, 0.0)))),
                   (98, tuple(Vector(rest_l) + Vector((0.01, 0.01, 0.0)))),
                   (106, rest_l), (120, rest_l)],
        "palm_L": [(0, palm_l), (8, palm_l), (22, a["scratch_palm"]), (82, a["scratch_palm"]), (98, palm_l), (120, palm_l)],
        "grip_L": [(0, 0.0), (20, 0.55), (82, 0.55), (98, 0.0), (120, 0.0)],
        # The elbow's pole turns while the arm is long (it barely moves the elbow then), not
        # while it is folded (the elbow would swing through the shoulder); on the way up and down
        # the wrist passes in front of the shoulder, never in line with the pole.
        "elbow_L": [(0, tuple(base_poles(base)["elbow_L"])), (1, tuple(base_poles(base)["elbow_L"])), (9, (0.1, 1.0, 0.25)),
                    (96, (0.1, 1.0, 0.25)), (106, tuple(base_poles(base)["elbow_L"])), (120, tuple(base_poles(base)["elbow_L"]))],
        "hand_R": [(0, a["wrist_R"]), (20, tuple(Vector(a["wrist_R"]) + Vector((0.03, -0.02, 0.01)))),
                   (84, tuple(Vector(a["wrist_R"]) + Vector((0.03, -0.02, 0.01)))), (106, a["wrist_R"]), (120, a["wrist_R"])],
    }


def idle_stretch_keys(base, palms, surface):
    """A big stretch: fists up in a V over the head, the back arched and the head thrown back,
    a shiver at the top, then the arms swept down wide and the shoulders shaken loose."""
    a = _anchors(base, palms, surface)
    up = {}
    for s, sign in (("L", 1), ("R", -1)):
        sh = a["shoulder_" + s]
        up[s] = tuple(sh + Vector((-0.05, sign * 0.17, 0.23)))
        up[s + "2"] = tuple(sh + Vector((-0.06, sign * 0.19, 0.21)))
        up[s + "bent"] = tuple(sh + Vector((0.06, sign * 0.10, 0.06)))
        up[s + "wide"] = tuple(sh + Vector((-0.02, sign * 0.25, -0.05)))
    keys = {
        "eyes": [(0, (0, 0)), (10, (-14, 0)), (40, (-20, 0)), (62, (-22, 4)), (74, (-4, 0)), (92, (2, -10)),
                 (100, (2, 8)), (108, (0, 0)), (120, (0, 0))],
        "Head": _lag([(0, (0, 0, 0)), (10, (0, -6, 0)), (40, (0, -22, 0)), (62, (2, -24, 3)), (76, (0, -4, 0)),
                      (92, (6, 4, -6)), (100, (-6, 4, 6)), (108, (0, 0, 0)), (120, (0, 0, 0))]),
        "hips": [(0, (0, 0, 0)), (12, (0, 0, -0.012)), (36, (0.015, 0, 0.0)), (64, (0.015, 0, 0.0)),
                 (84, (0, 0, -0.008)), (104, (0, 0, 0)), (120, (0, 0, 0))],
        "Waist": [(0, (0, 0, 0)), (12, (0, 4, 0)), (36, (0, -7, 0)), (64, (0, -8, 0)), (80, (0, 2, 0)), (104, (0, 0, 0)), (120, (0, 0, 0))],
        "Spine01": [(0, (0, 0, 0)), (12, (0, 4, 0)), (36, (0, -8, 0)), (50, (2, -9, 0)), (58, (-2, -9, 0)),
                    (64, (0, -9, 0)), (80, (0, 2, 0)), (92, (4, 0, -6)), (100, (-4, 0, 6)), (108, (0, 0, 0)), (120, (0, 0, 0))],
        "Spine02": [(0, (0, 0, 0)), (12, (0, 3, 0)), (36, (0, -8, 0)), (64, (0, -9, 0)), (80, (0, 2, 0)), (104, (0, 0, 0)), (120, (0, 0, 0))],
    }
    for s, sign in (("L", 1), ("R", -1)):
        rest, palm = a["wrist_" + s], a["palm_" + s]
        top = (0.0, sign * 0.15, 1.0, 1.0, 0.0, 0.0)  # fingers up, palms forward
        keys["hand_" + s] = [(0, rest), (12, tuple(Vector(rest) + Vector((0.03, 0, 0.02)))), (24, up[s + "bent"]),
                             (38, up[s]), (50, up[s + "2"]), (58, up[s]), (64, up[s + "2"]), (80, up[s + "wide"]),
                             (96, tuple(Vector(rest) + Vector((0, sign * 0.03, 0.02)))), (108, rest), (120, rest)]
        keys["palm_" + s] = [(0, palm), (14, palm), (34, top), (66, top), (90, palm), (120, palm)]
        keys["grip_" + s] = [(0, 0.0), (24, 0.3), (38, 1.0), (66, 1.0), (82, 0.0), (120, 0.0)]
        keys[s + "_Clavicle"] = [(0, (0, 0, 0)), (24, (sign * 6, 0, 0)), (38, (sign * 16, 0, 0)), (66, (sign * 16, 0, 0)),
                                 (84, (0, 0, 0)), (94, (sign * 6, 0, 0)), (102, (0, 0, 0)), (120, (0, 0, 0))]
        rest_pole = tuple(base_poles(base)["elbow_" + s])
        keys["elbow_" + s] = [(0, rest_pole), (14, rest_pole), (26, (-0.4, sign * 1.0, 0.0)), (66, (-0.4, sign * 1.0, 0.0)),
                              (82, (-0.6, sign * 0.6, -0.4)), (104, rest_pole), (120, rest_pole)]
    return keys


def idle_look_keys(base, palms, surface):
    """Left fist on the hip, he looks around: far right with the trunk turning after the head,
    then far left, then up; the eyes lead every turn."""
    a = _anchors(base, palms, surface)
    eyes = [(0, (0, 0)), (12, (0, -24)), (22, (2, -16)), (34, (0, -22)), (46, (2, -14)),
            (54, (-2, 24)), (64, (0, 16)), (76, (-2, 22)), (86, (-20, 10)), (98, (-16, 4)), (106, (0, 0)), (120, (0, 0))]
    head = [(0, (0, 0, 0)), (12, (0, 0, -20)), (46, (2, 2, -22)), (54, (0, 0, 22)), (82, (-2, 0, 24)),
            (86, (0, -16, 8)), (100, (0, -16, 6)), (108, (0, 0, 0)), (120, (0, 0, 0))]
    trunk = [(0, (0, 0, 0)), (12, (0, 0, -14)), (46, (0, 0, -16)), (54, (0, 0, 14)), (82, (0, 0, 16)),
             (100, (0, -2, 4)), (110, (0, 0, 0)), (120, (0, 0, 0))]
    hip_l, hip_palm = a["hip_wrist_L"], a["hip_palm_L"]
    return {
        "eyes": eyes,
        "Head": _lag(head),
        "Spine02": _lag(trunk, 2 * GESTURE_HEAD_LAG),
        "Spine01": _lag(trunk, 3 * GESTURE_HEAD_LAG),
        "hips": [(0, (0, 0, 0)), (10, (0, 0.025, -0.004)), (110, (0, 0.025, -0.004)), (120, (0, 0, 0))],
        "hand_L": [(0, a["wrist_L"]), (4, a["wrist_L"]), (14, hip_l), (108, hip_l), (118, a["wrist_L"]), (120, a["wrist_L"])],
        "palm_L": [(0, a["palm_L"]), (4, a["palm_L"]), (14, hip_palm), (108, hip_palm), (118, a["palm_L"]), (120, a["palm_L"])],
        "grip_L": [(0, 0.0), (6, 0.0), (14, 1.0), (108, 1.0), (118, 0.0), (120, 0.0)],
        "elbow_L": [(0, tuple(base_poles(base)["elbow_L"])), (6, tuple(base_poles(base)["elbow_L"])), (14, (-0.6, 1.0, 0.0)),
                    (108, (-0.6, 1.0, 0.0)), (118, tuple(base_poles(base)["elbow_L"])), (120, tuple(base_poles(base)["elbow_L"]))],
        "hand_R": [(0, a["wrist_R"]), (30, tuple(Vector(a["wrist_R"]) + Vector((0.02, -0.02, 0.0)))),
                   (70, tuple(Vector(a["wrist_R"]) + Vector((-0.02, -0.02, 0.0)))), (120, a["wrist_R"])],
    }


def talk_keys(base, palms, surface):
    """Left fist on the hip, the right hand does the talking: palm up to the listener, a sweep
    out to the side, a chop on the accent, an open-handed shrug; the head nods on the beats and
    the eyes hold the listener, with one look away to think."""
    a = _anchors(base, palms, surface)
    sh = a["shoulder_R"]
    offer = tuple(sh + Vector((0.17, -0.10, -0.12)))
    sweep = tuple(sh + Vector((0.04, -0.25, -0.02)))
    chop_up = tuple(sh + Vector((0.10, -0.07, 0.12)))
    chop = tuple(sh + Vector((0.20, -0.07, -0.13)))
    shrug = tuple(sh + Vector((0.10, -0.20, -0.14)))
    palm_up = (1.0, -0.3, 0.1, 0.0, 0.0, 1.0)
    palm_side = (1.0, 0.0, 0.2, 0.0, 1.0, 0.0)  # a flat hand on edge, for the chop
    hip_l, hip_palm = a["hip_wrist_L"], a["hip_palm_L"]
    return {
        "eyes": [(0, (0, 0)), (40, (0, 0)), (46, (-10, 18)), (58, (-12, 16)), (64, (0, 0)), (96, (0, 0))],
        "Head": _lag([(0, (0, 4, 0)), (8, (0, 0, -4)), (16, (0, 7, -4)), (28, (2, 0, -8)), (34, (0, 2, 0)),
                      (40, (0, 9, 0)), (46, (-6, -6, 12)), (58, (-6, -6, 12)), (66, (0, 0, -6)), (76, (4, 6, -8)),
                      (86, (0, 0, 0)), (92, (0, 4, 0)), (96, (0, 4, 0))]),
        "Spine02": [(0, (0, 2, 0)), (16, (0, 4, -6)), (28, (0, 2, -10)), (40, (0, 6, -2)), (58, (0, 2, 4)),
                    (76, (0, 3, -8)), (96, (0, 2, 0))],
        "Spine01": [(0, (0, 2, 0)), (40, (0, 4, 0)), (76, (0, 2, -4)), (96, (0, 2, 0))],
        "hips": [(0, (0, 0.02, 0)), (96, (0, 0.02, 0))],
        "hand_L": [(0, hip_l), (96, hip_l)],
        "palm_L": [(0, hip_palm), (96, hip_palm)],
        "grip_L": [(0, 1.0), (96, 1.0)],
        "elbow_L": [(0, (-0.6, 1.0, 0.0)), (96, (-0.6, 1.0, 0.0))],
        "hand_R": [(0, offer), (12, offer), (24, sweep), (32, chop_up), (38, chop), (48, chop), (58, offer),
                   (72, shrug), (84, shrug), (96, offer)],
        "palm_R": [(0, palm_up), (24, palm_up), (32, palm_side), (48, palm_side), (58, palm_up), (96, palm_up)],
        "grip_R": [(0, 0.15), (32, 0.15), (38, 0.0), (48, 0.0), (58, 0.15), (96, 0.15)],
        "elbow_R": [(0, (-0.4, -1.0, -0.6)), (96, (-0.4, -1.0, -0.6))],
        "R_Clavicle": [(0, (0, 0, 0)), (72, (0, 0, 0)), (78, (-12, 0, 0)), (86, (0, 0, 0)), (96, (0, 0, 0))],
        "L_Clavicle": [(0, (0, 0, 0)), (72, (0, 0, 0)), (78, (10, 0, 0)), (86, (0, 0, 0)), (96, (0, 0, 0))],
    }


def listen_keys(base, palms, surface):
    """Both fists on the hips, weight on one leg: two slow nods with the eyes kept on the
    speaker, then a look towards the speaker at his right (eyes, head, trunk), held, and back."""
    a = _anchors(base, palms, surface)
    keys = {
        "eyes": [(0, (0, 0)), (10, (-6, 0)), (18, (-12, 0)), (26, (-4, 0)), (34, (-10, 0)), (42, (-2, 0)),
                 (52, (0, -26)), (62, (0, -18)), (92, (2, -18)), (98, (0, 0)), (120, (0, 0))],
        # The nods bow the chest more than the head: a big beard stays off the chest.
        "Head": _lag([(0, (0, 0, 0)), (10, (0, -4, 0)), (18, (0, 6, 0)), (26, (0, -3, 0)), (34, (0, 5, 0)),
                      (42, (0, 0, 0)), (52, (-6, -4, -20)), (92, (-6, -4, -22)), (100, (0, 0, 0)), (120, (0, 0, 0))]),
        "Spine02": _lag([(0, (0, 0, 0)), (10, (0, -2, 0)), (18, (0, 10, 0)), (26, (0, -2, 0)), (34, (0, 8, 0)), (42, (0, 0, 0)),
                         (52, (0, 0, -12)), (92, (0, 0, -13)), (104, (0, 0, 0)), (120, (0, 0, 0))], GESTURE_HEAD_LAG + 1),
        "Spine01": _lag([(0, (0, 0, 0)), (18, (0, 5, 0)), (26, (0, 0, 0)), (34, (0, 4, 0)), (42, (0, 0, 0)), (52, (0, 0, -8)),
                         (92, (0, 0, -8)), (104, (0, 0, 0)), (120, (0, 0, 0))], 2 * GESTURE_HEAD_LAG),
        "hips": [(0, (0, -0.025, -0.004)), (60, (0, -0.03, -0.006)), (120, (0, -0.025, -0.004))],
        "Waist": [(0, (-3, 0, 0)), (120, (-3, 0, 0))],
    }
    for s, sign in (("L", 1), ("R", -1)):
        keys["hand_" + s] = [(0, a["hip_wrist_" + s]), (120, a["hip_wrist_" + s])]
        keys["palm_" + s] = [(0, a["hip_palm_" + s]), (120, a["hip_palm_" + s])]
        keys["grip_" + s] = [(0, 1.0), (120, 1.0)]
        keys["elbow_" + s] = [(0, (-0.6, sign * 1.0, 0.0)), (120, (-0.6, sign * 1.0, 0.0))]
    return keys


# name -> (frames, keys, breathing cycles (chest, sway) or None). Paused (10 December 2026, a
# ready-made animation library is being tried instead): built only with `--gestures`, so the
# shipped male_v3.glb has none of them.
GESTURES = {
    "idle_scratch": (120, idle_scratch_keys, (3, 1)),
    "idle_stretch": (120, idle_stretch_keys, (2, 1)),
    "idle_look": (120, idle_look_keys, (3, 2)),
    "talk": (96, talk_keys, (2, 1)),
    "listen": (120, listen_keys, (3, 1)),
}


# --- 5. Walk speed, export ------------------------------------------------------------------------


def walk_ground_speed(arm, name="walk"):
    """Speed at which the planted foot slides back in the in-place walk (or another walk cycle,
    `name`), in model heights per second at the clip's own rate: the speed the dwarf must move
    over the ground for the feet not to slide. A foot is planted when its ankle is within 5 mm
    of its lowest point."""
    action = bpy.data.actions[name]
    set_action(arm, action)
    f0, f1 = (round(f) for f in action.frame_range)
    track = {"L": [], "R": []}
    for f in range(f0, f1 + 1):
        bpy.context.scene.frame_set(f)
        for side in track:
            p = arm.pose.bones[side + "_Foot"].head
            track[side].append((p.dot(FORWARD), p.z))
    speeds = []
    for samples in track.values():
        low = min(z for _, z in samples)
        for (x0, z0), (x1, z1) in zip(samples, samples[1:]):
            if z0 < low + 0.005 and z1 < low + 0.005:
                speeds.append(x0 - x1)
    speeds.sort()
    per_frame = speeds[len(speeds) // 2]
    height = model_height()
    speed = per_frame * FPS / height
    log(f"{name}: planted foot slides {per_frame * FPS:.3f} model units/s ({len(speeds)} samples),"
        f" {speed:.3f} heights/s")
    return speed


def model_height():
    mesh = next(o for o in bpy.data.objects if o.type == "MESH" and o.vertex_groups)
    zs = [v.co.z for v in mesh.data.vertices]
    return max(zs) - min(zs)


def export(arm, clips):
    os.makedirs(os.path.dirname(OUT_GLB), exist_ok=True)
    for action in bpy.data.actions:
        action.use_fake_user = True
    set_action(arm, bpy.data.actions["idle"])
    bpy.context.scene.frame_set(1)
    bpy.ops.export_scene.gltf(
        filepath=OUT_GLB,
        export_format="GLB",
        export_animations=True,
        export_animation_mode="ACTIONS",
        export_force_sampling=True,
        export_frame_range=False,
        export_anim_slide_to_zero=False,
        export_reset_pose_bones=True,
        export_rest_position_armature=True,
        export_def_bones=False,
        export_skins=True,
        export_influence_nb=4,
        # face_rig.paint_face repaints the texture of a base with a face: it is encoded anew.
        **({"export_image_quality": 95} if BASE.get("face") else {}),
        export_image_format="AUTO",
        export_materials="EXPORT",
        export_yup=True,
        export_apply=False,
        export_cameras=False,
        export_lights=False,
        export_extras=False,
    )
    with open(OUT_CLIPS, "w") as f:
        json.dump(clips, f, indent=2)
        f.write("\n")
    log("wrote", OUT_GLB, "and", OUT_CLIPS)


def main():
    log(f"base {BASE_ID}: {os.path.relpath(SOURCE, ROOT)}")
    arm = import_source()
    mesh = next(o for o in bpy.data.objects if o.type == "MESH" and o.vertex_groups)
    face = add_face(arm, mesh)
    fix_right_forearm(arm)
    floor_feet(arm, mesh)
    arms_out(arm)
    speed = walk_ground_speed(arm)
    add_tool_bone(arm, grip_frame(arm, mesh))
    build_pickaxe(arm)
    make_dig(arm, mesh)
    climbs = {}
    for name, frames, keys_of in (("climb_up", CLIMB_UP_FRAMES, climb_up_keys),
                                  ("climb_down", CLIMB_DOWN_FRAMES, climb_down_keys)):
        root = make_climb(arm, name, frames, keys_of)
        base = base_pose(arm)
        add_tool_base(arm, base)
        add_left_fist(arm, base)
        climbs[name] = {
            "length": frames / FPS,
            "fps": FPS,
            "root": root,
            "planted": planted(keys_of, base, model_height() / DWARF_HEIGHT_M, frames),
        }
    ramps = {}
    for name, up in (("ramp_up", True), ("ramp_down", False)):
        make_climb(arm, name, RAMP_UP_FRAMES if up else RAMP_DOWN_FRAMES, _ramp_cycle(up),
                   root_motion=False)
        ramps[name] = {"ground_speed_heights_per_second": round(walk_ground_speed(arm, name), 4)}
    gestures = {}
    if face is not None and "--gestures" in sys.argv:  # paused: see GESTURES
        for name, (frames, keys_of, breath) in GESTURES.items():
            make_gesture(arm, mesh, name, frames, keys_of, breath)
        gestures = {"face_talk": ["talk"],
                    "_gestures_about": "Standing clips (build_dwarf.py GESTURES); the creator turns the "
                                       "face's talk on while a clip in face_talk plays."}
    export(arm, {
        "_about": BASE["clips_about"],
        "height_m": DWARF_HEIGHT_M,
        "dig": {"length": DIG_FRAMES / FPS, "impact": IMPACT_FRAME / FPS},
        "walk": {"ground_speed_heights_per_second": round(speed, 4)},
        "climb_up": climbs["climb_up"],
        "climb_down": climbs["climb_down"],
        "ramp_up": ramps["ramp_up"],
        "ramp_down": ramps["ramp_down"],
        "_climb_about": "root: per frame, the dwarf's offset from the start cell in blocks "
                        "(along its facing, up); planted: frame spans where a hand (hand_L, "
                        "hand_R: the fist) or foot target holds still.",
        "tool_bone": TOOL_BONE,
        **gestures,
    })
    if face is not None:
        path = os.path.join(ROOT, BASE["face"]["out"])
        with open(path, "w") as f:
            json.dump(face, f, indent=1)
            f.write("\n")
        log("wrote", path)


def add_face(arm, mesh):
    """On a base with a `face` spec, the face rig (face_rig.py): its bones appended to the
    armature and the face weighted to them, before any clip is built (the clips key the new bones
    at rest). Returns the face JSON to write, or None."""
    spec = BASE.get("face")
    if not spec:
        return None
    me = mesh.data
    bvh = BVHTree.FromPolygons([v.co for v in me.vertices], [p.vertices[:] for p in me.polygons])
    lm = face_rig.add_face(arm, mesh, spec, bvh)
    return face_rig.face_json(arm, lm, f"Written by tools/blender/build_dwarf.py --base {BASE_ID} "
                              "(face_rig.py); read by the character creator (face_layer.gd).")


if __name__ == "__main__":
    main()
