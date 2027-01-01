extends "res://shots/room_change.gd"
## Shots 103 (`--fill-only`, in no other run): in a room dug in the fort of fort.gd, a pit dug by mistake; the fill tool over it
## (103a), dragged (103b), ordered (103c, on the map 103d), its floor laid again (103e); then blocks raised on the floor, dragged
## (103f, on the map 103g) and laid (103h). Fails unless each cell dragged over ends filled, and the drag begun on the floor leaves holes alone.


func _dig_it() -> bool:
	var room: Dictionary = main.room_layout._check_room()
	if not await _order_it(room, "a room"):
		return false
	_look(VIEW)
	var pit: Vector3i = room.low + Vector3i(2, -1, 1)
	var corner := pit + Vector3i(1, 0, 1)
	if not await _drag_over("dig_down", pit, corner):
		return false
	if not await _done("the pit"):
		return false
	if not await kit.pick_tool("fill"):
		return false
	kit.hover(_on_floor(pit))
	await kit.frames(4)
	print("over the pit: %s" % main._hover_text())
	if main.hover.order_block != pit or not main.hover.dig_error.is_empty():
		return kit.fail("fill shots: over the pit %s it fills %s: %s" % [pit, main.hover.order_block, main.hover.dig_error])
	await kit.shot("103a_over_a_pit")
	if not await _drag_over("fill", pit, corner, "103b_dragged"):
		return false
	if main.sim.designated_blocks().size() != 4:
		return kit.fail("fill shots: %d orders for a pit of 4 cells" % main.sim.designated_blocks().size())
	await _film(VIEW, "103c_ordered")
	await _on_the_map("103d_ordered_on_the_map")
	if not await _done("the floor"):
		return false
	await _film(VIEW, "103e_floor_laid")
	for x in [pit.x, corner.x]:
		for z in [pit.z, corner.z]:
			if main.sim.wall_finish(Vector3i(x, pit.y, z)) != "smooth":  # as stones are laid
				return kit.fail("fill shots: the floor is still open at %d, %d" % [x, z])
	var wall: Vector3i = room.low + Vector3i(0, 0, 0)
	var end: Vector3i = wall + Vector3i(2, 0, 0)
	if not await _drag_over("fill", wall, end, "103f_blocks_dragged"):
		return false
	await _on_the_map("103g_blocks_on_the_map")
	if not await _done("the blocks"):
		return false
	await _film(VIEW, "103h_blocks_laid")
	return true


## Where the cell of the level's floor shows, open or not.
func _on_floor(cell: Vector3i) -> Vector2:
	return main.camera.unproject_position(Vector3(cell.x + 0.5, LEVEL, cell.z + 0.5))


## Drags tool `id` from cell `from` to `to`.
func _drag_over(id: String, from: Vector3i, to: Vector3i, taken := "") -> bool:
	Engine.time_scale = 1.0
	if not await kit.pick_tool(id):
		return false
	from.y = LEVEL
	to.y = LEVEL
	kit.hover(_on_floor(from))
	await kit.frames(3)
	main.start_drag(_on_floor(from))
	kit.hover(_on_floor(to))
	await kit.frames(4)
	print("%s dragged: %s" % [id, main.message.text])
	if not taken.is_empty():
		await kit.shot(taken)
	main.end_drag(_on_floor(to))
	await kit.frames(3)
	print("%s let go: %s" % [id, main.message.text])
	if main.sim.designated_blocks().is_empty():
		return kit.fail("fill shots: the %s drag orders nothing: %s" % [id, main.message.text])
	await kit.park_mouse()
	return true


func _done(what: String) -> bool:
	if not await kit.step_until(func(): return main.sim.designated_blocks().is_empty(), Fort.DIG_LIMIT):
		return kit.fail("fill shots: %d orders left of %s" % [main.sim.designated_blocks().size(), what])
	kit.settle_effects()
	main.markers._refresh_markers()
	return true


func _on_the_map(taken: String) -> void:
	Engine.time_scale = 1.0
	main.set_view_2d(true)
	await kit.frames(6)
	await kit.shot(taken)
	main.set_view_2d(false)
	_look(VIEW)
	await kit.frames(3)
