"""Carries the beards' sideburns up to the hair: they stopped in a stump on the cheek, bare skin between them
and the ear, the hair or the hat's brim.

    blender -b --factory-startup -P tools/blender/add_sideburns.py

Works on the built GLBs of BEARDS (run again after a rebuild; a second run changes nothing). On each side a
strip of hair is laid on male_v3's skin before the ear, from inside the beard up to a point at the temple,
as thick as the beard at its foot and thinner and narrower on the way up, its face in strands. It is painted
from a patch of plain beard and moves with the skin under it. Axes of the skinned mesh: X forward, Y up, Z to
his right, model units.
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
from make_moustache import BASE, BONES, NEAR, ROOT, TYPES, WIDTH, load, names  # noqa: E402

BEARDS = ("beard_b", "beard_short", "beard_forked", "beard_braided")
# By height: its back edge, before the ear, its front edge, and how thick it is.
SHAPE = np.array([
    (0.765, 0.006, 0.048, 0.0110),
    (0.780, 0.002, 0.050, 0.0125),
    (0.795, 0.000, 0.050, 0.0120),
    (0.810, 0.000, 0.048, 0.0105),
    (0.825, 0.000, 0.044, 0.0088),
    (0.840, -0.001, 0.038, 0.0072),
    (0.855, -0.002, 0.032, 0.0058),
    (0.870, -0.001, 0.026, 0.0042),
    (0.884, 0.002, 0.018, 0.0022),
    (0.892, 0.006, 0.011, 0.0008),
])
ROWS, COLUMNS = 40, 22
STRANDS = ((2.7, 0.0006), (4.6, 0.0004))  # across it, and how deep
WAVE = 0.0007  # its edges are not ruled
NARROW = {"beard_b": 0.014}  # where the back edge starts, on a beard whose own sideburn is narrower
WIDENS = 0.825  # the height where it is back to SHAPE's
SUNK = 0.0012  # its rim, in the skin
PATCH = 0.03  # the side of the square of plain beard, of the texture


def picture(path):
    img = bpy.data.images.load(path)
    img.colorspace_settings.name = "Non-Color"
    w, h = img.size
    return np.array(img.pixels[:]).reshape(h, w, 4)[::-1, :, :3] * 255


def patch(piece, beside):
    """The corner (u, v) of the most even square of plain beard of the texture, its colour between the whole
    beard's and that at `beside` (u, v of the beard by the strip's foot)."""
    mask = picture(piece + "_mask.png")[..., 0] > 250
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
        raise SystemExit("add_sideburns: FAILED: no square of plain beard")
    return np.array([x, y]) / n


def strip(skin, side, narrow):
    """The sideburn on `side` (1 his right, -1 his left): points, normals, triangles, and where each lies on it."""
    high = np.linspace(SHAPE[0, 0], SHAPE[-1, 0], ROWS)
    back, front, thick = (np.interp(high, SHAPE[:, 0], SHAPE[:, k]) for k in (1, 2, 3))
    back = np.maximum(back, np.interp(high, (0.78, WIDENS), (narrow, SHAPE[:, 1].min())))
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


def main():
    base, read = load(BASE)
    body = max((p for m in base["meshes"] for p in m["primitives"]),
               key=lambda p: base["accessors"][p["attributes"]["POSITION"]]["count"])
    at = body["attributes"]
    flesh = read(at["POSITION"])
    skin = BVHTree.FromPolygons(flesh.tolist(), read(body["indices"]).reshape(-1, 3).tolist())
    joints, weights, theirs = read(at["JOINTS_0"]), read(at["WEIGHTS_0"]), names(base)
    own = np.stack([(weights * (joints == theirs.index(b))).sum(1) for b in BONES], 1)

    for beard in BEARDS:
        piece = os.path.join(ROOT, "godot/models/parts/beard", beard)
        doc, get = load(piece + ".glb")
        if doc["meshes"][0].get("extras", {}).get("sideburns"):
            print(f"add_sideburns: {beard}: done already")
            continue
        sides = [strip(skin, side, NARROW.get(beard, -1)) for side in (1, -1)]
        new, normals, where = (np.concatenate([s[k] for s in sides]) for k in (0, 1, 3))
        faces = np.concatenate([sides[0][2], sides[1][2] + len(sides[0][0])])
        held = np.zeros((len(new), len(BONES)))
        for k, p in enumerate(new):
            far = np.linalg.norm(flesh - p, axis=1)
            near = np.argpartition(far, NEAR)[:NEAR]
            pull = 1 / np.maximum(far[near], 1e-4) ** 2
            held[k] = (own[near] * pull[:, None]).sum(0) / pull.sum()
        shares = np.concatenate([held, 1 - held.sum(1, keepdims=True)], 1)
        prim = doc["meshes"][0]["primitives"][0]
        at = prim["attributes"]
        data = open(piece + ".glb", "rb").read()
        blob = data[28 + struct.unpack("<I", data[12:16])[0]:]
        views = [blob[v.get("byteOffset", 0):v.get("byteOffset", 0) + v["byteLength"]] for v in doc["bufferViews"]]
        bones = names(doc)
        count = doc["accessors"][at["POSITION"]]["count"]
        place, spots = get(at["POSITION"]), get(at["TEXCOORD_0"])
        foot = spots[(place[:, 1] > 0.77) & (place[:, 0] < 0.055)]
        more = {
            at["POSITION"]: new, at["NORMAL"]: normals, at["TEXCOORD_0"]: patch(piece, foot) + PATCH * (0.05 + 0.9 * where),
            at["JOINTS_0"]: np.tile([bones.index(b) for b in (*BONES, "Head")], (len(new), 1)),
            at["WEIGHTS_0"]: shares, prim["indices"]: (faces + count).reshape(-1, 1),
        }
        assert set(at) == {"POSITION", "NORMAL", "TEXCOORD_0", "JOINTS_0", "WEIGHTS_0"} and count + len(new) < 65536
        for index, rows in more.items():
            a = doc["accessors"][index]
            had = np.frombuffer(views[a["bufferView"]], TYPES[a["componentType"]]).reshape(-1, WIDTH[a["type"]])[:a["count"]]
            whole = np.concatenate([had, rows.astype(had.dtype)])
            a["count"] = len(whole)
            if index == at["POSITION"]:
                a["min"], a["max"] = whole.min(0).tolist(), whole.max(0).tolist()
            views[a["bufferView"]] = whole.tobytes()
        blob = b""
        for v, part in zip(doc["bufferViews"], views):
            v["byteOffset"], v["byteLength"] = len(blob), len(part)
            blob += part + b"\0" * (-len(part) % 4)
        doc["buffers"][0]["byteLength"] = len(blob)
        doc["meshes"][0].setdefault("extras", {})["sideburns"] = True
        text = json.dumps(doc, separators=(",", ":")).encode()
        text += b" " * (-len(text) % 4)
        whole = struct.pack("<I4s", len(text), b"JSON") + text + struct.pack("<I4s", len(blob), b"BIN\0") + blob
        open(piece + ".glb", "wb").write(struct.pack("<4sII", b"glTF", 2, 12 + len(whole)) + whole)
        print(f"add_sideburns: {beard}: {len(new)} vertices more")


main()
