"""Finishes the beards cut from Tripo's sheets, on their built GLBs (run again after a rebuild; a second run
changes nothing):

    blender -b --factory-startup -P tools/blender/finish_beards.py

- Sideburns: they stopped in a stump on the cheek, bare skin between them and the ear, the hair or the hat's
  brim. On each side a strip of hair is laid on male_v3's skin before the ear, from inside the beard up to the
  temple, as thick as the beard at its foot and thinner on the way up. Its end is round, as a bald dwarf shaves
  it: it ran up to a point, a horn on his bare temple. Hair that stops higher comes down to it (finish_hair.py).
- Moustache, on STUBS: theirs was two stubs beside the nose, the lip bare between them. They are sunk in the
  skin, and two lobes that meet under the nose are laid over the beard, made as moustache_handlebar's.

- Chin, on STUBS: seen from above, as in the game, the nose and the hat's brim hid all of the beard but a strip of
  one cheek, which read as a moustache put on askew. Below the moustache it comes out past the nose.

The first two are painted from a patch of plain beard and move with the skin under them. Axes of the skinned mesh: X
forward, Y up, Z to his right, model units.
"""

import glob
import json
import os
import struct
import sys

import bpy
import numpy as np
from mathutils import Vector
from mathutils.bvhtree import BVHTree

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from make_moustache import ALONG, BONES, ROOT, ROUND, TYPES, WIDTH, face, follow, load, lobe, moustache, names  # noqa: E402

BEARDS = ("beard_b", "beard_short", "beard_forked", "beard_braided")
STUBS = BEARDS[1:]
# The moustache's middle line, from under the nose into the beard (as make_moustache.CURVE). As far out as the
# nose and wider than it, as beard_b's: thinner, the nose hid it from above, and the face was bare skin over a black lump.
CURVE = np.array([
    (-0.003, 0.7110, 0.0120, 0.0200),
    (0.012, 0.7120, 0.0185, 0.0300),
    (0.030, 0.7130, 0.0245, 0.0360),
    (0.048, 0.7110, 0.0255, 0.0370),
    (0.064, 0.7050, 0.0220, 0.0320),
    (0.077, 0.6950, 0.0160, 0.0240),
    (0.086, 0.6840, 0.0100, 0.0150),
    (0.090, 0.6740, 0.0030, 0.0040),
])
STUB_IN, STUB_OUT = 0.070, 0.108  # from the middle: sunk whole, and left alone
STUB_FROM, STUB_FADE = 0.715, 0.015  # the height above which they are
STUB_SUNK, STUB_HIGH = 0.006, 0.017  # how deep, and how far off the skin the beard may stand by STUB_OUT
# The chin: how far the beard comes out below the moustache and down (at its foot), between which heights it
# begins to, how far from his middle it no longer does, and between which depths, his jaw's side staying put.
CHIN_OUT = {"beard_short": 0.044, "beard_forked": 0.040, "beard_braided": 0.044}
CHIN_DOWN = 0.016
CHIN_FROM, CHIN_WHOLE, CHIN_FOOT = 0.708, 0.655, 0.58
CHIN_WIDE = 0.15
CHIN_DEPTH = (0.045, 0.105)
# By height: its back edge, before the ear, its front edge, and how thick it is.
SHAPE = np.array([
    (0.765, 0.006, 0.048, 0.0110),
    (0.780, 0.002, 0.050, 0.0125),
    (0.795, 0.000, 0.050, 0.0120),
    (0.810, 0.000, 0.048, 0.0105),
    (0.825, 0.000, 0.044, 0.0088),
    (0.838, 0.000, 0.041, 0.0074),
    (0.850, 0.001, 0.038, 0.0060),
    (0.859, 0.004, 0.034, 0.0044),
    (0.866, 0.008, 0.029, 0.0026),
    (0.870, 0.014, 0.023, 0.0008),
])
ROWS, COLUMNS = 40, 22
STRANDS = ((2.7, 0.0006), (4.6, 0.0004))  # across it, and how deep
WAVE = 0.0007  # its edges are not ruled
NARROW = {"beard_b": 0.014}  # where the back edge starts, on a beard whose own sideburn is narrower
WIDENS = 0.825  # the height where it is back to SHAPE's
SUNK = 0.0012  # its rim, in the skin
FULL = 2  # what a piece says it has once its moustache is this one; True: the thin one there was, taken off
PATCH = 0.03  # the side of the square of plain beard, of the texture


def picture(path):
    img = bpy.data.images.load(path)
    img.colorspace_settings.name = "Non-Color"
    w, h = img.size
    return np.array(img.pixels[:]).reshape(h, w, 4)[::-1, :, :3] * 255


def patch(piece, beside, among=True):
    """The corner (u, v) of the most even square of plain hair of the texture (`among` these texels of the mask),
    its colour between the whole piece's and that at `beside` (u, v of the hair by the strip's foot)."""
    mask = (picture(piece + "_mask.png")[..., 0] > 250) & among
    colour = picture(glob.glob(piece + "_Color_*.jpg")[0])
    paint = colour.mean(2)
    n = mask.shape[0]
    pick = ((np.arange(n) + 0.5) * paint.shape[0] / n).astype(int)
    foot = np.median(colour[tuple((beside[:, ::-1] % 1 * (paint.shape[0] - 1)).astype(int).T)], axis=0)
    foot = (foot + np.median(colour[np.ix_(pick, pick)][mask], axis=0)) / 2
    light, side = paint[np.ix_(pick, pick)], int(np.ceil(PATCH * n))

    def total(values):
        whole = np.pad(values.astype(float).cumsum(0).cumsum(1), ((1, 0), (1, 0)))
        return whole[side:, side:] - whole[:-side, side:] - whole[side:, :-side] + whole[:-side, :-side]

    mean = total(light) / side**2
    uneven = np.sqrt(np.maximum(total(light**2) / side**2 - mean**2, 0))
    off = sum(abs(total(colour[np.ix_(pick, pick)][..., k]) / side**2 - foot[k]) for k in range(3)) / 3
    cost = np.where(total(mask) > side**2 - 0.5, uneven + 2 * off, np.inf)
    y, x = np.unravel_index(cost.argmin(), cost.shape)
    if not np.isfinite(cost[y, x]):
        raise SystemExit("finish_beards: FAILED: no square of plain hair")
    return np.array([x, y]) / n


def strip(skin, side, shape, narrow=-1):
    """The strip of `shape` (as SHAPE) on `side` (1 his right, -1 his left): points, normals, triangles, and where each lies on it."""
    high = np.linspace(shape[0, 0], shape[-1, 0], ROWS)
    back, front, thick = (np.interp(high, shape[:, 0], shape[:, k]) for k in (1, 2, 3))
    back = np.maximum(back, np.interp(high, (0.78, WIDENS), (narrow, shape[:, 1].min())))
    for a in (back, front, thick):  # no corners where SHAPE's rows meet
        for _ in range(6):
            a[1:-1] = (a[:-2] + 2 * a[1:-1] + a[2:]) / 4
    across = np.linspace(0, 1, COLUMNS)
    points = np.zeros((ROWS, COLUMNS, 3))
    for r, y in enumerate(high):
        wave = WAVE * (np.sin(y * 130 + side) + np.sin(y * 210 + 2 * side)) * min(1, 4 * (1 - r / (ROWS - 1)))
        for c, u in enumerate(across):
            x = back[r] + (front[r] - back[r]) * u + wave * (2 * u - 1)
            hit = skin.ray_cast(Vector((x, y, side)), Vector((0, 0, -side)))[0]
            swell = np.sin(np.pi * u) ** 0.6
            strand = sum(much * np.sin(2 * np.pi * (u * many + 0.8 * r / ROWS)) for many, much in STRANDS)
            off = -SUNK + (thick[r] + SUNK) * swell + strand * swell * min(1, thick[r] / 0.005)
            points[r, c] = (x, y, hit.z + side * off)
    for c in range(COLUMNS):  # the ear's root does not dent it
        for _ in range(3):
            points[1:-1, c, 2] = (points[:-2, c, 2] + 2 * points[1:-1, c, 2] + points[2:, c, 2]) / 4
    normals = np.cross(np.gradient(points, axis=1), np.gradient(points, axis=0))
    normals /= np.linalg.norm(normals, axis=2, keepdims=True)
    if normals[..., 2].sum() * side < 0:
        normals = -normals
    k = np.arange(ROWS * COLUMNS).reshape(ROWS, COLUMNS)
    a, b, c, d = k[:-1, :-1].ravel(), k[:-1, 1:].ravel(), k[1:, 1:].ravel(), k[1:, :-1].ravel()
    faces = np.concatenate([np.stack([a, b, c], 1), np.stack([a, c, d], 1)])
    flat, up = points.reshape(-1, 3), normals.reshape(-1, 3)
    corner = flat[faces]
    if (np.cross(corner[:, 1] - corner[:, 0], corner[:, 2] - corner[:, 0]) * up[faces[:, 0]]).sum() < 0:
        faces = faces[:, ::-1]
    u, v = np.meshgrid(across, np.linspace(1, 0, ROWS))
    return flat, up, faces, np.stack([u.ravel(), v.ravel()], 1)


class Both:
    """The skin and the beard on it: a ray meets the first of the two."""

    def __init__(self, *trees):
        self.trees = trees

    def ray_cast(self, start, way):
        hits = [h for h in (t.ray_cast(start, way) for t in self.trees) if h[0] is not None]
        return min(hits, key=lambda h: h[3])


def press(place, faces, skin):
    """`place` with the stubs beside the nose sunk in the skin, and the normals that gives."""
    place = place.astype(float)
    for k, (x, y, z) in enumerate(place):
        if y < STUB_FROM - STUB_FADE or abs(z) > STUB_OUT or x < 0.08 or y > 0.80:
            continue
        hit = skin.ray_cast(Vector((1, y, z)), Vector((-1, 0, 0)))[0]
        if hit is None:
            continue
        out = np.clip((abs(z) - STUB_IN) / (STUB_OUT - STUB_IN), 0, 1)
        top = hit.x - STUB_SUNK + (STUB_HIGH + STUB_SUNK) * out
        place[k, 0] = min(x, x + (top - x) * np.clip((y - STUB_FROM) / STUB_FADE + 1, 0, 1))
    _, same = np.unique(np.round(place, 5), axis=0, return_inverse=True)
    same, corner = same.ravel(), place[faces]
    up = np.zeros((same.max() + 1, 3))
    turn = np.cross(corner[:, 1] - corner[:, 0], corner[:, 2] - corner[:, 0])
    for k in range(3):
        np.add.at(up, same[faces[:, k]], turn)
    up = up[same]
    return place, up / np.maximum(np.linalg.norm(up, axis=1, keepdims=True), 1e-12)


def chin(place, out):
    """`place` with the chin's beard brought out by `out`."""
    x, y, z = place.T

    def ease(value, a, b):
        t = np.clip((value - a) / (b - a), 0, 1)
        return t * t * (3 - 2 * t)

    held = ease(x, *CHIN_DEPTH) * np.cos(np.clip(abs(z) / CHIN_WIDE, 0, 1) * np.pi / 2)
    much = held * ease(y, CHIN_FROM, CHIN_WHOLE)
    down = held * ease(y, CHIN_WHOLE, CHIN_FOOT)
    return place + np.stack([much * out, -CHIN_DOWN * down, 1.5 * z * much * out], 1)


def bring_out(beard):
    """The chin of `beard`, unless it is done: its points, and its normals as that turns them."""
    piece = os.path.join(ROOT, "godot/models/parts/beard", beard)
    doc, get = load(piece + ".glb")
    if doc["meshes"][0].get("extras", {}).get("chin"):
        print(f"finish_beards: {beard}: chin: done already")
        return
    at = doc["meshes"][0]["primitives"][0]["attributes"]
    place, normals = get(at["POSITION"]).astype(float), get(at["NORMAL"]).astype(float)
    step = 1e-5
    turn = np.stack([(chin(place + step * e, CHIN_OUT[beard]) - chin(place - step * e, CHIN_OUT[beard])) / (2 * step)
                     for e in np.eye(3)], 2)
    if np.linalg.det(turn).min() < 0.2:
        raise SystemExit(f"finish_beards: FAILED: {beard}: the chin folds over")
    normals = np.einsum("nji,nj->ni", np.linalg.inv(turn), normals)
    normals /= np.maximum(np.linalg.norm(normals, axis=1, keepdims=True), 1e-12)
    doc["meshes"][0].setdefault("extras", {})["chin"] = True
    none = np.zeros((0, 3))
    write(piece, doc, {at["POSITION"]: chin(place, CHIN_OUT[beard]), at["NORMAL"]: normals},
          {at["POSITION"]: none, at["NORMAL"]: none})
    print(f"finish_beards: {beard}: chin out by {CHIN_OUT[beard] * 1000:.0f} mm")


def write(piece, doc, change, more):
    """The GLB of `piece` again: accessors of `change` replaced, rows of `more` added."""
    data = open(piece + ".glb", "rb").read()
    blob = data[28 + struct.unpack("<I", data[12:16])[0]:]
    views = [blob[v.get("byteOffset", 0):v.get("byteOffset", 0) + v["byteLength"]] for v in doc["bufferViews"]]
    place = doc["meshes"][0]["primitives"][0]["attributes"]["POSITION"]
    for index, rows in more.items():
        a = doc["accessors"][index]
        kind = np.dtype(TYPES[a["componentType"]])
        had = np.frombuffer(views[a["bufferView"]], kind).reshape(-1, WIDTH[a["type"]])[:a["count"]]
        whole = np.concatenate([change.get(index, had).astype(kind), rows.astype(kind)])
        a["count"] = len(whole)
        if index == place:
            a["min"], a["max"] = whole.min(0).tolist(), whole.max(0).tolist()
        views[a["bufferView"]] = whole.tobytes()
    blob = b""
    for v, part in zip(doc["bufferViews"], views):
        v["byteOffset"], v["byteLength"] = len(blob), len(part)
        blob += part + b"\0" * (-len(part) % 4)
    doc["buffers"][0]["byteLength"] = len(blob)
    text = json.dumps(doc, separators=(",", ":")).encode()
    text += b" " * (-len(text) % 4)
    whole = struct.pack("<I4s", len(text), b"JSON") + text + struct.pack("<I4s", len(blob), b"BIN\0") + blob
    open(piece + ".glb", "wb").write(struct.pack("<4sII", b"glTF", 2, 12 + len(whole)) + whole)


def add(beard, what, make):
    """Adds `what` to the beard, unless it has it: `make(place, faces)` gives new places and normals for the
    beard's own points (or None), and the points, normals, triangles, shares and places on the patch to add."""
    piece = os.path.join(ROOT, "godot/models/parts/beard", beard)
    doc, get = load(piece + ".glb")
    had = doc["meshes"][0].get("extras", {}).get(what)
    if had == (FULL if what == "moustache" else True):
        print(f"finish_beards: {beard}: {what}: done already")
        return
    prim = doc["meshes"][0]["primitives"][0]
    at, bones = prim["attributes"], names(doc)
    assert set(at) == {"POSITION", "NORMAL", "TEXCOORD_0", "JOINTS_0", "WEIGHTS_0"}
    place, spots = get(at["POSITION"]), get(at["TEXCOORD_0"])
    old = get(prim["indices"]).reshape(-1, 3).astype(int)
    if had:  # the thin moustache was laid last: off with it
        kept = len(place) - 2 * ALONG * ROUND
        ours = (old < kept).all(1)
        assert ours[:ours.sum()].all() and (old[~ours] >= kept).all()
        for index, count in ((at[k], kept) for k in at):
            doc["accessors"][index]["count"] = count
        doc["accessors"][prim["indices"]]["count"] = 3 * int(ours.sum())
        place, spots, old = place[:kept], spots[:kept], old[ours]
    moved, new, normals, faces, shares, where = make(place, old, had)
    assert len(place) + len(new) < 65536
    foot = spots[(place[:, 1] > 0.77) & (place[:, 0] < 0.055)]
    doc["meshes"][0].setdefault("extras", {})[what] = FULL if what == "moustache" else True
    write(piece, doc, {} if moved is None else {at["POSITION"]: moved[0], at["NORMAL"]: moved[1]}, {
        at["POSITION"]: new, at["NORMAL"]: normals, at["TEXCOORD_0"]: patch(piece, foot) + PATCH * (0.05 + 0.9 * where),
        at["JOINTS_0"]: np.tile([bones.index(b) for b in (*BONES, "Head")], (len(new), 1)),
        at["WEIGHTS_0"]: shares, prim["indices"]: (faces + len(place)).reshape(-1, 1),
    })
    print(f"finish_beards: {beard}: {what}: {len(new)} vertices more")


def main():
    flesh, skin, share = face()

    def sideburns(narrow):
        sides = [strip(skin, side, SHAPE, narrow) for side in (1, -1)]
        new, normals, where = (np.concatenate([s[k] for s in sides]) for k in (0, 1, 3))
        held = follow(new, flesh, share)
        return (None, new, normals, np.concatenate([sides[0][2], sides[1][2] + len(sides[0][0])]),
                np.concatenate([held, 1 - held.sum(1, keepdims=True)], 1), where)

    def lobes(place, faces, pressed):
        moved = None if pressed else press(place, faces, skin)
        under = BVHTree.FromPolygons((place if pressed else moved[0]).tolist(), faces.tolist())
        new, normals, triangles, shares = moustache(*lobe(Both(skin, under), CURVE), flesh, share)
        u, v = np.meshgrid(abs(np.linspace(-1, 1, ROUND, endpoint=False)), np.linspace(0, 1, ALONG))
        return moved, new, normals, triangles, shares, np.tile(np.stack([u.ravel(), v.ravel()], 1), (2, 1))

    for beard in BEARDS:
        add(beard, "sideburns", lambda place, faces, _: sideburns(NARROW.get(beard, -1)))
        if beard in STUBS:
            bring_out(beard)
            add(beard, "moustache", lobes)


if __name__ == "__main__":
    main()
