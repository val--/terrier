"""Takes the strand off the nose of the braided beard: Tripo drew its moustache as one piece going
over the nose's bridge. Works on the built GLB, with any Python 3 (run again after a rebuild by
fit_identity.py; a second run changes nothing):

    python tools/blender/trim_beard.py [godot/models/parts/beard/beard_braided.glb]

The triangles of the strand go; what is left of the moustache under the nostrils is flattened to
their height, and its cut ends sink beside the nose. Positions are the skinned mesh's: X forward, Y up, model units.
"""

import json
import os
import struct
import sys

BRIDGE = 0.045  # half the strand's width across the nose
STRAND_FROM = 0.735  # the strand is what is above this, over the nose
NOSTRILS = 0.752  # the moustache's height beside the nose (as beard_forked's and beard_short's)
BESIDE = 0.078  # how far from the middle that holds
KEEP = 0.12  # of what stood higher
SUNK, ENDS = 0.022, 0.066  # how far back the cut ends go, and how far from the middle that starts

ROOT = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
TYPES = {5121: "B", 5123: "H", 5125: "I", 5126: "f"}
WIDTH = {"SCALAR": 1, "VEC3": 3}


def main():
    path = sys.argv[1] if len(sys.argv) > 1 else os.path.join(ROOT, "godot/models/parts/beard/beard_braided.glb")
    data = open(path, "rb").read()
    size = struct.unpack("<I", data[12:16])[0]
    doc = json.loads(data[20:20 + size])
    head = data[20 + size:28 + size]
    blob = bytearray(data[28 + size:])

    def read(index):
        a = doc["accessors"][index]
        view = doc["bufferViews"][a["bufferView"]]
        n = WIDTH[a["type"]]
        at = view.get("byteOffset", 0) + a.get("byteOffset", 0)
        fmt = f"<{a['count'] * n}{TYPES[a['componentType']]}"
        flat = struct.unpack_from(fmt, blob, at)
        return a, at, [flat[i:i + n] for i in range(0, len(flat), n)]

    prim = doc["meshes"][0]["primitives"][0]
    pa, pat, points = read(prim["attributes"]["POSITION"])
    ia, iat, index = read(prim["indices"])
    flat = [i[0] for i in index]
    strand = {i for i, (x, y, z) in enumerate(points) if x > 0 and abs(z) < BRIDGE and y > STRAND_FROM}
    kept = []
    for t in range(0, len(flat), 3):
        tri = flat[t:t + 3]
        if not strand.intersection(tri):
            kept += tri
    lowered = 0
    for i, (x, y, z) in enumerate(points):
        if x > 0 and BRIDGE <= abs(z) < BESIDE and y > NOSTRILS + 0.004:
            y = NOSTRILS + min((y - NOSTRILS) * KEEP, 0.004)
            x -= SUNK * max((ENDS - abs(z)) / (ENDS - BRIDGE), 0.0)
            struct.pack_into("<3f", blob, pat + 12 * i, x, y, z)
            lowered += 1
    struct.pack_into(f"<{len(kept)}{TYPES[ia['componentType']]}", blob, iat, *kept)
    ia["count"] = len(kept)
    used = [struct.unpack_from("<3f", blob, pat + 12 * i) for i in range(len(points))]
    pa["min"], pa["max"] = ([f(p[k] for p in used) for k in range(3)] for f in (min, max))
    text = json.dumps(doc, separators=(",", ":")).encode()
    text += b" " * (-len(text) % 4)
    body = struct.pack("<I4s", len(text), b"JSON") + text + head + blob
    open(path, "wb").write(struct.pack("<4sII", b"glTF", 2, 12 + len(body)) + body)
    print(f"trim_beard: {(len(flat) - len(kept)) // 3} triangles off the nose, {lowered} vertices lowered: {path}")


if __name__ == "__main__":
    main()
