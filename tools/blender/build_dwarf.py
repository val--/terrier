"""Builds a dwarf base's GLB and clips JSON from Tripo's rigged, animated download. Headless, never
opens the Blender UI (see docs/dwarves.md "Dwarf model"):

    blender -b --factory-startup -P tools/blender/build_dwarf.py                    # the game's miner
    blender -b --factory-startup -P tools/blender/build_dwarf.py -- --base male_v3  # another base

The bases, their files and the constants that depend on their bodies are in dwarf_bases.py; the
game's miner (`legacy`) builds godot/models/dwarf.glb and godot/models/dwarf_clips.json. Reads
the base's 04-retarget/model.glb (left untouched), then:
1. corrects Tripo's right forearm keys in `idle` when its right-hand joints are
   misplaced (detected, see `fix_right_forearm`), lifts the toes under the floor and, on a base
   with `arms_out`, swings the arms out from the hips (see `floor_feet`, `arms_out`);
2. adds a zero-weight bone `R_Tool` in the right hand's grip and a low-poly pickaxe on it;
3. adds `dig`, a hand-keyed pickaxe strike lasting one sim hit interval and looping;
4. adds `climb_up` and `climb_down`, hand-keyed one-block climbs lasting the sim's climb moves,
   posed by two-bone IK on hand and foot targets around a ledge (see `make_climb`), and the
   ramp walk cycles, and on a base with `ladder`, `ladder`, a loop of climbing the game's ladder
   hand over hand (see `ladder_keys`); on a base with open hands, the right hand's fingers wrap the pickaxe's
   handle through `dig` (see `wrap_curls`) and the hands close on the ledge in `climb_up` (see
   `finger_curls`);
5. on a base with `carry`, adds `carry_stone` and `carry_log`, held right-arm poses for haulers
   (the item on the right shoulder, the right fist holding it), and the zero-weight bones
   `Carry_Stone` and `Carry_Log` the items hang on, carried by that fist (see
   `make_carries`);
6. exports one GLB with the clips `idle`, `walk`, `dig`, `climb_up`, `climb_down`, `ramp_up`,
   `ramp_down`, `run` (and `ladder` and the carries where built), and writes the clips JSON: the dig clip's length and impact time, the
   gaits' ground speeds (measured from their feet), each climb's length, root path and planted
   frames, and any ladder loop's length, rise, distance from the ladder and planted frames.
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
    if "idle" not in bpy.data.actions:
        sys.exit("build_dwarf: the source has no 'idle' clip")
    if "walk" in bpy.data.actions:  # ours is made here (GAITS)
        bpy.data.actions.remove(bpy.data.actions["walk"])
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
    the side and backwards, in idle (the arm the owner saw sticking out).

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
    for action in (bpy.data.actions["idle"],):
        _apply_local_rotation(action, "R_Forearm", correction)
    return True


# A foot vertex this far under the floor in `idle` is lifted by `floor_feet`.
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
    """Tripo's idle preset puts the feet under the floor: on the male v3 base the right toes go
    25 mm under it (the legacy miner: 9 mm). On a base with `floor_feet`, every frame of it
    whose foot goes more than FLOOR_TOL under the floor has that foot pitched about its ankle,
    toes up or heel up, by the smallest whole degree that brings its lowest vertex back to the
    floor (or, if none does within 45, the one that comes closest). The ankle stays where it
    is."""
    if not BASE.get("floor_feet"):
        return
    feet = foot_vertices(mesh)
    for clip in ("idle",):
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


def plant_idle(arm):
    """Tripo's `idle` slides the feet up to 5 cm along the floor while the hips stand still. On a base
    with `idle_still` they stay where its first frame has them, the legs bent to reach."""
    if not BASE.get("idle_still"):
        return
    action = bpy.data.actions["idle"]
    set_action(arm, action)
    f0, f1 = (round(f) for f in action.frame_range)
    first, slid, posed = {}, 0.0, {}
    for f in range(f0, f1 + 1):
        bpy.context.scene.frame_set(f)
        for s in "LR":
            pelvis, thigh, calf, foot, toe = legs = [arm.data.bones[f"{s}_Thigh"].parent.name] + [
                f"{s}_{n}" for n in ("Thigh", "Calf", "Foot", "ToeBase")]
            m = {n: arm.pose.bones[n].matrix.copy() for n in legs}
            still = first.setdefault(s, m)
            goal = still[foot].translation
            slid = max(slid, (m[foot].translation - goal).length)
            a, b, c = (m[n].translation for n in (thigh, calf, foot))
            knee, _ = two_bone(a, goal, (b - a).length, (c - b).length, still[calf].translation - still[thigh].translation.lerp(goal, 0.5))
            new = {pelvis: m[pelvis]}
            new[thigh] = _rotate_at(m[thigh], a, (b - a).rotation_difference(knee - a))
            carried = new[thigh] @ m[thigh].inverted()
            new[calf] = carried @ m[calf]
            new[calf] = _rotate_at(new[calf], knee, (carried @ c - knee).rotation_difference(goal - knee))
            new[foot] = Matrix.LocRotScale(goal, still[foot].to_quaternion(), None)
            new[toe] = still[toe]
            for n in legs[1:]:
                posed.setdefault(n, []).append(local_basis(arm, n, new).to_quaternion())
    for n, turns in posed.items():
        curves = [c for c in fcurves(action) if c.data_path == f'pose.bones["{n}"].rotation_quaternion']
        for i in range(1, len(turns)):
            if turns[i].dot(turns[i - 1]) < 0:
                turns[i] = -turns[i]
        for c in curves:
            for k in c.keyframe_points:
                for p in (k.co, k.handle_left, k.handle_right):
                    p.y = turns[round(k.co.x) - f0][c.array_index]
            c.update()
    log(f"idle: feet that slid up to {slid * 1000:.0f} mm held where they stand")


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
    `idle` (about the forward axis, before the clip's own rotation), so the hanging
    hands clear the hips by a worn tunic and belt instead of resting on the skin. Runs before
    the other clips are built from idle's first frame, so they start and end in the same pose."""
    degrees = BASE.get("arms_out")
    if not degrees:
        return
    for side, sign in (("L", 1), ("R", -1)):
        bone = arm.data.bones[f"{side}_Upperarm"]
        axis = (bone.matrix_local.to_3x3().inverted() @ FORWARD).normalized()
        turn = Quaternion(axis, math.radians(sign * degrees))
        for action in (bpy.data.actions["idle"],):
            _apply_local_rotation(action, bone.name, turn, before=True)
    log(f"idle: upper arms swung {degrees} deg out from the shoulders")


# Where along the forearm (0 the elbow, 1 the wrist) the skin follows each of its bones wholly, blended
# in between: the two twist bones Tripo's rig has but leaves without weight, then the hand.
TWIST_CHAIN = ((0.2, "Forearm"), (0.5, "ForearmTwist01"), (0.8, "ForearmTwist02"), (1.05, "Hand"))


def twist_weights(arm, mesh):
    """On a base with `forearm_twist`: shares what each vertex gives its forearm and hand along
    TWIST_CHAIN. Tripo's clips turn the hand nearly 90 degrees about the forearm (thumb ahead), all of
    it at the wrist, where the skin creased; `spread_twist` spreads it over these bones."""
    if not BASE.get("forearm_twist"):
        return
    bones = arm.data.bones
    index = {g.name: g.index for g in mesh.vertex_groups}
    for side in "LR":
        chain = [(t, f"{side}_{name}") for t, name in TWIST_CHAIN]
        for _, name in chain:
            if name not in index:
                index[name] = mesh.vertex_groups.new(name=name).index
        elbow = bones[f"{side}_Forearm"].head_local
        d = bones[f"{side}_Hand"].head_local - elbow
        own = {index[f"{side}_Forearm"], index[f"{side}_Hand"]}
        for v in mesh.data.vertices:
            total = sum(g.weight for g in v.groups if g.group in own)
            if total <= 0:
                continue
            t = min(max((v.co - elbow).dot(d) / d.length_squared, chain[0][0]), chain[-1][0])
            share = {name: max(0.0, 1.0 - min(abs(t - a) / abs(b - a) for b in near if (b - a) * (t - a) >= 0))
                     for k, (a, name) in enumerate(chain)
                     for near in [[chain[j][0] for j in (k - 1, k + 1) if 0 <= j < len(chain)]]
                     if any((b - a) * (t - a) >= 0 for b in near)}
            for _, name in chain:
                w = total * share.get(name, 0.0)
                if w > 1e-6:
                    mesh.vertex_groups[index[name]].add([v.index], w, "REPLACE")
                else:
                    mesh.vertex_groups[index[name]].remove([v.index])
    log("forearms: skin shared with their twist bones")


def spread_twist(arm):
    """In every clip, a third of the hand's turn about the forearm on each twist bone (the second hangs
    on the first), so the wrist keeps the last third. The hand itself does not move."""
    if not BASE.get("forearm_twist"):
        return
    bones = arm.data.bones
    for action in list(bpy.data.actions):
        set_action(arm, action)
        f0, f1 = map(round, action.frame_range)
        for f in range(f0, f1 + 1):
            bpy.context.scene.frame_set(f)
            for side in "LR":
                d = (bones[f"{side}_Hand"].head_local - bones[f"{side}_Forearm"].head_local).normalized()
                q = arm.pose.bones[f"{side}_Hand"].matrix_basis.to_quaternion()
                axis = bones[f"{side}_Hand"].matrix_local.to_3x3().inverted() @ d
                angle = 2 * math.atan2(Vector((q.x, q.y, q.z)).dot(axis), q.w)
                angle = (angle + math.pi) % math.tau - math.pi
                for k in ("1", "2"):
                    pb = arm.pose.bones[f"{side}_ForearmTwist0{k}"]
                    own = bones[pb.name].matrix_local.to_3x3().inverted() @ d
                    pb.rotation_mode = "QUATERNION"
                    pb.rotation_quaternion = Quaternion(own, angle / 3)
                    pb.keyframe_insert(data_path="rotation_quaternion", frame=f, group=pb.name)
    log("hands' turn spread over the forearms' twist bones")


def relax_hands(arm):
    """On a base with `relaxed` hands: `idle` holds each finger as modelled, bent that much
    of a full grip (`finger_curls`). Tripo's own keys fold the thumb into the palm, which creases
    the skin, and hook the fingers. Runs before the other clips are built from idle's first pose."""
    relaxed = BASE.get("relaxed")
    if not relaxed:
        return
    for side in "LR":
        for name, full in finger_curls(arm, side).items():
            q = Quaternion().slerp(full, relaxed[name[2:-1]])
            for action in (bpy.data.actions["idle"],):
                path = f'pose.bones["{name}"].rotation_quaternion'
                for c in fcurves(action):
                    if c.data_path == path:
                        for k in c.keyframe_points:
                            for p in (k.co, k.handle_left, k.handle_right):
                                p.y = q[c.array_index]
                        c.update()
    log("idle: fingers relaxed")


# --- 2. Tool bone and pickaxe -------------------------------------------------------------------

# The fist grip (`grip` "mesh"), in the rest pose: the handle crosses the fist from the pinky side to the thumb side,
# tilted GRIP_TILT degrees from square towards the fingertips (a hammer grip with the wrist
# turned down a little). `dig` turns R_Tool about its Z axis from there, like a wrist.
GRIP_TILT = 45.0
HANDLE_BELOW = BASE.get("dig", {}).get("below", 0.06)  # model units of handle under the (right) fist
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


def hand_holds(arm, mesh):
    """How both hands hold the handle in a two-handed dig: ({side: finger curls}, {side: the handle's
    frame in that hand's own space}: Y towards the pick's head, X where the fingers point)."""
    bones = arm.data.bones
    curls, holds = {}, {}
    for side in "LR":
        if side == "R":
            frame = bones[TOOL_BONE].matrix_local
        else:
            centre, handle = palm_grip(arm, side, BASE["grip"])
            along = bones["L_Mid1"].head_local - bones["L_Hand"].head_local
            frame = _tool_frame(centre, handle, along)
        curls[side], _ = wrap_curls(arm, mesh, side, frame)
        holds[side] = bones[side + "_Hand"].matrix_local.inverted() @ frame
    return curls, holds


def _tool_frame(at, handle, point):
    y = Vector(handle).normalized()
    x = Vector(point)
    x = (x - x.dot(y) * y).normalized()
    m = Matrix((x, y, x.cross(y))).transposed().to_4x4()
    m.translation = Vector(at)
    return m


def two_hand_pose(arm, base, order, c, curls, holds):
    """Armature-space matrices of every bone for one frame of the two-handed dig, from its channels
    `c` (dwarf_bases.py `dig`), and how far each hand stays from its place on the handle. The pickaxe
    is placed first; the hands go where it is held, the arms follow, the feet stay put, off idle's by `feet`. The right hand
    slides `slide` up the handle from its usual place, towards the head."""
    tool = _tool_frame(c["at"], c["handle"], c["point"])
    left = tool @ Matrix.Translation((0, -BASE["dig"]["left"], 0)) @ Matrix.Rotation(math.radians(c["left_roll"]), 4, "Y")
    right = tool @ Matrix.Translation((0, c.get("slide", 0.0), 0))
    hands = {"R": right @ holds["R"].inverted(), "L": left @ holds["L"].inverted()}
    new, knees, short = {}, {}, {}
    for name in order:
        bone = arm.data.bones[name]
        m = base[name]
        side, part = name[0], name[2:]
        if bone.parent:
            p = bone.parent.name
            m = new[p] @ base[p].inverted() @ m
            curled = curl_fingers(arm, name, new[p], base, {"L": 1.0, "R": 1.0}, curls)
            if curled is not None:
                new[name] = curled
                continue
        head = m.translation.copy()
        if name == "Hip":
            m = Matrix.Translation(c["hips"]) @ m
            m = _rotate_at(m, m.translation.copy(), Quaternion(LEFT, math.radians(c["lean"])))
        elif name in SPINE:
            m = _rotate_at(m, head, Quaternion(UP, math.radians(c["twist"] / len(SPINE)))
                           @ Quaternion(LEFT, math.radians(c["spine"] / len(SPINE))))
        elif name == "Head":
            m = _rotate_at(m, head, Quaternion(UP, math.radians(c["turn"])) @ Quaternion(LEFT, math.radians(c["head"])))
        elif part == "Clavicle":  # the shoulder brought forward, or up
            fore, up = c["shoulder_" + side]
            sign = -1 if side == "L" else 1
            m = _rotate_at(m, head, Quaternion(UP, math.radians(sign * fore)) @ Quaternion(Vector((1, 0, 0)), math.radians(-sign * up)))
        elif part in ("Upperarm", "Thigh"):
            mid, end = (side + "_Forearm", side + "_Hand") if part == "Upperarm" else (side + "_Calf", side + "_Foot")
            goal = hands[side].translation if part == "Upperarm" else base[end].translation + Vector(BASE["dig"]["feet"][side])
            pole = Vector(c["elbow_" + side]) if part == "Upperarm" else c["knee_" + side]
            l1 = (base[mid].translation - base[name].translation).length
            l2 = (base[end].translation - base[mid].translation).length
            bend, short[end] = two_bone(head, goal, l1, l2, pole)
            at = m @ base[name].inverted() @ base[mid].translation
            m = _rotate_at(m, head, (at - head).rotation_difference(bend - head))
            knees[mid] = (end, goal)
        elif name in knees:
            end, goal = knees[name]
            at = m @ base[name].inverted() @ base[end].translation
            m = _rotate_at(m, head, (at - head).rotation_difference(goal - head))
        elif name == TOOL_BONE:
            m = tool.copy()
        elif part == "Hand":
            m = Matrix.Translation(head) @ hands[side].to_3x3().normalized().to_4x4()
        elif part == "Foot":
            m = Matrix.Translation(head) @ base[name].to_3x3().to_4x4()
        new[name] = m
    return new, short


def make_two_handed_dig(arm, mesh):
    order = bone_order(arm)
    base = base_pose(arm)
    add_tool_base(arm, base)
    curls, holds = hand_holds(arm, mesh)
    knees = {"knee_" + s: base_poles_of_legs(base)[s] for s in "LR"}
    keys = BASE["dig"]["keys"]
    channels = {k: [(f, Vector(v[k]) if isinstance(v[k], tuple) else v[k]) for f, v in keys] for k in keys[0][1]}
    action = bpy.data.actions.new("dig")
    set_action(arm, action)
    prev, worst = {}, 0.0
    for frame in range(DIG_FRAMES + 1):
        c = {k: channel(v, frame) for k, v in channels.items()}
        pose, short = two_hand_pose(arm, base, order, {**c, **knees}, curls, holds)
        worst = max(worst, *short.values())
        key_pose(arm, order, pose, prev, frame)
    for c in fcurves(action):
        for k in c.keyframe_points:
            k.interpolation = "LINEAR"
    log(f"dig: two hands on the handle, {DIG_FRAMES} frames, a hand or foot at most {worst * 1000:.1f} mm short")
    return action


def base_poles_of_legs(base):
    out = {}
    for s in "LR":
        a, e = (base[f"{s}_{n}"].translation for n in ("Thigh", "Foot"))
        u = (e - a).normalized()
        # Knees bend forward, a little out.
        p = Vector((1.0, 0.25 if s == "L" else -0.25, 0.0))
        out[s] = (p - p.dot(u) * u).normalized()
    return out


def key_pose(arm, order, pose, prev, frame):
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


def make_dig(arm, mesh):
    if "dig" in BASE:
        return make_two_handed_dig(arm, mesh)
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
        key_pose(arm, order, pose, prev, frame)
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

# The rig scales the model to MODEL_HEIGHT_M, what he wears and holds is made for that; the game draws him SIZE of
# it (dwarf_view.gd), so that with his hat on he stands under a ceiling one block up. One game block (1 m) is
# model_height() / DWARF_HEIGHT_M model units. Both heights are written to dwarf_clips.json, which the view checks.
MODEL_HEIGHT_M = 1.15
SIZE = 0.75
DWARF_HEIGHT_M = MODEL_HEIGHT_M * SIZE
# One climb clip = one sim move: CLIMB_UP_TICKS = 20 and CLIMB_DOWN_TICKS = 12 at 10 ticks per
# second (crates/sim/src/path.rs). The view seeks the clip by the move's progress, so a change
# there stretches the clip instead of breaking it.
CLIMB_UP_FRAMES = 60
CLIMB_DOWN_FRAMES = 36
# Ramp walk cycles (loops, in place like `walk`): frames per cycle at 30 fps. The view plays
# them at the rate whose planted foot keeps pace with the sim's ramp moves.
RAMP_UP_FRAMES = 26
RAMP_DOWN_FRAMES = 32
# The gaits `_gait` makes: the walk, the run (hurrying on the flat) and the trot down a ramp: `frames` a
# loop (played about twice as fast), the share of it a foot is down (`duty`; under a half both leave the
# ground in turn: far a loop, so few steps a second), how far it slides back meanwhile (model units) and
# how far behind the ankle's place standing the middle of that is (`back`; below zero, ahead: on legs this short, a foot left far behind reads as dragged), the
# toes' lift as the heel lands (`heel`, degrees) and the heel's as it leaves (`roll`), how high the ankle
# passes, how low the hips go, how much they rise over a foot (`bob`; running, between two) and sway, the
# body's lean, chest and head, the shoulders' turn, and the arms (degrees): the upper arm's middle, its
# swing, the elbow's bend, and how far out the hands are.
WALK_FRAMES = 40
RUN_FRAMES = 36
GAITS = {
    "walk": {"frames": WALK_FRAMES, "duty": 0.45, "stride": 0.34, "back": 0.0, "heel": 14.0, "roll": 25.0, "flick": 1.0, "lift": 0.05,
             "drop": 0.030, "bob": -0.004, "sway": 0.012, "lean": 3.0, "spine": 1.0, "head": -2.0, "twist": 6.0,
             "arm": -8.0, "swing": 24.0, "elbow": 26.0, "out": 0.035},
    "run": {"frames": RUN_FRAMES, "duty": 0.28, "stride": 0.32, "back": -0.003, "heel": 0.0, "roll": 22.0, "flick": 1.1, "lift": 0.10,
            "drop": 0.050, "bob": -0.02, "sway": 0.008, "twist": 7.0,
            "lean": 6.0, "spine": 5.0, "head": -6.0, "arm": -28.0, "swing": 30.0, "elbow": 85.0, "out": 0.02},
    "ramp_down": {"frames": RAMP_DOWN_FRAMES, "duty": 0.33, "stride": 0.30, "back": -0.008, "heel": 0.0, "roll": 24.0,
                  "lift": 0.08, "drop": 0.06, "bob": -0.012, "sway": 0.008, "twist": 7.0,
                  "lean": -4.0, "spine": -2.0, "head": 11.0, "arm": -14.0, "swing": 18.0,
                  "elbow": 70.0, "out": 0.07},
}
# Of a foot's time down: flat from the first share, once the heel has landed, to the second, then rolling
# onto its ball. And the heel's end behind the ankle, model units.
FLAT = (0.22, 0.60)
HEEL_BACK = 0.062
TOE_LONG = 0.062  # and the toes' ahead of the ball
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


def hand_turned(arm, side, palm, tips):
    """Rotation, from rest, of the hand `side` whose palm faces `palm` and whose fingers point at `tips`."""
    def frame(n, along):
        n = Vector(n).normalized()
        along = Vector(along)
        along = (along - along.dot(n) * n).normalized()
        return Matrix((n, along, n.cross(along))).transposed()
    bones = arm.data.bones
    rest = frame(palm_normal(arm, side), bones[f"{side}_Mid1"].head_local - bones[f"{side}_Hand"].head_local)
    return frame(palm, tips) @ rest.transposed()


def climb_pose(arm, base, order, c, curls=None):
    """Armature-space matrices of every bone for one frame of a climb, from the evaluated
    channels `c`: hips offset and lean, spine and head pitch (and, when given, the spine's
    `twist` about the vertical), hand and foot targets with their poles, toe pitch, and on a base
    with `curls` the hands' grip. With `palm_L`, `tips_L` (and R) a hand is turned that way, its hold
    point still on its target; without, it follows the forearm. In the world of the climb (the
    ledge fixed), not yet in place."""
    new, aim_at, turned, short = {}, {}, {}, {}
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
            if "twist" in c:  # only the ladder loop turns the shoulders (left forward when > 0)
                m = _rotate_at(m, head, Quaternion(UP, math.radians(c["twist"] / len(SPINE))))
        elif name == "Head":
            m = _rotate_at(m, head, Quaternion(LEFT, math.radians(c["head"])))
        elif name in CHAINS:
            mid, end, target, pole = CHAINS[name]
            carry = m @ base[name].inverted()
            goal, side = c[target], name[0]
            if target[:4] == "hand" and "palm_" + side in c:
                end, wrist = side + "_Hand", arm.data.bones[side + "_Hand"].head_local
                turned[end] = hand_turned(arm, side, c["palm_" + side], c["tips_" + side])
                hold = right_hold(arm)
                goal = goal - turned[end] @ ((hold if side == "R" else mirror(hold)) - wrist)
            l1 = (base[mid].translation - base[name].translation).length
            l2 = (base[end].translation - base[mid].translation).length
            elbow, short[target] = two_bone(head, goal, l1, l2, c[pole])
            at = carry @ base[mid].translation
            m = _rotate_at(m, head, (at - head).rotation_difference(elbow - head))
            aim_at[mid] = (end, goal)
        elif name in aim_at:
            end, target = aim_at[name]
            at = m @ base[name].inverted() @ base[end].translation
            m = _rotate_at(m, head, (at - head).rotation_difference(target - head))
        elif name in turned:
            m = Matrix.Translation(head) @ (turned[name] @ bone.matrix_local.to_3x3()).to_4x4()
        elif name in ("L_Foot", "R_Foot"):
            # Feet keep their base orientation in the world (flat), pitched toes-down by `toe`.
            rot = Quaternion(LEFT, math.radians(c["toe_" + name[0]])).to_matrix() @ base[name].to_3x3()
            m = Matrix.Translation(head) @ rot.to_4x4()
        elif name in ("L_ToeBase", "R_ToeBase") and "ball_" + name[0] in c:
            m = _rotate_at(m, head, Quaternion(LEFT, math.radians(-c["ball_" + name[0]])))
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
    # it from the waist (`spine`) so the short arms reach. The places are those by a block SIZE as high: the edge
    # is `far` farther and `up` higher than that one, and he steps nearer and hops higher by as much.
    up = b * (1 - SIZE)
    far = up / 2
    # The edge is over his head: he hops from BACK farther off, straight up, and leans over once his head is past it.
    BACK = 0.13
    hips = [(0, (0, 0, 0)), (8, (0.07 + 0.6 * far - BACK / 2, 0, -0.03)), (14, (0.1 + far - BACK, 0, -0.08)),
            (15, (0.1 + far - BACK, 0, -0.075)), (18, (0.1 + far - 0.6 * BACK, 0, 0.27 + 0.7 * up)),
            (20, (0.14 + far, 0, 0.39 + up)),
            (25, (0.14 + far, 0, 0.29 + up)), (29, (0.15 + far, 0, 0.34 + up)), (33, (0.17 + far, 0, 0.46 + up)),
            (36, (0.2 + far, 0, 0.52 + up)), (39, (0.25 + far, 0, 0.58 + up)), (42, (0.3 + far, 0, 0.62 + up)),
            (44, (0.32 + far, 0, 0.63 + up)), (47, (0.42 + far, 0, 0.72 + up)),
            (53, (0.5 + far, 0, b - 0.03)), (60, (b, 0, b))]
    at = {f: Vector(v) for f, v in hips}
    p = _carried(base)
    wl, fr = p["L_Fist"], p[RIGHT_HOLD]
    def hand(rest, side, f, d=(0, 0, 0)):
        return tuple(rest + at[f] + Vector((d[0], side * d[1], d[2])))
    mid = p["Hip"].y  # Tripo's idle stands 0.086 to the left of the origin
    g = BASE["climb_grab"]
    top = b + g["above_top"]  # fist centre on the ledge, knuckles up so they show over its edge
    def grab(side):
        return (g["forward"] + far, mid + side * g["side"], top)  # wide of the head, so the fists read from behind
    def arm(rest, side):
        return [(0, tuple(rest)), (8, hand(rest, side, 8, (0.02, 0, 0))),
                (14, hand(rest, side, 14, (-0.12, 0.04, 0.05))), (17, (0.28 + far, side * 0.2, 0.8 + 0.7 * up)),
                (20, grab(side)), (44, grab(side)), (49, hand(rest, side, 47, (0.06, 0.02, 0.06))),
                (53, hand(rest, side, 53)), (60, tuple(rest + at[60]))]
    keys = {
        "hips": hips,
        "lean": [(0, 0), (8, 2), (14, 4), (17, -4), (20, 4), (25, 2), (29, 4), (33, 10), (36, 22), (39, 35), (42, 45), (44, 45), (47, 38),
                 (53, 8), (60, 0)],
        "spine": [(0, 0), (14, 4), (17, 0), (20, 35), (25, 32), (29, 34), (36, 32), (39, 28), (42, 15), (47, 10),
                  (53, 0), (60, 0)],
        "head": [(0, 0), (14, -20), (20, -10), (29, -12), (37, 0), (42, 10), (53, 0), (60, 0)],
        "hand_L": arm(wl, 1),
        "hand_R": arm(fr, -1),
        "elbow_L": [(0, None), (14, None), (18, (-0.3, 1, -0.5)), (37, (-0.3, 1, -0.5)), (42, (-1, 0.5, 0.3)),
                    (49, (-1, 0.5, 0.3)), (53, None), (60, None)],
        "elbow_R": [(0, None), (14, None), (18, (-0.3, -1, -0.5)), (37, (-0.3, -1, -0.5)), (42, (-1, -0.5, 0.3)),
                    (49, (-1, -0.5, 0.3)), (53, None), (60, None)],
        "foot_R": [(0, (0, 0, 0)), (3, (0.06 + (far - BACK) / 2, 0, 0.05)), (6, (0.12 + far - BACK, 0, 0)), (15, (0.12 + far - BACK, 0, 0)),
                   (19, (0.18 + far - BACK, 0, 0.2 + 0.8 * up)), (22, (0.23 + far, 0, 0.36 + up)), (25, (0.26 + far, 0, 0.3 + up)),
                   (28, (0.26 + far, 0, 0.4 + up)), (31, (0.27 + far, 0, 0.34 + up)), (36, (0.28 + far, 0, 0.52 + up)),
                   (40, (0.3 + far, 0, 0.74 + up)), (43, (0.34 + far, 0, b + 0.06)), (45, (0.5 + far, 0, b)),
                   (54, (0.5 + far, 0, b)), (56, (0.5 * (0.5 + far + b), 0, b + 0.05)), (58, (b, 0, b)), (60, (b, 0, b))],
        "foot_L": [(0, (0, 0, 0)), (6, (0, 0, 0)), (9, (0.06 + (far - BACK) / 2, 0, 0.05)), (12, (0.12 + far - BACK, 0, 0)), (15, (0.12 + far - BACK, 0, 0)),
                   (19, (0.16 + far - BACK, 0, 0.18 + 0.8 * up)), (22, (0.21 + far, 0, 0.34 + up)), (25, (0.24 + far, 0, 0.38 + up)),
                   (28, (0.26 + far, 0, 0.3 + up)), (31, (0.26 + far, 0, 0.4 + up)), (36, (0.28 + far, 0, 0.45 + up)),
                   (42, (0.28 + far, 0, 0.6 + up)), (46, (0.32 + far, 0, b + 0.08)),
                   (50, (0.56 + far, 0, b)), (55, (0.56 + far, 0, b)), (57, (0.5 * (0.56 + far + b), 0, b + 0.05)), (60, (b, 0, b))],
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
    up = b * (1 - SIZE)  # as in climb_up_keys
    far = up / 2
    hips = [(0, (0, 0, 0)), (4, (0.05 + 0.2 * far, 0, -0.035)), (10, (0.18 + far, 0, -0.03)), (13, (0.22 + far, 0, -0.09))]
    # Flight from frame 16: a parabola from the push-off to the landing contact at frame 26.
    for f in range(16, 27, 2):
        t = f - 16
        hips.append((f, (0.32 + far + (0.052 + 0.1 * far) * t, 0, 0.03 + 0.01 * t - (0.0108 + 0.01 * up) * t * t)))
    hips += [(29, (b, 0, -b - 0.14)), (36, (b, 0, -b))]
    at = {f: Vector(v) for f, v in hips}
    p = _carried(base)
    wl, fr = p["L_Fist"], p[RIGHT_HOLD]
    def hand(rest, side, f, d=(0, 0, 0)):
        return tuple(rest + at[f] + Vector((d[0], side * d[1], d[2])))
    def arms(rest, side):
        return [(0, tuple(rest)), (10, hand(rest, side, 10)), (13, hand(rest, side, 13, (-0.14, 0.05, 0.06))),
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
        "foot_R": [(0, (0, 0, 0)), (3, (0.1 + far / 2, 0, 0.05)), (7, (0.2 + far, 0, 0)), (14, (0.2 + far, 0, 0)),
                   (16, (0.27 + far, 0, 0.06)), (19, (0.42 + 1.3 * far, 0, 0.08)), (22, (0.6 + 1.5 * far, 0, -0.35 - 0.36 * up)), (25, (b - 0.02, 0, -b)), (36, (b, 0, -b))],
        "foot_L": [(0, (0, 0, 0)), (4, (0, 0, 0)), (7, (0.1 + far / 2, 0, 0.05)), (10, (0.2 + far, 0, 0)), (14, (0.2 + far, 0, 0)),
                   (16, (0.26 + far, 0, 0.07)), (19, (0.4 + 1.3 * far, 0, 0.1)), (22, (0.58 + 1.5 * far, 0, -0.33 - 0.36 * up)), (26, (b, 0, -b)), (36, (b, 0, -b))],
        "toe_L": [(0, 0), (14, 0), (16, 20), (19, 30), (24, 10), (26, 0), (36, 0)],
        "toe_R": [(0, 0), (14, 0), (16, 20), (19, 30), (24, 10), (25, 0), (36, 0)],
    }
    return _finish_keys(keys, base, p)


def _ramp_up_keys(base, b):
    """One loop of walking up a ramp, in place on flat ground: the view lifts each foot onto the slope
    under it. Torso leant into the slope, long strides, knees lifted high, arms pumping with bent elbows,
    eyes up the slope. Each foot is planted (sliding back at one steady speed, the ground speed) for
    `duty` of the loop and swings forward for the rest."""
    n, duty = RAMP_UP_FRAMES, 0.58
    stride = BASE["ramp_stride"]["up"]  # how far a planted foot slides back, model units

    def foot(phase):
        """Forward offset, height and toe pitch of a foot `phase` (0 to 1) into its loop."""
        if phase < duty:
            return stride / 2 - stride * phase / duty, 0.0, 0.0
        s = (phase - duty) / (1 - duty)
        ease = s * s * s * (s * (6 * s - 15) + 10)
        return -stride / 2 + stride * ease, 0.085 * math.sin(math.pi * s ** 0.75), -14.0 * math.sin(math.pi * s)

    keys = {k: [] for k in ("hips", "lean", "spine", "head", "hand_L", "hand_R", "foot_L",
                            "foot_R", "toe_L", "toe_R")}
    p = _carried(base)
    for f in range(n + 1):
        t = f / n
        mid = 2 * math.pi * (t - duty / 2)  # the left foot's mid-stance at 0
        hips = Vector((0.0, 0.012 * math.cos(mid), -0.045 + 0.012 * math.cos(2 * mid)))
        keys["hips"].append((f, tuple(hips)))
        keys["lean"].append((f, 13.0 + 1.5 * math.cos(2 * mid)))
        keys["spine"].append((f, 9.0))
        keys["head"].append((f, -7.0))
        for side, sign, phase in (("L", 1, t), ("R", -1, (t + 0.5) % 1.0)):
            x, z, toe = foot(phase)
            keys["foot_" + side].append((f, (x, 0.0, z)))
            keys["toe_" + side].append((f, toe))
            # The arm swings against the leg on its side.
            rest = p["L_Fist" if side == "L" else RIGHT_HOLD]
            d = Vector((0.05 - 0.45 * x, sign * 0.01, 0.09 + 0.25 * max(0.0, -x)))
            keys["hand_" + side].append((f, tuple(rest + hips + d)))
    for side, sign in (("L", 1), ("R", -1)):
        keys["elbow_" + side] = [(f, (-1, sign * 0.25, -0.3)) for f in (0, n)]
    return _finish_keys(keys, base, p)


def _gait(name):
    """One loop of walking or running, in place: GAITS[`name`]. Each foot lands ahead of the hips, heel
    first in the walk, slides back at the ground speed, rolls onto its ball, its toes flat, and flicks up
    behind before it swings through; the arms swing against the legs, the shoulders with them."""
    g = GAITS[name]
    n, duty, stride = g["frames"], g["duty"], g["stride"]

    def keys_of(base, b):
        p = _carried(base)
        ball = base["L_ToeBase"].translation - p["L_Foot"]
        length, tall = ball.x, -ball.z

        def rolled(angle):
            """How far forward and up the ankle goes when the foot turns `angle` degrees on its ball, or
            the other way on its heel."""
            a = math.radians(angle)
            if angle < 0:
                return HEEL_BACK * math.cos(a) - HEEL_BACK + tall * math.sin(a), \
                    -HEEL_BACK * math.sin(a) + tall * math.cos(a) - tall
            return length - length * math.cos(a) + tall * math.sin(a), \
                length * math.sin(a) + tall * math.cos(a) - tall

        roll, heel = g["roll"], g["heel"]
        off_x, off_z = rolled(roll)
        front = stride / 2 - g["back"]  # where a foot lands
        off_x += front - stride
        on_x, on_z = rolled(-heel)
        on_x += front
        # The swing: keys over its time, from the ball leaving the ground to the flat landing.
        swing_x = [(0.0, off_x), (0.12, off_x), (0.62, on_x * 0.7), (0.86, on_x), (1.0, on_x)]
        swing_z = [(0.0, off_z), (0.35, g["lift"]), (0.7, g["lift"] * 0.62), (1.0, on_z)]
        swing_toe = [(0.0, roll), (0.25, roll * g.get("flick", 1.35)), (0.7, 0.0), (0.88, -max(heel, 8.0)), (1.0, -heel)]

        def foot(phase):
            """Forward offset, height, toe pitch and toes' bend of a foot `phase` (0 to 1) into its loop."""
            if phase < duty:
                s = phase / duty
                angle = roll * max(0.0, (s - FLAT[1]) / (1 - FLAT[1])) ** 1.5 - heel * max(0.0, 1 - s / FLAT[0])
                x, z = rolled(angle)
                return front - stride * s + x, z, angle, max(angle, 0.0)
            s = (phase - duty) / (1 - duty)
            angle, bend = channel(swing_toe, s), roll * max(0.0, 1 - s / 0.6)
            # High enough for the toes, or the heel, to clear the ground on the way.
            clear = rolled(angle)[1] + TOE_LONG * math.sin(math.radians(max(angle - bend, 0.0)))
            return channel(swing_x, s), max(channel(swing_z, s), clear), angle, bend

        shoulder = {s: base[s + "_Upperarm"].translation for s in "LR"}
        upper = {s: (base[s + "_Forearm"].translation - shoulder[s]).length for s in "LR"}
        fore = {s: (p["L_Fist" if s == "L" else RIGHT_HOLD] - base[s + "_Forearm"].translation).length for s in "LR"}
        keys = {k: [] for k in ("hips", "lean", "spine", "head", "twist", "hand_L", "hand_R", "foot_L",
                                "foot_R", "toe_L", "toe_R", "ball_L", "ball_R")}
        for f in range(n + 1):
            t = f / n
            mid = 2 * math.pi * (t - duty / 2)  # the left foot's mid-stance at 0
            hips = Vector((0.0, g["sway"] * math.cos(mid), -g["drop"] + g["bob"] * math.cos(2 * mid)))
            keys["hips"].append((f, tuple(hips)))
            keys["lean"].append((f, g["lean"]))
            keys["spine"].append((f, g["spine"]))
            keys["head"].append((f, g["head"]))
            turn = -g["twist"] * math.cos(2 * math.pi * t)
            tilt = Quaternion(LEFT, math.radians(g["lean"] + g["spine"] * 0.6)) @ Quaternion(UP, math.radians(turn))
            keys["twist"].append((f, turn))
            for side, sign, phase in (("L", 1, t), ("R", -1, (t + 0.5) % 1.0)):
                x, z, toe, ball_bend = foot(phase % 1.0)
                keys["ball_" + side].append((f, ball_bend))
                keys["foot_" + side].append((f, (x, 0.0, z)))
                keys["toe_" + side].append((f, toe))
                ahead = -math.cos(2 * math.pi * phase)  # 1 forward, -1 back, against his leg on that side
                a = math.radians(g["arm"] + g["swing"] * ahead)
                e = a + math.radians(g["elbow"] + 10.0 * ahead)
                at = p["Hip"] + hips + tilt @ (shoulder[side] - p["Hip"])
                out = sign * g["out"]
                keys["hand_" + side].append((f, tuple(at + Vector((
                    upper[side] * math.sin(a) + fore[side] * math.sin(e),
                    sign * 0.05 + out,
                    -upper[side] * math.cos(a) - fore[side] * math.cos(e))))))
        for side, sign in (("L", 1), ("R", -1)):
            keys["elbow_" + side] = [(f, (-1.0, sign * 0.35, -0.3)) for f in (0, n)]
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


# --- Ladder clip ------------------------------------------------------------------------------------

# One loop of climbing a ladder, hand over hand: the left hand moves with the right foot, then the
# right hand with the left foot, each two rungs a loop. In place: the view moves the dwarf up the
# ladder with the sim and puts the loop where his height says (`LADDER_LOOP_M` of height a loop,
# frame 0 with his feet's height on a level's floor), so going down plays it backwards, and his
# planted feet are on the game's rungs. The ladder as crates/gd/src/mesher/props.rs draws it, in metres:
# made to his size: rungs every 1/8 m (LADDER_RUNGS), the first 1/16 m up, LADDER_RUNG thick, their front 0.0075 behind
# the ladder's front (in the middle of the rails' depth), rails' middles 0.225 out from the ladder's
# middle (LADDER_HALF_WIDTH), LADDER_RAIL across and deep, LADDER_GAP off the wall.
LADDER_FRAMES = 24
LADDER_LOOP_M = 1 / 4
LADDER_RUNG_M = 1 / 8
LADDER_RUNG_THICK_M = 0.0375
LADDER_RUNG_BEHIND_M = 0.0075
LADDER_RAIL_M = 0.225
LADDER_RAIL_SIZE_M = (0.06, 0.0525)
LADDER_GAP_M = 0.03
# From his feet to the ladder's front, along his facing: dwarf_view.gd draws him LADDER_REACH from
# his cell's middle towards the wall, whose ladder's front is 0.4175 out of the middle (mesher.rs
# LADDER_DEPTH: 0.5 less LADDER_GAP_M and the rails' depth), and asserts the two add up. Set so his belly just touches the rungs and his
# straight arms reach the rails (this dwarf has no elbows to bend: shoulder to fist is 0.32 model
# units, and his belly is 0.33 in front of his shoulders, so the fists hold the rails' front
# about level with the shoulders, a little above and below).
LADDER_FRONT_M = 0.1875
# His fists' centres in front of the rails' front, model units: the fist holds the rail's face.
LADDER_FIST_OUT = 0.012
# How high over his shoulder a fist catches the rail, model units: it slides down with the rail
# while planted, half a loop, to just over the shoulder. As high as his straight arms reach it.
LADDER_FIST_TOP = 0.15


def ladder_keys(arm):
    """`keys_of` for the ladder loop (see LADDER_FRAMES). His body is moved onto the ladder's
    middle (idle stands 0.086 to the left), raised so his feet reach the rungs, leaning in a
    little, head up. Each foot is planted for half the loop, its ball on a rung, sliding down in
    the clip as fast as the view moves him up, then swings up two rungs, out from the ladder and
    back in. Each fist is planted on a rail for half the loop and swings up the other half with
    the arm straight (on the sphere of the arm's length round the shoulder, out from the ladder
    on the way); the hips sway towards and away from the ladder so the planted fist stays exactly
    one arm's length from its shoulder."""
    def keys_of(base, b):
        n = LADDER_FRAMES
        order = bone_order(arm)
        p = _carried(base)
        rise = LADDER_LOOP_M * b  # model units a loop
        front = LADDER_FRONT_M * b
        tread = (LADDER_RUNG_M / 2 + LADDER_RUNG_THICK_M / 2) * b  # rung 0's top over a level's floor
        rung = LADDER_RUNG_M * b
        centre = -p["Hip"].y
        hz = 0.04  # body raised: the lower foot is on rung 0 or 1, never on the floor
        lean, spine, head = -2.0, 6.0, -20.0
        # Feet: the toes on the rung, the ball of the foot (the toe joint) just short of its front
        # (his legs are short: the ankle as near the body as that allows).
        ball = base["L_ToeBase"].translation.x - base["L_Foot"].translation.x
        ankle_x = front + LADDER_RUNG_BEHIND_M * b - ball - 0.015
        foot_y = 0.085
        z_left = tread + rung  # the left foot's plant on rung 1 at frame 0, the root on a floor

        def foot_at(t, start):
            """(x, z, toe pitch) of a foot planted at `start` (loop fraction) for half the loop
            at z_left, model units over his root."""
            s = (t - start) % 1.0
            if s <= 0.5:
                return ankle_x, z_left - rise * s, 0.0
            u = (s - 0.5) / 0.5
            ease = u * u * u * (u * (6 * u - 15) + 10)
            z = z_left - rise / 2 + (rise / 2) * ease
            return ankle_x - 0.06 * math.sin(math.pi * u), z + 0.03 * math.sin(math.pi * u), \
                -12.0 * math.sin(math.pi * u)

        keys = {k: [] for k in ("hips", "lean", "spine", "twist", "head", "foot_L", "foot_R", "toe_L",
                                "toe_R", "hand_L", "hand_R")}
        hips_at = []
        for f in range(n + 1):
            t = f / n
            # The left foot is planted the first half: weight over it, then the right.
            sway_y = 0.01 * math.cos(2 * math.pi * t)
            hips_at.append(Vector((-0.02, centre + sway_y, hz + 0.008 * math.cos(4 * math.pi * t))))
        reach = {}
        for s, (mid, end) in (("L", ("L_Forearm", "L_Fist")), ("R", ("R_Forearm", RIGHT_HOLD))):
            root = s + "_Upperarm"
            reach[s] = ((base[mid].translation - base[root].translation).length
                        + (base[end].translation - base[mid].translation).length) - 0.0005
            # A base whose arms bend holds on with bent elbows, his body nearer: short legs reach.
            reach[s] *= BASE.get("ladder_arm", 1.0)
        fist_x = front - LADDER_FIST_OUT
        hands = BASE.get("ladder_hands")  # a hand with fingers holds the rail from outside, not its face
        if hands:
            fist_x = front + hands["in"]
        grasp = LADDER_RAIL_M * b + (hands["out"] if hands else 0.0)
        rail = {"L": grasp, "R": -grasp}
        # The right fist is planted the first half (with the left foot), the left the second.
        plant = {"R": 0.0, "L": 0.5}
        poles = base_poles(base)

        def shoulders_at(f, twist):
            """Both shoulders at frame `f` with the spine turned `twist` degrees, before the hips'
            sway towards the ladder."""
            c = dict(poles, hips=hips_at[f], lean=lean, spine=spine, head=head, twist=twist,
                     toe_L=0.0, toe_R=0.0, hand_L=p["L_Fist"], hand_R=p[RIGHT_HOLD],
                     foot_L=p["L_Foot"], foot_R=p["R_Foot"])
            world, _ = climb_pose(arm, base, order, c)
            return {s: world[s + "_Upperarm"].translation.copy() for s in "LR"}

        top = {s: shoulders_at(0, 0.0)[s].z + LADDER_FIST_TOP for s in "LR"}

        def planted_fist(s, t):
            """The planted fist's height at loop fraction `t` (within its half), model units."""
            return top[s] - rise * ((t - plant[s]) % 1.0)

        def away(s, sh, t):
            """How far the shoulder `sh` must be from the rail's front plane for the fist planted
            at `t` to be one straight arm from it."""
            dy, dz = rail[s] - sh.y, planted_fist(s, t) - sh.z
            return math.sqrt(reach[s] ** 2 - dy * dy - dz * dz)

        # The fist catching high needs the shoulder nearer the ladder than the one letting go low:
        # the shoulders turn (spine twist, a cosine over the loop) so that at each hand-over (frames
        # 0 and n / 2) both fists are one arm from their shoulders, the hips swaying in and out
        # between.
        def hand_over(f):
            """The twist at frame `f` that puts both shoulders as far from the ladder as their
            fists need, by bisection."""
            def mismatch(twist):
                sh = shoulders_at(f, twist)
                return sum(sign * (away(s, sh[s], f / n) + sh[s].x) for s, sign in (("R", 1), ("L", -1)))
            lo, hi = -30.0, 30.0
            for _ in range(40):
                mid = (lo + hi) / 2
                if (mismatch(lo) > 0) == (mismatch(mid) > 0):
                    lo = mid
                else:
                    hi = mid
            return (lo + hi) / 2
        t0, t1 = hand_over(0), hand_over(n // 2)
        twists = [(t0 + t1) / 2 + (t0 - t1) / 2 * math.cos(2 * math.pi * f / n) for f in range(n + 1)]
        shoulders = [shoulders_at(f, twists[f]) for f in range(n + 1)]
        dx = []
        for f in range(n + 1):
            t = f / n
            s = "R" if t < 0.5 or f == n else "L"
            sh = shoulders[f][s]
            dx.append(fist_x - away(s, sh, t) - sh.x)
        for f in range(n + 1):
            t = f / n
            hips = hips_at[f] + Vector((dx[f], 0, 0))
            keys["hips"].append((f, tuple(hips)))
            keys["lean"].append((f, lean))
            keys["spine"].append((f, spine))
            keys["twist"].append((f, twists[f]))
            keys["head"].append((f, head))
            for s, sign, start in (("L", 1, 0.0), ("R", -1, 0.5)):
                x, z, toe = foot_at(t, start)
                bone = s + "_Foot"
                # Offsets from the base ankle (`_finish_keys`); the ankle over the sole as at rest.
                keys["foot_" + s].append((f, (x - base[bone].translation.x,
                                              sign * foot_y - base[bone].translation.y, z)))
                keys["toe_" + s].append((f, toe))
            for s in "LR":
                sh = shoulders[f][s] + Vector((dx[f], 0, 0))
                u = (t - plant[s]) % 1.0
                if u <= 0.5:
                    target = Vector((fist_x, rail[s], planted_fist(s, t)))
                else:
                    # Swing: from the release (u = 0.5) to the catch (u = 1), straight arm.
                    a = Vector((fist_x, rail[s], top[s] - rise / 2)) - sh
                    a_end = Vector((fist_x, rail[s], top[s])) - sh
                    w = (u - 0.5) / 0.5
                    ease = w * w * (3 - 2 * w)
                    d = a.normalized().slerp(a_end.normalized(), ease)
                    d.x -= 0.6 * math.sin(math.pi * w)  # out from the ladder and up, over the head
                    d.normalize()
                    target = sh + d * reach[s]
                keys["hand_" + s].append((f, tuple(target)))
        if "ladder_arm" in BASE:  # the elbows out and down
            keys["elbow_L"], keys["elbow_R"] = ([(f, (-0.3, side, -1.0)) for f in (0, n)] for side in (0.6, -0.6))
        else:
            keys["elbow_L"] = keys["elbow_R"] = [(0, None), (n, None)]  # straight arms: no bend
        if hands:
            for s, out in (("L", 1), ("R", -1)):
                for k in ("palm", "tips"):
                    x, y, z = hands[k]
                    keys[f"{k}_{s}"] = [(f, (x, out * y, z)) for f in (0, n)]
        if BASE["finger_curl"]:  # each hand closes round its rail, and opens on the way to the next hold
            shut, loose, k = hands["grip"] if hands else 0.75, 0.25, n // 8
            keys["grip_R"] = [(0, shut), (n // 2, shut), (n // 2 + k, loose), (n - k, loose), (n, shut)]
            keys["grip_L"] = [(0, shut), (k, loose), (n // 2 - k, loose), (n // 2, shut), (n, shut)]
        return _finish_keys(keys, base, p)
    return keys_of


def ladder_boxes(b, front, root_z):
    """The game's ladder (LADDER_*) round a dwarf on it whose feet are at `root_z`
    model units over a level's floor, in his model space (his feet at the origin, facing +X): its
    two rails, its rungs from a level under him to one over, and the wall behind, as (lo, hi)
    boxes, model units."""
    rail, rung, thick = LADDER_RAIL_M * b, LADDER_RUNG_M * b, LADDER_RUNG_THICK_M * b
    behind = LADDER_RUNG_BEHIND_M * b
    half, depth = LADDER_RAIL_SIZE_M[0] / 2 * b, LADDER_RAIL_SIZE_M[1] * b
    boxes = []
    for s in (-1, 1):
        lo, hi = sorted((s * (rail - half), s * (rail + half)))
        boxes.append(("rail", Vector((front, lo, -2 * b)), Vector((front + depth, hi, 2 * b))))
    first = -int(1.0 / LADDER_RUNG_M) - 1
    for k in range(first, 2 * int(1.0 / LADDER_RUNG_M) + 1):
        mid = (k + 0.5) * rung - root_z
        boxes.append(("rung", Vector((front + behind, -(rail - half), mid - thick / 2)),
                      Vector((front + behind + thick, rail - half, mid + thick / 2))))
    boxes.append(("wall", Vector((front + depth + LADDER_GAP_M * b, -b, -2 * b)), Vector((2 * b, b, 2 * b))))
    return boxes


def planted(keys_of, base, block, frames):
    """Frame ranges where each hand or foot target holds still (equal consecutive keys)."""
    keys = keys_of(base, block)
    out = {}
    for ch in ("hand_L", "hand_R", "foot_L", "foot_R"):
        spans = [[a[0], b[0]] for a, b in zip(keys[ch], keys[ch][1:])
                 if (Vector(a[1]) - Vector(b[1])).length < 1e-9 and b[0] > a[0]]
        out[ch] = spans
    return out


# --- Carry poses ------------------------------------------------------------------------------------

# What a hauler holds, as the game draws it (godot/ground_items.gd, LOG_RADIUS and its meshes),
# in metres: the stone's depth (along his facing), width and height; the log's radius and length.
# check_dwarf.py tests the items, so sized, against the body.
STONE_M = (0.17, 0.2, 0.13)
LOG_RADIUS_M = 0.1
LOG_LENGTH_M = 0.65
# A held pose: two equal keys. The view lays it over walk or idle on the right arm only
# (no longer: godot/gestures.gd holds the items), so the legs walk and the walk's hips still carry the bob and sway.
CARRY_FRAMES = 1
# A carry bone's armature-space axes in its clip's pose: X forward, Y up, Z to his right. The glTF
# export turns these into the Godot skeleton's own axes, so the view hangs the item on the bone
# unturned (dwarf_view.gd `hold_point`).
CARRY_AXES = Matrix(((1, 0, 0), (0, 0, -1), (0, 1, 0)))


def carry_keys(kind, held):
    """`keys_of` for make_climb: the pose holding `kind` on the right shoulder (BASE["carry"]):
    the item's centre `at` (forward, out to his right from the body's middle, up), the right fist
    `fist` from it (forward, out, up) and the elbow's bend direction. The rest is idle's first
    pose. Puts the item's centre in `held[kind]`. (A two-handed hold in front of the belly is out
    of reach of this dwarf's arms: see docs/dwarves.md "Dwarf model".)"""
    spec = BASE["carry"][kind]

    def keys_of(base, b):
        p = _carried(base)
        mid = p["Hip"].y
        c = Vector((spec["at"][0], mid - spec["at"][1], spec["at"][2]))
        fist = c + Vector((spec["fist"][0], -spec["fist"][1], spec["fist"][2]))
        held[kind] = c
        const = lambda v: [(0, v), (CARRY_FRAMES, v)]  # noqa: E731
        keys = {"hips": const((0, 0, 0)), "lean": const(0), "spine": const(0), "head": const(0),
                "hand_L": const(tuple(p["L_Fist"])), "hand_R": const(tuple(fist)),
                "elbow_L": const(None), "elbow_R": const(spec["elbow"]), "foot_L": const((0, 0, 0)), "foot_R": const((0, 0, 0)),
                "toe_L": const(0), "toe_R": const(0)}
        return _finish_keys(keys, base, p)
    return keys_of


def add_carry_bone(arm, name, parent, action, centre):
    """A zero-weight bone on `parent` that sits at `centre` with CARRY_AXES when `action` holds its
    pose: the view hangs the carried item on it, so the item stays in the hands, also while the
    pose blends in and out."""
    set_action(arm, action)
    bpy.context.scene.frame_set(0)
    posed = arm.pose.bones[parent].matrix.copy()
    rest = arm.data.bones[parent].matrix_local.copy()
    want = Matrix.Translation(centre) @ CARRY_AXES.to_4x4()
    bpy.context.view_layer.objects.active = arm
    bpy.ops.object.mode_set(mode="EDIT")
    eb = arm.data.edit_bones.new(name)
    eb.parent = arm.data.edit_bones[parent]
    eb.use_deform = False
    eb.head, eb.tail = Vector(), Vector((0, 0.05, 0))
    eb.matrix = rest @ posed.inverted() @ want
    bpy.ops.object.mode_set(mode="OBJECT")
    bpy.context.view_layer.update()
    error = max(abs(a - w) for ra, rw in zip(arm.pose.bones[name].matrix, want) for a, w in zip(ra, rw))
    if error > 1e-4:
        sys.exit(f"build_dwarf: {name} is off its place in {action.name} by {error}")
    log(f"{action.name}: holds {name} at {tuple(round(v, 3) for v in centre)} on {parent}")


def make_carries(arm):
    """`carry_stone` and `carry_log`, held poses, with the bones their items hang on, carried by
    the right fist's carrier (TOOL_PARENT) like R_Tool."""
    if "carry" not in BASE:
        return
    held, carries = {}, (("stone", "Carry_Stone", TOOL_PARENT), ("log", "Carry_Log", TOOL_PARENT))
    for kind, _, _ in carries:
        make_climb(arm, "carry_" + kind, CARRY_FRAMES, carry_keys(kind, held), root_motion=False)
    for kind, bone, parent in carries:
        add_carry_bone(arm, bone, parent, bpy.data.actions["carry_" + kind], held[kind])


# Sitting to eat and lying asleep, loops at 30 fps: a bite, then a while chewing; a slow breath.
EAT_FRAMES = 66
SLEEP_FRAMES = 108


def eat_keys(held):
    """`keys_of` for make_climb: sat on the floor, legs out in front, a loaf in both hands, brought to
    his mouth once a loop. Places from the middle of his hips (ahead, out, up); the loaf's centre at
    the first frame goes in `held`."""
    spec = BASE["eat"]

    def keys_of(base, b):
        p = _carried(base)
        mid = (p["L_Foot"].y + p["R_Foot"].y) / 2
        n = EAT_FRAMES
        beat = [(0, "lap"), (12, "bite"), (24, "bite"), (36, "lap"), (n, "lap")]
        keys = {"hips": [(f, (spec["hips"][0], mid - p["Hip"].y, spec["hips"][1])) for f in (0, n)],
                "lean": [(0, spec["lean"]), (n, spec["lean"])],
                "spine": [(f, spec["spine"][k]) for f, k in beat],
                # He chews: two small nods.
                "head": [(f, spec["head"][k]) for f, k in beat[:4]] + [(43, spec["head"]["lap"] + 3), (49, spec["head"]["lap"]),
                         (55, spec["head"]["lap"] + 3), (n, spec["head"]["lap"])],
                "toe_L": [(0, spec["toe"]), (n, spec["toe"])], "toe_R": [(0, spec["toe"]), (n, spec["toe"])]}
        for s, out in (("L", 1), ("R", -1)):
            keys["hand_" + s] = [(f, (spec[k][0], mid + out * spec["apart"], spec[k][1])) for f, k in beat]
            keys["elbow_" + s] = [(f, (spec["elbow"][0], out * spec["elbow"][1], spec["elbow"][2])) for f in (0, n)]
            keys["grip_" + s] = [(f, spec["grip"]) for f in (0, n)]
            for name in ("palm", "tips"):  # the loaf between his palms, both hands tipped up together to bite
                x, y, z = spec[name]
                keys[f"{name}_{s}"] = [(f, tuple(Quaternion(LEFT, math.radians(-spec["tip_up"] * (k == "bite")))
                                                 @ Vector((x, out * y, z)))) for f, k in beat]
            foot = Vector((spec["foot"][0], mid + out * spec["foot"][1], spec["foot"][2]))
            keys["foot_" + s] = [(f, tuple(foot - p[s + "_Foot"])) for f in (0, n)]
            keys["knee_" + s] = [(f, (0.2, out * 0.35, 1.0)) for f in (0, n)]
        held["loaf"] = Vector((spec["lap"][0], mid, spec["lap"][1])) + Vector(spec["loaf"])
        return _finish_keys(keys, base, p)
    return keys_of


def sleep_keys(base, b):
    """`keys_of` for make_climb: curled up, knees and arms drawn in, as if standing: the view lays him on
    his side. The back and head rise and fall with his breath."""
    spec = BASE["sleep"]
    p = _carried(base)
    mid = (p["L_Foot"].y + p["R_Foot"].y) / 2
    n = SLEEP_FRAMES
    breath = [(0, 0.0), (44, 1.0), (52, 1.0), (n, 0.0)]
    keys = {"hips": [(f, (0, mid - p["Hip"].y, 0)) for f in (0, n)], "lean": [(f, spec["lean"]) for f in (0, n)],
            "spine": [(f, spec["spine"] - 5 * v) for f, v in breath], "head": [(f, spec["head"] + 3 * v) for f, v in breath]}
    for s, out in (("L", 1), ("R", -1)):
        hand, foot, elbow = (Vector(spec[k + s]) for k in ("hand_", "foot_", "elbow_"))
        keys["hand_" + s] = [(f, (hand.x - 0.012 * v, mid + hand.y, hand.z + 0.008 * v)) for f, v in breath]
        keys["foot_" + s] = [(f, tuple(Vector((foot.x, mid + foot.y, foot.z)) - p[s + "_Foot"])) for f in (0, n)]
        keys["elbow_" + s] = [(f, tuple(elbow)) for f in (0, n)]
        keys["knee_" + s] = [(f, (1.0, out * 0.1, 0.15)) for f in (0, n)]
        keys["toe_" + s] = [(f, spec["toe"]) for f in (0, n)]
        keys["grip_" + s] = [(f, spec["grip"]) for f in (0, n)]
    return _finish_keys(keys, base, p)


def make_rests(arm):
    """`eat`, with the bone his loaf hangs on, and `sleep`."""
    if "eat" not in BASE:
        return
    held = {}
    make_climb(arm, "eat", EAT_FRAMES, eat_keys(held), root_motion=False)
    make_climb(arm, "sleep", SLEEP_FRAMES, sleep_keys, root_motion=False)
    add_carry_bone(arm, "Eat_Loaf", TOOL_PARENT, bpy.data.actions["eat"], held["loaf"])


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
    twist_weights(arm, mesh)
    fix_right_forearm(arm)
    floor_feet(arm, mesh)
    plant_idle(arm)
    arms_out(arm)
    relax_hands(arm)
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
    for name, frames, keys_of in (("ramp_up", RAMP_UP_FRAMES, _ramp_up_keys),
                                  *((k, v["frames"], _gait(k)) for k, v in GAITS.items())):
        make_climb(arm, name, frames, keys_of, root_motion=False)
        ramps[name] = {"ground_speed_heights_per_second": round(walk_ground_speed(arm, name), 4)}
    clips = {
        "_about": BASE["clips_about"],
        "height_m": MODEL_HEIGHT_M,
        "drawn_m": DWARF_HEIGHT_M,
        "dig": {"length": DIG_FRAMES / FPS, "impact": IMPACT_FRAME / FPS},
        "climb_up": climbs["climb_up"],
        "climb_down": climbs["climb_down"],
        **ramps,
    }
    if BASE["ladder"]:
        make_climb(arm, "ladder", LADDER_FRAMES, ladder_keys(arm), root_motion=False)
        half = LADDER_FRAMES // 2
        clips["ladder"] = {
            "length": LADDER_FRAMES / FPS,
            "fps": FPS,
            "loop_rise_m": LADDER_LOOP_M,
            "front_m": LADDER_FRONT_M,
            "planted": {"foot_L": [[0, half]], "hand_R": [[0, half]],
                        "foot_R": [[half, LADDER_FRAMES]], "hand_L": [[half, LADDER_FRAMES]]},
        }
        clips["_ladder_about"] = (
            "ladder: one loop of climbing a ladder, in place; loop_rise_m: his height "
            "gained a loop (frame 0 with his feet's height on a level's floor); front_m: "
            "from his feet to the ladder's front; planted: frame spans where a fist or "
            "foot stays put while he rises loop_rise_m a loop.")
    make_carries(arm)
    make_rests(arm)
    spread_twist(arm)
    export(arm, {
        **clips,
        "_climb_about": "root: per frame, the dwarf's offset from the start cell in blocks "
                        "(along its facing, up); planted: frame spans where a hand (hand_L, "
                        "hand_R: the fist) or foot target holds still.",
        "tool_bone": TOOL_BONE,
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
