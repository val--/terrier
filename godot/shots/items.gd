extends RefCounted
## Shots 33, items, last of the run (`--items-only` runs it alone), on a new game of the seed-42
## world with one dwarf, free time off. He digs the foot of the mountain's west face east of
## the spawn, and a notch into it: every rock block leaves a stone at his feet, on the meadow at
## the foot of the face and in the notch (33a in 3D, 33b on the plain map, 33c on the lively one).
## Fails unless the sim counts one stone per block and the 3D view draws a pebble for each.

const ShotKit := preload("res://shots/kit.gd")
const FAST := 4.0
## Seed 42: rock blocks of the mountain's west face at the dwarf's level, dug from the meadow
## west of them, then one block deeper into the face (its stone lies in the first notch).
const FACE: Array[Vector3i] = [Vector3i(22, 7, 21), Vector3i(22, 7, 24), Vector3i(22, 7, 22),
	Vector3i(23, 7, 24)]
## Where the shots look: the foot of the face, on the map and in 3D.
const AT := Vector2(21.5, 23.0)

var kit: ShotKit
var main: Node3D


func _init(shot_kit: ShotKit) -> void:
	kit = shot_kit
	main = kit.main


func run() -> bool:
	if main.sim.seed != 42:
		return kit.fail("item shots: made for seed 42, not %d" % main.sim.seed)
	_new_game(1)
	await kit.park_mouse()
	return await _stones()


## A new game on the same seed with `count` dwarves, free time off, the plain map, the level cut
## off, the dig tool.
func _new_game(count: int) -> void:
	main.sim.set_dwarf_count(count)
	main.sim.set_free_time(false)
	main.add_dwarf_views()
	main._refresh_markers()
	main.slice.lively = false
	if main.world.level_mode():
		main.set_level_cut(false)
	main.set_tool(0)


## The face dug, one order at a time; then the stones in 3D and on both maps.
func _stones() -> bool:
	for block in FACE:
		var error: String = main.sim.order(block, Vector3i.ZERO)
		if not error.is_empty():
			return kit.fail("item shots: dig at %s refused: %s" % [block, error])
		main._refresh_markers()
		if not await _until_done(60.0):
			return kit.fail("item shots: dig at %s not done in 60 s" % block)
	var loose: int = main.sim.item_counts().loose
	if loose != FACE.size():
		return kit.fail("item shots: %d stones for %d rock blocks" % [loose, FACE.size()])
	main.set_view_2d(false)
	main.rig.follow = null
	main.rig.position = Vector3(AT.x, 7.0, AT.y)
	main.rig.set_zoom(9.0)
	await kit.seconds(0.8)
	if main._pebbles.multimesh.instance_count != loose:
		return kit.fail("item shots: %d pebbles drawn for %d stones" % [
			main._pebbles.multimesh.instance_count, loose])
	await kit.shot("33a_stones_3d")
	main.set_view_2d(true)
	_look_at(AT, 4.0)
	await kit.seconds(0.5)
	await kit.shot("33b_stones_map_plain")
	main.slice.lively = true
	await kit.seconds(0.5)
	await kit.shot("33c_stones_map_lively")
	main.slice.lively = false
	main.set_view_2d(false)
	return true


## Waits, the game sped up, until no order is left; false after `limit` real seconds.
func _until_done(limit: float) -> bool:
	Engine.time_scale = FAST
	var start := Time.get_ticks_msec()
	while not main.sim.designated_blocks().is_empty():
		if Time.get_ticks_msec() - start > limit * 1000.0:
			Engine.time_scale = 1.0
			return false
		await kit.node.get_tree().process_frame
	Engine.time_scale = 1.0
	return true


## The map camera on cell coordinates `at` (x, z; cell centres at .5), at `zoom`.
func _look_at(at: Vector2, zoom: float) -> void:
	main.map_camera.position = at * main.slice.cell_size()
	main.map_camera.set_zoom_level(zoom)
