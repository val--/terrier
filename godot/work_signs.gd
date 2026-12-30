extends Node3D
## Looking only (key 0), the orders' orange is put away and a small sign stands where there is work to do (`TerrierSim.work_sites`): a yellow
## board on a post, turned to the camera.

## Asked again this often at most (s), and at once when what is looked at changes.
const EVERY := 0.5
const POST := 0.75
const BOARD := 0.72
## As big as made up to this height of view (m), then bigger with it, up to `MOST` times.
const NEAR := 16.0
const MOST := 2.6
## The board: a pickaxe on yellow, dark rim. Drawn from here, it needs no import.
const DRAWN := """<svg xmlns="http://www.w3.org/2000/svg" width="128" height="128" viewBox="0 0 128 128">
<rect x="22" y="22" width="84" height="84" rx="12" fill="#3b2a1a" transform="rotate(45 64 64)"/>
<rect x="28" y="28" width="72" height="72" rx="8" fill="#ffd543" transform="rotate(45 64 64)"/>
<g transform="translate(30 30) scale(2.75)" fill="#3b2a1a"><path d="M4 20.5 14.5 10" stroke="#3b2a1a" stroke-width="2.8" stroke-linecap="round"/>
<path d="M7.5 4.5Q20.5 3.5 19.5 16.5Q16.5 9 7.5 4.5z"/></g></svg>"""

## The cells they stand in.
var places: Array[Vector3i] = []
var _left := 0.0
var _key := []
var _shown := -3
var _post := BoxMesh.new()
var _board := QuadMesh.new()


func _init() -> void:
	_post.size = Vector3(0.07, POST, 0.07)
	var wood := StandardMaterial3D.new()
	wood.albedo_color = Color("7a5534")
	_post.material = wood
	var image := Image.new()
	image.load_svg_from_string(DRAWN, 2.0)
	image.generate_mipmaps()
	_board.size = Vector2.ONE * BOARD
	var paint := StandardMaterial3D.new()
	paint.albedo_texture = ImageTexture.create_from_image(image)
	paint.transparency = BaseMaterial3D.TRANSPARENCY_ALPHA_SCISSOR
	paint.shading_mode = BaseMaterial3D.SHADING_MODE_UNSHADED
	_board.material = paint


## Follows the work of `sim` as `world` shows it: `shown` is the level it is cut at, -1 the land, -2 the model. `stamp` changes with the
## orders; seen by `camera`, `delta` seconds after the last time.
func follow(sim: TerrierSim, world: TerrierView, shown: int, stamp: int, camera: Camera3D, delta: float) -> void:
	_left -= delta
	if _left <= 0.0 or shown != _shown:
		_left = EVERY
		var key := [shown, sim.terrain_version(), sim.tick_count(), stamp]
		if key != _key:
			_key = key
			if shown != _shown:
				places = []
			var now := sim.work_sites(places, shown)
			_shown = shown
			if now != places or now.size() != get_child_count():
				places = now
				_stand()
	var turn := camera.global_rotation
	var big := clampf(camera.size / NEAR, 1.0, MOST)
	for i in get_child_count():
		var sign := get_child(i) as Node3D
		var place := places[i]
		var top := world.drawn_height(place.y)
		sign.position = Vector3(place.x + 0.5, minf(top, world.cut_height()) if shown >= 0 else top, place.z + 0.5)
		if sim.has_tree(place):  # before its trunk
			sign.position += Vector3(sin(turn.y), 0.0, cos(turn.y)) * 0.5
		sign.rotation.y = turn.y
		sign.scale = Vector3.ONE * big
		sign.get_child(1).rotation.x = turn.x * 0.6


func _stand() -> void:
	while get_child_count() > places.size():
		var last := get_child(-1)
		remove_child(last)
		last.queue_free()
	while get_child_count() < places.size():
		var sign := Node3D.new()
		for mesh: Mesh in [_post, _board]:
			var part := MeshInstance3D.new()
			part.mesh = mesh
			part.position = Vector3(0.0, POST / 2.0, 0.0) if mesh == _post else Vector3(0.0, POST + BOARD * 0.2, 0.06)
			sign.add_child(part)
		add_child(sign)
