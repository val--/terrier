extends SceneTree
## Builds the regions test piece for the creator's --shots (docs/creator.md "Character creator"): a
## skinned shell cut from the male_v3 base's own body where its region map says torso, pushed out
## OFFSET_M, with the base's weights, skin and skeleton, saved as a GLB and its sidecar in
## res://creator/tests/regions/top/. Not in the catalogue: only the creator's --shots loads it.
## Rebuild it when the base's mesh or rest pose changes (--shots then refuses it), then import:
##
##     tools/xvfb-godot --headless --path godot --script res://creator/tests/build_region_shell.gd
##     tools/xvfb-godot --headless --path godot --import

const BASE := "res://models/bases/male_v3/base.json"
const BASE_ID := "male_v3"
const REGION := "torso"
const OUT_DIR := "res://creator/tests/regions/top"
const ID := "torso_shell_placeholder"
## How far the shell stands off the body, in metres at the dwarf's height.
const OFFSET_M := 0.009
const CHANNELS := {"r": 0, "g": 1, "b": 2}


func _init() -> void:
	var problem := _build()
	if problem != "":
		push_error("build_region_shell: " + problem)
	quit(1 if problem != "" else 0)


func _build() -> String:
	var base: Dictionary = JSON.parse_string(FileAccess.get_file_as_string(BASE))
	var dir := BASE.get_base_dir()
	var clips: Dictionary = JSON.parse_string(FileAccess.get_file_as_string(dir.path_join(base.clips)))
	var model: Node = (load(dir.path_join(base.model)) as PackedScene).instantiate()
	var skel: Skeleton3D = model.find_children("*", "Skeleton3D", true, false)[0]
	var bodies := skel.find_children("*", "MeshInstance3D", true, false).filter(func(m): return m.skin != null)
	if bodies.size() != 1:
		return "%s: expected one skinned body, found %d" % [base.model, bodies.size()]
	var body: MeshInstance3D = bodies[0]
	var regions := (load(dir.path_join(base.regions.map)) as Texture2D).get_image()
	if regions.is_compressed():
		regions.decompress()
	var channel: int = CHANNELS[base.regions.channel]
	var want: int = base.regions.ids[REGION]
	# Model units per metre: the creator scales the body's rest height to clips.height_m.
	var offset: float = OFFSET_M * body.get_aabb().size.y / clips.height_m

	var mat := StandardMaterial3D.new()
	mat.resource_name = "cloth"
	mat.albedo_color = Color("6f7f99")
	mat.roughness = 0.9
	var mesh := ArrayMesh.new()
	var triangles := 0
	for si in body.mesh.get_surface_count():
		var a := body.mesh.surface_get_arrays(si)
		var verts: PackedVector3Array = a[Mesh.ARRAY_VERTEX]
		var normals: PackedVector3Array = a[Mesh.ARRAY_NORMAL]
		var uvs: PackedVector2Array = a[Mesh.ARRAY_TEX_UV]
		var bones: PackedInt32Array = a[Mesh.ARRAY_BONES]
		var weights: PackedFloat32Array = a[Mesh.ARRAY_WEIGHTS]
		var index: PackedInt32Array = a[Mesh.ARRAY_INDEX]
		var per := bones.size() / verts.size()  # bone influences per vertex: 4 or 8
		var remap := {}
		var ov := PackedVector3Array()
		var on := PackedVector3Array()
		var ouv := PackedVector2Array()
		var ob := PackedInt32Array()
		var ow := PackedFloat32Array()
		var oi := PackedInt32Array()
		for t in range(0, index.size(), 3):
			var uv := (uvs[index[t]] + uvs[index[t + 1]] + uvs[index[t + 2]]) / 3.0
			if _region_at(regions, uv, channel) != want:
				continue
			triangles += 1
			for k in 3:
				var vi := index[t + k]
				if not remap.has(vi):
					remap[vi] = ov.size()
					ov.append(verts[vi] + normals[vi] * offset)
					on.append(normals[vi])
					ouv.append(uvs[vi])
					ob.append_array(bones.slice(vi * per, vi * per + per))
					ow.append_array(weights.slice(vi * per, vi * per + per))
				oi.append(remap[vi])
		if oi.is_empty():
			continue
		var out := []
		out.resize(Mesh.ARRAY_MAX)
		out[Mesh.ARRAY_VERTEX] = ov
		out[Mesh.ARRAY_NORMAL] = on
		out[Mesh.ARRAY_TEX_UV] = ouv
		out[Mesh.ARRAY_BONES] = ob
		out[Mesh.ARRAY_WEIGHTS] = ow
		out[Mesh.ARRAY_INDEX] = oi
		mesh.add_surface_from_arrays(Mesh.PRIMITIVE_TRIANGLES, out, [], {},
			Mesh.ARRAY_FLAG_USE_8_BONE_WEIGHTS if per == 8 else 0)
		mesh.surface_set_material(mesh.get_surface_count() - 1, mat)
	if triangles == 0:
		return "no triangle of %s in region %s" % [base.model, REGION]

	# The base's skeleton at rest, and the shell where the body sits under it.
	var root := Node3D.new()
	root.name = "Shell"
	var sk := Skeleton3D.new()
	sk.name = "Skeleton3D"
	root.add_child(sk)
	sk.owner = root
	for i in skel.get_bone_count():
		sk.add_bone(skel.get_bone_name(i))
	for i in skel.get_bone_count():
		sk.set_bone_parent(i, skel.get_bone_parent(i))
		sk.set_bone_rest(i, skel.get_bone_rest(i))
	sk.reset_bone_poses()
	var rel := Transform3D.IDENTITY
	var n: Node = body
	while n != skel:
		rel = (n as Node3D).transform * rel
		n = n.get_parent()
	var mi := MeshInstance3D.new()
	mi.name = ID
	mi.mesh = mesh
	mi.skin = body.skin.duplicate()
	sk.add_child(mi)
	mi.owner = root
	mi.transform = rel
	mi.skeleton = NodePath("..")

	DirAccess.make_dir_recursive_absolute(OUT_DIR)
	var doc := GLTFDocument.new()
	var state := GLTFState.new()
	var err := doc.append_from_scene(root, state)
	if err == OK:
		err = doc.write_to_filesystem(state, ProjectSettings.globalize_path(OUT_DIR.path_join(ID + ".glb")))
	root.free()
	model.free()
	if err != OK:
		return "glTF export failed: " + error_string(err)
	var sidecar := {
		"format": 1,
		"_about": "Regions test only (creator --shots), not in the catalogue: a shell cut from the %s base's own %s region, covering it. Built by res://creator/tests/build_region_shell.gd." % [BASE_ID, REGION],
		"name": "Torso shell",
		"slot": "top",
		"placeholder": true,
		"mode": "skinned",
		"bases": [BASE_ID],
		"covers": [REGION],
		"colours": [{"id": "cloth", "label": "Cloth", "material": "cloth", "palette": "cloth", "default": "#4a6fa8"}],
	}
	var f := FileAccess.open(OUT_DIR.path_join(ID + ".json"), FileAccess.WRITE)
	f.store_string(JSON.stringify(sidecar, "  ", false) + "\n")
	f.close()
	print("build_region_shell: %d triangles of %s, %.4f model units out, in %s" % [triangles, REGION, offset, OUT_DIR])
	return ""


## The region id at `uv` (nearest texel, as the creator's shader reads it).
func _region_at(img: Image, uv: Vector2, channel: int) -> int:
	var x := clampi(floori(uv.x * img.get_width()), 0, img.get_width() - 1)
	var y := clampi(floori(uv.y * img.get_height()), 0, img.get_height() - 1)
	return roundi(img.get_pixel(x, y)[channel] * 255.0 / 25.0)
