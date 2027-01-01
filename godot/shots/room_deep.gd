extends "res://shots/room_ways.gd"
## Shots 108 (`--room-deep-only`, in no other run): a room laid out at the bottom of the highest ground, the bare rock over it left out of its section
## (108a); a ladder added to it (108b) and pulled over the band at once (108c); the room dragged up to the band, which gives way (108d); turned (108e); brought near the
## surface, where nothing is left out (108f); one under a room dug halfway down, which is shown (108g). Fails unless its cells stay large, the ladder goes where it is pulled and the room moves as it is dragged.

const LOW := 1


func run() -> bool:
	if main.sim.seed != 42:
		return kit.fail("deep room shots: made for seed 42, not %d" % main.sim.seed)
	Engine.time_scale = 1.0
	main.set_caverns(false)
	main.sim.set_dwarf_count(5)
	main.sim.set_free_time(false)
	main.add_dwarf_views()
	main.rig.follow = null
	main.set_level_cut(true)
	main.minimap_on = true
	main._apply_view()
	if not await kit.pick_tool("room"):
		return false
	main.sim.set_view_level(LEVEL)
	main._on_level_changed()
	if not await _lay_out():
		return false
	main.room_layout._set_room_height(3)
	await kit.frames(2)
	var room: Dictionary = main.room_layout._check_room()
	var by: Vector3i = room.high - room.low
	# Under the highest ground there is.
	var best := Vector3i.ZERO
	var most := -1
	var world: Vector3i = main.sim.world_size()
	for x in range(6, world.x - 12, 3):
		for z in range(6, world.z - 12, 3):
			var low := Vector3i(x, LOW, z)
			var there: Dictionary = main.sim.check_room(low, low + Vector3i(by.x, 0, by.z), 3, "", main.room_layout.ANYWHERE, -1, 0, [] as Array[Vector4i], main.room_layout.ANYWHERE)
			if there.ok and there.over > most:
				most = there.over
				best = low
	main.room_layout._put_room(best)
	_look(["", Vector2(best.x, best.z), 16.0])
	await kit.frames(4)
	var s: Control = main.section
	print("deep: %d levels over it, cells of %d, left out %s" % [most, s._cell, s._bands()])
	await kit.shot("108a_deep")
	if most > 8 and (s._hidden.is_empty() or s._cell < 15.0):
		return kit.fail("deep room shots: cells of %d, %d levels left out" % [s._cell, s._hidden.size()])
	kit.click(s._face.global_position + s._buttons().add_ladder.get_center())
	await kit.frames(4)
	if not _ways(1):
		return false
	await _pull_top(0, 1)
	await kit.shot("108b_ladder_added")
	var band: Vector2i = s._bands()[0]
	var top: Rect2 = s._top_of(0)
	var from: Vector2 = s._face.global_position + Vector2(top.get_center().x, top.position.y)
	await _drag(from, Vector2(from.x, s._face.global_position.y + s._line_of(band.x + band.y) - 2.0))
	await kit.shot("108c_over_the_band")
	room = main.room_layout._check_room()
	print("deep: the ladder goes up to %d, over the band %s" % [room.more[0].way[-1].y, band])
	if room.more[0].way[-1].y < band.x + band.y - 1:
		return kit.fail("deep room shots: the ladder stops at %d, not over %s" % [room.more[0].way[-1].y, band])
	var held: Vector2 = s._face.global_position + s._box().get_center() + Vector2(-0.4, 0.9) * s._cell
	var low: Vector3i = room.low
	await _drag(held, held + Vector2(0.0, -4.0 * s._cell))
	await kit.shot("108d_dragged_up")
	room = main.room_layout._check_room()
	if room.low.y != low.y + 4:
		return kit.fail("deep room shots: dragged up to %s from %s" % [room.low, low])
	await _press("turn")
	await kit.shot("108e_turned")
	main.room_layout._put_room(room.low + Vector3i.UP * (room.over - 1))
	await kit.frames(4)
	await kit.shot("108f_near_the_surface")
	if not s._hidden.is_empty():
		return kit.fail("deep room shots: %d levels left out near the surface" % s._hidden.size())
	return await _under_a_room()


## A room dug halfway down shows in the section of one laid out under it: its levels are not left out.
func _under_a_room() -> bool:
	var s: Control = main.section
	main.room_layout._room_more = [] as Array[Vector4i]
	main.room_layout._set_room_height(2)
	var room: Dictionary = main.room_layout._check_room()
	var by: Vector3i = room.high - room.low
	var world: Vector3i = main.sim.world_size()
	var most := -1
	var best := Vector3i.ZERO
	for x in range(6, world.x - 12, 3):
		for z in range(6, world.z - 12, 3):
			for y in range(6, 12):
				var low := Vector3i(x, y, z)
				var there: Dictionary = main.sim.check_room(low, low + Vector3i(by.x, 0, by.z), 2, "", main.room_layout.ANYWHERE, -1, 0, [] as Array[Vector4i], main.room_layout.ANYWHERE)
				if there.ok and not there.entry.is_empty() and there.over > most:
					most = there.over
					best = low
	if most < 0:
		return kit.fail("deep room shots: no place for a room halfway down")
	main.room_layout._put_room(best)
	await kit.frames(3)
	kit.key(KEY_ENTER)
	await kit.frames(6)
	await kit.park_mouse()
	if not await kit.step_until(func(): return main.sim.designated_blocks().is_empty(), Fort.DIG_LIMIT):
		return kit.fail("deep room shots: the room halfway down is not dug")
	Engine.time_scale = 1.0
	main.sim.set_view_level(LEVEL)
	main._on_level_changed()
	_look(["", Vector2(40.0, 40.0), 16.0])
	await kit.frames(3)
	if not await _lay_out():
		return false
	main.room_layout._set_room_height(3)
	main.room_layout._put_room(Vector3i(best.x, LOW, best.z))
	await kit.frames(4)
	await kit.shot("108g_under_a_room")
	print("deep: under a room dug at %d, %d levels over it: left out %s, cells of %d" % [best.y, most, s._bands(), s._cell])
	for level in [best.y, best.y + 1]:
		if s._hidden.has(level):
			return kit.fail("deep room shots: the level %d of the room over it is left out" % level)
	return true
