extends "res://shots/room_stairs.gd"
## Shots 106 (`--room-move-only`, in no other run): a room laid out holds the game paused (106a), Space leaves it so; dragged in the 3D view (106b), its
## ladder dragged to another wall (106c), the whole of it moved and lowered in the section (106d), then dragged on the map (106e); a click
## orders nothing, Enter orders it and the game goes on. Paused by the player before, it stays so. Fails unless each does.


func run() -> bool:
	if main.sim.seed != 42:
		return kit.fail("room move shots: made for seed 42, not %d" % main.sim.seed)
	Engine.time_scale = 1.0
	main.set_caverns(false)
	main.sim.set_dwarf_count(3)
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
	_look(["", Vector2(36.0, 29.0), 18.0])
	await kit.frames(3)
	var tick: int = main.sim.tick_count()
	kit.key(KEY_SPACE)
	await kit.frames(20)
	await kit.shot("106a_paused")
	if not kit.GameSpeed.paused() or not main.pause_mark.visible or main.sim.tick_count() != tick:
		return kit.fail("room move shots: the game goes on while a room is laid out")
	var room: Dictionary = main.room_layout._check_room()
	var middle := Vector3i(room.low.x + 1, room.high.y, room.low.z + 1)
	await _drag(_top(middle), _top(middle + Vector3i(2, 0, 1)))
	await kit.shot("106b_dragged")
	if not _is_at(room.low + Vector3i(2, 0, 1), "dragged"):
		return false
	room = main.room_layout._check_room()
	print("room: %s" % main.message.text)
	if room.access != "ladder":
		return kit.fail("room move shots: no ladder: %s" % room.text)
	var top: Vector3i = room.way[-1]
	var wall: Vector3i = room.wall
	await _drag(_top(top), _top(Vector3i(room.low.x - 1, top.y, room.low.z + 1)))
	await kit.shot("106c_ladder_dragged")
	room = main.room_layout._check_room()
	if room.wall == wall or room.foot.x != room.low.x - 1:
		return kit.fail("room move shots: the ladder at %s, wall %s (was %s)" % [room.foot, room.wall, wall])
	var kept: Vector3i = room.foot - room.low
	var s: Control = main.section
	await _drag(s._face.global_position + s._box().get_center(), s._face.global_position + s._box().get_center() + Vector2(-1.0, 1.0) * s._cell)
	await kit.shot("106d_in_the_section")
	if not _is_at(room.low + Vector3i.DOWN - s._right, "moved in the section"):
		return false
	room = main.room_layout._check_room()
	if main.sim.view_level() != room.low.y or room.ok and room.foot - room.low != kept:
		return kit.fail("room move shots: level %d, ladder %s" % [main.sim.view_level(), room.foot])
	main.room_layout._put_room(room.low + Vector3i.UP)
	var floor_low: Vector3i = main.room_layout._check_room().low
	main.set_view_2d(true)  # drops it
	main.room_layout._room = {"from": floor_low, "to": floor_low + Vector3i(room.high.x - room.low.x, 0, room.high.z - room.low.z)}
	await kit.frames(4)
	var at: Vector2 = kit.cell_on_screen(floor_low + Vector3i(1, 0, 1))
	await _drag(at, kit.cell_on_screen(floor_low + Vector3i(2, 0, 1)))
	await kit.shot("106e_on_the_map")
	if not _is_at(floor_low + Vector3i(1, 0, 0), "dragged on the map"):
		return false
	kit.click(kit.cell_on_screen(floor_low + Vector3i(2, 0, 1)))
	await kit.frames(4)
	if main.room_layout._room.is_empty() or not main.sim.designated_blocks().is_empty():
		return kit.fail("room move shots: a click ordered it")
	kit.key(KEY_ENTER)
	await kit.frames(6)
	if not main.room_layout._room.is_empty() or main.sim.designated_blocks().is_empty() or kit.GameSpeed.paused() or main.pause_mark.visible:
		return kit.fail("room move shots: Enter orders nothing, or the game stays paused: %s" % main.message.text)
	if not await kit.press_pause(true):
		return false
	main.room_layout._room = {"from": floor_low, "to": floor_low + Vector3i(3, 0, 3)}
	await kit.frames(3)
	kit.key(KEY_ESCAPE)
	await kit.frames(4)
	if not main.room_layout._room.is_empty() or not kit.GameSpeed.paused():
		return kit.fail("room move shots: paused by the player, it goes on once the room is dropped")
	return await kit.press_pause(false)


func _is_at(low: Vector3i, what: String) -> bool:
	var room: Dictionary = main.room_layout._check_room()
	print("%s: %s" % [what, room.low])
	return true if room.low == low else kit.fail("room move shots: %s to %s, not %s" % [what, room.low, low])


## The middle of a block's top, in the 3D view.
func _top(block: Vector3i) -> Vector2:
	return main.camera.unproject_position(Vector3(block) + Vector3(0.5, 1.0, 0.5))


func _drag(from: Vector2, to: Vector2) -> void:
	kit.hover(from)
	await kit.frames(3)
	_button(from, true)
	await kit.frames(2)
	for part: float in [0.4, 0.8, 1.0]:
		kit.hover(from.lerp(to, part))
		await kit.frames(3)
	_button(to, false)
	await kit.frames(3)
