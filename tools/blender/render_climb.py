"""Renders the built dwarf's climb clips into contact sheets, headless (Workbench):

    blender -b --factory-startup -P tools/blender/render_climb.py -- <out dir> [step]

Loads godot/models/dwarf.glb with the one-block step each clip climbs, and moves the dwarf along
the clip's root path from godot/models/dwarf_clips.json, as the game does (the clips are in
place). Writes, for `climb_up` and `climb_down`, every `step`-th frame (default 2) left to right,
top to bottom:
- <clip>_side.png: from his right, level;
- <clip>_iso.png: from the game camera (orthographic, 35.264 degrees down), from behind on the right so the wall does not hide the dwarf.
Then `ramp_up_side.png` and `ramp_down_side.png`: one loop of each ramp walk cycle, every frame,
on flat ground, the dwarf moved at the clip's ground speed (a planted foot stays put). Last
`ladder_side.png` and `ladder_iso.png`: the ladder loop over one level, every `step`-th frame, on
the game's ladder, the dwarf moved up as the game does.
"""

import json
import math
import os
import sys

import bpy
import numpy as np
from mathutils import Vector

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import build_dwarf  # noqa: E402  (the ladder's measures)

ROOT = os.path.normpath(os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", ".."))
GLB = os.path.join(ROOT, "godot/models/dwarf.glb")
CLIPS = os.path.join(ROOT, "godot/models/dwarf_clips.json")
SIZE = 300
COLS = 6


def setup():
    bpy.ops.wm.read_factory_settings(use_empty=True)
    scene = bpy.context.scene
    scene.render.fps = 30  # the clips': else the import stretches them off the root path
    bpy.ops.import_scene.gltf(filepath=GLB, disable_bone_shape=True)
    arm = next(o for o in bpy.data.objects if o.type == "ARMATURE")
    pick = next(o for o in bpy.data.objects if o.name.startswith("Pickaxe"))
    pick.hide_render = True  # shown only while digging
    scene.render.engine = "BLENDER_WORKBENCH"
    shading = scene.display.shading
    shading.light = "STUDIO"
    shading.color_type = "TEXTURE"
    shading.show_shadows = True
    scene.render.resolution_x = scene.render.resolution_y = SIZE
    scene.world = bpy.data.worlds.new("w")
    scene.world.color = (0.74, 0.86, 0.91)
    cam = bpy.data.objects.new("cam", bpy.data.cameras.new("cam"))
    scene.collection.objects.link(cam)
    scene.camera = cam
    cam.data.type = "ORTHO"
    cam.data.ortho_scale = 2.1
    return arm, cam


def box(lo, hi, color):
    centre = [(a + b) / 2 for a, b in zip(lo, hi)]
    bpy.ops.mesh.primitive_cube_add(size=1, location=centre)
    o = bpy.context.object
    o.scale = [b - a for a, b in zip(lo, hi)]
    o.color = color
    o.active_material = None
    return o


def aim(cam, target, yaw_deg, pitch_deg):
    yaw, pitch = math.radians(yaw_deg), math.radians(pitch_deg)
    back = Vector((math.cos(yaw) * math.cos(pitch), math.sin(yaw) * math.cos(pitch), math.sin(pitch)))
    cam.location = target + back * 10
    cam.rotation_euler = (-back).to_track_quat("-Z", "Y").to_euler()


def render(path):
    bpy.context.scene.render.filepath = path
    bpy.ops.render.render(write_still=True)
    img = bpy.data.images.load(path)
    px = np.array(img.pixels[:], dtype=np.float32).reshape(SIZE, SIZE, 4)
    bpy.data.images.remove(img)
    return px


def save_sheet(tiles, path):
    rows = []
    for i in range(0, len(tiles), COLS):
        row = tiles[i:i + COLS]
        row += [np.ones_like(tiles[0])] * (COLS - len(row))
        rows.append(np.concatenate(row, axis=1))
    sheet = np.concatenate(rows[::-1], axis=0)  # Blender images start at the bottom row
    h, w = sheet.shape[:2]
    img = bpy.data.images.new("sheet", w, h, alpha=True)
    img.pixels = sheet.ravel()
    img.filepath_raw = path
    img.file_format = "PNG"
    img.save()
    print("render_climb: wrote", path, flush=True)


def main():
    args = sys.argv[sys.argv.index("--") + 1:] if "--" in sys.argv else []
    out_dir = args[0] if args else os.path.join(ROOT, "out/climb")
    step = int(args[1]) if len(args) > 1 else 2
    os.makedirs(os.path.join(out_dir, "frames"), exist_ok=True)
    arm, cam = setup()
    clips = json.load(open(CLIPS))
    height = max(v.co.z for o in bpy.data.objects if o.type == "MESH" and o.vertex_groups for v in o.data.vertices) \
        - min(v.co.z for o in bpy.data.objects if o.type == "MESH" and o.vertex_groups for v in o.data.vertices)
    b = height / clips["drawn_m"]  # one block in model units
    scene = bpy.context.scene
    for name, rise in (("climb_up", 1), ("climb_down", -1)):
        for o in [o for o in bpy.data.objects if o.name.startswith("Cube")]:
            bpy.data.objects.remove(o)
        grass = (0.56, 0.8, 0.45, 1)
        if rise > 0:  # lower floor under the start, the step from the wall on
            box((-2 * b, -1.5 * b, -b), (b / 2, 1.5 * b, 0), grass)
            box((b / 2, -1.5 * b, -b), (2.5 * b, 1.5 * b, b), (0.6, 0.62, 0.66, 1))
        else:
            box((-2 * b, -1.5 * b, -2 * b), (b / 2, 1.5 * b, 0), (0.6, 0.62, 0.66, 1))
            box((b / 2, -1.5 * b, -2 * b), (2.5 * b, 1.5 * b, -b), grass)
        action = next(a for a in bpy.data.actions if a.name.startswith(name))
        arm.animation_data.action = action
        if getattr(action, "slots", None):
            arm.animation_data.action_slot = action.slots[0]
        root = clips[name]["root"]
        frames = list(range(0, len(root), step))
        if frames[-1] != len(root) - 1:
            frames.append(len(root) - 1)
        centre = Vector((b / 2, 0, 0.45 + rise * b / 2))
        for view, yaw, pitch in (("side", -90, 0), ("iso", -135, 35.264)):
            aim(cam, centre, yaw, pitch)
            tiles = []
            for f in frames:
                scene.frame_set(f)
                arm.location = Vector((root[f][0] * b, 0, root[f][1] * b))
                tiles.append(render(os.path.join(out_dir, "frames", f"{name}_{view}_f{f:02d}.png")))
            save_sheet(tiles, os.path.join(out_dir, f"{name}_{view}.png"))
        arm.location = Vector()
    # The ramp walk cycles, from the side on flat ground (the game lifts each foot onto the
    # slope), the dwarf moved at the clip's ground speed so a planted foot stays put; one loop,
    # every frame.
    for o in [o for o in bpy.data.objects if o.name.startswith("Cube")]:
        bpy.data.objects.remove(o)
    box((-2 * b, -1.5 * b, -b), (3 * b, 1.5 * b, 0), (0.56, 0.8, 0.45, 1))
    for name in ("ramp_up", "ramp_down"):
        action = next(a for a in bpy.data.actions if a.name.startswith(name))
        arm.animation_data.action = action
        if getattr(action, "slots", None):
            arm.animation_data.action_slot = action.slots[0]
        f0, f1 = (round(f) for f in action.frame_range)
        speed = clips[name]["ground_speed_heights_per_second"] * height / 30.0  # model units per frame
        aim(cam, Vector((speed * (f1 - f0) / 2, 0, 0.45)), -90, 0)
        tiles = []
        for f in range(f0, f1 + 1):
            scene.frame_set(f)
            arm.location = Vector((speed * (f - f0), 0, 0))
            tiles.append(render(os.path.join(out_dir, "frames", f"{name}_side_f{f:02d}.png")))
        save_sheet(tiles, os.path.join(out_dir, f"{name}_side.png"))
        arm.location = Vector()
    # The ladder loop: one level up (three loops), on the game's ladder (build_dwarf.ladder_boxes),
    # the dwarf moved up as the game does, every `step`-th frame; from his right and from the game
    # camera behind him.
    for o in [o for o in bpy.data.objects if o.name.startswith("Cube")]:
        bpy.data.objects.remove(o)
    info = clips["ladder"]
    front = info["front_m"] * b
    colours = {"rail": (0.77, 0.58, 0.35, 1), "rung": (0.9, 0.78, 0.57, 1), "wall": (0.45, 0.33, 0.24, 1)}
    for kind, lo, hi in build_dwarf.ladder_boxes(b, front, 0.0):
        box(lo, hi, colours[kind])
    box((-1.5 * b, -1.5 * b, -b), (front + 0.15 * b, 1.5 * b, 0), (0.56, 0.8, 0.45, 1))
    action = next(a for a in bpy.data.actions if a.name.startswith("ladder"))
    arm.animation_data.action = action
    if getattr(action, "slots", None):
        arm.animation_data.action_slot = action.slots[0]
    f0, f1 = (round(f) for f in action.frame_range)
    n = f1 - f0
    loops = round(1 / info["loop_rise_m"])
    cam.data.ortho_scale = 1.3  # closer: the camera follows him up
    for view, yaw, pitch in (("side", -90, 0), ("iso", 180 + 45, 35.264)):
        tiles = []
        for g in range(0, loops * n + 1, step):
            scene.frame_set(f0 + g % n)
            arm.location = Vector((0, 0, info["loop_rise_m"] * b * g / n))
            aim(cam, arm.location + Vector((0.1, 0, 0.5)), yaw, pitch)
            tiles.append(render(os.path.join(out_dir, "frames", f"ladder_{view}_f{g:02d}.png")))
        save_sheet(tiles, os.path.join(out_dir, f"ladder_{view}.png"))
    arm.location = Vector()
    cam.data.ortho_scale = 2.1


main()
