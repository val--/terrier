extends "res://shots/room_stairs.gd"
## Shots 113 (`--stairs-only`, in no other run): the fort of fort.gd dug on the seed-42 world, then the stairs tool with the mouse and the keys: on the
## grass (113a), placed (113b), down four levels (113c), turned (113d), their end pulled in the section (113e), too far (113f), as far as they can
## go (113g), on the map (113h); ordered (113i), dug (113j); up from a wall of the fort (113k), dug (113l). Fails unless each key and pull does what it says,
## and what is dug is walked.

## A flat place on the grass is looked for from there.
const AT := Vector2i(34, 33)


func run() -> bool:
	if main.sim.seed != 42:
		return kit.fail("stairs shots: made for seed 42, not %d" % main.sim.seed)
	if not await _dig(3):
		return false
	if not await kit.step_until(func(): return main.sim.designated_blocks().is_empty(), Fort.DIG_LIMIT):
		return kit.fail("stairs shots: the fort is not dug")
	main.set_lamplight(true)
	main.minimap_on = true
	main._apply_view()
	Engine.time_scale = 1.0
	return await _down() and await _up()


## The view on `at`, at the level `level`, `size` metres tall.
func _see(at: Vector3, level: int, size := 14.0) -> void:
	main.rig.follow = null
	main.sim.set_view_level(level)
	main._on_level_changed()
	main.rig._glide_y = NAN
	main.rig.position = at
	main.rig.set_zoom(size)


func _keys(key: Key, times := 1) -> Dictionary:
	for i in times:
		kit.key(key)
		await kit.frames(3)
	return main.room_layout._check_room()


func _click_on(at: Vector2) -> void:
	kit.hover(at)
	await kit.frames(3)
	_button(at, true)
	await kit.frames(2)
	_button(at, false)
	await kit.frames(3)


## The section's end of the stairs pulled so many levels.
func _pull_end(by: int, shot: String) -> void:
	var s: Control = main.section
	var at: Vector2 = s._face.global_position + Vector2(s._box().get_center().x, s._arrival_line())
	kit.hover(at)
	await kit.frames(3)
	if s._over != "arrival":
		push_error("over %s, not the end" % s._over)
	_button(at, true)
	await kit.frames(2)
	kit.hover(at + Vector2(0.0, -by * s._cell))
	await kit.frames(3)
	await kit.shot(shot)
	_button(at + Vector2(0.0, -by * s._cell), false)
	await kit.frames(3)


## A cell on flat grass, clear round it, with rock to go down in; its level is 0 when there is none.
func _flat() -> Vector3i:
	for i in 2500:
		var c := AT + Vector2i(i % 50 - 25, i / 50 - 25)
		var cell := Vector3i(c.x, main.sim.surface_level(c.x + 0.5, c.y + 0.5), c.y)
		var even := range(16).all(func(k):
			var b := cell + Vector3i(k % 4 - 1, -1, k / 4 - 1)
			return main.sim.surface_level(b.x + 0.5, b.z + 0.5) == cell.y and main.sim.ramp_at(b) == Vector3i.ZERO)
		if even and main.sim.check_stairs(cell, -4, 0, -1).tone == "good" and main.sim.check_stairs(cell, 1, 0, -1).tall == 0:
			return cell
	return Vector3i.ZERO


func _down() -> bool:
	var cell := _flat()
	var top := cell.y
	if top == 0:
		return kit.fail("stairs shots: no flat place near %s" % AT)
	_see(Vector3(cell), top)
	if not await kit.pick_tool("stairs"):
		return false
	var at: Vector2 = main.camera.unproject_position(Vector3(cell) + Vector3(0.5, 0.0, 0.5))
	kit.hover(at)
	await kit.frames(4)
	await kit.shot("113a_pointed_at")
	await _click_on(at)
	var stairs: Dictionary = main.room_layout._check_room()
	await kit.shot("113b_placed")
	var orders: int = main.sim.designated_blocks().size()
	_button(Vector2(300, 700), true)
	await kit.frames(2)
	_button(Vector2(420, 640), false)
	await kit.frames(2)
	if main.room_layout._room.is_empty() or main.sim.designated_blocks().size() != orders:
		return kit.fail("a drag beside the stairs ordered them")
	kit.key(KEY_SPACE)
	await kit.frames(2)
	if not main.GameSpeed.paused():
		return kit.fail("Space set the game going while the stairs are laid out")
	print("stairs: %s" % main.message.text)
	if stairs.get("levels") != -1 or stairs.start != cell or not stairs.ok or not main.stairs_tag.visible:
		return kit.fail("stairs shots: placed at %s: %s" % [cell, stairs.get("text")])
	stairs = await _keys(KEY_PAGEUP)
	if stairs.levels != 1:
		return kit.fail("stairs shots: over one level down, %d" % stairs.levels)
	stairs = await _keys(KEY_PAGEDOWN, 4)
	await kit.shot("113c_down_four")
	print("stairs: %s" % main.message.text)
	if stairs.levels != -4 or not stairs.ok or main.sim.view_level() != top or stairs.arrival.y != top - 4:
		return kit.fail("stairs shots: PgDn: %s" % stairs.text)
	# A click on another cell takes them there as they are, and orders nothing; another brings them back.
	for to: Vector3i in [cell + Vector3i(2, 0, 2), cell]:
		await _click_on(main.camera.unproject_position(Vector3(to) + Vector3(0.5, 0.0, 0.5)))
		stairs = main.room_layout._check_room()
		if stairs.get("start") != to or stairs.levels != -4 or main.sim.designated_blocks().size() != orders:
			return kit.fail("stairs shots: a click on %s: %s from %s, %d orders" % [to, stairs.get("text"), stairs.get("start"), main.sim.designated_blocks().size()])
	var was: Vector3i = stairs.low
	stairs = await _keys(KEY_R)
	await kit.shot("113d_turned")
	if stairs.low == was or stairs.levels != -4:
		return kit.fail("stairs shots: R leaves them at %s" % was)
	await _pull_end(1, "113e_end_pulled")
	stairs = main.room_layout._check_room()
	if stairs.levels != -3:
		return kit.fail("stairs shots: their end pulled up a level: %s" % stairs.text)
	stairs = await _keys(KEY_PAGEDOWN, top)
	await kit.shot("113f_too_far")
	print("stairs: %s" % main.message.text)
	if stairs.ok or stairs.levels != -top or stairs.tall < 2:
		return kit.fail("stairs shots: under the world: %s" % stairs.text)
	var most: int = stairs.tall
	stairs = await _keys(KEY_ENTER)
	await kit.shot("113g_as_far_as_can_be")
	if not stairs.ok or stairs.levels != -most:
		return kit.fail("stairs shots: Enter, too far: %s" % stairs.text)
	await _keys(KEY_ESCAPE)
	if not main.room_layout._room.is_empty() or main.section.visible or main.stairs_tag.visible:
		return kit.fail("stairs shots: Esc leaves them")
	main.set_view_2d(true)
	main.map_camera.position = (Vector2(cell.x, cell.z) + Vector2(0.5, 0.5)) * main.slice.cell_size()
	await kit.frames(4)
	await _click_on(kit.cell_on_screen(cell))
	stairs = await _keys(KEY_PAGEDOWN, 2)
	await kit.shot("113h_map")
	if stairs.get("levels") != -3:
		return kit.fail("stairs shots: on the map: %s" % stairs.get("text"))
	await _keys(KEY_ESCAPE)
	main.set_view_2d(false)
	_see(Vector3(cell), top)
	await kit.frames(3)
	await _click_on(at)
	stairs = await _keys(KEY_PAGEDOWN, 3)
	return await _order_it(at, stairs, "113i_ordered", "113j_dug")


## The stairs laid out are ordered by Enter, not by a click at `at`, and dug: someone can get to their end.
func _order_it(at: Vector2, stairs: Dictionary, ordered: String, dug: String) -> bool:
	await _click_on(at)
	var still: Dictionary = main.room_layout._check_room()
	if not main.sim.designated_blocks().is_empty() or still.get("start") != stairs.start or still.levels != stairs.levels:
		return kit.fail("stairs shots: a click on them orders or changes them: %s" % still.get("text"))
	await _keys(KEY_ENTER)
	if main.sim.designated_blocks().is_empty() or main.section.visible:
		return kit.fail("stairs shots: Enter orders nothing: %s" % main.message.text)
	print("stairs: %s" % main.journal.last())
	await kit.frames(20)
	await kit.shot(ordered)
	# Opened, then a click beside them: they stay as ordered, others are laid out there.
	for room: Dictionary in main.sim.rooms_ordered().slice(0, 1):
		main.room_layout.open_ordered_room(room)
		var orders: int = main.sim.designated_blocks().size()
		var box := Rect2(room.low.x, room.low.z, room.high.x - room.low.x + 1, room.high.z - room.low.z + 1).grow(1.0)
		var beside: Vector2 = at
		for far in [Vector2(150, 0), Vector2(-150, 0), Vector2(0, 150), Vector2(-250, 60)]:
			kit.hover(at + far)
			await kit.frames(3)
			if main.hover.get("hit", false) and main.get_viewport().gui_get_hovered_control() == null and main.sim.ordered_room_at(main.hover.block) < 0 \
					and not box.has_point(Vector2(main.hover.block.x + 0.5, main.hover.block.z + 0.5)):
				beside = at + far
				break
		await _click_on(beside)
		if beside == at or main.room_layout._room.has("id") or not main.room_layout._room.has("levels") or main.sim.designated_blocks().size() != orders:
			return kit.fail("stairs shots: a click beside stairs ordered lays out %s, %d orders of %d" % [main.room_layout._room, main.sim.designated_blocks().size(), orders])
		await _keys(KEY_ESCAPE)
	# A room behind the camera has no place on the screen: the tag of another is still placed.
	var rooms: Array = main.room_tags.rooms
	var where: Callable = main.room_tags.on_screen
	var other: Dictionary = rooms[0].duplicate()
	other.id = 100000
	var asked := [0]
	main.room_tags.rooms = [rooms[0], other]
	main.room_tags.on_screen = func(_at: Vector3) -> Vector2:
		asked[0] += 1
		return Vector2.INF if asked[0] == 1 else Vector2(500.0, 400.0)
	main.room_tags.follow(0.0, true, [])
	var placed: bool = not main.room_tags.tag_of(rooms[0].id).visible and main.room_tags.tag_of(other.id).visible
	main.room_tags.on_screen = where
	main.room_tags.refresh()
	if not placed:
		return kit.fail("the tag of a room behind the camera is not left out")
	await kit.park_mouse()
	if not await kit.step_until(func(): return main.sim.designated_blocks().is_empty(), Fort.DIG_LIMIT):
		return kit.fail("stairs shots: %d orders left" % main.sim.designated_blocks().size())
	Engine.time_scale = 1.0
	main.set_tool(main.tool_index("dig"))
	kit.settle_effects()
	main.markers._refresh_markers()
	kit.hover(Vector2(24, 20))
	await kit.frames(10)
	await kit.shot(dug)
	var end: Vector3i = stairs.arrival
	print("stairs: dug to %s" % end)
	return true


## Up from the south wall of the fort's large room.
func _up() -> bool:
	var wall := Vector3i(27, LEVEL, 30)
	_see(Vector3(wall), LEVEL, 11.0)
	main.world.low_walls()
	if not await kit.pick_tool("stairs"):
		return false
	await kit.frames(3)
	var at: Vector2 = main.camera.unproject_position(Vector3(wall) + Vector3(0.5, 1.0, 0.5))
	await _click_on(at)
	var stairs: Dictionary = main.room_layout._check_room()
	if stairs.get("start") != wall or stairs.levels != 1:
		return kit.fail("stairs shots: from the wall %s: %s" % [wall, stairs.get("text")])
	stairs = await _keys(KEY_PAGEUP)
	await kit.shot("113k_up_from_a_wall")
	print("stairs: %s" % main.message.text)
	if not stairs.ok or stairs.levels != 2 or stairs.arrival.y != LEVEL + 2:
		return kit.fail("stairs shots: up two levels: %s" % stairs.text)
	return await _order_it(at, stairs, "113l_up_ordered", "113m_up_dug")
