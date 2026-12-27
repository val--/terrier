"""Splits the two identity sheets (Tripo models of four busts each) into hair, beard and moustache
pieces, fits them to the male_v3 base and writes them into the creator's catalogue.

    blender -b --factory-startup -P tools/blender/fit_identity.py [-- --finish]

- Sheets: assets/characters/pieces/identity-h (four hairstyles) and identity-b (three beards and a
  moustache), each one image-to-model of a sheet of busts of v3-b in grey hair
  (assets/concept/dwarf-variants/identity-v1). A sheet's model is four closed busts.
- Split: each bust's faces are hair where their texels are grey (low saturation), skin otherwise.
  The hair faces' connected pieces smaller than MIN_SHARE of the largest (the eyebrows Tripo
  painted, the eyes' whites) are dropped, and so are the skin faces: what is left is an open shell,
  its underside missing where it met the skin.
- Fit: each bust is laid on male_v3's head by its skin. A trimmed ICP (rotation, uniform scale,
  translation) from several turns about the vertical keeps the best match of the bust's skin to
  male_v3's head and shoulders, then again on the head alone; a smooth warp then moves the bust's
  skin onto his (warp_field), carrying the hair. Skin-painted hair is mended (back_cap,
  mend_holes) and greyed (repaint), the rim's spikes trimmed (trim_spikes), long edges near the
  body split (densify) and the hair pushed off the skin (fit_pieces.push_out).
- Braids (braid_fix): the redone braids bust (prompts.md, braids-back) kept one braid over the
  front of the shoulder: it is cut off, and the half with the back braid mirrored.
- Rig: hair_long and hair_braids are skinned on the head, neck and spine bones (skin_hair); the
  beards and the moustache are skinned to follow the face (face_rig.follow_face: the jaw and the
  mouth corners); the other hair is rigid on Head.
- Checks: each hair piece against each beard and the moustache, and the beards and the moustache
  against hard hat B, are reported; every clip (fit_pieces.check_clips, only the pieces going into
  the body: the head under an open shell would count as inside it). The run fails when a contact
  in idle or walk, or in a face pose, goes deeper than fit_pieces.MAX_STILL_DEPTH.
- `--finish`: GLBs in godot/models/parts/<slot>/ with a colour mask (r: the whole piece) and, for
  hair, a region map (README, Head layers), their sidecars, and lossless .import files for both.
- `--regions`: only the region maps, from the catalogue's hair as it is. After `--finish`, run
  mend_braids.py (the braids' nape), then this again.
"""

import json
import math
import os
import sys

import bmesh
import bpy
import numpy as np
from mathutils import Matrix, Vector
from mathutils.bvhtree import BVHTree
from mathutils.kdtree import KDTree

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import face_rig  # noqa: E402
import fit_pieces as F  # noqa: E402

SHEETS = {"identity-h": "hair", "identity-b": "beard"}
# Each sheet's busts, largest (most vertices) first: slot, id, name. Checked on the renders.
CUTS = {
    "identity-h": [("hair", "hair_braids", "Back braids"), ("hair", "hair_long", "Long hair"),
                   ("hair", "hair_topknot", "Topknot"), ("hair", "hair_crop", "Short crop")],
    "identity-b": [("beard", "beard_braided", "Braided beard"), ("beard", "beard_forked", "Forked beard"),
                   ("beard", "beard_short", "Short beard"), ("moustache", "moustache_handlebar", "Handlebar moustache")],
}
GREY_SAT = 0.33  # a texel is grey hair under this saturation (skin, lit or shaded: above 0.45)
MIN_SHARE = 0.08  # hair pieces under this share of a bust's largest are dropped
CLEAR = 0.002  # hair off the skin
MAX_EDGE, NEAR_BODY = 0.008, 0.015  # see densify
PUSH_RADIUS = 0.03
TARGET_ABOVE = 0.62  # male_v3's head, neck and shoulders' top: what a bust is matched to
ICP_TURNS = 12  # starting turns about the vertical
ICP_STEPS = 40
ICP_KEEP = 0.7  # the share of nearest pairs each step fits
HEAD_NEAR = 0.03  # the second ICP keeps the skin points this near male_v3's head after the first
WARP_NEAR = 12
WARP_MAX = 0.04
# Grey faces that are not the piece, by where they land on male_v3 (model units, +X forward):
# the eyes' whites and the eyebrows Tripo painted on every bust.
# For beards also the bald scalp's pale highlights (above the sideburns' top), the bust's
# shoulders and back, and the mouth, which stays open (male_v3's own mouth shows through).
DROP = {
    "hair": lambda c: c.x > 0.06 and abs(c.y) < 0.13 and c.z < 0.85,
    "beard": lambda c: ((c.z > 0.79 and abs(c.y) < 0.105 and c.x > 0.07) or c.z > 0.835
                        or (0.69 < c.z < 0.745 and abs(c.y) < 0.055 and c.x > 0.14)  # the mouth
                        or (c.z < 0.70 and abs(c.y) > 0.12) or c.x < -0.07),
}
MEND_RADIUS, MEND_SHARE, MEND_ROUNDS = 0.025, 0.6, 3  # see mend_holes
MEND = {"beard": lambda c: c.z < 0.765}  # beards: mended below the nose only (not the cheeks)
# Per piece: more that is not it. The moustache: a patch by the left eye.
DROP_MORE = {"moustache_handlebar": lambda c: c.z > 0.775}
SPIKE_ROUNDS, RIM_SMOOTH = 2, 4  # see trim_spikes
# Braids (see braid_fix): the front braid's remnant on -Y (by the ear, below the hair over it),
# the middle braid Tripo added on the side it did not see, and the plane they are mirrored across.
BRAID_FRONT = lambda c: c.y < 0 and c.x > -0.06 and c.z < 0.80
BRAID_MIDDLE = lambda c: c.z < 0.745 and c.y > -0.045
# Hair regions (README, Head layers), by where a face is on male_v3: below the brim line of a
# hat (hard hat B's brim, level) hair_long; above it, hair_top more than TOP_ELEVATION degrees up
# from the head's centre at the brim line, hair_back within BACK_AZIMUTH degrees of straight back,
# hair_sides the rest (temples, over the ears, the fringe). Above the brim line, hair standing more
# than PROUD off the skull (the topknot's bun, the fullest of the long hair) is hair_top too: a hat
# presses it down, and drawn under one it would come out through the hat.
REGION_IDS = {"hair_top": 1, "hair_sides": 2, "hair_back": 3, "hair_long": 4}
BRIM_Z, HEAD_CX = 0.866, -0.009  # hard hat B's brim as fit_pieces fits it (checked in check())
UNDER_BRIM = 0.020  # the line is this much higher: where the brim meets the head, out of sight
UNDER_BRIM_CROWN = 0.0185  # and on CROWN_ONLY
# CROWN_ONLY's nape is pressed to this off the skull above the brim line, or it came through the tighter hats.
PRESSED = 0.013
TOP_ELEVATION, BACK_AZIMUTH = 45.0, 60.0
PROUD = 0.025
# The topknot (shaved sides): all its hair above the brim line is the gathered crown, hair_top;
# its back and sides hug the skull so closely that a hat's shell came down through them.
CROWN_ONLY = ("hair_topknot",)
# The braids' hairline was high and the temples bare: the front of the hair is drawn down the
# forehead to the crop's hairline (see braid_hairline), about the head's centre HAIRLINE_CENTRE,
# fully within HAIRLINE_FULL degrees of straight ahead, fading out by HAIRLINE_FADE.
HAIRLINE_CENTRE = (HEAD_CX, 0.0, 0.80)
HAIRLINE_FULL, HAIRLINE_FADE, HAIRLINE_MAX = 60.0, 80.0, 1.6
# The handlebar moustache, scaled about the middle of its inner ends (under the nose): its tips
# came out past the ears and showed from behind. Checked: inside the ears' reach (the head's widest
# at the tips' height) and hidden behind the head from behind (straight, and up to 10 degrees off).
MOUSTACHE_SCALE = 0.67
MOUSTACHE_NARROW = 0.8  # and its width by this again: at 0.67 alone the tips showed 10 degrees off straight back
BEHIND = (-10.0, -5.0, 0.0, 5.0, 10.0)  # the views from behind checked, degrees off straight back
REGION_BLEED = 8  # texels each region's id is grown into the gutters
TEXTURE_FORMAT = "JPEG"  # the repainted sheet, packed, would go out as a 3.5 MB PNG per piece
# Hair down the neck and back would go through it when the head turns and nods if it were rigid
# on Head: these are skinned instead (see skin_hair), on the head, neck and spine bones only.
# The crop too: a bowed head brought the neck out through its nape.
SKINNED = ("hair_long", "hair_braids", "hair_crop")
# Slots skinned to follow the face (face_rig.follow_face): the jaw and mouth corners carry them.
FOLLOW = {"beard": face_rig.BEARD_BONES, "moustache": face_rig.MOUSTACHE_BONES}
# The beards' rims stood off the cheeks and jaw, air showing under them: seated on the face
# (fit_pieces.seat_on_face) before the push off the skin.
SEATED = ("beard_short", "beard_forked", "beard_braided")
HAIR_BONES = ("Head", "NeckTwist01", "NeckTwist02", "Spine02", "Spine01")
HAIR_SMOOTH_BELOW = 0.80  # weights blended below the ears (fit_pieces.skin_to's skirt blend)
BACK_X, CAP_FLOOR = -0.02, 0.74  # see back_cap
PREVIEW = os.path.join(F.ROOT, "out/fit-identity/fit_identity.blend")
log = F.log


def load_sheet(sheet):
    """The sheet's model, seams welded, split into its busts (largest first)."""
    path = os.path.join(F.PIECES, sheet, "source/01-image-to-model/model.glb")
    before = set(bpy.data.objects)
    bpy.ops.import_scene.gltf(filepath=path)
    new = [o for o in bpy.data.objects if o not in before]
    mesh = next(o for o in new if o.type == "MESH")
    for o in new:
        if o is not mesh:
            bpy.data.objects.remove(o)
    mesh.data.transform(mesh.matrix_world)
    mesh.matrix_world = Matrix()
    bm = bmesh.new()
    bm.from_mesh(mesh.data)
    bmesh.ops.remove_doubles(bm, verts=bm.verts, dist=1e-5)
    bm.to_mesh(mesh.data)
    bm.free()
    F.select_only(mesh)
    bpy.ops.mesh.separate(type="LOOSE")
    busts = [o for o in bpy.data.objects if o.type == "MESH" and (o is mesh or o.name.startswith(mesh.name))]
    busts.sort(key=lambda o: -len(o.data.vertices))
    if len(busts) != 4:
        sys.exit(f"fit_identity: {sheet}: {len(busts)} parts, not four busts")
    return busts


def texture_of(obj):
    image = next(n for n in obj.data.materials[0].node_tree.nodes if n.type == "TEX_IMAGE").image
    w, h = image.size
    return np.array(image.pixels[:], dtype=np.float32).reshape(h, w, 4)[..., :3]


def grey_faces(obj, px):
    """Per face: True where most of its centre and corners fall on grey texels."""
    me = obj.data
    uv = me.uv_layers.active.data
    h, w = px.shape[:2]

    def grey(u, v):
        c = px[min(h - 1, max(0, int(v * h))), min(w - 1, max(0, int(u * w)))]
        mx = c.max()
        return mx > 0.08 and (mx - c.min()) / mx < GREY_SAT

    out = []
    for p in me.polygons:
        uvs = [uv[i].uv for i in p.loop_indices]
        centre = sum((Vector(t) for t in uvs), Vector((0, 0))) / len(uvs)
        votes = [grey(*centre)] + [grey(*t) for t in uvs]
        out.append(sum(votes) * 2 > len(votes))
    return out


def face_groups(obj, faces):
    """Connected groups (by shared edges) of the faces in `faces` (a set of indices)."""
    me = obj.data
    by_edge = {}
    for i in faces:
        for k in me.polygons[i].edge_keys:
            by_edge.setdefault(k, []).append(i)
    seen, groups = set(), []
    for i in faces:
        if i in seen:
            continue
        stack, group = [i], []
        seen.add(i)
        while stack:
            a = stack.pop()
            group.append(a)
            for k in me.polygons[a].edge_keys:
                for b in by_edge[k]:
                    if b not in seen:
                        seen.add(b)
                        stack.append(b)
        groups.append(group)
    return sorted(groups, key=len, reverse=True)


def similarity(src, dst):
    """Umeyama: s, R, t minimising |s R src + t - dst|."""
    ms, md = src.mean(0), dst.mean(0)
    a, b = src - ms, dst - md
    u, d, vt = np.linalg.svd(b.T @ a / len(src))
    e = np.eye(3)
    if np.linalg.det(u) * np.linalg.det(vt) < 0:
        e[2, 2] = -1
    r = u @ e @ vt
    s = np.trace(np.diag(d) @ e) / (a ** 2).sum(1).mean()
    return s, r, md - s * r @ ms


def register(src, target_kd, target_pts, turns, start=None):
    """Trimmed ICP of the points `src` onto the target, from `turns` starting turns about the
    vertical (or, with `start`, from where they are); the best. Returns (4x4 Matrix, mean distance
    of the kept pairs)."""
    tz = target_pts[:, 2]
    s0 = (tz.max() - tz.min()) / (src[:, 2].max() - src[:, 2].min()) if start is None else 1.0
    best = None
    for k in range(turns):
        a = 2 * math.pi * k / turns
        r = np.array([[math.cos(a), -math.sin(a), 0], [math.sin(a), math.cos(a), 0], [0, 0, 1]])
        s = s0
        t = target_pts.mean(0) - s * r @ src.mean(0) if start is None else np.zeros(3)
        for _ in range(ICP_STEPS):
            moved = (s * (r @ src.T)).T + t
            near = [target_kd.find(Vector(p)) for p in moved]
            d = np.array([n[2] for n in near])
            keep = d <= np.quantile(d, ICP_KEEP)
            dst = np.array([n[0][:] for n in near])
            s, r, t = similarity(src[keep], dst[keep])
        moved = (s * (r @ src.T)).T + t
        d = np.array([target_kd.find(Vector(p))[2] for p in moved])
        err = float(np.sort(d)[: int(len(d) * ICP_KEEP)].mean())
        if best is None or err < best[0]:
            best = (err, s, r, t)
    err, s, r, t = best
    m = Matrix.Identity(4)
    for i in range(3):
        for j in range(3):
            m[i][j] = s * r[i, j]
        m[i][3] = t[i]
    return m, err


def nearest_kd(points):
    kd = KDTree(len(points))
    for i, p in enumerate(points):
        kd.insert(Vector(p), i)
    kd.balance()
    return kd


def apply(m, pts):
    a = np.array([[m[i][j] for j in range(4)] for i in range(3)])
    return pts @ a[:, :3].T + a[:, 3]


def warp_field(skin, body_bvh):
    """Per registered skin point, the move onto male_v3's surface (nearest point), smoothed over
    its WARP_NEAR neighbours and capped at WARP_MAX: how far the bust's skin had to go to become
    male_v3's, applied to the hair on it (warp)."""
    raw = []
    for p in skin:
        loc = body_bvh.find_nearest(Vector(p))[0]
        d = np.array(loc[:]) - p
        n = np.linalg.norm(d)
        raw.append(d if n <= WARP_MAX else d * WARP_MAX / n)
    raw = np.array(raw)
    kd = nearest_kd(skin)
    smooth = np.array([raw[[i for _, i, _ in kd.find_n(Vector(p), WARP_NEAR)]].mean(0) for p in skin])
    return kd, smooth


def warp(obj, kd, field):
    """Moves each vertex by the inverse-distance mean of the field at its WARP_NEAR nearest skin
    points."""
    for v in obj.data.vertices:
        near = kd.find_n(v.co, WARP_NEAR)
        w = np.array([1.0 / max(d, 1e-4) ** 2 for _, _, d in near])
        d = (field[[i for _, i, _ in near]] * w[:, None]).sum(0) / w.sum()
        v.co += Vector(d)


def neighbours(me):
    by_edge = {}
    for p in me.polygons:
        for k in p.edge_keys:
            by_edge.setdefault(k, []).append(p.index)
    return [{j for k in p.edge_keys for j in by_edge[k] if j != p.index} for p in me.polygons]


def mend_holes(obj, hair, may):
    """Skin-coloured faces inside the hair: Tripo painted patches of the hair it did not see
    (the back of the long hair and of the crop) skin-coloured. A face `may` accepts turns hair
    when hair faces make up MEND_SHARE of the area within MEND_RADIUS of its centre; MEND_ROUNDS
    times."""
    me = obj.data
    polys = me.polygons
    kd = nearest_kd([p.center[:] for p in polys])
    hair = set(hair)
    flipped = set()
    for _ in range(MEND_ROUNDS):
        now = set()
        for p in polys:
            if p.index in hair or not may(p.center):
                continue
            near = [i for _, i, _ in kd.find_range(p.center, MEND_RADIUS)]
            total = sum(polys[i].area for i in near)
            if total and sum(polys[i].area for i in near if i in hair) >= MEND_SHARE * total:
                now.add(p.index)
        if not now:
            break
        hair |= now
        flipped |= now
    return flipped


# Per piece, the brightest its texels are left: the braids' temples were near white, a pale patch.
BRIGHTEST = {"hair_braids": 0.55}


SEAM_IN, SEAM = 3, 8  # texels: see repaint


def repaint(obj, px, keep, brightest=1.0, even=1.0):
    """Greys every texel of the kept faces that is not grey already: the skin-painted hair Tripo
    left (mended faces, peach spots, the skin texels of faces on the hairline). Each takes the
    piece's mean grey scaled by its brightness over theirs, so their shading stays. Writes into
    the object's image (shared by the sheet's busts, each on its own UV islands)."""
    me = obj.data
    image = next(n for n in me.materials[0].node_tree.nodes if n.type == "TEX_IMAGE").image
    h, w = px.shape[:2]
    covered = np.zeros((h, w), dtype=bool)
    me.calc_loop_triangles()
    uv = me.uv_layers.active.data
    for tri in me.loop_triangles:
        if tri.polygon_index in keep:
            t = F.triangle_texels([uv[i].uv[:] for i in tri.loops], w)
            if t is not None:
                covered[t[0]] |= t[1]
    mx = px.max(2)
    grey = (mx > 0.08) & ((mx - px.min(2)) / np.maximum(mx, 1e-6) < GREY_SAT)
    on = covered & ~grey & (mx > 0.08)
    pale = covered & (mx > brightest)
    if not (on | pale).any():
        return 0.0
    lum = lambda a: a @ np.array([0.2126, 0.7152, 0.0722], dtype=np.float32)
    grey_mean = px[covered & grey].mean(0)
    src = px[on]
    if len(src):
        px[on] = grey_mean * (lum(src) / max(float(lum(src).mean()), 1e-4))[:, None]
    px[pale] *= (brightest / px[pale].max(1))[:, None].clip(max=1.0)
    changed = float((on | pale).sum()) / max(1, int(covered.sum()))
    px[covered] = grey_mean + (px[covered] - grey_mean) * even
    # The islands' rims, and what lies beyond, take the colour just inside: they showed as pale lines along the seams.
    for _ in range(SEAM_IN):
        covered = covered & np.logical_and.reduce([np.roll(covered, s, (0, 1)) for s in ((0, 1), (0, -1), (1, 0), (-1, 0))])
    for _ in range(SEAM_IN + SEAM):
        total, count = np.zeros_like(px), np.zeros((h, w), dtype=np.float32)
        for step in ((0, 1), (0, -1), (1, 0), (-1, 0)):
            total += np.roll(px * covered[..., None], step, (0, 1))
            count += np.roll(covered, step, (0, 1))
        rim = ~covered & (count > 0)
        px[rim] = total[rim] / count[rim][:, None]
        covered = covered | rim
    full = np.array(image.pixels[:], dtype=np.float32).reshape(h, w, 4)
    full[..., :3] = px
    image.pixels = full.ravel()
    image.pack()  # keep the edit in the saved preview and the export
    return changed


def near_or_in(body_bvh, p):
    return body_bvh.find_nearest(p)[3] < NEAR_BODY or F.inside(body_bvh, p)


def densify(obj, body_bvh):
    """Splits the edges longer than MAX_EDGE near or in the body (Tripo's low-poly hair has big flat
    triangles on the smooth crown: the round skull bulged through their middles, unseen by a
    push that moves vertices). UVs are interpolated."""
    for _ in range(4):
        bm = bmesh.new()
        bm.from_mesh(obj.data)
        long = [e for e in bm.edges if e.calc_length() > MAX_EDGE and near_or_in(body_bvh, (e.verts[0].co + e.verts[1].co) / 2)]
        if long:
            bmesh.ops.subdivide_edges(bm, edges=long, cuts=1, use_grid_fill=True)
            bmesh.ops.triangulate(bm, faces=[f for f in bm.faces if len(f.verts) > 4])
        bm.to_mesh(obj.data)
        bm.free()
        if not long:
            break
    obj.data.update()


def trim_spikes(obj):
    """The rim where the hair met the skin is jagged: Tripo's big triangles were kept or dropped
    whole. Faces hanging by one edge (two or three of their edges on the rim) are dropped,
    SPIKE_ROUNDS times, then the rim's vertices are drawn towards their two rim neighbours,
    RIM_SMOOTH times."""
    bm = bmesh.new()
    bm.from_mesh(obj.data)
    for _ in range(SPIKE_ROUNDS):
        spikes = [f for f in bm.faces if sum(e.is_boundary for e in f.edges) >= 2]
        if not spikes:
            break
        bmesh.ops.delete(bm, geom=spikes, context="FACES")
        bmesh.ops.delete(bm, geom=[v for v in bm.verts if not v.link_faces], context="VERTS")
    rim = [v for v in bm.verts if v.is_boundary]
    for _ in range(RIM_SMOOTH):
        moved = {}
        for v in rim:
            nb = [e.other_vert(v) for e in v.link_edges if e.is_boundary]
            if len(nb) == 2:
                moved[v] = (v.co + (nb[0].co + nb[1].co) / 2) / 2
        for v, co in moved.items():
            v.co = co
    bm.to_mesh(obj.data)
    bm.free()
    obj.data.update()


def braid_fix(obj):
    """The braids: Tripo's model kept one braid down the back on -Y, a remnant of the braid over
    the front of the shoulder there, and added a braid down the middle on the side it did not see.
    The remnant and the middle braid are cut off, the +Y half dropped (cut at Y = 0) and the -Y
    half mirrored onto it, welded along the cut: two braids down the back, one each side."""
    bm = bmesh.new()
    bm.from_mesh(obj.data)
    bmesh.ops.delete(bm, geom=[f for f in bm.faces if BRAID_FRONT(f.calc_center_median())
                               or BRAID_MIDDLE(f.calc_center_median())], context="FACES")
    bmesh.ops.delete(bm, geom=[v for v in bm.verts if not v.link_faces], context="VERTS")
    geom = bm.verts[:] + bm.edges[:] + bm.faces[:]
    bmesh.ops.bisect_plane(bm, geom=geom, dist=1e-6, plane_co=(0, 0, 0), plane_no=(0, 1, 0), clear_outer=True)
    for v in bm.verts:
        if abs(v.co.y) < 1e-5:
            v.co.y = 0.0
    dup = bmesh.ops.duplicate(bm, geom=bm.verts[:] + bm.edges[:] + bm.faces[:])
    new_verts = [g for g in dup["geom"] if isinstance(g, bmesh.types.BMVert)]
    for v in new_verts:
        v.co.y = -v.co.y
    bmesh.ops.reverse_faces(bm, faces=[g for g in dup["geom"] if isinstance(g, bmesh.types.BMFace)])
    seam = [v for v in bm.verts if v.co.y == 0.0]
    bmesh.ops.remove_doubles(bm, verts=seam, dist=1e-5)
    bm.to_mesh(obj.data)
    bm.free()
    obj.data.update()


def region_of(c, body_bvh, pid):
    """A hair face's region id, by its centre (see REGION_IDS, CROWN_ONLY)."""
    if c.z < BRIM_Z + (UNDER_BRIM_CROWN if pid in CROWN_ONLY else UNDER_BRIM):
        return REGION_IDS["hair_long"]
    if pid in CROWN_ONLY:
        return REGION_IDS["hair_top"]
    d = c - Vector((HEAD_CX, 0.0, BRIM_Z))
    if (math.degrees(math.atan2(d.z, math.hypot(d.x, d.y))) > TOP_ELEVATION
            or body_bvh.find_nearest(c)[3] > PROUD):
        return REGION_IDS["hair_top"]
    if d.x < 0 and math.degrees(math.atan2(abs(d.y), -d.x)) < BACK_AZIMUTH:
        return REGION_IDS["hair_back"]
    return REGION_IDS["hair_sides"]


def polar(points):
    """Azimuth from straight ahead (unsigned) and angle from straight up, in degrees, about
    HAIRLINE_CENTRE."""
    d = np.asarray(points) - np.array(HAIRLINE_CENTRE)
    phi = np.degrees(np.arctan2(np.abs(d[:, 1]), d[:, 0]))
    theta = np.degrees(np.arccos(np.clip(d[:, 2] / np.linalg.norm(d, axis=1), -1, 1)))
    return phi, theta


def hairline(points):
    """Per 10 degrees of azimuth (0 to 90): the lowest the hair comes, as the angle from up."""
    phi, theta = polar(points)
    return np.array([theta[(phi >= a) & (phi < a + 10)].max() for a in range(0, 90, 10)])


def braid_hairline(braids, crop, body_bvh):
    """Draws the braids' front down to the crop's hairline: each vertex's angle from up is scaled
    by the ratio of the two hairlines at its azimuth (at most HAIRLINE_MAX, faded out between
    HAIRLINE_FULL and HAIRLINE_FADE degrees off straight ahead), keeping its height off the skin.
    Returns the largest ratio."""
    verts = braids.data.vertices
    co = np.array([v.co[:] for v in verts])
    ratio = np.clip(hairline([v.co[:] for v in crop.data.vertices]) / hairline(co), 1.0, HAIRLINE_MAX)
    phi, theta = polar(co)
    k = np.interp(phi, np.arange(5, 90, 10), ratio)
    fade = np.clip((HAIRLINE_FADE - phi) / (HAIRLINE_FADE - HAIRLINE_FULL), 0.0, 1.0)
    k = 1.0 + (k - 1.0) * fade
    centre = Vector(HAIRLINE_CENTRE)
    for v, kv, th in zip(verts, k, theta):
        if kv <= 1.0 + 1e-6:
            continue
        loc, _, _, off = body_bvh.find_nearest(v.co)
        d = v.co - centre
        axis = Vector((0, 0, 1)).cross(d)
        if axis.length < 1e-9:
            continue
        turned = Matrix.Rotation(math.radians(th * (kv - 1.0)), 3, axis.normalized()) @ d
        p = centre + turned
        q = body_bvh.find_nearest(p)[0]
        v.co = q + (p - q).normalized() * off
    braids.data.update()
    return float(ratio.max())


def shrink_moustache(obj, body_bvh):
    """Scales the moustache by MOUSTACHE_SCALE (and its width by MOUSTACHE_NARROW too) about the
    middle of its inner ends."""
    verts = obj.data.vertices
    co = np.array([v.co[:] for v in verts])
    inner = co[np.abs(co[:, 1]) <= np.quantile(np.abs(co[:, 1]), 0.1)]
    anchor = Vector((inner[:, 0].mean(), 0.0, inner[:, 2].mean()))
    for v in verts:
        d = (v.co - anchor) * MOUSTACHE_SCALE
        d.y *= MOUSTACHE_NARROW
        v.co = anchor + d
    obj.data.update()


def check_moustache(obj, body, region, body_bvh):
    co = np.array([v.co[:] for v in obj.data.vertices])
    lo, hi = co[:, 2].min(), co[:, 2].max()
    head = np.array([v.co[:] for v, r in zip(body.data.vertices, region) if r == "head"])
    band = head[(head[:, 2] >= lo) & (head[:, 2] <= hi)]
    half, reach = float(np.abs(co[:, 1]).max()), float(np.abs(band[:, 1]).max())
    behind = [Vector((-math.cos(math.radians(a)), math.sin(math.radians(a)), 0)) for a in BEHIND]
    seen = sum(1 for v in obj.data.vertices for d in behind if body_bvh.ray_cast(v.co, d)[0] is None)
    log(f"moustache_handlebar: half-width {half:.3f}, the head's at its height {reach:.3f}; "
        f"{seen} vertex views from behind (within {BEHIND[-1]:.0f} degrees) not hidden by the head")
    if half >= reach or seen:
        sys.exit("fit_identity: FAILED: the moustache's tips come out past the head")


def back_cap(me, grey):
    """Hair busts: the back of the head, behind BACK_X and above the lowest of the grey hair on
    the back of the head (its 10th percentile, not below CAP_FLOOR). Tripo painted patches of
    the hair it did not see there skin-coloured; all of it is hair."""
    back = [p.center.z for p, g in zip(me.polygons, grey)
            if g and p.center.x < BACK_X - 0.03 and abs(p.center.y) < 0.1 and p.center.z > CAP_FLOOR]
    if not back:
        return set()
    floor = max(CAP_FLOOR, float(np.quantile(back, 0.1)))
    return {p.index for p in me.polygons if p.center.x < BACK_X and p.center.z > floor}


# What hung on into an ear: the crop's lock before it came out through its bowl.
IN_EAR = {
    "hair_crop": lambda c: c.x > (-0.055 if c.z > 0.805 else -0.064) and c.z < 0.818 and abs(c.y) > 0.115,
}
# And the crop's rim, jagged over the ears, is cut round them: about where (x, z), how far out.
EAR_ARCH = (-0.022, 0.822), (0.046, 0.031)
# Where an ear's edge came through the hair laid over it: about where, how far round, how far out it goes.
OVER_EAR = {"hair_long": (Vector((-0.058, 0.168, 0.804)), 0.040, 0.010)}


def over_ear(obj, at, reach, out):
    """Swells the hair over an ear, outward, by degrees."""
    for v in obj.data.vertices:
        near = 1.0 - (v.co - at).length / reach
        if near > 0:
            v.co.y += out * min(1.6 * near, 1.0) * (1 if at.y > 0 else -1)
    obj.data.update()


def mirror_left(obj):
    """The long hair's right side was torn open over the ear, dark scraps in it: his left one, mirrored."""
    bm = bmesh.new()
    bm.from_mesh(obj.data)
    geom = bm.verts[:] + bm.edges[:] + bm.faces[:]
    bmesh.ops.bisect_plane(bm, geom=geom, dist=1e-6, plane_co=(0, 0, 0), plane_no=(0, -1, 0), clear_outer=True)
    twin = bmesh.ops.duplicate(bm, geom=bm.verts[:] + bm.edges[:] + bm.faces[:])["geom"]
    for v in (g for g in twin if isinstance(g, bmesh.types.BMVert)):
        v.co.y = -v.co.y
    bmesh.ops.reverse_faces(bm, faces=[g for g in twin if isinstance(g, bmesh.types.BMFace)])
    bmesh.ops.remove_doubles(bm, verts=[v for v in bm.verts if abs(v.co.y) < 1e-4], dist=2e-4)
    bm.to_mesh(obj.data)
    bm.free()
    obj.data.update()


def arch_ears(obj):
    """Cuts the hair away round each ear, along EAR_ARCH."""
    from make_clothes import cut_where
    (x, z), (wide, tall) = EAR_ARCH
    bm = bmesh.new()
    bm.from_mesh(obj.data)
    cut_where(bm, lambda p: (((p.x - x) / wide) ** 2 + ((p.z - z) / tall) ** 2) ** 0.5 - 1.0 if abs(p.y) > 0.08 else 1.0)
    bm.to_mesh(obj.data)
    bm.free()
    obj.data.update()


def round_sideburns(obj):
    """The forked beard's sideburns ended in a point at the temple: cut round."""
    from make_clothes import cut_where
    bm = bmesh.new()
    bm.from_mesh(obj.data)
    cut_where(bm, lambda p: 0.817 - 0.010 * ((p.x - 0.030) / 0.028) ** 2 - p.z if abs(p.y) > 0.09 and p.z > 0.79 else 1.0)
    bm.to_mesh(obj.data)
    bm.free()
    obj.data.update()


def clear_ears(obj, pid):
    """Cuts IN_EAR off, once the piece is fitted."""
    bm = bmesh.new()
    bm.from_mesh(obj.data)
    # By triangles: half of a quad was left in the ear.
    bmesh.ops.triangulate(bm, faces=bm.faces[:])
    off = [f for f in bm.faces if IN_EAR[pid](f.calc_center_median())]
    bmesh.ops.delete(bm, geom=off, context="FACES")
    bm.to_mesh(obj.data)
    bm.free()
    obj.data.update()
    log(f"{obj.name}: {len(off)} faces in the ears cut off")


# The crop's crown came out pitted: evened, shape (CROWN_PASSES above CROWN_Z) and shades (EVEN of them left).
CROWN_Z, CROWN_PASSES, EVEN = 0.88, 25, 0.25
BEARD_EVEN = 0.8  # of the beards' shades left: with fewer they lose their locks and look moulded
PITTED_Z = 0.79  # and its sides and back, down to here
CROWN_OVER = 0.010  # and no nearer the skull, whose round came through the big flat faces
NAPE_OVER = 0.012  # behind too: he throws his head back in the dig


# These pieces' passes: the long hair's back is pitted between the locks, and the beards' right sides.
OWN_NORMALS = {"hair_crop": 0, "hair_braids": 0, "hair_long": 4,
               "beard_short": 2, "beard_braided": 2, "beard_forked": 2}


def fill_pinholes(bm, sides=8):
    """Closes the small holes left in a beard, painted as the hair next to them: skin showed through."""
    uv = bm.loops.layers.uv.active
    for f in bmesh.ops.holes_fill(bm, edges=[e for e in bm.edges if e.is_boundary], sides=sides)["faces"]:
        for loop in f.loops:
            beside = next((o for o in loop.vert.link_loops if o.face is not f), None)
            if beside:
                loop[uv].uv = beside[uv].uv
                f.material_index = beside.face.material_index
        f.smooth = True
        log(f"pinhole of {len(f.verts)} sides filled")


def even_hairline(obj, front=-0.10, low=0.80, passes=40):
    """Draws the hair's edge over the temples as an even line: the cut left it in teeth."""
    bm = bmesh.new()
    bm.from_mesh(obj.data)
    twins = {}  # the mesh is split along its texture's seams
    for v in bm.verts:
        twins.setdefault(tuple(round(x, 5) for x in v.co), []).append(v)
    key = {v: k for k, vs in twins.items() for v in vs}
    faces = {}
    for e in bm.edges:
        k = frozenset(key[v] for v in e.verts)
        if len(k) == 2:
            faces[k] = faces.get(k, 0) + len(e.link_faces)
    rim = {}
    for k, n in faces.items():
        if n == 1:
            for a in k:
                rim.setdefault(a, []).extend(k - {a})
    at = {k: Vector(k) for k in rim}
    held = {k for k in rim if len(rim[k]) != 2 or k[0] < front or k[2] < low}
    for _ in range(passes):
        at = {k: p if k in held else p.lerp((at[rim[k][0]] + at[rim[k][1]]) / 2, 0.5) for k, p in at.items()}
    for k, p in at.items():
        for v in twins[k]:
            v.co = p
    bm.to_mesh(obj.data)
    bm.free()
    log(f"{obj.name}: {len(rim) - len(held)} points of its edge evened")


def smooth_creases(bm, among, sharp=math.radians(65), rings=2, passes=20):
    """Smooths out the folds left in a beard's cheeks, and what is next to them; its locks bend less than that."""
    bm.normal_update()
    among = set(among)
    at = {v for e in bm.edges if e.is_manifold and e.calc_face_angle(0.0) > sharp for v in e.verts} & among
    log(f"{len(at)} vertices in creases smoothed")
    for _ in range(rings):
        at |= {e.other_vert(v) for v in at for e in v.link_edges} & among
    for _ in range(passes):
        bmesh.ops.smooth_vert(bm, verts=list(at), factor=0.5, use_axis_x=True, use_axis_y=True, use_axis_z=True)


def own_normals(obj, passes=0, cheeks=False, crown=None):
    """Lights the piece by its shape as it is now: Tripo's normals still drew the pits smoothed out of the crop,
    and broke along the seams. `passes` of smoothing first,
    of the `cheeks` alone if asked: elsewhere it drew the beards in over the mouth."""
    bm = bmesh.new()
    bm.from_mesh(obj.data)
    bmesh.ops.remove_doubles(bm, verts=bm.verts, dist=1e-5)
    if cheeks or crown:
        fill_pinholes(bm)
    inner = [v for v in bm.verts if not v.is_boundary and (not cheeks or abs(v.co.y) > 0.085)]
    for _ in range(passes):
        bmesh.ops.smooth_vert(bm, verts=inner, factor=0.5,
                              use_axis_x=True, use_axis_y=True, use_axis_z=True)
    if cheeks:
        smooth_creases(bm, inner)
    if crown:  # a slit in the crop's
        smooth_creases(bm, [v for v in inner if v.co.z > crown])
    bm.to_mesh(obj.data)
    bm.free()
    F.select_only(obj)
    if obj.data.has_custom_normals:
        bpy.ops.mesh.customdata_custom_splitnormals_clear()
    bpy.ops.object.shade_smooth()


def even_crown(obj, body_bvh):
    bm = bmesh.new()
    bm.from_mesh(obj.data)
    bmesh.ops.remove_doubles(bm, verts=bm.verts, dist=1e-5)
    for _ in range(CROWN_PASSES):
        bmesh.ops.smooth_vert(bm, verts=[v for v in bm.verts if v.co.z > PITTED_Z and not v.is_boundary], factor=0.5,
                              use_axis_x=True, use_axis_y=True, use_axis_z=True)
        for v in bm.verts:
            at, normal, _, _ = body_bvh.find_nearest(v.co)
            over = max(CROWN_OVER * min(max((v.co.z - CROWN_Z) / 0.03, 0.0), 1.0),
                       NAPE_OVER * min(max((v.co.z - 0.750) / 0.012, 0.0), 1.0)
                       * min(max((-0.035 - v.co.x) / 0.055, 0.0), 1.0))  # by degrees, or a crease ran up over the ear
            if not v.is_boundary and (v.co - at).dot(normal) < over:
                v.co = at + normal * over
    bm.to_mesh(obj.data)
    bm.free()
    obj.data.update()


def press_nape(obj, body_bvh):
    for v in obj.data.vertices:
        much = (min(max((v.co.z - BRIM_Z - 0.004) / 0.010, 0.0), 1.0) * min(max((BRIM_Z + 0.045 - v.co.z) / 0.02, 0.0), 1.0)
                * min(max((-0.02 - v.co.x) / 0.03, 0.0), 1.0))
        at, normal, _, _ = body_bvh.find_nearest(v.co)
        off = (v.co - at).dot(normal)
        if much > 0 and off > PRESSED:
            v.co -= normal * (off - PRESSED) * much
    obj.data.update()


def split_and_fit(bust, kind, pid, target, body_bvh):
    """Fits the bust by its skin (ICP on male_v3's head and shoulders, then on its head alone,
    then the warp), keeps only its hair and pushes that out of the body. Returns the stats."""
    px = texture_of(bust)
    grey = grey_faces(bust, px)
    me = bust.data
    skin = np.array([p.center[:] for p, g in zip(me.polygons, grey) if not g])
    sample = skin[:: max(1, len(skin) // 1500)]
    m1, _ = register(sample, target["all_kd"], target["all"], turns=ICP_TURNS)
    moved = apply(m1, sample)
    on_head = np.array([target["head_kd"].find(Vector(p))[2] < HEAD_NEAR for p in moved])
    m2, err = register(moved[on_head], target["head_kd"], target["head"], turns=1, start=np.eye(3))
    me.transform(m2 @ m1)
    cap = back_cap(me, grey) if kind == "hair" else set()
    skin = np.array([p.center[:] for p, g in zip(me.polygons, grey) if not g and p.index not in cap])
    kd, field = warp_field(skin, body_bvh)
    warp(bust, kd, field)
    more = DROP_MORE.get(pid, lambda c: False)
    drop = lambda c: DROP[kind](c) or more(c)
    hair = {i for i, (p, g) in enumerate(zip(me.polygons, grey)) if g and not drop(p.center)}
    flipped = (cap - hair) if kind == "hair" else mend_holes(bust, hair, lambda c: not drop(c) and MEND[kind](c))
    hair |= flipped
    groups = face_groups(bust, hair)
    keep = set()
    for g in groups:
        if len(g) >= MIN_SHARE * len(groups[0]):
            keep.update(g)
    greyed = repaint(bust, px, keep, BRIGHTEST.get(pid, 1.0), EVEN if pid == "hair_crop" else BEARD_EVEN if pid in SEATED else 1.0)
    bm = bmesh.new()
    bm.from_mesh(me)
    bm.faces.ensure_lookup_table()
    if not os.environ.get("DEBUG_KEEP_ALL"):
        bmesh.ops.delete(bm, geom=[f for f in bm.faces if f.index not in keep], context="FACES")
    bm.to_mesh(me)
    bm.free()
    me.update()
    if pid == "hair_braids":
        braid_fix(bust)
    trim_spikes(bust)
    densify(bust, body_bvh)
    if pid == "hair_crop":
        even_crown(bust, body_bvh)
    seated = F.seat_on_face(bust, body_bvh) if pid in SEATED else (0, 0.0, 0.0)
    pushed, most = F.push_out(bust, body_bvh, CLEAR, PUSH_RADIUS)
    if pid == "beard_forked":
        round_sideburns(bust)
    if pid in IN_EAR:
        clear_ears(bust, pid)
        arch_ears(bust)
    if pid in CROWN_ONLY:
        press_nape(bust, body_bvh)
    if pid in OVER_EAR:
        over_ear(bust, *OVER_EAR[pid])
    if pid == "hair_long":
        mirror_left(bust)
    if pid in OWN_NORMALS:
        own_normals(bust, OWN_NORMALS[pid], kind == "beard", CROWN_Z if pid == "hair_crop" else None)
    moves = np.linalg.norm(field, axis=1)
    return {"icp": err, "faces": len(keep), "mended": len(flipped & keep), "greyed": greyed, "seated": seated,
            "dropped": sum(len(g) for g in groups) - len(keep),
            "warp": float(np.median(moves)), "warp_max": float(moves.max()), "pushed": pushed, "push": most}


def skin_hair(obj, body, arm):
    """Weights from the body under the hair (fit_pieces.skin_to), kept to HAIR_BONES (not the
    shoulders and arms: long hair over a shoulder would stretch with the arm), normalised; a
    vertex with none of them left goes on Head."""
    F.skin_to(obj, body, arm, HAIR_SMOOTH_BELOW)
    groups = obj.vertex_groups
    keep = {g.index for g in groups if g.name in HAIR_BONES}
    head = groups.get("Head") or groups.new(name="Head")
    for v in obj.data.vertices:
        ws = [(e.group, e.weight) for e in v.groups]
        for g, _ in ws:
            if g not in keep:
                groups[g].remove([v.index])
        if sum(w for g, w in ws if g in keep) < 1e-4:
            head.add([v.index], 1.0, "REPLACE")
    F.select_only(obj)
    bpy.ops.object.vertex_group_normalize_all(lock_active=False)
    used = {e.group for v in obj.data.vertices for e in v.groups if e.weight > 0}
    for g in [g for g in groups if g.index not in used]:
        groups.remove(g)
    log(f"{obj.name}: skinned on {', '.join(g.name for g in groups)}")


def check(arm, body, region, pieces):
    """Hair against beards and moustache, beards and moustache against hard hat B (as
    fit_pieces fits it), then every clip. Returns the deepest contact in the still clips."""
    helmet = F.fit_helmet(body, region)
    brim = min(v.co.z for v in helmet.data.vertices)
    if abs(brim - BRIM_Z) > 0.003:
        sys.exit(f"fit_identity: FAILED: hard hat B's brim is at {brim:.3f}, the hair regions' brim line "
                 f"at {BRIM_Z}: update BRIM_Z, or hair below the brim is not drawn under it")
    hair = [o for o, slot in pieces if slot == "hair"]
    face = [o for o, slot in pieces if slot != "hair"]
    for h in hair:
        for b in face:
            log(f"{h.name} and {b.name}: {F.pieces_clash(h, b)} vertices within {F.HEAD_CLEAR * 1000:.0f} mm or inside")
    for b in face:
        log(f"{b.name} and helmet_b: {F.pieces_clash(b, helmet)} vertices within {F.HEAD_CLEAR * 1000:.0f} mm or inside")
    bpy.data.objects.remove(helmet)
    skinned = [o for o, _ in pieces if o.name in SKINNED]
    on_head = [o for o, _ in pieces if o.name not in SKINNED]  # rigid, or following the face
    # Open shells: only the pieces going into the body count (fit_pieces.check_clips, body_in).
    return F.check_clips(arm, body, region, skinned, on_head, body_in=False, face=face_rig.load(F.FACE_JSON))


def write_regions(obj, pid, body_bvh):
    """<pid>_regions.png in the hair piece's UV space: r = 25 x region id (README, Head layers)."""
    ids = np.zeros((F.MASK_SIZE, F.MASK_SIZE), dtype=np.float32)
    # A texel two regions share goes to the one higher up, and hair_top also takes every texel its
    # faces touch (some are thinner than a texel, over no texel's centre): left out, they speckled
    # the hats.
    for name, rid in reversed(REGION_IDS.items()):
        on = F.uv_coverage(obj, F.MASK_SIZE, keep=lambda f, rid=rid: region_of(f.center, body_bvh, pid) == rid)
        ids[on] = rid
        log(f"{pid}: {name} on {on.mean() * 100:.1f} % of the map")
    touched = np.zeros(ids.shape, dtype=bool)
    me = obj.data
    uv = me.uv_layers.active.data
    for tri in me.loop_triangles:
        if region_of(me.polygons[tri.polygon_index].center, body_bvh, pid) != REGION_IDS["hair_top"]:
            continue
        a, b, c = (np.array(uv[i].uv[:]) * F.MASK_SIZE for i in tri.loops)
        n = 2 * int(max(np.abs(b - a).max(), np.abs(c - a).max(), np.abs(c - b).max())) + 2
        s, t = np.meshgrid(np.linspace(0, 1, n + 1), np.linspace(0, 1, n + 1))
        s, t = s[s + t <= 1 + 1e-6], t[s + t <= 1 + 1e-6]
        at = np.floor(a + s[:, None] * (b - a) + t[:, None] * (c - a)).astype(int) % F.MASK_SIZE
        touched[at[:, 1], at[:, 0]] = True
    ids[touched] = REGION_IDS["hair_top"]
    covered = F.uv_coverage(obj, F.MASK_SIZE) | touched
    grown = F.grow(ids[..., None], covered, REGION_BLEED)[..., 0]  # copies ids, never blends them
    rgb = np.zeros((F.MASK_SIZE, F.MASK_SIZE, 3), dtype=np.float32)
    rgb[..., 0] = grown * 25 / 255
    F.save_png(os.path.join(F.PARTS, "hair", f"{pid}_regions.png"), rgb)


LOSSLESS_IMPORT = """[remap]

importer="texture"
type="CompressedTexture2D"

[params]

compress/mode=0
mipmaps/generate=false
detect_3d/compress_to=0
"""


def lossless(path):
    """A .import that keeps a mask or region map exact (no compression, no mipmaps); Godot's
    --import fills in the rest."""
    if not os.path.exists(path + ".import"):
        with open(path + ".import", "w") as f:
            f.write(LOSSLESS_IMPORT)


def finish(arm, body, pieces, cuts):
    scale = json.load(open(F.CLIPS_JSON))["height_m"] / F.model_height(body)
    joint = arm.data.bones["Head"].head_local
    body_bvh = F.body_bvh(body)
    for (obj, slot), (_, pid, name) in zip(pieces, cuts):
        obj.data.materials[0].use_backface_culling = False  # open shells: seen from inside too
        if pid in SKINNED or slot in FOLLOW:
            F.write_skinned(arm, obj, f"{slot}/{pid}", mask={"r": (None, None)}, image_format=TEXTURE_FORMAT)
            fields = {"name": name, "slot": slot, "mode": "skinned", "bases": ["male_v3"]}
        else:
            F.write_rigid(obj, f"{slot}/{pid}", scale, joint, mask={"r": (None, None)}, image_format=TEXTURE_FORMAT)
            fields = {"name": name, "slot": slot, "mode": "rigid", "bone": "Head", "bases": ["male_v3"]}
        lossless(os.path.join(F.PARTS, slot, f"{pid}_mask.png"))
        fields["mask"] = f"{pid}_mask.png"
        if slot == "hair":
            write_regions(obj, pid, body_bvh)
            lossless(os.path.join(F.PARTS, slot, f"{pid}_regions.png"))
            fields["colours"] = [{"id": "hair", "label": "Hair", "channel": "r", "shared": "hair"}]
            fields["regions"] = {"map": f"{pid}_regions.png", "channel": "r", "ids": REGION_IDS}
        else:
            label = "Beard" if slot == "beard" else "Moustache"
            fields["colours"] = [{"id": "hair", "label": label, "channel": "r", "shared": "beard"}]
        F.write_sidecar(f"{slot}/{pid}.json", fields)


def regions_again(arm, body):
    """The region maps of the catalogue's hair as it is, the pieces left alone (--regions)."""
    scale = json.load(open(F.CLIPS_JSON))["height_m"] / F.model_height(body)
    joint = arm.data.bones["Head"].head_local.copy()
    body_bvh = F.body_bvh(body)
    for pid in (pid for cuts in CUTS.values() for slot, pid, _ in cuts if slot == "hair"):
        before = set(bpy.data.objects)
        bpy.ops.import_scene.gltf(filepath=os.path.join(F.PARTS, "hair", pid + ".glb"))
        obj = max((o for o in set(bpy.data.objects) - before if o.type == "MESH"), key=lambda o: len(o.data.vertices))
        world = obj.matrix_world.copy()
        if pid not in SKINNED:  # back from fit_pieces.write_rigid
            world = Matrix.Translation(joint) @ Matrix.Scale(1 / scale, 4) @ Matrix.Rotation(math.pi / 2, 4, "Z") @ world
        obj.data.transform(world)
        obj.data.update()
        log(f"{pid}: z {min(v.co.z for v in obj.data.vertices):.3f}..{max(v.co.z for v in obj.data.vertices):.3f}")
        write_regions(obj, pid, body_bvh)


def main():
    args = sys.argv[sys.argv.index("--") + 1:] if "--" in sys.argv else []
    arm, body, region = F.load_base()
    if "--regions" in args:
        return regions_again(arm, body)
    co = [v.co for v in body.data.vertices]
    allp = np.array([c[:] for c in co if c.z > TARGET_ABOVE])
    head = np.array([c[:] for c, r in zip(co, region) if r == "head"])
    target = {"all": allp, "all_kd": nearest_kd(allp), "head": head, "head_kd": nearest_kd(head)}
    body_bvh = F.body_bvh(body)
    pieces, cuts = [], []
    for sheet, kind in SHEETS.items():
        for bust, (slot, pid, name) in zip(load_sheet(sheet), CUTS[sheet]):
            n = len(bust.data.vertices)
            st = split_and_fit(bust, kind, pid, target, body_bvh)
            bust.name = pid
            lo, hi = F.bbox([v.co for v in bust.data.vertices])
            log(f"{pid} ({sheet}, {n} vertices): {st['mended']} skin-painted hair faces mended, {st['greyed'] * 100:.1f} % of its texels greyed; "
                f"ICP {st['icp'] * 1000:.1f} mm, warp {st['warp'] * 1000:.0f} mm "
                f"(at most {st['warp_max'] * 1000:.0f}), {st['faces']} hair faces ({st['dropped']} dropped), "
                f"{st['pushed']} vertices pushed out (at most {st['push'] * 1000:.0f} mm); "
                f"x {lo.x:.3f}..{hi.x:.3f} y {lo.y:.3f}..{hi.y:.3f} z {lo.z:.3f}..{hi.z:.3f}")
            if st["seated"][0]:
                log(f"{pid}: {st['seated'][0]} vertices of its rim and inside seated on the face (gap at most "
                    f"{st['seated'][1] * 1000:.0f} mm before, {st['seated'][2] * 1000:.0f} after)")
            pieces.append((bust, slot))
            cuts.append((sheet, pid, name))
    by_id = {o.name: o for o, _ in pieces}
    most = braid_hairline(by_id["hair_braids"], by_id["hair_crop"], body_bvh)
    even_hairline(by_id["hair_braids"])
    n, deepest = F.push_out(by_id["hair_braids"], body_bvh, CLEAR, PUSH_RADIUS)
    log(f"hair_braids: front drawn down to hair_crop's hairline (angles up to x{most:.2f}); "
        f"{n} vertices pushed out (at most {deepest * 1000:.0f} mm)")
    shrink_moustache(by_id["moustache_handlebar"], body_bvh)
    n, deepest = F.push_out(by_id["moustache_handlebar"], body_bvh, CLEAR, PUSH_RADIUS)
    log(f"moustache_handlebar: scaled x{MOUSTACHE_SCALE}, its width x{MOUSTACHE_SCALE * MOUSTACHE_NARROW:.2f}; {n} vertices pushed out (at most {deepest * 1000:.0f} mm)")
    check_moustache(by_id["moustache_handlebar"], body, region, body_bvh)
    os.makedirs(os.path.dirname(PREVIEW), exist_ok=True)
    bpy.ops.wm.save_as_mainfile(filepath=PREVIEW, copy=True)
    log("wrote", os.path.relpath(PREVIEW, F.ROOT))
    for o, slot in pieces:
        if o.name in SKINNED:
            skin_hair(o, body, arm)
        elif slot in FOLLOW:
            face_rig.follow_face(o, body, arm, FOLLOW[slot])
        else:
            F.attach(o, arm, "Head")
    if "--no-check" not in args:
        if check(arm, body, region, pieces) > F.MAX_STILL_DEPTH:
            sys.exit("fit_identity: FAILED: pieces go through the body in idle or walk (see above)")
        log("checks OK")
    if "--finish" in args:
        finish(arm, body, pieces, cuts)


if __name__ == "__main__":
    main()
