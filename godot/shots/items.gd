extends RefCounted
## Shots 33 to 36, items, last of the run (`--items-only` runs it alone), on a new game of the
## seed-42 world with one dwarf, free time off. He digs the foot of the mountain's west face east
## of the spawn, and a notch into it: every rock block leaves a stone at his feet, on the meadow
## at the foot of the face and in the notch (33a in 3D, 33b on the plain map, 33c on the lively
## one). Fails unless the sim counts one stone per block and the 3D view draws a pebble for each.
## Then the stockpile tool drags a rectangle over the meadow on the map, as a player
## does: the drag's preview (34a), the cells laid out on the map (34b) and in 3D (34c). Fails
## unless the drag lays cells out and the 3D view tiles each. The dwarf, with nothing to dig, then
## hauls the stones there: caught carrying one, time stopped (35a in 3D, 35b on the plain map, 35c
## on the lively one), then the stones stacked, once free time has walked him off them (36a on the
## map, 36b in 3D, 36c on the lively map); last a drag from a stockpile cell, which takes cells
## out, mid-drag (36d). Fails unless he carries one and every stone ends up stacked.

const ShotKit := preload("res://shots/kit.gd")
const FAST := 4.0
## Seed 42: rock blocks of the mountain's west face at the dwarf's level, dug from the meadow
## west of them, then one block deeper into the face (its stone lies in the first notch).
const FACE: Array[Vector3i] = [Vector3i(22, 7, 21), Vector3i(22, 7, 24), Vector3i(22, 7, 22),
	Vector3i(23, 7, 24)]
## Where the shots look: the foot of the face, on the map and in 3D.
const AT := Vector2(21.5, 23.0)
## The stockpile's rectangle on the meadow west of the face: two corner cells (x, z), on the
## level of the spawn.
const PILE := [Vector2i(16, 21), Vector2i(19, 24)]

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
	return await _stones() and await _stockpile() and await _haul()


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
	main.set_tool(main.tool_index("dig"))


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
	var drawn := 0
	for shape in main._pebbles:
		drawn += shape.multimesh.instance_count
	if drawn != loose:
		return kit.fail("item shots: %d pebbles drawn for %d stones" % [drawn, loose])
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


## Key 5, then a drag over PILE on the map: the preview mid-drag, the cells laid out, on the map
## and in 3D.
func _stockpile() -> bool:
	main.set_view_2d(true)
	_look_at(AT - Vector2(2.0, 0.0), 4.0)
	await kit.seconds(0.3)
	if not await kit.pick_tool("stockpile"):
		return false
	var a := _cell_on_screen(PILE[0])
	var b := _cell_on_screen(PILE[1])
	_press(a, true)
	await kit.seconds(0.2)
	kit.hover(b)
	await kit.seconds(0.3)
	await kit.shot("34a_stockpile_drag_map")
	_press(b, false)
	await kit.seconds(0.3)
	var cells: int = main.sim.stockpile_tiles().size()
	if cells == 0:
		return kit.fail("item shots: the drag laid out no stockpile (%s)" % main.message.text)
	print("stockpile_laid_out cells=%d message='%s'" % [cells, main.message.text])
	await kit.park_mouse()
	await kit.seconds(0.3)
	await kit.shot("34b_stockpile_map")
	main.set_view_2d(false)
	main.rig.position = Vector3(AT.x - 2.0, 7.0, AT.y)
	await kit.seconds(0.8)
	if main._tiles.multimesh.instance_count != cells:
		return kit.fail("item shots: %d tiles drawn for %d stockpile cells" % [
			main._tiles.multimesh.instance_count, cells])
	await kit.shot("34c_stockpile_3d")
	return true


## The dwarf caught carrying a stone, time stopped, in 3D and on both maps; then, once every stone
## lies in the stockpile, its stacks on the map and in 3D.
func _haul() -> bool:
	await kit.park_mouse()
	# Run by hand (time stopped) to the pickup, then a few steps on his way, so the stone shows
	# away from where it lay: no frame runs past the carry.
	if not await kit.step_until(func(): return not main.sim.dwarf_carrying(0).is_empty(), 120.0):
		Engine.time_scale = 1.0
		return kit.fail("item shots: the dwarf carried nothing in 120 game seconds")
	await kit.step_for(1.2)
	if main.sim.dwarf_carrying(0).is_empty():
		Engine.time_scale = 1.0
		return kit.fail("item shots: the dwarf put the stone down within 1.2 s of game time")
	var cell: Vector3i = main.sim.dwarf_cell(0)
	print("haul_caught dwarf_cell=%s why='%s'" % [cell, main.sim.dwarf_activity(0)])
	main.set_view_2d(false)
	main.rig.position = main.sim.dwarf_position(0)
	main.rig.set_zoom(6.0)
	await _frames(20)
	await kit.shot("35a_haul_3d")
	main.set_view_2d(true)
	_look_at(Vector2(cell.x + 0.5, cell.z + 0.5), 5.0)
	await _frames(5)
	await kit.shot("35b_haul_map_plain")
	main.slice.lively = true
	await _frames(20)
	await kit.shot("35c_haul_map_lively")
	main.slice.lively = false
	Engine.time_scale = FAST
	var start := Time.get_ticks_msec()
	while main.sim.item_counts().loose > 0 or not main.sim.dwarf_carrying(0).is_empty():
		if Time.get_ticks_msec() - start > 60000:
			Engine.time_scale = 1.0
			return kit.fail("item shots: stones still loose after 60 s")
		await kit.node.get_tree().process_frame
	var counts: Dictionary = main.sim.item_counts()
	if counts.stacked != FACE.size():
		Engine.time_scale = 1.0
		return kit.fail("item shots: %d stones stacked of %d" % [counts.stacked, FACE.size()])
	# Free time on, he walks off the stacks, so the shots show them all.
	main.sim.set_free_time(true)
	start = Time.get_ticks_msec()
	while _on_pile(main.sim.dwarf_cell(0)):
		if Time.get_ticks_msec() - start > 30000:
			Engine.time_scale = 1.0
			return kit.fail("item shots: the dwarf stayed on the stockpile for 30 s")
		await kit.node.get_tree().process_frame
	Engine.time_scale = 1.0
	main.sim.set_free_time(false)
	_look_at(AT - Vector2(2.0, 0.0), 4.0)
	await kit.seconds(0.3)
	await kit.shot("36a_stacks_map")
	main.set_view_2d(false)
	main.rig.position = Vector3(AT.x - 2.0, 7.0, AT.y)
	main.rig.set_zoom(7.0)
	await kit.seconds(0.8)
	await kit.shot("36b_stacks_3d")
	main.set_view_2d(true)
	_look_at(AT - Vector2(2.0, 0.0), 4.0)
	main.slice.lively = true
	await kit.seconds(0.3)
	await kit.shot("36c_stacks_map_lively")
	main.slice.lively = false
	# A drag from a stockpile cell (PILE's top right corner), which takes cells out: its preview.
	var from := _cell_on_screen(Vector2i(PILE[1].x, PILE[0].y))
	if not main.sim.stockpile_at(Vector3i(PILE[1].x, 6, PILE[0].y)):
		return kit.fail("item shots: no stockpile cell to start the take-out drag on")
	_press(from, true)
	await kit.seconds(0.2)
	kit.hover(_cell_on_screen(PILE[0]))
	await kit.seconds(0.3)
	await kit.shot("36d_stockpile_remove_drag_map")
	_press(_cell_on_screen(PILE[0]), false)
	return true


## Whether `cell` lies within PILE's rectangle (x, z).
func _on_pile(cell: Vector3i) -> bool:
	return cell.x >= PILE[0].x and cell.x <= PILE[1].x and cell.z >= PILE[0].y and cell.z <= PILE[1].y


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
