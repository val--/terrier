extends "res://shots/smooth.gd"
## Shots 99 (`--rooms-only`, in no other run): the fort of fort.gd dug on the seed-42 world, then the room tool with the mouse
## and the keys: its floor dragged beside the south room (99a), made higher with PgUp (99b), as high as it goes
## (99c, refused when the ground over it is too thin), on the map (99d); clicked, dug at turns from its
## ladder down (99e, 99f), done (99g). Fails unless the level stays as the height changes, the section shows only
## while a room is laid out, Esc drops it, and the dwarves dig all of it and leave its ceiling.

const PLAN := Rect2i(29, 31, 5, 4)
const TALL := 4
const ROOM_VIEW := ["", Vector2(31.0, 32.0), 11.0]


func run() -> bool:
	if main.sim.seed != 42:
		return kit.fail("rooms shots: made for seed 42, not %d" % main.sim.seed)
	if not await _dig(3):
		return false
	if not await kit.step_until(func(): return main.sim.designated_blocks().is_empty(), Fort.DIG_LIMIT):
		return kit.fail("rooms shots: the fort is not dug")
	main.set_lamplight(true)
	main.minimap_on = true
	main._apply_view()
	main.sim.set_view_level(LEVEL)
	main._on_level_changed()
	await _film(ROOM_VIEW, "99_before")
	if not await kit.pick_tool("room"):
		return false
	if main.section.visible:
		return kit.fail("rooms shots: a section with no room laid out")
	if not await _lay_out():
		return false
	await kit.shot("99a_laid_out")
	print("room %s" % main.message.text)
	kit.key(KEY_ESCAPE)
	await kit.frames(4)
	if main.section.visible or not main.room_layout._room.is_empty():
		return kit.fail("rooms shots: Esc does not drop the room")
	if not await _lay_out():
		return false
	while main.room_layout._room_height < TALL:
		kit.key(KEY_PAGEUP)
		await kit.frames(3)
	await kit.shot("99b_higher")
	print("room %s" % main.message.text)
	if main.sim.view_level() != LEVEL or not main.room_layout._check_room().ok:
		return kit.fail("rooms shots: the height keys moved the level, or the room is refused: %s" % main.message.text)
	for i in 4:
		kit.key(KEY_PAGEUP)
		await kit.frames(3)
	await kit.shot("99c_highest")
	print("room %s" % main.message.text)
	while main.room_layout._room_height > TALL:
		kit.key(KEY_PAGEDOWN)
		await kit.frames(3)
	var room: Dictionary = main.room_layout._check_room()
	main.set_view_2d(true)
	if not main.room_layout._room.is_empty():
		return kit.fail("rooms shots: the room stays laid out from one view to the other")
	main.room_layout._room = {"from": room.low, "to": Vector3i(room.high.x, room.low.y, room.high.z)}
	kit.hover(kit.cell_on_screen(room.low))
	await kit.frames(4)
	await kit.shot("99d_map")
	main.set_view_2d(false)
	if not await _lay_out():
		return false
	Engine.time_scale = 1.0  # the click waits in game time
	kit.key(KEY_ENTER)
	await kit.frames(4)
	if main.sim.designated_blocks().is_empty() or main.section.visible:
		return kit.fail("rooms shots: Enter orders no room: %s" % main.message.text)
	await kit.park_mouse()
	var orders: int = main.sim.designated_blocks().size()
	for part in [["99e_dug_a_third", 0.67], ["99f_dug_two_thirds", 0.33], ["99g_done", 0.0]]:
		if not await kit.step_until(func(): return main.sim.designated_blocks().size() <= orders * part[1], Fort.DIG_LIMIT):
			return kit.fail("rooms shots: %d orders left" % main.sim.designated_blocks().size())
		if part[1] == 0.0:
			main.set_tool(main.tool_index("dig"))
			kit.settle_effects()
			main.markers._refresh_markers()
		await _film(ROOM_VIEW, part[0])
	if not await _show_tall(room.way[-1]):
		return false
	var again: Dictionary = main.sim.check_room(room.low, Vector3i(room.high.x, room.low.y, room.high.z), TALL, "", main.room_layout.ANYWHERE, -1, 0, [] as Array[Vector4i], main.room_layout.ANYWHERE)
	print("room again: %s" % again.text)
	if not again.as_is:
		return kit.fail("rooms shots: not all dug: %s" % again.text)
	return true


## The tall room from its floor: from the four turns of the camera, over low walls, on its next level, the pointer on the rock
## behind a wall, one climbing its ladder (`ladder`: its top).
func _show_tall(ladder: Vector3i) -> bool:
	var inside := Vector3(PLAN.position.x + 0.5, LEVEL + TALL - 0.6, PLAN.position.y + 0.5)
	if not main.world.is_in_tall_room(inside) or main.world.is_in_tall_room(inside + Vector3.UP):
		return kit.fail("rooms shots: the room does not show whole from its floor")
	for k in 4:
		main.rig._turned += 2
		main.rig.set_angle(main.rig.angle)
		await _film(ROOM_VIEW, "99h%d_turned" % (k + 1))
	main.world.set_low_walls(true)
	await _film(ROOM_VIEW, "99i_low_walls")
	main.world.set_low_walls(false)
	main.sim.set_view_level(LEVEL + 1)
	main._on_level_changed()
	await _film(ROOM_VIEW, "99j_next_level")
	if not main.world.is_in_tall_room(inside):
		return kit.fail("rooms shots: the room does not show whole from its middle")
	if main.world.fade_at(Vector3(inside.x, LEVEL, inside.z)) != Color.WHITE:
		return kit.fail("rooms shots: the room's floor is darker from its middle")
	main.sim.set_view_level(LEVEL)
	main._on_level_changed()
	# The pointer on the rock a raised wall stands before.
	_look(ROOM_VIEW)
	kit.hover(_on_screen(Vector3i(PLAN.position.x + 2, LEVEL, PLAN.position.y - 1)))
	await _film(ROOM_VIEW, "99k_pointed_at")
	kit.hover(Vector2(24, 20))
	# One goes up the ladder for a dig beside its top.
	var refused: String = main.sim.order_dig(ladder + Vector3i(0, 0, 1))
	if not refused.is_empty():
		return kit.fail("rooms shots: the dig up the ladder refused: %s" % refused)
	main._orders_changed()
	var up := func(d): return d.real_y > LEVEL + 1.4
	if not await kit.step_until(func(): return main.dwarves.any(up), 300.0):
		return kit.fail("rooms shots: nobody climbs the ladder")
	await _film(ROOM_VIEW, "99l_climbing")
	if not main.dwarves.filter(up).all(func(d): return d.visible):
		return kit.fail("rooms shots: who climbs the ladder is not shown")
	return true


## The room's floor dragged with the mouse, from corner to corner.
func _lay_out() -> bool:
	_look(ROOM_VIEW)
	await kit.frames(4)
	var from := Vector3i(PLAN.position.x, LEVEL, PLAN.position.y)
	var to := Vector3i(PLAN.end.x - 1, LEVEL, PLAN.end.y - 1)
	kit.hover(_on_screen(from))
	await kit.frames(2)
	main.start_drag(_on_screen(from))
	kit.hover(_on_screen(to))
	await kit.frames(2)
	main.end_drag(_on_screen(to))
	await kit.frames(3)
	if main.room_layout._room.is_empty() or not main.section.visible:
		return kit.fail("rooms shots: no room laid out: %s" % main.message.text)
	if main.room_layout._room.from != from or main.room_layout._room.to != to:
		return kit.fail("rooms shots: laid out from %s to %s, not %s to %s" % [main.room_layout._room.from, main.room_layout._room.to, from, to])
	return true


## The middle of a wall's top, on the level cut.
func _on_screen(block: Vector3i) -> Vector2:
	return main.camera.unproject_position(Vector3(block.x + 0.5, main.world.cut_height(), block.z + 0.5))
