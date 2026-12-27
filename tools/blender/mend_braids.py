"""Gives the braids (hair_braids) clean hair at the nape: Tripo painted the band under the outer hair's
torn hem dark, with streaks of skin, which under a hat looked like a hole in the skull; and over the ears
the hair hung in scraps, dark between them. Works on the
built GLB (run again after a rebuild by fit_identity.py; a second run changes nothing):

    blender -b --factory-startup -P tools/blender/mend_braids.py

A sheet of hair goes over that band and the hem, THICK off male_v3's skin and down to it at its edges, under
the braids, painted from a patch of plain hair and moving with the hair beside it. Positions are the
skinned mesh's: X forward, Y up, model units.
"""

import glob
import json
import os
import struct

import bpy
import numpy as np
from mathutils import Vector
from mathutils.bvhtree import BVHTree
from mathutils.kdtree import KDTree

ROOT = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
BASE = os.path.join(ROOT, "godot/models/bases/male_v3/male_v3.glb")
HAIR = os.path.join(ROOT, "godot/models/parts/hair/hair_braids")
AXIS_X = -0.03  # the head's middle, seen from above
# The sheet's top, by the degrees off straight back: under a hat's brim, higher over the ears; and its rows.
HIGH, ROWS = ([0, 64, 78, 90, 100], [0.862, 0.862, 0.898, 0.910, 0.912]), 26
# Its lower edge, by the degrees off straight back: along the hair's own rim, rising to the ears.
RIM = ([0, 30, 45, 60, 72, 76, 80, 84, 88, 92, 96, 100],
       [0.746, 0.750, 0.762, 0.778, 0.800, 0.818, 0.834, 0.840, 0.844, 0.851, 0.864, 0.888])
COLUMNS = 160
# Its top edge runs in locks and its face in strands, or it met the hair above along a ruled line:
# (degrees across, how much) of each.
LOCKS = ((17.0, 0.008), (7.3, 0.004))
STRANDS = ((9.1, 0.0009), (5.7, 0.0007))
UNDER = 0.022, 0.0015  # a strip under its top edge and the hair above: how far up, how far off the skin
SIDE = 68  # from here on, over the ears, it takes the place of the hair instead of lying on it
THICK = 0.0062  # over the band (2 to 3 mm of hair) and its hem (up to 5)
EDGE = 0.05  # the share of its height over which it comes down to EDGE_THICK
FRONT = 0.05  # and of its width
EDGE_THICK = 0.0012
MEET = 0.45  # the share of its height over which it leaves the surface of the hair above it: no step there
SHREDS, SHREDS_FROM = 0.015, 0.827  # the torn hem's bits this near over the sheet, above this height, go
BRAIDS = 18, 41  # they hang between these degrees off straight back; elsewhere what is left under the sheet's edge goes
PATCH = 0.035  # the side of the square of plain hair, of the texture
LONG = 100  # the region map's red for hair_long, which no hat hides (fit_identity.REGION_IDS x 25)
TYPES = {5121: "u1", 5123: "<u2", 5125: "<u4", 5126: "<f4"}
WIDTH = {"SCALAR": 1, "VEC2": 2, "VEC3": 3, "VEC4": 4}


def picture(path):
    """The picture's red, green and blue, 0 to 255, its first row at the top, as glTF has v."""
    img = bpy.data.images.load(path)
    img.colorspace_settings.name = "Non-Color"
    w, h = img.size
    return np.array(img.pixels[:]).reshape(h, w, 4)[::-1, :, :3] * 255


def high(turn):
    turn = abs(turn)
    locks = sum(much * (1 - 2 * abs(np.sin(np.pi * turn / wide))) for wide, much in LOCKS)
    return np.interp(turn, *HIGH) + locks * np.clip((SIDE + 10 - turn) / 10, 0, 1)


def patch():
    """The corner (u, v) of a square of the texture that is all plain hair kept under a hat: the most
    even one, as light as the hair above it."""
    region = np.round(picture(HAIR + "_regions.png")[..., 0])
    good = (region == LONG) & (picture(HAIR + "_mask.png")[..., 0] > 250)
    n = good.shape[0]
    paint = picture(glob.glob(HAIR + "_Color_*.jpg")[0]).mean(2)
    pick = ((np.arange(n) + 0.5) * paint.shape[0] / n).astype(int)
    light = paint[np.ix_(pick, pick)]
    side = int(np.ceil(PATCH * n))

    def total(values):
        whole = np.pad(values.astype(float).cumsum(0).cumsum(1), ((1, 0), (1, 0)))
        return whole[side:, side:] - whole[:-side, side:] - whole[side:, :-side] + whole[:-side, :-side]

    mean = total(light) / side**2
    uneven = np.sqrt(np.maximum(total(light**2) / side**2 - mean**2, 0))
    like = np.median(light[(region > 0) & (region < LONG)])
    cost = np.where(total(good) > side**2 - 0.5, 2 * uneven + abs(mean - like), np.inf)
    y, x = np.unravel_index(cost.argmin(), cost.shape)
    if not np.isfinite(cost[y, x]):
        raise SystemExit("mend_braids: FAILED: no square of plain hair")
    print(f"mend_braids: hair of lightness {mean[y, x]:.0f} (that above: {like:.0f}), uneven by {uneven[y, x]:.0f}")
    return np.array([x, y]) / n


def sheet(hair):
    """`hair`: the piece's surface (a tree). The sheet's points, normals and triangles, and where each point lies on it (0 to 1, across and down)."""
    bpy.ops.import_scene.gltf(filepath=BASE)
    body = max((o for o in bpy.data.objects if o.type == "MESH"), key=lambda o: len(o.data.vertices))
    skin = BVHTree.FromPolygons([body.matrix_world @ v.co for v in body.data.vertices],
                                [tuple(p.vertices) for p in body.data.polygons])  # Blender's axes: Z up
    across, down = np.meshgrid(np.linspace(0, 1, COLUMNS), np.linspace(0, 1, ROWS))
    radius, height = np.zeros(across.shape), np.zeros(across.shape)
    turns = np.radians((across * 2 - 1) * RIM[0][-1])
    # How far out the hair above it is, at its top edge, the braids' roots evened away.
    above = []
    for turn in turns[0]:
        top = high(np.degrees(turn))
        way = Vector((-np.cos(turn), np.sin(turn), 0))
        far = [hair.ray_cast(Vector((AXIS_X, 0, top + up)) + way * 0.4, -way)[3] for up in (0.0, 0.004, 0.008)]
        far = [0.4 - f for f in far if f]
        above.append(np.median(far) if far else np.nan)
    above = np.array(above)
    known = ~np.isnan(above)
    above = np.interp(np.arange(COLUMNS), np.arange(COLUMNS)[known], above[known])
    above = np.array([np.median(above[max(0, i - 8):i + 9]) for i in range(COLUMNS)])
    above = np.convolve(np.pad(above, 6, "edge"), np.ones(13) / 13, "valid")
    # And at each height: the sheet stays over its torn hem, whose dents are bridged; the braids go over it.
    over = np.zeros(across.shape)
    for r, c in np.ndindex(across.shape):
        low = np.interp(np.degrees(abs(turns[r, c])), *RIM)
        way = Vector((-np.cos(turns[r, c]), np.sin(turns[r, c]), 0))
        top = high(np.degrees(turns[r, c]))
        far = hair.ray_cast(Vector((AXIS_X, 0, top + (low - top) * down[r, c])) + way * 0.4, -way)[3]
        over[r, c] = min(0.4 - far, above[c] + 0.004) if far and abs(np.degrees(turns[r, c])) < SIDE else 0.0
    def spread(a, pick, by=3):
        a = np.pad(a, by, "edge")
        return pick([np.roll(a, (i, j), (0, 1)) for i in range(-by, by + 1) for j in range(-by, by + 1)], axis=0)[by:-by, by:-by]
    over = spread(spread(spread(over, np.max), np.min), np.mean, 1)
    for at in np.ndindex(across.shape):
        low = np.interp(np.degrees(abs(turns[at])), *RIM)
        top = high(np.degrees(turns[at]))
        height[at] = top + (low - top) * down[at]
        way = Vector((-np.cos(turns[at]), np.sin(turns[at]), 0))
        far = skin.ray_cast(Vector((AXIS_X, 0, height[at])) + way * 0.4, -way)[3]
        inside = min(across[at] / FRONT, (1 - across[at]) / FRONT, (1 - down[at]) / EDGE)
        radius[at] = 0.4 - far + EDGE_THICK + (THICK - EDGE_THICK) * np.sin(min(inside, 1) * np.pi / 2)
        meet = np.clip(1 - down[at] / MEET, 0, 1) * min(inside, 1)
        meet = meet * meet * (3 - 2 * meet)
        radius[at] += (above[at[1]] + 0.0005 - radius[at]) * meet
        radius[at] += max(over[at] + 0.0008 - radius[at], 0) * min(4 * meet, 1)
        turn = np.degrees(turns[at])
        radius[at] += sum(much * np.sin(2 * np.pi * (turn / wide + 0.35 * down[at])) for wide, much in STRANDS) * min(inside, 1)
    # The strip: skin showed in specks where the hair above is torn along the sheet's top edge.
    lining, level = np.zeros((5, COLUMNS)), np.zeros((5, COLUMNS))
    for k, c in np.ndindex(lining.shape):
        way = Vector((-np.cos(turns[0, c]), np.sin(turns[0, c]), 0))
        level[k, c] = height[0, c] + UNDER[0] * (1 - 1.5 * k / 4)
        far = skin.ray_cast(Vector((AXIS_X, 0, level[k, c])) + way * 0.4, -way)[3]
        lining[k, c] = 0.4 - far + UNDER[1]
    radius, height = np.concatenate([lining, radius]), np.concatenate([level, height])
    turns, across, down = (np.concatenate([a[:5], a]) for a in (turns, across, down))
    points = np.stack([AXIS_X - np.cos(turns) * radius, height, -np.sin(turns) * radius], -1)
    along = np.gradient(points, axis=1)
    over = np.concatenate([np.gradient(points[:5], axis=0), np.gradient(points[5:], axis=0)])
    normals = np.cross(along, over)
    normals /= np.linalg.norm(normals, axis=2, keepdims=True)
    if (normals * (points - [AXIS_X, 0, 0]) * [1, 0, 1]).sum() < 0:
        normals = -normals
    # Its lower part is lit as if it hung straight: it goes in under the skull, and the ground's light drew it in waves.
    low = normals[5 + ROWS // 2:]
    low[..., 1] = np.maximum(low[..., 1], 0.0)
    low /= np.linalg.norm(low, axis=2, keepdims=True)
    k = np.arange((ROWS + 5) * COLUMNS).reshape(ROWS + 5, COLUMNS)
    own = np.arange(ROWS + 4) != 4  # the strip and the sheet are not joined
    a, b, c, d = (q[own].ravel() for q in (k[:-1, :-1], k[:-1, 1:], k[1:, 1:], k[1:, :-1]))
    faces = np.concatenate([np.stack([a, b, c], 1), np.stack([a, c, d], 1)])
    flat, up = points.reshape(-1, 3), normals.reshape(-1, 3)
    corner = flat[faces]
    if (np.cross(corner[:, 1] - corner[:, 0], corner[:, 2] - corner[:, 0]) * up[faces[:, 0]]).sum() < 0:
        faces = faces[:, ::-1]
    return flat, up, faces, np.stack([across.ravel(), down.ravel()], 1)


def main():
    path = HAIR + ".glb"
    data = open(path, "rb").read()
    size = struct.unpack("<I", data[12:16])[0]
    doc = json.loads(data[20:20 + size])
    blob = data[28 + size:]
    if doc["meshes"][0].get("extras", {}).get("mended"):
        print("mend_braids: done already")
        return
    prim = doc["meshes"][0]["primitives"][0]
    views = [blob[v.get("byteOffset", 0):v.get("byteOffset", 0) + v["byteLength"]] for v in doc["bufferViews"]]

    def read(index):
        a = doc["accessors"][index]
        return np.frombuffer(views[a["bufferView"]], TYPES[a["componentType"]]).reshape(-1, WIDTH[a["type"]])

    at = prim["attributes"]
    points = read(at["POSITION"])
    old = read(prim["indices"]).reshape(-1, 3)
    new, normals, faces, where = sheet(BVHTree.FromPolygons([Vector((p[0], -p[2], p[1])) for p in points.tolist()], old.tolist()))
    cloth = BVHTree.FromPolygons([Vector(p) for p in new.tolist()], [f for f in faces.tolist() if min(f) >= 5 * COLUMNS])
    keep = []
    for tri in old:
        c = Vector(points[tri].mean(0).tolist())
        at_, normal, _, _ = cloth.find_nearest(c)
        turn = np.degrees(abs(np.arctan2(c.z, AXIS_X - c.x)))
        top = points[tri][:, 1].max()  # those the sheet's top edge meets stay, or skin shows along it
        beside = not BRAIDS[0] < turn < BRAIDS[1]
        torn = (SHREDS_FROM < c.y or beside) and turn < SIDE - 4 and (c - at_).dot(normal) < SHREDS
        scrap = SIDE - 4 <= turn < (108 if c.y > 0.862 else 125) and c.y > 0.78
        low = np.interp(turn, *RIM)
        under = turn < SIDE and not BRAIDS[0] < turn < BRAIDS[1] and low - 0.04 < c.y < low + 0.02
        under = under or turn < SIDE and low - 0.012 < c.y < low + 0.02 and (c - at_).dot(normal) < 0.0025
        keep.append(not under and not ((torn or scrap) and top < high(turn) - (0.004 if torn else 0.0)))
    print(f"mend_braids: {len(keep) - sum(keep)} faces of the torn hem taken out")
    tree = KDTree(len(points))
    for k, p in enumerate(points.tolist()):
        tree.insert(p, k)
    tree.balance()
    beside = [tree.find(p)[1] for p in new.tolist()]
    more = {
        at["POSITION"]: new, at["NORMAL"]: normals, at["TEXCOORD_0"]: patch() + PATCH * (0.05 + where * [0.9, 0.6]),
        at["JOINTS_0"]: read(at["JOINTS_0"])[beside], at["WEIGHTS_0"]: read(at["WEIGHTS_0"])[beside],
        prim["indices"]: (faces + len(points)).reshape(-1, 1),
    }
    for index, rows in more.items():
        a, had = doc["accessors"][index], read(index)
        if index == prim["indices"]:
            had = had.reshape(-1, 3)[keep].reshape(-1, 1)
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
    doc["meshes"][0]["extras"] = {"mended": True}
    text = json.dumps(doc, separators=(",", ":")).encode()
    text += b" " * (-len(text) % 4)
    body = struct.pack("<I4s", len(text), b"JSON") + text + struct.pack("<I4s", len(blob), b"BIN\0") + blob
    open(path, "wb").write(struct.pack("<4sII", b"glTF", 2, 12 + len(body)) + body)
    print(f"mend_braids: {len(new)} vertices of clean hair at the nape")


main()
