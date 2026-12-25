extends RefCounted
## Shots 01 to 05, the 3D view: initial, rotated, a click on a cliff-side rock giving no order (the
## whole world shown, not cut at a level: a hint says so), the dig ordered on the map instead (kit.order_on_map),
## the block dug, and an order refused.

const ShotKit := preload("res://shots/kit.gd")

var kit: ShotKit
var main: Node3D


func _init(shot_kit: ShotKit) -> void:
	kit = shot_kit
	main = kit.main


func run() -> bool:
	kit.spawn_level = main.sim.dwarf_cell(0).y  # the ground level around the dwarf's spawn
	await kit.seconds(1.0)
	await kit.shot("01_initial")
	print("shots: dwarf is the %s, %d primitives in the initial view" % [
		"model" if main.dwarf.has_model() else "placeholder",
		Performance.get_monitor(Performance.RENDER_TOTAL_PRIMITIVES_IN_FRAME)])

	main.rig.rotate_step(1)
	await kit.seconds(0.8)
	await kit.shot("02_rotated")

	print("shots: %d fps under this renderer" % Engine.get_frames_per_second())
	main.rig.rotate_step(-1)  # back to the view facing the cliff
	await kit.seconds(0.8)
	# A cliff-side rock (side face, away from the world edge) close to the dwarf.
	var dwarf_at: Vector3 = main.sim.dwarf_position(0)
	var size: Vector3i = main.sim.world_size()
	var target := kit.find_block(
		func(h): return h.kind == "Rock" and h.dig_error.is_empty() and not h.waits and h.normal.y == 0 \
			and h.block.x > 0 and h.block.z > 0 and h.block.x < size.x - 1 and h.block.z < size.z - 1,
		func(h): return dwarf_at.distance_to(Vector3(h.block)))
	if target.is_empty():
		return kit.fail("no diggable rock on screen")
	var block: Vector3i = target.block
	var face_centre := Vector3(block) + Vector3.ONE * 0.5 + Vector3(target.normal) * 0.5
	main.rig.position = face_centre
	main.rig.set_zoom(16.0)
	await kit.seconds(0.3)
	var pos: Vector2 = main.camera.unproject_position(face_centre)
	var before: Dictionary = kit.pick_3d(pos)
	print("shots: dig target %s, block under click %s (%s)" % [block, before.get("block"), before.get("kind")])
	if before.get("block") != block:
		return kit.fail("click position does not pick the target")
	kit.hover(pos)
	kit.click(pos)
	await kit.seconds(0.3)
	print("shots: a click in 3D: %s, hover %s, highlight %s" % [main.message.text, main.hover.hit,
		main.highlight.visible])
	if not main.sim.designated_blocks().is_empty() or main.hover.hit or main.highlight.visible \
			or not "level cut" in main.message.text:
		return kit.fail("a click on the whole world in 3D gave an order, or hovered, or gave no hint")
	if (await kit.order_on_map(block)).is_empty():
		return false
	if not block in main.sim.designated_blocks():
		return kit.fail("the map click did not order the dig (message: %s)" % main.message.text)
	await kit.park_mouse()
	await kit.shot("03_dig_ordered")

	var start := Time.get_ticks_msec()
	var start_tick: int = main.sim.tick_count()
	while not main.sim.designated_blocks().is_empty():
		if Time.get_ticks_msec() - start > 60000:
			return kit.fail("dig not completed after 60 s")
		await kit.node.get_tree().process_frame
	print("shots: dig completed %.1f s after the click, %d sim ticks" % [(Time.get_ticks_msec() - start) / 1000.0, main.sim.tick_count() - start_tick])
	await kit.park_mouse()
	var after: Dictionary = kit.pick_3d(pos)
	print("shots: block under the same screen point now %s (%s)" % [after.get("block"), after.get("kind")])
	if after.get("block") == block:
		return kit.fail("dug block still there")
	if main.hover.hit:
		return kit.fail("the parked cursor still highlights a block")
	await kit.shot("04_dug")

	main.rig.set_zoom(22.0)
	await kit.seconds(0.3)
	var centre := kit.node.get_viewport().get_visible_rect().size / 2.0
	var refused := kit.find_block(
		func(h): return not h.dig_error.is_empty() and h.dig_error != "bedrock cannot be dug",
		func(h): return centre.distance_to(h.screen))
	if refused.is_empty():
		return kit.fail("no refusable block on screen")
	print("shots: ordering %s, expected refusal: %s" % [refused.block, refused.dig_error])
	var said: String = await kit.order_on_map(refused.block)
	if not said.begins_with("Can't"):
		return kit.fail("the refused order was not refused (%s)" % said)
	await kit.shot("05_refused")
	return true
