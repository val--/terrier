"""Keeps the skin under a collar, and the collar, still when the head turns, on male_v3's built GLB and
the outfits' (run again after a rebuild of one; a
second run changes nothing):

    blender -b --factory-startup -P tools/blender/finish_neck.py

The throat was bound to the jaw down to the chest, and collars to the head but not the jaw (make_clothes.py
`steady`): as he looked aside its skin, dark red under the chin, came out through the shirt. Below the neck's line
(base_masks.py NECK_LINE) what it owed the head goes to the chest, and less and less of it up to FADE above; all of what cloth did. Only the weights change, in
place. And the throat was painted near black red, as if for ever in the chin's shadow: over a collar it read as a red
scarf. It is brought back to the skin beside it (PAINT), the light making its own shadow. Axes of the skinned mesh: X forward, Y up, Z to his right, model units.
"""

import glob
import json
import os
import struct
import sys

import bpy
import numpy as np

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from base_masks import NECK_LINE, NECK_X, triangle_texels  # noqa: E402
from make_moustache import BASE, ROOT, TYPES, load, names  # noqa: E402

FADE = 0.045
# How much of the way the throat's paint goes to PAINT_TO (0 to 255); it fades out ahead of the throat, on to the chin.
PAINT = 0.8
PAINT_TO = (212, 138, 102)
PAINT_AHEAD = (0.095, 0.130)
PAINT_UP = (0.655, 0.700)
PAINT_DOWN = (0.55, 0.58)
CHEST = "Spine02"
KEEP = ("Spine", "Waist", "Clavicle", "Upperarm", "Forearm", "Hand", "Hip", "Pelvis", "BoneRoot", "ElbowShare")


def finish(path):
    doc, get = load(path)
    name = os.path.basename(path)
    if doc["meshes"][0].get("extras", {}).get("neck"):
        print(f"finish_neck: {name}: done already")
        return
    bones = names(doc)
    change, changed = {}, 0
    for mesh in doc["meshes"]:
        for prim in mesh["primitives"]:
            at = prim["attributes"]
            if "JOINTS_0" in at and at["JOINTS_0"] not in change:
                joints, weights, many = settle(get, at, bones, path != BASE)
                change |= {at["JOINTS_0"]: joints, at["WEIGHTS_0"]: weights}
                changed += many
    if path == BASE:
        paint(doc, get)
    write(path, doc, change)
    print(f"finish_neck: {name}: {changed} vertices let go of the head")


def settle(get, at, bones, cloth):
    """The joints and weights of the vertices of `at`, and how many changed."""
    place, joints = get(at["POSITION"]), get(at["JOINTS_0"]).copy()
    weights = get(at["WEIGHTS_0"]).copy()
    chest = bones.index(CHEST)
    heads = np.array([not any(k in b for k in KEEP) for b in bones])
    over = place[:, 1] - (NECK_LINE[0] + NECK_LINE[1] * (place[:, 0] - NECK_X))
    t = np.clip(over / FADE, 0, 1)
    held = np.where(place[:, 1] > 0.5, 1.0 if cloth else 1 - t * t * (3 - 2 * t), 0)
    changed = 0
    for k in np.flatnonzero(held > 1e-3):
        share = {}
        for bone, weight in zip(joints[k].tolist(), weights[k].astype(float).tolist()):
            share[bone] = share.get(bone, 0.0) + weight
        lost = {b: w * held[k] for b, w in share.items() if w > 0 and heads[b]}
        if sum(lost.values()) < 1e-3:
            continue
        for bone, weight in lost.items():
            share[bone] -= weight
        share[chest] = share.get(chest, 0.0) + sum(lost.values())
        best = sorted(share.items(), key=lambda e: -e[1])[:4]
        whole, total = sum(w for _, w in best), weights[k].astype(float).sum()
        best += [(0, 0.0)] * (4 - len(best))
        joints[k] = [b for b, _ in best]
        weights[k] = [w / whole * total for _, w in best]
        changed += 1
    return joints, weights, changed


def paint(doc, get):
    """The throat's texels, lighter, in the skin's picture."""
    prim = doc["meshes"][0]["primitives"][0]
    at = prim["attributes"]
    place, spots = get(at["POSITION"]), get(at["TEXCOORD_0"])
    faces = get(prim["indices"]).reshape(-1, 3).astype(int)
    path = glob.glob(BASE[:-4] + "_Color_*.jpg")[0]
    img = bpy.data.images.load(path)
    img.colorspace_settings.name = "Non-Color"
    size = img.size[0]
    pixels = np.array(img.pixels[:], dtype=np.float32).reshape(size, size, 4)

    def ease(value, a, b):
        t = np.clip((value - a) / (b - a), 0, 1)
        return t * t * (3 - 2 * t)

    much = np.zeros((size, size), dtype=np.float32)
    near = (place[:, 1] > PAINT_DOWN[0]) & (place[:, 1] < PAINT_UP[1]) & (place[:, 0] > -0.06)
    for face in faces[near[faces].any(1)]:
        uv = spots[face] * (1, -1) + (0, 1)
        texels = triangle_texels(uv, size)
        if texels is None:
            continue
        area, inside, l0, l1 = texels
        a, b, c = place[face]
        p = l0[..., None] * a + l1[..., None] * b + (1 - l0 - l1)[..., None] * c
        w = (1 - ease(p[..., 0], *PAINT_AHEAD)) * (1 - ease(p[..., 1], *PAINT_UP)) * ease(p[..., 1], *PAINT_DOWN)
        w *= ease(p[..., 0], -0.05, 0.0)
        much[area] = np.maximum(much[area], np.where(inside, w, 0))
    for _ in range(3):  # over the seams
        round_ = np.max([np.roll(much, s, a) for s, a in ((1, 0), (-1, 0), (1, 1), (-1, 1))], axis=0)
        much = np.where(much > 0, much, round_)
    to = np.array(PAINT_TO) / 255
    short = np.maximum(to - pixels[..., :3], 0)  # never darker
    pixels[..., :3] += short * (PAINT * much)[..., None]
    img.pixels = pixels.ravel()
    img.file_format = "JPEG"
    img.save(filepath=path, quality=95)
    print(f"finish_neck: {int((much > 0.01).sum())} texels of the throat lighter")


def write(path, doc, change):
    """The GLB again, the rows of the accessors of `change` replaced, their place and size the same."""
    data = open(path, "rb").read()
    blob = bytearray(data[28 + struct.unpack("<I", data[12:16])[0]:])
    for index, rows in change.items():
        a = doc["accessors"][index]
        start = doc["bufferViews"][a["bufferView"]].get("byteOffset", 0) + a.get("byteOffset", 0)
        part = rows.astype(TYPES[a["componentType"]]).tobytes()
        blob[start:start + len(part)] = part
    doc["meshes"][0].setdefault("extras", {})["neck"] = True
    text = json.dumps(doc, separators=(",", ":")).encode()
    text += b" " * (-len(text) % 4)
    whole = struct.pack("<I4s", len(text), b"JSON") + text + struct.pack("<I4s", len(blob), b"BIN\0") + bytes(blob)
    open(path, "wb").write(struct.pack("<4sII", b"glTF", 2, 12 + len(whole)) + whole)


for glb in [BASE, *sorted(glob.glob(os.path.join(ROOT, "godot/models/parts/outfit/*.glb")))]:
    finish(glb)
