extends RefCounted
## Shots 24 to 26: the hover highlight and the dig marker on a ramp, and a burst of a hit on it.

const ShotKit := preload("res://shots/kit.gd")

var kit: ShotKit
var main: Node3D


func _init(shot_kit: ShotKit) -> void:
	kit = shot_kit
	main = kit.main


## A ramp near the dwarf (rock if one is close, for more hits), from two of the four views: the
## cursor on the middle of its slope must highlight that ramp with the wedge (24); a click orders
## the dig, whose marker is the same wedge (25, cursor away). Then a burst close up on its second
## hit (or its only one): cracks, flash and dust on the slope (26). False after failing.
func run() -> bool:
	main.camera.near = 0.1
	main.rig.set_zoom(12.0)
	main.rig.position = main.dwarf.position
	await kit.park_mouse()
	var dwarf_at: Vector3 = main.dwarf.position
	var target := kit.find_block(
		func(h): return h.ramp != Vector3i.ZERO and h.dig_error.is_empty(),
		func(h): return dwarf_at.distance_to(Vector3(h.block)) + (0.0 if h.kind == "Rock" else 6.0))
	if target.is_empty():
		return kit.fail("ramp marker shots: no diggable ramp in view")
	var block: Vector3i = target.block
	var slope := Vector3(block) + Vector3(0.5, 0.5, 0.5)  # the middle of the slope
	main.rig.position = slope
	main.rig.set_zoom(8.0)
	print("shots: ramp marker shots on %s %s rising %s" % [target.kind, block, target.ramp])
	var views := 0
	for turn in 4:
		await kit.seconds(0.5)
		var pos: Vector2 = main.camera.unproject_position(slope)
		if main.pick_at(pos).get("block") == block:
			kit.hover(pos)
			await kit.seconds(0.3)
			var wedge: bool = main.highlight.mesh is ArrayMesh  # main._wedge
			print("shots: yaw %.0f, the cursor on the slope highlights %s with the %s" % [
				main.rig._yaw, main.hover.get("block"), "wedge" if wedge else "box"])
			if main.hover.get("block") != block or not wedge or not main.highlight.visible:
				return kit.fail("ramp marker shots: hovering the slope does not highlight the ramp with the wedge")
			await kit.shot("24_ramp_hover_r%d" % views)
			if views == 0:
				kit.click(pos)
				await kit.node.get_tree().process_frame
				if not main.sim.designated_blocks().has(block):
					return kit.fail("ramp marker shots: the click did not order the dig")
				Engine.time_scale = 0.1  # the marker must still be there in the second view
			await kit.park_mouse()
			await kit.shot("25_ramp_marker_r%d" % views)
			views += 1
			if views == 2:
				break
		main.rig.rotate_step(1)
	if views < 2:
		return kit.fail("ramp marker shots: %s in sight from %d views only" % [block, views])
	Engine.time_scale = 1.0
	var start := Time.get_ticks_msec()
	while kit.last_hit.get("target") != block:
		if Time.get_ticks_msec() - start > 60000:
			return kit.fail("ramp marker shots: no hit on %s" % block)
		await kit.node.get_tree().process_frame
	print("shots: first hit on the ramp struck face %s (%d hits needed)" % [kit.last_hit.face, kit.last_hit.hits_needed])
	if kit.last_hit.hits_needed >= 2:
		Engine.time_scale = ShotKit.BURST_SLOW
		main.camera.size = 4.0
		if not await kit.burst("26_ramp_hit_close", block, 2, 0.1, 27, 640):
			return false
	return await kit.wait_orders_done()
