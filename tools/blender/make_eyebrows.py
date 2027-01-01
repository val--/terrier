"""Models three eyebrow styles for the male_v3 base and writes them into the creator's catalogue.

    blender -b --factory-startup -P tools/blender/make_eyebrows.py [-- --finish]

No Tripo: each brow is a strip laid on male_v3's brow ridge. Its centre line runs from the inner
end (by the nose) to the outer end, with a height and a depth that vary along it (STYLES). Each
point of the strip is cast onto the face from the front and lifted off it, forward (the body's
flat face normals would step it): the back by BROW_CLEAR, the front by BROW_CLEAR plus the depth,
rounded across the strip. The two sides mirror each other.

- Placement, measured on male_v3 (model units, +X forward, Z up): the eye's white and iris span
  y 0.035-0.075 and z 0.784-0.814 (upper lid at about 0.815); the brow ridge stands out at z
  0.83-0.85. No brow reaches above BROW_TOP (under hard hat B's brim, fit_pieces.py) or below
  BROW_BOTTOM (the lid). They sat 2 mm lower than at first, then 3 mm higher again, clear of the upper lid's fold that
  the face rig's blink turns down, and the hard hat further back and
  higher (fit_pieces.HELMET_BACK, HELMET_LIFT): its brim hid most of them in the creator's
  three-quarter view.
- Rig: skinned to follow the brow bones (face_rig.follow_face), so they ride the skin when the
  brows lift or knit.
- Checks: brows inside the head, and the head inside them, in every clip and face pose
  (fit_pieces.check_clips);
  brows against the hard hat and the square beard (fit_pieces.pieces_clash), as fitted by
  fit_pieces.py. Fails on any of these.
- `--finish`: godot/models/parts/eyebrows/<id>.glb and .json (docs/creator.md, Catalogue contract): skinned
  on the base's armature, one untextured material "brow", one colour zone shared with the hair
  colour.
"""

import math
import os
import sys

import bmesh
import bpy
from mathutils import Vector
from mathutils.bvhtree import BVHTree

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import face_rig  # noqa: E402
import fit_pieces as F  # noqa: E402

BROW_CLEAR = 0.0005  # the brow's back, off the skin
BROW_TOP = 0.842  # under hard hat B's brim
BROW_BOTTOM = 0.819  # above the upper eyelid (0.815) and its fold, which turns down in a blink (face_rig.py)
NU, NV = 28, 9  # along and across the strip
FORWARD = Vector((1.0, 0.0, 0.0))  # lift off the face along the cast, not the face's flat normals
GREY = (0.32, 0.30, 0.29, 1.0)  # linear; the hair colour replaces it in the creator

# Per style: inner and outer ends (y, z) of the centre line, its arch (z added at the middle),
# half-height and depth at the inner end, the middle and the outer end, and lumps (count and
# share of the depth) along its top edge.
STYLES = {  # chunky, vinyl-toy brows: at game zoom a brow is a pixel or two
    "brows_bushy": {
        "name": "Bushy brows",
        "inner": (0.019, 0.829), "outer": (0.095, 0.830), "arch": 0.002,
        "half": (0.007, 0.008, 0.0055), "depth": (0.009, 0.011, 0.007), "lumps": (5, 0.2),
    },
    "brows_thin": {
        "name": "Thin brows",
        "inner": (0.026, 0.831), "outer": (0.091, 0.831), "arch": 0.005,
        "half": (0.003, 0.0035, 0.002), "depth": (0.004, 0.0045, 0.003), "lumps": (0, 0.0),
    },
    "brows_stern": {
        "name": "Stern brows",
        "inner": (0.020, 0.826), "outer": (0.093, 0.836), "arch": 0.0005,
        "half": (0.0065, 0.0055, 0.0035), "depth": (0.009, 0.008, 0.005), "lumps": (0, 0.0),
    },
}


def along(ends, t):
    """Inner, middle, outer values at t (0 inner, 1 outer), smoothly."""
    a, m, b = ends
    return a + (m - a) * math.sin(math.pi / 2 * t / 0.5) if t < 0.5 else m + (b - m) * (1 - math.cos(math.pi / 2 * (t - 0.5) / 0.5))


def brow_material():
    """The one material all three share, named exactly "brow" (the sidecars' colour zone)."""
    mat = bpy.data.materials.get("brow")
    if mat is None:
        mat = bpy.data.materials.new("brow")
        mat.use_nodes = True
        mat.node_tree.nodes["Principled BSDF"].inputs["Base Color"].default_value = GREY
        mat.node_tree.nodes["Principled BSDF"].inputs["Roughness"].default_value = 0.8
    return mat


def build(style, face_bvh):
    s = STYLES[style]
    bm = bmesh.new()
    for side in (1, -1):
        front, back = [], []
        for i in range(NU + 1):
            t = i / NU
            y = side * (s["inner"][0] + (s["outer"][0] - s["inner"][0]) * t)
            zc = s["inner"][1] + (s["outer"][1] - s["inner"][1]) * t + s["arch"] * math.sin(math.pi * t)
            end = math.sin(math.pi * min(1.0, t / 0.08 if t < 0.5 else (1 - t) / 0.08) / 2)  # rounded ends
            half = along(s["half"], t) * (0.35 + 0.65 * end)
            depth = along(s["depth"], t) * (0.5 + 0.5 * end)
            count, share = s["lumps"]
            lump = 1 + share * math.sin(math.pi * count * t) ** 2 if count else 1
            rf, rb = [], []
            for j in range(NV + 1):
                v = -1 + 2 * j / NV
                z = zc + v * half * (lump if v > 0 else 1)
                hit = face_bvh.ray_cast(Vector((0.5, y, z)), -FORWARD)[0]
                if hit is None:
                    sys.exit(f"make_eyebrows: {style}: no face at y {y:.3f} z {z:.3f}")
                round_ = math.sqrt(max(0.0, 1 - v * v))
                rf.append(bm.verts.new(hit + FORWARD * (BROW_CLEAR + depth * lump * round_)))
                rb.append(bm.verts.new(hit + FORWARD * BROW_CLEAR))
            front.append(rf)
            back.append(rb)
        for i in range(NU):
            for j in range(NV):
                quad_f = [front[i][j], front[i + 1][j], front[i + 1][j + 1], front[i][j + 1]]
                quad_b = [back[i][j], back[i][j + 1], back[i + 1][j + 1], back[i + 1][j]]
                bm.faces.new(quad_f if side > 0 else quad_f[::-1])
                bm.faces.new(quad_b if side > 0 else quad_b[::-1])
    # Front and back meet along the top and bottom edges (both at BROW_CLEAR there); the ends
    # are left open and filled.
    bmesh.ops.remove_doubles(bm, verts=bm.verts, dist=1e-6)
    bmesh.ops.holes_fill(bm, edges=bm.edges, sides=0)
    bmesh.ops.triangulate(bm, faces=[f for f in bm.faces if len(f.verts) > 4])
    bmesh.ops.recalc_face_normals(bm, faces=bm.faces)
    obj = F.new_object(style, bm)
    for p in obj.data.polygons:
        p.use_smooth = True
    obj.data.materials.append(brow_material())
    top = max(v.co.z for v in obj.data.vertices)
    bottom = min(v.co.z for v in obj.data.vertices)
    F.log(f"{style}: {len(obj.data.polygons)} faces, from {bottom:.3f} up to {top:.3f}")
    if top > BROW_TOP:
        sys.exit(f"make_eyebrows: FAILED: {style} reaches {top:.3f}, above {BROW_TOP} (the hard hat's brim)")
    if bottom < BROW_BOTTOM:
        sys.exit(f"make_eyebrows: FAILED: {style} comes down to {bottom:.3f}, onto the eyelid (below {BROW_BOTTOM})")
    return obj


def main():
    args = sys.argv[sys.argv.index("--") + 1:] if "--" in sys.argv else []
    arm, body, region = F.load_base()
    me = body.data
    face_bvh = BVHTree.FromPolygons([v.co for v in me.vertices], [p.vertices[:] for p in me.polygons])
    brows = [build(style, face_bvh) for style in STYLES]
    helmet = F.fit_helmet(body, region)
    beard = F.fit_beard(body, region)
    for b in brows:
        for other in (helmet, beard):
            n = F.pieces_clash(b, other)
            if n:
                sys.exit(f"make_eyebrows: FAILED: {b.name} and {other.name} touch ({n} vertices)")
    F.log("brows: apart from the hard hat and the square beard")
    for o in brows:
        face_rig.follow_face(o, body, arm, face_rig.BROW_BONES)
    bpy.data.objects.remove(helmet)
    bpy.data.objects.remove(beard)
    if F.check_clips(arm, body, region, [], brows, face=face_rig.load(F.FACE_JSON)) > 0:
        sys.exit("make_eyebrows: FAILED: brows go into the head (see above)")
    F.log("checks OK")
    if "--finish" in args:
        finish(arm, body, brows)
    else:
        preview = os.path.join(os.path.dirname(F.PREVIEW), "eyebrows.blend")
        bpy.ops.wm.save_as_mainfile(filepath=preview, copy=True)
        F.log("wrote", os.path.relpath(preview, F.ROOT))


def finish(arm, body, brows):
    """Skinned GLBs (docs/creator.md, Catalogue contract: the base's armature, model units) and their
    sidecars."""
    for o in brows:
        F.export_glb([arm, o], os.path.join(F.PARTS, f"eyebrows/{o.name}.glb"), skins=True)
        F.write_sidecar(f"eyebrows/{o.name}.json", {
            "name": STYLES[o.name]["name"], "slot": "eyebrows", "mode": "skinned",
            "bases": ["male_v3"],
            "colours": [{"id": "hair", "label": "Eyebrows", "material": "brow", "shared": "hair"}],
        })


if __name__ == "__main__":
    main()
