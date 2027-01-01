extends SceneTree
## Builds the head layering test pieces for the creator's --shots (docs/creator.md "Character creator",
## "Head layers"), fitted to the male_v3 base's head: a hair cap with a long back and its region
## map (hair_top, hair_sides, hair_back, hair_long), eyebrows and a moustache, all rigid on Head,
## saved as scenes (.scn), a region texture (.res) and sidecars in res://creator/tests/head/<slot>/.
## Simple shapes made here, no import step. Not in the catalogue: only the creator's --shots loads
## them. Rebuild after the base's head changes:
##
##     tools/xvfb-godot --headless --path godot --script res://creator/tests/build_head_pieces.gd

const Catalogue := preload("res://creator/catalogue.gd")
const DwarfRig := preload("res://creator/dwarf_rig.gd")
const BASE_ID := "male_v3"
const BONE := "Head"
const OUT_DIR := "res://creator/tests/head"
## Hair cap: how far it stands off the head (metres), and how far down it reaches (degrees from
## the top) in front, on the sides and at the back; a smooth curve between.
const CAP_OFFSET := 0.012
const CAP_FRONT_DEG := 62.0
const CAP_BACK_DEG := 150.0
## Its regions, by angle from the top: hair_top above TOP_DEG, hair_long below LONG_DEG, between
## them hair_back within BACK_SECTOR_DEG of straight behind, else hair_sides.
const TOP_DEG := 48.0
const LONG_DEG := 100.0
const BACK_SECTOR_DEG := 60.0
const REGION_IDS := {"hair_top": 1, "hair_sides": 2, "hair_back": 3, "hair_long": 4}
const MAP_SIZE := 256


func _init() -> void:
	var problem := _build()
	if problem != "":
		push_error("build_head_pieces: " + problem)
	quit(1 if problem != "" else 0)


func _build() -> String:
	var cat := Catalogue.new()
	cat.load_all()
	var rig := DwarfRig.new()
	if not rig.build(cat.base(BASE_ID)):
		return "base %s does not load: %s" % [BASE_ID, rig.errors]
	var bi := rig.skeleton.find_bone(BONE)
	if bi < 0:
		return "no bone %s in %s" % [BONE, BASE_ID]
	var joint: Vector3 = rig._skel_to_rig * rig.skeleton.get_bone_global_rest(bi).origin
	# The head: body vertices (bind pose, in the rig's metres) weighted mostly to Head or a bone
	# under it.
	var skel := rig.skeleton
	var head := AABB()
	var found := 0
	for mi: MeshInstance3D in skel.find_children("*", "MeshInstance3D", true, false):
		if mi.skin == null:
			continue
		var to_rig := Transform3D.IDENTITY
		var n: Node = mi
		while n != rig:
			to_rig = (n as Node3D).transform * to_rig
			n = n.get_parent()
		var in_head := []
		for k in mi.skin.get_bind_count():
			var bone := skel.find_bone(mi.skin.get_bind_name(k)) if mi.skin.get_bind_name(k) != "" else mi.skin.get_bind_bone(k)
			while bone >= 0 and bone != bi:
				bone = skel.get_bone_parent(bone)
			in_head.append(bone == bi)
		for si in mi.mesh.get_surface_count():
			var a := mi.mesh.surface_get_arrays(si)
			var verts: PackedVector3Array = a[Mesh.ARRAY_VERTEX]
			var bones: PackedInt32Array = a[Mesh.ARRAY_BONES]
			var weights: PackedFloat32Array = a[Mesh.ARRAY_WEIGHTS]
			var per := bones.size() / verts.size()
			for vi in verts.size():
				var w := 0.0
				for k in per:
					if in_head[bones[vi * per + k]]:
						w += weights[vi * per + k]
				var p: Vector3 = to_rig * verts[vi]
				if w > 0.5:
					head = AABB(p, Vector3.ZERO) if found == 0 else head.expand(p)
					found += 1
	rig.free()
	if found < 100:
		return "only %d head vertices above %s" % [found, BONE]
	# A round head: the width sets the depth too (the nose would stretch it forwards).
	var r := Vector3(head.size.x / 2.0, head.size.y / 2.0, head.size.x / 2.0)
	var centre := head.get_center() - joint
	centre.z = head.position.z + head.size.z - r.z - joint.z - 0.01
	print("build_head_pieces: Head joint %s, %d head vertices, head box %s, centre %s from the joint, radii %s" % [
		joint, found, head, centre, r])

	var hair := _material("hair", Color("6b4126"))
	_save_piece("hair", "hair_cap_test", _cap(centre, r + Vector3.ONE * CAP_OFFSET, hair), {
		"name": "Test hair cap (long back)",
		"colours": [{"id": "hair", "label": "Hair", "material": "hair", "shared": "hair"}],
		"regions": {"map": "hair_cap_test_regions.res", "channel": "r", "ids": REGION_IDS},
	})
	ResourceSaver.save(ImageTexture.create_from_image(_region_map()), OUT_DIR.path_join("hair/hair_cap_test_regions.res"))
	# Eyebrows: two flat bars over the eyes; moustache: one under the nose.
	var brow := _material("hair", Color("6b4126"))
	var brows := MeshInstance3D.new()
	var st := SurfaceTool.new()
	st.begin(Mesh.PRIMITIVE_TRIANGLES)
	for side in [-1.0, 1.0]:
		var at := centre + _on(r + Vector3.ONE * 0.004, 74.0, side * 20.0)
		_box(st, at, Vector3(0.032, 0.007, 0.008), side * -8.0)
	st.set_material(brow)
	brows.mesh = st.commit()
	_save_piece("eyebrows", "eyebrows_test", brows, {
		"name": "Test eyebrows",
		"colours": [{"id": "hair", "label": "Eyebrows", "material": "hair", "shared": "hair"}],
	})
	var tache := MeshInstance3D.new()
	st = SurfaceTool.new()
	st.begin(Mesh.PRIMITIVE_TRIANGLES)
	_box(st, centre + _on(r + Vector3.ONE * 0.03, 104.0, 0.0), Vector3(0.07, 0.014, 0.014), 0.0)
	st.set_material(_material("hair", Color("6b4126")))
	tache.mesh = st.commit()
	_save_piece("moustache", "moustache_test", tache, {
		"name": "Test moustache",
		"colours": [{"id": "hair", "label": "Moustache", "material": "hair", "shared": "beard"}],
	})
	return ""


## The point of an ellipsoid of radii `r` at `polar` degrees from the top and `azimuth` degrees
## round from the front (+Z), towards +X.
func _on(r: Vector3, polar: float, azimuth: float) -> Vector3:
	var t := deg_to_rad(polar)
	var f := deg_to_rad(azimuth)
	return Vector3(sin(t) * sin(f) * r.x, cos(t) * r.y, sin(t) * cos(f) * r.z)


## How far down the cap reaches at `azimuth` (0 front, 180 back), in degrees from the top.
func _reach(azimuth: float) -> float:
	return lerpf(CAP_FRONT_DEG, CAP_BACK_DEG, (1.0 - cos(deg_to_rad(azimuth))) / 2.0)


## The cap: an ellipsoid shell from the top down to `_reach`, its UV the angles (u: azimuth over
## 360, v: polar over 180), so the region map is drawn from the same angles.
func _cap(centre: Vector3, r: Vector3, mat: Material) -> MeshInstance3D:
	var st := SurfaceTool.new()
	st.begin(Mesh.PRIMITIVE_TRIANGLES)
	var cols := 64
	var rows := 32
	var grid := []
	for i in cols + 1:
		var az := 360.0 * i / cols
		var column := []
		for j in rows + 1:
			var polar := _reach(az) * j / rows
			column.append([centre + _on(r, polar, az), Vector2(az / 360.0, polar / 180.0), _on(r, polar, az).normalized()])
		grid.append(column)
	for i in cols:
		for j in rows:
			var q := [grid[i][j], grid[i + 1][j], grid[i + 1][j + 1], grid[i][j + 1]]
			for k in [0, 1, 2, 0, 2, 3]:
				st.set_uv(q[k][1])
				st.set_normal(q[k][2])
				st.add_vertex(q[k][0])
	st.set_material(mat)
	var mi := MeshInstance3D.new()
	mi.mesh = st.commit()
	return mi


## Region ids x 25 in the red channel, by the cap's UV angles; 0 past the cap's edge.
func _region_map() -> Image:
	var img := Image.create(MAP_SIZE, MAP_SIZE, false, Image.FORMAT_RGB8)
	for y in MAP_SIZE:
		for x in MAP_SIZE:
			var az := 360.0 * (x + 0.5) / MAP_SIZE
			var polar := 180.0 * (y + 0.5) / MAP_SIZE
			var id := 0
			if polar <= _reach(az) + 1.0:
				var behind := absf(az - 180.0) <= BACK_SECTOR_DEG
				if polar < TOP_DEG:
					id = REGION_IDS.hair_top
				elif polar >= LONG_DEG:
					id = REGION_IDS.hair_long
				else:
					id = REGION_IDS.hair_back if behind else REGION_IDS.hair_sides
			img.set_pixel(x, y, Color8(id * 25, 0, 0))
	return img


## A box of `size` at `at`, turned `roll` degrees about Z.
func _box(st: SurfaceTool, at: Vector3, size: Vector3, roll: float) -> void:
	var b := Basis(Vector3.BACK, deg_to_rad(roll))
	var h := size / 2.0
	var faces := [
		[Vector3.RIGHT, Vector3.UP, Vector3.BACK], [Vector3.LEFT, Vector3.UP, Vector3.FORWARD],
		[Vector3.UP, Vector3.BACK, Vector3.RIGHT], [Vector3.DOWN, Vector3.FORWARD, Vector3.RIGHT],
		[Vector3.BACK, Vector3.UP, Vector3.LEFT], [Vector3.FORWARD, Vector3.UP, Vector3.RIGHT],
	]
	for f in faces:
		var n: Vector3 = f[0]
		var u: Vector3 = f[1]
		var v: Vector3 = f[2]
		var c := [n - u - v, n + u - v, n + u + v, n - u + v]
		for k in [0, 1, 2, 0, 2, 3]:
			st.set_normal(b * n)
			st.set_uv(Vector2(0.5, 0.5))
			st.add_vertex(at + b * (c[k] * h))


func _material(name: String, colour: Color) -> StandardMaterial3D:
	var m := StandardMaterial3D.new()
	m.resource_name = name
	m.albedo_color = colour
	m.roughness = 0.9
	return m


## Saves `mi` under a root node as <OUT_DIR>/<slot>/<id>.scn with its sidecar (`extra` merged in).
func _save_piece(slot: String, id: String, mi: MeshInstance3D, extra: Dictionary) -> void:
	var dir := OUT_DIR.path_join(slot)
	DirAccess.make_dir_recursive_absolute(dir)
	var root := Node3D.new()
	root.name = id
	mi.name = "Mesh"
	root.add_child(mi)
	mi.owner = root
	var scene := PackedScene.new()
	scene.pack(root)
	ResourceSaver.save(scene, dir.path_join(id + ".scn"))
	root.free()
	var sidecar := {
		"format": 1,
		"_about": "Head layering test only (creator --shots), not in the catalogue. Built by res://creator/tests/build_head_pieces.gd.",
		"slot": slot,
		"placeholder": true,
		"mode": "rigid",
		"bone": BONE,
		"bases": [BASE_ID],
		"model": id + ".scn",
	}
	sidecar.merge(extra)
	var f := FileAccess.open(dir.path_join(id + ".json"), FileAccess.WRITE)
	f.store_string(JSON.stringify(sidecar, "  ", false) + "\n")
	f.close()
	print("build_head_pieces: wrote ", dir.path_join(id + ".json"))
