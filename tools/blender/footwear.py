"""The dwarf's boots and what falls on them, for make_clothes.py: a boot drawn from its last (SIDE), ring after ring from
the toe's tip back over the instep and up the shaft, so that its rings lie across where the foot bends, on a sole with a
heel; and the trousers' legs below the knee.

Points on a boot are (u, v, z): `u` along the foot from under the ankle joint, `v` to his outer side, model units.
"""

import math

import bmesh
from mathutils import Vector
from mathutils.bvhtree import BVHTree

ANKLE = Vector((-0.076, 0.106))  # the (left) ankle joint, from above
AHEAD = Vector((0.993, 0.118))  # the way that foot points
AROUND = 28  # points round a ring
# The last, seen from the side: each ring's lowest and highest points (u, z), its half width there, and how square its
# lower half is (2: an ellipse).
SIDE = [
    ((0.184, 0.024), (0.181, 0.031), 0.014, 2.0),
    ((0.182, 0.018), (0.172, 0.044), 0.032, 2.3),
    ((0.172, 0.014), (0.156, 0.058), 0.048, 2.6),
    ((0.152, 0.012), (0.135, 0.066), 0.058, 2.8),
    ((0.126, 0.012), (0.112, 0.068), 0.0625, 3.0),
    ((0.100, 0.012), (0.090, 0.071), 0.0625, 3.0),
    ((0.074, 0.012), (0.071, 0.079), 0.058, 3.0),
    ((0.046, 0.012), (0.060, 0.088), 0.053, 3.0),
    ((0.016, 0.014), (0.054, 0.097), 0.050, 3.0),
    ((-0.018, 0.016), (0.051, 0.106), 0.049, 2.8),
    ((-0.048, 0.022), (0.050, 0.114), 0.049, 2.5),
    ((-0.063, 0.042), (0.050, 0.121), 0.050, 2.3),
    ((-0.063, 0.068), (0.050, 0.128), 0.051, 2.1),
    ((-0.060, 0.098), (0.051, 0.136), 0.053, 2.0),
    ((-0.060, 0.128), (0.053, 0.145), 0.055, 2.0),
]
CAP, CAP_OUT = 3.55, 0.0028  # the toe cap ends at this ring, and stands so far over the vamp
CREASES, CREASE = (4.35, 4.95), 0.0018  # where the vamp creases as the toes bend, and how deep
OPENING = (5.55, 24.0, 0.0030)  # the laced opening: from this ring up, so many degrees either side, so deep
LACES = (5.85, 6.75, 7.9, 9.3)
# The sole from above: how far along, its half width; it stands out from the boot all round.
PLAN = [(-0.071, 0.0), (-0.069, 0.017), (-0.063, 0.031), (-0.050, 0.043), (-0.030, 0.049), (-0.0025, 0.050), (-0.002, 0.050), (0.020, 0.050),
        (0.046, 0.054), (0.070, 0.061), (0.090, 0.066), (0.105, 0.068), (0.120, 0.068), (0.138, 0.065), (0.155, 0.058),
        (0.170, 0.046), (0.181, 0.032), (0.188, 0.016), (0.190, 0.0)]
# The miner's boots: shorter before the ankle, fuller at the toes, on a thicker sole, laced to the calf; the last rings lie
# nearly level, or the front of the turned edge stuck out as a beak each time the ankle bent.
STOUT = {"short": 0.82, "tall": 0.22, "broad": 0.06, "lift": 0.006, "round": 0.002}
STOUT_TIP = [(0.024, 0.004), (0.044, 0.010), (0.058, 0.008), (0.064, 0.004)]  # the first rings' half widths, and how much higher
STOUT_SHAFT = [((-0.062, 0.070), (0.050, 0.128)), ((-0.061, 0.104), (0.049, 0.131)), ((-0.061, 0.139), (0.050, 0.139))]
STOUT_LEAN = 0.68  # stiff: its top leans so much of what the shin does, before less than behind
STOUT_TOP, STOUT_WIDE = 13.8, 0.010
STOUT_LACES = (5.85, 6.75, 7.9, 9.3, 10.6, 11.8)
STOUT_OPENING = (5.55, 24.0, 0.0012)  # shallow: the trousers in the boot showed between the laces
HEEL, WAIST = 0.0, 0.010  # the heel's underside, and the sole's between it and the ball of the foot
SHAFT = 0.007  # how much wider a high boot is
TOE_BENDS = 0.102  # the toe joint, along the foot
HEM = (0.078, 0.31)  # the trousers' hem: its height at the ankle, and how it rises forwards, over the instep


def smoothstep(a, b, x):
    t = min(max((x - a) / (b - a), 0.0), 1.0)
    return t * t * (3 - 2 * t)


def stout_last():
    """SIDE and PLAN of the miner's boots, from the others'."""
    def along(u):
        return 0.03 + (u - 0.03) * STOUT["short"] if u > 0.03 else u

    def grown(u):
        return 1.0 + STOUT["broad"] * smoothstep(0.0, 0.08, u)
    side = []
    for (bu, bz), (tu, tz), half, square in SIDE:
        top = STOUT["lift"] + tz * (1.0 + STOUT["tall"] * smoothstep(0.05, 0.13, tu))
        side.append(((along(bu), bz + STOUT["lift"]), (along(tu), top), half * grown(bu), square))
    for i, (half, up) in enumerate(STOUT_TIP):
        low, (tu, tz), _, square = side[i]
        side[i] = (low, (tu + 0.006, tz + up), half, square)
    for i, (low, top) in enumerate(STOUT_SHAFT, len(side) - len(STOUT_SHAFT)):
        side[i] = (low, top, *side[i][2:])
    plan = [(along(u) + STOUT["round"] * (u > 0.1), w * grown(u) + 0.002 + (0.007 if 0.15 < u < 0.189 else 0.0)) for u, w in PLAN]
    return side, plan


def place(u, v, z, side):
    """Where that is on the body: `side` 1 the left foot, -1 the right."""
    x = ANKLE.x + u * AHEAD.x - v * AHEAD.y
    y = ANKLE.y + u * AHEAD.y + v * AHEAD.x
    return Vector((x, side * y, z))


def back(co):
    """(u, v, z) of a point of the body, on its side's foot."""
    x, y = co.x - ANKLE.x, abs(co.y) - ANKLE.y
    return x * AHEAD.x + y * AHEAD.y, y * AHEAD.x - x * AHEAD.y, co.z


def bend(rows, t):
    """The rows' value at `t` (in rows), on a smooth curve through them."""
    i = min(max(int(t), 0), len(rows) - 2)
    f = t - i
    a, b, c, d = (rows[min(max(k, 0), len(rows) - 1)] for k in (i - 1, i, i + 1, i + 2))
    return [0.5 * (2 * q + (r - p) * f + (2 * p - 5 * q + 4 * r - s) * f * f + (3 * q - p - 3 * r + s) * f ** 3)
            for p, q, r, s in zip(a, b, c, d)]


def inwards(u):
    """How far the foot's middle line is to his outer side: the toes' end turns in."""
    return 0.002 - 0.007 * smoothstep(0.12, 0.19, u)


def on_boot(t, deg, out=0.0, wide=0.0, last=None):
    """The point of the boot at ring `t`, `deg` degrees round it (0: outer side, 90: on top), `out` off it; `last`: SIDE, or
    another."""
    bu, bz, tu, tz, w, square = bend([(*b, *top, half, n) for b, top, half, n in last or SIDE], t)
    a = math.radians(deg)
    c, s = math.cos(a), math.sin(a)
    n = square if s < 0 else 2.0
    across = math.copysign(abs(c) ** (2 / n), c)
    up = math.copysign(abs(s) ** (2 / n), s)
    long = math.hypot(tu - bu, tz - bz)
    half = long / 2 + out + wide * smoothstep(9.0, 12.5, t)
    u = (bu + tu) / 2 + (tu - bu) / long * up * half
    z = (bz + tz) / 2 + (tz - bz) / long * up * half
    # Above its sole a boot is widest low down.
    out += wide * smoothstep(9.0, 12.5, t)
    v = across * (w + out) * (1.0 - 0.10 * max(up, 0.0) * smoothstep(12.0, 6.0, t))
    return u, v + inwards(u), z


def relief(t, deg, laced, opening=OPENING):
    """How far the leather stands out there: the toe cap, the creases behind it, the opening under the laces."""
    top = max(math.sin(math.radians(deg)), 0.0)
    out = CAP_OUT if t < CAP else 0.0
    for at in CREASES:
        out -= CREASE * math.exp(-((t - at) / 0.17) ** 2) * top
    if laced:
        first, wide, deep = opening
        off = abs(deg - 90)
        out -= deep * (1.0 - smoothstep(wide - 6, wide + 4, off)) * smoothstep(first - 0.25, first + 0.1, t)
    return out


def rings_to_faces(bm, rings, closed=True):
    n = len(rings[0])
    for a, b in zip(rings, rings[1:]):
        for i in range(n if closed else n - 1):
            j = (i + 1) % n
            bm.faces.new((a[i], a[j], b[j], b[i]))


def upper(bm, side, top, laced, wide, last=None, opening=OPENING):
    """The leather, up to ring `top`, its edge turned in; its shaft so much wider."""
    ts = [0.0, 0.5, 1.0, 1.5, 2.0, 2.5, 3.0, CAP - 0.04, CAP + 0.04, 3.95, 4.15, 4.35, 4.55, 4.75, 4.95, 5.2, 5.4, 5.65, 5.9, 6.25, 6.6]
    ts += [6.6 + 0.55 * k for k in range(1, 20) if 6.6 + 0.55 * k < top - 0.35] + [top]
    degrees = [360 * k / AROUND for k in range(AROUND)]
    rings = []
    for t in ts:
        rings.append([bm.verts.new(place(*on_boot(t, d, relief(t, d, laced, opening), wide, last), side)) for d in degrees])
    for out, down in ((-0.006, 0.0), (-0.008, 0.016)):
        rings.append([bm.verts.new(place(*on_boot(top, d, out, wide, last), side) - Vector((0, 0, down))) for d in degrees])
    rings_to_faces(bm, rings)
    bm.faces.new(rings[0][::-1])


def sole_under(u):
    if u < -0.002:
        return HEEL
    return WAIST * (1.0 - smoothstep(0.030, 0.066, u)) + 0.008 * smoothstep(0.135, 0.190, u)


def stout_sole(bm, side, plan):
    """The miner's: as `sole`, thicker, with a low heel."""
    rings = []
    for u, w in plan:
        low = HEEL if u < -0.002 else 0.008 * (1.0 - smoothstep(0.022, 0.050, u)) + 0.006 * smoothstep(0.115, 0.155, u)
        high = 0.0205 + STOUT["lift"] + 0.003 * smoothstep(0.115, 0.155, u) + 0.002 * (1.0 - smoothstep(-0.01, 0.04, u))
        rings.append(sole_ring(bm, side, u, max(w, 0.006), low, high))
    rings_to_faces(bm, rings)
    bm.faces.new(rings[0])
    bm.faces.new(rings[-1][::-1])


def sole_ring(bm, side, u, w, low, high):
    """The sole cut across at `u`: its edge, its welt."""
    c = inwards(u)
    edge = [(w - 0.004, low), (w - 0.001, low + 0.0025), (w - 0.001, high - 0.0065), (w + 0.0015, high - 0.005),
            (w + 0.0015, high - 0.001), (w - 0.001, high)]
    row = [(c + v, z) for v, z in edge] + [(c - v, z) for v, z in reversed(edge)]
    return [bm.verts.new(place(u, v, z, side)) for v, z in row]


def sole(bm, side):
    """Its welt under the leather, its edge, its heel; cut across, so it bends with the toes."""
    rings = []
    for u, w in PLAN:
        high = 0.0205 + 0.006 * smoothstep(0.140, 0.190, u) + 0.002 * (1.0 - smoothstep(-0.01, 0.04, u))
        rings.append(sole_ring(bm, side, u, max(w, 0.004), sole_under(u), high))
    rings_to_faces(bm, rings)
    bm.faces.new(rings[0])
    bm.faces.new(rings[-1][::-1])


def tube(bm, points, thick, sides=6):
    rings = []
    for k, p in enumerate(points):
        along = (points[min(k + 1, len(points) - 1)] - points[max(k - 1, 0)]).normalized()
        a = along.orthogonal().normalized() if abs(along.z) > 0.9 else along.cross(Vector((0, 0, 1))).normalized()
        b = along.cross(a)
        rings.append([bm.verts.new(p + (a * math.cos(math.tau * i / sides) + b * math.sin(math.tau * i / sides)) * thick)
                      for i in range(sides)])
    rings_to_faces(bm, rings)
    bm.faces.new(rings[0][::-1])
    bm.faces.new(rings[-1])


def laces(bm, side, top, rows=LACES, wide=0.0, last=None):
    """Across the opening, one over the other, and a bow's knot at the last."""
    reach = OPENING[1] + 8
    rows = [t for t in rows if t < top - 0.2]
    for t in rows:
        for way in (1, -1):
            to = t + 0.62
            tube(bm, [place(*on_boot(t + (to - t) * k / 6, 90 + way * reach * (2 * k / 6 - 1), 0.0022 + 0.0016 * (way > 0), wide, last), side)
                      for k in range(7)], 0.0031)


def strap(bm, side, t, half, reach):
    """A band `half` as wide to either side of ring `t`, over the instep and `reach` degrees down to either side."""
    steps = 20
    rows = [[], [], [], []]
    for k in range(steps + 1):
        d = 90 - reach + 2 * reach * k / steps
        a, b = (Vector(on_boot(t + x, d)) for x in (-0.5, 0.5))
        far = half / (b - a).length
        for row, (at, out) in zip(rows, ((-1, -0.002), (-1, 0.0038), (1, 0.0038), (1, -0.002))):
            row.append(bm.verts.new(place(*on_boot(t + at * far, d, out), side)))
    rings_to_faces(bm, rows, closed=False)


def strap_buckle(bm, side, t, d):
    """A square frame on the strap, `d` degrees round the boot."""
    mid, ahead, on = (Vector(place(*on_boot(t + x, d + y, o), side)) for x, y, o in ((0, 0, 0.005), (0.5, 0, 0.005), (0, 8, 0.005)))
    out = Vector(place(*on_boot(t, d, 0.015), side)) - mid
    out.normalize()
    along = (on - mid).normalized()
    across = out.cross(along)
    rings = []
    for size, up in ((0.0165, -0.002), (0.0165, 0.003), (0.0095, 0.003), (0.0095, -0.002)):
        rings.append([bm.verts.new(mid + out * up + (along * x + across * y) * size) for x, y in ((1, 1), (-1, 1), (-1, -1), (1, -1))])
    rings_to_faces(bm, rings)


def fur_top(bm, side, top, wide):
    """The high boot's lining, turned down over its edge."""
    rings = []
    for k in range(9):
        a = math.pi * k / 8
        row = []
        for i in range(AROUND):
            d = 360 * i / AROUND
            lump = 1.0 + 0.16 * math.sin(i * 2.6 + k * 0.9)
            row.append(bm.verts.new(place(*on_boot(top - 0.55 - 0.75 * math.cos(a), d, -0.004 + 0.014 * lump * math.sin(a), wide), side)))
        rings.append(row)
    rings_to_faces(bm, rings)


def turned_edge(bm, side, top, wide, last):
    """The miner's boot's edge, turned down: a roll of the soles' leather."""
    rings = []
    for k in range(9):
        a = math.pi * k / 8
        rings.append([bm.verts.new(place(*on_boot(top - 0.30 - 0.52 * math.cos(a), 360 * i / AROUND, -0.004 + 0.0115 * math.sin(a), wide, last), side))
                      for i in range(AROUND)])
    rings_to_faces(bm, rings)


def stout_boot(part):
    """The miner's pair, part by part."""
    last, plan = stout_last()
    for side in (1, -1):
        upper(part("upper", "leather"), side, STOUT_TOP, True, STOUT_WIDE, last, STOUT_OPENING)
        stout_sole(part("sole", "sole"), side, plan)
        laces(part("laces", "laces"), side, STOUT_TOP, STOUT_LACES, STOUT_WIDE, last)
        turned_edge(part("edge", "sole"), side, STOUT_TOP, STOUT_WIDE, last)


def boot(kind):
    """(name, material, bmesh) of each part of the pair: "work" laced, low, under trousers; "shoe" with a strap; "high" to the
    calf, fur-lined, the trousers in it; "stout" the miner's, laced to the calf, the trousers in them."""
    parts = {}

    def part(name, mat):
        return parts.setdefault(name, (name, mat, bmesh.new()))[2]
    top = 13.6 if kind == "high" else 11.4
    wide = SHAFT if kind == "high" else 0.0
    if kind == "stout":
        stout_boot(part)
    for side in (1, -1) if kind != "stout" else ():
        upper(part("upper", "leather"), side, top, kind == "work", wide)
        sole(part("sole", "sole"), side)
        if kind == "work":
            laces(part("laces", "laces"), side, top)
        else:
            strap(part("strap", "cuff"), side, 7.2, 0.0105, 104)
            strap_buckle(part("buckle", "buckle"), side, 7.2, 38)
        if kind == "high":
            fur_top(part("fur", "fur"), side, top, wide)
    for _, _, bm in parts.values():
        bmesh.ops.recalc_face_normals(bm, faces=bm.faces)
        bm.normal_update()
    return list(parts.values())


def shares(co, stout=False):
    """What the shin, the foot and the toes each hold of a boot, or of the trousers over it, at `co`: by place alone, so that
    both go together. `stout`: the miner's, which bends over more of its shaft, or it broke in one crease at the ankle."""
    u, _, z = back(co)
    if stout:
        shin = STOUT_LEAN * smoothstep(0.034, 0.138, z - 0.75 * max(u, 0.0))
    else:
        shin = smoothstep(0.050, 0.118, z - 0.38 * max(u, 0.0))  # before, the hem lies on the instep and goes with it
    toe = (1.0 - shin) * smoothstep(TOE_BENDS - 0.030, TOE_BENDS + 0.022, u)
    return shin, 1.0 - shin - toe, toe


def hem_at(u):
    return HEM[0] + HEM[1] * u


# The trousers' leg below this height is drawn anew; round it, how many rows down to the hem.
CUT = 0.128
ROWS = 9


# The cloth falls straight from this height to the hem, behind and outside, where the skin goes in under the seat.
SEAT = 0.232
STOUT_TUCK = (0.158, 0.196)
TUCK = (0.146, 0.190)  # tucked in, the legs are drawn in to the boot below the one, and as they were from the other up


def hang(bm):
    """Has the trousers hang from the seat to the hem, instead of following the back of his thighs."""
    skin = BVHTree.FromBMesh(bm)
    move = {}
    for v in bm.verts:
        z = v.co.z
        if z >= SEAT:
            continue
        side = 1 if v.co.y > 0 else -1
        u, w, _ = back(v.co)
        far = math.hypot(u, w)
        if far < 1e-4:
            continue
        cu, cw = u / far, w / far
        where = smoothstep(0.35, -0.25, cu) * smoothstep(-0.75, -0.2, cw)  # not before, nor between his legs
        out = place(cu * 0.25, cw * 0.25, SEAT, side)
        hit = skin.ray_cast(out, (place(0, 0, SEAT, side) - out).normalized())[0]
        if where <= 0 or hit is None:
            continue
        top = math.hypot(*back(hit)[:2])
        hem = 1.0 / math.hypot(cu / 0.071, cw / 0.061)
        t = (SEAT - z) / (SEAT - HEM[0])
        want = top + (hem - top) * t - 0.010 * math.sin(math.pi * t)
        if want > far:
            move[v] = place(cu * (far + (want - far) * where), cw * (far + (want - far) * where), z, side)
    for v, co in move.items():
        v.co = co


def tuck(bm, heights=TUCK):
    """Draws the trousers' legs in to go into the boots."""
    for v in bm.verts:
        ease = 1.0 - smoothstep(*heights, v.co.z)
        if ease > 0:
            side = 1 if v.co.y > 0 else -1
            u, w, z = back(v.co)
            a = math.atan2(w / 0.050, u / 0.052)
            v.co = place(u + (0.052 * math.cos(a) - u) * ease, w + (0.050 * math.sin(a) - w) * ease, z, side)


def leg(bm, tucked, stout=False):
    """The trousers' legs, cut straight at CUT, on down: over the boot, a little wider, breaking on the instep; or `tucked`
    into it, the miner's when `stout`."""
    if tucked:
        tuck(bm, STOUT_TUCK if stout else TUCK)
    else:
        hang(bm)
    rims = {1: [], -1: []}
    for v in bm.verts:
        if v.is_boundary and v.co.z < CUT + 0.002:
            rims[1 if v.co.y > 0 else -1].append(v)
    for side, rim in rims.items():
        first = {v: back(v.co) for v in rim}
        edges = [e for e in bm.edges if e.is_boundary and e.verts[0] in first and e.verts[1] in first]
        for k in range(1, ROWS + 1):
            new = bmesh.ops.extrude_edge_only(bm, edges=edges)["geom"]
            edges = [e for e in new if isinstance(e, bmesh.types.BMEdge)]
            fresh = {v: first[min(first, key=lambda o: (o.co - v.co).length_squared)]
                     for v in new if isinstance(v, bmesh.types.BMVert)}
            for v, f in fresh.items():
                u, w, z = leg_at(f, math.atan2(f[1] / 0.056, f[0] / 0.064), k / ROWS, tucked)
                snug = 1.0 - 0.24 * smoothstep(0.0, 0.3, k / ROWS) if stout else 1.0  # clear of the laces
                v.co = place(u * snug, w * snug, z, side)
            first = fresh
    bm.normal_update()


def leg_at(first, a, s, tucked):
    """A point of the leg `s` of the way from the cut (`first`, there) to the hem, `a` round it (0: ahead)."""
    ahead = math.cos(a)
    if tucked:
        half, wide, low = (0.043, 0.041, 0.100)
        u, v = 0.000 + half * ahead, wide * math.sin(a)
    else:
        u, v = 0.001 + (0.070 if ahead > 0 else 0.071) * ahead, 0.061 * math.sin(a)
        low = hem_at(u)
    t = smoothstep(0.0, 0.75, s)
    u, v = first[0] + (u - first[0]) * t, first[1] + (v - first[1]) * t
    z = first[2] + (low - first[2]) * s
    if not tucked:  # its folds, where it stands on the boot: deeper before and behind
        fold = 0.0036 * (0.45 + 0.55 * ahead * ahead) * math.sin(math.tau * (1.9 * s + 0.12 * math.sin(a) + 0.18 * ahead)) * smoothstep(0.0, 0.3, s) * smoothstep(1.0, 0.8, s)
        u += fold * ahead
        v += fold * math.sin(a)
    return u, v, z
