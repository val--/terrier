"""Models the handlebar moustache (moustache_handlebar): the one cut from Tripo's sheet was two torn halves a
finger apart, bare skin under the nose between them, their hooks not alike.

    blender -b --factory-startup -P tools/blender/make_moustache.py

Two lobes that meet under the nose, mirrored: each is swept along CURVE, laid on male_v3's skin, full by
the nose, thin along the cheek, its tip curled up; its section is grooved in strands that run along it. One
material, `moustache`, tinted by the beard colour, no texture (as the eyebrows). It is written into the
piece's own GLB, whose skeleton it keeps, and skinned to the face under it, point by
point, so that it follows the mouth. Axes of the skinned mesh: X forward, Y up, Z to his right, model units.
"""

import json
import os
import struct

import numpy as np
from mathutils import Vector
from mathutils.bvhtree import BVHTree

ROOT = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
BASE = os.path.join(ROOT, "godot/models/bases/male_v3/male_v3.glb")
PIECE = os.path.join(ROOT, "godot/models/parts/moustache/moustache_handlebar.glb")
# Full enough to come out past the nose, which hid it from above. Its middle line, from under the nose to the tip: out to his side, height, half its height, half its thickness.
CURVE = np.array([
    (-0.003, 0.7120, 0.0110, 0.0180),
    (0.012, 0.7120, 0.0165, 0.0270),
    (0.028, 0.7110, 0.0215, 0.0320),
    (0.045, 0.7070, 0.0210, 0.0310),
    (0.062, 0.7030, 0.0175, 0.0260),
    (0.079, 0.7020, 0.0135, 0.0200),
    (0.094, 0.7070, 0.0100, 0.0150),
    (0.104, 0.7170, 0.0078, 0.0115),
    (0.107, 0.7290, 0.0058, 0.0085),
    (0.102, 0.7385, 0.0040, 0.0055),
    (0.094, 0.7415, 0.0018, 0.0022),
])
SUNK = 0.25  # the share of its thickness that lies in the skin
ALONG, ROUND = 56, 40
STRANDS, GROOVE = 8, 0.075  # round it, and how deep, a share of its section
TWIST = 0.9  # radians they turn on the way to the tip
NEAR = 4  # the skin's vertices a point moves with
BONES = ("Jaw", "L_MouthCorner", "R_MouthCorner")  # the rest goes to the head
TYPES = {5121: "u1", 5123: "<u2", 5125: "<u4", 5126: "<f4"}
WIDTH = {"SCALAR": 1, "VEC2": 2, "VEC3": 3, "VEC4": 4, "MAT4": 16}


def load(path):
    data = open(path, "rb").read()
    size = struct.unpack("<I", data[12:16])[0]
    doc, blob = json.loads(data[20:20 + size]), data[28 + size:]

    def read(index):
        a = doc["accessors"][index]
        start = doc["bufferViews"][a["bufferView"]].get("byteOffset", 0) + a.get("byteOffset", 0)
        width = WIDTH[a["type"]]
        return np.frombuffer(blob, TYPES[a["componentType"]], a["count"] * width, start).reshape(-1, width)

    return doc, read


def names(doc):
    return [doc["nodes"][k]["name"] for k in doc["skins"][0]["joints"]]


def smooth(rows, count):
    """A Catmull-Rom curve through `rows`, `count` points of it."""
    whole = np.concatenate([[2 * rows[0] - rows[1]], rows, [2 * rows[-1] - rows[-2]]])
    out = []
    for t in np.linspace(0, len(rows) - 1, count):
        k = min(int(t), len(rows) - 2)
        a, b, c, d = whole[k:k + 4]
        f = t - k
        out.append(0.5 * (2 * b + (c - a) * f + (2 * a - 5 * b + 4 * c - d) * f**2 + (3 * b - a - 3 * c + d) * f**3))
    return np.array(out)


def lobe(skin, curve=CURVE):
    """His right lobe: its points (ALONG x ROUND) and its middle line on the skin."""
    line = smooth(curve, ALONG)
    middle, out = [], []
    for z, y, _, _ in line:
        hit, normal, _, _ = skin.ray_cast(Vector((1, min(y, 0.7155), z)), Vector((-1, 0, 0)))
        middle.append([hit.x, y, z])
        out.append(normal if normal.x > 0 else -normal)
    middle, out = np.array(middle), np.array([n[:] for n in out])
    for _ in range(6):  # not every fold of the lip
        middle[1:-1, 0] = (middle[:-2, 0] + 2 * middle[1:-1, 0] + middle[2:, 0]) / 4
        out[1:-1] = (out[:-2] + 2 * out[1:-1] + out[2:]) / 4
    out /= np.linalg.norm(out, axis=1, keepdims=True)
    ways = np.gradient(middle, axis=0)
    ways /= np.linalg.norm(ways, axis=1, keepdims=True)
    points = np.zeros((ALONG, ROUND, 3))
    for k in range(ALONG):
        off = out[k] - ways[k] * out[k].dot(ways[k])
        off /= np.linalg.norm(off)
        up = np.cross(ways[k], off)
        tall, thick = line[k, 2:]
        middle[k] += off * thick * (1 - 2 * SUNK)
        turn = np.linspace(0, 2 * np.pi, ROUND, endpoint=False)
        strand = np.abs(np.sin(0.5 * STRANDS * (turn + TWIST * k / ALONG)))
        size = 1 - GROOVE * (1 - strand) ** 2 * 2
        points[k] = middle[k] + np.outer(np.cos(turn) * size * thick, off) + np.outer(np.sin(turn) * size * tall, up)
    return points, middle


def face():
    """male_v3's skin: its points, a tree of it, and each point's share of BONES."""
    base, read = load(BASE)
    body = max((p for m in base["meshes"] for p in m["primitives"]), key=lambda p: base["accessors"][p["attributes"]["POSITION"]]["count"])
    at = body["attributes"]
    flesh = read(at["POSITION"])
    joints, weights, theirs = read(at["JOINTS_0"]), read(at["WEIGHTS_0"]), names(base)
    share = np.stack([(weights * (joints == theirs.index(b))).sum(1) for b in BONES], 1)
    return flesh, BVHTree.FromPolygons(flesh.tolist(), read(body["indices"]).reshape(-1, 3).tolist()), share


def follow(points, flesh, share):
    """Each point's share of BONES: that of the skin nearest to it."""
    held = np.zeros((len(points), len(BONES)))
    for k, p in enumerate(points):
        far = np.linalg.norm(flesh - p, axis=1)
        near = np.argpartition(far, NEAR)[:NEAR]
        pull = 1 / np.maximum(far[near], 1e-4) ** 2
        held[k] = (share[near] * pull[:, None]).sum(0) / pull.sum()
    return held


def moustache(points, middle, flesh, share):
    """Both sides of a moustache from `lobe`'s: positions, normals, triangles, shares of BONES and the head."""
    held = follow(points.reshape(-1, 3), flesh, share).reshape(ALONG, ROUND, -1)
    for _ in range(2):
        held[1:-1] = (held[:-2] + 2 * held[1:-1] + held[2:]) / 4
    held = held.reshape(-1, len(BONES))

    ring = np.arange(ROUND)
    quads = [(k * ROUND + ring, k * ROUND + (ring + 1) % ROUND, (k + 1) * ROUND + (ring + 1) % ROUND, (k + 1) * ROUND + ring)
             for k in range(ALONG - 1)]
    faces = np.concatenate([np.concatenate([np.stack([a, b, c], 1), np.stack([a, c, d], 1)]) for a, b, c, d in quads])
    tip = np.stack([np.full(ROUND - 2, (ALONG - 1) * ROUND), (ALONG - 1) * ROUND + ring[1:-1], (ALONG - 1) * ROUND + ring[2:]], 1)
    faces = np.concatenate([faces, tip])
    flat = points.reshape(-1, 3)
    up = np.zeros_like(flat)
    corner = flat[faces]
    for k in range(3):
        np.add.at(up, faces[:, k], np.cross(corner[:, 1] - corner[:, 0], corner[:, 2] - corner[:, 0]))
    up /= np.linalg.norm(up, axis=1, keepdims=True)
    if (up * (flat - np.repeat(middle, ROUND, 0))).sum() < 0:
        up, faces = -up, faces[:, ::-1]
    mirror = np.array([1, 1, -1])
    positions = np.concatenate([flat, flat * mirror])
    normals = np.concatenate([up, up * mirror])
    faces = np.concatenate([faces, faces[:, ::-1] + len(flat)])
    shares = np.concatenate([held, held[:, [0, 2, 1]]])
    shares = np.concatenate([shares, 1 - shares.sum(1, keepdims=True)], 1).astype("<f4")
    return positions, normals, faces, shares


def main():
    flesh, skin, share = face()
    positions, normals, faces, shares = moustache(*lobe(skin), flesh, share)
    doc, own = load(PIECE)
    bones = names(doc)
    which = np.tile([bones.index(b) for b in (*BONES, "Head")], (len(shares), 1)).astype("u1")
    assert shares.min() >= 0 and len(positions) < 65536

    parts, accessors, views = [], [], []

    def add(rows, kind, target=None):
        code = {"f4": 5126, "u1": 5121, "u2": 5123}[rows.dtype.str[1:]]
        views.append({"buffer": 0, "byteOffset": sum(map(len, parts)), "byteLength": rows.nbytes, **({"target": target} if target else {})})
        accessors.append({"bufferView": len(views) - 1, "componentType": code, "count": len(rows), "type": kind})
        parts.append(rows.tobytes() + b"\0" * (-rows.nbytes % 4))
        return len(accessors) - 1

    binds = own(doc["skins"][0]["inverseBindMatrices"])
    place = add(positions.astype("<f4"), "VEC3", 34962)
    accessors[place]["min"], accessors[place]["max"] = (f(positions.astype("<f4"), 0).tolist() for f in (np.min, np.max))
    attributes = {"POSITION": place, "NORMAL": add(normals.astype("<f4"), "VEC3", 34962),
                  "JOINTS_0": add(which, "VEC4", 34962), "WEIGHTS_0": add(shares, "VEC4", 34962)}
    doc["meshes"] = [{"name": "moustache_handlebar", "primitives": [
        {"attributes": attributes, "indices": add(faces.astype("<u2").reshape(-1, 1), "SCALAR", 34963), "material": 0}]}]
    doc["skins"][0]["inverseBindMatrices"] = add(binds, "MAT4")
    doc["materials"] = [{"doubleSided": True, "name": "moustache", "pbrMetallicRoughness": {
        "baseColorFactor": [0.32, 0.30, 0.29, 1], "metallicFactor": 0, "roughnessFactor": 0.8}}]
    for gone in ("textures", "images", "samplers"):
        doc.pop(gone, None)
    doc["accessors"], doc["bufferViews"] = accessors, views
    blob = b"".join(parts)
    doc["buffers"] = [{"byteLength": len(blob)}]
    text = json.dumps(doc, separators=(",", ":")).encode()
    text += b" " * (-len(text) % 4)
    whole = struct.pack("<I4s", len(text), b"JSON") + text + struct.pack("<I4s", len(blob), b"BIN\0") + blob
    open(PIECE, "wb").write(struct.pack("<4sII", b"glTF", 2, 12 + len(whole)) + whole)
    print(f"make_moustache: {len(positions)} vertices, {len(faces)} triangles, half as wide as {positions[:, 2].max():.3f}")


if __name__ == "__main__":
    main()
