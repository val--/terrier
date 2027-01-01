extends "res://shots/rooms.gd"
## Shots 104 (`--room-orders-only`, in no other run): on the seed-42 world as it starts, a room laid out in the rock where nobody can get:
## it takes a way in (104a), ordered it has its tag (104b, on the map 104c, from the surface 104d); a dwarf at it (104e), the tag clicked
## (104f), a side pulled out and the change ordered with the section's button (104g), dug (104h); one more, cancelled with its button; one laid out from the grass up (104i), brought down with its button (104j), and dropped with it. Fails
## unless the tag says how it gets on, the click opens its room as ordered, and the room is dug as changed.

const FLOOR_LEVEL := 2
const CORNER := Vector2i(20, 28)
const SIDES := Vector2i(5, 4)
const NEAR := ["", Vector2(22.5, 30.0), 11.0]
const BOTH := ["", Vector2(20.0, 30.0), 16.0]


func run() -> bool:
	if main.sim.seed != 42:
		return kit.fail("room orders shots: made for seed 42, not %d" % main.sim.seed)
	Engine.time_scale = 1.0
	main.set_caverns(false)
	main.sim.set_dwarf_count(3)  # a new game
	main.sim.set_free_time(false)
	main.add_dwarf_views()
	main.markers._refresh_markers()
	main.rig.follow = null
	main.set_level_cut(true)
	main.minimap_on = true
	main._apply_view()
	if not await kit.pick_tool("room"):
		return false
	var room := await _lay(CORNER, SIDES)
	print("laid out: %s | %s" % [main.message.text, room.get("verdict", "")])
	await kit.shot("104a_laid_out")
	if room.is_empty() or not room.ok or room.entry.is_empty() or room.tone != "good":
		return kit.fail("room orders shots: no way in: %s" % main.message.text)
	await _press_button("order")
	var work := _work()
	if work.is_empty():
		return kit.fail("room orders shots: nothing ordered: %s" % main.message.text)
	await kit.park_mouse()
	await kit.frames(3)
	print("ordered: %s" % work)
	await kit.shot("104b_ordered")
	main.set_view_2d(true)
	await kit.frames(6)
	await kit.shot("104c_on_the_map")
	main.set_view_2d(false)
	main.sim.set_view_level(main.sim.dwarf_cell(0).y)
	main._on_level_changed()
	await _film(NEAR, "104d_from_the_surface")
	if main.room_view._room_outlines.get_child_count() > 0:
		return kit.fail("room orders shots: from the surface, the room is drawn over the grass")
	kit.hover(main.room_tags.tag_of(main.room_tags.rooms[0].id).get_global_rect().get_center())
	await kit.frames(4)
	await kit.shot("104d_its_tag_pointed_at")
	if main.room_view._room_outlines.get_child_count() == 0:
		return kit.fail("room orders shots: from the surface, its tag pointed at does not show its place")
	var place: Node3D = main.room_view._room_outlines.get_child(-1)
	if not main.room_tags.line_of(main.room_tags.rooms[0]).ends_with("below") or place.scale.y > 0.1:
		return kit.fail("room orders shots: from the surface, the room does not tell it is lower")
	await kit.park_mouse()
	if not await kit.step_until(func(): return _work().get("text", "").begins_with("Being dug") and _work().left < work.left - 6, 900.0):
		return kit.fail("room orders shots: nobody digs it: %s" % _work())
	await kit.frames(3)
	main.room_tags.refresh()
	await _film(NEAR, "104e_being_dug")
	if not await kit.marks_agree("room orders shots, being dug") or not await _tag_off_the_ruler():
		return false
	for i in main.sim.dwarf_count():
		var target: Array = main.sim.dwarf_target(i)
		var mark: Node3D = main._work_marks._marks[i]
		var on: bool = not target.is_empty() and target[0].y >= main.sim.view_level() - 1 and main.sim.dwarf_activity(i) == "digging"
		var over: bool = on and target[0].y > main.sim.view_level()  # on the floor under it, then
		if mark.visible != on or on and not mark.position.is_equal_approx(Vector3(target[0].x + 0.5, main.sim.view_level() + 0.025 if over else target[0].y + 0.5, target[0].z + 0.5)):
			return kit.fail("room orders shots: dwarf %d's block %s is marked at %s" % [i, target, mark.position if mark.visible else "none"])
	Engine.time_scale = 1.0  # a click waits in game time
	var tag: Control = main.room_tags.tag_of(work.id)
	if tag == null or not tag.visible:
		return kit.fail("room orders shots: no tag beside it")
	kit.click(tag.get_global_rect().get_center())
	await kit.frames(4)
	var opened: Dictionary = main.room_layout._check_room()
	await kit.shot("104f_opened")
	if opened.is_empty() or opened.low != room.low or opened.high != room.high or not opened.as_is or opened.ordered != work.id:
		return kit.fail("room orders shots: the tag opens %s" % opened)
	Engine.time_scale = 1.0
	if not await _asks_first(work.id):
		return false
	main.room_layout.open_ordered_room(_work())
	await kit.frames(3)
	main.room_layout._pull_room(room.low, room.high + Vector3i(1, 0, 0))
	await kit.frames(3)
	print("changed: %s" % main.room_layout._check_room().verdict)
	await _press_button("order")
	await kit.park_mouse()
	var changed := _work()
	if changed.is_empty() or changed.high != room.high + Vector3i(1, 0, 0) or main.sim.rooms_ordered().size() != 1:
		return kit.fail("room orders shots: not changed: %s" % changed)
	await kit.shot("104g_changed")
	if not await kit.step_until(func(): return _work().is_empty(), Fort.DIG_LIMIT):
		return kit.fail("room orders shots: %d orders left" % _work().left)
	kit.settle_effects()
	main.markers._refresh_markers()
	main.sim.set_view_level(FLOOR_LEVEL)
	main._on_level_changed()
	await _film(NEAR, "104h_dug")
	Engine.time_scale = 1.0
	var other := await _lay(CORNER + Vector2i(-7, 0), Vector2i(3, 3), FLOOR_LEVEL, BOTH)
	await _press_button("order")
	work = _work()
	if other.is_empty() or work.is_empty():
		return kit.fail("room orders shots: the other is not ordered: %s" % main.message.text)
	main.room_layout.open_ordered_room(work)
	await kit.frames(3)
	await _press_button("cancel")
	if main._ask_cancel.visible or not _work().is_empty() or not main.room_layout._room.is_empty():
		return kit.fail("room orders shots: one nobody has begun is not cancelled at once")
	return await _too_high()


## A room begun is not cancelled before the player says so: not by its button, nor by the cancel tool; the game waits meanwhile, and kept, it is
## all there.
func _asks_first(id: int) -> bool:
	var ask: ConfirmationDialog = main._ask_cancel
	var left: int = _work().left
	await _press_button("cancel")
	await kit.shot("104f_asks_first")
	print("asks: %s | %s | %s" % [ask.title, ask.dialog_text, ask.ok_button_text])
	if not ask.visible or _work().is_empty() or not main.GameSpeed.paused():
		return kit.fail("room orders shots: a room begun is cancelled with no question")
	ask.get_cancel_button().pressed.emit()
	await kit.frames(3)
	if ask.visible or _work().get("left", -1) != left:
		return kit.fail("room orders shots: kept, it is %s" % _work())
	kit.key(KEY_ESCAPE)
	await kit.frames(3)
	var tool: int = main.sim.tool()
	main.set_tool(main.tool_index("cancel"))
	var block := Vector3i(-1, -1, -1)
	for one: Vector3i in main.sim.designated_blocks():
		if main.sim.ordered_room_at(one) == id:
			block = one
	var level: int = main.sim.view_level()
	main.sim.set_view_level(block.y)
	main._cancel_sure(main.sim.cancel_stops(block, block), main._give_area.bind("cancel", block, block, block.y))
	await kit.frames(3)
	if not ask.visible or _work().get("left", -1) != left:
		return kit.fail("room orders shots: the cancel tool on %s asks nothing: %s" % [block, main.sim.cancel_stops(block, block)])
	ask.get_cancel_button().pressed.emit()
	await kit.frames(3)
	main.sim.set_view_level(level)
	main._on_level_changed()
	main.set_tool(tool)
	return true if _work().get("left", -1) <= left and not _work().is_empty() else kit.fail("room orders shots: kept, it is gone")


## In the planning view, the tag of the room being dug goes over none of the levels written down the pit, whichever way one looks.
func _tag_off_the_ruler() -> bool:
	var level: int = main.sim.view_level()
	var planned: bool = main.plan_rooms
	main.plan_rooms = true
	main._fit_planning()
	await kit.real_seconds(0.5)
	if not main.planning.on:
		return kit.fail("room orders shots: no planning view")
	var seen := 0
	for turn in 8:
		main.rig.orbit(Vector2(150.0, 0.0))
		await kit.real_seconds(0.3)
		var tag: Control = main.room_tags.tag_of(_work().id)
		if turn == 1:
			await kit.shot("104j_tag_in_planning")
		if not tag.visible:
			continue
		seen += 1
		for place: Rect2 in main.planning.ruler:
			if place.intersects(tag.get_global_rect()):
				return kit.fail("room orders shots: the tag %s is over a level of the pit, %s" % [tag.get_global_rect(), place])
	print("tag in planning: seen from %d sides of 8, %d levels written" % [seen, main.planning.ruler.size()])
	if seen < 6 or main.planning.ruler.is_empty():
		return kit.fail("room orders shots: the tag shows from %d sides of 8" % seen)
	main.plan_rooms = planned
	main._fit_planning()
	main.sim.set_view_level(level)
	main._on_level_changed()
	await kit.frames(3)
	return true


## A room laid out at the grass's level, all sky but its floor.
func _too_high() -> bool:
	Engine.time_scale = 1.0
	var level: int = main.sim.surface_level(CORNER.x - 6.0, CORNER.y + 1.0)
	var room := await _lay(CORNER + Vector2i(-7, 0), Vector2i(4, 4), level)
	print("too high: %s | %s" % [main.message.text, room.get("verdict", "")])
	await kit.shot("104i_too_high")
	if room.is_empty() or room.ok or room.down < 1 or not room.verdict.begins_with("Too high: go down"):
		return kit.fail("room orders shots: not told as too high: %s" % room)
	var from := Time.get_ticks_usec()
	main.sim.check_room(room.low, Vector3i(room.high.x, room.low.y, room.high.z), 3, "", main.room_layout.ANYWHERE, -1, 0, [] as Array[Vector4i], main.room_layout.ANYWHERE)
	print("too high: asked in %d usec" % (Time.get_ticks_usec() - from))
	await _press_button("order")
	var lower: Dictionary = main.room_layout._check_room()
	print("brought down: %s" % lower.get("verdict", ""))
	await kit.shot("104j_brought_down")
	if lower.is_empty() or not lower.ok or lower.low.y != room.low.y - room.down or main.sim.view_level() != lower.low.y:
		return kit.fail("room orders shots: not brought down: %s" % lower)
	await _press_button("drop")
	if not main.room_layout._room.is_empty() or not _work().is_empty():
		return kit.fail("room orders shots: not dropped")
	return true


## The first room ordered; empty: none.
func _work() -> Dictionary:
	var rooms: Array = main.sim.rooms_ordered()
	return {} if rooms.is_empty() else rooms[0]


## A click on the section's button `name`.
func _press_button(name: String) -> void:
	var s: Control = main.section
	kit.click(s._face.get_global_transform() * (s._buttons()[name] as Rect2).get_center())
	await kit.frames(4)


## A room's floor dragged from `corner` on, on `level`, three levels high.
func _lay(corner: Vector2i, sides: Vector2i, level := FLOOR_LEVEL, view := NEAR) -> Dictionary:
	main.sim.set_view_level(level)
	main._on_level_changed()
	main.room_layout._room_height = 3
	_look(view)
	await kit.frames(4)
	var from := Vector3i(corner.x, level, corner.y)
	var to := from + Vector3i(sides.x - 1, 0, sides.y - 1)
	kit.hover(_on_screen(from))
	await kit.frames(2)
	main.start_drag(_on_screen(from))
	kit.hover(_on_screen(to))
	await kit.frames(2)
	main.end_drag(_on_screen(to))
	await kit.frames(3)
	return main.room_layout._check_room()
