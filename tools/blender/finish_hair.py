"""Finishes the hair that stopped above the temples (topknot, braids), on its built GLB (run again after a
rebuild, the braids' after mend_braids.py; a second run changes nothing):

    blender -b --factory-startup -P tools/blender/finish_hair.py

Bare skin parted it from the beard's sideburns, which stood alone on the temple once the hat was off. On each
side a lock is laid on male_v3's skin, from inside the hair down over the sideburn's end (finish_beards.SHAPE);
without a beard it is his own sideburn. It is painted from a patch of the hair above the brim line, so a hat
that covers that covers it too. Axes and units as finish_beards.py.
"""

import json
import os
import sys

import numpy as np

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from finish_beards import PATCH, picture, strip, write  # noqa: E402
from finish_beards import patch as plain  # noqa: E402
from make_moustache import ROOT, face, load, names  # noqa: E402

BASE = os.path.join(ROOT, "godot/models/bases/male_v3")
LONG = 100  # the region map's red for hair_long, which no hat hides (fit_identity.REGION_IDS x 25)
# The lock, as finish_beards.SHAPE: by height, its back edge, its front edge, and how thick it is.
LOCKS = {
    "hair_topknot": np.array([
        (0.836, 0.010, 0.030, 0.0008),
        (0.842, 0.004, 0.038, 0.0050),
        (0.852, 0.000, 0.042, 0.0078),
        (0.866, -0.004, 0.045, 0.0092),
        (0.880, -0.014, 0.052, 0.0098),
        (0.895, -0.028, 0.062, 0.0100),
        (0.910, -0.040, 0.070, 0.0090),
        (0.922, -0.045, 0.072, 0.0060),
    ]),
    "hair_braids": np.array([
        (0.836, 0.010, 0.030, 0.0008),
        (0.842, 0.002, 0.038, 0.0050),
        (0.852, -0.008, 0.042, 0.0078),
        (0.866, -0.024, 0.045, 0.0095),
        (0.880, -0.031, 0.052, 0.0105),
        (0.895, -0.033, 0.060, 0.0105),
        (0.908, -0.032, 0.062, 0.0090),
        (0.918, -0.030, 0.060, 0.0060),
    ]),
}


def frame(doc, flesh):
    """How the skinned meshes' space goes to that of `doc`: (matrix, offset). A rigid piece is in metres about
    the head's joint, facing +Z (fit_pieces.write_rigid)."""
    if doc.get("skins"):
        return np.eye(3), np.zeros(3)
    base, get = load(os.path.join(BASE, "male_v3.glb"))
    bind = get(base["skins"][0]["inverseBindMatrices"]).reshape(-1, 4, 4).transpose(0, 2, 1)[names(base).index("Head")]
    scale = json.load(open(os.path.join(BASE, "clips.json")))["height_m"] / np.ptp(flesh[:, 1])
    turn = scale * np.array([[0, 0, -1], [0, 1, 0], [1, 0, 0]])
    return turn, -turn @ np.linalg.inv(bind.astype(float))[:3, 3]


def main():
    flesh, skin, _ = face()
    flesh = np.array(flesh)
    for hair, shape in LOCKS.items():
        piece = os.path.join(ROOT, "godot/models/parts/hair", hair)
        doc, get = load(piece + ".glb")
        if doc["meshes"][0].get("extras", {}).get("locks"):
            print(f"finish_hair: {hair}: done already")
            continue
        prim = doc["meshes"][0]["primitives"][0]
        at = prim["attributes"]
        turn, off = frame(doc, flesh)
        place = (get(at["POSITION"]) - off) @ np.linalg.inv(turn).T
        near = (place[:, 1] < 0.93) & (place[:, 1] > 0.88) & (abs(place[:, 0] - 0.03) < 0.04)
        if not near.any():
            raise SystemExit(f"finish_hair: FAILED: {hair}: no hair at the temples")
        spots = get(at["TEXCOORD_0"])[near]
        region = np.round(picture(piece + "_regions.png")[..., 0])
        corner = plain(piece, spots, (region > 0) & (region != LONG))
        sides = [strip(skin, side, shape) for side in (1, -1)]
        new, normals, where = (np.concatenate([s[k] for s in sides]) for k in (0, 1, 3))
        faces = np.concatenate([sides[0][2], sides[1][2] + len(sides[0][0])]) + len(place)
        assert len(place) + len(new) < 65536
        way = turn / np.cbrt(np.linalg.det(turn))
        more = {
            at["POSITION"]: new @ turn.T + off, at["NORMAL"]: normals @ way.T,
            at["TEXCOORD_0"]: corner + PATCH * (0.05 + 0.9 * where), prim["indices"]: faces.reshape(-1, 1),
        }
        if "JOINTS_0" in at:
            more[at["JOINTS_0"]] = np.tile([names(doc).index("Head"), 0, 0, 0], (len(new), 1))
            more[at["WEIGHTS_0"]] = np.tile([1.0, 0, 0, 0], (len(new), 1))
        doc["meshes"][0].setdefault("extras", {})["locks"] = True
        write(piece, doc, {}, more)
        print(f"finish_hair: {hair}: {len(new)} vertices more")


if __name__ == "__main__":
    main()
