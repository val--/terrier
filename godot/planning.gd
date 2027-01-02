extends Node3D
## The planning view, the room tool's (main.gd `set_planning`): the whole colony in one 3D view one goes round as one likes, the land as it is
## round a pit open on what is dug (TerrierView.set_pit). The pit's far walls and its bottom are drawn, a line a level; the storey laid out on
## is a band of light round them, a grid where nothing is laid out yet. The land is dark and nearly grey, with no tree nor boulder. Over it (`_marks`)
## the levels are written down its edge, and each room's by it. `lidded`, what is dug over the storey leaves only its outline.

const AMBER := Color(1.0, 0.68, 0.25)
const PALE := Color(0.88, 0.92, 1.0)
const TONES := preload("res://room_tags.gd").TONES
## A room over or under the one laid out is told of when it is no farther aside than this, in cells; its place on the storey's floor in dashes.
const ASIDE := 3
const DASH := 7.0
const FAINT := Color(0.8, 0.88, 1.0, 0.45)
const DARK := Color(0.05, 0.06, 0.08, 0.85)
## How far the pit goes round what is dug and laid out, in cells; and round the place looked at as it opens.
const MARGIN := 4
const BARE := 9
## The view as it opens: how far down it looks, how much more than a room it has to show it holds, and its height in metres, at the least and at the most.
const PITCH := -35.0
const ROOM := 1.12
const SIZES := Vector2(20.0, 80.0)
## The least room between two numbers of the ruler, in pixels, and its steps, in levels.
const APART := 17.0
const STEPS: Array[int] = [1, 2, 5, 10]
## The walls are this far behind the pit's edge, so the side of a hill that ends there shows, not both at once.
const BEHIND := 0.02
## The pit goes this many levels under the lowest ground over it, at the least: at its foot the ground and its bottom were one.
const DEEP := 5
## What is left free round a room beside the section, and at the bottom for the tools, in pixels.
const EDGE := 24.0
const BAR := 120.0
## How much farther the view goes at the most to show long ways out whole, clear of all.
const FARTHER := 1.6
## The camera stays this far over the ground, in metres.
const OVER := 1.5
## A slope behind the pit is followed in this many parts a cell.
const PARTS := 6
const WALL := """
shader_type spatial;
render_mode unshaded, shadows_disabled, fog_disabled;
uniform vec2 storey = vec2(-9.0);
varying vec3 at;
varying vec3 way;
void vertex() {
	at = (MODEL_MATRIX * vec4(VERTEX, 1.0)).xyz;
	way = NORMAL;
}
float line_at(float v, float wide) {
	return 1.0 - smoothstep(wide, wide + fwidth(v), abs(fract(v + 0.5) - 0.5));
}
void fragment() {
	vec3 c;
	if (way.y > 0.5) {
		c = mix(vec3(0.150, 0.150, 0.165), vec3(0.235, 0.235, 0.255), 0.6 * max(line_at(at.x, 0.012), line_at(at.z, 0.012)));
	} else {
		float deep = UV.x - at.y;
		c = UV.y < 0.5 || deep >= 4.0 ? vec3(0.275, 0.275, 0.300) : deep < 1.0 ? vec3(0.36, 0.53, 0.20) : vec3(0.36, 0.25, 0.17);
		c *= abs(way.x) > 0.5 ? 0.86 : 1.0;
		c *= 1.0 - 0.28 * line_at(at.y, 0.02);
		if (at.y > storey.x && at.y < storey.y) {
			c = mix(c, vec3(1.0, 0.66, 0.24), 0.30);
		}
	}
	ALBEDO = pow(c, vec3(2.2));
}
"""
const FLOOR := """
shader_type spatial;
render_mode unshaded, cull_disabled, shadows_disabled, fog_disabled, depth_draw_never;
varying vec3 at;
void vertex() {
	at = (MODEL_MATRIX * vec4(VERTEX, 1.0)).xyz;
}
void fragment() {
	vec2 near = abs(fract(at.xz + 0.5) - 0.5);
	vec2 lines = 1.0 - smoothstep(vec2(0.015), vec2(0.015) + fwidth(at.xz), near);
	ALBEDO = vec3(1.0, 0.45, 0.06);
	ALPHA = 0.05 + 0.2 * max(lines.x, lines.y);
}
"""

var on := false
## What is dug over the storey laid out on is left out (X).
var lidded := false
## The pit, in cells, `high` excluded; the storey: its floor's level, and the first over it.
var low := Vector3i.ZERO
var high := Vector3i.ZERO
var storey := Vector2i.ZERO
## The rooms dug (TerrierSim.dug_rooms), and the one under the pointer.
var rooms: Array = []
var pointed := {}
## The cells the ways out of the room laid out come out on: a room dug with one of them in it is told as joined.
var joined: Array = []
## The rooms ordered (TerrierSim.rooms_ordered), and the cell a room would be drawn from, null for none.
var ordered: Array = []
var aim: Variant = null
## The nearest room over what is laid out, and the nearest under it: {low, high, over, sides: those in line with it, "x0", "x1", "z0", "z1"}.
var guides: Array[Dictionary] = []
var _laid: Array = []
var _sim: TerrierSim
var _world: TerrierView
var _rig: Node3D
var _camera: Camera3D
var _props: Node
var _walls := MeshInstance3D.new()
var _floor := MeshInstance3D.new()
var _wall_material := ShaderMaterial.new()
var _marks := Control.new()
var _dug_at := -1
## Whether a dig was left for this frame to look at.
var _dig_waits := false
var _pit_key := []
## The cell the pit is open round: the one looked at as it opens, then where the view goes out of the pit.
var _here := Vector3i.ZERO
## What the walls were built for: the pit, and the ground behind them.
var _walls_key := []
## The lowest ground over the pit, and what it was looked for: its columns and the terrain.
var _lowest := 0
var _lowest_key := []
var _props_hidden := -1
## What the room laid out was last kept clear of the section for (`keep_clear`).
var _clear_for := []
var _marks_key := []
var _grips: Array[Rect2] = []
## Where the levels down the edge of the pit are written, on the screen: no room's tag goes over them.
var ruler: Array[Rect2] = []


func _init(sim: TerrierSim, world: TerrierView, rig: Node3D, props: Node) -> void:
	_sim = sim
	_world = world
	_rig = rig
	_props = props
	_wall_material.shader = Shader.new()
	_wall_material.shader.code = WALL
	_walls.cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_OFF
	add_child(_walls)
	var grid := ShaderMaterial.new()
	grid.shader = Shader.new()
	grid.shader.code = FLOOR
	_floor.mesh = PlaneMesh.new()
	(_floor.mesh as PlaneMesh).material = grid
	_floor.cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_OFF
	add_child(_floor)
	_marks.mouse_filter = Control.MOUSE_FILTER_IGNORE
	_marks.set_anchors_preset(Control.PRESET_FULL_RECT)
	_marks.draw.connect(_draw_marks)
	hide()


## What is written over the view, for the HUD, under its panels.
func marks() -> Control:
	return _marks


## The world as this view shows it; `level`, the one shown, is the storey's.
func open(level: int, tall: int) -> void:
	if on:
		return
	on = true
	_camera = _rig.camera
	_world.set_level_mode(false)
	_world.set_planning(true)
	_world.sync_terrain()
	_dug_at = -1
	_pit_key = []
	_walls_key = []
	_clear_for = []
	show()
	_marks.show()
	var at: Vector3 = _rig.heading()
	_here = Vector3i(at.floor())
	follow({}, level, tall)
	_rig.clear = _clear_at
	_rig.release(Vector3(at.x, level, at.z), PITCH, clampf(_rig.zoom_goal(), SIZES.x, SIZES.y))


func close(level: int) -> void:
	if not on:
		return
	on = false
	pointed = {}
	hide()
	_marks.hide()
	_world.set_planning(false)
	for prop in _props.get_children():
		prop.visible = true
	_rig.take_back(level + _rig.FOLLOW_OFFSET.y)


## Whether the camera sees from `eye`: over the ground, or in the pit.
func _clear_at(eye: Vector3) -> bool:
	return eye.y > _sim.surface_level(eye.x, eye.z) + OVER \
		or eye.x > low.x and eye.x < high.x and eye.z > low.z and eye.z < high.z and eye.y > low.y


## Each frame: the pit round what is dug and the room laid out (`room`: room_layout.gd _check_room, or empty), on the storey `level`, `tall` levels high;
## nothing is written over the places `grips` of the screen.
func follow(room: Dictionary, level: int, tall: int, grips: Array[Rect2] = []) -> void:
	_grips = grips
	# Looked for the frame after the dig, which has enough to do.
	if _dug_at != _sim.terrain_version():
		_dig_waits = not _dig_waits and _dug_at >= 0
		if not _dig_waits:
			_dug_at = _sim.terrain_version()
			rooms = _sim.dug_rooms()
	storey = Vector2i(level, level + tall) if room.is_empty() else Vector2i(room.low.y, room.high.y + 1)
	_floor.visible = room.is_empty()
	_find_guides(room, level, tall)
	var dug: AABB = _world.dug_box()
	var from := Vector3i(dug.position)
	var to := Vector3i(dug.end)
	var at := Vector3i((_rig.heading() as Vector3).floor())
	if room.is_empty() and not _pit_key.is_empty() and (at.x < low.x or at.x >= high.x or at.z < low.z or at.z >= high.z):
		_here = at
	# Open where the player looks, and on all that is dug when that is about there.
	var wide := Vector3i(BARE - MARGIN, 0, BARE - MARGIN)
	var around := AABB(Vector3(_here.x, dug.position.y, _here.z), Vector3.ONE)
	if dug.has_volume() and dug.grow(BARE).intersects(around):
		from = from.min(Vector3i(_here.x - wide.x, from.y, _here.z - wide.z))
		to = to.max(Vector3i(_here.x + wide.x, to.y, _here.z + wide.z))
	else:
		from = Vector3i(_here.x, level, _here.z) - wide
		to = Vector3i(_here.x, level + 1, _here.z) + wide
	if not room.is_empty():
		from = from.min(room.low)
		to = to.max(room.high + Vector3i.ONE)
	from.y = mini(from.y, storey.x) - 1
	var size := _sim.world_size()
	var edge := Vector3i(MARGIN, 0, MARGIN)
	_dig_pit((from - edge).max(Vector3i.ZERO), (to + edge).min(size))
	_hide_props()
	var seen := [_camera.global_transform, _camera.size, _camera.get_viewport().get_visible_rect().size, _pit_key, storey, pointed, room.is_empty(), grips, joined, guides, _laid]
	if seen != _marks_key:
		_marks_key = seen
		_marks.queue_redraw()


## Glides so that the room laid out, with its ways out where they fit too, is beside the section, at `panel` of the screen, and clear of what is
## written over the view, `texts`. Looked at again when the room, the turn, the zoom or the panel changes, once no button is held: panned under it,
## it stays there. When the room has changed itself, the view zooms out for one too large, and a little for long ways out.
func keep_clear(room: Dictionary, panel: Rect2, texts: Array) -> void:
	if room.is_empty() or not panel.has_area():
		_clear_for = []
		return
	var screen: Vector2 = get_viewport().get_visible_rect().size
	var ways: Array = room.way + room.entry
	for more: Dictionary in room.more:
		ways += more.way
	var laid := [room.low, room.high, ways]
	var key := [laid, _rig.looks(), panel, screen]
	if key == _clear_for or Input.get_mouse_button_mask() != 0:
		return
	var anew: bool = _clear_for.is_empty() or _clear_for[0] != laid
	_clear_for = key
	var box := _corners(Vector3(room.low), Vector3(room.high + Vector3i.ONE))
	var pieces: Array = [box]
	var all := box.duplicate()
	for cell: Vector3i in ways:
		pieces.append(_corners(Vector3(cell), Vector3(cell + Vector3i.ONE)))
		all.append_array(pieces[-1])
	var written := 0.0
	for text: Rect2 in texts:
		written = maxf(written, text.end.y)
	var bottom := screen.y - BAR
	var beside := Rect2(EDGE, EDGE, panel.position.x - 2.0 * EDGE, bottom - EDGE)
	var under := Rect2(EDGE, panel.end.y + EDGE, screen.x - 2.0 * EDGE, bottom - panel.end.y - EDGE)
	var clear := Rect2(EDGE, written + EDGE, beside.size.x, bottom - written - EDGE)
	var frame: Rect2 = _rig.frame_of(all)
	if not frame.has_area():
		return
	var hidden := func(piece: Array[Vector3]) -> bool:
		var at: Rect2 = _rig.frame_of(piece).grow(EDGE / 2.0)
		return at.intersects(panel) or texts.any(func(text: Rect2) -> bool: return at.intersects(text))
	if Rect2(0.0, 0.0, screen.x, bottom).encloses(frame) and not pieces.any(hidden):
		return
	if _slide_into(all, [clear, under]):
		return
	var more := maxf(frame.size.x / clear.size.x, frame.size.y / clear.size.y) * ROOM
	if anew and more <= FARTHER:
		_rig.zoom_out(more)
		_clear_for[1] = _rig.looks()
		_slide(all, clear.get_center() - _rig.frame_of(all).get_center())
		return
	if _slide_into(all, [beside]) or not hidden.call(box) and Rect2(Vector2.ZERO, screen).encloses(_rig.frame_of(box)) \
			or _slide_into(box, [clear, under, beside]) or not anew:
		return
	var size: Vector2 = _rig.frame_of(box).size
	_rig.zoom_out(maxf(size.x / beside.size.x, size.y / beside.size.y) * ROOM)
	_clear_for[1] = _rig.looks()
	_slide(box, beside.get_center() - _rig.frame_of(box).get_center())


## Glides so that the points `all` are in the nearest of `places` of the screen they fit in; false when there is none.
func _slide_into(all: Array[Vector3], places: Array[Rect2]) -> bool:
	var frame: Rect2 = _rig.frame_of(all)
	var best := Vector2.INF
	for place in places:
		if frame.size.x <= place.size.x and frame.size.y <= place.size.y:
			var by := frame.position.clamp(place.position, place.end - frame.size) - frame.position
			if by.length() < best.length():
				best = by
	if best.is_finite():
		_slide(all, best)
	return best.is_finite()


## Glides so that the points `all` come `by` farther on the screen, in pixels.
func _slide(all: Array[Vector3], by: Vector2) -> void:
	var goal: Vector2 = _rig.frame_of(all).get_center() + by
	var moved := Vector2.ZERO
	for k in 6:  # what comes nearer grows: a few steps get there
		var at: Vector2 = _rig.frame_of(all, moved).get_center()
		var right: Vector2 = _rig.frame_of(all, moved + Vector2(0.5, 0.0)).get_center() - at
		var back: Vector2 = _rig.frame_of(all, moved + Vector2(0.0, 0.5)).get_center() - at
		var turn := Transform2D(right * 2.0, back * 2.0, Vector2.ZERO)
		if absf(turn.determinant()) < 1e-3:
			return
		moved += turn.affine_inverse() * (goal - at)
	var to: Vector3 = _rig.heading()
	_rig.glide_over(Vector2(to.x, to.z) + moved)


func _dig_pit(from: Vector3i, to: Vector3i) -> void:
	from.y = clampi(_lowest_ground(from, to) - DEEP, 0, from.y)
	var lid := float(storey.y) if lidded else 1e6
	var key := [from, Vector2i(to.x, to.z), lid, storey, _dug_at]
	if key == _pit_key:
		return
	_pit_key = key
	low = from
	high = Vector3i(to.x, roundi(_world.set_pit(Vector3(from), Vector3(to), lid)), to.z)
	_wall_material.set_shader_parameter("storey", Vector2(storey))
	# A block dug inside changes nothing of them.
	var walls := [low, high, _sim.rim_print(Vector2i(low.x, low.z), Vector2i(high.x, high.z))]
	if walls != _walls_key:
		_walls_key = walls
		_walls.mesh = _pit_mesh()
	_floor.position = Vector3((low.x + high.x) / 2.0, storey.x + 0.03, (low.z + high.z) / 2.0)
	(_floor.mesh as PlaneMesh).size = Vector2(high.x - low.x, high.z - low.z)
	_props_hidden = -1


func _lowest_ground(from: Vector3i, to: Vector3i) -> int:
	var key := [from.x, from.z, to.x, to.z, _dug_at]
	if key != _lowest_key:
		_lowest_key = key
		_lowest = _sim.lowest_ground(Vector2i(from.x, from.z), Vector2i(to.x, to.z))
	return _lowest


## The bottom, and the four walls seen from inside, each column up to the ground behind it.
func _pit_mesh() -> ArrayMesh:
	var tool := SurfaceTool.new()
	tool.begin(Mesh.PRIMITIVE_TRIANGLES)
	var quad := func(a: Vector3, b: Vector3, c: Vector3, d: Vector3, way: Vector3, top: Vector2) -> void:
		for at: Vector3 in [a, b, c, a, c, d]:
			tool.set_normal(way)
			tool.set_uv(top)
			tool.add_vertex(at)
	var from := Vector3(low) - Vector3(BEHIND, 0.0, BEHIND)
	var to := Vector3(high) + Vector3(BEHIND, 0.0, BEHIND)
	quad.call(from, Vector3(to.x, low.y, from.z), Vector3(to.x, low.y, to.z), Vector3(from.x, low.y, to.z), Vector3.UP, Vector2.ZERO)
	var wall := func(a: Vector3, a_top: float, b: Vector3, b_top: float, way: Vector3, turf: float) -> void:
		var tops := [a_top, a_top, b_top, a_top, b_top, b_top]
		var points := [a, Vector3(a.x, a_top, a.z), Vector3(b.x, b_top, b.z), a, Vector3(b.x, b_top, b.z), b]
		for k in 6:
			tool.set_normal(way)
			tool.set_uv(Vector2(tops[k], turf))
			tool.add_vertex(points[k])
	var size := _sim.world_size()
	for side: Array in [[Vector3i.RIGHT, low.x], [Vector3i.LEFT, high.x], [Vector3i.BACK, low.z], [Vector3i.FORWARD, high.z]]:
		var way: Vector3i = side[0]
		var across := way.x != 0
		for i in range(low.z if across else low.x, high.z if across else high.x):
			var behind := Vector2i(side[1] - (1 if way.x > 0 else 0), i) if across else Vector2i(i, side[1] - (1 if way.z > 0 else 0))
			behind = behind.clamp(Vector2i.ZERO, Vector2i(size.x, size.z) - Vector2i.ONE)
			var top := _sim.column_tops(behind.x, behind.y).x
			var one := Vector3(side[1], low.y, i) if across else Vector3(i, low.y, side[1])
			var other := one + (Vector3.BACK if across else Vector3.RIGHT)
			var turf: bool = _sim.is_grass_floor(Vector3i(behind.x, top - 1, behind.y)) or _sim.ramp_at(Vector3i(behind.x, top - 1, behind.y)) != Vector3i.ZERO
			# The ground's height along the wall, a slope's or a rounded foot's too, just behind it.
			var heights: Array[float] = []
			for k in PARTS + 1:
				var at := one.lerp(other, clampf(float(k) / PARTS, 0.01, 0.99)) - Vector3(way) * 0.01
				at = at.clamp(Vector3(0.01, 0.0, 0.01), Vector3(size) - Vector3.ONE * 0.01)
				heights.append(maxf(_sim.ground_height(at.x, at.z, top + 0.5), low.y))
			if heights.max() - heights.min() < 0.01:
				heights = [heights[0], heights[0]]
			var parts := heights.size() - 1
			var by := (other - one) / parts
			for k in parts:
				var from_at := one + by * k - Vector3(way) * BEHIND - (by.normalized() * BEHIND if k == 0 else Vector3.ZERO)
				var to_at := one + by * (k + 1) - Vector3(way) * BEHIND + (by.normalized() * BEHIND if k == parts - 1 else Vector3.ZERO)
				var ends := [[from_at, heights[k]], [to_at, heights[k + 1]]]
				if way == Vector3i.RIGHT or way == Vector3i.FORWARD:  # the side seen is the one towards the pit
					ends.reverse()
				wall.call(ends[0][0], ends[0][1], ends[1][0], ends[1][1], Vector3(way), 1.0 if turf else 0.0)
	var mesh := tool.commit()
	mesh.surface_set_material(0, _wall_material)
	return mesh


## Has the props hidden anew: something else showed them.
func forget_props() -> void:
	_props_hidden = -1


## No tree nor boulder, with its shadow: before the pit they hid it, beside it a trunk or a shadow alone told nothing.
func _hide_props() -> void:
	if _props_hidden == _props.get_child_count():
		return
	_props_hidden = _props.get_child_count()
	for prop in _props.get_children():
		prop.visible = false


## Whether what lies at `at` shows: on the land it would float over the pit, and over the storey its room is left out.
func shows(at: Vector3) -> bool:
	return at.y < _sim.column_tops(floori(at.x), floori(at.z)).y - 0.1 and (not lidded or at.y < storey.y)


## The same for a dwarf, who shows on the land too where the pit is not seen through him.
func shows_dwarf(at: Vector3) -> bool:
	return shows(at) or at.y >= _sim.column_tops(floori(at.x), floori(at.z)).y - 0.1 \
		and _world.before_pit(_camera.global_position, [at], [1.0])[0] == 0


## The room dug that is seen first along a line of sight, empty for none.
func room_along(from: Vector3, along: Vector3) -> Dictionary:
	var found := {}
	var nearest := INF
	for room: Dictionary in rooms:
		if lidded and room.low.y >= storey.y:
			continue
		var at: Variant = AABB(Vector3(room.low), Vector3(room.high - room.low + Vector3i.ONE)).intersects_ray(from, along)
		if at != null and from.distance_squared_to(at) < nearest:
			nearest = from.distance_squared_to(at)
			found = room
	return found


## Where a line of sight meets the floor of the level shown, x and z; not finite over the horizon. Not the storey's bottom: stairs laid
## out go down under it, and what was pointed at slid aside as they did.
func floor_along(from: Vector3, along: Vector3) -> Vector2:
	var far := (_sim.view_level() - from.y) / along.y if absf(along.y) > 1e-3 else -1.0
	return Vector2(from.x + along.x * far, from.z + along.z * far) if far > 0.0 else Vector2.INF


static func _corners(from: Vector3, to: Vector3) -> Array[Vector3]:
	var all: Array[Vector3] = []
	for i in 8:
		all.append(Vector3(to.x if i & 1 else from.x, to.y if i & 2 else from.y, to.z if i & 4 else from.z))
	return all


func _at(point: Vector3) -> Vector2:
	return Vector2.INF if _camera.is_position_behind(point) else _camera.unproject_position(point)


func _draw_marks() -> void:
	if not on:
		return
	var taken := _grips.duplicate()
	_draw_ruler(taken)
	ruler = taken.slice(_grips.size())
	for guide in guides:
		_draw_guide(guide, taken)
	for room: Dictionary in rooms:
		var from := Vector3(room.low)
		var to := Vector3(room.high + Vector3i.ONE)
		if lidded and room.low.y >= storey.y:
			_outline(from, to, FAINT, 1.0)
			continue
		var on_it: bool = room == pointed
		var is_joined := joined.any(func(at: Vector3i) -> bool: return AABB(from, to - from).has_point(Vector3(at) + Vector3.ONE * 0.5))
		if on_it or is_joined:
			_outline(from, to, AMBER if on_it else TONES.good, 2.0)
		# By the corner of its top farthest to the left.
		var best := Vector2.INF
		for corner in _corners(from, to):
			var at := _at(corner)
			if corner.y == to.y and at.is_finite() and (not best.is_finite() or at.x < best.x):
				best = at
		if best.is_finite():
			_write(best, "Level %s" % _sim.level_name(room.low.y), AMBER if on_it else TONES.good if is_joined else PALE, 15, taken, true)


## Of the rooms dug and ordered, those told of with the room laid out, or the cell pointed at.
func _find_guides(room: Dictionary, level: int, tall: int) -> void:
	guides = []
	_laid = []
	if room.has("stairs") or room.is_empty() and aim == null:
		return
	var from: Vector3i = Vector3i(aim.x, level, aim.z) if room.is_empty() else room.low
	var to: Vector3i = from + Vector3i(0, tall - 1, 0) if room.is_empty() else room.high
	_laid = [from, to]
	var id: int = room.get("ordered", -1)
	var others := rooms + ordered.filter(func(one: Dictionary) -> bool: return one.stairs.is_empty() and (id < 0 or one.id != id))
	for over: bool in [true, false]:
		var best := {}
		var least := [INF, INF]
		for one: Dictionary in others:
			var apart: int = one.low.y - to.y if over else from.y - one.high.y
			var aside := maxi(maxi(one.low.x - to.x, from.x - one.high.x), maxi(one.low.z - to.z, from.z - one.high.z))
			var far := [apart, maxi(aside, 0)]
			if apart > 0 and aside <= ASIDE and far < least:
				least = far
				best = one
		if not best.is_empty():
			var sides := []
			for side: Array in [["x0", best.low.x == from.x], ["x1", best.high.x == to.x], ["z0", best.low.z == from.z], ["z1", best.high.z == to.z]]:
				if side[1]:
					sides.append(side[0])
			guides.append({"low": best.low, "high": best.high, "over": over, "sides": sides})


## Its place on the storey's floor, in dashes; a side in line with what is laid out is a whole line, as long as both, and a corner of both is
## tied to the room's.
func _draw_guide(guide: Dictionary, taken: Array[Rect2]) -> void:
	var y: float = storey.x + 0.03
	var from := Vector3(guide.low.x, y, guide.low.z)
	var to := Vector3(guide.high.x + 1, y, guide.high.z + 1)
	var both_from := from.min(Vector3(_laid[0].x, y, _laid[0].z))
	var both_to := to.max(Vector3(_laid[1].x + 1, y, _laid[1].z + 1))
	var sides: Array = guide.sides
	for side: String in ["x0", "x1", "z0", "z1"]:
		var in_line := sides.has(side)
		var a := both_from if in_line else from
		var b := both_to if in_line else to
		if side.begins_with("x"):
			a.x = from.x if side == "x0" else to.x
			b.x = a.x
		else:
			a.z = from.z if side == "z0" else to.z
			b.z = a.z
		_guide_line(a, b, TONES.good if in_line else FAINT, in_line)
	var end: float = guide.low.y if guide.over else guide.high.y + 1
	for x: String in ["x0", "x1"]:
		for z: String in ["z0", "z1"]:
			if sides.has(x) and sides.has(z):
				var corner := Vector3(from.x if x == "x0" else to.x, y, from.z if z == "z0" else to.z)
				_guide_line(corner, Vector3(corner.x, end, corner.z), Color(TONES.good, 0.7), false)
	# Under its corner lowest on the screen.
	var low_at := Vector2.INF
	for corner: Vector3 in [from, to, Vector3(from.x, y, to.z), Vector3(to.x, y, from.z)]:
		var at := _at(corner)
		if at.is_finite() and (not low_at.is_finite() or at.y > low_at.y):
			low_at = at
	if low_at.is_finite():
		var text := "%s Level %s%s" % ["▲" if guide.over else "▼", _sim.level_name(guide.low.y), ": in line" if sides.size() == 4 else ""]
		_write(low_at + Vector2(45.0, 14.0), text, TONES.good.lightened(0.35) if sides.size() == 4 else PALE, 13, taken, true)


func _guide_line(from: Vector3, to: Vector3, color: Color, whole: bool) -> void:
	var a := _at(from)
	var b := _at(to)
	if not a.is_finite() or not b.is_finite():
		return
	if whole:
		_marks.draw_line(a, b, DARK, 4.0, true)
		_marks.draw_line(a, b, color, 2.0, true)
	else:
		_marks.draw_dashed_line(a, b, color, 1.5, DASH, true, true)


## The levels down the edge of the pit farthest to the left, as many as have room, the storey's as one.
func _draw_ruler(taken: Array[Rect2]) -> void:
	var edge := Vector2.INF
	var foot := Vector3.ZERO
	for corner in _corners(Vector3(low), Vector3(low.x, low.y, low.z).max(Vector3(high.x, low.y, high.z))):
		var at := _at(corner + Vector3.UP * (storey.x - low.y))
		if at.is_finite() and (not edge.is_finite() or at.x < edge.x):
			edge = at
			foot = corner
	if not edge.is_finite():
		return
	var top := _sim.column_tops(clampi(int(foot.x), 0, _sim.world_size().x - 1), clampi(int(foot.z), 0, _sim.world_size().z - 1)).x
	var levels := _sim.level_name(storey.x) if storey.y - storey.x < 2 else "%s to %s" % [_sim.level_name(storey.x), _sim.level_name(storey.y - 1)]
	_write(_at(Vector3(foot.x, (storey.x + storey.y) / 2.0, foot.z)), levels, AMBER, 15, taken, false)
	var tall := absf(_at(foot).y - _at(foot + Vector3.UP * (top - low.y)).y) / maxf(top - low.y, 1.0)
	var fits := STEPS.filter(func(step: int) -> bool: return step * tall >= APART)
	var by: int = STEPS[-1] if fits.is_empty() else fits[0]
	for y in range(low.y, top):
		if (y - _sim.level_zero()) % by == 0 and (y < storey.x or y >= storey.y):
			_write(_at(Vector3(foot.x, y + 0.5, foot.z)), _sim.level_name(y), PALE, 13, taken, false)


## `text` to the left of `at`; where another is already it goes up or down when it `moves`, else it is left out.
func _write(at: Vector2, text: String, color: Color, size: int, taken: Array[Rect2], moves: bool) -> void:
	if not at.is_finite():
		return
	var font := _marks.get_theme_font("font", "Label")
	var wide := font.get_string_size(text, HORIZONTAL_ALIGNMENT_LEFT, -1, size).x
	var place := Rect2(at - Vector2(wide + 10.0, size * 0.65), Vector2(wide + 4.0, size * 1.3))
	if at.x > 0.0:  # of a corner still in sight, whole
		place.position.x = maxf(place.position.x, 6.0)
	var free := false
	for step in [0.0, -1.0, 1.0, -2.0, 2.0, -3.0, 3.0] if moves else [0.0]:
		var there := Rect2(place.position + Vector2(0.0, step * place.size.y), place.size)
		if not taken.any(func(r: Rect2) -> bool: return r.intersects(there)):
			place = there
			free = true
			break
	if not free:
		return
	taken.append(place)
	var line := place.position + Vector2(2.0, size)
	_marks.draw_string_outline(font, line, text, HORIZONTAL_ALIGNMENT_LEFT, -1, size, 5, DARK)
	_marks.draw_string(font, line, text, HORIZONTAL_ALIGNMENT_LEFT, -1, size, color)


func _outline(from: Vector3, to: Vector3, color: Color, wide: float) -> void:
	var corners := _corners(from, to)
	for i in 8:
		for bit: int in [1, 2, 4]:
			if i & bit == 0:
				var one := _at(corners[i])
				var other := _at(corners[i | bit])
				if one.is_finite() and other.is_finite():
					_marks.draw_line(one, other, color, wide, true)
