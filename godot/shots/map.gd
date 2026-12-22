extends RefCounted
## Shots 06 to 11, the 2D map: Tab to the map on the dwarf's level, a level through the mountain,
## level keys by position (AZERTY), a dig ordered from the map, the block dug, a refusal, and Tab
## back to 3D with the dug block gone there too.

const ShotKit := preload("res://shots/kit.gd")

var kit: ShotKit
var main: Node3D


func _init(shot_kit: ShotKit) -> void:
	kit = shot_kit
	main = kit.main


func run() -> bool:
	var size: Vector3i = main.sim.world_size()
	var tick_before: int = main.sim.tick_count()
	kit.key(KEY_TAB)
	await kit.seconds(0.3)
	if not main.view_2d:
		return kit.fail("Tab did not switch to the 2D map")
	if main.sim.tick_count() <= tick_before:
		return kit.fail("the sim stopped ticking on the map")
	var cs: float = main.slice.cell_size()
	var ground := kit.spawn_level
	if main.sim.view_level() != ground:
		return kit.fail("the map does not open on the dwarf's starting level")
	main.map_camera.position = Vector2(size.x, size.z) * cs / 2.0
	main.map_camera.set_zoom_level(1.7)
	await kit.park_mouse()
	await kit.shot("06_map_ground")

	# The dwarves' level and the one above it, on the same spot: the raised strip they stand on
	# must read as raised from their level, and the dwarves as below the viewed level from above.
	var home: Vector3i = main.sim.dwarf_cell(0)
	main.map_camera.position = Vector2(home.x + 0.5, home.z + 0.5) * cs
	main.map_camera.set_zoom_level(4.0)
	await kit.seconds(0.3)
	await kit.shot("06b_map_dwarves_level")
	kit.key(KEY_PAGEUP)
	await kit.seconds(0.3)
	await kit.shot("06c_map_dwarves_seen_from_above")
	kit.key(KEY_PAGEDOWN)
	await kit.seconds(0.3)
	main.map_camera.position = Vector2(size.x, size.z) * cs / 2.0
	main.map_camera.set_zoom_level(1.7)

	for i in 5:
		kit.key(KEY_PAGEUP)
	await kit.seconds(0.3)
	if main.sim.view_level() != ground + 5:
		return kit.fail("PgUp did not raise the level")
	await kit.shot("07_map_mountain")

	for i in 5:
		kit.key(KEY_PAGEDOWN)
	await kit.seconds(0.2)
	if main.sim.view_level() != ground:
		return kit.fail("PgDn did not lower the level")
	# AZERTY: the key labelled A sits where QWERTY has Q, the one labelled Q where it has A.
	# Keys act by position, so each press does exactly one thing.
	var cam_at: Vector2 = main.map_camera.position
	await kit.hold_key(KEY_A, KEY_Q)
	if main.sim.view_level() != ground - 1 or main.map_camera.position != cam_at:
		return kit.fail("key labelled A at the Q position must only lower the level")
	await kit.hold_key(KEY_Q, KEY_A)
	if main.sim.view_level() != ground - 1 or main.map_camera.position.x >= cam_at.x:
		return kit.fail("key labelled Q at the A position must only pan left")
	kit.key(KEY_PAGEUP)
	await kit.seconds(0.1)
	if main.sim.view_level() != ground:
		return kit.fail("PgUp did not raise the level back")
	# A wall on the dwarf's level, a few cells away, that can be dug now (not one whose order would
	# wait for a way in).
	var dwarf_cell: Vector3i = main.sim.dwarf_cell(0)
	var target := {}
	var best := INF
	for z in size.z:
		for x in size.x:
			var hit: Dictionary = main.slice.pick((Vector2(x, z) + Vector2(0.5, 0.5)) * cs)
			var d := Vector2(x - dwarf_cell.x, z - dwarf_cell.z).length()
			if hit.hit and hit.depth == 0 and hit.dig_error.is_empty() and not hit.waits \
					and d >= 3.0 and d < best:
				best = d
				target = hit
	if target.is_empty():
		return kit.fail("no diggable wall on the dwarf's level")
	var local := (Vector2(target.cell) + Vector2(0.5, 0.5)) * cs
	main.map_camera.position = (local + Vector2(dwarf_cell.x + 0.5, dwarf_cell.z + 0.5) * cs) / 2.0
	main.map_camera.set_zoom_level(5.0)
	await kit.seconds(0.3)
	var pos: Vector2 = main.slice.get_global_transform_with_canvas() * local
	var before: Dictionary = main.pick_at(pos)
	print("shots: map dig target %s (%s), cell under click %s" % [target.block, target.kind, before.get("cell")])
	if before.get("block") != target.block:
		return kit.fail("map click position does not pick the target")
	Input.warp_mouse(pos)
	kit.click(pos)
	await kit.seconds(0.6)
	if not target.block in main.sim.designated_blocks():
		return kit.fail("map click did not order the dig (message: %s)" % main.message.text)
	await kit.shot("08_map_dig_ordered")

	var start := Time.get_ticks_msec()
	while not main.sim.designated_blocks().is_empty():
		if Time.get_ticks_msec() - start > 60000:
			return kit.fail("map dig not completed after 60 s")
		await kit.node.get_tree().process_frame
	print("shots: map dig completed %.1f s after the click" % [(Time.get_ticks_msec() - start) / 1000.0])
	await kit.park_mouse()
	if main.hover.hit:
		return kit.fail("the parked cursor still highlights a cell")
	var after: Dictionary = main.pick_at(pos)
	print("shots: the cell now shows %s (%s), depth %d" % [after.get("block"), after.get("kind"), after.get("depth")])
	if after.get("block") == target.block or after.get("depth") != 1:
		return kit.fail("the dug cell does not show floor")
	await kit.shot("09_map_dug")

	main.map_camera.set_zoom_level(2.5)
	await kit.seconds(0.3)
	var centre := kit.node.get_viewport().get_visible_rect().size / 2.0
	var refused := {}
	best = INF
	for y in range(40, int(centre.y * 2.0) - 40, 10):
		for x in range(40, int(centre.x * 2.0) - 40, 10):
			var hit: Dictionary = main.pick_at(Vector2(x, y))
			var c := centre.distance_to(Vector2(x, y))
			if hit.hit and not hit.dig_error.is_empty() and hit.dig_error != "bedrock cannot be dug" and c < best:
				best = c
				refused = hit
				refused.screen = Vector2(x, y)
	if refused.is_empty():
		return kit.fail("no refusable cell on the map")
	Input.warp_mouse(refused.screen)
	kit.click(refused.screen)
	await kit.seconds(0.15)
	print("shots: map refusal for %s: %s" % [refused.block, main.message.text])
	if main.message.text != "Can't dig: " + refused.dig_error:
		return kit.fail("map refusal message mismatch")
	await kit.shot("10_map_refused")

	kit.key(KEY_TAB)
	await kit.park_mouse()
	main.rig.position = Vector3(target.block) + Vector3(0.5, 0.5, 0.5)
	main.rig.set_zoom(12.0)
	await kit.seconds(0.5)
	if main.view_2d:
		return kit.fail("Tab did not switch back to 3D")
	var seen3d: Dictionary = kit.pick_3d(main.camera.unproject_position(Vector3(target.block) + Vector3.ONE * 0.5))
	print("shots: back in 3D, the ray through the map-dug block now hits %s" % [seen3d.get("block")])
	if seen3d.get("block") == target.block:
		return kit.fail("map-dug block still there in 3D")
	await kit.shot("11_back_to_3d")
	return true
