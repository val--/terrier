extends RefCounted
## A dwarf's arms and hands alone, as he sees them himself (dwarf_eye.gd): the part of each of his meshes, body and sleeves, that his arm
## bones carry, on the same skeleton and in the same materials, so they do what his arms do in his looks. The rest of him, his beard and
## his hat's brim, would stand before his eyes.

## His arms' bones, by the start of their names after the side.
const BONES := ["Upperarm", "Elbow", "Forearm", "Hand", "Index", "Mid", "Ring", "Pinky", "Thumb"]
## A triangle is an arm's when each of its corners is carried this much by those bones.
const SHARE := 0.85

## Past the cut they go on the way they went, to this share of the way out from his middle to the cut and this much narrower: his shoulder, seen
## from over it, not a sawn end. (Drawn in to one point of his chest, a sleeve was a fan of black and white rays.)
const INTO := 0.4
const NARROWS := 0.6
## A piece with fewer corners than this share of the largest is no arm (_drop_scraps).
const PIECE := 0.2
## His own upper arm is this much thinner, in metres: it came through the sleeve near the cut.
const UNDER := 0.035

## The arms cut out of each mesh, once: every dwarf of the same clothes shares them. Null when it has none.
static var _cut := {}


## The arms of `meshes`, each beside the one it is cut out of.
static func of(meshes: Array[MeshInstance3D]) -> Array[MeshInstance3D]:
	var out: Array[MeshInstance3D] = []
	for whole in meshes:
		if whole.skin == null or not whole.is_visible_in_tree():
			continue
		var skeleton: Skeleton3D = whole.get_node(whole.skeleton)
		var part := _part(whole, skeleton)
		if part == null:
			continue
		var arms := MeshInstance3D.new()
		arms.mesh = part
		arms.skin = whole.skin
		whole.get_parent().add_child(arms)
		arms.transform = whole.transform
		arms.skeleton = whole.skeleton
		for i in part.get_surface_count():
			arms.set_surface_override_material(i, whole.get_active_material(part.surface_get_name(i).to_int()))
		out.append(arms)
	return out


static func _part(whole: MeshInstance3D, skeleton: Skeleton3D) -> ArrayMesh:
	if _cut.has(whole.mesh):
		return _cut[whole.mesh]
	var skin := whole.skin
	var carries := PackedByteArray()
	var upper := PackedByteArray()
	var skin_deep := 0.0 if str(whole.name).begins_with("Slot_") else UNDER
	for i in skin.get_bind_count():
		var bone := skin.get_bind_name(i)
		if bone == "":
			bone = skeleton.get_bone_name(skin.get_bind_bone(i))
		upper.append(int(bone.substr(2).begins_with("Upperarm")))
		carries.append(int(BONES.any(func(b: String) -> bool: return bone.substr(2).begins_with(b))))
	var part := ArrayMesh.new()
	for s in whole.mesh.get_surface_count():
		var arrays := whole.mesh.surface_get_arrays(s)
		var bones: PackedInt32Array = arrays[Mesh.ARRAY_BONES]
		var weights: PackedFloat32Array = arrays[Mesh.ARRAY_WEIGHTS]
		var points: PackedVector3Array = arrays[Mesh.ARRAY_VERTEX]
		var each := bones.size() / points.size()
		var arm := PackedByteArray()
		arm.resize(points.size())
		for v in points.size():
			var share := 0.0
			for k in range(v * each, (v + 1) * each):
				if carries[bones[k]]:
					share += weights[k]
			arm[v] = int(share >= SHARE)
			if skin_deep > 0.0:
				var on_upper := 0.0
				for k in range(v * each, (v + 1) * each):
					on_upper += weights[k] * upper[bones[k]]
				points[v] -= arrays[Mesh.ARRAY_NORMAL][v] * skin_deep * on_upper
		var index: PackedInt32Array = arrays[Mesh.ARRAY_INDEX]
		_drop_scraps(points, index, arm)
		var kept := PackedInt32Array()
		var beside := {}  # the arm's corners each one past the cut is joined to
		var rim := {-1.0: PackedInt32Array(), 1.0: PackedInt32Array()}  # the last of each arm, by its side
		for t in range(0, index.size(), 3):
			var three := index.slice(t, t + 3)
			var ours := Array(three).filter(func(v: int) -> bool: return arm[v])
			if ours.is_empty():
				continue
			kept.append_array(three)
			if ours.size() < 3:
				for v: int in ours:
					rim[_side(points[v])].append(v)
				for v: int in three:
					if not arm[v]:
						beside[v] = beside.get(v, []) + ours
		if kept.is_empty():
			continue
		var ends := {}
		var middles := {}
		for side: float in rim:
			var middle := Vector3.ZERO
			for v: int in rim[side]:
				middle += points[v] / rim[side].size()
			middles[side] = middle
			ends[side] = middle * Vector3(1.0, 1.0, INTO)
		# What is past the cut goes on as the sleeve does there: its round, its way to the light and its place in the texture.
		var normals: PackedVector3Array = arrays[Mesh.ARRAY_NORMAL]
		var out := points.duplicate()
		for v: int in beside:
			var ours: Array = beside[v]
			var side := _side(points[ours[0]])
			var from := Vector3.ZERO
			var faces := Vector3.ZERO
			for o: int in ours:
				from += (points[o] - middles[side]) / ours.size()
				faces += normals[o]
			out[v] = ends[side] + from * NARROWS
			normals[v] = faces.normalized()
			for what: int in [Mesh.ARRAY_TEX_UV, Mesh.ARRAY_COLOR]:
				if arrays[what] != null:
					arrays[what][v] = arrays[what][ours[0]]
			for k in each:
				bones[v * each + k] = bones[ours[0] * each + k]
				weights[v * each + k] = weights[ours[0] * each + k]
		arrays[Mesh.ARRAY_VERTEX] = out
		arrays[Mesh.ARRAY_NORMAL] = normals
		arrays[Mesh.ARRAY_BONES] = bones
		arrays[Mesh.ARRAY_WEIGHTS] = weights
		arrays[Mesh.ARRAY_INDEX] = kept
		part.add_surface_from_arrays(Mesh.PRIMITIVE_TRIANGLES, arrays, [], {}, Mesh.ARRAY_FLAG_USE_8_BONE_WEIGHTS if each == 8 else 0)
		part.surface_set_name(part.get_surface_count() - 1, str(s))
	_cut[whole.mesh] = part if part.get_surface_count() > 0 else null
	return _cut[whole.mesh]


## Leaves out of `arm` the corners that hold to no sleeve nor arm: scraps of the trunk the rig hangs a little on an arm, whose triangles went across
## the view as long splinters. Corners at one place are one.
static func _drop_scraps(points: PackedVector3Array, index: PackedInt32Array, arm: PackedByteArray) -> void:
	var places := {}
	var place := PackedInt32Array()
	for at in points:
		place.append(places.get_or_add(at.snappedf(0.0001), places.size()))
	var leads := PackedInt32Array(range(places.size()))
	var lead := func(p: int) -> int:
		while leads[p] != p:
			leads[p] = leads[leads[p]]
			p = leads[p]
		return p
	for t in range(0, index.size(), 3):
		for k in 3:
			var a := index[t + k]
			var b := index[t + (k + 1) % 3]
			if arm[a] and arm[b]:
				leads[lead.call(place[a])] = lead.call(place[b])
	var sizes := {}
	for v in points.size():
		if arm[v]:
			var piece: int = lead.call(place[v])
			sizes[piece] = sizes.get(piece, 0) + 1
	for v in points.size():
		if arm[v] and sizes[lead.call(place[v])] < PIECE * sizes.values().max():
			arm[v] = 0


## The model faces its X axis, its arms spread along Z.
static func _side(at: Vector3) -> float:
	return 1.0 if at.z >= 0.0 else -1.0
