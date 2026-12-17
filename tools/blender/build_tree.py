"""Turns the Tripo tree download into godot/models/tree_a.glb, the round trees' model
(props.gd): a HEIGHT m tree with flat colours, the trunk and crown as two separate meshes.
Headless:

    blender -b --factory-startup -P tools/blender/build_tree.py -- \
        --src assets/props/tree/source/01-text-to-model/model.glb --out godot/models/tree_a.glb

Steps:
- joins the download's meshes and prints the triangle count;
- reads each face's colour from the Tripo base-colour texture (mean of its corners' UVs) and
  classifies it by hue: green = crown, the rest = trunk; then a few neighbour-majority passes
  remove speckle;
- scales the model to HEIGHT, puts the trunk foot's centre (mean of the trunk faces in the
  bottom FOOT_BAND metres) at the origin, foot on z = 0;
- raises the crown's base to CROWN_BASE: below the download's crown base everything is
  stretched up (the trunk grows), above it squashed down to keep the top at HEIGHT, so a dwarf
  (1.2 m) walks under the leaves;
- the trunk keeps the download's faces, narrowed around the vertical axis to a TRUNK_FOOT-wide
  foot (the download's is about twice the game's);
- the crown is rebuilt calm: the download's is a crumpled ball of small spiky facets. An
  icosphere (ICO_SUBDIV) is pushed out along each vertex's direction to the download crown's
  outer surface, the radii smoothed over neighbours (SMOOTH_PASSES), so only the big lumps
  stay, in large flat facets; those lumps (the radii's departure from the ellipsoid of the
  crown's box) are scaled up (LUMPS), so it reads as a leafy crown, not an egg; then it is fitted
  back into the download crown's box;
- colours are the game's procedural tree albedos (godot/props.gd): one bark colour, two leaf
  greens chosen by the texture's brightness (above / below the median) of the download face
  nearest each new facet, then neighbour-majority passes, so the light and dark patches are a
  few large ones;
- drops UVs and images, exports a glTF binary (Y up) with two meshes, "trunk" and "crown".
"""

import argparse
import colorsys
import sys

import bmesh
import bpy
import numpy as np
from mathutils import Vector
from mathutils.bvhtree import BVHTree

HEIGHT = 3.5
FOOT_BAND = 0.3
TRUNK_FOOT = 0.3  # m, widest foot extent after narrowing (game trunk: 0.26-0.3 m)
CROWN_BASE = 1.7  # m, the crown's lowest point
ICO_SUBDIV = 3  # 320 triangles (Blender counts the base icosahedron as 1)
SMOOTH_PASSES = 2
LUMPS = 3.0  # the smoothed lumps (radii off the crown's ellipsoid) scaled by this
COLOUR_PASSES = 3
BARK = "7a5236"
LEAVES_LIGHT = "5fae4e"
LEAVES_DARK = "4f9a43"


def args():
    argv = sys.argv[sys.argv.index("--") + 1:] if "--" in sys.argv else []
    p = argparse.ArgumentParser()
    p.add_argument("--src", required=True)
    p.add_argument("--out", required=True)
    return p.parse_args(argv)


def srgb(hex_):
    # glTF base colour factors are linear.
    c = [int(hex_[i:i + 2], 16) / 255 for i in (0, 2, 4)]
    return [x / 12.92 if x <= 0.04045 else ((x + 0.055) / 1.055) ** 2.4 for x in c] + [1.0]


def flat_material(name, hex_):
    m = bpy.data.materials.new(name)
    m.use_nodes = True
    bsdf = m.node_tree.nodes["Principled BSDF"]
    bsdf.inputs["Base Color"].default_value = srgb(hex_)
    bsdf.inputs["Roughness"].default_value = 0.9
    bsdf.inputs["Metallic"].default_value = 0.0
    return m


def base_colour_image(obj):
    for slot in obj.material_slots:
        if slot.material and slot.material.use_nodes:
            for n in slot.material.node_tree.nodes:
                if n.type == "TEX_IMAGE" and n.image:
                    return n.image
    raise SystemExit("no base-colour texture on the download")


def majority(bm, flags, passes):
    """Flips each face's flag to its edge neighbours' majority, `passes` times."""
    for _ in range(passes):
        new = flags.copy()
        for f in bm.faces:
            nb = {g.index for e in f.edges for g in e.link_faces if g is not f}
            k = sum(flags[i] for i in nb)
            if k * 2 > len(nb):
                new[f.index] = True
            elif k * 2 < len(nb):
                new[f.index] = False
        flags = new
    return flags


def only_faces(bm, keep):
    """A copy of `bm` with only the faces whose index is in `keep`."""
    out = bm.copy()
    out.faces.ensure_lookup_table()
    bmesh.ops.delete(out, geom=[f for f in out.faces if f.index not in keep], context="FACES")
    out.faces.ensure_lookup_table()
    return out


def calm_crown(src, light_layer):
    """The crown rebuilt as an icosphere pushed out to `src`'s outer surface (see the header);
    each face's material: 0 light, 1 dark, from the nearest `src` face's `light_layer`."""
    bvh = BVHTree.FromBMesh(src)
    co = np.array([v.co[:] for v in src.verts])
    c = Vector(((co.min(0) + co.max(0)) / 2).tolist())
    far = float(np.ptp(co, axis=0).max()) * 2
    bm = bmesh.new()
    bmesh.ops.create_icosphere(bm, subdivisions=ICO_SUBDIV, radius=1.0)
    bm.verts.ensure_lookup_table()
    dirs = [v.co.normalized() for v in bm.verts]
    r = np.full(len(dirs), np.nan)
    for i, d in enumerate(dirs):
        hit, _, _, _ = bvh.ray_cast(c + d * far, -d)
        if hit is not None and (hit - c).dot(d) > 0:  # the outer surface on that side
            r[i] = (hit - c).length
    nbrs = [[e.other_vert(v).index for e in v.link_edges] for v in bm.verts]
    misses = int(np.isnan(r).sum())
    while np.isnan(r).any():  # rays through the trunk's hole: their neighbours' mean
        for i in np.flatnonzero(np.isnan(r)):
            known = [r[j] for j in nbrs[i] if not np.isnan(r[j])]
            if known:
                r[i] = np.mean(known)
    for _ in range(SMOOTH_PASSES):
        r = np.array([(r[i] + np.mean(r[nbrs[i]])) / 2 for i in range(len(r))])
    # The lumps: the radii's departure from the ellipsoid of the crown's box, scaled by LUMPS.
    half = np.ptp(co, axis=0) / 2
    e = np.array([1 / np.linalg.norm(np.array(d[:]) / half) for d in dirs])
    r = e + (r - e) * LUMPS
    new = np.array([(c + d * ri)[:] for d, ri in zip(dirs, r)])
    # Back to the download crown's box (its base at CROWN_BASE, its top at HEIGHT).
    new = co.min(0) + (new - new.min(0)) * np.ptp(co, axis=0) / np.ptp(new, axis=0)
    for v, p in zip(bm.verts, new):
        v.co = Vector(p.tolist())
    bm.faces.ensure_lookup_table()
    light = np.array([src.faces[bvh.find_nearest(f.calc_center_median())[2]][light_layer] == 1
                      for f in bm.faces])
    light = majority(bm, light, COLOUR_PASSES)
    for f in bm.faces:
        f.material_index = 0 if light[f.index] else 1
        f.smooth = False
    print(f"tree: crown rebuilt from {len(src.faces)} to {len(bm.faces)} triangles, "
          f"{misses} rays through holes, radius {r.min():.2f} to {r.max():.2f} m, "
          f"{int(light.sum())} light / {int((~light).sum())} dark facets")
    return bm


def mesh_object(name, bm, mats):
    me = bpy.data.meshes.new(name)
    bm.to_mesh(me)
    for m in mats:
        me.materials.append(m)
    obj = bpy.data.objects.new(name, me)
    bpy.context.scene.collection.objects.link(obj)
    co = np.array([v.co[:] for v in me.vertices])
    print(f"tree: {name}: {len(me.polygons)} triangles, x [{co[:, 0].min():.2f}, {co[:, 0].max():.2f}] "
          f"y [{co[:, 1].min():.2f}, {co[:, 1].max():.2f}] z [{co[:, 2].min():.2f}, {co[:, 2].max():.2f}]")
    return obj


def main():
    a = args()
    bpy.ops.wm.read_factory_settings(use_empty=True)
    bpy.ops.import_scene.gltf(filepath=a.src)
    meshes = [o for o in bpy.context.scene.objects if o.type == "MESH"]
    if not meshes:
        raise SystemExit("no mesh in " + a.src)
    bpy.ops.object.select_all(action="DESELECT")
    for o in meshes:
        o.select_set(True)
    bpy.context.view_layer.objects.active = meshes[0]
    if len(meshes) > 1:
        bpy.ops.object.join()
    obj = bpy.context.view_layer.objects.active
    bpy.ops.object.parent_clear(type="CLEAR_KEEP_TRANSFORM")
    bpy.ops.object.transform_apply(location=True, rotation=True, scale=True)

    img = base_colour_image(obj)
    w, h = img.size
    px = np.array(img.pixels[:], dtype=np.float32).reshape(h, w, img.channels)[:, :, :3]

    bm = bmesh.new()
    bm.from_mesh(obj.data)
    bmesh.ops.triangulate(bm, faces=[f for f in bm.faces if len(f.verts) > 3])
    bm.faces.ensure_lookup_table()
    print(f"tree: download {len(bm.faces)} triangles, {len(bm.verts)} vertices, texture {w}x{h}")
    uv = bm.loops.layers.uv.active

    # Per-face colour from the texture.
    hue, sat, val = [], [], []
    for f in bm.faces:
        cs = []
        for lp in f.loops:
            u, v = lp[uv].uv
            cs.append(px[min(h - 1, max(0, int(v * h))), min(w - 1, max(0, int((u % 1) * w)))])
        c = np.mean(cs, axis=0)
        hh, ss, vv = colorsys.rgb_to_hsv(*[float(x) for x in c])
        hue.append(hh * 360)
        sat.append(ss)
        val.append(vv)
    hue, sat, val = np.array(hue), np.array(sat), np.array(val)
    green = majority(bm, (hue > 65) & (hue < 180) & (sat > 0.12), 3)
    print(f"tree: crown {int(green.sum())} faces, trunk {int((~green).sum())} faces")
    med = np.median(val[green])
    light_layer = bm.faces.layers.int.new("light")
    for f in bm.faces:
        f[light_layer] = int(val[f.index] >= med)

    # Scale and place: the trunk foot's centre at the origin, the top at HEIGHT.
    co = np.array([v.co[:] for v in bm.verts])
    zmin, zmax = co[:, 2].min(), co[:, 2].max()
    s = HEIGHT / (zmax - zmin)
    trunk_v = {v.index for f in bm.faces if not green[f.index] for v in f.verts}
    foot = np.array([co[i] for i in trunk_v if co[i][2] < zmin + FOOT_BAND / s]) * s
    if not len(foot):
        raise SystemExit("no trunk vertex near the ground: classification failed")
    centre = Vector(((foot[:, 0].min() + foot[:, 0].max()) / 2,
                     (foot[:, 1].min() + foot[:, 1].max()) / 2, zmin * s))
    for v in bm.verts:
        v.co = v.co * s - centre
    print(f"tree: scale x{s:.4f}")

    # Raise the crown's base to CROWN_BASE, its top staying at HEIGHT.
    base = min(v.co.z for f in bm.faces if green[f.index] for v in f.verts)
    for v in bm.verts:
        z = v.co.z
        v.co.z = (z * CROWN_BASE / base if z < base
                  else CROWN_BASE + (z - base) * (HEIGHT - CROWN_BASE) / (HEIGHT - base))
    print(f"tree: crown base {base:.2f} m raised to {CROWN_BASE} m (trunk below x{CROWN_BASE / base:.3f}, "
          f"crown x{(HEIGHT - CROWN_BASE) / (HEIGHT - base):.3f} in height)")

    # Trunk: the download's faces, narrowed to a TRUNK_FOOT-wide foot (its top is inside the
    # crown, so the join is hidden).
    trunk = only_faces(bm, {i for i in range(len(bm.faces)) if not green[i]})
    tco = np.array([v.co[:] for v in trunk.verts])
    tfoot = tco[tco[:, 2] < FOOT_BAND]
    k = TRUNK_FOOT / max(np.ptp(tfoot[:, 0]), np.ptp(tfoot[:, 1]))
    for v in trunk.verts:
        v.co.x *= k
        v.co.y *= k
    for f in trunk.faces:
        f.material_index = 0
        f.smooth = False
    print(f"tree: trunk narrowed x{k:.3f} to a {TRUNK_FOOT} m foot")
    crown_src = only_faces(bm, {i for i in range(len(bm.faces)) if green[i]})
    crown = calm_crown(crown_src, crown_src.faces.layers.int["light"])
    bm.free()
    crown_src.free()

    for o in list(bpy.context.scene.objects):
        bpy.data.objects.remove(o)
    for im in list(bpy.data.images):
        bpy.data.images.remove(im)
    mesh_object("trunk", trunk, [flat_material("bark", BARK)])
    mesh_object("crown", crown, [flat_material("leaves", LEAVES_LIGHT),
                                 flat_material("leaves_dark", LEAVES_DARK)])
    trunk.free()
    crown.free()

    bpy.ops.export_scene.gltf(filepath=a.out, export_format="GLB", export_yup=True,
                              export_texcoords=False, export_normals=True, export_materials="EXPORT",
                              export_animations=False, use_selection=False)
    print("tree: wrote " + a.out)


main()
