extends RefCounted
## Shots 27a and 27b, follow mode: F turns it on with the view off to one side; while the dwarf
## walks to a dig a few blocks away the view must catch up and keep him near the centre (within
## 6 % of the view height, half a second apart). Then a pan key must turn it off.

const ShotKit := preload("res://shots/kit.gd")

var kit: ShotKit
var main: Node3D


func _init(shot_kit: ShotKit) -> void:
	kit = shot_kit
	main = kit.main


func run() -> bool:
	main.camera.near = 0.1
	main.rig.set_zoom(main.rig.ZOOM_DEFAULT)
	main.rig.position = main.dwarf.position
	await kit.park_mouse()
	var dwarf_at: Vector3 = main.dwarf.position
	var target := kit.find_block(func(h): return h.dig_error.is_empty() and not h.waits,
		func(h): return absf(dwarf_at.distance_to(Vector3(h.block) + Vector3.ONE * 0.5) - 7.0))
	if target.is_empty():
		return kit.fail("follow shots: no diggable block near the dwarf")
	main.rig.position += Vector3(5, 0, -5)  # off to one side: the view has to move
	kit.key(KEY_F)
	await kit.seconds(0.1)
	if main.rig.follow != main.dwarf:
		return kit.fail("follow shots: F did not turn follow on")
	var error: String = main.sim.order_dig(target.block)
	if not error.is_empty():
		return kit.fail("follow shots: dig refused: " + error)
	main.markers._refresh_markers()
	await kit.seconds(1.5)
	var size := kit.node.get_viewport().get_visible_rect().size
	for name in ["27a_follow", "27b_follow"]:
		var at: Vector2 = main.camera.unproject_position(main.dwarf.position + main.rig.FOLLOW_OFFSET)
		var off := at.distance_to(size / 2.0)
		print("shots: follow, dwarf %s, %.0f px from the centre" % [main.sim.dwarf_activity(0), off])
		if off > 0.06 * size.y:
			return kit.fail("follow shots: the view does not keep the dwarf centred")
		await kit.shot(name)
		await kit.seconds(0.5)
	await kit.hold_key(KEY_D, KEY_D)
	if main.rig.follow != null:
		return kit.fail("follow shots: panning did not stop following")
	return await kit.wait_orders_done()
