class_name Props
## Placeholder shapes for things the sim places: dwarf, trees, boulders.
## Real models replace these later; positions are feet/floor centres.
##
## Low-poly on purpose: Godot's default SphereMesh / CylinderMesh (64 segments) made ~100
## props weigh about a million triangles per frame. Identical parts share one mesh with its
## material, so the renderer reuses them instead of holding hundreds of copies.

const ROUND_SEGMENTS := 16
const SPHERE_RINGS := 8

## How deep a felled tree's crown may sink into the ground where it comes to rest (rest_angle):
## its leaves give, so it lies a little further over than its round crown alone would let it.
const FELL_SINK := 0.15
## A felled tree lies at least this far over (radians from upright): a crown that would prop it
## higher (a small conifer's wide lowest cone held it at 45 degrees) gives and sinks deeper.
const FELL_LIE := PI * 76.0 / 180.0
## The round trees' model (tools/blender/build_tree.py): its meshes "trunk" and "crown", its foot
## at the origin, scaled to each tree's height.
const ROUND_MODEL := "res://models/tree_a.glb"

static var _meshes := {}
## The trees' materials (tree.gdshader), one per colour, for main.gd to set the level and the
## depth fade on (fade_trees).
static var _tree_materials: Array[ShaderMaterial] = []
static var _tree_shader := preload("res://tree.gdshader")
## The round model's trunk and crown meshes, their surfaces on tree materials (_round_meshes).
static var _round: Array[Mesh] = []


## One shared mesh per shape, size and colour. `dims`: (radius, height) for sphere, cone and
## cylinder (z: a cylinder's top radius, when not 0), the box size for box. `tree`: a tree's part,
## greyed above the level cut (tree.gdshader).
static func _part(kind: String, dims: Vector3, color: Color, pos: Vector3,
		tree := false) -> MeshInstance3D:
	var key := "%s %s %s %s" % [kind, dims, color.to_html(), tree]
	if not _meshes.has(key):
		var mesh: PrimitiveMesh
		match kind:
			"sphere":
				mesh = SphereMesh.new()
				mesh.radius = dims.x
				mesh.height = dims.y
				mesh.radial_segments = ROUND_SEGMENTS
				mesh.rings = SPHERE_RINGS
			"cone", "cylinder":
				mesh = CylinderMesh.new()
				mesh.top_radius = 0.0 if kind == "cone" else (dims.z if dims.z > 0.0 else dims.x)
				mesh.bottom_radius = dims.x
				mesh.height = dims.y
				mesh.radial_segments = ROUND_SEGMENTS
				mesh.rings = 1
			"box":
				mesh = BoxMesh.new()
				mesh.size = dims
			_:
				assert(false, "unknown prop part %s" % kind)
		if tree:
			mesh.material = _tree_material(color)
		else:
			var m := StandardMaterial3D.new()
			m.albedo_color = color
			m.roughness = 0.85
			mesh.material = m
		_meshes[key] = mesh
	var node := MeshInstance3D.new()
	node.mesh = _meshes[key]
	node.position = pos
	return node


static func _tree_material(color: Color) -> ShaderMaterial:
	var t := ShaderMaterial.new()
	t.shader = _tree_shader
	t.set_shader_parameter("albedo", color)
	_tree_materials.append(t)
	return t


## The round model's trunk and crown, loaded once; each surface's colour (its glTF material's)
## on a tree material.
static func _round_meshes() -> Array[Mesh]:
	if _round.is_empty():
		var scene: Node = load(ROUND_MODEL).instantiate()
		for part in ["trunk", "crown"]:
			var node: MeshInstance3D = scene.find_child(part)
			assert(node != null, "%s has no mesh %s" % [ROUND_MODEL, part])
			var mesh := node.mesh
			for i in mesh.get_surface_count():
				var m: BaseMaterial3D = mesh.surface_get_material(i)
				mesh.surface_set_material(i, _tree_material(m.albedo_color))
			_round.append(mesh)
		scene.free()
	return _round


## The round model's scale for a tree `height` metres tall (its crown's top at `height`).
static func _round_scale(height: int) -> float:
	return height / _round_meshes()[1].get_aabb().end.y


## The round model's crown's box, scaled for a tree `height` metres tall.
static func _round_crown(height: int) -> AABB:
	var crown := _round_meshes()[1].get_aabb()
	return AABB(crown.position * _round_scale(height), crown.size * _round_scale(height))


## A tree `height` levels (metres) tall, its foot at the origin: a trunk 0.26 to 0.3 m across at
## its foot, narrowing up, under a crown that fills about the 3x3 cells around it on its top two
## levels (World::crown). Its look (even `variant`: the round model, ROUND_MODEL, its crown from
## about half its height up; odd: a conifer, cones narrowing up, from about `height` - 1.95 m up)
## and turn come from `variant`. Its trunk is its first child, its crown the others.
static func tree(variant: int, height: int) -> Node3D:
	var root := Node3D.new()
	var h := float(height)
	if variant % 2 == 0:
		var s := _round_scale(height)
		for mesh in _round_meshes():
			var part := MeshInstance3D.new()
			part.mesh = mesh
			# On the parts (a fall scales the root); the trunk no wider than the model's 0.3 m foot.
			var across := s if mesh == _round[1] else minf(s, 1.0)
			part.scale = Vector3(across, s, across)
			root.add_child(part)
	else:
		root.add_child(_part("cylinder", Vector3(0.13, h - 0.4, 0.06), Color("7a5236"),
			Vector3(0, (h - 0.4) / 2.0, 0), true))
		root.add_child(_part("cone", Vector3(1.25, 1.1, 0), Color("3f7f4a"),
			Vector3(0, h - 1.4, 0), true))
		root.add_child(_part("cone", Vector3(0.95, 1.0, 0), Color("4a8f55"),
			Vector3(0, h - 0.95, 0), true))
		root.add_child(_part("cone", Vector3(0.55, 0.85, 0), Color("57a063"),
			Vector3(0, h - 0.45, 0), true))
	root.rotation.y = fmod(variant * 1.3, TAU)
	return root


## How far (radians from upright) a felled tree tips before its crown rests on the ground, its
## leaves sunk FELL_SINK: the lowest point of its widest crown part (the round crown, taken as the
## ellipsoid in its box; the conifer's lowest cone's rim) meets the ground there; FELL_LIE at least.
static func rest_angle(variant: int, height: int) -> float:
	var h := float(height)
	var crown := _round_crown(height) if variant % 2 == 0 else AABB()
	var across := maxf(crown.size.x, crown.size.z) / 2.0
	var lowest := func(a: float) -> float:
		if variant % 2 == 0:
			return crown.get_center().y * cos(a) - sqrt(pow(across * sin(a), 2)
				+ pow(crown.size.y / 2.0 * cos(a), 2))
		return (h - 1.95) * cos(a) - 1.25 * sin(a)  # the lowest cone's rim
	var lo := 0.0
	var hi := PI / 2.0
	for i in 24:
		var mid := (lo + hi) / 2.0
		if lowest.call(mid) > -FELL_SINK:
			lo = mid
		else:
			hi = mid
	return maxf(lo, FELL_LIE)


## How far out from its foot a fallen tree's crown lies (its middle), tipped `angle`.
static func crown_reach(variant: int, height: int, angle: float) -> float:
	var middle := _round_crown(height).get_center().y if variant % 2 == 0 else height - 1.2
	return middle * sin(angle)


## The level cut's level (-INF: no cut) and the depth fade's factors (`fades`, one, two and three
## levels down: linear colours) on every tree material (tree.gdshader).
static func fade_trees(level: float, fades: Array) -> void:
	for m in _tree_materials:
		m.set_shader_parameter("level", maxf(level, -1e9))
		for i in 3:
			m.set_shader_parameter("fade%d" % (i + 1), Vector3(fades[i].r, fades[i].g, fades[i].b))


static func boulder(variant: int) -> Node3D:
	var root := Node3D.new()
	root.add_child(_part("sphere", Vector3(0.36, 0.5, 0), Color("9a9a96"), Vector3(0, 0.2, 0)))
	root.add_child(_part("sphere", Vector3(0.2, 0.3, 0), Color("a8a8a2"), Vector3(0.22, 0.12, 0.12)))
	root.rotation.y = variant * 0.9
	return root


## Dwarf placeholder (fallback when the model file is missing, see dwarf_view.gd); its child
## "Pickaxe" is a pivot that `swing` animates.
static func dwarf() -> Node3D:
	var root := Node3D.new()
	root.name = "Placeholder"
	root.add_child(_part("cylinder", Vector3(0.2, 0.36, 0), Color("3d6fb6"), Vector3(0, 0.18, 0)))
	root.add_child(_part("sphere", Vector3(0.15, 0.3, 0), Color("f2c9a0"), Vector3(0, 0.5, 0)))
	root.add_child(_part("sphere", Vector3(0.13, 0.22, 0), Color("f4f1ea"), Vector3(0, 0.42, 0.1)))
	root.add_child(_part("cone", Vector3(0.17, 0.34, 0), Color("d9473b"), Vector3(0, 0.76, 0)))
	var pivot := pickaxe()
	pivot.position = Vector3(0.2, 0.3, 0)
	root.add_child(pivot)
	return root


## A pickaxe on a pivot at the bottom of its handle, raised (wound up) for `swing`.
static func pickaxe() -> Node3D:
	var pivot := Node3D.new()
	pivot.name = "Pickaxe"
	pivot.rotation.x = -1.2
	pivot.add_child(_part("cylinder", Vector3(0.025, 0.45, 0), Color("8a6440"), Vector3(0, 0.2, 0)))
	pivot.add_child(_part("box", Vector3(0.05, 0.06, 0.3), Color("c8ccd4"), Vector3(0, 0.42, 0.02)))
	return pivot


## Strikes forward fast (the hit), then winds back up for the next one.
static func swing(pick: Node3D) -> void:
	var tween := pick.create_tween()
	tween.tween_property(pick, "rotation:x", 1.3, 0.07)
	tween.tween_property(pick, "rotation:x", -1.2, 0.4).set_trans(Tween.TRANS_SINE)
