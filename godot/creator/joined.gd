extends RefCounted
## A piece of plain-coloured surfaces as one surface: each surface is drawn apart, in every pass and for every dwarf in sight, and the
## miner's clothes had eight. Which one a corner was of is its UV.x, by which tint.gdshader takes its colours (`parts`).

## The most surfaces joined: tint.gdshader's PARTS.
const MOST := 16

## Mesh -> it joined; every dwarf of the same clothes shares it.
static var _joined := {}


## `mi`'s mesh joined, null when it is to stay as it is: of one surface, of too many, or with a texture.
static func of(mi: MeshInstance3D) -> ArrayMesh:
	var mesh := mi.mesh as ArrayMesh
	if mesh == null or mesh.get_surface_count() < 2 or mesh.get_surface_count() > MOST or mesh.get_blend_shape_count() > 0:
		return null
	for i in mesh.get_surface_count():
		var material := mi.get_active_material(i) as BaseMaterial3D
		if material == null or material.albedo_texture != null or mesh.surface_get_primitive_type(i) != Mesh.PRIMITIVE_TRIANGLES \
				or _eight_bones(mesh, i) != _eight_bones(mesh, 0):
			return null
	if not _joined.has(mesh):
		_joined[mesh] = _join(mesh)
	return _joined[mesh]


static func _eight_bones(mesh: ArrayMesh, i: int) -> int:
	return mesh.surface_get_format(i) & Mesh.ARRAY_FLAG_USE_8_BONE_WEIGHTS


static func _join(mesh: ArrayMesh) -> ArrayMesh:
	var points := PackedVector3Array()
	var normals := PackedVector3Array()
	var parts := PackedVector2Array()
	var bones := PackedInt32Array()
	var weights := PackedFloat32Array()
	var coarser := []  # each surface's indices by the edge length from which they do (0: the whole), finest first
	var lengths := {}
	for s in mesh.get_surface_count():
		var arrays := mesh.surface_get_arrays(s)
		var from := points.size()
		var count: int = arrays[Mesh.ARRAY_VERTEX].size()
		points.append_array(arrays[Mesh.ARRAY_VERTEX])
		normals.append_array(arrays[Mesh.ARRAY_NORMAL])
		if arrays[Mesh.ARRAY_BONES] != null:
			bones.append_array(arrays[Mesh.ARRAY_BONES])
			weights.append_array(arrays[Mesh.ARRAY_WEIGHTS])
		for v in count:
			parts.append(Vector2(s, 0.0))
		var levels := {0.0: _moved(arrays[Mesh.ARRAY_INDEX], from)}
		for lod: Dictionary in RenderingServer.mesh_get_surface(mesh.get_rid(), s).get("lods", []):
			levels[lod.edge_length] = _moved(_indices(lod.index_data, count), from)
			lengths[lod.edge_length] = true
		coarser.append(levels)
	# A level of the whole at each length one of them has: every surface is as coarse as it was drawn alone.
	var whole := _at(coarser, 0.0)
	var lods := {}
	for length: float in lengths:
		lods[length] = _at(coarser, length)
	var all := []
	all.resize(Mesh.ARRAY_MAX)
	all[Mesh.ARRAY_VERTEX] = points
	all[Mesh.ARRAY_NORMAL] = normals
	all[Mesh.ARRAY_TEX_UV] = parts
	if not bones.is_empty():
		all[Mesh.ARRAY_BONES] = bones
		all[Mesh.ARRAY_WEIGHTS] = weights
	all[Mesh.ARRAY_INDEX] = whole
	var joined := ArrayMesh.new()
	joined.add_surface_from_arrays(Mesh.PRIMITIVE_TRIANGLES, all, [], lods, _eight_bones(mesh, 0))
	joined.custom_aabb = mesh.custom_aabb
	return joined


static func _at(coarser: Array, length: float) -> PackedInt32Array:
	var out := PackedInt32Array()
	for levels: Dictionary in coarser:
		var fits: Array = levels.keys().filter(func(l: float) -> bool: return l <= length)
		out.append_array(levels[fits.max()])
	return out


static func _indices(data: PackedByteArray, points: int) -> PackedInt32Array:
	if points > 65536:
		return data.to_int32_array()
	var out := PackedInt32Array()
	for i in range(0, data.size(), 2):
		out.append(data.decode_u16(i))
	return out


static func _moved(index: PackedInt32Array, by: int) -> PackedInt32Array:
	for i in index.size():
		index[i] += by
	return index
