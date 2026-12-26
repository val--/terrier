"""Turns the Tripo downloads of the logs and the food sacks (assets/props/log, assets/props/sack)
into the game's items: godot/models/logs.glb (three meshes "log_0" to "log_2") and
godot/models/sacks.glb ("sack_0", "sack_1"). Headless, both at once:

    blender -b --factory-startup -P tools/blender/build_goods.py

`-- --render out/goods.png` also renders them side by side, to look at.

Each loose part of a download is an upright thing round its axis (a log stands on its end), under
thousands of small facets. It is rebuilt as a few rings (LOG_RINGS, SACK_RINGS: heights, as shares)
of SIDES vertices each, at the radius the download has there, found by rays cast in towards the
axis:
- a log: each ring's median radius kept within FLARE of the whole log's, its radii within KNOT of
  it (no branch stub: logs lie in piles), then scaled so the widest is `reach`; the sawn ends pale, darker at the heart, inside a rim of bark;
- a sack: its belly, a neck pinched to NECK, a rope round it, and the gathered cloth over it, every
  other point of it lower and closer; the mouth dark, sunk.
Every facet is flat, in one of its material's three tones by the download's texture there. No UVs,
no image: vertex colours holding sRGB numbers as they are, as the rocks' (build_rocks.py). The
origin is the middle of the thing's box; a log lies along Blender's z, Godot's y.
"""

import argparse
import math
import os
import sys

import bmesh
import bpy
import numpy as np
from mathutils import Vector
from mathutils.bvhtree import BVHTree

ROOT = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
MODELS = os.path.join(ROOT, "godot/models")
SOURCE = os.path.join(ROOT, "assets/props/%s/source/01-text-to-model/model.glb")
SIDES = 10
KNOT = 0.1
FLARE = 0.05  # a log's ring is at most this share wider or narrower than the log
LOG_RINGS = (0.06, 0.36, 0.68, 0.95)
LOG_REACH = 0.1  # m, main.gd LOG_RADIUS
LOG_LENGTHS = (0.65, 0.59, 0.62)  # m
BARK = ("946239", "7c5130", "654127")
WOOD = "dfc48f"
HEART = "c39a5f"
SACK_RINGS = (0.02, 0.2, 0.42, 0.58)
NECK_AT = 0.7
NECK = 0.4  # the neck's radius, a share of the belly's
SACK_REACH = 0.13  # m
SACK_HEIGHT = 0.23  # m, props.gd SACK_HEIGHT
CLOTH = ("c9a062", "b68c50", "9f7841")
ROPE = "6a4026"
MOUTH = "94703c"


def args():
    argv = sys.argv[sys.argv.index("--") + 1:] if "--" in sys.argv else []
    p = argparse.ArgumentParser()
    p.add_argument("--render")
    return p.parse_args(argv)


def load(path):
    """The download's meshes joined and welded, in world space, and its base-colour image."""
    before = set(bpy.data.objects)
    bpy.ops.import_scene.gltf(filepath=path)
    new = [o for o in bpy.data.objects if o not in before]
    bm, image = bmesh.new(), None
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
    bm.faces.ensure_lookup_table()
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
    """The faces' indices of each loose part, along the download's row (y)."""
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
    middle = lambda part: sum(bm.faces[i].calc_center_median().y for i in part) / len(part)
    return sorted(parts, key=middle)


class Source:
    """One loose part of a download: its box, its radius and its brightness anywhere round its axis."""

    def __init__(self, bm, part, light):
        keep = set(part)
        src = bm.copy()
        src.faces.ensure_lookup_table()
        bmesh.ops.delete(src, geom=[f for f in src.faces if f.index not in keep], context="FACES")
        src.faces.ensure_lookup_table()
        self.light = [light[i] for i in sorted(keep)]  # delete keeps the faces' order
        self.tree = BVHTree.FromBMesh(src)
        zs = [v.co.z for v in src.verts]
        self.low, self.tall = min(zs), max(zs) - min(zs)
        # The median, not the box's middle: a branch stub does not move it.
        self.axis = Vector((float(np.median([v.co.x for v in src.verts])),
                            float(np.median([v.co.y for v in src.verts]))))

    def look(self, share, angle):
        """(radius, brightness) at height `share` of the part, towards `angle`; None on a miss."""
        out = Vector((math.cos(angle), math.sin(angle), 0.0))
        at = Vector((self.axis.x, self.axis.y, self.low + share * self.tall))
        hit, _, face, _ = self.tree.ray_cast(at + out * 0.6, -out, 0.6)
        return None if hit is None else ((hit - at).length, self.light[face])

    def ring(self, share):
        """The SIDES (radius, brightness) of the ring at `share`, misses taking the ring's median."""
        seen = [self.look(share, math.tau * i / SIDES) for i in range(SIDES)]
        found = [s for s in seen if s is not None]
        assert len(found) > SIDES // 2, "no surface at %.2f" % share
        middle = tuple(float(np.median([f[k] for f in found])) for k in (0, 1))
        return [s or middle for s in seen]


class Builder:
    """A mesh of flat coloured facets."""

    def __init__(self):
        self.bm = bmesh.new()
        self.colours = self.bm.loops.layers.float_color.new("Color")

    def ring(self, radii, z, turn=0.0):
        """`radii`: one per side; `z`: a height, or one per side."""
        return [self.bm.verts.new((r * math.cos(math.tau * i / SIDES + turn),
                                   r * math.sin(math.tau * i / SIDES + turn),
                                   z[i] if isinstance(z, list) else z)) for i, r in enumerate(radii)]

    def face(self, verts, hex_):
        f = self.bm.faces.new(verts)
        rgb = [int(hex_[i:i + 2], 16) / 255 for i in (0, 2, 4)]
        for l in f.loops:
            l[self.colours] = (*rgb, 1.0)

    def band(self, low, high, colours):
        for i in range(SIDES):
            j = (i + 1) % SIDES
            self.face((low[i], low[j], high[j], high[i]), colours[i])

    def cap(self, ring, z, hex_, up):
        """Closes `ring` on a point of the axis at `z`."""
        tip = self.bm.verts.new((0, 0, z))
        for i in range(SIDES):
            j = (i + 1) % SIDES
            self.face((ring[i], ring[j], tip) if up else (ring[j], ring[i], tip), hex_)

    def finish(self, name):
        bm = self.bm
        zs = [v.co.z for v in bm.verts]
        mid = (min(zs) + max(zs)) / 2
        for v in bm.verts:
            v.co.z -= mid
        bmesh.ops.triangulate(bm, faces=bm.faces)
        for f in bm.faces:
            f.smooth = False
        mesh = bpy.data.meshes.new(name)
        bm.to_mesh(mesh)
        mesh.materials.append(bpy.data.materials.get("goods") or bpy.data.materials.new("goods"))
        mesh.color_attributes.active_color = mesh.color_attributes["Color"]
        # The one the export writes: without it, every item is white.
        mesh.color_attributes.render_color_index = mesh.color_attributes.active_color_index
        obj = bpy.data.objects.new(name, mesh)
        bpy.context.collection.objects.link(obj)
        bpy.context.view_layer.update()
        print("ITEM %s: %d triangles, %.2f x %.2f x %.2f m" % (name, len(mesh.polygons), *obj.dimensions))
        return obj


def tones(rings, palette):
    """The colours of each band between two rings: its facets' brightness against all the others',
    in thirds, the brightest the palette's first."""
    lights = [[(a[i][1] + a[(i + 1) % SIDES][1] + b[i][1] + b[(i + 1) % SIDES][1]) / 4 for i in range(SIDES)]
              for a, b in zip(rings, rings[1:])]
    dark, bright = np.quantile(lights, (1 / 3, 2 / 3))
    return [[palette[0 if l > bright else 2 if l < dark else 1] for l in band] for band in lights]


def log(name, src, length):
    seen = [src.ring(s) for s in LOG_RINGS]
    radii = []
    whole = float(np.median([r for ring in seen for r, _ in ring]))
    for ring in seen:
        middle = float(np.median([r for r, _ in ring]))
        ring = [(r * min(max(middle, whole * (1 - FLARE)), whole * (1 + FLARE)) / middle, l) for r, l in ring]
        middle = float(np.median([r for r, _ in ring]))
        radii.append([min(max(r, middle * (1 - KNOT)), middle * (1 + KNOT)) for r, _ in ring])
    scale = LOG_REACH / max(max(r) for r in radii)
    radii = [[r * scale for r in ring] for ring in radii]
    b = Builder()
    heights = [i / (len(LOG_RINGS) - 1) * length for i in range(len(LOG_RINGS))]
    rings = [b.ring(r, z) for r, z in zip(radii, heights)]
    for low, high, colours in zip(rings, rings[1:], tones(seen, BARK)):
        b.band(low, high, colours)
    for k, up in ((0, False), (-1, True)):
        wood = b.ring([r * 0.84 for r in radii[k]], heights[k])
        heart = b.ring([r * 0.4 for r in radii[k]], heights[k])
        for outer, inner, hex_ in ((rings[k], wood, BARK[2]), (wood, heart, WOOD)):
            b.band(*((outer, inner) if up else (inner, outer)), [hex_] * SIDES)
        b.cap(heart, heights[k], HEART, up)
    return b.finish(name)


def sack(name, src):
    seen = [src.ring(s) for s in SACK_RINGS]
    scale = SACK_REACH / max(r for ring in seen for r, _ in ring)
    radii = [[r * scale for r, _ in ring] for ring in seen]
    belly = float(np.mean(radii[1]))
    b = Builder()
    rings = [b.ring(r, s * SACK_HEIGHT) for r, s in zip(radii, SACK_RINGS)]
    b.cap(rings[0], 0.0, CLOTH[2], False)
    colours = tones(seen, CLOTH)
    for low, high, c in zip(rings, rings[1:], colours):
        b.band(low, high, c)
    neck = belly * NECK
    at = NECK_AT * SACK_HEIGHT
    under, over = b.ring([neck] * SIDES, at - 0.012), b.ring([neck] * SIDES, at + 0.012)
    b.band(rings[-1], under, colours[-1])
    knot = b.ring([neck * 1.35] * SIDES, at)
    b.band(under, knot, [ROPE] * SIDES)
    b.band(knot, over, [ROPE] * SIDES)
    odd = [i % 2 for i in range(SIDES)]
    rim = b.ring([belly * (0.52 if o else 0.7) for o in odd],
                 [SACK_HEIGHT * (0.9 if o else 1.0) for o in odd])
    b.band(over, rim, [CLOTH[1 if o else 0] for o in odd])
    b.cap(rim, SACK_HEIGHT * 0.82, MOUTH, True)
    return b.finish(name)


def render(objs, path):
    scene = bpy.context.scene
    m = bpy.data.materials["goods"]
    m.use_nodes = True
    nodes, links = m.node_tree.nodes, m.node_tree.links
    attr, gamma = nodes.new("ShaderNodeVertexColor"), nodes.new("ShaderNodeGamma")
    attr.layer_name = "Color"
    gamma.inputs[1].default_value = 2.2
    links.new(attr.outputs[0], gamma.inputs[0])
    links.new(gamma.outputs[0], nodes["Principled BSDF"].inputs["Base Color"])
    nodes["Principled BSDF"].inputs["Roughness"].default_value = 1.0
    x = 0.0
    for o in objs:
        if o.name.startswith("log"):
            o.rotation_euler = (math.pi / 2, 0, 0.7)
            o.location = (x + 0.3, 0, LOG_REACH)
            x += 0.6
        else:
            o.location = (x + 0.2, 0, SACK_HEIGHT / 2)
            x += 0.4
    bpy.ops.mesh.primitive_plane_add(size=30)
    ground = bpy.data.materials.new("ground")
    ground.use_nodes = True
    ground.node_tree.nodes["Principled BSDF"].inputs["Base Color"].default_value = (0.25, 0.5, 0.15, 1)
    bpy.context.object.data.materials.append(ground)
    sun = bpy.data.objects.new("sun", bpy.data.lights.new("sun", "SUN"))
    sun.data.energy = 3.0
    sun.rotation_euler = (0.7, 0.3, 0.6)
    cam = bpy.data.objects.new("cam", bpy.data.cameras.new("cam"))
    cam.data.type = "ORTHO"
    cam.data.ortho_scale = x + 0.1
    cam.location = (x / 2, -8, 8.1)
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
    for kind, count, build in (("log", 3, log), ("sack", 2, sack)):
        bm, image = load(SOURCE % kind)
        light = brightness(bm, image)
        parts = loose_parts(bm)
        assert len(parts) == count, "%s: %d parts" % (kind, len(parts))
        objs = [build("%s_%d" % (kind, i), Source(bm, part, light), *([LOG_LENGTHS[i]] if kind == "log" else []))
                for i, part in enumerate(parts)]
        bpy.ops.object.select_all(action="DESELECT")
        for o in objs:
            o.select_set(True)
        bpy.ops.export_scene.gltf(filepath=os.path.join(MODELS, kind + "s.glb"), export_format="GLB",
                                  use_selection=True, export_yup=True, export_texcoords=False,
                                  export_vertex_color="ACTIVE", export_all_vertex_colors=False)
        done += objs
    if options.render:
        render(done, options.render)


main()
