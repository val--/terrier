extends "res://shots/rooms.gd"
## Shots 104 (`--room-orders-only`, in no other run): on the seed-42 world as it starts, a room laid out in the rock where nobody can get:
## it takes a way in (104a), ordered it has its tag (104b, on the map 104c, from the surface 104d); a dwarf at it (104e), the tag clicked
## (104f), a side pulled out and the change ordered with the section's button (104g), dug (104h); one more, cancelled with its button. Fails
## unless the tag says how it gets on, the click opens its room as ordered, and the room is dug as changed.

const FLOOR_LEVEL := 2
const CORNER := Vector2i(20, 28)
const SIDES := Vector2i(5, 4)
const NEAR := ["", Vector2(22.5, 30.0), 11.0]


func run() -> bool:
	if main.sim.seed != 42:
		return kit.fail("room orders shots: made for seed 42, not %d" % main.sim.seed)
	Engine.time_scale = 1.0
	main.set_caverns(false)
	main.sim.set_dwarf_count(3)  # a new game
	main.sim.set_free_time(false)
	main.add_dwarf_views()
	main._refresh_markers()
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
	if not await kit.step_until(func(): return _work().get("text", "").begins_with("Being dug") and _work().left < work.left - 6, 900.0):
		return kit.fail("room orders shots: nobody digs it: %s" % _work())
	await kit.frames(3)
	main.room_tags.refresh()
	await _film(NEAR, "104e_being_dug")
	Engine.time_scale = 1.0  # a click waits in game time
	var tag: Control = main.room_tags.tag_of(work.id)
	if tag == null or not tag.visible:
		return kit.fail("room orders shots: no tag over it")
	kit.click(tag.get_global_rect().get_center())
	await kit.frames(4)
	var opened: Dictionary = main._check_room()
	await kit.shot("104f_opened")
	if opened.is_empty() or opened.low != room.low or opened.high != room.high or not opened.as_is or opened.ordered != work.id:
		return kit.fail("room orders shots: the tag opens %s" % opened)
	Engine.time_scale = 1.0
	main._pull_room(room.low, room.high + Vector3i(1, 0, 0))
	await kit.frames(3)
	print("changed: %s" % main._check_room().verdict)
	await _press_button("order")
	await kit.park_mouse()
	var changed := _work()
	if changed.is_empty() or changed.high != room.high + Vector3i(1, 0, 0) or main.sim.rooms_ordered().size() != 1:
		return kit.fail("room orders shots: not changed: %s" % changed)
	await kit.shot("104g_changed")
	if not await kit.step_until(func(): return _work().is_empty(), Fort.DIG_LIMIT):
		return kit.fail("room orders shots: %d orders left" % _work().left)
	kit.settle_effects()
	main._refresh_markers()
	main.sim.set_view_level(FLOOR_LEVEL)
	main._on_level_changed()
	await _film(NEAR, "104h_dug")
	Engine.time_scale = 1.0
	var other := await _lay(CORNER + Vector2i(-7, 0), Vector2i(3, 3))
	await _press_button("order")
	work = _work()
	if other.is_empty() or work.is_empty():
		return kit.fail("room orders shots: the other is not ordered: %s" % main.message.text)
	main.open_ordered_room(work)
	await kit.frames(3)
	await _press_button("cancel")
	if not _work().is_empty() or not main._room.is_empty():
		return kit.fail("room orders shots: not cancelled")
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


## A room's floor dragged from `corner` on, on FLOOR_LEVEL, three levels high.
func _lay(corner: Vector2i, sides: Vector2i) -> Dictionary:
	main.sim.set_view_level(FLOOR_LEVEL)
	main._on_level_changed()
	main._room_height = 3
	_look(NEAR)
	await kit.frames(4)
	var from := Vector3i(corner.x, FLOOR_LEVEL, corner.y)
	var to := from + Vector3i(sides.x - 1, 0, sides.y - 1)
	kit.hover(_on_screen(from))
	await kit.frames(2)
	main.start_drag(_on_screen(from))
	kit.hover(_on_screen(to))
	await kit.frames(2)
	main.end_drag(_on_screen(to))
	await kit.frames(3)
	return main._check_room()
