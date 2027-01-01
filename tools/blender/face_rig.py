"""Face rig v1 for a creator base (docs/dwarves.md "Face rig"): bones added to the base's armature, the face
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
  - lids: by elevation about the eyeball's centre, so turning a lid by the angle from its rim to
    the meeting line (`blink`) closes it. Per column of the opening (its rims are lower towards
    the corners), the eyeball's own vertices are weighted from 0 at the meeting line up to the
    rim's share at the rim, so each lands on the meeting line and folds under the lid; the lid
    skin holds the rim's share up to LID_HOLD past it and fades out above; limited to the eye's
    width and depth;
  - eyeballs: 1 inside the eye's opening, fading out at its rim, less what the lids take (a
    closing lid must carry its full share of the eyeball's vertices);
  - brows: the brow ridge, inner and outer shares along it, kept off the nose's bridge;
  - an L_ bone takes no weight at y <= 0 and an R_ bone none at y >= 0; at most 4 influences
    per vertex, normalised.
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
BROW_Z = (0.814, 0.826, 0.848, 0.872)  # brow ridge: fades in, full, fades out
BROW_Y = (0.004, 0.016, 0.105, 0.125)  # off the bridge of the nose, and out to the temple
BROW_FRONT = 0.05  # only the front of the head
MAX_INFLUENCES = 4

# Poses (docs/dwarves.md "Face rig"). Degrees and model units; the left side, mirrored for the right.
JAW_MAX = 5.0  # the most the jaw opens, talk accents and expressions together
CORNER_FOLLOW = 0.5  # mouth corners follow the jaw's motion at their point
LID_FOLLOW = 0.15  # lids follow the eyeballs' turn (applied by the creator)
MEET_SHARE = 0.45  # the closed lids meet this share of the way up from the lower rim to the upper
# `blink` turns each lid this much past the meeting line: lid vertices with partial weights move
# along chords (linear blend skinning) and fall a little short, which left a slit of painted eye.
BLINK_OVERLAP = 1.15
EXPRESSIONS = {
    "neutral": {},
    # The brows are modelled stern, inner ends low: at ease, he lifts them level, his mouth a little up.
    "calm": {
        "BrowInner": {"move": (0.0, 0.0, 0.0085)}, "BrowOuter": {"move": (0.0, 0.0, 0.0005)},
        "LidLower": {"rot": (0.0, -4.0, 0.0)}, "MouthCorner": {"move": (-0.001, 0.002, 0.005)},
    },
    # Eyes smile first: lower lids well up, brows high and round, the moustache up and wide with the corners.
    "happy": {
        "BrowInner": {"move": (0.001, 0.0, 0.0135)}, "BrowOuter": {"move": (0.0, 0.0, 0.006)},
        "LidUpper": {"rot": (0.0, 2.0, 0.0)}, "LidLower": {"rot": (0.0, -27.0, 0.0)},
        "MouthCorner": {"move": (-0.005, 0.009, 0.018)},
        "Jaw": {"rot": (0.0, 1.0, 0.0)},
    },
    # Brows high, lids wide, jaw dropped, corners in.
    "surprised": {
        "BrowInner": {"move": (0.001, 0.0, 0.0155)}, "BrowOuter": {"move": (0.001, 0.0, 0.011)},
        "LidUpper": {"rot": (0.0, -13.0, 0.0)}, "LidLower": {"rot": (0.0, 5.0, 0.0)},
        "MouthCorner": {"move": (0.0, -0.005, -0.001)},
        "Jaw": {"rot": (0.0, 5.0, 0.0)},
    },
    # Inner brows down and together, lids narrowed to a glare, corners down.
    "angry": {
        "BrowInner": {"move": (0.001, -0.004, -0.007)}, "BrowOuter": {"move": (0.0, 0.0, 0.005)},
        "LidUpper": {"rot": (0.0, 18.0, 0.0)}, "LidLower": {"rot": (0.0, -10.0, 0.0)},
        "MouthCorner": {"move": (0.0, -0.002, -0.005)},
    },
    # Inner brows up and together, outer ones down, heavy upper lids, corners down.
    "sad": {
        "BrowInner": {"move": (0.0, -0.002, 0.014)}, "BrowOuter": {"move": (0.0, 0.0, -0.005)},
        "LidUpper": {"rot": (0.0, 16.0, 0.0)}, "LidLower": {"rot": (0.0, -3.0, 0.0)},
        "MouthCorner": {"move": (-0.001, 0.0, -0.009)},
        "Jaw": {"rot": (0.0, 0.5, 0.0)},
    },
    # Eyes half shut under brows that sag at their ends, corners hanging.
    "tired": {
        "BrowInner": {"move": (0.0, 0.0, 0.0095)}, "BrowOuter": {"move": (0.0, 0.0, -0.005)},
        "LidUpper": {"rot": (0.0, 31.0, 0.0)}, "LidLower": {"rot": (0.0, -4.0, 0.0)},
        "MouthCorner": {"move": (-0.001, 0.0, -0.006)},
        "Jaw": {"rot": (0.0, 1.5, 0.0)},
    },
    # Straining: brows low, eyes screwed up from below, teeth set, the mouth drawn wide.
    "effort": {
        "BrowInner": {"move": (0.001, -0.004, -0.006)}, "BrowOuter": {"move": (0.0, 0.0, -0.003)},
        "LidUpper": {"rot": (0.0, 13.0, 0.0)}, "LidLower": {"rot": (0.0, -25.0, 0.0)},
        "MouthCorner": {"move": (-0.002, 0.007, 0.002)},
        "Jaw": {"rot": (0.0, 2.0, 0.0)},
    },
}
TALK_CORNERS = {"MouthCorner": {"move": (0.0, -0.003, 0.0)}}  # in as the jaw opens
# Timing (seconds) for the creator: blinks at random 2 to 6 s apart (closing in 2 frames, held 1,
# opening in 4); expressions blend over EXPRESSION_BLEND (brows: 3 to 10 frames); talk: syllables
# at random SYLLABLE apart, the jaw a little open on each and wide only on an accent every ACCENT
# syllables, the shape leading the beat by one frame.
TIMING = {
    "blink_interval": [2.0, 6.0], "blink_close": 0.067, "blink_hold": 0.033, "blink_open": 0.133,
    "expression_blend": 0.35,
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
    return up, low, low + MEET_SHARE * (up - low)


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
        # vertex between the meeting line and a rim is weighted so the lid's full turn (`blink`,
        # the middle column's) brings it onto that line; the rim and the skin past it hold the
        # rim's share, then fade.
        up_c, low_c, meet_c = rim_elevations(lm, sign * (y - ocy))
        span_up, span_low = lid_spans(lm)
        upper = np.clip((elev - meet_c) / span_up, 0.0, (up_c - meet_c) / span_up)
        upper *= 1 - smoothstep(up_c + LID_HOLD, up_c + LID_HOLD + LID_FADE, elev)
        lower = np.clip((meet_c - elev) / span_low, 0.0, (meet_c - low_c) / span_low)
        lower *= 1 - smoothstep(-low_c + LID_HOLD, -low_c + LID_HOLD + LID_FADE, -elev)
        out[f"{side}_LidUpper"] = upper * near
        out[f"{side}_LidLower"] = lower * near
        norm = np.sqrt(((y - ocy) / oh.y) ** 2 + ((z - oc.z) / oh.z) ** 2)
        out[f"{side}_Eyeball"] = ((1 - smoothstep(EYEBALL_SHARE[0], EYEBALL_SHARE[1], norm)) * (rel[:, 0] > 0)
                                   * (dist < lm["eye_radius"] + 0.006) * keep)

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
    # on Head.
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
        for k in range(len(order) + 1):
            keep = face[i, order[:k]].sum()
            places = others + k + (1 if room[i] - keep > 1e-4 else 0)
            if places > MAX_INFLUENCES:
                break
            kept = k
        face[i, order[kept:]] = 0.0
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
    """Bones and weights; returns the landmarks."""
    lm = landmarks(spec, bvh)
    add_bones(arm, lm)
    weight_face(mesh, lm)
    return lm


# --- Pieces that follow the face ----------------------------------------------------------------


BEARD_BONES = ("Jaw", "L_MouthCorner", "R_MouthCorner")
# The moustache too: its fringe lies on the lower lip at the corners, and kept off the jaw it stayed
# put while the lip under it moved (the creator's follow check failed it).
MOUSTACHE_BONES = BEARD_BONES
# Brows sit just above the upper lids' fold, which bulges forward as a blink turns it down: they
# take the lids' share of the skin under them too, so they ride it instead of sinking into it.
BROW_BONES = ("L_BrowInner", "L_BrowOuter", "R_BrowInner", "R_BrowOuter", "L_LidUpper", "R_LidUpper")


def follow_face(obj, body, arm, bones):
    """Skins a head piece (a beard, a moustache, brows) to the face under it, so it moves with
    the skin when the face does: each of its vertices takes the body's weights at the nearest
    point of the head's skin (interpolated over that triangle), kept to `bones` (BEARD_BONES,
    MOUSTACHE_BONES, BROW_BONES), the rest of its share on Head; at most MAX_INFLUENCES,
    normalised. Only the head's skin is a source, so a beard hanging below the chin takes the
    chin's weights, not the chest's. `obj` and `body` in the base's bind pose (model space);
    `obj` is then parented to `arm` with an Armature modifier, ready for a skinned export.
    Returns {bone: vertices it moves}."""
    from mathutils.bvhtree import BVHTree
    from mathutils.interpolate import poly_3d_calc

    w, names = weight_matrix(body)
    head_cols = [i for i, n in enumerate(names) if n == PARENT or n in FACE_BONES]
    on_head = w[:, head_cols].sum(1) > 0.5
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


def poses(lm):
    """Every pose of the face JSON, both sides, follow baked."""
    out = {name: bake_corner_follow(expand(p), lm) for name, p in EXPRESSIONS.items()}
    up, low = (BLINK_OVERLAP * s for s in lid_spans(lm))
    out["blink"] = expand({"LidUpper": {"rot": (0.0, up, 0.0)}, "LidLower": {"rot": (0.0, -low, 0.0)}})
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
