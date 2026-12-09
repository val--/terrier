"""Renders the built dwarf's dig clip into contact sheets, headless (Workbench, about 1 s a frame):

    blender -b --factory-startup -P tools/blender/render_dig.py -- <out dir>

Loads godot/models/dwarf.glb (the export, not the build script's scene) with a block where the
dwarf digs: one game block (1 m, 0.844 model units) ahead, at foot level. Writes
- dig_iso.png: every frame of the loop from the game camera (orthographic, 35.264 degrees down),
  seen from the dwarf's front right, a row per view for the four 90 degree camera turns;
- dig_side.png: every frame from his right side, level;
- the same frames one by one under frames/.
"""

import json
import math
import os
import sys

import bpy
import numpy as np
from mathutils import Euler, Vector

ROOT = os.path.normpath(os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", ".."))
GLB = os.path.join(ROOT, "godot/models/dwarf.glb")
CLIPS = os.path.join(ROOT, "godot/models/dwarf_clips.json")
FPS = 30
SIZE = 256
BLOCK = 1.0 / 1.185  # one game metre in model units (dwarf_view.gd scales 0.97 to 1.15)


def setup(out_dir):
    bpy.ops.wm.read_factory_settings(use_empty=True)
    scene = bpy.context.scene
    scene.render.fps = FPS
    bpy.ops.import_scene.gltf(filepath=GLB, disable_bone_shape=True)
    arm = next(o for o in bpy.data.objects if o.type == "ARMATURE")
    dig = next(a for a in bpy.data.actions if a.name.startswith("dig"))
    arm.animation_data.action = dig
    if getattr(dig, "slots", None):
        arm.animation_data.action_slot = dig.slots[0]
    bpy.ops.mesh.primitive_plane_add(size=4, location=(0, 0, 0))
    ground = bpy.context.object
    ground.color = (0.56, 0.8, 0.45, 1)
    bpy.ops.mesh.primitive_cube_add(size=BLOCK, location=(BLOCK, 0, BLOCK / 2))
    block = bpy.context.object
    block.color = (0.55, 0.55, 0.6, 1)
    scene.render.engine = "BLENDER_WORKBENCH"
    shading = scene.display.shading
    shading.light = "STUDIO"
    shading.color_type = "TEXTURE"
    shading.show_shadows = True
    shading.show_cavity = False
    scene.render.resolution_x = scene.render.resolution_y = SIZE
    scene.render.film_transparent = False
    scene.world = bpy.data.worlds.new("w")
    scene.world.color = (0.74, 0.86, 0.91)
    for m in (ground, block):
        m.active_material = None
    shading.color_type = "TEXTURE"
    cam = bpy.data.objects.new("cam", bpy.data.cameras.new("cam"))
    scene.collection.objects.link(cam)
    scene.camera = cam
    cam.data.type = "ORTHO"
    cam.data.ortho_scale = 1.7
    os.makedirs(os.path.join(out_dir, "frames"), exist_ok=True)
    return dig, cam


def aim(cam, yaw_deg, pitch_deg):
    """Camera looking at the dwarf's chest from `yaw_deg` around him (0 = from his front,
    90 = from his left), `pitch_deg` down."""
    target = Vector((0.15, 0, 0.5))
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


def save_sheet(rows, path):
    sheet = np.concatenate([np.concatenate(r, axis=1) for r in rows], axis=0)
    h, w = sheet.shape[:2]
    img = bpy.data.images.new("sheet", w, h, alpha=True)
    img.pixels = sheet.ravel()
    img.filepath_raw = path
    img.file_format = "PNG"
    img.save()
    print("render_dig: wrote", path, flush=True)


def main():
    out_dir = sys.argv[sys.argv.index("--") + 1] if "--" in sys.argv else os.path.join(ROOT, "out/dig")
    dig, cam = setup(out_dir)
    info = json.load(open(CLIPS))["dig"]
    f0, f1 = (round(f) for f in dig.frame_range)
    frames = list(range(f0, f1))  # the last frame is the first again
    print(f"render_dig: frames {f0}..{f1 - 1}, impact at frame {round(info['impact'] * FPS)}", flush=True)
    scene = bpy.context.scene
    # Game camera: 35.264 degrees down; the dwarf faces one of four ways, so he is seen from a
    # front or back three-quarter view, left or right.
    block = bpy.data.objects["Cube"]
    block.hide_render = True  # in the game the camera may look past it
    rows = []
    for yaw in (-45, 45, 135, -135):
        aim(cam, yaw, 35.264)
        row = []
        for f in frames:
            scene.frame_set(f)
            row.append(render(os.path.join(out_dir, "frames", f"iso{yaw:+04d}_f{f:02d}.png")))
        rows.append(row)
    save_sheet(rows[::-1], os.path.join(out_dir, "dig_iso.png"))
    block.hide_render = False
    aim(cam, -90, 0)
    row = []
    for f in frames:
        scene.frame_set(f)
        row.append(render(os.path.join(out_dir, "frames", f"side_f{f:02d}.png")))
    save_sheet([row], os.path.join(out_dir, "dig_side.png"))


main()
