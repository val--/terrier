extends RefCounted
## A dwarf's arms and hands alone, as he sees them himself (dwarf_eye.gd): the part of each of his meshes, body and sleeves, that his arm
## bones carry, on the same skeleton and in the same materials, so they do what his arms do in his looks. The rest of him, his beard and
## his hat's brim, would stand before his eyes.

## His arms' bones, by the start of their names after the side.
const BONES := ["Upperarm", "Elbow", "Forearm", "Hand", "Index", "Mid", "Ring", "Pinky", "Thumb"]
## A triangle is an arm's when each of its corners is carried this much by those bones.
const SHARE := 0.5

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
	for i in skin.get_bind_count():
		var bone := skin.get_bind_name(i)
		if bone == "":
			bone = skeleton.get_bone_name(skin.get_bind_bone(i))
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
		var index: PackedInt32Array = arrays[Mesh.ARRAY_INDEX]
		var kept := PackedInt32Array()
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
		if kept.is_empty():
			continue
		# Where they are cut they are closed: what is past the cut is drawn in to one point, in the middle of it.
		var ends := {}
		for side: float in rim:
			var middle := Vector3.ZERO
			for v: int in rim[side]:
				middle += points[v] / rim[side].size()
			ends[side] = middle
		for v in points.size():
			var last: PackedInt32Array = rim[_side(points[v])]
			if arm[v] or last.is_empty():
				continue
			points[v] = ends[_side(points[v])]
			for k in each:
				bones[v * each + k] = bones[last[0] * each + k]
				weights[v * each + k] = weights[last[0] * each + k]
		arrays[Mesh.ARRAY_VERTEX] = points
		arrays[Mesh.ARRAY_BONES] = bones
		arrays[Mesh.ARRAY_WEIGHTS] = weights
		arrays[Mesh.ARRAY_INDEX] = kept
		part.add_surface_from_arrays(Mesh.PRIMITIVE_TRIANGLES, arrays, [], {}, Mesh.ARRAY_FLAG_USE_8_BONE_WEIGHTS if each == 8 else 0)
		part.surface_set_name(part.get_surface_count() - 1, str(s))
	_cut[whole.mesh] = part if part.get_surface_count() > 0 else null
	return _cut[whole.mesh]


## The model faces its X axis, its arms spread along Z.
static func _side(at: Vector3) -> float:
	return 1.0 if at.z >= 0.0 else -1.0
