extends "res://shots/room_move.gd"
## Shots 118 (`--room-out-only`, in no other run): where a room's ways out come out. The fort of fort.gd dug on the seed-42 world, a room laid out
## under it, its stairs coming up into the fort's hall: the view goes there with O (118a), the way out is dragged along with the mouse (118b), O brings
## the view back (118c); the room is moved under the meadow, its way out seen (118d), dragged round to another wall (118e), a ladder added, seen in its turn with
## the section's button (118f), and dropped, the view back where it was. Fails unless the view is at each place, on its level, and the section
## says what is there.

const HALL := Rect2i(25, 24, 6, 6)


func run() -> bool:
	if main.sim.seed != 42:
		return kit.fail("room out shots: made for seed 42, not %d" % main.sim.seed)
	if not await _dig(3):
		return false
	if not await kit.step_until(func(): return main.sim.designated_blocks().is_empty(), Fort.DIG_LIMIT):
		return kit.fail("room out shots: the fort is not dug")
	main.set_lamplight(true)
	main.minimap_on = true
	main._apply_view()
	main.sim.set_view_level(1)
	main._on_level_changed()
	if not await kit.pick_tool("room"):
		return false
	Engine.time_scale = 1.0
	_look(["", Vector2(24.0, 27.0), 16.0])
	main.room_layout._room = {"from": Vector3i(17, 1, 24), "to": Vector3i(22, 1, 29)}
	main.room_layout._set_room_height(2)
	main.section.access_chosen.emit("stairs")
	main.room_layout._put_entry(Vector3i(23, 1, 26))
	return await _into_the_hall() and await _on_the_meadow()


func _into_the_hall() -> bool:
	await kit.frames(3)
	if not await _see(0, "in the room on level %s" % main.sim.level_name(4)):
		return false
	await kit.shot("118a_into_the_hall")
	var at: Vector3i = _out().at
	if not HALL.has_point(Vector2i(at.x, at.z)):
		return kit.fail("room out shots: out at %s, not in the hall" % at)
	await _pull_out(at, at + Vector3i(0, 0, 2))
	await kit.shot("118b_along_the_hall")
	if _out().at != at + Vector3i(0, 0, 2) or main.room_layout._check_room().entry[0] != Vector3i(23, 1, at.z + 2):
		return kit.fail("room out shots: pulled from %s to %s" % [at, _out().at])
	return await _back("118c_back", 1)


func _on_the_meadow() -> bool:
	main.room_layout._put_room(Vector3i(14, 2, 34))
	main.room_layout._room_entry = main.room_layout.ANYWHERE
	main.room_layout._room_at = main.room_layout.ANYWHERE
	main._update_hover(Vector2.ZERO)
	await kit.frames(3)
	if not await _see(0, "outside"):
		return false
	await kit.shot("118d_on_the_meadow")
	var at: Vector3i = _out().at
	var room: Dictionary = main.room_layout._check_room()
	var wall: Vector2i = main.room_layout._out_of(Vector2i(room.entry[0].x, room.entry[0].z), room)
	var middle: Vector3i = (room.low + room.high) / 2
	var to := Vector3i(middle.x, at.y, room.low.z - 3) if wall.y == 0 else Vector3i(room.high.x + 3, at.y, middle.z)
	await _pull_out(at, to)
	await kit.shot("118e_another_wall")
	room = main.room_layout._check_room()
	if main.room_layout._out_of(Vector2i(room.entry[0].x, room.entry[0].z), room) == wall or not _out().leads:
		return kit.fail("room out shots: pulled to %s, it is %s, from %s" % [to, _out(), room.entry[0]])
	main.room_layout._add_way(false, Vector3i.DOWN)
	await kit.frames(3)
	if main.room_layout._check_room().outlets.size() != 2:
		return kit.fail("room out shots: %s with a ladder more" % [main.room_layout._check_room().outlets])
	kit.click(main.section._face.global_position + main.section._buttons().see.get_center())
	await _settle()
	if not _seen_at(1, "outside"):
		return false
	await kit.shot("118f_the_ladder")
	kit.key(KEY_ESCAPE)
	await _settle()
	if main.room_layout._seen >= 0 or not main.room_layout._room.is_empty() or main.sim.view_level() != 2:
		return kit.fail("room out shots: dropped, the view is on level %d" % main.sim.view_level())
	return true


func _out() -> Dictionary:
	return main.room_layout._check_room().outlets[main.room_layout._seen]


func _settle() -> void:
	await kit.frames(3)
	await kit.real_seconds(1.2)


## O: the view goes to the way out `index`.
func _see(index: int, place: String) -> bool:
	kit.key(KEY_O)
	await _settle()
	return _seen_at(index, place)


func _seen_at(index: int, place: String) -> bool:
	var outlets: Array = main.room_layout._check_room().outlets
	print("ways out: %s, the view at %d, level %d" % [outlets, main.room_layout._seen, main.sim.view_level()])
	if main.room_layout._seen != index:
		return kit.fail("room out shots: the view is at %d, not %d" % [main.room_layout._seen, index])
	var at: Vector3i = _out().at
	var off := Vector2(main.rig.position.x - at.x - 0.5, main.rig.position.z - at.z - 0.5).length()
	if main.sim.view_level() != at.y or off > 0.2:
		return kit.fail("room out shots: the view %.1f from %s, on level %d" % [off, at, main.sim.view_level()])
	if not _out().place.contains(place) or not _out().leads:
		return kit.fail("room out shots: %s, not %s" % [_out().place, place])
	return true


func _back(shot: String, level: int) -> bool:
	kit.key(KEY_O)
	await _settle()
	await kit.shot(shot)
	if main.room_layout._seen >= 0 or main.sim.view_level() != level:
		return kit.fail("room out shots: back on level %d, not %d" % [main.sim.view_level(), level])
	return true


## The way out at `at` taken with the mouse, and let go over the cell `to`.
func _pull_out(at: Vector3i, to: Vector3i) -> void:
	var middle := Vector3(0.5, 0.0, 0.5)
	await _drag(main.camera.unproject_position(Vector3(at) + middle), main.camera.unproject_position(Vector3(to) + middle))
	await _settle()
