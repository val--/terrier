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
        # The two-handed dig (build_dwarf.two_hand_pose), key by key: where the pickaxe is held (`at`,
        # the right hand), its handle's direction and its point's; the hips, spine, head and shoulders
        # (degrees; `twist` and `turn` to the left), and which way the elbows go. The left hand holds
        # `left` under the right one. Short arms: each place was searched for both hands to reach it,
        # clear of the belly and head.
        "dig": {"below": 0.17, "left": 0.115, "keys": [
            (0, {  # ready
                "hips": (0, 0, -0.012), "lean": 4, "spine": 10, "twist": -4, "head": 2, "turn": 2,
                "at": (0.29, 0.013, 0.536), "handle": (0.658, -0.308, 0.687),
                "point": (0.74, 0.096, -0.666), "left_roll": -36.2, "elbow_L": (0.385, 0.803, 0.456),
                "elbow_R": (-0.696, -0.659, -0.284), "shoulder_L": (21.559, -1.437),
                "shoulder_R": (10.173, -0.036)}),
            (3, {  # lift
                "hips": (-0.005, -0.01, -0.005), "lean": 0, "spine": 0, "twist": -20, "head": 2,
                "turn": 12, "at": (0.214, -0.057, 0.605), "handle": (0.345, -0.377, 0.859),
                "point": (0.925, -0.016, -0.379), "left_roll": -45.5,
                "elbow_L": (0.991, 0.065, 0.113), "elbow_R": (0.427, -0.858, 0.285),
                "shoulder_L": (18.704, 0.004), "shoulder_R": (0.041, 0.111)}),
            (5, {  # raise
                "hips": (-0.01, -0.015, 0), "lean": -3, "spine": -8, "twist": -32, "head": 6,
                "turn": 22, "at": (0.113, -0.114, 0.686), "handle": (-0.25, -0.401, 0.881),
                "point": (0.968, -0.092, 0.233), "left_roll": -54.1,
                "elbow_L": (0.652, 0.687, -0.321), "elbow_R": (-0.893, 0.137, -0.429),
                "shoulder_L": (21.767, -0.003), "shoulder_R": (0.001, 0.003)}),
            (8, {  # cocked
                "hips": (-0.015, -0.015, 0), "lean": -4, "spine": -12, "twist": -38, "head": 8,
                "turn": 26, "at": (0.079, -0.116, 0.707), "handle": (-0.601, -0.401, 0.691),
                "point": (0.789, -0.161, 0.593), "left_roll": -39.8,
                "elbow_L": (-0.188, 0.916, -0.355), "elbow_R": (0.695, -0.713, 0.094),
                "shoulder_L": (19.283, 0.038), "shoulder_R": (18.057, 0.004)}),
            (10, {  # strike
                "hips": (0, -0.005, -0.012), "lean": 4, "spine": 6, "twist": -14, "head": 4,
                "turn": 10, "at": (0.257, -0.046, 0.594), "handle": (0.55, -0.3, 0.78),
                "point": (0.818, 0.005, -0.575), "left_roll": -53, "elbow_L": (-0.074, 0.986, 0.152),
                "elbow_R": (0.521, -0.801, -0.295), "shoulder_L": (22.005, -0.476),
                "shoulder_R": (8.299, 0.031)}),
            (11, {  # impact
                "hips": (0.015, 0, -0.035), "lean": 12, "spine": 26, "twist": 8, "head": -8,
                "turn": -4, "at": (0.311, 0.087, 0.334), "handle": (0.83, -0.545, -0.118),
                "point": (0.044, 0.275, -0.96), "left_roll": -18.9,
                "elbow_L": (0.885, 0.048, -0.464), "elbow_R": (0.78, -0.379, -0.499),
                "shoulder_L": (-5.067, -5.586), "shoulder_R": (0.788, -17.157)}),
            (13, {  # follow
                "hips": (0.015, 0, -0.041), "lean": 12, "spine": 28, "twist": 8, "head": -8,
                "turn": -4, "at": (0.311, 0.087, 0.326), "handle": (0.83, -0.545, -0.118),
                "point": (0.044, 0.275, -0.96), "left_roll": -18.9,
                "elbow_L": (0.885, 0.048, -0.464), "elbow_R": (0.78, -0.379, -0.499),
                "shoulder_L": (-5.067, -5.586), "shoulder_R": (0.788, -17.157)}),
            (18, {  # ready
                "hips": (0, 0, -0.012), "lean": 4, "spine": 10, "twist": -4, "head": 2, "turn": 2,
                "at": (0.29, 0.013, 0.536), "handle": (0.658, -0.308, 0.687),
                "point": (0.74, 0.096, -0.666), "left_roll": -36.2, "elbow_L": (0.385, 0.803, 0.456),
                "elbow_R": (-0.696, -0.659, -0.284), "shoulder_L": (21.559, -1.437),
                "shoulder_R": (10.173, -0.036)}),
        ]},
        # The fingers on the ledge in climb_up: degrees per joint (1, 2, 3) of a full curl about
        # the axis that bends each finger towards the palm (fingers = index to pinky); the
        # climb curls them `climb_grab.grip` of the way.
        "finger_curl": {"fingers": [70, 85, 55], "thumb": [25, 30, 35]},
        # Lifts the toes Tripo's idle and walk put under the floor (25 and 49 mm here, see
        # build_dwarf.floor_feet).
        "floor_feet": True,
        # Tripo's idle slides the feet about: they stay put (build_dwarf.plant_idle).
        "idle_still": True,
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
        # Sat to eat, asleep on his side (build_dwarf.eat_keys, sleep_keys): model units, degrees.
        "eat": {"hips": (-0.03, -0.184), "lean": -4, "spine": {"lap": 8, "bite": 12}, "head": {"lap": 4, "bite": 6},
                "lap": (0.20, 0.30), "bite": (0.195, 0.42), "apart": 0.065, "grip": 0.45, "loaf": (0.01, 0, 0.01),
                "foot": (0.125, 0.12, 0.066), "toe": -55},
        "sleep": {"lean": 10, "spine": 24, "head": 6, "toe": 30, "grip": 0.5,
                  "hand_L": (0.17, 0.10, 0.56), "hand_R": (0.22, -0.02, 0.48),
                  "elbow_L": (0.3, 0.5, -1), "elbow_R": (0.2, -0.5, -1),
                  "foot_L": (0.03, 0.09, 0.17), "foot_R": (-0.01, -0.09, 0.14)},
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
