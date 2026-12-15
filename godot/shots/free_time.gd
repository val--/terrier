extends RefCounted
## Shots 30a, 30b and 30, free time, last of the run: a new game on the same seed with 3 dwarves
## and free time on (the run turns it off for the scenarios of work before it), at a faster clock.
## First two 3D close-ups of a chat: face to face, seen from the side of the pair (30a), and side
## by side, seen from where both look (30b); each fails unless both dwarf models have turned to
## the way the sim has them look. Then the 2D map on the dwarves' level while two of them chat,
## the journal telling it and the cursor on one of them, so the level line says who he chats with
## (30). Fails if no chat starts, or the journal or the hover line do not say so.

const ShotKit := preload("res://shots/kit.gd")
const FAST := 4.0
## Game seconds of free time before looking for a chat.
const SETTLE := 20.0
## A chat close-up: the view's height (m), and how far (degrees) it turns from straight across
## the pair (face to face) or straight at their faces (side by side), so both read in depth.
const CLOSE_UP := 3.0
const OFF_AXIS := {"face": 0.0, "side": 30.0}
## How close (radians) a dwarf model must have turned to the sim's look before a close-up.
const TURNED := 0.15

var kit: ShotKit
var main: Node3D


func _init(shot_kit: ShotKit) -> void:
	kit = shot_kit
	main = kit.main


func run() -> bool:
	main.sim.set_dwarf_count(3)
	main.sim.set_free_time(true)
	main.add_dwarf_views()
	main._refresh_markers()
	main.set_view_2d(false)
	if main.world.level_mode():
		main.set_level_cut(false)
	await kit.park_mouse()
	var start_tick: int = main.sim.tick_count()
	if not await _chat_close_up("face", "30a_chat_face_to_face"):
		return false
	if not await _chat_close_up("side", "30b_chat_side_by_side"):
		return false
	main.camera.near = 0.1
	main.rig.set_zoom(main.rig.ZOOM_DEFAULT)
	main.rig.rotate_step(0)  # back to the isometric yaw

	main.set_view_2d(true)
	Engine.time_scale = FAST
	var start := Time.get_ticks_msec()
	var pair := []
	while pair.is_empty():
		if Time.get_ticks_msec() - start > 120000:
			Engine.time_scale = 1.0
			return kit.fail("free time shots: no chat after 120 s")
		await kit.node.get_tree().process_frame
		if main.sim.tick_count() - start_tick < SETTLE * 10:
			continue
		for i in main.sim.dwarf_count():
			var j: int = main.sim.dwarf_chat_partner(i)
			if j >= 0:
				pair = [i, j]
				break
	Engine.time_scale = 1.0
	if not main.journal.visible or not main.journal.label.text.contains(" are chatting"):
		return kit.fail("free time shots: the journal tells no chat (%s)" % main.journal.label.text)
	var cell: Vector3i = main.sim.dwarf_cell(pair[0])
	var other: Vector3i = main.sim.dwarf_cell(pair[1])
	if main.sim.view_level() != cell.y:
		main.sim.set_view_level(cell.y)
	var cs: float = main.slice.cell_size()
	main.map_camera.position = (Vector2(cell.x, cell.z) + Vector2(other.x, other.z) + Vector2.ONE) * cs / 2.0
	main.map_camera.set_zoom_level(4.0)
	await kit.seconds(0.2)
	var local := (Vector2(cell.x, cell.z) + Vector2(0.5, 0.5)) * cs
	kit.hover(main.slice.get_global_transform_with_canvas() * local)
	await kit.seconds(0.3)
	if not main.level_label.text.contains("chatting with"):
		return kit.fail("free time shots: the hover does not say the dwarf chats (%s)" % main.level_label.text)
	await kit.shot("30_map_free_time_chat")
	print("shots: free time, dwarves %d and %d chat at tick %d; journal: %s; hover: %s" % [
		pair[0], pair[1], main.sim.tick_count(), main.journal.label.text.replace("\n", " | "),
		main.level_label.text.replace("\n", " | ")])
	return true


## Runs the game fast until two dwarves chat in `pose` ("face": face to face, "side": side by
## side), then films them close up in 3D as `name`, once both models have turned to their look.
## Tries the next such chat when this one ends first.
func _chat_close_up(pose: String, name: String) -> bool:
	var start := Time.get_ticks_msec()
	while Time.get_ticks_msec() - start < 120000:
		Engine.time_scale = FAST
		var pair := _chatting_pair(pose)
		if pair.is_empty():
			await kit.node.get_tree().process_frame
			continue
		Engine.time_scale = 1.0
		var a: Node3D = main.dwarves[pair[0]]
		var b: Node3D = main.dwarves[pair[1]]
		var along := Vector3(b.position.x - a.position.x, 0.0, b.position.z - a.position.z).normalized()
		var look: Vector3 = main.sim.dwarf_facing(pair[0])
		# The camera sits on the rig's +Z: across the pair face to face, where they look side by side.
		var from := Vector3(along.z, 0.0, -along.x) if pose == "face" else look
		if pose == "face" and from.dot(Vector3(sin(main.rig.rotation.y), 0.0, cos(main.rig.rotation.y))) < 0.0:
			from = -from
		main.rig._set_yaw(rad_to_deg(atan2(from.x, from.z)) + OFF_AXIS[pose])
		# Clip everything more than 1.5 m in front of the pair, so terrain does not hide them.
		main.camera.near = main.rig.DISTANCE - 1.5
		var end := Time.get_ticks_msec() + 1000
		while Time.get_ticks_msec() < end:
			main.camera.size = CLOSE_UP
			main.rig.position = (a.position + b.position) / 2.0 + Vector3(0, 0.6, 0)
			await kit.node.get_tree().process_frame
		if main.sim.dwarf_chat_partner(pair[0]) != pair[1]:
			continue  # the chat ended while the camera moved: the next one
		var turns := []
		for i in pair:
			var f: Vector3 = main.sim.dwarf_facing(i)
			var off := absf(angle_difference(main.dwarves[i].rotation.y, atan2(f.x, f.z)))
			turns.append("dwarf %d looks (%.0f, %.0f), model off by %.2f rad" % [i, f.x, f.z, off])
			if off > TURNED:
				return kit.fail("free time shots: dwarf %d has not turned to his chat look" % i)
		await kit.shot(name)
		print("shots: %s chat, dwarves %d and %d at %s and %s: %s" % [pose, pair[0], pair[1],
			main.sim.dwarf_cell(pair[0]), main.sim.dwarf_cell(pair[1]), "; ".join(turns)])
		return true
	Engine.time_scale = 1.0
	return kit.fail("free time shots: no %s chat to film after 120 s" % pose)


## Two dwarves chatting in `pose`, read from the way the sim has them look: opposite face to
## face, the same side by side. Empty when there are none.
func _chatting_pair(pose: String) -> Array:
	for i in main.sim.dwarf_count():
		var j: int = main.sim.dwarf_chat_partner(i)
		if j < 0:
			continue
		var d: float = main.sim.dwarf_facing(i).dot(main.sim.dwarf_facing(j))
		if (pose == "face" and d < -0.9) or (pose == "side" and d > 0.9):
			return [i, j]
	return []
