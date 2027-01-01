"""Derives a modular base's colour-zone mask and body-region map from its built GLB, with no hand
painting (docs/creator.md "Character creator", base.json `mask` and `regions`). Headless:

    blender -b --factory-startup -P tools/blender/base_masks.py -- --base male_v3

Writes, next to the base's GLB (dwarf_bases.py `out_glb`), at MASK_SIZE:

- `zones.png`, one colour zone per channel, in the texture's UV space:
  R = skin (every covered texel that is not one of the others), G = underwear (the base's plain
  neutral briefs: on the hips, thighs or torso, a texel much less red than skin, blue over red
  above UNDERWEAR_BLUE_RED, and no higher on the body than the clearly grey texels of the hips
  reach),
  B = iris (each eye's disc: found from its pupil, the darkest compact spot on the head, less
  the white of the eye). Edges are soft (averaged from the texture's resolution), and every
  zone is grown a few texels into the UV gutters so filtering never reads a gutter.
- `regions.png`, the body region of every texel for hiding the body under pieces, R channel,
  value = region id x REGION_STEP, the gutters filled from the nearest. Ids in REGIONS; a texel's region is the
  one its triangle's vertices are mostly weighted to (bone groups in REGION_BONES), and the
  underwear's texels are `hips` whatever their bones. The torso ends at the neck along a clean line
  (`neck_line`), above which, and a little under, its skin is the head's: under every collar, so that what hides the torso
  leaves neither teeth nor a gap there. The arm's skin nearer the middle than SHORT_SLEEVE is the torso's:
  hidden under the shortest sleeve, it cannot come through in the armpit. Read it unfiltered (nearest).

Prints each zone's share and mean colour, each region's share, and fails if a zone is empty or
the eyes are not found exactly twice.
"""

import os
import sys

import bpy
import numpy as np

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import dwarf_bases  # noqa: E402

ROOT = os.path.normpath(os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", ".."))
MASK_SIZE = 1024
# Region ids (stable: base.json documents them) and the bones whose vertices belong to each.
REGIONS = ["head", "torso", "upper_arms", "forearms", "hands", "hips", "thighs", "shins", "feet"]
REGION_STEP = 25
REGION_BONES = {
    "head": ("Head", "NeckTwist", "FacialBone", "_Eye", "Jaw", "_Lid", "_Brow", "_MouthCorner"),  # face_rig.FACE_BONES too
    "torso": ("Spine", "Waist", "Clavicle"),
    "upper_arms": ("Upperarm", "ElbowShareBone"),
    "forearms": ("Forearm",),
    "hands": ("Hand", "Thumb", "Index", "Mid", "Ring", "Pinky"),
    "hips": ("Hip", "Pelvis"),
    "thighs": ("Thigh", "KneeShareBone"),
    "shins": ("Calf",),
    "feet": ("Foot", "ToeBase"),
}
GROW = 4  # texels each zone and region is grown into the UV gutters, at MASK_SIZE
# The neck, about the axis x = NECK_X: its skin is the head's above a line falling from the nape to the
# throat (height at the axis, slope along x), and only so far out (from NECK_OUT on it rises onto the shoulders).
NECK_X = -0.07
NECK_LINE = (0.636, -0.24)
NECK_OUT = (0.10, 1.5)
NECK_UNDER = 0.055  # the skin goes on this far under the collars, which end on the line: no gap when he bends
SHORT_SLEEVE = 0.220  # how far out every top reaches (make_clothes.py `tshirt` ends at 0.230)
IRIS_PER_PUPIL = 2.1  # iris radius over pupil radius (the painted eyes: about 2)
# Blue over red: skin is 0.3 to 0.6 on the hips and thighs, the grey briefs 0.63 to 0.9 (lit and
# shaded); pale skin on the head and torso reaches 0.77, hence the height limit as well.
UNDERWEAR_BLUE_RED = 0.62
SURE_GREY = 0.8  # blue over red of texels that are surely the briefs


def log(*parts):
    print("base_masks:", *parts, flush=True)


def region_of(bone):
    for i, name in enumerate(REGIONS):
        if any(k in bone for k in REGION_BONES[name]):
            return i + 1
    raise SystemExit(f"base_masks: bone {bone} is in no region")


def rasterise(mesh, size):
    """Per texel of a size x size UV grid: the region id of the triangle covering it (0 none),
    and the rest position of the surface point there."""
    me = mesh.data
    me.calc_loop_triangles()
    names = {g.index: g.name for g in mesh.vertex_groups}
    vreg = np.zeros(len(me.vertices), dtype=np.int16)
    for v in me.vertices:
        g = max(v.groups, key=lambda e: e.weight, default=None)
        vreg[v.index] = region_of(names[g.group]) if g is not None else 0
    uv = me.uv_layers.active.data
    out = np.zeros((size, size), dtype=np.uint8)
    place = np.zeros((size, size, 3), dtype=np.float32)
    co = np.array([v.co for v in me.vertices], dtype=np.float32)
    for tri in me.loop_triangles:
        regs = [vreg[i] for i in tri.vertices]
        reg = max(set(regs), key=regs.count)
        texels = triangle_texels([uv[l].uv[:] for l in tri.loops], size)
        if texels is None:
            continue
        area, inside, l0, l1 = texels
        out[area][inside] = reg
        a, b, c = (co[i] for i in tri.vertices)
        place[area][inside] = (l0[..., None] * a + l1[..., None] * b + (1 - l0 - l1)[..., None] * c)[inside]
    return out, place


def neck_line(x, y):
    """The height of the neck's line at (x, y): numbers or arrays."""
    x = x - NECK_X
    return NECK_LINE[0] + NECK_LINE[1] * x + NECK_OUT[1] * np.maximum(np.hypot(x, y) - NECK_OUT[0], 0)


def triangle_texels(uvs, size):
    """The texels of a size x size UV grid whose centres fall in the triangle with corners `uvs`
    (UV coordinates): (the grid's slice round it, a boolean mask over that slice, the barycentric
    weights of the first two corners there), or None when it covers no texel."""
    p = np.array(uvs, dtype=np.float64) * size
    x0, y0 = np.floor(p.min(0)).astype(int)
    x1, y1 = np.ceil(p.max(0)).astype(int)
    x0, y0, x1, y1 = max(x0, 0), max(y0, 0), min(x1, size), min(y1, size)
    if x1 <= x0 or y1 <= y0:
        return None
    xs, ys = np.meshgrid(np.arange(x0, x1) + 0.5, np.arange(y0, y1) + 0.5)
    (ax, ay), (bx, by), (cx, cy) = p
    d = (by - cy) * (ax - cx) + (cx - bx) * (ay - cy)
    if abs(d) < 1e-12:
        return None
    l0 = ((by - cy) * (xs - cx) + (cx - bx) * (ys - cy)) / d
    l1 = ((cy - ay) * (xs - cx) + (ax - cx) * (ys - cy)) / d
    inside = (l0 >= -1e-6) & (l1 >= -1e-6) & (1 - l0 - l1 >= -1e-6)
    return np.s_[y0:y1, x0:x1], inside, l0, l1


def hsv(px):
    mx = px.max(2)
    d = mx - px.min(2)
    r, g, b = px[..., 0], px[..., 1], px[..., 2]
    with np.errstate(invalid="ignore", divide="ignore"):
        hue = np.where(mx == r, ((g - b) / d) % 6, np.where(mx == g, (b - r) / d + 2, (r - g) / d + 4)) * 60.0
    hue = np.nan_to_num(hue)
    sat = np.where(mx > 0, d / np.maximum(mx, 1e-6), 0.0)
    return hue, sat, mx


def components(mask):
    """Connected components (4-neighbour) of a boolean array: list of (ys, xs) arrays."""
    seen = np.zeros_like(mask, dtype=bool)
    out = []
    for y, x in zip(*np.nonzero(mask)):
        if seen[y, x]:
            continue
        stack, ys, xs = [(y, x)], [], []
        seen[y, x] = True
        while stack:
            cy, cx = stack.pop()
            ys.append(cy)
            xs.append(cx)
            for ny, nx in ((cy + 1, cx), (cy - 1, cx), (cy, cx + 1), (cy, cx - 1)):
                if 0 <= ny < mask.shape[0] and 0 <= nx < mask.shape[1] and mask[ny, nx] and not seen[ny, nx]:
                    seen[ny, nx] = True
                    stack.append((ny, nx))
        out.append((np.array(ys), np.array(xs)))
    return out


def grow(values, covered, steps):
    """Copies each covered texel's value into uncovered neighbours, `steps` times."""
    values, covered = values.copy(), covered.copy()
    for _ in range(steps):
        add = np.zeros_like(covered)
        src = np.zeros_like(values)
        for dy, dx in ((1, 0), (-1, 0), (0, 1), (0, -1)):
            nb_cov = np.roll(covered, (dy, dx), (0, 1))
            nb_val = np.roll(values, (dy, dx), (0, 1))
            take = nb_cov & ~covered & ~add
            src[take] = nb_val[take]
            add |= take
        values[add] = src[add]
        covered |= add
    return values


def save_png(path, rgb):
    h, w = rgb.shape[:2]
    img = bpy.data.images.new(os.path.basename(path), w, h, alpha=False)
    img.colorspace_settings.name = "Non-Color"
    rgba = np.concatenate([rgb, np.ones((h, w, 1), dtype=np.float32)], 2)
    img.pixels = rgba.astype(np.float32).ravel()
    img.filepath_raw = path
    img.file_format = "PNG"
    img.save()
    log("wrote", os.path.relpath(path, ROOT))


def main():
    base_id, base = dwarf_bases.get(sys.argv)
    glb = os.path.join(ROOT, base["out_glb"])
    out_dir = os.path.dirname(glb)
    bpy.ops.wm.read_factory_settings(use_empty=True)
    bpy.ops.import_scene.gltf(filepath=glb, disable_bone_shape=True)
    mesh = next(o for o in bpy.data.objects if o.type == "MESH" and o.vertex_groups)
    tex = next(i for i in bpy.data.images if i.size[0] and i.users)
    w, h = tex.size
    if w != h:
        raise SystemExit("base_masks: expected a square texture")
    px = np.array(tex.pixels[:], dtype=np.float32).reshape(h, w, 4)[..., :3]
    log(f"base {base_id}: {os.path.relpath(glb, ROOT)}, texture {w}x{h}")

    reg, place = rasterise(mesh, w)
    height = place[..., 2]
    covered = reg > 0
    hue, sat, val = hsv(px)
    rid = {n: i + 1 for i, n in enumerate(REGIONS)}

    # Underwear: the plain neutral briefs, on the body's middle, no higher than the surely grey
    # texels of the hips reach.
    middle = np.isin(reg, [rid["hips"], rid["thighs"], rid["torso"]])
    blue_red = px[..., 2] / np.maximum(px[..., 0], 1e-3)
    sure = (reg == rid["hips"]) & (blue_red > SURE_GREY) & (val > 0.3)
    if sure.sum() < 1000:
        raise SystemExit(f"base_masks: only {sure.sum()} surely grey texels on the hips: no plain briefs?")
    top = float(np.percentile(height[sure], 99.5))
    underwear = middle & (blue_red > UNDERWEAR_BLUE_RED) & (val > 0.2) & (height <= top + 0.005)
    log(f"underwear: up to {top:.3f} high (rest), {sure.sum()} surely grey texels on the hips")

    # Eyes: each pupil is a compact, nearly black spot on the head; the iris is the disc around
    # it, less the white of the eye.
    head = reg == rid["head"]
    dark = head & (val < 0.08)
    spots = sorted(components(dark), key=lambda c: -len(c[0]))
    pupils = [c for c in spots if len(c[0]) >= 20][:2]
    if len(pupils) != 2:
        raise SystemExit(f"base_masks: found {len(pupils)} pupils, expected 2 (dark spots: {[len(c[0]) for c in spots[:5]]})")
    yy, xx = np.mgrid[0:h, 0:w]
    iris = np.zeros((h, w), dtype=bool)
    white = (val > 0.75) & (sat < 0.2)
    sclera = np.zeros((h, w), dtype=bool)  # the white of the eyes: in no zone, never tinted
    for ys, xs in pupils:
        cy, cx = ys.mean(), xs.mean()
        rp = np.sqrt(len(ys) / np.pi)
        disc = (yy - cy) ** 2 + (xx - cx) ** 2 <= (rp * IRIS_PER_PUPIL) ** 2
        iris |= disc & head & ~white
        sclera |= ((yy - cy) ** 2 + (xx - cx) ** 2 <= (3 * rp * IRIS_PER_PUPIL) ** 2) & head & white
        log(f"eye at texel ({cx:.0f}, {cy:.0f}): pupil radius {rp:.1f}, iris radius {rp * IRIS_PER_PUPIL:.1f}")
    underwear &= ~iris
    skin = covered & ~underwear & ~iris & ~sclera

    # Soft edges: average to MASK_SIZE; then grow into the gutters.
    f = w // MASK_SIZE
    def down(m):
        return m.astype(np.float32).reshape(MASK_SIZE, f, MASK_SIZE, f).mean((1, 3))
    cov = down(covered)
    cov_small = cov > 0
    # A texel half on a UV island's edge keeps full weight: the zones share the covered part.
    zones = np.stack([down(skin), down(underwear), down(iris)], 2) / np.maximum(cov, 1e-6)[..., None]
    zones = grow(zones, cov_small, GROW)
    for i, name in enumerate(("skin", "underwear", "iris")):
        m = [skin, underwear, iris][i]
        if m.sum() == 0:
            raise SystemExit(f"base_masks: zone {name} is empty")
        mean = px[m].mean(0)
        log(f"zone {name} ({'rgb'[i]}): share {m.mean():.4f} of the texture, mean sRGB "
            f"{tuple(round(float(c), 3) for c in mean)}")
    save_png(os.path.join(out_dir, "zones.png"), zones)

    regions = reg.copy()
    regions[(reg == rid["torso"]) & (height > neck_line(place[..., 0], place[..., 1]) - NECK_UNDER)] = rid["head"]
    regions[np.isin(reg, [rid["upper_arms"], rid["forearms"]]) & (np.abs(place[..., 1]) < SHORT_SLEEVE)] = rid["torso"]
    regions[underwear] = rid["hips"]
    small = regions[::f, ::f].astype(np.float32)  # nearest: ids must not blend
    # All over: along a triangle's edge the game reads a little beside its island, and an empty texel there
    # hid nothing, a dot of skin on the cloth.
    small = grow(small, small > 0, MASK_SIZE)
    for name, i in rid.items():
        log(f"region {i} {name}: share {(regions == i).mean():.4f}")
    save_png(os.path.join(out_dir, "regions.png"),
             np.repeat((small * REGION_STEP / 255.0)[..., None], 3, 2))


if __name__ == "__main__":
    main()
