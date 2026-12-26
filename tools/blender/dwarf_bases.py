"""The dwarf bases build_dwarf.py and check_dwarf.py know: where each one's Tripo download is,
where its build goes, and the constants that depend on its body. Everything else (the clips'
timing, the poses, the IK) is shared. Paths are relative to the repository root.

    blender -b --factory-startup -P tools/blender/build_dwarf.py -- --base male_v3

Without `--base` the scripts build and check `legacy`, the game's miner.
"""

BASES = {
    # The game's miner (godot/dwarf_view.gd): helmet, beard and clothes in one mesh, fists.
    "legacy": {
        "source": "assets/characters/dwarf/source/04-retarget/model.glb",
        "out_glb": "godot/models/dwarf.glb",
        "out_clips": "godot/models/dwarf_clips.json",
        "clips_about": "Written by tools/blender/build_dwarf.py; read by godot/dwarf_view.gd.",
        # Where the pickaxe's grip is: "mesh" = the centre of the right fist's vertices (those
        # below `below_y` and more than `past_wrist` beyond the real wrist), at rest.
        "grip": {"from": "mesh", "below_y": -0.33, "past_wrist": 0.015, "min_vertices": 50},
        # The bone that carries R_Tool (and, mirrored, the left fist): Tripo skinned this
        # dwarf's right hand to R_Forearm.
        "tool_parent": "R_Forearm",
        # No finger bones to curl: the fists are modelled closed.
        "finger_curl": None,
        # Leaves Tripo's idle and walk feet as they are (the right toes dip 9 mm under the
        # floor in idle, 22 mm in walk; the game's view has always shown them so).
        "floor_feet": False,
        # climb_up: the fists on the ledge, model units (forward of the start cell's centre,
        # either side of the hips, above the ledge's top).
        "climb_grab": {"forward": 0.435, "side": 0.21, "above_top": 0.055},
        # Ramp cycles: how far a planted foot slides back per step, model units.
        "ramp_stride": {"up": 0.30, "down": 0.28},
        # Builds and checks the `ladder` loop (build_dwarf.ladder_keys).
        "ladder": True,
        # check_dwarf: the hand region of the rest mesh (|y| above, z below), for the printout.
        "check_hands": {"abs_y_above": 0.33, "z_below": 0.52},
        # Haulers (build_dwarf.carry_keys), model units: the item's centre on the right shoulder
        # (forward, out to his right from the body's middle, up), resting on its top (0.63 up
        # 0.20 to 0.26 out, behind the beard; further out the arm falls away, so the item
        # overhangs there, over the holding arm) and at least check_dwarf CARRY_CLEAR from the
        # head, helmet and beard (0.16 out from 0.68 up in front, 0.13 behind); the right fist
        # from it (forward, out, up: behind under the stone, under the log in front of the
        # shoulder) and the elbow's bend direction. Tripo skinned the whole right arm below the
        # shoulder to R_Forearm, so the arm stays straight and only swings at the shoulder: the
        # stone's fist reaches back, which hides the arm behind the body from the front.
        "carry": {
            "stone": {"at": (-0.14, 0.29, 0.695), "fist": (-0.10, 0.0, -0.065), "elbow": (-0.5, 0.0, -1)},
            "log": {"at": (-0.14, 0.30, 0.72), "fist": (0.17, -0.01, -0.114), "elbow": (0.2, -0.5, -1)},
        },
    },
    # Modular male base v3 (assets/characters/dwarf-male-v3): bald, briefs, bare open hands with
    # five weighted fingers; godot/models/bases/male_v3/base.json puts it in the creator.
    "male_v3": {
        "source": "assets/characters/dwarf-male-v3/source/04-retarget/model.glb",
        "out_glb": "godot/models/bases/male_v3/male_v3.glb",
        "out_clips": "godot/models/bases/male_v3/clips.json",
        "clips_about": "Written by tools/blender/build_dwarf.py --base male_v3; read by the "
                       "character creator (godot/models/bases/male_v3/base.json).",
        # "palm" = the handle lies across the open right palm, in front of the fingers' roots
        # (`out` along the palm's normal, `forward` towards the fingertips, model units), turned
        # `tilt` degrees towards the fingertips; dig closes the fingers round it joint by joint
        # until each comes within `squeeze` of its own radius of the handle, up to the limits
        # in degrees per joint (build_dwarf.palm_grip and wrap_curls).
        "grip": {"from": "palm", "out": 0.035, "forward": -0.01, "tilt": 20, "squeeze": 0.8,
                 "finger_limits": [90, 100, 80], "thumb_limits": [60, 60, 60]},
        "tool_parent": "R_Hand",
        # The fingers on the ledge in climb_up: degrees per joint (1, 2, 3) of a full curl about
        # the axis that bends each finger towards the palm (fingers = index to pinky); the
        # climb curls them `climb_grab.grip` of the way.
        "finger_curl": {"fingers": [70, 85, 55], "thumb": [25, 30, 35]},
        # Lifts the toes Tripo's idle and walk put under the floor (25 and 49 mm here, see
        # build_dwarf.floor_feet).
        "floor_feet": True,
        # Tripo's idle and walk rest the hands on the hips: swung out this many degrees at the
        # shoulders they clear a worn tunic and belt (build_dwarf.arms_out).
        "arms_out": 11,
        # The hands' turn is shared along the forearms (build_dwarf.twist_weights, spread_twist).
        "forearm_twist": True,
        # How far his hanging fingers bend, of a full grip (build_dwarf.relax_hands).
        "relaxed": {"Thumb": 0.25, "Index": 0.2, "Mid": 0.26, "Ring": 0.32, "Pinky": 0.36},
        # The grip point is in the curled fingers, not in a fist: lower and further onto the
        # ledge than the legacy fists, so the fingertips rest on its top; `grip` is how far the
        # fingers curl while they hold it (finger_curl at 1 is a fist).
        "climb_grab": {"forward": 0.451, "side": 0.21, "above_top": 0.03, "grip": 0.5},
        # Shorter legs than the legacy miner: at 0.30 the front foot of ramp_up fell 7 mm short.
        "ramp_stride": {"up": 0.28, "down": 0.28},
        "ladder": True,
        # On the ladder his fists are this much of an arm from his shoulders: with straight arms
        # his short legs did not reach the rungs (a planted foot slid 34 mm).
        "ladder_arm": 0.8,
        # Haulers, as the miner's: his right arm has its own elbow, so it bends.
        "carry": {
            "stone": {"at": (-0.14, 0.30, 0.70), "fist": (-0.11, 0.02, -0.075), "elbow": (-0.5, -0.4, -1)},
            "log": {"at": (-0.14, 0.31, 0.72), "fist": (0.20, -0.04, -0.10), "elbow": (0.2, -1.2, -0.8)},
        },
        "check_hands": {"abs_y_above": 0.33, "z_below": 0.52},
        # The face rig (face_rig.py), measured on this mesh at rest (model units, +X forward,
        # +Y left, +Z up; the left side, mirrored for the right): the jaw's pivot below the ear
        # (the ear spans x -0.079..-0.038, z 0.73..0.82) and the chin; the left eyeball's
        # centre and radius (a sphere fitted to the white and iris), the eye's opening in (y, z)
        # (its rims: the lid skin next to the eye's white); the brows and the mouth's corners as (y, z), cast onto the skin from the
        # front; the lips' crease z = a + b y^2 (0.699 in the middle).
        "face": {
            "out": "godot/models/bases/male_v3/face.json",
            "jaw_pivot": (-0.035, 0.0, 0.735), "chin": (0.10, 0.0, 0.645),
            "eye": {"centre": (0.083, 0.0475, 0.7974), "radius": 0.027,
                    "opening_centre": (0.0514, 0.798), "opening_half": (0.0235, 0.0175)},
            "brow_inner": (0.032, 0.832), "brow_outer": (0.082, 0.834),
            "mouth_corner": (0.058, 0.707),
            "mouth_z": (0.699, 2.2),
        },
    },
}


def get(argv):
    """(id, settings) of the base named by `--base <id>` after Blender's `--`, else legacy."""
    args = argv[argv.index("--") + 1:] if "--" in argv else []
    base = "legacy"
    if "--base" in args:
        i = args.index("--base")
        if i + 1 >= len(args):
            raise SystemExit("dwarf_bases: --base needs a base id")
        base = args[i + 1]
    if base not in BASES:
        raise SystemExit(f"dwarf_bases: no base {base!r}; known: {', '.join(BASES)}")
    return base, BASES[base]
