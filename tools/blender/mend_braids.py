"""Gives the braids (hair_braids) clean hair at the nape: Tripo painted the band under the outer hair's
torn hem dark, with streaks of skin, which under a hat looked like a hole in the skull. Works on the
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
HIGH, ROWS = 0.862, 26  # the sheet's top, under a hat's brim, and its rows
# Its lower edge, by the degrees off straight back: along the hair's own rim, rising to the ears.
RIM = ([0, 30, 45, 60, 72], [0.746, 0.750, 0.762, 0.778, 0.797])
COLUMNS = 56
THICK = 0.0062  # over the band (2 to 3 mm of hair) and its hem (up to 5)
EDGE = 0.12  # the share of the sheet over which it comes down to EDGE_THICK
EDGE_THICK = 0.0012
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


def sheet():
    """The sheet's points, normals and triangles, and where each point lies on it (0 to 1, across and down)."""
    bpy.ops.import_scene.gltf(filepath=BASE)
    body = max((o for o in bpy.data.objects if o.type == "MESH"), key=lambda o: len(o.data.vertices))
    skin = BVHTree.FromPolygons([body.matrix_world @ v.co for v in body.data.vertices],
                                [tuple(p.vertices) for p in body.data.polygons])  # Blender's axes: Z up
    across, down = np.meshgrid(np.linspace(0, 1, COLUMNS), np.linspace(0, 1, ROWS))
    radius, height = np.zeros(across.shape), np.zeros(across.shape)
    turns = np.radians((across * 2 - 1) * RIM[0][-1])
    for at in np.ndindex(across.shape):
        low = np.interp(np.degrees(abs(turns[at])), *RIM)
        height[at] = HIGH + (low - HIGH) * down[at]
        way = Vector((-np.cos(turns[at]), np.sin(turns[at]), 0))
        far = skin.ray_cast(Vector((AXIS_X, 0, height[at])) + way * 0.4, -way)[3]
        inside = min(across[at], 1 - across[at], down[at], 1 - down[at]) / EDGE
        radius[at] = 0.4 - far + EDGE_THICK + (THICK - EDGE_THICK) * np.sin(min(inside, 1) * np.pi / 2)
    points = np.stack([AXIS_X - np.cos(turns) * radius, height, -np.sin(turns) * radius], -1)
    along, over = np.gradient(points, axis=1), np.gradient(points, axis=0)
    normals = np.cross(along, over)
    normals /= np.linalg.norm(normals, axis=2, keepdims=True)
    if (normals * (points - [AXIS_X, 0, 0]) * [1, 0, 1]).sum() < 0:
        normals = -normals
    k = np.arange(ROWS * COLUMNS).reshape(ROWS, COLUMNS)
    a, b, c, d = (q.ravel() for q in (k[:-1, :-1], k[:-1, 1:], k[1:, 1:], k[1:, :-1]))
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
    new, normals, faces, where = sheet()
    tree = KDTree(len(points))
    for k, p in enumerate(points.tolist()):
        tree.insert(p, k)
    tree.balance()
    beside = [tree.find(p)[1] for p in new.tolist()]
    more = {
        at["POSITION"]: new, at["NORMAL"]: normals, at["TEXCOORD_0"]: patch() + PATCH * (0.05 + 0.9 * where),
        at["JOINTS_0"]: read(at["JOINTS_0"])[beside], at["WEIGHTS_0"]: read(at["WEIGHTS_0"])[beside],
        prim["indices"]: (faces + len(points)).reshape(-1, 1),
    }
    for index, rows in more.items():
        a, old = doc["accessors"][index], read(index)
        whole = np.concatenate([old, rows.astype(old.dtype)])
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
