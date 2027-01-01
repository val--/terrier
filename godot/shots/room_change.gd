extends "res://shots/room_stairs.gd"
## Shots 102 (`--room-change-only`, in no other run): the fort of fort.gd dug on the seed-42 world, a room with a ladder dug in it
## (102a), pointed at with the room tool (102b) and clicked (102c); stairs chosen for it (102d), what it orders in 3D (102e), ordered
## (102f), a dwarf bringing a stone (102g), half built (102h), built (102i, from two turns of the camera); then opened again and a side
## pulled out (102j), dug (102k). Fails unless the click takes the room as it is, and both changes are done as laid out.

const VIEW := ["", Vector2(32.0, 32.0), 10.0]


func _shape_it() -> bool:
	while main.room_layout._room_height > 2:
		kit.key(KEY_PAGEDOWN)
		await kit.frames(3)
	await _pull("ceiling", Vector2(0.0, -2.0))
	await _pull("right", Vector2(1.0, 0.0))
	return _size_is(6, 4, 4, "laid out")


func _dig_it() -> bool:
	var room: Dictionary = main.room_layout._check_room()
	if not await _order_it(room, "a room with a ladder"):
		return false
	_look(VIEW)
	await kit.shot("102a_dug_with_a_ladder")
	if not await _open_it(room, "102b_pointed_at", "102c_clicked"):
		return false
	await _press("stairs")
	await kit.shot("102d_stairs_asked")
	var changed: Dictionary = main.room_layout._check_room()
	print("stairs asked: %s" % main.message.text)
	if not changed.ok or changed.access != "stairs" or changed.laid.is_empty():
		return kit.fail("room change shots: no stairs to build: %s" % changed.text)
	_look(["", Vector2(32.0, 32.0), 11.0])
	await kit.frames(3)
	await kit.shot("102e_in_3d")
	kit.key(KEY_ENTER)
	await kit.frames(4)
	print("ordered: %s" % main.message.text)
	if main.sim.designated_blocks().is_empty():
		return kit.fail("room change shots: Enter orders nothing: %s" % main.message.text)
	await kit.park_mouse()
	main.set_tool(main.tool_index("dig"))
	await _film(VIEW, "102f_ordered")
	var orders: int = main.sim.designated_blocks().size()
	var brings := func(d) -> bool:
		return main.sim.dwarf_carrying(d.index) == "stone" and d.real_y < LEVEL + 1.0 and d.real_y > LEVEL - 0.5 \
			and d.position.x > changed.low.x and d.position.x < changed.high.x + 1 \
			and d.position.z > changed.low.z and d.position.z < changed.high.z + 1
	if not await kit.step_until(func(): return main.dwarves.any(brings), 400.0):
		return kit.fail("room change shots: nobody brings a stone")
	await _film(VIEW, "102g_a_stone_brought")
	if not await kit.step_until(func(): return main.sim.designated_blocks().size() <= orders / 2, Fort.DIG_LIMIT):
		return kit.fail("room change shots: %d orders left of %d" % [main.sim.designated_blocks().size(), orders])
	await _film(VIEW, "102h_half_built")
	if not await kit.step_until(func(): return main.sim.designated_blocks().is_empty(), Fort.DIG_LIMIT):
		return kit.fail("room change shots: %d orders of the stairs left" % main.sim.designated_blocks().size())
	kit.settle_effects()
	main.markers._refresh_markers()
	for turn in 2:
		await _film(VIEW, "102i%d_built" % (turn + 1))
		main.rig._turned += 2
		main.rig.set_angle(main.rig.angle)
	for turn in 2:
		main.rig._turned += 2
		main.rig.set_angle(main.rig.angle)
	if not await kit.pick_tool("room") or not await _open_it(changed, "", ""):
		return false
	await _pull("right", Vector2(1.0, 0.0), "102j_side_pulled")
	var larger: Dictionary = main.room_layout._check_room()
	print("a side pulled: %s" % main.message.text)
	if not larger.ok or larger.high.x != changed.high.x + 1:
		return kit.fail("room change shots: not made larger: %s" % larger.text)
	if not await _order_it(larger, "the larger room"):
		return false
	await _film(VIEW, "102k_larger")
	var now: Dictionary = main.sim.room_at(larger.low)
	if now.is_empty() or now.low != larger.low or now.high != larger.high or now.access != "stairs":
		return kit.fail("room change shots: the room dug is %s" % now)
	return true


func _order_it(room: Dictionary, what: String) -> bool:
	Engine.time_scale = 1.0
	kit.key(KEY_ENTER)
	await kit.frames(4)
	print("%s: %s" % [what, main.message.text])
	if main.sim.designated_blocks().is_empty() or main.section.visible:
		return kit.fail("room change shots: Enter orders not %s: %s" % [what, main.message.text])
	await kit.park_mouse()
	if not await kit.step_until(func(): return main.sim.designated_blocks().is_empty(), Fort.DIG_LIMIT):
		return kit.fail("room change shots: %d orders left of %s" % [main.sim.designated_blocks().size(), what])
	kit.settle_effects()
	main.markers._refresh_markers()
	return true


## Points at the floor of the dug `room`, then clicks it: the section shows it as it is.
func _open_it(room: Dictionary, pointed: String, clicked: String) -> bool:
	Engine.time_scale = 1.0
	var at := _on_screen(room.low + Vector3i(2, 0, 2))
	kit.hover(at)
	await kit.frames(4)
	if not pointed.is_empty():
		print("pointed at: %s" % main._hover_text())
		await kit.shot(pointed)
	kit.click(at)
	await kit.frames(4)
	var there: Dictionary = main.room_layout._check_room()
	if there.is_empty() or not there.as_is or there.low != room.low or there.high != room.high:
		return kit.fail("room change shots: the click opens %s, not %s to %s" % [there, room.low, room.high])
	print("clicked: %s" % main.message.text)
	if not clicked.is_empty():
		await kit.shot(clicked)
	return true
