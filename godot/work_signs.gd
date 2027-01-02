extends Node3D
## Looking only (key 0), the orders' orange is put away and a small sign stands where there is work to do (`TerrierSim.work_sites`): a yellow
## board on a post, turned to the camera. A room has a single one, with how many of its blocks are dug, and on its level a line round it on the
## ground cut there; what is left to dig on that level, of a room or not, is hatched, on the sides
## of its blocks that are in the open too: the whole block goes.

const HudStyle := preload("res://hud_style.gd")

## Asked again this often at most (s), and at once when what is looked at changes.
const EVERY := 0.5
const POST := 0.75
const BOARD := 0.72
## As big as made up to this height of view (m), then bigger with it, up to `MOST` times.
const NEAR := 16.0
const MOST := 2.6
## The count over a room's board, no bigger on the screen from nearer than this height of view (m): it hid who digs there.
const COUNT_PIXEL := 0.0058
const COUNT_NEAR := 13.0
## The board: a pickaxe on yellow, dark rim. Drawn from here, it needs no import.
const DRAWN := """<svg xmlns="http://www.w3.org/2000/svg" width="128" height="128" viewBox="0 0 128 128">
<rect x="22" y="22" width="84" height="84" rx="12" fill="#3b2a1a" transform="rotate(45 64 64)"/>
<rect x="28" y="28" width="72" height="72" rx="8" fill="#ffd543" transform="rotate(45 64 64)"/>
<g transform="translate(30 30) scale(2.75)" fill="#3b2a1a"><path d="M4 20.5 14.5 10" stroke="#3b2a1a" stroke-width="2.8" stroke-linecap="round"/>
<path d="M7.5 4.5Q20.5 3.5 19.5 16.5Q16.5 9 7.5 4.5z"/></g></svg>"""

## The line round a room, on the ground cut there, this wide (m) at NEAR.
const LINE := 0.07
const LINE_COLOR := Color("ffc13b")
const HATCH := """shader_type spatial;
render_mode unshaded, cull_disabled, shadows_disabled;
// Never over a dwarf or a stone before the wall (xray.gd keep_clear).
stencil_mode read, compare_greater, 1;
// How far a raw wall stands out of its block (mesher.rs ROUGH_ROCK), and a little.
const float ROUGH = 0.3;
varying vec3 at;
void vertex() {
	at = (MODEL_MATRIX * vec4(VERTEX, 1.0)).xyz;
	at.y = VERTEX.y;  // from the top down, where the stripes go on from it
	vec3 seen = (MODELVIEW_MATRIX * vec4(VERTEX, 1.0)).xyz;
	POSITION = PROJECTION_MATRIX * vec4(seen, 1.0);
	if (abs(NORMAL.y) < 0.5) {
		// A side stays where it is on the screen, but its depth is that of the facets before it, whatever is further out hiding it.
		vec3 back = PROJECTION_MATRIX[3][3] > 0.5 ? vec3(0.0, 0.0, 1.0) : normalize(-seen);
		float facing = dot(normalize(MODELVIEW_NORMAL_MATRIX * NORMAL), back);
		vec4 nearer = PROJECTION_MATRIX * vec4(seen + back * ROUGH / max(facing, 0.25), 1.0);
		POSITION.z = nearer.z / nearer.w * POSITION.w;
		if (facing < 0.02) {
			POSITION = vec4(0.0, 0.0, -2.0, 1.0);  // turned away
		}
	}
}
void fragment() {
	float along = (at.x + at.z + at.y) * 1.6;
	float soft = max(fwidth(along), 0.02);
	float stripe = smoothstep(0.24 + soft, 0.24, abs(fract(along) - 0.5) * 2.0);
	ALBEDO = vec3(1.0, 0.66, 0.18);
	ALPHA = mix(0.06, 0.26, mix(stripe, 0.24, smoothstep(0.3, 0.8, soft)));
}"""

## The cells they stand in, and what TerrierSim.work_sites tells of each.
var places: Array[Vector3i] = []
var _works: Array = []
## The blocks to do on the level shown that are of no room.
var _loose: Array[Vector3i] = []
## Over the ground cut at the level: the lines and the hatching. No sign, so an internal child.
var _drawn := Node3D.new()
var _lines := MultiMeshInstance3D.new()
var _hatched := MultiMeshInstance3D.new()
var _sides := MultiMeshInstance3D.new()
var _drawn_key := []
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
	var line := StandardMaterial3D.new()
	line.shading_mode = BaseMaterial3D.SHADING_MODE_UNSHADED
	line.albedo_color = LINE_COLOR
	var bar := BoxMesh.new()
	bar.size = Vector3.ONE
	bar.material = line
	var shader := Shader.new()
	shader.code = HATCH
	var hatch := ShaderMaterial.new()
	hatch.shader = shader
	var tile := PlaneMesh.new()
	tile.size = Vector2.ONE
	tile.material = hatch
	var side := QuadMesh.new()
	side.size = Vector2.ONE
	side.center_offset = Vector3(0.0, -0.5, 0.0)
	side.material = hatch
	add_child(_drawn, false, Node.INTERNAL_MODE_FRONT)
	for one: Array in [[_lines, bar], [_hatched, tile], [_sides, side]]:
		var many := MultiMesh.new()
		many.transform_format = MultiMesh.TRANSFORM_3D
		many.mesh = one[1]
		one[0].multimesh = many
		one[0].cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_OFF
		_drawn.add_child(one[0])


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
			_works = sim.work_sites(places, shown)
			_loose = sim.loose_orders(shown) if shown >= 0 else ([] as Array[Vector3i])
			_shown = shown
			var now: Array[Vector3i] = []
			for work: Dictionary in _works:
				now.append(work.cell)
			if now != places or now.size() != get_child_count():
				places = now
				_stand()
			_tell()
	var turn := camera.global_rotation
	var big := clampf(camera.size / NEAR, 1.0, MOST)
	_draw_works(sim, big)
	_drawn.position.y = world.cut_height() + 0.02
	if shown >= 0:  # as low as the walls are
		_sides.scale.y = maxf(_drawn.position.y - world.drawn_height(shown), 0.01)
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
		sign.get_child(2).pixel_size = COUNT_PIXEL * minf(1.0, camera.size / COUNT_NEAR)


## On each room's sign, how many of its blocks are dug.
func _tell() -> void:
	for i in get_child_count():
		var work: Dictionary = _works[i]
		var count := get_child(i).get_child(2) as Label3D
		count.visible = work.has("total")
		if count.visible:
			count.text = "%d / %d" % [work.done, work.total]


## The rooms on the level shown: the line round each, `big` times as wide, and the hatching.
func _draw_works(sim: TerrierSim, big: float) -> void:
	var lines: Array[Transform3D] = []
	var tiles: Array[Transform3D] = []
	var sides: Array[Transform3D] = []
	var blocks: Array[Vector3i] = []
	var here := _works.filter(func(w: Dictionary) -> bool: return _shown >= 0 and w.has("low") and w.low.y <= _shown and w.high.y >= _shown)
	var key := [here, _loose, snappedf(big, 0.05), sim.terrain_version()]
	if key == _drawn_key:
		return
	_drawn_key = key
	var wide := LINE * big
	for work: Dictionary in here:
		var low := Vector3(work.low.x, 0.0, work.low.z)
		var size := Vector3(work.high.x + 1, 0.0, work.high.z + 1) - low
		var mid := low + size / 2.0
		for side in [-0.5, 0.5]:
			lines.append(Transform3D(Basis.from_scale(Vector3(size.x + wide, 0.03, wide)), mid + Vector3(0.0, 0.0, size.z * side)))
			lines.append(Transform3D(Basis.from_scale(Vector3(wide, 0.03, size.z + wide)), mid + Vector3(size.x * side, 0.0, 0.0)))
		for block: Vector3i in work.left:
			if block.x >= work.low.x and block.x <= work.high.x and block.z >= work.low.z and block.z <= work.high.z:
				blocks.append(block)
	blocks.append_array(_loose)
	for block in blocks:
		tiles.append(Transform3D(Basis.IDENTITY, Vector3(block.x + 0.5, 0.0, block.z + 0.5)))
	var open := sim.open_sides(blocks)
	for i in range(0, open.size(), 2):
		var way := Vector3(open[i + 1])
		var middle := Vector3(open[i].x + 0.5, 0.0, open[i].z + 0.5)
		sides.append(Transform3D(Basis(Vector3.UP, atan2(way.x, way.z)), middle + way * 0.5))
	for one: Array in [[_lines.multimesh, lines], [_hatched.multimesh, tiles], [_sides.multimesh, sides]]:
		one[0].instance_count = one[1].size()
		for i in one[1].size():
			one[0].set_instance_transform(i, one[1][i])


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
		var count := Label3D.new()
		count.font = HudStyle.title_font()
		count.font_size = 64
		count.outline_size = 20
		count.pixel_size = COUNT_PIXEL
		count.modulate = Color("ffd543")
		count.outline_modulate = Color("2a1d10")
		count.billboard = BaseMaterial3D.BILLBOARD_ENABLED
		count.no_depth_test = true
		count.position.y = POST + BOARD * 1.02
		sign.add_child(count)
		add_child(sign)
