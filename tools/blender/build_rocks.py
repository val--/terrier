"""Turns the Tripo rock downloads (assets/props/rock/source) into the game's rocks: the boulders
standing on the ground (godot/models/boulder_a.glb, squat; boulder_b.glb, a leaning rock with
smaller ones at its foot) and the stones dug rock leaves (godot/models/stones.glb, four meshes
"stone_0" to "stone_3"). Headless, all three at once:

    blender -b --factory-startup -P tools/blender/build_rocks.py

`-- --render out/rocks.png` also renders them side by side, to look at.

The downloads are crumpled: thousands of small facets, unreadable at the game's zoom. Steps, for
each rock (each loose part of the stones' download is one):
- the squat boulder, a round cake as downloaded, is tipped and narrowed (TIP, NARROW);
- a voxel remesh (VOXEL of its size) and SMOOTH passes melt the small facets away;
- a collapse decimation down to the rock's triangle count leaves a few large facets, shaded flat;
- it is scaled to fit `reach` (m, its farthest point from its vertical axis, so it stays inside
  its cell whatever way it is turned) and `height`; a boulder's foot is sunk SINK under the
  ground, its origin on the ground; a stone's origin is its box's middle;
- each facet takes one of the three GREYS: by how much it looks up, and by the download's texture
  there (its brightness against the rock's mean);
- no UVs, no image: the colours are vertex colours, holding sRGB numbers as they are (props.gd
  reads them so, `vertex_color_is_srgb`, as it does the logs').
"""

import argparse
import os
import sys

import bmesh
import bpy
import numpy as np
from mathutils import Matrix, Vector
from mathutils.bvhtree import BVHTree

ROOT = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
SOURCE = os.path.join(ROOT, "assets/props/rock/source")
MODELS = os.path.join(ROOT, "godot/models")
VOXEL = 0.035  # of the rock's largest side
SMOOTH = 4
SINK = 0.05  # m
GREYS = ("9d9c96", "84847f", "6a6b6e")  # light, mid, dark
UP_WEIGHT = 0.6
TEXTURE_WEIGHT = 1.2
LIGHT_OVER = 0.42
DARK_UNDER = -0.02
# The squat boulder is a round cake as downloaded: tipped and narrowed first (radians, share).
TIP = 0.35
NARROW = 0.72
# download, output, [(mesh name, triangles, reach, height)]
ROCKS = [
    ("01-text-to-model", "boulder_a.glb", [("boulder", 54, 0.46, 0.52)]),
    ("02-text-to-model", "boulder_b.glb", [("boulder", 150, 0.46, 0.8)]),
    ("03-text-to-model", "stones.glb", [("stone_%d" % i, 26, 0.16, 0.19) for i in range(4)]),
]


def args():
    argv = sys.argv[sys.argv.index("--") + 1:] if "--" in sys.argv else []
    p = argparse.ArgumentParser()
    p.add_argument("--render")
    return p.parse_args(argv)


def load(path):
    """The download's meshes joined, welded, in world space, and its base-colour image."""
    before = set(bpy.data.objects)
    bpy.ops.import_scene.gltf(filepath=path)
    new = [o for o in bpy.data.objects if o not in before]
    bm = bmesh.new()
    image = None
    for o in new:
        if o.type != "MESH":
            continue
        o.data.transform(o.matrix_world)
        bm.from_mesh(o.data)
        for slot in o.material_slots:
            for n in slot.material.node_tree.nodes:
                if n.type == "TEX_IMAGE" and n.image:
                    image = image or n.image
    for o in new:
        bpy.data.objects.remove(o)
    assert image is not None, "%s has no base-colour texture" % path
    bmesh.ops.remove_doubles(bm, verts=bm.verts, dist=1e-5)
    return bm, image


def brightness(bm, image):
    """Each face's mean texture brightness (its corners' UVs)."""
    w, h = image.size
    px = np.empty(w * h * 4, dtype=np.float32)
    image.pixels.foreach_get(px)
    grey = px.reshape(h, w, 4)[..., :3].mean(axis=2)
    uv = bm.loops.layers.uv.active
    return [float(np.mean([grey[int(l[uv].uv.y * h) % h, int(l[uv].uv.x * w) % w] for l in f.loops]))
            for f in bm.faces]


def loose_parts(bm):
    """The faces' indices of each loose part, along the download's row."""
    bm.faces.ensure_lookup_table()
    seen, parts = set(), []
    for f in bm.faces:
        if f.index in seen:
            continue
        stack, part = [f], []
        seen.add(f.index)
        while stack:
            g = stack.pop()
            part.append(g.index)
            for e in g.edges:
                for k in e.link_faces:
                    if k.index not in seen:
                        seen.add(k.index)
                        stack.append(k)
        parts.append(part)
    middle = lambda part: sum((bm.faces[i].calc_center_median() for i in part), Vector()) / len(part)
    return sorted(parts, key=lambda part: tuple(middle(part)))


def modified(obj, kind, **settings):
    m = obj.modifiers.new(kind, kind)
    for key, value in settings.items():
        setattr(m, key, value)
    bpy.context.view_layer.objects.active = obj
    bpy.ops.object.modifier_apply(modifier=m.name)


def rock(name, bm, part, light, triangles, reach, height, on_ground):
    keep = set(part)
    src = bm.copy()
    src.faces.ensure_lookup_table()
    bmesh.ops.delete(src, geom=[f for f in src.faces if f.index not in keep], context="FACES")
    src.faces.ensure_lookup_table()
    part_light = [light[i] for i in sorted(keep)]  # delete keeps the faces' order
    mean, spread = float(np.mean(part_light)), float(np.std(part_light)) or 1.0
    tree = BVHTree.FromBMesh(src)

    mesh = bpy.data.meshes.new(name)
    src.to_mesh(mesh)
    obj = bpy.data.objects.new(name, mesh)
    bpy.context.collection.objects.link(obj)
    modified(obj, "REMESH", mode="VOXEL", voxel_size=max(obj.dimensions) * VOXEL)
    modified(obj, "SMOOTH", iterations=SMOOTH)
    modified(obj, "DECIMATE", ratio=triangles / sum(len(p.vertices) - 2 for p in mesh.polygons))

    out = bmesh.new()
    out.from_mesh(mesh)
    bmesh.ops.triangulate(out, faces=out.faces)
    bmesh.ops.recalc_face_normals(out, faces=out.faces)
    tone = []
    for f in out.faces:
        near = tree.find_nearest(f.calc_center_median())[2]
        t = (part_light[near] - mean) / spread * 0.25
        tone.append(UP_WEIGHT * f.normal.z + TEXTURE_WEIGHT * t)
    lo = Vector([min(v.co[i] for v in out.verts) for i in range(3)])
    hi = Vector([max(v.co[i] for v in out.verts) for i in range(3)])
    mid = (lo + hi) / 2
    across = max((v.co - mid).xy.length for v in out.verts)
    tall = height + (SINK if on_ground else 0.0)
    for v in out.verts:
        p = v.co - mid
        z = p.z / (hi.z - lo.z) * tall
        v.co = Vector((p.x / across * reach, p.y / across * reach, z + (tall / 2 - SINK if on_ground else 0.0)))
    colours = out.loops.layers.float_color.new("Color")
    for f in out.faces:
        f.smooth = False
        t = tone[f.index]
        hex_ = GREYS[0 if t > LIGHT_OVER else 2 if t < DARK_UNDER else 1]
        rgb = [int(hex_[i:i + 2], 16) / 255 for i in (0, 2, 4)]
        for l in f.loops:
            l[colours] = (*rgb, 1.0)
    out.to_mesh(mesh)
    mesh.materials.clear()
    mesh.materials.append(bpy.data.materials.get("rock") or bpy.data.materials.new("rock"))
    mesh.color_attributes.active_color = mesh.color_attributes["Color"]
    mesh.color_attributes.render_color_index = mesh.color_attributes.active_color_index
    bpy.context.view_layer.update()
    print("ROCK %s: %d triangles, %.2f x %.2f x %.2f m" % (name, len(mesh.polygons), *obj.dimensions))
    return obj


def render(objs, path):
    scene = bpy.context.scene
    m = bpy.data.materials["rock"]
    m.use_nodes = True
    nodes, links = m.node_tree.nodes, m.node_tree.links
    attr = nodes.new("ShaderNodeVertexColor")
    attr.layer_name = "Color"
    gamma = nodes.new("ShaderNodeGamma")
    gamma.inputs[1].default_value = 2.2
    links.new(attr.outputs[0], gamma.inputs[0])
    links.new(gamma.outputs[0], nodes["Principled BSDF"].inputs["Base Color"])
    nodes["Principled BSDF"].inputs["Roughness"].default_value = 1.0
    x = 0.0
    for o in objs:
        s = 1.0 if o.name.startswith("boulder") else 2.4
        o.scale = (s, s, s)
        o.location = (x + 0.45, 0, 0.25 if s > 1 else 0)
        x += 1.0
    bpy.ops.mesh.primitive_plane_add(size=30, location=(3, 0, 0))
    ground = bpy.data.materials.new("ground")
    ground.use_nodes = True
    ground.node_tree.nodes["Principled BSDF"].inputs["Base Color"].default_value = (0.25, 0.5, 0.15, 1)
    bpy.context.object.data.materials.append(ground)
    sun = bpy.data.objects.new("sun", bpy.data.lights.new("sun", "SUN"))
    sun.data.energy = 3.0
    sun.rotation_euler = (0.7, 0.3, 0.6)
    cam = bpy.data.objects.new("cam", bpy.data.cameras.new("cam"))
    cam.data.type = "ORTHO"
    cam.data.ortho_scale = x + 0.3
    cam.location = (x / 2, -8, 8.2)
    cam.rotation_euler = (0.785, 0, 0)
    for o in (sun, cam):
        scene.collection.objects.link(o)
    scene.world = bpy.data.worlds.new("w")
    scene.world.use_nodes = True
    scene.world.node_tree.nodes["Background"].inputs[0].default_value = (0.6, 0.7, 0.8, 1)
    scene.camera = cam
    scene.view_settings.view_transform = "Standard"
    scene.render.engine = "CYCLES"
    scene.cycles.samples = 24
    scene.render.resolution_x, scene.render.resolution_y = 1500, 420
    scene.render.filepath = os.path.abspath(path)
    bpy.ops.render.render(write_still=True)


def main():
    options = args()
    bpy.ops.wm.read_factory_settings(use_empty=True)
    done = []
    for folder, output, meshes in ROCKS:
        bm, image = load(os.path.join(SOURCE, folder, "model.glb"))
        light = brightness(bm, image)
        if output == "boulder_a.glb":
            bm.transform(Matrix.Rotation(TIP, 4, "Y") @ Matrix.Diagonal((1.0, NARROW, 1.0, 1.0)))
        stones = len(meshes) > 1
        parts = loose_parts(bm) if stones else [[f.index for f in bm.faces]]
        assert len(parts) == len(meshes), "%s: %d parts" % (folder, len(parts))
        objs = [rock(name, bm, part, light, triangles, reach, height, not stones)
                for part, (name, triangles, reach, height) in zip(parts, meshes)]
        bpy.ops.object.select_all(action="DESELECT")
        for o in objs:
            o.select_set(True)
        bpy.ops.export_scene.gltf(filepath=os.path.join(MODELS, output), export_format="GLB",
                                  use_selection=True, export_yup=True, export_texcoords=False,
                                  export_vertex_color="ACTIVE", export_all_vertex_colors=False)
        for o in objs:
            o.name = o.name if stones else os.path.splitext(output)[0]
        done += objs
    if options.render:
        render(done, options.render)


main()
