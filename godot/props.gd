class_name Props
## Placeholder shapes for things the sim places: dwarf, trees, boulders.
## Real models replace these later; positions are feet/floor centres.
##
## Low-poly on purpose: Godot's default SphereMesh / CylinderMesh (64 segments) made ~100
## props weigh about a million triangles per frame. Identical parts share one mesh with its
## material, so the renderer reuses them instead of holding hundreds of copies.

const ROUND_SEGMENTS := 16
const SPHERE_RINGS := 8

static var _meshes := {}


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


static func tree(variant: int) -> Node3D:
	var root := Node3D.new()
	root.add_child(_part("cylinder", Vector3(0.09, 0.6, 0), Color("7a5236"), Vector3(0, 0.3, 0)))
	if variant % 2 == 0:
		root.add_child(_part("sphere", Vector3(0.42, 0.8, 0), Color("4f9a43"), Vector3(0, 0.95, 0)))
		root.add_child(_part("sphere", Vector3(0.26, 0.5, 0), Color("5fae4e"), Vector3(0.18, 1.28, 0.08)))
	else:
		root.add_child(_part("cone", Vector3(0.42, 0.7, 0), Color("3f7f4a"), Vector3(0, 0.8, 0)))
		root.add_child(_part("cone", Vector3(0.32, 0.6, 0), Color("4a8f55"), Vector3(0, 1.15, 0)))
	root.rotation.y = variant * 1.3
	return root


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
