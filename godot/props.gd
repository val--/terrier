class_name Props
## The things the sim places: trees (MODELS), boulders (BOULDERS) and stones (STONES) from models,
## the dwarf's placeholder from plain shapes. Positions are feet/floor centres.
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
## higher (a conifer's wide lowest tier holds it at about 60 degrees) gives and sinks deeper.
const FELL_LIE := PI * 76.0 / 180.0
## The trees' models (tools/blender/make_trees.py; the conifer's, build_tree.py) by look (`variant` %
## their number), a leafy one and a conifer in turn, so an even `variant` is always leafy: a round tree, a
## conifer of three tiers, an oak, a slim spruce, a birch, a pine. Their meshes "trunk" and "crown", their foot at the origin, scaled to each tree's
## height.
const MODELS := ["res://models/tree_a.glb", "res://models/tree_b.glb", "res://models/tree_c.glb",
	"res://models/tree_e.glb", "res://models/tree_d.glb", "res://models/tree_f.glb"]
const BIRCH := 4  # its place there
## No two crowns quite the same green (tree.gdshader `tint`): up to this much lighter or darker, and
## yellower or bluer.
const TINT_LIGHT := 0.09
const TINT_WARM := 0.08
## Trees further apart than this (metres) never touch, and how narrow a crown gets at most next to another (tree).
const CROWN_FAR := 4.0
const CROWN_NARROW := 0.7

## The boulders' models by look (`variant` % 2: squat, or a leaning rock with small ones at its
## foot) and the dug stones' four shapes (tools/blender/build_rocks.py): flat facets in three greys
## held as vertex colours. A stone's origin is its middle.
const BOULDERS := ["res://models/boulder_a.glb", "res://models/boulder_b.glb"]
const STONES := "res://models/stones.glb"
## The logs' and the food's models (tools/blender/build_goods.py), coloured as the stones: three
## logs of bark with pale sawn ends, lying along their y, centred as the stones are; the crate the
## rations of a cell lie in, by how many there are (1 to 5, on its floor's middle); the loaf a dwarf
## carries, centred.
const LOGS := "res://models/logs.glb"
const CRATES := "res://models/crates.glb"
const LOAF := "res://models/loaf.glb"
## A stone's height, in metres.
const STONE_HEIGHT := 0.19

static var _meshes := {}
static var _boulders: Array[Mesh] = []
## The crowns' colours are the models', this much darker, to stand out on the meadow.
const CROWN_SHADE := 0.66
## And the trunks', this much of their saturation: next to dug earth they read as the same orange.
const BARK_HUE := 0.72
const BARK_TURN := 0.015
## A log's colours with more saturation than this are its bark.
const LOG_BARK := 0.57
## A birch log's bark, and its scars: how many, half their length and height (metres), their colour.
const BIRCH_BARK := Color(0.72, 0.69, 0.62)
const SCARS := 13
const SCAR := Vector2(0.024, 0.011)
const SCAR_DARK := Color(0.24, 0.21, 0.19)
## The trees' materials (tree.gdshader), one per colour, for main.gd to set the level and the
## depth fade on (fade_trees).
static var _tree_materials: Array[ShaderMaterial] = []
static var _tree_shader := preload("res://tree.gdshader")
## Each crown material's falling twin (tree_falling.gdshader: receives no shadow), made with it: the
## first tree felled made the game wait 20 ms for its shader.
static var _falling_twins := {}
static var _falling_shader := preload("res://tree_falling.gdshader")
## Each crown mesh's twin for the fall (_loose_leaves), made with it for the same reason.
static var _loose := {}
## Each look's model's trunk and crown meshes, their surfaces on tree materials (_model).
static var _models := {}
## Each crown mesh's triangles (_model), to find what it hides (crown_meets).
static var _leaves := {}


## One shared mesh per shape, size and colour. `dims`: (radius, height) for sphere, cone and
## cylinder, the box size for box.
static func _part(kind: String, dims: Vector3, color: Color, pos: Vector3) -> MeshInstance3D:
	var key := "%s %s %s" % [kind, dims, color.to_html()]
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
				mesh.top_radius = 0.0 if kind == "cone" else dims.x
				mesh.bottom_radius = dims.x
				mesh.height = dims.y
				mesh.radial_segments = ROUND_SEGMENTS
				mesh.rings = 1
			"box":
				mesh = BoxMesh.new()
				mesh.size = dims
			_:
				assert(false, "unknown prop part %s" % kind)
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


## The crown `mesh` for a tree that falls: the same, each vertex told the middle of its facet
## (CUSTOM0), so that its facets can come off one by one (tree.gdshaderinc `shed`).
static func _loose_leaves(mesh: Mesh) -> ArrayMesh:
	var loose := ArrayMesh.new()
	for i in mesh.get_surface_count():
		var tool := SurfaceTool.new()
		tool.create_from(mesh, i)
		tool.deindex()
		var arrays := tool.commit_to_arrays()
		var at: PackedVector3Array = arrays[Mesh.ARRAY_VERTEX]
		var middles := PackedFloat32Array()
		for k in range(0, at.size(), 3):
			var middle := (at[k] + at[k + 1] + at[k + 2]) / 3.0
			for corner in 3:
				middles.append_array([middle.x, middle.y, middle.z])
		arrays[Mesh.ARRAY_CUSTOM0] = middles
		loose.add_surface_from_arrays(Mesh.PRIMITIVE_TRIANGLES, arrays, [], {},
			Mesh.ARRAY_CUSTOM_RGB_FLOAT << Mesh.ARRAY_FORMAT_CUSTOM0_SHIFT)
		loose.surface_set_material(i, _falling_twins[mesh.surface_get_material(i)])
	return loose


## Puts the crown of `prop`, a tree that starts to fall, on its materials' falling twins
## (tree_falling.gdshader), kept with the others for the level and the depth fade. Its trunk
## keeps the crown's shadow, as it stood.
static func falling(prop: Node3D) -> void:
	for part: MeshInstance3D in prop.get_children().slice(1):  # its crown, over its trunk
		part.mesh = _loose[part.mesh]


## How far the crown of `prop`, a felled tree, has come apart: 0 whole, 1 gone.
static func shed(gone: float, prop: Node3D) -> void:
	for part: MeshInstance3D in prop.get_children().slice(1):
		part.set_instance_shader_parameter("shed", gone)


## The length of the trunk of a tree of `variant`, `height` metres tall.
static func trunk_length(variant: int, height: int) -> float:
	return _model(variant)[0].get_aabb().end.y * _model_scale(variant, height)


## The trunk and crown of the model of `variant`'s look (MODELS), loaded once; each surface's
## colour (its glTF material's) on a tree material.
static func _model(variant: int) -> Array[Mesh]:
	var look := variant % MODELS.size()
	if not _models.has(look):
		var meshes: Array[Mesh] = []
		var scene: Node = load(MODELS[look]).instantiate()
		for part in ["trunk", "crown"]:
			var node: MeshInstance3D = scene.find_child(part)
			assert(node != null, "%s has no mesh %s" % [MODELS[look], part])
			var mesh := node.mesh
			for i in mesh.get_surface_count():
				var m: BaseMaterial3D = mesh.surface_get_material(i)
				var color := m.albedo_color
				if part == "crown":
					color = Color(color.r * CROWN_SHADE, color.g * CROWN_SHADE, color.b * CROWN_SHADE)
				else:
					color = Color.from_hsv(color.h + BARK_TURN, color.s * BARK_HUE, color.v)
				var material := _tree_material(color)
				material.set_shader_parameter("bark", 1.0 if part == "trunk" else 0.0)
				mesh.surface_set_material(i, material)
				if part == "crown":
					var twin: ShaderMaterial = material.duplicate()
					twin.shader = _falling_shader
					_tree_materials.append(twin)
					_falling_twins[material] = twin
			if part == "crown":
				_leaves[mesh] = mesh.generate_triangle_mesh()
				_loose[mesh] = _loose_leaves(mesh)
			meshes.append(mesh)
		scene.free()
		_models[look] = meshes
	return _models[look]


## Whether the ray from `from` along `toward` meets the leaves of the standing tree `prop`.
static func crown_meets(prop: Node3D, from: Vector3, toward: Vector3) -> bool:
	for part: MeshInstance3D in prop.get_children().slice(1):  # its crown, over its trunk
		var to_mesh := (prop.transform * part.transform).affine_inverse()
		if not _leaves[part.mesh].intersect_ray(to_mesh * from, (to_mesh.basis * toward).normalized()).is_empty():
			return true
	return false


## The model's scale for a tree of `variant`, `height` metres tall (its crown's top at `height`).
static func _model_scale(variant: int, height: int) -> float:
	return height / _model(variant)[1].get_aabb().end.y


## The model's crown's box, scaled for a tree of `variant`, `height` metres tall.
static func _model_crown(variant: int, height: int) -> AABB:
	var crown := _model(variant)[1].get_aabb()
	var s := _model_scale(variant, height)
	return AABB(crown.position * s, crown.size * s)


## A tree `height` levels (metres) tall, its foot at the origin: a trunk 0.26 to 0.3 m across at
## its foot, narrowing up, under a crown that fills about the 3x3 cells around it on its top two
## levels (World::crown), from about half its height up. Its look (MODELS), its crown's
## shade of green and its turn come from `variant`. Its trunk is its first child, its
## crown the other. Its crown is narrowed to `room` (its radius, metres) where another tree is near, not under CROWN_NARROW of its width.
static func tree(variant: int, height: int, room := INF) -> Node3D:
	var root := Node3D.new()
	var s := _model_scale(variant, height)
	var meshes := _model(variant)
	for mesh in meshes:
		var part := MeshInstance3D.new()
		part.mesh = mesh
		# On the parts (a fall scales the root); the trunk no wider than the model's 0.3 m foot.
		var across := minf(s, 1.0)
		if mesh == meshes[1]:
			var box := mesh.get_aabb()
			across = s * clampf(room / (maxf(box.size.x, box.size.z) / 2.0 * s), CROWN_NARROW, 1.0)
		part.scale = Vector3(across, s, across)
		if mesh == meshes[1]:
			var light := 1.0 + TINT_LIGHT * (variant / 64 % 17 / 8.0 - 1.0)
			var warm := TINT_WARM * (variant / 1024 % 17 / 8.0 - 1.0)
			part.set_instance_shader_parameter("tint", Vector3(light * (1.0 + warm), light, light * (1.0 - warm)))
		root.add_child(part)
	root.rotation.y = fmod(variant * 1.3, TAU)
	return root


## How far (radians from upright) a felled tree tips before its crown rests on the ground, its
## leaves sunk FELL_SINK: the lowest point of its crown (the round crown, taken as the ellipsoid in
## its box; the conifer's bottom tier's rim, the widest, at the box's foot) meets the ground there;
## FELL_LIE at least.
static func rest_angle(variant: int, height: int) -> float:
	var crown := _model_crown(variant, height)
	var across := maxf(crown.size.x, crown.size.z) / 2.0
	var lowest := func(a: float) -> float:
		if variant % 2 == 0:
			return crown.get_center().y * cos(a) - sqrt(pow(across * sin(a), 2)
				+ pow(crown.size.y / 2.0 * cos(a), 2))
		return crown.position.y * cos(a) - across * sin(a)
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
	return _model_crown(variant, height).get_center().y * sin(angle)


## The level cut's level (-INF: no cut) and the depth fade's factors (`fades`, one, two and three
## levels down: linear colours) on every tree material (tree.gdshader).
static func fade_trees(level: float, fades: Array) -> void:
	for m in _tree_materials:
		m.set_shader_parameter("level", maxf(level, -1e9))
		for i in 3:
			m.set_shader_parameter("fade%d" % (i + 1), Vector3(fades[i].r, fades[i].g, fades[i].b))


## The material of a rock's or a stone's facets: their vertex colours, times a multimesh's.
static func rock_material() -> StandardMaterial3D:
	var m := StandardMaterial3D.new()
	m.vertex_color_use_as_albedo = true
	m.vertex_color_is_srgb = true
	m.roughness = 1.0
	return m


## An armful of berries on leaves, centred, about as large as the loaf.
static func berries(material: Material) -> ArrayMesh:
	var made := SurfaceTool.new()
	made.begin(Mesh.PRIMITIVE_TRIANGLES)
	var ball := SphereMesh.new()
	ball.radial_segments = 6
	ball.rings = 3
	ball.radius = 0.026
	ball.height = 0.052
	var leaf := PrismMesh.new()
	leaf.size = Vector3(0.10, 0.13, 0.012)
	for i in 7:
		var turn := Basis(Vector3.UP, TAU * i / 7.0)
		made.set_color(Color(0.30, 0.48, 0.20) if i % 2 == 0 else Color(0.37, 0.55, 0.22))
		_add(made, leaf, Transform3D(turn * Basis(Vector3.RIGHT, 1.25), turn * Vector3(0.0, -0.035, 0.065)))
	# Rings of them, each on the one under it.
	for ring: Array in [[9, 0.078, -0.012], [6, 0.046, 0.018], [3, 0.018, 0.042]]:
		for i in ring[0]:
			var at := Vector3(ring[1], ring[2], 0.0).rotated(Vector3.UP, TAU * (i + 0.5 * (ring[0] % 2)) / ring[0])
			made.set_color(Color(0.80, 0.10, 0.16) if i % 3 != 0 else Color(0.64, 0.06, 0.17))
			_add(made, ball, Transform3D(Basis(), at))
	var mesh := made.commit()
	mesh.surface_set_material(0, material)
	return mesh


## Adds `shape` at `at`, in the colour `made` is set to.
static func _add(made: SurfaceTool, shape: PrimitiveMesh, at: Transform3D) -> void:
	var arrays := shape.get_mesh_arrays()
	for i: int in arrays[Mesh.ARRAY_INDEX]:
		made.set_normal(at.basis * (arrays[Mesh.ARRAY_NORMAL][i] as Vector3))
		made.add_vertex(at * (arrays[Mesh.ARRAY_VERTEX][i] as Vector3))


## The shapes of an item's model `path` (STONES, LOGS, CRATES, LOAF), in their names' order, on
## `material`.
static func item_shapes(path: String, material: Material, pale := false) -> Array[Mesh]:
	var meshes: Array[Mesh] = []
	var scene: Node = load(path).instantiate()
	var nodes := scene.find_children("*", "MeshInstance3D")
	nodes.sort_custom(func(a: Node, b: Node): return str(a.name) < str(b.name))
	for node in nodes:
		if node.mesh.surface_get_arrays(0)[Mesh.ARRAY_COLOR] == null:
			push_error("%s: %s has no vertex colours" % [path, node.name])
		var mesh: ArrayMesh = _barked(node.mesh, pale) if path == LOGS else node.mesh
		mesh.surface_set_material(0, material)
		meshes.append(mesh)
	assert(not meshes.is_empty(), "%s has no mesh" % path)
	scene.free()
	return meshes


## The log `mesh`, its bark (its strong colours; its cut ends are pale) turned as the trunks' is
## (BARK_HUE, BARK_TURN): the logs show where the trunk lay.
static func _barked(mesh: ArrayMesh, pale := false) -> ArrayMesh:
	var arrays := mesh.surface_get_arrays(0)
	var colors: PackedColorArray = arrays[Mesh.ARRAY_COLOR]
	for i in colors.size():
		var c := colors[i]
		if c.s > LOG_BARK:
			colors[i] = Color.from_hsv(c.h + BARK_TURN, c.s * BARK_HUE, c.v) if not pale else BIRCH_BARK * lerpf(0.86, 1.0, clampf(2.0 * c.v - 0.5, 0.0, 1.0))
	arrays[Mesh.ARRAY_COLOR] = colors
	if pale:
		_scar(mesh, arrays)
	var barked := ArrayMesh.new()
	barked.add_surface_from_arrays(Mesh.PRIMITIVE_TRIANGLES, arrays)
	return barked


## The dark scars of a birch's bark on the log `mesh` (along its y), put on its facets in `arrays`.
static func _scar(mesh: ArrayMesh, arrays: Array) -> void:
	var half := mesh.get_aabb().size.y / 2.0
	var skin := mesh.generate_triangle_mesh()
	var points: PackedVector3Array = arrays[Mesh.ARRAY_VERTEX]
	var normals: PackedVector3Array = arrays[Mesh.ARRAY_NORMAL]
	var colors: PackedColorArray = arrays[Mesh.ARRAY_COLOR]
	var order: PackedInt32Array = arrays[Mesh.ARRAY_INDEX] if arrays[Mesh.ARRAY_INDEX] != null else PackedInt32Array(range(points.size()))
	for k in SCARS:
		var turn := 2.4 * k  # round and round, never one over another
		var out := Vector3(cos(turn), 0.0, sin(turn))
		var y := lerpf(-0.82, 0.82, fposmod(0.618 * k + 0.1, 1.0)) * half
		var hit := skin.intersect_ray(out + Vector3.UP * y, -out)
		if hit.is_empty():
			continue
		var n: Vector3 = hit.normal if hit.normal.dot(out) > 0.0 else -hit.normal
		var along := n.cross(Vector3.UP).normalized() * SCAR.x * (0.7 + 0.3 * (k % 3))
		var up := along.cross(n).normalized() * SCAR.y
		var at: Vector3 = hit.position + n * 0.002
		var first := points.size()
		# Pointed at both ends.
		for p: Vector3 in [at - along, at + up, at + along, at - up]:
			points.append(p)
			normals.append(n)
			colors.append(SCAR_DARK)
		var turned := (points[first + 1] - points[first]).cross(points[first + 2] - points[first]).dot(n) > 0.0
		order.append_array([first, first + 2, first + 1, first, first + 3, first + 2] if turned else [first, first + 1, first + 2, first, first + 2, first + 3])
	var kept := [Mesh.ARRAY_VERTEX, Mesh.ARRAY_NORMAL, Mesh.ARRAY_COLOR]
	for i in arrays.size():
		if not i in kept:
			arrays[i] = null
	arrays[Mesh.ARRAY_VERTEX] = points
	arrays[Mesh.ARRAY_NORMAL] = normals
	arrays[Mesh.ARRAY_COLOR] = colors
	arrays[Mesh.ARRAY_INDEX] = order


static func is_birch(variant: int) -> bool:
	return variant % MODELS.size() == BIRCH


## A chip that flies off a dug block (dig_feel.gd): a stone's facets in a box 1 m wide, without
## its greys (a multimesh gives each chip its block's colour), on `material`.
static func chip(material: Material) -> Mesh:
	var scene: Node = load(STONES).instantiate()
	var arrays := (scene.find_child("stone_0") as MeshInstance3D).mesh.surface_get_arrays(0)
	scene.free()
	var points: PackedVector3Array = arrays[Mesh.ARRAY_VERTEX]
	var box := AABB(points[0], Vector3.ZERO)
	for p in points:
		box = box.expand(p)
	for i in points.size():
		points[i] = (points[i] - box.get_center()) / box.size
	var shown := []
	shown.resize(Mesh.ARRAY_MAX)
	shown[Mesh.ARRAY_VERTEX] = points
	shown[Mesh.ARRAY_NORMAL] = arrays[Mesh.ARRAY_NORMAL]
	shown[Mesh.ARRAY_INDEX] = arrays[Mesh.ARRAY_INDEX]
	var mesh := ArrayMesh.new()
	mesh.add_surface_from_arrays(Mesh.PRIMITIVE_TRIANGLES, shown)
	mesh.surface_set_material(0, material)
	return mesh


## A boulder on its cell's floor, inside the cell whatever its turn; its look (BOULDERS), its turn
## and its size (down to 85 %) come from `variant`.
static func boulder(variant: int) -> Node3D:
	if _boulders.is_empty():
		var material := rock_material()
		for path in BOULDERS:
			var scene: Node = load(path).instantiate()
			var mesh: Mesh = (scene.find_child("boulder") as MeshInstance3D).mesh
			mesh.surface_set_material(0, material)
			_boulders.append(mesh)
			scene.free()
	var root := Node3D.new()
	var rock := MeshInstance3D.new()
	rock.mesh = _boulders[variant % 2]
	rock.scale = Vector3.ONE * (0.85 + 0.15 * (variant / 2 % 4) / 3.0)
	root.add_child(rock)
	root.rotation.y = fmod(variant * 0.9, TAU)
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
