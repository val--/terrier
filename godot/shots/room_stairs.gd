extends "res://shots/rooms.gd"
## Shots 100 (`--room-stairs-only`, in no other run): the fort of fort.gd dug on the seed-42 world, then a room shaped with the
## mouse in its section: its ceiling pulled up (100a), a side pulled out (100b), its ladder slid along the wall at the back
## (100c) and put in the one at the end (100d), stairs chosen (100e), the section turned (100f, 100g), what it orders in 3D
## (100h); dug (100i), its stairs from the four turns of the camera (100j), over low walls, one going up them (100l). Fails unless each
## pull does what the pointer says, and the stairs are dug as they were laid out and walked.

func run() -> bool:
	if main.sim.seed != 42:
		return kit.fail("room stairs shots: made for seed 42, not %d" % main.sim.seed)
	if not await _dig(3):
		return false
	if not await kit.step_until(func(): return main.sim.designated_blocks().is_empty(), Fort.DIG_LIMIT):
		return kit.fail("room stairs shots: the fort is not dug")
	main.set_lamplight(true)
	main.minimap_on = true
	main._apply_view()
	main.sim.set_view_level(LEVEL)
	main._on_level_changed()
	if not await kit.pick_tool("room") or not await _lay_out():
		return false
	Engine.time_scale = 1.0
	return await _shape_it() and await _dig_it()


## The section's part `name` pulled by so many cells, with the mouse.
func _pull(name: String, cells: Vector2, shot := "") -> void:
	var s: Control = main.section
	var at: Vector2 = s._box().get_center()
	var by: Vector2 = cells * s._cell
	match name:
		"ceiling": at.y = s._box().position.y
		"left": at = s._side_grip("left").get_center()
		"right": at = s._side_grip("right").get_center()
		"access":
			var foot: Vector3i = s._room.foot
			at = s._spot(foot).get_center()
			by = s.foot_point(foot + s._right * int(cells.x)) - s.foot_point(foot)
	var face: Vector2 = s._face.global_position
	kit.hover(face + at)
	await kit.frames(3)
	if s._over != name:
		push_error("over %s, not %s" % [s._over, name])
	_button(face + at, true)
	await kit.frames(2)
	for part in [0.5, 1.0]:
		kit.hover(face + at + by * part)
		await kit.frames(3)
	if not shot.is_empty():
		await kit.shot(shot)
	_button(face + at + by, false)
	await kit.frames(3)


func _button(at: Vector2, pressed: bool) -> void:
	var ev := InputEventMouseButton.new()
	ev.button_index = MOUSE_BUTTON_LEFT
	ev.pressed = pressed
	ev.position = at
	ev.global_position = at
	Input.parse_input_event(ev)


func _press(name: String) -> void:
	var at: Vector2 = main.section._face.global_position + main.section._buttons()[name].get_center()
	kit.hover(at)
	await kit.frames(2)
	_button(at, true)
	_button(at, false)
	await kit.frames(4)


func _size_is(wide: int, deep: int, tall: int, what: String) -> bool:
	var room: Dictionary = main.room_layout._check_room()
	var is_now := Vector3i(room.high - room.low) + Vector3i.ONE
	print("room %s: %s, %s" % [what, is_now, main.message.text])
	if is_now != Vector3i(wide, tall, deep) or not room.ok:
		return kit.fail("room stairs shots: %s, the room is %s: %s" % [what, is_now, room.text])
	return true


func _shape_it() -> bool:
	while main.room_layout._room_height > 2:
		kit.key(KEY_PAGEDOWN)
		await kit.frames(3)
	await _pull("ceiling", Vector2(0.0, -2.0), "100a_ceiling_pulled")
	if not _size_is(5, 4, 4, "its ceiling pulled"):
		return false
	await _pull("right", Vector2(1.0, 0.0), "100b_side_pulled")
	if not _size_is(6, 4, 4, "a side pulled"):
		return false
	var room: Dictionary = main.room_layout._check_room()
	# To the middle of the wall at the back, then in the one at the end.
	var s: Control = main.section
	var k: int = s._along(room.foot)
	await _pull("access", Vector2(room.low.x + 2 - k, 0.0), "100c_ladder_slid")
	room = main.room_layout._check_room()
	if room.access != "ladder" or room.foot != Vector3i(room.low.x + 2, LEVEL, room.low.z - 1):
		return kit.fail("room stairs shots: the ladder slid to %s: %s" % [room.foot, room.text])
	await _pull("access", Vector2(room.high.x + 1 - room.foot.x, 0.0), "100d_ladder_at_the_end")
	room = main.room_layout._check_room()
	if room.foot.x != room.high.x + 1:
		return kit.fail("room stairs shots: the ladder put at %s: %s" % [room.foot, room.text])
	await _press("stairs")
	await kit.shot("100e_stairs")
	room = main.room_layout._check_room()
	print("room with stairs: %s" % room.text)
	if room.access != "stairs":
		return kit.fail("room stairs shots: no stairs: %s" % room.text)
	await _press("turn")
	await kit.shot("100f_turned")
	await _press("turn")
	await kit.shot("100g_turned_twice")
	await _press("turn")
	await _press("turn")
	_look([ "", Vector2(32.0, 32.0), 11.0])
	await kit.frames(3)
	await kit.shot("100h_in_3d")
	return true


func _dig_it() -> bool:
	var room: Dictionary = main.room_layout._check_room()
	kit.key(KEY_ENTER)
	await kit.frames(4)
	if main.sim.designated_blocks().is_empty() or main.section.visible:
		return kit.fail("room stairs shots: Enter orders no room: %s" % main.message.text)
	await kit.park_mouse()
	if not await kit.step_until(func(): return main.sim.designated_blocks().is_empty(), Fort.DIG_LIMIT):
		return kit.fail("room stairs shots: %d orders left" % main.sim.designated_blocks().size())
	main.set_tool(main.tool_index("dig"))
	kit.settle_effects()
	main.markers._refresh_markers()
	var view := ["", Vector2(32.0, 32.0), 10.0]
	await _film(view, "100i_done")
	for turn in 4:
		main.rig._turned += 2
		main.rig.set_angle(main.rig.angle)
		await _film(view, "100j%d_turned" % (turn + 1))
	main.world.set_low_walls(true)
	await _film(view, "100k_low_walls")
	main.world.set_low_walls(false)
	# A dig past the door sends one up.
	var door: Vector3i = room.way[-1]
	var refused: String = main.sim.order_dig(door + room.wall)
	if not refused.is_empty():
		return kit.fail("room stairs shots: the dig past the door refused: %s" % refused)
	main._orders_changed()
	var up := func(d): return d.real_y > LEVEL + 1.4 and d.real_y < LEVEL + 2.9
	if not await kit.step_until(func(): return main.dwarves.any(up), 300.0):
		return kit.fail("room stairs shots: nobody goes up the stairs")
	await _film(view, "100l_going_up")
	main.sim.set_view_level(door.y)
	main._on_level_changed()
	await _film(view, "100m_doors_level")
	return true
