extends "res://shots/room_stairs.gd"
## Shots 101 (`--room-spiral-only`, in no other run): the fort of fort.gd dug on the seed-42 world, then a room laid out with a
## spiral chosen in its section (101a), slid over its floor (101b), the section turned (101c), what it orders in 3D (101d);
## dug (101e), from the four turns of the camera (101f), someone going up it (101g), the level it comes out on (101h); a stairwell
## alone, 3 by 3, up to the open air (101i), dug (101j), two levels up (101k). Fails unless it goes where the pointer says, and is dug as laid out and walked.

func _shape_it() -> bool:
	while main._room_height > 2:
		kit.key(KEY_PAGEDOWN)
		await kit.frames(3)
	await _pull("ceiling", Vector2(0.0, -1.0))
	await _pull("right", Vector2(1.0, 0.0))
	await _press("spiral")
	await kit.shot("101a_spiral")
	var room: Dictionary = main._check_room()
	print("room with a spiral: %s" % room.text)
	if room.access != "spiral" or not room.ok:
		return kit.fail("room spiral shots: no spiral: %s" % room.text)
	var was: Vector3i = room.foot
	var to: int = room.high.x - 1 if was.x < room.high.x - 1 else room.low.x + 1
	await _pull("access", Vector2(to - was.x, 0.0), "101b_slid")
	room = main._check_room()
	if room.foot.x != to:
		return kit.fail("room spiral shots: slid to %s, not %d: %s" % [room.foot, to, room.text])
	# A click anywhere else in the room puts it there.
	var s: Control = main.section
	var other: int = room.low.x + 1 if to != room.low.x + 1 else room.high.x - 1
	var face: Vector2 = s._face.global_position
	var at: Vector2 = face + s._at(s._along(Vector3i(other, 0, 0)) - s._first, LEVEL - s._from.y) + Vector2.ONE * s._cell / 2.0
	kit.hover(at)
	await kit.frames(2)
	_button(at, true)
	_button(at, false)
	await kit.frames(4)
	room = main._check_room()
	if room.foot.x != other:
		return kit.fail("room spiral shots: put at %s, not %d: %s" % [room.foot, other, room.text])
	await _press("turn")
	await kit.shot("101c_turned")
	for i in 3:
		await _press("turn")
	_look(["", Vector2(32.0, 32.0), 11.0])
	await kit.frames(3)
	await kit.shot("101d_in_3d")
	return true


func _dig_it() -> bool:
	var room: Dictionary = main._check_room()
	kit.click(_on_screen(room.low))
	await kit.frames(4)
	if main.sim.designated_blocks().is_empty() or main.section.visible:
		return kit.fail("room spiral shots: the click orders no room: %s" % main.message.text)
	await kit.park_mouse()
	if not await kit.step_until(func(): return main.sim.designated_blocks().is_empty(), Fort.DIG_LIMIT):
		return kit.fail("room spiral shots: %d orders left" % main.sim.designated_blocks().size())
	main.set_tool(main.tool_index("dig"))
	kit.settle_effects()
	main._refresh_markers()
	var view := ["", Vector2(32.0, 32.0), 10.0]
	for turn in 4:
		await _film(view, "101%s_turned" % ["e", "f1", "f2", "f3"][turn])
		main.rig._yaw_step += 1
		main.rig.set_angle(main.rig.angle)
	# A dig past its top sends one up, or down.
	var top: Vector3i = room.landings[-1]
	var given := false
	for way: Vector3i in [Vector3i.RIGHT, Vector3i.LEFT, Vector3i.BACK, Vector3i.FORWARD]:
		given = given or (absi(top.x + way.x - room.foot.x) > 1 or absi(top.z + way.z - room.foot.z) > 1) \
			and main.sim.order_dig(top + way).is_empty()
	if not given:
		return kit.fail("room spiral shots: no dig past its top")
	main._orders_changed()
	var on := func(d):
		return d.real_y > LEVEL + 0.4 and d.real_y < LEVEL + 2.9
	if not await kit.step_until(func(): return main.dwarves.any(on), 300.0):
		return kit.fail("room spiral shots: nobody goes up the spiral")
	await _film(view, "101g_going_up")
	main.sim.set_view_level(top.y)
	main._on_level_changed()
	await _film(view, "101h_top")
	return await _dig_well(room)


## A stairwell alone, 3 by 3, laid out against the room's south wall, from its floor up to the open air.
func _dig_well(room: Dictionary) -> bool:
	main.sim.set_view_level(LEVEL)
	main._on_level_changed()
	if not await kit.pick_tool("room"):
		return false
	var low := Vector3i(room.low.x, LEVEL, room.high.z + 1)
	main._room = {"from": low, "to": low + Vector3i(2, 0, 2)}
	kit.hover(_on_screen(low))
	await kit.frames(4)
	var well: Dictionary = main._check_room()
	while well.ok and well.over > 0 and well.high.y - well.low.y < 20:
		kit.key(KEY_PAGEUP)
		await kit.frames(3)
		well = main._check_room()
	print("stairwell: %s" % main.message.text)
	if not well.ok or not well.well or well.high.y - well.low.y < 6:
		return kit.fail("room spiral shots: no stairwell: %s" % well.text)
	await kit.shot("101i_stairwell")
	Engine.time_scale = 1.0
	kit.click(_on_screen(low))
	await kit.frames(4)
	if main.sim.designated_blocks().is_empty():
		return kit.fail("room spiral shots: the click orders no stairwell: %s" % main.message.text)
	await kit.park_mouse()
	if not await kit.step_until(func(): return main.sim.designated_blocks().is_empty(), Fort.DIG_LIMIT):
		return kit.fail("room spiral shots: %d orders of the stairwell left" % main.sim.designated_blocks().size())
	main.set_tool(main.tool_index("dig"))
	kit.settle_effects()
	main._refresh_markers()
	await _film(["", Vector2(31.0, 34.0), 10.0], "101j_stairwell_dug")
	main.sim.set_view_level(LEVEL + 2)
	main._on_level_changed()
	await _film(["", Vector2(31.0, 34.0), 10.0], "101k_stairwell_two_up")
	return true
