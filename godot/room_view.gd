extends RefCounted
## How the rooms and stairs are drawn in the 3D view: the one laid out, with its ways out, and the outlines and marks of those ordered (`main.room_view`).

const Main := preload("res://main.gd")
const OrderBoxes := preload("res://order_boxes.gd")
const SectionView := preload("res://section_view.gd")

## Half the width of the thread up planned stairs, and how thick their landings are drawn, in cells.
const THREAD := 0.07
const LANDING := 0.12

var main: Main
var _arrival_material: ShaderMaterial
var _arrow_material: StandardMaterial3D
## The arrow's mesh (_arrow), made once.
var _arrow_mesh: ArrayMesh
var _astray_material: StandardMaterial3D
## The room's box while the view is where a way out of it comes out.
var _under_materials: Array[ShaderMaterial] = []
var _room_outlines: Node3D
var _outlines_key := []
## The stones to lay, before and once ordered.
var _stone_material: ShaderMaterial
## The spiral of the room laid out: orange, seen through the terrain, its steps in lighter and darker shades.
var _spiral_material: ShaderMaterial
## Its preview in 3D: a box as high as the room and one per ladder block, seen through the ground, in the
## orders' orange, red when refused (_show_room), and what it was built for.
var _room_preview: Node3D
var _room_materials: Array[ShaderMaterial] = []
var _room_key := []
var _outline_materials := {}
var _far_materials := {}
## Where a way out of the room laid out gets somewhere, and where it does not (`_show_arrival`).
var _joined_material: ShaderMaterial
var _joined_arrow: StandardMaterial3D
var _astray_box: ShaderMaterial
var _cut_materials := {}


func _init(of: Main) -> void:
	main = of


## The rooms in 3D, each in the colour of its tag, but the one laid out: on the level shown a line round it on the ground cut there, behind what
## stands before it (a whole box ran across the dwarves and what they dig); off it, their place on the ground only.
func _outline_rooms() -> void:
	var key := []
	if not main.view_2d:
		for room: Dictionary in main.room_tags.rooms:
			# On another level it is shown while its tag is pointed at only: all the time, it lay over what is there.
			if room.id != main.room_tags.editing and (room.away == 0 or room.id == main.room_tags.pointed):
				key.append([room.low, room.high, room.tone, room.away != 0, main.room_tags.mark_height(room), main.world.cut_height() if main._level_cut() else INF])
	if key == _outlines_key:
		return
	_outlines_key = key
	for child in _room_outlines.get_children():
		child.queue_free()
	for one: Array in key:
		var low := Vector3(one[0])
		var high := Vector3(one[1]) + Vector3.ONE
		if one[3]:  # whole, through the ground, it seemed to stand on the meadow
			low.y = one[4]
			high.y = low.y + 0.04
		elif is_finite(one[5]):
			low = Vector3(low.x - 0.03, one[5] + 0.01, low.z - 0.03)
			high = Vector3(high.x + 0.03, one[5] + 0.05, high.z + 0.03)
		_room_box(low, high, (_far_materials if one[3] else _cut_materials if is_finite(one[5]) else _outline_materials)[one[2]], _room_outlines)


## The room laid out (`room`: _check_room; empty: none) in the section and, in 3D, as a box over all of
## it, drawn over the ground that hides it and past the level cut, a fine line at each level, and
## one over each block of its ladder, or each step of its stairs, or its spiral as it will stand, and each landing of it.
func _show_room(room: Dictionary) -> void:
	if not room.is_empty():
		room.seen = main.room_layout._seen
	main.section.show_room(room, floorf(main.get_viewport().get_visible_rect().size.x * SectionView.WIDTH),
		not main.room_layout._room.is_empty(), "none" if room.get("no_entry", false) and room.access.is_empty() else main.room_layout._room_access, [main.sim.terrain_version(), main._orders_stamp])
	main.minimap.section_line = main.section.line
	var editing: int = -1 if room.is_empty() else room.ordered
	if editing != main.room_tags.editing:
		main.room_tags.editing = editing
		_outline_rooms()
	var key := [] if room.is_empty() or main.view_2d else [room.low, room.high, room.ok or room.as_is, room.access,
		room.foot, room.laid, room.entry, room.way, room.more, room.get("stop_low"), room.get("stop_high"), room.get("arrival"), room.outlets, main.room_layout._seen >= 0]
	if key == _room_key:
		return
	_room_key = key
	for child in _room_preview.get_children():
		child.queue_free()
	if key.is_empty():
		return
	if main.room_layout._seen >= 0:
		for out: Dictionary in room.outlets:
			_show_outlet(out)
	elif room.has("arrival"):  # where they lead to
		var to := Vector3(room.arrival)
		_room_box(to, to + Vector3(1.0, 0.12, 1.0), _arrival_material)
	else:
		for out: Dictionary in _arrivals(room):
			_show_arrival(out, room)
	var material := (_room_materials if main.room_layout._seen < 0 else _under_materials)[0 if room.ok or room.as_is else 1]
	var low := Vector3(room.low)
	var high := Vector3(room.high) + Vector3.ONE
	_room_box(low, high, material)
	for y in range(room.low.y + 1, room.high.y + 1) if main.room_layout._seen < 0 else []:
		var fine := material.duplicate() as ShaderMaterial
		fine.set_shader_parameter("fill", Color(0, 0, 0, 0))
		fine.set_shader_parameter("width", 0.02)
		_room_box(Vector3(low.x, y, low.z), Vector3(high.x, y + 0.001, high.z), fine)
	if room.access == "spiral":
		var spiral := MeshInstance3D.new()
		spiral.cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_OFF
		spiral.mesh = main.world.spiral_ghost(room.way.slice(0, room.rises.size()), room.rises, false, true, _spiral_material)
		_room_preview.add_child(spiral)
	else:
		_way_boxes(room.way, room.rises)
	for way: Dictionary in room.more:
		_way_boxes(way.way, way.rises)
	var entry_rises: Array = room.entry.map(func(_b): return room.entry_rise) if room.entry_kind == "stairs" else []
	_way_boxes(room.entry, entry_rises)  # its way in
	if main.room_layout._seen < 0:
		var stairs: bool = room.access == "stairs"
		if stairs and room.goes_on:  # one staircase, one thread
			var landing := [] if room.rises.size() == room.way.size() else [Vector3i.ZERO]
			_way_thread(room.way + room.entry, room.rises + landing + entry_rises)
		else:
			if stairs:
				_way_thread(room.way, room.rises)
			_way_thread(room.entry, entry_rises)
		for i: int in room.more.size():
			var leads: bool = not room.outlets.any(func(out): return out.part == "way:%d" % i and not out.leads)
			_way_thread(room.more[i].way, room.more[i].rises, leads)
	for block: Vector3i in room.laid:  # a stone each
		if not block in room.way or room.access == "spiral":
			_room_box(Vector3(block) + Vector3.ONE * 0.04, Vector3(block) + Vector3.ONE * 0.96, _stone_material)
	if room.has("stop_low"):
		_room_box(Vector3(room.stop_low) - Vector3.ONE * 0.03, Vector3(room.stop_high) + Vector3.ONE * 1.03, main.ladder_plan._ladder_materials[1])
	for landing: Vector3i in room.landings:
		var at := Vector3(landing)
		_room_box(at, at + Vector3(1.0, 0.06, 1.0), main.ladder_plan._ladder_materials[0])


## Where the ways out of the room laid out come out, as `outlets`, with its own ladder or spiral raised over its ceiling that stops in the ground.
func _arrivals(room: Dictionary) -> Array:
	if room.is_empty():
		return []
	if room.has("stairs"):  # their tag says the rest: they may well lead to what is not dug yet
		return room.outlets.filter(func(out): return out.leads)
	var all: Array = room.outlets.duplicate()
	var top: Variant = room.landings[-1] if room.access == "spiral" and not room.landings.is_empty() else room.way[-1] if room.access == "ladder" and not room.way.is_empty() else null
	var goes_on: bool = top != null and room.entry.any(func(b: Vector3i) -> bool: return (b - top).length_squared() <= 3)
	if top != null and top.y > room.high.y and not goes_on and not all.any(func(out): return out.part == "access"):
		all.append({"part": "access", "at": top, "towards": Vector3i.ZERO, "leads": false, "place": "stops in the ground at level %s" % main.sim.level_name(top.y)})
	return all


## Under the room laid out, looked at itself: green where a way out gets somewhere, with the hole a spiral comes up by; red where it stops in the ground.
func _show_arrival(out: Dictionary, room: Dictionary) -> void:
	var at := Vector3(out.at)
	var material := _joined_material if out.leads else _astray_box
	if not out.leads:
		_room_box(at, at + Vector3.ONE, material)
		return
	_room_box(at + Vector3(0.0, 0.02, 0.0), at + Vector3(1.0, 0.14, 1.0), material)
	if out.part == "access" and room.access == "spiral":
		var hole := Vector3(room.foot.x, at.y + 0.02, room.foot.z)
		_room_box(hole, hole + Vector3(2.0, 0.05, 2.0), material)
	_arrow_at(out, _joined_arrow)


## Where a way out comes out (`out`: one of `outlets`): the square one sets foot on, and an arrow the way one walks there.
func _show_outlet(out: Dictionary) -> void:
	var at := Vector3(out.at)
	if not out.leads:
		_room_box(at, at + Vector3.ONE, main.ladder_plan._ladder_materials[1])
		return
	_room_box(at + Vector3(0.0, 0.02, 0.0), at + Vector3(1.0, 0.14, 1.0), _arrival_material)
	_arrow_at(out, _arrow_material)


## An arrow on the square a way out comes out on, the way one walks there.
func _arrow_at(out: Dictionary, material: Material) -> void:
	if out.towards == Vector3i.ZERO:
		return
	var arrow := MeshInstance3D.new()
	arrow.cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_OFF
	arrow.mesh = _arrow()
	arrow.material_override = material
	arrow.position = Vector3(out.at) + Vector3(0.5, 0.2, 0.5)
	arrow.rotation.y = atan2(-out.towards.x, -out.towards.z)
	_room_preview.add_child(arrow)


## A flat arrow to -z, over the square it starts on and into the next.
func _arrow() -> ArrayMesh:
	if _arrow_mesh != null:
		return _arrow_mesh
	var points := PackedVector3Array()
	for at: Vector2 in [Vector2(-0.12, 0.35), Vector2(-0.12, -0.65), Vector2(0.12, -0.65), Vector2(-0.12, 0.35), Vector2(0.12, -0.65), Vector2(0.12, 0.35),
			Vector2(-0.36, -0.6), Vector2(0.0, -1.15), Vector2(0.36, -0.6)]:
		points.append(Vector3(at.x, 0.0, at.y))
	_arrow_mesh = _mesh_of(points)
	return _arrow_mesh


## A mesh of the triangles whose corners are `points`, three by three.
static func _mesh_of(points: PackedVector3Array) -> ArrayMesh:
	var arrays := []
	arrays.resize(Mesh.ARRAY_MAX)
	arrays[Mesh.ARRAY_VERTEX] = points
	var mesh := ArrayMesh.new()
	mesh.add_surface_from_arrays(Mesh.PRIMITIVE_TRIANGLES, arrays)
	return mesh


## The way one walks up stairs, from their foot to where they come out, as one ribbon and an arrow: flights and landings read as one staircase.
## `rises`: the way each flight goes, zero for a landing, as for the blocks past its end. Red and with no arrow when it `leads` nowhere.
func _way_thread(way: Array, rises: Array, leads := true) -> void:
	if way.is_empty() or rises.is_empty():
		return
	var points: Array[Vector3] = []
	var last := Vector3.ZERO
	for i: int in way.size():
		var middle := Vector3(way[i]) + Vector3(0.5, 0.16, 0.5)
		var rise := Vector3(rises[i]) if i < rises.size() else Vector3.ZERO
		if rise == Vector3.ZERO:
			points.append(middle)
			continue
		points.append(middle - rise * 0.5)
		points.append(middle + rise * 0.5 + Vector3.UP)
		last = rise
	if leads:
		points.append(points[-1] + last * 0.7)
	var ribbon := PackedVector3Array()
	for i in points.size() - 1:
		var along := points[i + 1] - points[i]
		if along.length() < 0.01:
			continue
		var side := along.cross(Vector3.UP).normalized() * THREAD
		ribbon.append_array([points[i] - side, points[i + 1] - side, points[i + 1] + side, points[i] - side, points[i + 1] + side, points[i] + side])
	var tip := points[-1]
	var wide := last.cross(Vector3.UP) * THREAD * 3.5
	if leads:
		ribbon.append_array([tip - wide, tip + last * 0.5, tip + wide])
	var thread := MeshInstance3D.new()
	thread.cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_OFF
	thread.mesh = _mesh_of(ribbon)
	thread.material_override = _arrow_material if leads else _astray_material
	_room_preview.add_child(thread)


## The boxes of a ladder's levels, or of stairs: `rises`, the way each flight goes.
func _way_boxes(way: Array, rises: Array) -> void:
	for i: int in way.size():
		var at := Vector3(way[i])
		if i >= rises.size():
			_room_box(at, at + Vector3(1.0, 1.0 if rises.is_empty() else LANDING, 1.0), main.ladder_plan._ladder_materials[0])
			continue
		# A flight: four steps, on the rock left under them.
		var rise := Vector3(rises[i])
		var middle := at + Vector3(0.5, 0.0, 0.5)
		var across := Vector3(0.5, 0.0, 0.5) * (Vector3.ONE - rise.abs())
		for step in 4:
			var one := middle + rise * (step / 4.0 - 0.5) - across
			var other := middle + rise * ((step + 1) / 4.0 - 0.5) + across + Vector3.UP * (step + 0.5) / 4.0
			_room_box(one.min(other), one.max(other), main.ladder_plan._ladder_materials[0])


func _room_box(low: Vector3, high: Vector3, material: Material, parent := _room_preview) -> void:
	var box := MeshInstance3D.new()
	box.cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_OFF
	box.mesh = main._drag_box
	box.material_override = material
	box.position = (low + high) / 2.0
	box.scale = (high - low) / main._drag_box.size
	if parent == _room_outlines:
		box.sorting_offset = OrderBoxes.UNDER
	parent.add_child(box)


## Looking only, at any level, outdoors or at the model, nothing drawn to help with building lies over the scene: a small sign tells where work is
## going on.
func _mark_sites(delta: float) -> void:
	var only_looks := not main._tools_on()
	if main._work_signs.visible != only_looks:
		main._work_signs.visible = only_looks
		main.get_node(^"Markers").visible = not only_looks
		main._work_marks.visible = not only_looks
	if only_looks:
		main._work_signs.follow(main.sim, main.world, main.sim.view_level() if main._level_cut() else -2 if main.modelled() else -1, main._orders_stamp, main.camera, delta)
