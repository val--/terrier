extends RefCounted
## The hidden underground for review (`--unknown-shots=<dir>`, which runs this scenario alone,
## on the untouched seed-42 world), at the play zoom (the dwarf about 80 px tall): the surface at
## game start, whole world (c); a trench one block deep is dug by a cavern that lies three levels
## under the meadow (seed 42: its top at y = 3 under (13..15, 27..29)); the level cut at y = 3,
## across the cavern, before it is found (a, plain rock); then a ramp down is ordered into the
## trench's floor, over the cavern: its first swing finds the cavern, and the order is dropped,
## nothing solid under it; the same view right after (b, with the HUD message). Saved as
## `<name>.png` and all of them on `sheet.png`. Fails if the cavern is not found by that order
## or the order is not dropped for it.

const ShotKit := preload("res://shots/kit.gd")
const PLAY_ZOOM := 10.4
const FAST := 4.0
## Seed 42: the trench cells' floor blocks (surface level 6), and the block under the first,
## the cavern under it: the ramp down is carved there, rising towards the second (+x), from where
## the dwarf works it.
const TRENCH: Array[Vector3i] = [Vector3i(15, 5, 28), Vector3i(14, 5, 28)]
const OPENING := Vector3i(14, 4, 28)
const CAVERN_LEVEL := 3
const CENTRE := Vector3i(13, 3, 27)

var kit: ShotKit
var main: Node3D
var frames: Array[Image] = []
var dir := ""


func _init(shot_kit: ShotKit) -> void:
	kit = shot_kit
	main = kit.main
	dir = kit.unknown_dir


func run() -> bool:
	if main.sim.seed != 42:
		return kit.fail("unknown shots: made for seed 42, not %d" % main.sim.seed)
	main.rig.follow = null
	await kit.park_mouse()
	main.rig.set_zoom(PLAY_ZOOM)
	await _centre(CENTRE + Vector3i(0, 3, 0))
	await _shot("c_surface_at_start")

	for block in TRENCH:
		if not await _order("dig", block, "trench"):
			return false
	await kit.park_mouse()
	await _level(CAVERN_LEVEL)
	await _centre(CENTRE)
	await _shot("a_cut_before_discovery")

	if not await kit.pick_tool("ramp_down"):
		return false
	var error: String = main.sim.order(OPENING, Vector3i(1, 0, 0))
	if not error.is_empty():
		return kit.fail("unknown shots: ramp down at %s refused: %s" % [OPENING, error])
	main._refresh_markers()
	await kit.park_mouse()
	Engine.time_scale = FAST
	var start := Time.get_ticks_msec()
	while not main.journal.last().begins_with("Order dropped: "):  # the journal tells it
		if Time.get_ticks_msec() - start > 60000:
			Engine.time_scale = 1.0
			return kit.fail("unknown shots: the ramp down at %s was not dropped (message: %s)" % [
				OPENING, main.journal.last()])
		await kit.node.get_tree().process_frame
	Engine.time_scale = 1.0
	print("shots: unknown, %s" % main.journal.last())
	if not main.journal.last().ends_with("a cavern below") or main.sim.ramp_at(OPENING) != Vector3i.ZERO:
		return kit.fail("unknown shots: the ramp down at %s was not dropped for the cavern" % OPENING)
	await kit.seconds(0.5)  # the rebuilt chunks and caps
	await _shot("b_cut_after_discovery")
	await _level(-1)

	kit.save_sheet("unknown", frames, -1, dir.path_join("sheet.png"))
	main.rig.set_zoom(main.rig.ZOOM_DEFAULT)
	return await kit.pick_tool("dig")


## Gives an order with tool `id` and waits until it is done. False after failing.
func _order(id: String, block: Vector3i, what: String) -> bool:
	if not await kit.pick_tool(id):
		return false
	var error: String = main.sim.order(block, Vector3i.ZERO)
	if not error.is_empty():
		return kit.fail("unknown shots: %s at %s refused: %s" % [what, block, error])
	main._refresh_markers()
	Engine.time_scale = FAST
	var start := Time.get_ticks_msec()
	while not main.sim.designated_blocks().is_empty():
		if Time.get_ticks_msec() - start > 90000:
			Engine.time_scale = 1.0
			return kit.fail("unknown shots: %s at %s not done after 90 s" % [what, block])
		await kit.node.get_tree().process_frame
	Engine.time_scale = 1.0
	return true


## The level cut on at `level`, or off for -1.
func _level(level: int) -> void:
	if level >= 0:
		main.sim.set_view_level(level)
		main._on_level_changed()
	if main.world.level_mode() != (level >= 0):
		kit.key(KEY_L)
	await kit.seconds(1.0)


func _centre(block: Vector3i) -> void:
	var y: float = main.rig.position.y if main.world.level_mode() else block.y + 1.0
	main.rig.position = Vector3(block.x + 0.5, y, block.z + 0.5)
	await kit.seconds(0.4)


func _shot(name: String) -> void:
	await RenderingServer.frame_post_draw
	var image := kit.node.get_viewport().get_texture().get_image()
	frames.append(image)
	var path := dir.path_join(name + ".png")
	print("shots: saved %s (dwarf at %s) (%s)" % [path, main.sim.dwarf_cell(0), error_string(image.save_png(path))])
