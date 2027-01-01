"""Builds the character creator's placeholder pieces from the current dwarf
(godot/models/dwarf.glb, read only) into godot/models/parts/<slot>/<id>.glb. Headless:

    blender -b --factory-startup -P tools/blender/build_creator_placeholders.py
    blender -b --factory-startup -P tools/blender/build_creator_placeholders.py -- --binding-test
    godot --headless --path godot --import

Placeholders only, to prove the creator's catalogue contract (docs/creator.md "Character creator"); the
real pieces come from Tripo later. The sidecars (<id>.json next to each GLB) are written by hand
and not touched here; the bone names below must match theirs.

- Binding test, only with --binding-test, into godot/creator/tests/skinned/<slot>/ (outside the
  catalogue: the creator's --shots loads them to check that skinned pieces follow the base's
  clips; the user never sees them, since on the legacy dwarf, whose clothes are fused, a shell
  only paints a second, ragged layer over what he wears): shells for top, bottom and footwear,
  the faces of the dwarf's own mesh whose vertices mostly follow the given bones, pushed out
  along their normals, with the dwarf's weights. Exported with the whole armature: same bone
  names, same rest pose, same units as dwarf.glb, which is what the contract asks of a skinned
  piece (it is fitted to that base's skeleton).
- Rigid (headwear, back, hair, beard, hand item): low-poly primitives placed on the dwarf at rest,
  then exported in the contract's rigid space: metres, Y up, facing +Z in Godot (Blender: Z up,
  facing -Y), origin at the joint of the bone the sidecar names.
"""

import math
import os
import sys

import bmesh
import bpy
from mathutils import Matrix, Vector

ROOT = os.path.normpath(os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", ".."))
SOURCE = os.path.join(ROOT, "godot/models/dwarf.glb")
PARTS = os.path.join(ROOT, "godot/models/parts")
BINDING_TEST = os.path.join(ROOT, "godot/creator/tests/skinned")
HEIGHT_M = 1.15  # godot/models/dwarf_clips.json height_m: the base's height in the game
# How far a skinned shell sits off the skin, in model units (about 9 mm at the game's scale).
SHELL_PUSH = 0.0075


def log(*parts):
    print("build_creator_placeholders:", *parts, flush=True)


def material(name, rgb=(0.9, 0.9, 0.9), rough=0.85):
    """A flat, double-sided material: the creator tints it per colour zone (by material name),
    so the name must stay exact: one material per name, shared by the pieces (a second `new`
    would be called "cloth.001")."""
    if name in bpy.data.materials:
        return bpy.data.materials[name]
    m = bpy.data.materials.new(name)
    m.use_nodes = True
    bsdf = m.node_tree.nodes["Principled BSDF"]
    bsdf.inputs["Base Color"].default_value = (*rgb, 1.0)
    bsdf.inputs["Roughness"].default_value = rough
    bsdf.inputs["Metallic"].default_value = 0.0
    m.use_backface_culling = False
    return m


def export(objects, path):
    bpy.ops.object.select_all(action="DESELECT")
    for o in objects:
        o.select_set(True)
    bpy.context.view_layer.objects.active = objects[0]
    os.makedirs(os.path.dirname(path), exist_ok=True)
    bpy.ops.export_scene.gltf(
        filepath=path,
        export_format="GLB",
        use_selection=True,
        export_animations=False,
        export_skins=True,
        export_def_bones=False,
        export_rest_position_armature=True,
        export_reset_pose_bones=True,
        export_influence_nb=4,
        export_materials="EXPORT",
        export_yup=True,
        export_apply=False,
        export_cameras=False,
        export_lights=False,
        export_extras=False,
    )
    log("wrote", os.path.relpath(path, ROOT))


# --- Skinned shells --------------------------------------------------------------------------------


def shell(arm, body, name, bones, mats):
    """The body's faces mostly weighted to `bones`, pushed out; `mats`: [(material, bones)], the
    first whose bones hold a face's first vertex wins (zones by material)."""
    obj = body.copy()
    obj.data = body.data.copy()
    obj.name = name
    obj.data.name = name
    bpy.context.scene.collection.objects.link(obj)
    names = {g.index: g.name for g in obj.vertex_groups}
    dominant = {}
    for v in obj.data.vertices:
        if v.groups:
            dominant[v.index] = names[max(v.groups, key=lambda g: g.weight).group]
    bm = bmesh.new()
    bm.from_mesh(obj.data)
    drop = [f for f in bm.faces
            if sum(dominant.get(v.index) in bones for v in f.verts) * 2 < len(f.verts)]
    bmesh.ops.delete(bm, geom=drop, context="FACES")
    loose = [v for v in bm.verts if not v.link_faces]
    bmesh.ops.delete(bm, geom=loose, context="VERTS")
    bm.normal_update()
    for v in bm.verts:
        v.co += v.normal * SHELL_PUSH
    obj.data.materials.clear()
    for m, _ in mats:
        obj.data.materials.append(m)
    for f in bm.faces:
        f.smooth = True
        # bmesh vertex indices still match the original mesh's (deleted ones are gone, kept ones
        # keep `index` until index_update), so `dominant` applies.
        first = dominant.get(f.verts[0].index)
        f.material_index = next((i for i, (_, b) in enumerate(mats) if first in b), 0)
    bm.to_mesh(obj.data)
    bm.free()
    if not obj.data.polygons:
        sys.exit(f"build_creator_placeholders: {name} kept no faces")
    log(f"{name}: {len(obj.data.polygons)} faces")
    return obj


# --- Rigid pieces ----------------------------------------------------------------------------------


def bounds(points):
    lo = Vector((min(p.x for p in points), min(p.y for p in points), min(p.z for p in points)))
    hi = Vector((max(p.x for p in points), max(p.y for p in points), max(p.z for p in points)))
    return lo, hi


class Rigid:
    """Collects primitives in the dwarf's model space (+X forward, +Y left, +Z up, rest pose),
    then writes them in the contract's rigid space around `bone`'s joint."""

    def __init__(self, name, mats):
        self.name = name
        self.bm = bmesh.new()
        self.mats = mats

    def add(self, kind, matrix, mat_index, **size):
        """A unit primitive (cones along their Z), moved by `matrix`, with material `mat_index`.
        "dome" is the top half of a sphere."""
        before = set(self.bm.verts)
        if kind in ("sphere", "dome"):
            bmesh.ops.create_uvsphere(self.bm, u_segments=14, v_segments=8, radius=1.0)
        elif kind == "cone":
            bmesh.ops.create_cone(self.bm, cap_ends=True, segments=size.get("segments", 12),
                                  radius1=size["r1"], radius2=size["r2"], depth=size["depth"])
        elif kind == "box":
            bmesh.ops.create_cube(self.bm, size=1.0)
        else:
            sys.exit(f"build_creator_placeholders: unknown primitive {kind}")
        new = [v for v in self.bm.verts if v not in before]
        if kind == "dome":
            bmesh.ops.delete(self.bm, geom=[v for v in new if v.co.z < -1e-4], context="VERTS")
            new = [v for v in new if v.is_valid]
        bmesh.ops.transform(self.bm, matrix=matrix, verts=new)
        for f in {f for v in new for f in v.link_faces}:
            f.material_index = mat_index

    def write(self, arm, bone, path, s):
        joint = arm.data.bones[bone].head_local
        # Model space -> contract space: about the joint, scaled to metres, turned so the
        # model's forward (+X) becomes -Y (Godot +Z after the glTF export).
        to_contract = Matrix.Rotation(-math.pi / 2, 4, "Z") @ Matrix.Scale(s, 4) @ Matrix.Translation(-joint)
        bmesh.ops.transform(self.bm, matrix=to_contract, verts=self.bm.verts)
        me = bpy.data.meshes.new(self.name)
        self.bm.to_mesh(me)
        self.bm.free()
        for m in self.mats:
            me.materials.append(m)
        for p in me.polygons:
            p.use_smooth = True
        obj = bpy.data.objects.new(self.name, me)
        bpy.context.scene.collection.objects.link(obj)
        log(f"{self.name}: {len(me.polygons)} faces on {bone}")
        export([obj], path)
        bpy.data.objects.remove(obj)


def trs(loc, scale=(1, 1, 1), rot=None):
    m = Matrix.Translation(Vector(loc)) @ (rot or Matrix())
    return m @ Matrix.Diagonal((*scale, 1.0))


def main():
    bpy.ops.wm.read_factory_settings(use_empty=True)
    bpy.ops.import_scene.gltf(filepath=SOURCE, disable_bone_shape=True)
    arm = next(o for o in bpy.data.objects if o.type == "ARMATURE")
    body = next(o for o in bpy.data.objects if o.type == "MESH" and o.vertex_groups)
    for o in [o for o in bpy.data.objects if o.type == "MESH" and o is not body]:
        bpy.data.objects.remove(o)  # the pickaxe
    for a in list(bpy.data.actions):
        bpy.data.actions.remove(a)
    arm.animation_data_clear()
    arm.data.pose_position = "REST"
    for pb in arm.pose.bones:
        pb.matrix_basis = Matrix()
    bpy.context.view_layer.update()
    verts = [v.co.copy() for v in body.data.vertices]
    height = max(v.z for v in verts) - min(v.z for v in verts)
    s = HEIGHT_M / height
    log(f"model height {height:.4f} units, {s:.4f} m per unit")

    # Skinned shells: same skeleton as the base.
    twist = lambda side, b: [f"{side}_{b}", f"{side}_{b}Twist01", f"{side}_{b}Twist02"]
    torso = {"Waist", "Spine01", "Spine02", "L_Clavicle", "R_Clavicle", *twist("L", "Upperarm"),
             *twist("R", "Upperarm")}
    legs = {"Pelvis", "L_KneeShareBone", "R_KneeShareBone"}
    for side in "LR":
        legs |= {*twist(side, "Thigh"), *twist(side, "Calf")}
    feet = {"L_Foot", "R_Foot", "L_ToeBase", "R_ToeBase"}
    pieces = [
        ("top", "tunic_shell_placeholder", torso, [(material("cloth"), torso)]),
        ("bottom", "trousers_shell_placeholder", legs, [(material("cloth"), legs)]),
        ("footwear", "boots_shell_placeholder", feet, [(material("leather"), feet)]),
    ]
    args = sys.argv[sys.argv.index("--") + 1:] if "--" in sys.argv else []
    if "--binding-test" in args:
        for slot, name, bones, mats in pieces:
            obj = shell(arm, body, name, bones, mats)
            export([arm, obj], os.path.join(BINDING_TEST, slot, name + ".glb"))
            bpy.data.objects.remove(obj)
    bpy.data.objects.remove(body)

    # Rigid pieces, sized from the dwarf at rest (the same shapes as godot/probes/variants.gd).
    bone = lambda b: arm.data.bones[b].head_local
    head_z = bone("Head").z
    top_lo, top_hi = bounds([v for v in verts if v.z > head_z])  # helmet and skull
    top_c = (top_lo + top_hi) / 2
    top_size = top_hi - top_lo
    head_lo, head_hi = bounds([v for v in verts if v.z > bone("NeckTwist01").z])

    # Hood: a dome over the helmet, tipped back so it leaves the face and falls to the nape.
    hood = Rigid("hood_placeholder", [material("cloth")])
    tip = Matrix.Rotation(math.radians(-28), 4, "Y")
    hood.add("dome", trs((top_c.x - 0.02, top_c.y, top_lo.z + 0.01),
                         (top_size.x * 0.62, top_size.y * 0.6, top_size.z * 0.95), tip), 0)
    hood.write(arm, "Head", os.path.join(PARTS, "headwear", "hood_placeholder.glb"), s)

    # Hat: brim, crown and band.
    hat = Rigid("hat_placeholder", [material("felt"), material("band")])
    brim_z = top_lo.z + top_size.z * 0.55
    hat.add("cone", trs((top_c.x, top_c.y, brim_z)), 0, r1=top_size.y * 0.74, r2=top_size.y * 0.72,
            depth=0.015, segments=20)
    crown_h = top_size.z * 0.75
    hat.add("cone", trs((top_c.x, top_c.y, brim_z + crown_h / 2)), 0, r1=top_size.y * 0.47,
            r2=top_size.y * 0.36, depth=crown_h, segments=16)
    hat.add("cone", trs((top_c.x, top_c.y, brim_z + 0.025)), 1, r1=top_size.y * 0.465,
            r2=top_size.y * 0.455, depth=0.03, segments=16)
    hat.write(arm, "Head", os.path.join(PARTS, "headwear", "hat_placeholder.glb"), s)

    # Hair bun at the back of the head.
    bun = Rigid("bun_placeholder", [material("hair")])
    bun.add("sphere", trs((top_lo.x + 0.015, top_c.y, top_c.z + top_size.z * 0.15), (0.045, 0.05, 0.045)), 0)
    bun.write(arm, "Head", os.path.join(PARTS, "hair", "bun_placeholder.glb"), s)

    # Long beard: a soft teardrop hanging from the chin, in front of the chest: a round mass and
    # a narrower tip, tilted forward a little.
    beard = Rigid("long_beard_placeholder", [material("hair")])
    chin = Vector((head_hi.x - 0.035, top_c.y, head_z - 0.03))
    beard.add("sphere", trs((chin.x, chin.y, chin.z - 0.06), (0.05, 0.08, 0.095)), 0)
    beard.add("sphere", trs((chin.x + 0.01, chin.y, chin.z - 0.16), (0.035, 0.05, 0.075)), 0)
    beard.write(arm, "Head", os.path.join(PARTS, "beard", "long_beard_placeholder.glb"), s)

    # Backpack on the upper back: bag and a bedroll on top (two colour zones).
    pack = Rigid("pack_placeholder", [material("bag"), material("roll")])
    neck_z, waist_z = bone("NeckTwist01").z, bone("Waist").z
    t_lo, t_hi = bounds([v for v in verts if waist_z < v.z < neck_z])
    depth, width, tall = 0.11, 0.22, 0.2
    centre = Vector((t_lo.x - depth / 2 + 0.015, (t_lo.y + t_hi.y) / 2, waist_z + (neck_z - waist_z) * 0.55))
    pack.add("box", trs(centre, (depth, width, tall)), 0)
    pack.add("cone", trs(centre + Vector((0, 0, tall / 2 + 0.03)), rot=Matrix.Rotation(math.pi / 2, 4, "X")),
             1, r1=0.035, r2=0.035, depth=0.26, segments=10)
    pack.write(arm, "Spine02", os.path.join(PARTS, "back", "pack_placeholder.glb"), s)

    # Mallet in the right fist, built in R_Tool's frame (Y up the handle, like the pickaxe).
    mallet = Rigid("mallet_placeholder", [material("wood"), material("iron")])
    tool = arm.data.bones["R_Tool"].matrix_local
    # bmesh cones run along their local Z: turn them onto the handle's Y.
    along_y = Matrix.Rotation(-math.pi / 2, 4, "X")
    mallet.add("cone", tool @ trs((0, 0.08, 0), rot=along_y), 0, r1=0.017, r2=0.015, depth=0.34, segments=8)
    mallet.add("box", tool @ trs((0, 0.25, 0), (0.15, 0.07, 0.07)), 1)
    mallet.write(arm, "R_Tool", os.path.join(PARTS, "hand_item", "mallet_placeholder.glb"), s)


if __name__ == "__main__":
    main()
