"""Models beards for the male_v3 base from his own face and writes them into the creator's catalogue.

    blender -b --factory-startup -P tools/blender/make_beards.py [-- --finish] [-- --shots=DIR]

No Tripo. A beard is two closed shells in one mesh, both laid on male_v3's skin:

- The beard: a band from one sideburn tip, down the cheek, round the chin, up to the other tip.
  Its top edge is the cheek line (and, under the mouth, the edge below the lower lip), its bottom
  edge the neckline under the jaw; both are curves of directions from CENTRE, a point inside the
  head (STYLES, `top` and `bottom`: along the band, azimuth, elevation). Each point of the band
  is where its direction leaves the skin (a ray from CENTRE outwards: the ear, which stands off
  the head, is never hit). The two sides use the same directions mirrored, each on its own side
  of the face (Tripo's head is not quite symmetric).
- The moustache: two round lobes parted under the nose, cast onto the upper lip from the front
  (as the eyebrows are, make_eyebrows.py). They pass over the mouth's corners and end, round, in
  the band; the lower lip shows between them and the band. Mirrored left to right, and no
  further forward than PAST_LIPS in front of the lips in profile.
- Each shell's rim lies EMBED under the skin and its inside sheet INSIDE_EMBED (it has fewer
  rows than the outside), so nothing floats and the inside never shows. Its outside is the skin pushed out by a thickness that is nil at the rim
  (the hair grows out of the skin, no step), small on the sideburns and cheeks and full on the
  jaw and chin, where it also leans down. The band's thickness is cut into locks: cells of
  uneven width and length, their ends staggered, each thicker at its lower end (lock_cells).
  The sideburn's length, width and taper are set apart (STYLES, `sideburn`).
- One material, "beard", with a small generated texture: grey, each lock lighter at its top and
  darker at its lower end and in its creases, with fine hairs. The creator's tint
  (tint.gdshader) scales the beard colour by the texel over the texture's mean, so the texture
  only shades it, and its shading still reads where the sun does not reach.

Checks (the script fails on any):
- nose: no vertex inside the nose or within NOSE_CLEAR of it, and none under the nose (in its
  footprint: the nose's underside is straight above it) higher than NOSE_CLEAR below that
  underside, the nostril line;
- rim: no rim vertex, rim edge or inside-sheet point more than RIM_FLOAT_MAX off the skin;
- moustache: each vertex within MIRROR_MAX of another's mirror image; its front not more than
  PAST_LIPS_MAX in front of the lips in profile;
- closed: every edge between exactly two faces, facing the same way, no degenerate face;
- at most MAX_TRIANGLES triangles;
- clips: carried by the Head bone through every clip, no vertex more than MAX_STILL_DEPTH inside
  the body below the head (the chest, the shoulders) in idle or walk; the other clips, and the
  head itself, are reported (as fit_pieces.check_clips does for the Tripo beards).

`--finish`: godot/models/parts/beard/<id>.glb and .json (docs/creator.md, Catalogue contract): rigid on
Head, one colour zone on the material "beard", shared colour `beard`. `--shots=DIR`: Workbench
views of the head wearing each beard, to look at without Godot (written before a failed check
stops the script). In the creator: godot/creator/tests/beard_shots.gd.

Another style is another entry of STYLES: its own cheek line, neckline, thicknesses and clumps.
"""

import json
import math
import os
import sys

import bmesh
import bpy
import numpy as np
from mathutils import Matrix, Vector, kdtree
from mathutils.bvhtree import BVHTree

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import fit_pieces as F  # noqa: E402

# Model units (male_v3 is 0.95 tall), +X forward, Z up. Measured on male_v3: the nose's underside
# at z 0.718 in the middle, rising to 0.74 at its wings (y 0.04); the mouth line at 0.700, its
# corners at y 0.056, z 0.708; the lower lip down to 0.685; the chin's front edge at 0.635 and
# its underside back to the neck crease at x 0.045; the ear from x -0.012 back, z 0.72 to 0.82.
CENTRE = Vector((0.02, 0.0, 0.735))
EMBED = 0.0003  # the rims, under the skin
INSIDE_EMBED = 0.005  # the inside sheets, away from the rim: coarse, so deeper
NOSE_CLEAR = 0.0015
NOSE_GAP = 0.0025  # the moustache's top edge, under the nostril line
# The nose: faces in front of x = NOSE_FRONT - NOSE_SLOPE |y| (the upper lip and the cheeks beside
# it stay behind: 0.157 in the middle, 0.141 at y 0.04), |y| up to 0.05, z 0.716 to 0.79.
NOSE_FRONT, NOSE_SLOPE = 0.165, 0.45
# The moustache, seen in profile, against the lips' front (the skin's furthest x over the mouth,
# LIPS): built to stand at most PAST_LIPS in front of it, refused beyond PAST_LIPS_MAX.
LIPS = (0.03, 0.686, 0.714)  # |y| up to, z from, to
PAST_LIPS, PAST_LIPS_MAX = 0.0045, 0.005
MIRROR_MAX = 0.0001  # a moustache vertex and its mirror image, apart
RIM_FLOAT_MAX = 0.002
MAX_TRIANGLES = 6000
STILL_CLIPS = ("idle", "walk")  # on screen most of the time: the gate (as fit_pieces)
MAX_STILL_DEPTH = 0.025
CLIPS = ("idle", "walk", "dig", "climb_up", "climb_down", "ramp_up", "ramp_down", "run")
CAST_JUMP_MAX = 0.012  # between neighbours of the band: more is a ray onto something else
GREY = 0.30  # the texture's mean, linear; the beard colour replaces it in the creator
TEXTURE_SIZE = (512, 256)
TEXTURE_FLOOR = 0.6  # no texel under this share of the mean
BAND_V = (0.04, 0.66)  # the texture's rows for the beard band, and for the moustache
STRIP_V = (0.74, 0.97)

STYLES = {
    "beard_short_proc": {
        "name": "Short beard (modelled)",
        "columns": 50, "rows": 18, "inside_rows": 4,  # per half; across; across the inside sheet
        # (along the band 0-1 from the chin's middle to the sideburn tip, azimuth, elevation).
        # The cheek line and the neckline as far as the sideburn's foot; `sideburn` draws the rest.
        "top": [(0.0, 0, -21), (0.07, 13, -21), (0.13, 23, -19.5), (0.18, 30, -16.5),
                (0.22, 35, -10), (0.27, 40, -3.5), (0.36, 52, 0), (0.50, 67, 1.5)],
        "bottom": [(0.0, 0, -62), (0.15, 30, -59), (0.30, 58, -53), (0.42, 78, -45),
                   (0.52, 92, -36), (0.62, 100, -27), (0.70, 102.5, -15)],
        # The sideburn: its back edge's azimuth (just in front of the ear), the elevation of its
        # rounded end (its length: 15 is the middle of the ear), its width in degrees of azimuth
        # at its foot, and the share of that width left under the rounded end (its taper).
        "sideburn": {"back": 103.5, "end": 16.0, "width": 26.0, "taper": 0.75},
        "cheek_wave": 1.6,  # degrees the cheek line strays up and down from `top`
        "back_wave": 1.2,  # degrees the back edge, in front of the ear, strays forwards
        # (along the band, thickness at its fullest across).
        "thick": [(0.0, 0.024), (0.2, 0.022), (0.4, 0.016), (0.55, 0.013), (0.7, 0.008),
                  (0.85, 0.0045), (0.95, 0.0025), (1.0, 0.0)],
        # Across the band: full from `rise` to `fall` under the chin, where the bottom edge is a
        # rounded wall out of sight; on the sides it thins to nothing from `side_fall`.
        "rise": 0.6, "fall": 0.80, "side_fall": 0.5,
        "droop": 0.5,  # how much the lower half leans down
        # Locks: cells `clump` degrees of azimuth wide and `lock` high (z), set unevenly; the
        # creases between them `crease` deep; each lock `shingle` thicker at its lower end.
        "clump": 11.0, "lock": 0.085, "crease": 0.55, "shingle": 0.3,
        "lean": 70.0,  # degrees of azimuth a lock moves outwards per unit down
        "moustache": {
            "columns": 22, "rows": 10, "inside_rows": 5,
            "reach": 0.082,  # the lobes' ends, y
            # Two lobes, parted under the nose: the centre line's z in the middle and its fall
            # to the ends (it must still pass over the mouth's corners, which turn up); the
            # half-height and the depth at the parting and at the lobe's fullest (`full`, 0-1
            # along), from where both close in a round end.
            "z": 0.7065, "droop": 0.016, "full": 0.5,
            "half": (0.0075, 0.016), "depth": (0.005, 0.018),
            "strands": 3,
        },
    },
}


def log(*parts):
    print("make_beards:", *parts, flush=True)


def fail(message):
    sys.exit(f"make_beards: FAILED: {message}")


PROBLEMS = []  # failed checks: reported together at the end, after the views are written


def problem(message):
    log("PROBLEM:", message)
    PROBLEMS.append(message)


def smoothstep(a, b, x):
    t = min(1.0, max(0.0, (x - a) / (b - a)))
    return t * t * (3 - 2 * t)


def curve(points, s):
    """`points` [(s, a, b, ...)] at `s`: a cubic through them (Catmull-Rom on uneven knots)."""
    n = len(points)
    i = max(0, min(n - 2, next((k for k in range(n - 1) if s <= points[k + 1][0]), n - 2)))
    p0, p1 = points[i], points[i + 1]
    h = p1[0] - p0[0]
    t = min(1.0, max(0.0, (s - p0[0]) / h))

    def slope(k, c):
        a, b = points[max(0, k - 1)], points[min(n - 1, k + 1)]
        return (b[c] - a[c]) / (b[0] - a[0])

    out = []
    for c in range(1, len(p0)):
        m0, m1 = slope(i, c) * h, slope(i + 1, c) * h
        out.append((2 * t ** 3 - 3 * t ** 2 + 1) * p0[c] + (t ** 3 - 2 * t ** 2 + t) * m0
                   + (-2 * t ** 3 + 3 * t ** 2) * p1[c] + (t ** 3 - t ** 2) * m1)
    return out


def ridge(x, sharp=0.55):
    """Clump profile: 1 on a clump's crown, 0 in the crease at each whole `x` (floats or arrays)."""
    return np.abs(np.sin(np.pi * x)) ** sharp


def lock_cells(x, y):
    """Locks of hair as cells (floats or arrays, in cell units: 1 wide, 1 high, every other
    column half a cell lower, their middles set unevenly). Returns how far the point is from the
    crease round its lock (0 on the crease) and how far below its lock's middle (-0.5 to 0.5 or
    so): locks of uneven width and length, their ends staggered."""
    x, y = np.asarray(x, dtype=np.float64), np.asarray(y, dtype=np.float64)
    ci, cj = np.floor(x), np.floor(y)
    first = np.full(x.shape, np.inf)
    second = np.full(x.shape, np.inf)
    below = np.zeros(x.shape)
    for di in (-1, 0, 1):
        for dj in (-2, -1, 0, 1):
            i, j = ci + di, cj + dj
            h1 = (np.sin(i * 127.1 + j * 311.7) * 43758.5453) % 1.0
            h2 = (np.sin(i * 269.5 + j * 183.3) * 43758.5453) % 1.0
            sx = i + 0.5 + 0.6 * (h1 - 0.5)
            sy = j + 0.5 + 0.6 * (h2 - 0.5) + 0.5 * (i % 2)
            d = np.hypot(x - sx, y - sy)
            nearer = d < first
            second = np.where(nearer, first, np.minimum(second, d))
            below = np.where(nearer, y - sy, below)
            first = np.where(nearer, d, first)
    return second - first, below


def band_cell(azimuth, z, style):
    """A point of the band in lock_cells' units: locks run down and a little outwards, the two
    sides of the face alike."""
    a = abs(azimuth)
    uneven = a + 4.0 * math.sin(a * 0.09 + 1.0) + 2.0 * math.sin(a * 0.23)
    return (uneven - style["lean"] * (0.78 - z)) / style["clump"], (0.80 - z) / style["lock"]


def cell_range(style):
    """The cell coordinates the band can take, across and down: the texture's extent."""
    pts = [band_cell(a, z, style) for a in range(0, 111, 5) for z in (0.56, 0.68, 0.78, 0.86)]
    return (min(p[0] for p in pts) - 0.5, max(p[0] for p in pts) + 0.5,
            min(p[1] for p in pts) - 0.5, max(p[1] for p in pts) + 0.5)


def sideburn_edges(style):
    """`top` and `bottom` with the sideburn added (along the band from 0.7 to 1): a strip in
    front of the ear, `width` wide at its foot, `taper` of that under its end, which is round and
    at elevation `end`. Its length and its taper are set apart."""
    sb = style["sideburn"]
    back, end, wide = sb["back"], sb["end"], sb["width"]
    narrow = wide * sb["taper"]
    foot = -2.0  # the elevation where the cheek line has turned up into the sideburn's front
    rise = end - foot
    top = style["top"] + [
        (0.62, back - wide - 4, foot - 2), (0.72, back - wide, foot + 0.2 * rise),
        (0.84, back - (wide + narrow) / 2, foot + 0.6 * rise), (0.93, back - narrow, end - 0.28 * rise),
        (0.975, back - 0.8 * narrow, end - 0.07 * rise), (1.0, back - narrow / 2, end)]
    bottom = style["bottom"] + [
        (0.80, back, foot), (0.87, back, foot + 0.45 * rise), (0.93, back, end - 0.28 * rise),
        (0.975, back - 0.2 * narrow, end - 0.07 * rise), (1.0, back - narrow / 2, end)]
    return top, bottom


def strip_clump(t, w, strands):
    return (w + 1) / 2 * strands + 0.3 * math.sin(abs(t) * 5)


def lens(name, columns, rows, inside_rows, point):
    """A closed shell with two pointed ends. `point(i, v)` gives, for column `i` (-columns to
    columns) and `v` across (0 the top edge, 1 the bottom edge), the skin point under the skin
    (the inside sheet and the rim) and the outside point with its UV: (inside, outside, uv). The
    end columns are one vertex each. The outside has `rows` quads across, the inside sheet
    `inside_rows`; they share the top and bottom edges. Returns the object, its rim vertices'
    indices and its inside vertices' indices."""
    bm = bmesh.new()
    uv_layer = bm.loops.layers.uv.new("UVMap")
    uvs = {}

    def vert(co, uv):
        v = bm.verts.new(co)
        uvs[v] = uv
        return v

    tips = {}
    for i in (-columns, columns):
        inside, _, uv = point(i, 0.5)
        tips[i] = vert(inside, uv)
    rim, outer, inner = {}, {}, {}
    for i in range(-columns + 1, columns):
        for j, v in ((0, 0.0), (rows, 1.0)):
            inside, _, uv = point(i, v)
            rim[i, j] = vert(inside, uv)
        for j in range(1, rows):
            _, outside, uv = point(i, j / rows)
            outer[i, j] = vert(outside, uv)
        for j in range(1, inside_rows):
            inside, _, uv = point(i, j / inside_rows)
            inner[i, j] = vert(inside, uv)

    def sheet(grid, n, flip):
        def at(i, j):
            if abs(i) == columns:
                return tips[i]
            return rim[i, 0] if j == 0 else rim[i, rows] if j == n else grid[i, j]
        for i in range(-columns, columns):
            for j in range(n):
                loop = [at(i, j), at(i, j + 1), at(i + 1, j + 1), at(i + 1, j)]
                loop = [v for k, v in enumerate(loop) if v is not loop[k - 1]]
                if len(loop) >= 3:
                    bm.faces.new(loop[::-1] if flip else loop)

    sheet(outer, rows, False)
    sheet(inner, inside_rows, True)
    for f in bm.faces:
        f.smooth = True
        for loop in f.loops:
            loop[uv_layer].uv = uvs[loop.vert]
    bm.verts.index_update()
    rim_i = [v.index for v in list(rim.values()) + list(tips.values())]
    inner_i = [v.index for v in inner.values()]
    obj = F.new_object(name, bm)
    return obj, rim_i, inner_i


def band_points(style, skin):
    """The beard band's skin points, outward directions and thicknesses, by (column, row index
    out of `fine`)."""
    columns, rows, inside_rows = style["columns"], style["rows"], style["inside_rows"]
    fine = rows * inside_rows  # every v either sheet uses is a whole step of this
    hit, ray = {}, {}
    top_edge, bottom_edge = sideburn_edges(style)
    for i in range(-columns, columns + 1):
        s = abs(i) / columns
        top, bottom = curve(top_edge, s), curve(bottom_edge, s)
        # Nor is the back edge in front of the ear: it strays forwards (never back, onto the ear).
        bottom[0] -= (style["back_wave"] * (1 + 0.6 * math.sin(37 * s) + 0.4 * math.sin(83 * s + 2.0))
                      * smoothstep(0.55, 0.68, s) * (1 - smoothstep(0.9, 0.97, s)))
        # The cheek line is not ruled: it strays a little, between the mouth and the sideburn.
        top[1] += (style["cheek_wave"] * (0.6 * math.sin(23 * s) + 0.4 * math.sin(51 * s + 1.0))
                   * smoothstep(0.25, 0.4, s) * (1 - smoothstep(0.8, 0.95, s)))
        for k in range(fine + 1):
            v = k / fine
            azimuth = math.radians(top[0] + (bottom[0] - top[0]) * v) * (1 if i >= 0 else -1)
            elevation = math.radians(top[1] + (bottom[1] - top[1]) * v)
            d = Vector((math.cos(elevation) * math.cos(azimuth), math.cos(elevation) * math.sin(azimuth), math.sin(elevation)))
            p = skin.ray_cast(CENTRE, d)[0]
            if p is None:
                fail(f"no skin along the band at column {i}, {v:.2f} across")
            hit[i, k], ray[i, k] = p, d
    for (i, k), p in hit.items():
        for other in ((i + 1, k), (i, k + 1)):
            if other in hit and abs((hit[other] - CENTRE).length - (p - CENTRE).length) > CAST_JUMP_MAX:
                fail(f"the band leaves the face at column {i}, {k / fine:.2f} across: "
                     f"({p.x:.3f}, {p.y:.3f}, {p.z:.3f}) then ({hit[other].x:.3f}, {hit[other].y:.3f}, {hit[other].z:.3f})")
    # Outward directions: the band's own normals (the body's are flat per face), smoothed.
    step = inside_rows
    normal = {}
    for i in range(-columns, columns + 1):
        for k in range(0, fine + 1, step):
            a = hit[min(columns, i + 1), k] - hit[max(-columns, i - 1), k]
            b = hit[i, min(fine, k + step)] - hit[i, max(0, k - step)]
            n = a.cross(b)
            n = n.normalized() if n.length > 1e-12 else ray[i, k].copy()
            normal[i, k] = n if n.dot(ray[i, k]) > 0 else -n
    for _ in range(4):
        smoothed = {}
        for (i, k), n in normal.items():
            total = n * 2
            for other in ((i - 1, k), (i + 1, k), (i, k - step), (i, k + step)):
                total += normal.get(other, n)
            smoothed[i, k] = total.normalized()
        normal = smoothed
    return hit, ray, normal, fine


def build_band(pid, style, skin):
    columns, rows = style["columns"], style["rows"]
    hit, ray, normal, fine = band_points(style, skin)
    x_lo, x_hi, y_lo, y_hi = cell_range(style)

    def point(i, v):
        k = round(v * fine)
        s = abs(i) / columns
        p, d = hit[i, k], ray[i, k]
        azimuth = math.degrees(math.atan2(p.y - CENTRE.y, p.x - CENTRE.x))
        x, y = band_cell(azimuth, p.z, style)
        uv = ((x - x_lo) / (x_hi - x_lo), 1 - (BAND_V[0] + (BAND_V[1] - BAND_V[0]) * (y - y_lo) / (y_hi - y_lo)))
        inside = p - d * (EMBED if v in (0.0, 1.0) or abs(i) == columns else INSIDE_EMBED)
        if k % style["inside_rows"]:
            return inside, None, uv
        t = min(1.0, v / style["rise"])
        across = t * t * t * (t * (6 * t - 15) + 10)  # from nothing, with no slope: no lip at the cheek line
        # Under the chin the beard ends in a rounded wall; from the jaw's side up the sideburn its
        # back edge is in sight, and it thins to nothing there as at the cheek line.
        side = smoothstep(0.25, 0.45, s)
        fall = style["fall"] + (style["side_fall"] - style["fall"]) * side
        if v > fall:
            f = (v - fall) / (1 - fall)
            wall, fade = math.sqrt(max(0.0, 1 - f * f)), 1 - smoothstep(0.0, 1.0, f)
            across *= wall + (fade - wall) * side
        # Locks: none at the cheek line, shallower ones up the sideburn.
        edge, below = lock_cells(x, y)
        relief = smoothstep(0.05, 0.35, v) * (1 - 0.8 * smoothstep(0.7, 0.95, s))
        crease = style["crease"] * relief
        thick = curve(style["thick"], s)[0] * across * (1 - crease + crease * smoothstep(0.0, 0.3, float(edge)))
        thick *= 1 + style["shingle"] * relief * min(0.6, max(-0.6, float(below)))
        lean = normal[i, k] + Vector((0, 0, -style["droop"] * smoothstep(0.3, 0.8, v) * (1 - s)))
        return inside, p + lean.normalized() * thick, uv

    return lens(pid, columns, rows, style["inside_rows"], point)


def nostril_line(nose, y):
    """The nose's underside over `y`: its lowest z, or None beside the nose."""
    hits = [nose.ray_cast(Vector((0.13 + 0.004 * k, y, 0.60)), Vector((0, 0, 1)))[0] for k in range(20)]
    return min((h.z for h in hits if h is not None), default=None)


def lips_front(skin):
    """The lips' front in profile: the skin's furthest x over the mouth (LIPS)."""
    half, z0, z1 = LIPS
    return max(skin.ray_cast(Vector((0.5, half * (j / 6), z0 + (z1 - z0) * k / 14)), Vector((-1, 0, 0)))[0].x
               for j in range(-6, 7) for k in range(15))


def build_moustache(pid, m, skin, nose, front):
    """Two round lobes parted under the nose, on the skin. `front`: lips_front. Both halves are
    cast on their own side, then each point is set midway between itself and the other side's
    mirror image: Tripo's face is not symmetric, the moustache is."""
    columns, rows = m["columns"], m["rows"]

    def lobe(a):
        """Along a lobe (0 the parting, 1 its end): how full it is, 0 to 1, round at the end."""
        if a <= m["full"]:
            return math.sin(math.pi / 2 * a / m["full"])
        return math.sqrt(max(0.0, 1 - ((a - m["full"]) / (1 - m["full"])) ** 2))

    def edges(i):
        a = abs(i) / columns
        middle = m["z"] - m["droop"] * a ** 1.2
        half = m["half"][0] + (m["half"][1] - m["half"][0]) * lobe(a) if a <= m["full"] else m["half"][1] * lobe(a)
        return middle + half, middle - half

    # The top edge: as drawn, but NOSE_GAP under the nostril line, and smooth (the nose's
    # underside is a few flat faces: following it column by column made a saw).
    tops = {}
    for i in range(-columns, columns + 1):
        line = nostril_line(nose, m["reach"] * i / columns)
        tops[i] = min(edges(i)[0], math.inf if line is None else line - NOSE_GAP)
    for _ in range(3):
        tops = {i: min(z, (tops.get(i - 1, z) + z + tops.get(i + 1, z)) / 3) for i, z in tops.items()}
    tops = {i: min(z, tops[-i]) for i, z in tops.items()}

    def one_side(i, v):
        t = i / columns
        a = abs(t)
        w = 1 - 2 * v  # 1 the top edge, -1 the bottom edge
        y = m["reach"] * t
        top, bottom = tops[i], edges(i)[1]
        z = bottom + (top - bottom) * (1 - v)
        p = skin.ray_cast(Vector((0.5, y, z)), Vector((-1, 0, 0)))[0]
        if p is None:
            fail(f"no face under the moustache at y {y:.3f} z {z:.3f}")
        out = Vector((p.x - CENTRE.x, p.y, 0.0)).normalized()
        inside = p - out * (EMBED if v in (0.0, 1.0) or abs(i) == columns else INSIDE_EMBED)
        depth = m["depth"][0] + (m["depth"][1] - m["depth"][0]) * lobe(a) if a <= m["full"] else m["depth"][1] * lobe(a)
        # A round section, with a few strands along the lobe.
        depth *= math.sqrt(max(0.0, 1 - w * w)) * (0.86 + 0.14 * ridge(strip_clump(a, w, m["strands"]), 0.6))
        d = (out + Vector((0, 0, -0.1))).normalized()
        # No further forward than PAST_LIPS in front of the lips, eased (in profile it stood out
        # under the nose as a beak): the lobes are full beside the lips, where the face falls back.
        room = max(0.0, (front + PAST_LIPS - p.x) / d.x)
        depth = room * math.tanh(depth / room) if room > 1e-6 else 0.0
        return inside, p + d * depth

    def point(i, v):
        a = abs(i) / columns
        uv = (0.02 + 0.96 * a, 1 - (STRIP_V[0] + (STRIP_V[1] - STRIP_V[0]) * v))
        mirror = Vector((1, -1, 1))
        here, there = one_side(abs(i), v), one_side(-abs(i), v)
        inside = (here[0] + there[0] * mirror) / 2
        outside = (here[1] + there[1] * mirror) / 2
        if i == 0:
            inside.y = outside.y = 0.0
        if i < 0:
            inside, outside = inside * mirror, outside * mirror
        return inside, outside, uv

    return lens(pid + "_moustache", columns, rows, m["inside_rows"], point)


def strand_texture(style):
    """Grey shading for the "beard" material, in the UV space build_band and build_moustache
    write. The band's rows: each lock lighter towards its top and darker towards its lower end
    and in the creases round it (the same cells as the mesh), with fine hairs down it. The
    moustache's rows: lighter along the top of each lobe, darker under it, hairs along it. The
    tint scales the beard colour by the texel over the texture's mean, so this is the shading
    that still reads on the side the sun does not reach. No texel under TEXTURE_FLOOR of the mean."""
    w, h = TEXTURE_SIZE
    rng = np.random.default_rng(7)
    px = np.ones((h, w), dtype=np.float32)
    u = (np.arange(w) + 0.5) / w
    row_v = (np.arange(h) + 0.5) / h  # 0 at the image's top row here; flipped when stored
    x_lo, x_hi, y_lo, y_hi = cell_range(style)
    hairs = rng.random(w).astype(np.float32)  # down the locks
    hairs = 0.7 * hairs + 0.3 * np.repeat(rng.random(w // 4).astype(np.float32), 4)
    for r in range(h):
        v = row_v[r]
        if BAND_V[0] - 0.03 <= v <= BAND_V[1] + 0.03:
            down = (v - BAND_V[0]) / (BAND_V[1] - BAND_V[0])
            edge, below = lock_cells(x_lo + u * (x_hi - x_lo), np.full(w, y_lo + down * (y_hi - y_lo)))
            crease = 0.8 + 0.2 * np.clip(edge / 0.2, 0.0, 1.0) ** 0.7
            px[r] = crease * (1.0 - 0.25 * np.clip(below, -0.6, 0.6)) * (0.95 + 0.1 * hairs)
        elif STRIP_V[0] - 0.03 <= v <= STRIP_V[1] + 0.03:
            across = min(1.0, max(0.0, (v - STRIP_V[0]) / (STRIP_V[1] - STRIP_V[0])))
            lock = 0.92 + 0.08 * ridge(across * style["moustache"]["strands"], 0.5)
            px[r] = lock * (1.15 - 0.3 * across) * (0.95 + 0.1 * rng.random())  # one value per row: hairs along it
    used = px != 1.0
    px[~used] = px[used].mean()
    px *= GREY / px.mean()
    if px.min() < TEXTURE_FLOOR * GREY:
        fail(f"the strand texture goes down to {px.min() / GREY:.2f} of its mean (floor {TEXTURE_FLOOR})")
    image = bpy.data.images.new("strands", w, h, alpha=False)
    rgba = np.empty((h, w, 4), dtype=np.float32)
    # Stored as sRGB (the creator reads it so): encode the linear values.
    srgb = np.where(px <= 0.0031308, px * 12.92, 1.055 * np.clip(px, 0, 1) ** (1 / 2.4) - 0.055)
    rgba[..., 0] = rgba[..., 1] = rgba[..., 2] = srgb[::-1]
    rgba[..., 3] = 1.0
    image.pixels.foreach_set(rgba.ravel())
    image.pack()
    return image


def beard_material(image):
    """A beard's one material, showing its texture. Named "beard" (the sidecar's colour zone)
    when it is written (finish)."""
    mat = bpy.data.materials.new("beard")
    mat.use_nodes = True
    nodes = mat.node_tree.nodes
    bsdf = next(n for n in nodes if n.type == "BSDF_PRINCIPLED")
    tex = nodes.new("ShaderNodeTexImage")
    tex.image = image
    mat.node_tree.links.new(tex.outputs["Color"], bsdf.inputs["Base Color"])
    bsdf.inputs["Roughness"].default_value = 0.85
    bsdf.inputs["Metallic"].default_value = 0.0
    return mat


def nose_of(body):
    """The nose's faces as a BVH: in front of the cheeks' and lips' plane, from its underside up
    to the bridge."""
    me = body.data
    co = [v.co for v in me.vertices]
    polys = []
    for p in me.polygons:
        c = p.center
        if abs(c.y) <= 0.05 and 0.716 <= c.z <= 0.79 and c.x >= NOSE_FRONT - abs(c.y) * NOSE_SLOPE:
            polys.append(p.vertices[:])
    if len(polys) < 20:
        fail(f"only {len(polys)} faces found for the nose")
    return BVHTree.FromPolygons(co, polys)


def check_nose(obj, nose, skin):
    near, above, worst_near, worst_under, first = 0, 0, math.inf, math.inf, None
    for v in obj.data.vertices:
        p = v.co
        d = nose.find_nearest(p)[3]
        worst_near = min(worst_near, d)
        if d < NOSE_CLEAR or (abs(p.y) <= 0.05 and 0.716 <= p.z <= 0.79 and p.x >= NOSE_FRONT - abs(p.y) * NOSE_SLOPE and F.inside(skin, p)):
            near += 1
            first = first or p
        # The nostril line over this point: the skin facing down just above it, under the nose
        # (from 1 mm out of the face: the rim itself lies in the lip's skin).
        out = Vector((p.x - CENTRE.x, p.y, 0.0)).normalized() * 0.001
        under, facing, _, _ = skin.ray_cast(p + out, Vector((0, 0, 1)), 0.04)
        # The nose's underside is at 0.716 or more in the middle and rises to its wings; the fold
        # over the mouth's corner, lower, also faces down and is not it.
        lowest = 0.712 + 0.45 * max(0.0, abs(p.y) - 0.015)
        if under is not None and abs(p.y) <= 0.05 and lowest <= under.z <= 0.75 and facing.z < -0.2:
            worst_under = min(worst_under, under.z - p.z)
            if p.z > under.z - NOSE_CLEAR:
                above += 1
                first = first or p
    log(f"{obj.name}: nearest the nose {worst_near * 1000:.1f} mm; under the nose, the highest vertex is "
        f"{worst_under * 1000:.1f} mm below the nostril line")
    if near or above:
        problem(f"{obj.name}: {near} vertices in or within {NOSE_CLEAR * 1000:.1f} mm of the nose, {above} above the nostril line under it "
                f"(one at {first.x:.3f}, {first.y:.3f}, {first.z:.3f})")


def check_rim(obj, rim, inner, skin, what):
    """The shell of `obj` with these rim and inside-sheet vertex indices, against the skin."""
    me = obj.data
    rim = set(rim)
    inside = set(inner) | rim
    worst_rim, worst_inside = -math.inf, -math.inf
    for i in rim:
        worst_rim = max(worst_rim, F.signed(skin, me.vertices[i].co)[0])
    for e in me.edges:
        if e.vertices[0] in rim and e.vertices[1] in rim:
            mid = (me.vertices[e.vertices[0]].co + me.vertices[e.vertices[1]].co) / 2
            worst_rim = max(worst_rim, F.signed(skin, mid)[0])
    for p in me.polygons:
        if all(i in inside for i in p.vertices):
            for q in [p.center] + [me.vertices[i].co for i in p.vertices]:
                worst_inside = max(worst_inside, F.signed(skin, q)[0])
    log(f"{obj.name}, {what}: rim at most {worst_rim * 1000:.2f} mm off the skin, inside sheet {worst_inside * 1000:.2f} mm "
        "(negative: under it)")
    worst = max(worst_rim, worst_inside)
    if worst > RIM_FLOAT_MAX:
        problem(f"{obj.name}, {what}: floats {worst * 1000:.1f} mm off the skin (limit {RIM_FLOAT_MAX * 1000:.0f} mm)")


def check_moustache(tash, front):
    """Left and right mirror each other, and it does not stand out past the lips in profile."""
    kd = kdtree.KDTree(len(tash.data.vertices))
    for v in tash.data.vertices:
        kd.insert(v.co, v.index)
    kd.balance()
    apart = max(kd.find(Vector((v.co.x, -v.co.y, v.co.z)))[2] for v in tash.data.vertices)
    past = max(v.co.x for v in tash.data.vertices) - front
    log(f"{tash.name}: a vertex and its mirror image at most {apart * 1000:.3f} mm apart; "
        f"{past * 1000:.1f} mm in front of the lips (their front at x {front:.3f})")
    if apart > MIRROR_MAX:
        problem(f"{tash.name}: not symmetric, a vertex is {apart * 1000:.2f} mm from its mirror image")
    if past > PAST_LIPS_MAX:
        problem(f"{tash.name}: stands {past * 1000:.1f} mm in front of the lips in profile (limit {PAST_LIPS_MAX * 1000:.0f} mm)")


def check_closed(obj):
    bm = bmesh.new()
    bm.from_mesh(obj.data)
    open_edges = sum(1 for e in bm.edges if not e.is_manifold)
    flipped = sum(1 for e in bm.edges if e.is_manifold and not e.is_contiguous)
    loose = sum(1 for v in bm.verts if not v.is_manifold)
    flat = sum(1 for f in bm.faces if f.calc_area() < 1e-12)
    triangles = sum(len(f.verts) - 2 for f in bm.faces)
    volume = bm.calc_volume(signed=True)
    bm.free()
    log(f"{obj.name}: {triangles} triangles, closed volume {volume * 1e6:.1f} cm3 (model units)")
    if open_edges or flipped or loose or flat or volume <= 0:
        problem(f"{obj.name}: not a closed surface: {open_edges} edges not between two faces, {flipped} between faces "
             f"facing opposite ways, {loose} pinched vertices, {flat} degenerate faces, volume {volume:.6f}")
    if triangles > MAX_TRIANGLES:
        problem(f"{obj.name}: {triangles} triangles, over {MAX_TRIANGLES}")


def build(pid, body, skin, image):
    style = STYLES[pid]
    band, band_rim, band_inner = build_band(pid, style, skin)
    nose = nose_of(body)
    front = lips_front(skin)
    tash, tash_rim, tash_inner = build_moustache(pid, style["moustache"], skin, nose, front)
    check_moustache(tash, front)
    n = len(band.data.vertices)
    F.select_only(band)
    tash.select_set(True)
    bpy.ops.object.join()
    band.data.materials.append(beard_material(image))
    check_closed(band)
    check_rim(band, band_rim, band_inner, skin, "the band")
    check_rim(band, [i + n for i in tash_rim], [i + n for i in tash_inner], skin, "the moustache")
    check_nose(band, nose, skin)
    return band


def load_base():
    """male_v3 in its bind pose: the armature, the body, and per body vertex whether it belongs
    to the head (weighted mostly to Head or a bone under it: the face's own bones count)."""
    bpy.ops.wm.read_factory_settings(use_empty=True)
    bpy.ops.import_scene.gltf(filepath=F.BASE_GLB, disable_bone_shape=True)
    arm = next(o for o in bpy.data.objects if o.type == "ARMATURE")
    body = next(o for o in bpy.data.objects if o.type == "MESH" and o.vertex_groups)
    for o in [o for o in bpy.data.objects if o.type == "MESH" and o is not body]:
        bpy.data.objects.remove(o)  # the pickaxe
    arm.data.pose_position = "REST"
    bpy.context.view_layer.update()
    head = arm.data.bones["Head"]
    head_bones = {head.name} | {b.name for b in head.children_recursive}
    names = {g.index: g.name for g in body.vertex_groups}
    on_head = [names[max(v.groups, key=lambda e: e.weight).group] in head_bones for v in body.data.vertices]
    return arm, body, on_head


def check_clips(arm, body, on_head, beards):
    """Every clip, every other frame (idle every 20th): each beard's vertices, carried by the
    Head bone, inside the posed body by more than 2 mm, apart for the head and for the rest of
    the body. Logs the deepest of each; returns the deepest below the head in STILL_CLIPS."""
    worst = {}  # (beard, "head" | "body", clip) -> (depth, frame, vertices, the deepest one's place at rest)
    arm.data.pose_position = "POSE"
    rest_head = arm.data.bones["Head"].matrix_local
    aw = arm.matrix_world
    for action in bpy.data.actions:
        clip = action.name.split(".")[0]
        if clip not in CLIPS:
            continue
        arm.animation_data.action = action
        if getattr(action, "slots", None):
            arm.animation_data.action_slot = action.slots[0]
        f0, f1 = map(round, action.frame_range)
        for f in range(f0, f1 + 1, 2 if clip != "idle" else 20):
            bpy.context.scene.frame_set(f)
            co, polys = F.posed_body(body, bpy.context.evaluated_depsgraph_get())
            posed = BVHTree.FromPolygons(co, polys)
            pose = aw @ arm.pose.bones["Head"].matrix @ rest_head.inverted() @ aw.inverted()
            for b in beards:
                found = {"head": [], "body": []}
                for v in b.data.vertices:
                    p = pose @ v.co
                    _, _, face, dist = posed.find_nearest(p)
                    if dist > 0.002 and F.inside(posed, p):
                        found["head" if on_head[polys[face][0]] else "body"].append((dist, v.co.copy()))
                for where, depths in found.items():
                    key = (b.name, where, clip)
                    if depths and max(depths, key=lambda e: e[0])[0] > worst.get(key, (0.0,))[0]:
                        deepest = max(depths, key=lambda e: e[0])
                        worst[key] = (deepest[0], f - f0, len(depths), deepest[1])
        log(f"{clip}: checked frames {f0}-{f1}")
    arm.data.pose_position = "REST"
    bpy.context.view_layer.update()
    for (name, where, clip), (depth, frame, n, at) in sorted(worst.items()):
        log(f"  {name} in the {where}, {clip}: {depth * 1000:.0f} mm deep at frame {frame} ({n} vertices; "
            f"the deepest, at rest, at {at.x:.3f}, {at.y:.3f}, {at.z:.3f})")
    if not worst:
        log("  no beard vertex inside the body in any clip")
    return max((d for (_, where, clip), (d, _, _, _) in worst.items() if where == "body" and clip in STILL_CLIPS), default=0.0)


def shots(body, beards, out):
    """Workbench views of the head, each beard in turn."""
    os.makedirs(out, exist_ok=True)
    scene = bpy.context.scene
    scene.render.engine = "BLENDER_WORKBENCH"
    scene.display.shading.light = "STUDIO"
    scene.display.shading.color_type = "TEXTURE"
    scene.display.shading.show_cavity = True
    scene.render.resolution_x = scene.render.resolution_y = 800
    cam = bpy.data.cameras.new("shots")
    cam.type = "ORTHO"
    cam.ortho_scale = 0.34
    eye = bpy.data.objects.new("shots", cam)
    scene.collection.objects.link(eye)
    scene.camera = eye
    target = Vector((0.03, 0.0, 0.72))
    views = {"front": (1, 0, 0), "left": (1, 1, 0.1), "right": (1, -1, 0.1), "side": (0, 1, 0), "below": (0.7, 0.2, -1)}
    for b in beards:
        for o in beards:
            o.hide_render = o is not b
        for name, d in views.items():
            d = Vector(d).normalized()
            eye.location = target + d * 2
            eye.rotation_euler = (-d).to_track_quat("-Z", "Y").to_euler()
            scene.render.filepath = os.path.join(out, f"{b.name}_{name}.png")
            bpy.ops.render.render(write_still=True)
    for o in beards:
        o.hide_render = False
    log("wrote views to", out)


def main():
    args = sys.argv[sys.argv.index("--") + 1:] if "--" in sys.argv else []
    arm, body, on_head = load_base()
    skin = F.body_bvh(body)
    beards = []
    for pid in STYLES:
        beards.append(build(pid, body, skin, strand_texture(STYLES[pid])))
    for arg in args:
        if arg.startswith("--shots="):
            shots(body, beards, arg[len("--shots="):])
    for o in beards:
        F.attach(o, arm, "Head")
    deepest = check_clips(arm, body, on_head, beards)
    if deepest > MAX_STILL_DEPTH:
        problem(f"a beard goes {deepest * 1000:.0f} mm into the body in {' or '.join(STILL_CLIPS)} (limit {MAX_STILL_DEPTH * 1000:.0f} mm)")
    if PROBLEMS:
        fail("; ".join(PROBLEMS))
    log("checks OK")
    if "--finish" in args:
        finish(arm, body, beards)


def finish(arm, body, beards):
    """Rigid GLBs about the Head joint, in metres, as make_eyebrows.finish, and their sidecars."""
    scale = json.load(open(F.CLIPS_JSON))["height_m"] / F.model_height(body)
    joint = arm.data.bones["Head"].head_local
    for o in beards:
        c = o.copy()
        c.data = o.data.copy()
        c.parent = None
        c.matrix_world = Matrix()
        bpy.context.scene.collection.objects.link(c)
        c.data.transform(Matrix.Rotation(-math.pi / 2, 4, "Z") @ Matrix.Scale(scale, 4) @ Matrix.Translation(-joint))
        c.name = c.data.name = o.name
        for m in bpy.data.materials:  # Blender keeps names unique: this beard's takes "beard"
            if m.name == "beard" and m is not c.data.materials[0]:
                m.name = "beard_other"
        c.data.materials[0].name = "beard"
        F.export_glb([c], os.path.join(F.PARTS, f"beard/{o.name}.glb"), skins=False)
        bpy.data.objects.remove(c)
        F.write_sidecar(f"beard/{o.name}.json", {
            "name": STYLES[o.name]["name"], "slot": "beard", "mode": "rigid", "bone": "Head",
            "bases": ["male_v3"],
            "colours": [{"id": "hair", "label": "Beard", "material": "beard", "shared": "beard"}],
        })


if __name__ == "__main__":
    main()
