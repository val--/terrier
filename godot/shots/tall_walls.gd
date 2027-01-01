extends "res://shots/room_stairs.gd"
## Shots 112 (`--tall-walls-only`, in no other run): the fort of fort.gd dug on the seed-42 world and a room 2 high beside it; the Dig tool on the upper block
## of its wall (112a) and on the lower one (112b), a drag over both levels (112c) and what it orders (112d), a block of it cancelled; dug (112e). Then the
## fort's corridor, one block wide, from the four turns of the camera (112f) and, by the keys that turn it, from the four sides (112g). Fails unless each block pointed at is the one taken, every order is dug, and a way pulled off the wall stays on the level it began on.

const FOUND_STEP := Vector2(12.0, 6.0)


func _shape_it() -> bool:
	while main.room_layout._room_height > 2:
		kit.key(KEY_PAGEDOWN)
		await kit.frames(3)
	return true


func _dig_it() -> bool:
	var room: Dictionary = main.room_layout._check_room()
	kit.key(KEY_ENTER)
	await kit.frames(4)
	await kit.park_mouse()
	if not await kit.step_until(func(): return main.sim.designated_blocks().is_empty(), Fort.DIG_LIMIT):
		return kit.fail("tall wall shots: the room is not dug")
	main.set_tool(main.tool_index("dig"))
	kit.settle_effects()
	main.rig.follow = null
	main.rig.position = Vector3(room.low + room.high) / 2.0
	main.rig.set_zoom(10.0)
	await kit.frames(30)
	var foot := Vector3i(room.low.x + 2, room.low.y, room.low.z - 1)
	var lower := _on_wall(foot)
	var upper := _on_wall(foot + Vector3i(1, 1, 0))
	if lower == Vector2.ZERO or upper == Vector2.ZERO:
		return kit.fail("tall wall shots: a block of the wall cannot be pointed at (%s, %s)" % [lower, upper])
	kit.hover(upper)
	await kit.frames(4)
	await kit.shot("112a_upper")
	kit.hover(lower)
	await kit.frames(4)
	await kit.shot("112b_lower")
	_button(lower, true)
	await kit.frames(3)
	kit.hover(upper)
	await kit.frames(4)
	await kit.shot("112c_drag")
	_button(upper, false)
	await kit.frames(4)
	var ordered: Array = main.sim.designated_blocks()
	await kit.shot("112d_ordered")
	if ordered.size() != 4 or foot not in ordered or foot + Vector3i(1, 1, 0) not in ordered:
		return kit.fail("tall wall shots: a drag over 2 by 2 blocks ordered %s" % [ordered])
	main.set_tool(main.tool_index("cancel"))
	_button(upper, true)
	await kit.frames(3)
	_button(upper, false)
	await kit.frames(4)
	if main.sim.designated_blocks().size() != 3:
		return kit.fail("tall wall shots: a click cancelled %d orders, not 1" % (4 - main.sim.designated_blocks().size()))
	kit.hover(Vector2(24, 20))  # game time stands still: park_mouse would wait for ever
	await kit.frames(4)
	if not await kit.step_until(func(): return main.sim.designated_blocks().is_empty(), Fort.DIG_LIMIT):
		return kit.fail("tall wall shots: the wall is not dug")
	kit.settle_effects()
	await kit.shot("112e_dug")
	if not await _out_of_it(foot + Vector3i(2, 0, 0)):
		return false
	Engine.time_scale = 1.0  # the camera turns in game time
	main.rig.position = Vector3(23.0, LEVEL, 27.5)
	main.sim.set_view_level(LEVEL)
	main._on_level_changed()
	var seen: Array[float] = []
	for turn in 4:
		await kit.real_seconds(0.8)
		seen.append(snappedf(wrapf(main.camera.global_rotation.y, 0.0, TAU), 0.1))
		await kit.shot("112f%d_corridor" % (turn + 1))
		main.rig.rotate_step(1)
	for turn in 4:
		if seen.count(seen[turn]) > 1:
			return kit.fail("tall wall shots: the camera did not turn round the corridor (%s)" % [seen])
	return await _round()


## A way out of the room from the upper block over `foot`, pulled off the wall: it is all on that block's level, which the view goes to;
## from there the block under it is ordered too, and the view comes back down (112h, 112i).
func _out_of_it(foot: Vector3i) -> bool:
	main.set_tool(main.tool_index("dig"))
	var upper := foot + Vector3i.UP
	var from := _on_wall(upper)
	var to: Vector2 = main.camera.unproject_position(Vector3(upper) + Vector3(0.5, 1.0, -2.5))
	if from == Vector2.ZERO:
		return kit.fail("tall wall shots: the block %s cannot be pointed at" % upper)
	kit.hover(from)
	await kit.frames(3)
	_button(from, true)
	await kit.frames(3)
	kit.hover(to)
	await kit.frames(4)
	await kit.shot("112h_out")
	_button(to, false)
	await kit.frames(4)
	var ordered: Array = main.sim.designated_blocks()
	var off := ordered.filter(func(b: Vector3i): return b.y != upper.y or b.x != upper.x)
	if ordered.size() != 4 or not off.is_empty() or main.sim.view_level() != upper.y:
		return kit.fail("tall wall shots: a way pulled off the wall at %s ordered %s, level %d shown" % [upper, ordered, main.sim.view_level()])
	main._move_rim(5.0)  # game time stands still: the cut would not glide there
	await kit.frames(4)
	await kit.shot("112i_on_its_level")
	var low := _on_wall(foot)
	if low == Vector2.ZERO:
		return kit.fail("tall wall shots: from the level over, the foot of the wall cannot be pointed at")
	kit.click(low)
	await kit.frames(4)
	if foot not in main.sim.designated_blocks() or main.sim.view_level() != foot.y:
		return kit.fail("tall wall shots: from the level over, the foot of the wall is not ordered (level %d shown)" % main.sim.view_level())
	await kit.frames(4)
	for marker in main.get_node("Markers").get_children():
		var at: Vector3i = marker.get_meta("block", Vector3i.ZERO)
		if marker.visible and at.y == upper.y and at.z < upper.z:
			return kit.fail("tall wall shots: the order at %s shows on the level under it" % at)
	return true


## The keys: round one way and back by eighths, at the same angle over the ground; from above by quarters.
func _round() -> bool:
	main.rig.set_angle(main.rig.PITCH)
	for key in [KEY_E, KEY_Q]:
		var stops := {}
		for i in 8:
			if not await kit.turn_key(key):
				return false
			var turned: Vector3 = main.rig.rotation_degrees
			stops[posmod(roundi(turned.y), 360)] = true
			if absf(turned.x - main.rig.PITCH) > 0.1:
				return kit.fail("tall wall shots: the keys that turn the camera tilt it (%s)" % turned)
			if key == KEY_E and i % 2 == 0:
				await kit.shot("112g%d_side" % (i / 2 + 1))
		if stops.size() != 8:
			return kit.fail("tall wall shots: the keys go round by %s" % [stops.keys()])
	if not await kit.turn_key(KEY_E):
		return false
	main.rig.set_angle(-90.0)
	if not await kit.turn_key(KEY_E):
		return false
	if posmod(roundi(main.rig.rotation_degrees.y), 90) != 0:
		return kit.fail("tall wall shots: from above the grid is askew (%s)" % main.rig.rotation_degrees)
	return true


## Where on the screen the block `at` of a tall room's wall is pointed at; ZERO: nowhere.
func _on_wall(at: Vector3i) -> Vector2:
	var middle: Vector2 = main.camera.unproject_position(Vector3(at) + Vector3(0.5, 0.5, 1.0))
	for y in range(-4, 5):
		for x in range(-4, 5):
			var there := middle + Vector2(x, y) * FOUND_STEP
			var pointed: Dictionary = main.pick_at(there)
			if pointed.get("wall", false) and pointed.block == at:
				return there
	return Vector2.ZERO
