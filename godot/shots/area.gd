extends RefCounted
## Shots 37 to 39, an area ordered by a drag of the dig tool (key 1), last of the run
## (`--area-only` runs it alone), on a new game of the seed-42 world with 4 dwarves, free time off.
## On the map, on the dwarves' level, a drag over the meadow west of the mountain (PIT, floor
## cells: their floor blocks are ordered dug), as a player does: its preview mid-drag (37a), then
## the queued area (37b); fails unless every block of it is ordered. In 3D, the level cut on the
## same level, a drag over the mountain's west face and the rock behind it (FACE): its preview
## (37c), then the orders it gave (37d): only the face, the blocks a dwarf can reach now, as a
## click on each would give them (the HUD says how many of the rectangle's blocks); fails unless
## some but not all are ordered. Then the dwarves dig: caught when at least 3 dig at once, time
## stopped (38a in 3D, 38b on the map); fails unless that happens. Last everything dug (39a on the
## map, 39b in 3D); fails unless every ordered block is.

const ShotKit := preload("res://shots/kit.gd")
const FAST := 4.0
## The dwarves' level: they stand at y = 7 on the meadow, the face's foot blocks are walls there.
const LEVEL := 7
## The map's drag: corner cells (x, z) on the meadow, clear of trees and boulders.
const PIT := [Vector2i(14, 18), Vector2i(17, 20)]
## The 3D drag: corner blocks on the level, the mountain's west face (x = 22) and two blocks into
## it.
const FACE := [Vector3i(22, LEVEL, 21), Vector3i(24, LEVEL, 23)]
## Dwarves digging at once for the 38 shots.
const AT_ONCE := 3

var kit: ShotKit
var main: Node3D


func _init(shot_kit: ShotKit) -> void:
	kit = shot_kit
	main = kit.main


func run() -> bool:
	if main.sim.seed != 42:
		return kit.fail("area shots: made for seed 42, not %d" % main.sim.seed)
	main.sim.set_dwarf_count(4)
	main.sim.set_free_time(false)
	main.add_dwarf_views()
	main._refresh_markers()
	main.slice.lively = false
	main.rig.follow = null
	main.sim.set_view_level(LEVEL)
	await kit.park_mouse()
	if not await kit.pick_tool(KEY_1):
		return false
	return await _map_drag() and await _drag_3d() and await _dig()


## The drag over PIT on the map: its preview, then every block of it queued.
func _map_drag() -> bool:
	main.set_view_2d(true)
	_look_at(Vector2(18.0, 20.5), 4.0)
	await kit.seconds(0.3)
	var a := _cell_on_screen(PIT[0])
	var b := _cell_on_screen(PIT[1])
	_press(a, true)
	await kit.seconds(0.2)
	kit.hover(b)
	await kit.seconds(0.3)
	await kit.shot("37a_area_drag_map")
	_press(b, false)
	await kit.seconds(0.3)
	var cells: int = (PIT[1].x - PIT[0].x + 1) * (PIT[1].y - PIT[0].y + 1)
	var ordered: int = main.sim.designated_blocks().size()
	print("area_map_drag ordered=%d cells=%d message='%s'" % [ordered, cells, main.message.text])
	if ordered != cells:
		return kit.fail("area shots: the map drag ordered %d blocks of %d (%s)" % [
			ordered, cells, main.message.text])
	await kit.park_mouse()
	await kit.shot("37b_area_queued_map")
	return true


## The drag over FACE in 3D, the level cut on: its preview, then the orders it gave.
func _drag_3d() -> bool:
	main.set_view_2d(false)
	main.set_level_cut(true)
	main.rig.position = Vector3(20.5, LEVEL, 21.5)
	main.rig.set_zoom(11.0)
	await kit.seconds(1.0)
	var a := _block_on_screen(FACE[0])
	var b := _block_on_screen(FACE[1])
	if a.is_empty() or b.is_empty():
		return kit.fail("area shots: a corner of FACE is not in sight in 3D")
	var before: int = main.sim.designated_blocks().size()
	_press(a.screen, true)
	await kit.seconds(0.2)
	kit.hover(b.screen)
	await kit.seconds(0.3)
	await kit.shot("37c_area_drag_3d")
	_press(b.screen, false)
	await kit.seconds(0.3)
	var given: int = main.sim.designated_blocks().size() - before
	var blocks: int = (FACE[1].x - FACE[0].x + 1) * (FACE[1].z - FACE[0].z + 1)
	print("area_3d_drag ordered=%d blocks=%d message='%s'" % [given, blocks, main.message.text])
	if given == 0 or given == blocks:
		return kit.fail("area shots: the 3D drag ordered %d blocks of %d, expected only the face (%s)" % [
			given, blocks, main.message.text])
	await kit.park_mouse()
	await kit.shot("37d_area_queued_3d")
	return true


## The dwarves at work: caught with AT_ONCE or more digging at once, then everything dug.
func _dig() -> bool:
	var ordered: Array = main.sim.designated_blocks()
	Engine.time_scale = FAST
	var start := Time.get_ticks_msec()
	var most := 0
	while _digging() < AT_ONCE:
		most = maxi(most, _digging())
		if Time.get_ticks_msec() - start > 30000:
			Engine.time_scale = 1.0
			return kit.fail("area shots: never %d dwarves digging at once in 30 s (at most %d)" % [
				AT_ONCE, most])
		await kit.node.get_tree().process_frame
	Engine.time_scale = 0.0
	print("area_digging dwarves=%d of %d tasks_left=%d" % [_digging(), main.sim.dwarf_count(),
		main.sim.designated_blocks().size()])
	await _frames(20)
	await kit.shot("38a_area_digging_3d")
	main.set_view_2d(true)
	_look_at(Vector2(18.5, 21.0), 4.0)
	await _frames(5)
	await kit.shot("38b_area_digging_map")
	Engine.time_scale = FAST
	start = Time.get_ticks_msec()
	while not main.sim.designated_blocks().is_empty():
		if Time.get_ticks_msec() - start > 90000:
			Engine.time_scale = 1.0
			return kit.fail("area shots: orders left after 90 s")
		await kit.node.get_tree().process_frame
	Engine.time_scale = 1.0
	for block in ordered:
		var error: String = main.sim.order(block, Vector3i.ZERO)
		if error != "nothing to dig there":
			return kit.fail("area shots: %s not dug (%s)" % [block, error])
	print("area_done blocks=%d" % ordered.size())
	await kit.seconds(0.3)
	await kit.shot("39a_area_dug_map")
	main.set_view_2d(false)
	await kit.seconds(0.8)
	await kit.shot("39b_area_dug_3d")
	main.set_level_cut(false)
	return true


## How many dwarves are digging now.
func _digging() -> int:
	var n := 0
	for i in main.sim.dwarf_count():
		if main.sim.dwarf_activity(i) == "digging":
			n += 1
	return n


## The pick of `block` in 3D nearest the centre of its top as drawn (cut at the level), with its
## "screen" point; empty when it is not in sight.
func _block_on_screen(block: Vector3i) -> Dictionary:
	var top: Vector3 = Vector3(block) + Vector3(0.5, minf(1.0, main.world.cut_height() - block.y), 0.5)
	var centre: Vector2 = main.camera.unproject_position(top)
	return kit.find_block(func(h): return h.block == block,
		func(h): return h.screen.distance_to(centre))


## `n` frames drawn (time may be stopped).
func _frames(n: int) -> void:
	for i in n:
		await kit.node.get_tree().process_frame


## Where cell `c` (x, z) of the map is on screen: its centre.
func _cell_on_screen(c: Vector2i) -> Vector2:
	var local: Vector2 = (Vector2(c) + Vector2(0.5, 0.5)) * main.slice.cell_size()
	return main.slice.get_global_transform_with_canvas() * local


## Presses (`down`) or releases the left button at `pos`, as the mouse does.
func _press(pos: Vector2, down: bool) -> void:
	var ev := InputEventMouseButton.new()
	ev.button_index = MOUSE_BUTTON_LEFT
	ev.pressed = down
	ev.position = pos
	ev.global_position = pos
	Input.parse_input_event(ev)


## The map camera on cell coordinates `at` (x, z; cell centres at .5), at `zoom`.
func _look_at(at: Vector2, zoom: float) -> void:
	main.map_camera.position = at * main.slice.cell_size()
	main.map_camera.set_zoom_level(zoom)
