extends "res://shots/room_move.gd"
## Shots 107 (`--room-ways-only`, in no other run): the way in a room was given dragged to other walls (107_*); ways out added to a room in its section: a ladder dragged from its button into a wall (107a), stairs by a
## click (107b), the ladder slid along (107c) and pulled down (107d), the room's own ladder pulled up (107e), all of it in 3D (107f); one taken off
## with its cross; ordered and dug (107g). Fails unless each is where it was put, as high as it was pulled, and made.


func run() -> bool:
	if main.sim.seed != 42:
		return kit.fail("room ways shots: made for seed 42, not %d" % main.sim.seed)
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
	main.room_layout._put_room(Vector3i(20, 2, 28))  # near where the dwarves are
	_look(["", Vector2(24.0, 27.0), 16.0])
	await kit.frames(3)
	var s: Control = main.section
	var face: Vector2 = s._face.global_position
	var room: Dictionary = main.room_layout._check_room()
	# The way in it was given, low as the player leaves it: from one wall to the others, in 3D and in the section.
	main.room_layout._set_room_height(2)
	await kit.frames(3)
	room = main.room_layout._check_room()
	print("way in: %s from %s" % [room.entry_kind, room.entry[0]])
	var top: Vector3i = room.entry[-1]
	var there := Vector3i(room.low.x + 1, top.y, room.low.z - 1)
	await _drag(_top(top), _top(there))
	await kit.shot("107_way_in_dragged")
	room = main.room_layout._check_room()
	print("way in: %s from %s" % [room.entry_kind, room.entry[0]])
	there.y = room.low.y  # a slope is over it: the nearest place there is
	if (room.entry[0] - there).length() > 3.0 or room.entry[0].z > room.high.z:
		return kit.fail("room ways shots: the way in from %s, not near %s" % [room.entry[0], there])
	await _drag_foot(room.entry[0], s._floor_cell(s._along(room.high) + 1, 1))
	await kit.shot("107_way_in_slid")
	room = main.room_layout._check_room()
	print("way in: %s from %s" % [room.entry_kind, room.entry[0]])
	if room.entry[0].x != room.high.x + 1:
		return kit.fail("room ways shots: the way in slid to %s" % room.entry[0])
	main.room_layout._set_room_height(3)
	await kit.frames(3)
	room = main.room_layout._check_room()
	var into: Vector2 = face + s.foot_point(s._floor_cell(s._along(room.low) + 1, s._deep()))
	await _drag(face + s._buttons().add_ladder.get_center(), into)
	await kit.shot("107a_ladder_added")
	if not _ways(1):
		return false
	kit.click(face + s._buttons().add_stairs.get_center())
	await kit.frames(4)
	await kit.shot("107b_stairs_added")
	if not _ways(2):
		return false
	# Put clear of each other in the section, none in front of another.
	var feet: Array = main.room_layout._check_room().more.map(func(way): return s._along(way.foot)) + [s._along(main.room_layout._check_room().foot)]
	feet.sort()
	if feet[1] - feet[0] < 2 or feet[2] - feet[1] < 2:
		return kit.fail("room ways shots: added over each other, at %s along the section" % [feet])
	var foot: Vector3i = main.room_layout._check_room().more[0].foot
	await _drag_foot(foot, foot + s._right)
	await kit.shot("107c_slid")
	if main.room_layout._check_room().more[0].foot != foot + s._right:
		return kit.fail("room ways shots: slid to %s from %s" % [main.room_layout._check_room().more[0].foot, foot])
	# Down over the floor into the front wall, and back.
	foot = main.room_layout._check_room().more[0].foot
	await _drag_foot(foot, s._floor_cell(s._along(foot), -1))
	await kit.shot("107c_in_front")
	if main.room_layout._check_room().more[0].foot != s._floor_cell(s._along(foot), -1):
		return kit.fail("room ways shots: dragged to the front, it is at %s" % main.room_layout._check_room().more[0].foot)
	await _drag_foot(main.room_layout._check_room().more[0].foot, foot)
	if main.room_layout._check_room().more[0].foot != foot:
		return kit.fail("room ways shots: dragged back, it is at %s, not %s" % [main.room_layout._check_room().more[0].foot, foot])
	var tall: int = main.room_layout._check_room().more[0].way.size()
	await _pull_top(0, 1)
	await kit.shot("107d_pulled_down")
	if main.room_layout._check_room().more[0].way.size() != tall - 1:
		return kit.fail("room ways shots: %d levels, not %d" % [main.room_layout._check_room().more[0].way.size(), tall - 1])
	var own: int = main.room_layout._check_room().way.size()
	await _pull_top(-1, -1)
	await kit.shot("107e_its_own_pulled_up")
	if main.room_layout._check_room().way.size() != own + 1:
		return kit.fail("room ways shots: its own ladder has %d levels, not %d" % [main.room_layout._check_room().way.size(), own + 1])
	kit.click(face + s._buttons().add_ladder.get_center())
	await kit.frames(4)
	if not _ways(3):
		return false
	kit.click(face + s._cross_of(2).get_center())
	await kit.frames(4)
	if not _ways(2):
		return false
	_look(["", Vector2(24.0, 27.0), 16.0])
	await kit.frames(3)
	await kit.shot("107f_in_3d")
	room = main.room_layout._check_room()
	print("room: %s | %s" % [main.message.text, room.verdict])
	Engine.time_scale = 1.0
	kit.key(KEY_ENTER)
	await kit.frames(6)
	if main.sim.designated_blocks().is_empty():
		return kit.fail("room ways shots: not ordered: %s" % main.message.text)
	await kit.park_mouse()
	if not await kit.step_until(func(): return main.sim.designated_blocks().is_empty(), Fort.DIG_LIMIT):
		return kit.fail("room ways shots: %d orders left: %s" % [main.sim.designated_blocks().size(), main.sim.rooms_ordered()])
	kit.settle_effects()
	main.markers._refresh_markers()
	await kit.frames(4)
	await kit.shot("107g_dug")
	return true


func _ways(count: int) -> bool:
	var room: Dictionary = main.room_layout._check_room()
	print("ways: %s | %s" % [room.more.map(func(w): return [w.foot, w.way.size(), w.rises.size()]), room.verdict])
	if room.more.size() != count or not room.ok:
		return kit.fail("room ways shots: %d ways out, not %d: %s" % [room.more.size(), count, room.verdict])
	return true


## Takes the way out whose foot is in the cell `from`, half a level up, and puts it in `to`.
func _drag_foot(from: Vector3i, to: Vector3i) -> void:
	var s: Control = main.section
	var at: Vector2 = s._face.global_position + s._spot(from).get_center()
	await _drag(at, at + s.foot_point(to) - s.foot_point(from))


func _pull_top(index: int, cells: float) -> void:
	var s: Control = main.section
	var top: Rect2 = s._top_of(index)
	var at: Vector2 = s._face.global_position + Vector2(top.get_center().x, top.position.y)
	await _drag(at, at + Vector2(0.0, cells * s._cell))
