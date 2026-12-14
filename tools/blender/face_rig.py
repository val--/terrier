"""Face rig for a creator base (README "Face rig"): bones added to the base's armature, the face
weighted to them, and the expression poses written as data for the creator.

build_dwarf.py calls `add_face` for a base with a `face` entry in dwarf_bases.py, before it builds
the clips; check_dwarf.py, fit_pieces.py, fit_identity.py and make_eyebrows.py use `load` and
`apply_pose` to pose the face from the written JSON.

- Bones (FACE_BONES, appended after the base's own, which keep their names, rest and order):
  deforming, unconnected, parented to Head, with an explicit head, tail and roll (Z up, so each
  turns about its local X for a nod-like motion: the jaw opening, a lid closing).
  - Jaw: pivot below the ear (the base's `jaw_pivot`), tail at the chin.
  - L_/R_Eyeball: at the eyeball's centre (the base's `eye`); the clips turn them (gaze).
  - L_/R_LidUpper, L_/R_LidLower: also at the eyeball's centre, so a lid turning over the eye
    keeps its distance from it and never goes into it.
  - L_/R_BrowInner, L_/R_BrowOuter, L_/R_MouthCorner: on the skin (cast from the front at the
    base's `brow_inner`, `brow_outer`, `mouth_corner`), tail forward; they move, not turn.
- Weights (`weight_face`), numpy on the data, no weight-paint operator: fields over the rest
  vertices of the head (mostly Head's), each bone's share taken out of the vertex's Head weight
  (the other bones' stay as they were, but on the chin and lower lip, wholly the jaw's):
  - Jaw: 1 below the mouth line (the chin and lower lip), 0 above it (the upper lip), blended
    over MOUTH_BLEND at the front, the line running back to the pivot over the cheek, blended
    wider there; faded out down the throat;
  - mouth corners: a flat-topped falloff ("football") around each corner;
  - lower lid: by elevation about the eyeball's centre, so turning it by the angle from its rim
    to the meeting line (`blink`) closes it. Per column of the opening (its rims are lower
    towards the corners), the eyeball's own vertices below the rim are weighted from 0 at the
    meeting line up to the rim's share at the rim; the lid skin holds the rim's share up to
    LID_HOLD past it and fades out below; limited to the eye's width and depth. The source's
    upper lid takes no weight: the lid shell is the upper lid (below);
  - eyeballs: 1 on the eyeball's own sphere (within EYEBALL_REACH of its radius) inside the
    eye's opening, fading out at its rim, less what the lower lid takes;
  - brows: the brow ridge, inner and outer shares along it, kept off the nose's bridge;
  - an L_ bone takes no weight at y <= 0 and an R_ bone none at y >= 0; at most 4 influences
    per vertex, normalised; where Head's remainder would take the last place, the face bones
    take it too when that remainder is at most HEAD_ABSORB of Head's weight.
- Lid shells (`add_lid_shells`), the upper lids: per eye a grid on a sphere SHELL_GAP outside the
  eyeball, across the eye's opening, wholly on LidUpper, joined into the body after the source's
  own vertices. `blink` turns it about the eye's lateral axis down past the meeting line; on its
  sphere it lights like the eyeball. Its texture is a free patch of the base texture painted
  here (`shell_patch`): the cheeks' skin, a lash line at its edge, a crease near the turn.
- Poses (`face_json`): per pose, per bone, `rot` a rotation vector in degrees about the bone's head
  and `move` in model units, both in model axes (+X forward, +Y left, +Z up). Poses blend
  linearly. Lid and mouth-corner poses are authored for the left side and mirrored. Corners follow
  the jaw at CORNER_FOLLOW, baked into every pose that opens it (glTF keeps no constraints); lids
  follow the eyeballs at LID_FOLLOW, which the creator applies at run time (the clips turn the
  eyeballs).
"""

import json
import math

import bpy
import numpy as np
from mathutils import Matrix, Quaternion, Vector

FACE_BONES = (
    "Jaw",
    "L_Eyeball", "R_Eyeball",
    "L_LidUpper", "L_LidLower", "R_LidUpper", "R_LidLower",
    "L_BrowInner", "L_BrowOuter", "R_BrowInner", "R_BrowOuter",
    "L_MouthCorner", "R_MouthCorner",
)
PARENT = "Head"
TAIL = 0.015  # model units, for the bones that only move or are only a frame

# Weights (model units, degrees).
MOUTH_BLEND = 0.0025  # either side of the mouth line, at the front
CHEEK_BLEND = 0.012  # either side of the jaw's line at the back of the cheek
JAW_FRONT = 0.10  # in front of this the mouth line is the lips' crease; behind it the line runs to the pivot
THROAT = (0.0, 0.06)  # under the jaw, the jaw's share fades in from x 0.0 to 0.06
JAW_WIDTH = (0.11, 0.14)  # |y| where the jaw's share fades out (in front of the ears)
CORNER_RADIUS = (0.007, 0.017)  # full share within, none beyond
CORNER_SHARE = 0.9
LID_REACH = (0.008, 0.014)  # beyond the eyeball's radius: full share within, none beyond
LID_WIDTH = (0.004, 0.009)  # beyond the opening's half-width: full share within, none beyond
LID_HOLD = 4.0  # degrees above the upper rim (below the lower one) the lid skin keeps its full share
LID_FADE = 12.0  # then fades out over this many degrees
EYEBALL_SHARE = (0.75, 1.0)  # of the opening's normalised radius: full share within, none at the rim
EYEBALL_REACH = 0.0007  # the eyeball's own vertices, within this of its radius (the rim's skin is 1 mm out)
BROW_Z = (0.814, 0.826, 0.848, 0.872)  # brow ridge: fades in, full, fades out
BROW_Y = (0.004, 0.016, 0.105, 0.125)  # off the bridge of the nose, and out to the temple
BROW_FRONT = 0.05  # only the front of the head
MAX_INFLUENCES = 4
HEAD_ABSORB = 0.3

# Poses (README "Face rig"). Degrees and model units; the left side, mirrored for the right.
JAW_MAX = 12.0  # the most the jaw opens, talk accents and expressions together
CORNER_FOLLOW = 0.5  # mouth corners follow the jaw's motion at their point
LID_FOLLOW = 0.15  # lids follow the eyeballs' turn (applied by the creator)
MEET_SHARE = 0.3  # the closed lids meet this share of the way up from the lower rim to the upper
MEET_SAG = 5.0  # degrees the meeting line sags in the middle of the eye: the closed lid's edge is an arc
# `blink`: the lower lid turns BLINK_OVERLAP of its way to the meeting line (vertices with partial
# weights move along chords and fall a little short, which left a slit of painted eye). The upper
# lid is the lid shell (`add_lid_shells`): it turns until its edge is BLINK_OVERSHOOT degrees past
# the meeting line, behind the lower lid's skin.
BLINK_OVERLAP = 1.15
BLINK_OVERSHOOT = 3.0
EXPRESSIONS = {
    "neutral": {},
    # "UpperClose": that share of the blink's upper lid (the shell comes down over the eye; the
    # rim's skin does not move, so no expression opens the eye wider).
    # Each must read on the brows and lids alone (a big moustache hides the mouth): happy lifts
    # the brows evenly and the lower lids (the cheeks pushing up), upper lids open; sad lifts only
    # the inner brows; angry pulls them down and in; surprised lifts them all, high.
    # Eyes smile first: lower lids well up, brows lifted, corners up, out and back.
    "happy": {
        "BrowInner": {"move": (0.0, 0.0, 0.004)}, "BrowOuter": {"move": (0.0, 0.0, 0.004)},
        "LidLower": {"rot": (0.0, -26.0, 0.0)},
        "MouthCorner": {"move": (-0.003, 0.004, 0.008)},
        "Jaw": {"rot": (0.0, 2.0, 0.0)},
    },
    # Brows high, lower lids down, jaw dropped, corners in.
    "surprised": {
        "BrowInner": {"move": (0.001, 0.0, 0.011)}, "BrowOuter": {"move": (0.001, 0.0, 0.010)},
        "LidLower": {"rot": (0.0, 6.0, 0.0)},
        "MouthCorner": {"move": (0.0, -0.004, -0.002)},
        "Jaw": {"rot": (0.0, 7.0, 0.0)},
    },
    # Inner brows down and together, lids narrowed to a glare, corners down.
    "angry": {
        "BrowInner": {"move": (0.002, -0.004, -0.007)}, "BrowOuter": {"move": (0.0, 0.0, 0.002)},
        "UpperClose": 0.3, "LidLower": {"rot": (0.0, -12.0, 0.0)},
        "MouthCorner": {"move": (0.0, -0.002, -0.005)},
    },
    # Inner brows high and together, outer ones down (the brows slant), upper lids a little heavy,
    # corners well down.
    "sad": {
        "BrowInner": {"move": (0.0, -0.002, 0.009)}, "BrowOuter": {"move": (0.0, 0.0, -0.003)},
        "UpperClose": 0.2,
        "MouthCorner": {"move": (-0.001, -0.001, -0.007)},
        "Jaw": {"rot": (0.0, 1.0, 0.0)},
    },
}
TALK_CORNERS = {"MouthCorner": {"move": (0.0, -0.003, 0.0)}}  # in as the jaw opens
# Timing (seconds) for the creator: blinks at random 2 to 6 s apart (closing in 2 frames, held 1,
# opening in 4); expressions blend over EXPRESSION_BLEND (brows: 3 to 10 frames); talk: syllables
# at random SYLLABLE apart, the jaw a little open on each and wide only on an accent every ACCENT
# syllables, the shape leading the beat by one frame.
TIMING = {
    "blink_interval": [2.0, 6.0], "blink_close": 0.067, "blink_hold": 0.033, "blink_open": 0.133,
    "expression_blend": 0.2,
    "syllable": [0.11, 0.22], "syllable_open": [0.2, 0.45], "accent_every": [3, 6],
    "accent_open": [0.75, 1.0], "pause_every": [6, 11], "pause": [0.25, 0.5],
}


def log(*parts):
    print("face_rig:", *parts, flush=True)


def side_bones(name):
    """("L_X", "R_X") for a sided pose key "X", or (name,) for a middle bone."""
    return (name,) if name in FACE_BONES else (f"L_{name}", f"R_{name}")


def mirror_rot(r):
    """A rotation vector seen in the mirror across the middle plane (y = 0)."""
    return (-r[0], r[1], -r[2])


def mirror_move(m):
    return (m[0], -m[1], m[2])


# --- Landmarks --------------------------------------------------------------------------------------


def cast_front(bvh, y, z):
    """Where a ray from the front (along -X) at (y, z) meets the skin."""
    hit = bvh.ray_cast(Vector((1.0, y, z)), Vector((-1.0, 0.0, 0.0)))[0]
    if hit is None:
        raise SystemExit(f"face_rig: no skin in front at y {y:.3f} z {z:.3f}")
    return hit


def landmarks(spec, bvh):
    """Model-space points of the face rig from the base's `face` spec (dwarf_bases.py)."""
    eye = Vector(spec["eye"]["centre"])
    out = {
        "jaw_pivot": Vector(spec["jaw_pivot"]), "chin": Vector(spec["chin"]),
        "eye": eye, "eye_radius": spec["eye"]["radius"],
        "opening": (Vector((0.0, *spec["eye"]["opening_centre"])), Vector((0.0, *spec["eye"]["opening_half"]))),
        "mouth_z": spec["mouth_z"], "bvh": bvh,
    }
    for key in ("brow_inner", "brow_outer", "mouth_corner"):
        y, z = spec[key]
        out[key] = cast_front(bvh, y, z)
    return out


def mirrored(v):
    return Vector((v.x, -v.y, v.z))


def bone_specs(lm):
    """name -> (head, tail, up) for every face bone, model space."""
    fwd, up = Vector((1, 0, 0)), Vector((0, 0, 1))
    eye_l = lm["eye"]
    up_c, low_c, _ = rim_elevations(lm, np.zeros(1))
    rim_up, rim_low = math.radians(float(up_c[0])), math.radians(float(low_c[0]))
    s = {"Jaw": (lm["jaw_pivot"], lm["chin"], up)}
    for side, f in (("L", lambda v: v), ("R", mirrored)):
        e = f(eye_l)
        s[f"{side}_Eyeball"] = (e, e + fwd * TAIL, up)
        s[f"{side}_LidUpper"] = (e, e + Vector((math.cos(rim_up), 0, math.sin(rim_up))) * TAIL, up)
        s[f"{side}_LidLower"] = (e, e + Vector((math.cos(rim_low), 0, math.sin(rim_low))) * TAIL, up)
        for key, bone in (("brow_inner", "BrowInner"), ("brow_outer", "BrowOuter"), ("mouth_corner", "MouthCorner")):
            p = f(lm[key])
            s[f"{side}_{bone}"] = (p, p + fwd * TAIL, up)
    return s


# --- Bones and weights --------------------------------------------------------------------------


def add_bones(arm, lm):
    """Appends FACE_BONES to the armature (after its own bones), parented to Head."""
    names_before = [b.name for b in arm.data.bones]
    rest_before = {b.name: b.matrix_local.copy() for b in arm.data.bones}
    specs = bone_specs(lm)
    bpy.context.view_layer.objects.active = arm
    bpy.ops.object.mode_set(mode="EDIT")
    parent = arm.data.edit_bones[PARENT]
    for name in FACE_BONES:
        head, tail, up = specs[name]
        eb = arm.data.edit_bones.new(name)
        eb.head, eb.tail = head, tail
        eb.align_roll(up)
        eb.parent = parent
        eb.use_connect = False
        eb.use_deform = True
        eb.use_inherit_rotation = True
    bpy.ops.object.mode_set(mode="OBJECT")
    # Blender (and the glTF export) list bones depth first, so the new ones come after Head's own
    # children; the base's bones keep their order among themselves.
    names = [b.name for b in arm.data.bones]
    if [n for n in names if n not in FACE_BONES] != names_before or not set(FACE_BONES) <= set(names):
        raise SystemExit(f"face_rig: the base's bone order changed: {names}")
    moved = max((arm.data.bones[n].matrix_local - m).to_3x3().to_quaternion().angle +
                (arm.data.bones[n].matrix_local.translation - m.translation).length
                for n, m in rest_before.items())
    if moved > 1e-6:
        raise SystemExit(f"face_rig: adding the face bones moved the base's own rest by {moved}")
    log(f"{len(FACE_BONES)} face bones appended after the base's {len(names_before)}")


def rim_elevations(lm, dy):
    """Per lateral offset `dy` from the opening's centre (array): the elevations in degrees, about
    the eyeball's centre, of the upper and lower rim (the opening's ellipse cast onto the skin
    from the front) and of the line where the closed lids meet."""
    e = lm["eye"]
    oc, oh = lm["opening"]
    bvh = lm["bvh"]
    dy = np.clip(dy, -1.5 * oh.y, 1.5 * oh.y)  # past that the lids take no weight (LID_WIDTH)
    s = np.sqrt(np.clip(1 - (np.asarray(dy, dtype=float) / oh.y) ** 2, 0.0, 1.0))
    out = []
    for sign in (1, -1):
        elev = []
        for dyi, si in zip(np.ravel(dy), np.ravel(s)):
            p = cast_front(bvh, oc.y + dyi, oc.z + sign * oh.z * si)
            elev.append(math.degrees(math.atan2(p.z - e.z, p.x - e.x)))
        out.append(np.array(elev).reshape(np.shape(dy)))
    up, low = out
    return up, low, low + MEET_SHARE * (up - low) - MEET_SAG * s


def lid_spans(lm):
    """Degrees each lid turns to close (the middle column's rim to the meeting line)."""
    up, low, meet = rim_elevations(lm, np.zeros(1))
    return float(up[0] - meet[0]), float(meet[0] - low[0])


def smoothstep(e0, e1, x):
    t = np.clip((x - e0) / (e1 - e0), 0.0, 1.0)
    return t * t * (3 - 2 * t)


def weight_matrix(mesh):
    """(vertices x groups) weights, and the group names."""
    names = [g.name for g in mesh.vertex_groups]
    w = np.zeros((len(mesh.data.vertices), len(names)))
    for v in mesh.data.vertices:
        for e in v.groups:
            w[v.index, e.group] = e.weight
    return w, names


def face_fields(co, lm):
    """{bone: share per vertex} before they are fitted into the vertex's own weights."""
    x, y, z = co[:, 0], co[:, 1], co[:, 2]
    out = {}

    # Jaw: below the mouth line. In front, the line is the lips' crease (rising a little towards
    # the corners); behind the corners it runs to the pivot, blended wider at the back.
    pivot = lm["jaw_pivot"]
    corner = lm["mouth_corner"]
    crease = lm["mouth_z"][0] + lm["mouth_z"][1] * y * y
    back = np.clip((JAW_FRONT - x) / (JAW_FRONT - pivot.x), 0.0, 1.0)
    line = crease * (1 - back) + pivot.z * back
    blend = MOUTH_BLEND + (CHEEK_BLEND - MOUTH_BLEND) * back
    jaw = np.clip(0.5 + (line - z) / (2 * blend), 0.0, 1.0)
    jaw *= 1 - smoothstep(JAW_WIDTH[0], JAW_WIDTH[1], np.abs(y))
    throat = smoothstep(THROAT[0], THROAT[1], x)
    jaw *= np.where(z < pivot.z - 0.04, throat, 1.0)
    jaw *= x > pivot.x - 0.01
    out["Jaw"] = jaw

    for side, sign in (("L", 1.0), ("R", -1.0)):
        keep = (sign * y) > 0
        c = corner if side == "L" else mirrored(corner)
        d = np.linalg.norm(co - np.array(c[:]), axis=1)
        out[f"{side}_MouthCorner"] = CORNER_SHARE * (1 - smoothstep(CORNER_RADIUS[0], CORNER_RADIUS[1], d)) * keep

        e = lm["eye"] if side == "L" else mirrored(lm["eye"])
        oc, oh = lm["opening"]
        ocy = sign * oc.y
        rel = co - np.array(e[:])
        dist = np.linalg.norm(rel, axis=1)
        elev = np.degrees(np.arctan2(rel[:, 2], rel[:, 0]))
        lateral = np.abs(y - ocy)
        near = (1 - smoothstep(lm["eye_radius"] + LID_REACH[0], lm["eye_radius"] + LID_REACH[1], dist))
        near *= 1 - smoothstep(oh.y + LID_WIDTH[0], oh.y + LID_WIDTH[1], lateral)
        near *= rel[:, 0] > -0.005
        near *= keep
        # Per column of the opening: the rims' elevations and the line where the lids meet. A
        # vertex between the meeting line and the lower rim is weighted so the lower lid's full
        # turn (`blink`, the middle column's) brings it onto that line; the rim and the skin past it
        # hold the rim's share, then fade. The upper lid is the shell (`add_lid_shells`): the
        # upper rim's skin takes no lid weight.
        up_c, low_c, meet_c = rim_elevations(lm, sign * (y - ocy))
        span_low = lid_spans(lm)[1]
        lower = np.clip((meet_c - elev) / span_low, 0.0, (meet_c - low_c) / span_low)
        lower *= 1 - smoothstep(-low_c + LID_HOLD, -low_c + LID_HOLD + LID_FADE, -elev)
        out[f"{side}_LidUpper"] = np.zeros(len(co))
        out[f"{side}_LidLower"] = lower * near
        norm = np.sqrt(((y - ocy) / oh.y) ** 2 + ((z - oc.z) / oh.z) ** 2)
        out[f"{side}_Eyeball"] = ((1 - smoothstep(EYEBALL_SHARE[0], EYEBALL_SHARE[1], norm)) * (rel[:, 0] > 0)
                                   * (dist < lm["eye_radius"] + EYEBALL_REACH) * keep)

        yy = sign * y
        ridge = smoothstep(BROW_Z[0], BROW_Z[1], z) * (1 - smoothstep(BROW_Z[2], BROW_Z[3], z))
        ridge *= smoothstep(BROW_Y[0], BROW_Y[1], yy) * (1 - smoothstep(BROW_Y[2], BROW_Y[3], yy))
        ridge *= x > BROW_FRONT
        bi, bo = lm["brow_inner"], lm["brow_outer"]
        t = np.clip((yy - bi.y) / (bo.y - bi.y), 0.0, 1.0)
        t = t * t * (3 - 2 * t)
        out[f"{side}_BrowInner"] = ridge * (1 - t)
        out[f"{side}_BrowOuter"] = ridge * t
    return out


def weight_face(mesh, lm):
    """Writes the face weights into `mesh`'s vertex groups (see the module doc). Only vertices
    weighted mostly to Head change. Returns the per-bone vertex counts."""
    co = np.array([v.co[:] for v in mesh.data.vertices])
    w, names = weight_matrix(mesh)
    head = names.index(PARENT)
    on_head = w.argmax(1) == head
    fields = face_fields(co, lm)
    for name in FACE_BONES:
        if name not in names:
            mesh.vertex_groups.new(name=name)
            names.append(name)
    w = np.pad(w, ((0, 0), (0, len(names) - w.shape[1])))
    for side in "LR":  # the lids' shares come first: the eyeball takes what they leave
        lids = fields[f"{side}_LidUpper"] + fields[f"{side}_LidLower"]
        fields[f"{side}_Eyeball"] = np.minimum(fields[f"{side}_Eyeball"], np.clip(1 - lids, 0.0, 1.0))
    # The face bones' shares come out of the vertex's Head weight only: the other bones' (the
    # neck's under the jaw) are left as they were.
    # At most MAX_INFLUENCES per vertex: the face bones take the places the vertex's own bones
    # leave (Head's too once it has nothing left), largest first; what they cannot take stays
    # on Head. Where Head's remainder would take the last place, the kept face bones take it
    # too, pro rata, if it is at most HEAD_ABSORB of Head's weight (Tripo left a few thousandths
    # of the spine and clavicles on the jaw's sides and the mouth's corners: kept off the jaw
    # there, the skin folded as it opened).
    face = np.stack([fields[n] * on_head for n in FACE_BONES], 1)
    face[face < 1e-4] = 0.0
    # The chin and lower lip go wholly on the jaw: Tripo left a few hundredths of the spine's on
    # the chin, which would drag it when the jaw opens.
    whole = on_head & (fields["Jaw"] >= 1.0) & (face.sum(1) - face[:, FACE_BONES.index("Jaw")] < 1e-4)
    w[whole] = 0.0
    w[whole, head] = 1.0
    total = face.sum(1)
    room = w[:, head]
    over = total > room
    face[over] *= (room[over] / total[over])[:, None]
    for i in np.nonzero(face.sum(1) > 0)[0]:
        others = np.count_nonzero(w[i] > 1e-4) - 1  # the vertex's own bones but Head
        order = np.argsort(-face[i])
        kept, scale = 0, 1.0
        for k in range(1, np.count_nonzero(face[i]) + 1):
            if others + k > MAX_INFLUENCES:
                break
            keep = face[i, order[:k]].sum()
            left = room[i] - keep
            if left <= 1e-4 or others + k + 1 <= MAX_INFLUENCES:
                kept, scale = k, 1.0
            elif left <= HEAD_ABSORB * room[i]:
                kept, scale = k, room[i] / keep  # Head's small remainder would cost the place
        face[i, order[kept:]] = 0.0
        face[i, order[:kept]] *= scale
    cols = [names.index(n) for n in FACE_BONES]
    w[:, head] -= face.sum(1)
    w[:, cols] += face
    w[w < 1e-4] = 0.0
    w /= w.sum(1, keepdims=True)
    changed = np.nonzero(on_head & (face.sum(1) > 0))[0]
    groups = mesh.vertex_groups
    for i in changed:
        for g in range(len(names)):
            if w[i, g] > 0:
                groups[g].add([int(i)], float(w[i, g]), "REPLACE")
            else:
                groups[g].remove([int(i)])
    counts = {n: int((w[:, names.index(n)] > 0.01).sum()) for n in FACE_BONES}
    log(f"face weights on {len(changed)} vertices: " + ", ".join(f"{n} {c}" for n, c in counts.items()))
    return counts


def add_face(arm, mesh, spec, bvh):
    """Bones, weights and the eyes' paint; returns the landmarks."""
    lm = landmarks(spec, bvh)
    add_bones(arm, lm)
    weight_face(mesh, lm)
    paint_face(mesh, lm)
    add_lid_shells(mesh, lm)
    return lm


# --- Lid shells -----------------------------------------------------------------------------------


# The upper lid of each eye is a shell added to the mesh (Tripo's lid is a band of skin around a
# boxy socket: turned over the eye its skin faced the ground and rendered dark; slid down, it closed
# as a flat panel). The shell lies on a sphere SHELL_GAP outside the eyeball's, across the opening
# (SHELL_COLUMNS columns from the inner corner out to SHELL_OUTER of its radius: the outer corner
# is past the eyeball's side), wholly on LidUpper, which turns about the eye's lateral axis: so it
# stays on its sphere, its normals stay radial and it lights like the eyeball. At rest its edge is
# SHELL_TUCK degrees above the upper rim, under the rim's skin; the blink's turn brings its edge, in
# every column, BLINK_OVERSHOOT degrees or more past the meeting line (behind the risen lower lid).
# Rows SHELL_STEP degrees apart, up to SHELL_TOP past the turn (closed, it still reaches under the
# rim). Its texture is painted into a free patch of the base texture (SHELL_PATCH texels, SHELL_PAD
# round it, a column per shell column's share, a row per angle from the edge), in the skin of the
# cheeks under the eyes (the median of both cheeks' texels in SHELL_CHEEK: model units, y
# half-width, z from and to below the eye's centre; both, so the two lids match: Tripo painted the
# cheeks unlike each other, baked a shadow into the socket's own texels, and the forehead's skin
# is paler):
# the lash line (that skin at SHELL_LASH_SHADE) over the first SHELL_LASH degrees, then the skin,
# and back to half the lash's shade over the last SHELL_CREASE degrees below the turn
# (closed, just under the rim: the crease where the closed lid meets it). Casting the lid's own
# skin onto it crossed the atlas's islands and patched it.
SHELL_GAP = 0.0008
SHELL_COLUMNS = 14
SHELL_OUTER = 0.94
SHELL_TUCK = 1.0
SHELL_STEP = 4.0
SHELL_TOP = 6.0
SHELL_PATCH = (8, 128)  # texels across, along
SHELL_PAD = 8
SHELL_LASH = (1.5, 5.0)  # degrees from the edge: full lash within, none past
SHELL_LASH_SHADE = 0.45
SHELL_CREASE = 12.0
SHELL_CHEEK = (0.008, 0.037, 0.053)


def shell_columns(lm):
    """The shell's columns (left eye): lateral offsets from the eye's centre, and from the
    opening's centre (the `dy` of `rim_elevations`)."""
    e = lm["eye"]
    oc, oh = lm["opening"]
    r = lm["eye_radius"] + SHELL_GAP
    y = np.linspace(oc.y - oh.y - e.y, min(oc.y + oh.y - e.y, SHELL_OUTER * r), SHELL_COLUMNS)
    return y, y + e.y - oc.y


def shell_turn(lm):
    """Degrees the shell turns to close: enough that every column's edge, from SHELL_TUCK above
    its upper rim, reaches BLINK_OVERSHOOT past its meeting line."""
    _, dy = shell_columns(lm)
    up, _, meet = rim_elevations(lm, dy)
    return float(np.max(up + SHELL_TUCK - meet)) + BLINK_OVERSHOOT


def shell_patch(mesh, lm, turn, top):
    """Paints the shells' texture into a free patch of the base texture (no triangle's texels
    within SHELL_PAD); returns uv(column share, degrees from the edge) into it."""
    from base_masks import triangle_texels
    img = base_image(mesh)
    size = img.size[0]
    me = mesh.data
    me.calc_loop_triangles()
    uv = me.uv_layers.active.data
    used = np.zeros((size, size), bool)
    for t in me.loop_triangles:
        r = triangle_texels([uv[l].uv[:] for l in t.loops], size)
        if r is not None:
            used[r[0]] |= r[1]
    w, h = SHELL_PATCH[0] + 2 * SHELL_PAD, SHELL_PATCH[1] + 2 * SHELL_PAD
    free = next(((x, y) for y in range(0, size - h, 8) for x in range(0, size - w, 8)
                 if not used[y:y + h, x:x + w].any()), None)
    if free is None:
        raise SystemExit(f"face_rig: no free {w} x {h} patch in the base texture for the lid shells")
    x0, y0 = free
    px = np.array(img.pixels[:], dtype=np.float32).reshape(size, size, 4)
    flat = px.reshape(-1, 4)
    cheeks = []
    for sign in (1.0, -1.0):
        ec = np.array(lm["eye"][:]) * (1, sign, 1)
        cheeks.append(surface_texels(mesh, lambda c: c[0] > ec[0] and abs(c[1] - ec[1]) < SHELL_CHEEK[0]
                                     and ec[2] - SHELL_CHEEK[2] < c[2] < ec[2] - SHELL_CHEEK[1])[0])
    skin = np.median(flat[np.concatenate(cheeks), :3], 0)
    deg = (np.clip(np.arange(h) - SHELL_PAD, 0, SHELL_PATCH[1] - 1) + 0.5) / SHELL_PATCH[1] * top
    lash = 1 - smoothstep(SHELL_LASH[0], SHELL_LASH[1], deg)
    crease = 0.5 * smoothstep(turn - SHELL_CREASE, turn, deg)
    shade = 1 - (1 - SHELL_LASH_SHADE) * np.maximum(lash, crease)
    px[y0:y0 + h, x0:x0 + w, :3] = (skin * shade[:, None])[:, None, :]
    px[y0:y0 + h, x0:x0 + w, 3] = 1.0
    img.pixels.foreach_set(px.ravel())
    img.update()
    log(f"lid shells' texture: texels ({x0}, {y0}) to ({x0 + w}, {y0 + h}), skin {tuple(round(float(c), 3) for c in skin)}")

    def at(share, d):
        return Vector(((x0 + SHELL_PAD + share * (SHELL_PATCH[0] - 1) + 0.5) / size,
                       (y0 + SHELL_PAD + d / top * SHELL_PATCH[1]) / size))
    return at


def add_lid_shells(mesh, lm):
    """Joins the two lid shells into `mesh` (model space), weighted wholly to L_/R_LidUpper,
    textured in the cheeks' skin with a lash line and a crease (`shell_patch`)."""
    if any(abs(a - b) > 1e-6 for r0, r1 in zip(mesh.matrix_world, Matrix.Identity(4)) for a, b in zip(r0, r1)):
        raise SystemExit("face_rig: the base's mesh is not at the origin, unrotated")
    me = mesh.data
    radius = lm["eye_radius"] + SHELL_GAP
    co = np.array([v.co[:] for v in me.vertices])
    ball = np.nonzero(np.array([sum(g.weight for g in v.groups if mesh.vertex_groups[g.group].name.endswith("_Eyeball"))
                                for v in me.vertices]) > 0.5)[0]
    eye_l = np.array(lm["eye"][:])
    reach = max(np.linalg.norm(co[i] - (eye_l if co[i][1] > 0 else eye_l * (1, -1, 1))) for i in ball)
    if reach >= radius:
        raise SystemExit(f"face_rig: an eyeball vertex is {reach:.4f} from its centre, through the lid shell at {radius:.4f}")
    turn = shell_turn(lm)
    ys, dy = shell_columns(lm)
    up, _, _ = rim_elevations(lm, dy)
    edge = up + SHELL_TUCK
    rows = int(math.ceil((turn + SHELL_TOP) / SHELL_STEP)) + 1
    uv_at = shell_patch(mesh, lm, turn, (rows - 1) * SHELL_STEP)
    verts, uvs, faces, groups = [], [], [], {}
    for side, sign in (("L", 1.0), ("R", -1.0)):
        e = Vector((eye_l[0], sign * eye_l[1], eye_l[2]))
        first = len(verts)
        for i, (y, edge_c) in enumerate(zip(ys, edge)):
            rho = math.sqrt(radius * radius - y * y)
            axis = e + Vector((0.0, sign * y, 0.0))
            for j in range(rows):
                t = math.radians(edge_c + j * SHELL_STEP)
                verts.append(axis + rho * Vector((math.cos(t), 0.0, math.sin(t))))
                uvs.append(uv_at(i / (SHELL_COLUMNS - 1), j * SHELL_STEP))
        for i in range(SHELL_COLUMNS - 1):
            for j in range(rows - 1):
                q = [first + i * rows + j, first + (i + 1) * rows + j, first + (i + 1) * rows + j + 1, first + i * rows + j + 1]
                faces.append(q if sign > 0 else q[::-1])  # outward, the right side mirrored
        groups[f"{side}_LidUpper"] = list(range(first, len(verts)))
    shell = bpy.data.meshes.new("lid_shells")
    shell.from_pydata([v[:] for v in verts], [], faces)
    layer = shell.uv_layers.new(name=me.uv_layers.active.name)
    for poly in shell.polygons:
        for li, vi in zip(poly.loop_indices, poly.vertices):
            layer.data[li].uv = uvs[vi]
    shell.materials.append(me.materials[0])
    shell.shade_smooth()
    obj = bpy.data.objects.new("lid_shells", shell)
    for c in mesh.users_collection:
        c.objects.link(obj)
    for name, ids in groups.items():
        obj.vertex_groups.new(name=name).add(ids, 1.0, "REPLACE")
    bpy.ops.object.mode_set(mode="OBJECT")
    bpy.ops.object.select_all(action="DESELECT")
    obj.select_set(True)
    mesh.select_set(True)
    bpy.context.view_layer.objects.active = mesh
    bpy.ops.object.join()
    log(f"lid shells: {len(verts)} vertices, radius {radius:.4f} (eyeball's farthest vertex {reach:.4f}), "
        f"{rows} rows, closing turn {turn:.1f} deg, rest edge {edge.min():.1f} to {edge.max():.1f} deg "
        f"(upper rim {up.min():.1f} to {up.max():.1f})")


# --- Paint ----------------------------------------------------------------------------------------


# Tripo painted the two eyes differently (a brown iris on the right, a grey-green one on the left
# with more white showing): the left eye's paint is the right one's, mirrored, within EYE_MIRROR
# (model units from the eye's centre; full within the first, blended out to the second). The mesh
# is symmetric, so the mirror image of a point is on the surface.
EYE_MIRROR = (0.036, 0.046)
# The upper lid's skin is painted up to LID_PAINT of the way to the forehead's skin (FOREHEAD: z
# from, to; |y| at most; x at least): Tripo painted it as dark socket shade, which a closing lid
# stretched over the eye. Smooth bands, not the lid's weights (whole triangles, hard-edged): in
# degrees of elevation past the upper rim, from LASH_KEEP (the lash line keeps its paint) up to
# LID_TOP; across, within LID_ACROSS of the opening's half-width; out to LID_REACH from the eyeball.
LASH_KEEP = (2.0, 6.0)
LID_TOP = (16.0, 30.0)
LID_ACROSS = (0.8, 1.25)
LID_PAINT = 1.0
FOREHEAD = (0.86, 0.89, 0.03, 0.09)


def base_image(mesh):
    images = {n.image for m in mesh.data.materials if m and m.node_tree
              for n in m.node_tree.nodes if n.type == "TEX_IMAGE" and n.image}
    if len(images) != 1:
        raise SystemExit(f"face_rig: expected one base texture on {mesh.name}, found {len(images)}")
    return images.pop()


def surface_texels(mesh, keep):
    """Texels of the base texture on the triangles `keep(centroid)` selects: (flat texel indices,
    rest positions, triangle index, barycentric weights)."""
    from base_masks import triangle_texels
    me = mesh.data
    me.calc_loop_triangles()
    size = base_image(mesh).size[0]
    uv = me.uv_layers.active.data
    co = np.array([v.co[:] for v in me.vertices])
    ids, pos, tri_of, bary = [], [], [], []
    for t in me.loop_triangles:
        tri = co[list(t.vertices)]
        if not keep(tri.mean(0)):
            continue
        r = triangle_texels([uv[l].uv[:] for l in t.loops], size)
        if r is None:
            continue
        area, inside, l0, l1 = r
        ys, xs = np.mgrid[area]
        b = np.stack([l0[inside], l1[inside], 1 - l0[inside] - l1[inside]], 1)
        ids.append(ys[inside] * size + xs[inside])
        pos.append(b @ tri)
        tri_of.append(np.full(len(b), t.index))
        bary.append(b)
    return np.concatenate(ids), np.concatenate(pos), np.concatenate(tri_of), np.concatenate(bary)


def sample(px, uv):
    """Bilinear samples of `px` (h x w x c, rows from v = 0) at UV coordinates (n x 2)."""
    h, w = px.shape[:2]
    x = np.clip(uv[:, 0] * w - 0.5, 0, w - 1.001)
    y = np.clip(uv[:, 1] * h - 0.5, 0, h - 1.001)
    x0, y0 = x.astype(int), y.astype(int)
    fx, fy = (x - x0)[:, None], (y - y0)[:, None]
    return ((px[y0, x0] * (1 - fx) + px[y0, x0 + 1] * fx) * (1 - fy)
            + (px[y0 + 1, x0] * (1 - fx) + px[y0 + 1, x0 + 1] * fx) * fy)


def paint_face(mesh, lm):
    """Repaints the base texture in place (the build exports it): the left eye's region from the
    right's, mirrored (EYE_MIRROR); then on both sides the upper lid's skin towards the forehead's
    (LID_PAINT)."""
    from mathutils.bvhtree import BVHTree
    from mathutils.interpolate import poly_3d_calc
    img = base_image(mesh)
    size = img.size[0]
    px = np.array(img.pixels[:], dtype=np.float32).reshape(size, size, 4)
    src = px.copy()
    flat = px.reshape(-1, 4)
    me = mesh.data
    me.calc_loop_triangles()
    uv = me.uv_layers.active.data
    co = [v.co.copy() for v in me.vertices]
    eye_l = np.array(lm["eye"][:])

    # 1. The left eye's region: each texel takes the colour at its mirror image on the right side.
    right = [t for t in me.loop_triangles if sum(co[i].y for i in t.vertices) < 0]
    bvh = BVHTree.FromPolygons(co, [t.vertices[:] for t in right])
    ids, pos, _, _ = surface_texels(mesh, lambda c: c[1] > 0 and np.linalg.norm(c - eye_l) < EYE_MIRROR[1] + 0.01)
    f = 1 - smoothstep(EYE_MIRROR[0], EYE_MIRROR[1], np.linalg.norm(pos - eye_l, axis=1))
    on = f > 0
    ids, pos, f = ids[on], pos[on], f[on]
    uvs = np.zeros((len(pos), 2))
    for k, p in enumerate(pos):
        loc, _, fi, _ = bvh.find_nearest(Vector((p[0], -p[1], p[2])))
        t = right[fi]
        b = poly_3d_calc([co[i] for i in t.vertices], loc)
        uvs[k] = sum(bk * np.array(uv[l].uv[:]) for bk, l in zip(b, t.loops))
    flat[ids] = flat[ids] * (1 - f[:, None]) + sample(src, uvs) * f[:, None]
    log(f"paint: left eye from the right one's mirror image, {len(ids)} texels")

    # 2. The upper lids' skin towards the forehead's.
    ids_f, pos_f, _, _ = surface_texels(mesh, lambda c: FOREHEAD[0] < c[2] < FOREHEAD[1] and abs(c[1]) < FOREHEAD[2]
                                         and c[0] > FOREHEAD[3])
    ref = flat[ids_f].mean(0)
    for side, sign in (("L", 1.0), ("R", -1.0)):
        e = lm["eye"] if side == "L" else mirrored(lm["eye"])
        ec = np.array(e[:])
        ids, pos, _, _ = surface_texels(
            mesh, lambda c: sign * c[1] > 0 and np.linalg.norm(c - ec) < lm["eye_radius"] + LID_REACH[1] + 0.005)
        rel = pos - ec
        elev = np.degrees(np.arctan2(rel[:, 2], rel[:, 0]))
        dy = sign * (pos[:, 1] - sign * lm["opening"][0].y)
        up_c, _, _ = rim_elevations(lm, dy)
        g = (LID_PAINT * smoothstep(LASH_KEEP[0], LASH_KEEP[1], elev - up_c)
             * (1 - smoothstep(LID_TOP[0], LID_TOP[1], elev - up_c))
             * (1 - smoothstep(LID_ACROSS[0], LID_ACROSS[1], np.abs(dy) / lm["opening"][1].y))
             * (1 - smoothstep(lm["eye_radius"] + LID_REACH[0], lm["eye_radius"] + LID_REACH[1],
                               np.linalg.norm(rel, axis=1))))
        flat[ids] = flat[ids] * (1 - g[:, None]) + ref * g[:, None]
        log(f"paint: {side} upper lid towards the forehead's skin {tuple(round(float(c), 3) for c in ref[:3])}, "
            f"{int((g > 0.05).sum())} texels")
    img.pixels.foreach_set(px.ravel())
    img.update()


# --- Pieces that follow the face ----------------------------------------------------------------


BEARD_BONES = ("Jaw", "L_MouthCorner", "R_MouthCorner")
HANG = (0.01, 0.06)  # model units off the skin (follow_face)
HANG_KEEP = 0.35
# The moustache too: its fringe lies on the lower lip at the corners, and kept off the jaw it stayed
# put while the lip under it moved (the creator's follow check failed it).
MOUSTACHE_BONES = BEARD_BONES
# Brows follow the brow bones only: the lids close under them and the brows stay, as a real brow
# does (following the lid's skin, they sagged into the eye).
BROW_BONES = ("L_BrowInner", "L_BrowOuter", "R_BrowInner", "R_BrowOuter")


def follow_face(obj, body, arm, bones):
    """Skins a head piece (a beard, a moustache, brows) to the face under it, so it moves with
    the skin when the face does: each of its vertices takes the body's weights at the nearest
    point of the head's skin (interpolated over that triangle), kept to `bones` (BEARD_BONES,
    MOUSTACHE_BONES, BROW_BONES), the rest of its share on Head; at most MAX_INFLUENCES,
    normalised. Only the head's visible skin is a source (not the lid shells under it), so a
    beard hanging below the chin takes the chin's weights, not the chest's; and it hangs: a
    vertex off the skin keeps less of the face bones' shares, down to HANG_KEEP from HANG[1] off
    (all of them within HANG[0]), so the jaw opening does not swing a long beard's tip into the
    chest while the beard on the skin moves with it. `obj` and `body` in the base's bind pose
    (model space);
    `obj` is then parented to `arm` with an Armature modifier, ready for a skinned export.
    Returns {bone: vertices it moves}."""
    from mathutils.bvhtree import BVHTree
    from mathutils.interpolate import poly_3d_calc

    w, names = weight_matrix(body)
    head_cols = [i for i, n in enumerate(names) if n == PARENT or n in FACE_BONES]
    on_head = w[:, head_cols].sum(1) > 0.5
    on_head &= w[:, [names.index(f"{s}_LidUpper") for s in "LR"]].sum(1) < 0.5
    me = body.data
    me.calc_loop_triangles()
    co = [body.matrix_world @ v.co for v in me.vertices]
    tris = [t.vertices[:] for t in me.loop_triangles if all(on_head[i] for i in t.vertices)]
    bvh = BVHTree.FromPolygons(co, tris)
    keep = [names.index(n) for n in (PARENT, *bones) if n in names]
    if len(keep) != 1 + len(bones):
        raise SystemExit(f"face_rig: {body.name} lacks some of {bones}: build the base with its face rig")
    pw = np.zeros((len(obj.data.vertices), len(keep)))
    for v in obj.data.vertices:
        p = obj.matrix_world @ v.co
        loc, _, fi, _ = bvh.find_nearest(p)
        tri = tris[fi]
        bary = poly_3d_calc([co[i] for i in tri], loc)
        src = sum(b * w[i] for b, i in zip(bary, tri))
        row = src[keep]
        if "Jaw" in bones:
            row[1:] *= 1 - (1 - HANG_KEEP) * smoothstep(HANG[0], HANG[1], (p - loc).length)
        row[0] += max(0.0, 1.0 - row.sum())  # the share of bones not kept goes to Head
        pw[v.index] = row
    order = np.argsort(-pw, axis=1)
    np.put_along_axis(pw, order[:, MAX_INFLUENCES:], 0.0, axis=1)
    pw[pw < 1e-4] = 0.0
    pw /= pw.sum(1, keepdims=True)
    obj.vertex_groups.clear()
    counts = {}
    for j, gi in enumerate(keep):
        col = pw[:, j]
        on = np.nonzero(col > 0)[0]
        if not len(on):
            continue
        g = obj.vertex_groups.new(name=names[gi])
        for i in on:
            g.add([int(i)], float(col[i]), "REPLACE")
        counts[names[gi]] = int((col > 0.01).sum())
    world = obj.matrix_world.copy()
    obj.parent = arm
    obj.parent_type = "OBJECT"
    obj.matrix_world = world
    obj.modifiers.clear()
    mod = obj.modifiers.new("Armature", "ARMATURE")
    mod.object = arm
    log(f"{obj.name} follows the face: " + ", ".join(f"{n} {c}" for n, c in counts.items()))
    return counts


# --- Poses --------------------------------------------------------------------------------------


def expand(pose):
    """A pose with sided keys ("LidUpper") as {bone: {"rot", "move"}} for both sides."""
    out = {}
    for key, entry in pose.items():
        rot = tuple(entry.get("rot", (0.0, 0.0, 0.0)))
        move = tuple(entry.get("move", (0.0, 0.0, 0.0)))
        bones = side_bones(key)
        if len(bones) == 1:
            out[key] = {"rot": rot, "move": move}
        else:
            out[bones[0]] = {"rot": rot, "move": move}
            out[bones[1]] = {"rot": mirror_rot(rot), "move": mirror_move(move)}
    return out


def rot_matrix(rot_deg):
    v = Vector(rot_deg)
    if v.length < 1e-9:
        return Matrix.Identity(3)
    return Quaternion(v.normalized(), math.radians(v.length)).to_matrix()


def bake_corner_follow(pose, lm):
    """Adds CORNER_FOLLOW of the jaw's motion at each mouth corner to the corner's move."""
    jaw = pose.get("Jaw")
    if not jaw or Vector(jaw["rot"]).length < 1e-9:
        return pose
    pivot = lm["jaw_pivot"]
    for side, c in (("L", lm["mouth_corner"]), ("R", mirrored(lm["mouth_corner"]))):
        d = rot_matrix(jaw["rot"]) @ (c - pivot) + pivot - c
        entry = pose.setdefault(f"{side}_MouthCorner", {"rot": (0.0, 0.0, 0.0), "move": (0.0, 0.0, 0.0)})
        entry["move"] = tuple(m + CORNER_FOLLOW * dv for m, dv in zip(entry["move"], d))
    return pose


def blink_upper(lm, k):
    """`k` of the blink's upper lid (left side, sided keys): the shell turns down over the eye."""
    return {"LidUpper": {"rot": (0.0, k * shell_turn(lm), 0.0)}}


def poses(lm):
    """Every pose of the face JSON, both sides, follow baked."""
    out = {}
    for name, p in EXPRESSIONS.items():
        p = dict(p)
        k = p.pop("UpperClose", 0.0)
        out[name] = bake_corner_follow(expand({**p, **(blink_upper(lm, k) if k else {})}), lm)
    low = BLINK_OVERLAP * lid_spans(lm)[1]
    out["blink"] = expand({**blink_upper(lm, 1.0), "LidLower": {"rot": (0.0, -low, 0.0)}})
    out["talk_jaw"] = bake_corner_follow(expand({"Jaw": {"rot": (0.0, JAW_MAX, 0.0)}}), lm)
    out["talk_corners"] = expand(TALK_CORNERS)
    for p in out.values():
        for e in p.values():
            e["rot"] = [round(c, 4) for c in e["rot"]]
            e["move"] = [round(c, 6) for c in e["move"]]
    return out


def face_json(arm, lm, about):
    bones = arm.data.bones
    return {
        "_about": about,
        "format": 1,
        "axes": "Model axes as in Blender: +X forward, +Y left, +Z up, model units (the GLB's "
                "skeleton space is x, z, -y of these). rot: a rotation vector in degrees about the "
                "bone's head; move: model units. Poses blend linearly.",
        "bones": {n: {"head": [round(c, 5) for c in bones[n].head_local]} for n in FACE_BONES},
        "parent": PARENT,
        "eye_radius": lm["eye_radius"],
        "jaw_max_deg": JAW_MAX,
        "lid_follow": LID_FOLLOW,
        "expressions": list(EXPRESSIONS),
        "poses": poses(lm),
        "timing": TIMING,
    }


def load(path):
    with open(path) as f:
        return json.load(f)


def blend(face, amounts):
    """{bone: (rot vector deg, move)} of `amounts` ({pose name: amount}) summed; the jaw's turn is
    kept within jaw_max_deg."""
    out = {}
    for name, k in amounts.items():
        for bone, e in face["poses"][name].items():
            r, m = out.get(bone, (Vector(), Vector()))
            out[bone] = (r + Vector(e["rot"]) * k, m + Vector(e["move"]) * k)
    if "Jaw" in out and out["Jaw"][0].length > face["jaw_max_deg"]:
        r, m = out["Jaw"]
        out["Jaw"] = (r * (face["jaw_max_deg"] / r.length), m)
    return out


def apply_pose(arm, face, amounts):
    """Poses the face bones of `arm` (others untouched) to `amounts` of the named poses: each
    bone's basis is its rest frame's view of the model-space delta (turn about its head, then
    move)."""
    deltas = blend(face, amounts)
    for name in FACE_BONES:
        pb = arm.pose.bones[name]
        pb.rotation_mode = "QUATERNION"
        r, m = deltas.get(name, (Vector(), Vector()))
        rest = arm.data.bones[name].matrix_local
        head = rest.translation
        d = (Matrix.Translation(m + head) @ rot_matrix(r).to_4x4() @ Matrix.Translation(-head))
        basis = rest.inverted() @ d @ rest
        loc, rot, _ = basis.decompose()
        pb.location, pb.rotation_quaternion, pb.scale = loc, rot, Vector((1, 1, 1))
    bpy.context.view_layer.update()
