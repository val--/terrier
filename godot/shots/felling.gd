extends RefCounted
## Shots 43 to 47, tree felling, last of the run (`--felling-only` runs it alone), on a new game
## of the seed-42 world with one dwarf, free time off, on his level (LEVEL). He first digs two
## blocks of the mountain's west face (FACE), for two stones. Then the Fell tool (key 6) drags a
## square of SIDE cells on the map, as a player does, over the most trees of that level (the
## square found from TerrierSim.objects, clear of the stockpile's cells): the drag's preview and
## its readout (43a), then the trees queued, time stopped, on the plain map, the lively one and
## the lively one with scanlines (43b to 43d), and their markers in 3D (43e). Fails unless the
## readout counts the trees and the release orders them. The dwarf caught felling, just after a
## hit: in 3D (44a), then on the lively map (44b); then a tree caught falling in 3D (44c). The
## logs on the ground once every tree is down, in 3D and on the map (45a, 45b); fails unless the
## sim counts two logs a tree and the 3D view draws each. Then the stockpile tool (key 5) lays out
## PILE, and the dwarf hauls: caught carrying a log, time stopped (46a in 3D, 46b on the map);
## last every item stacked, stones and logs side by side, once free time has walked him off them
## (47a on the plain map, 47b in 3D, 47c on the lively map). Fails unless he carries a log and
## every item ends up stacked. Last, in the full-screen 3D view, key 6 over the ground at the foot
## of the tree nearest him (47d), then the click's order (47e); fails unless the tree is ordered.

const ShotKit := preload("res://shots/kit.gd")
const FAST := 4.0
## The dwarf's level on seed 42: he stands at y = 7 on the meadow west of the mountain.
const LEVEL := 7
## Seed 42: two rock blocks of the mountain's west face at his level, dug from the meadow (as in
## items.gd).
const FACE: Array[Vector3i] = [Vector3i(22, LEVEL, 21), Vector3i(22, LEVEL, 24)]
## The stockpile's rectangle on the meadow west of the face: two corner cells (x, z), as in
## items.gd.
const PILE := [Vector2i(16, 21), Vector2i(19, 24)]
## The felling drag's square: this many cells a side.
const SIDE := 5
## Logs per felled tree (the sim's LOGS_PER_TREE).
const LOGS_PER_TREE := 2

var kit: ShotKit
var main: Node3D


func _init(shot_kit: ShotKit) -> void:
	kit = shot_kit
	main = kit.main


func run() -> bool:
	if main.sim.seed != 42:
		return kit.fail("felling shots: made for seed 42, not %d" % main.sim.seed)
	main.sim.set_dwarf_count(1)
	main.sim.set_free_time(false)
	main.add_dwarf_views()
	main._refresh_markers()
	main.slice.lively = false
	main.rig.follow = null
	if main.world.level_mode():
		main.set_level_cut(false)
	main.sim.set_view_level(LEVEL)
	main.set_tool(0)
	await kit.park_mouse()
	if not await _stones():
		return false
	var square := _best_square()
	if square.is_empty():
		return kit.fail("felling shots: no %d x %d square with 3 trees or more on level %d" % [
			SIDE, SIDE, LEVEL])
	print("fell_square from=%s to=%s trees=%d" % [square.from, square.to, square.trees])
	return await _order(square) and await _felling() and await _logs(square) \
		and await _haul() and await _click_3d()


## The two face blocks dug, one order at a time: two stones.
func _stones() -> bool:
	for block in FACE:
		var error: String = main.sim.order(block, Vector3i.ZERO)
		if not error.is_empty():
			return kit.fail("felling shots: dig at %s refused: %s" % [block, error])
		main._refresh_markers()
		if not await _until_done(60.0):
			return kit.fail("felling shots: dig at %s not done in 60 s" % block)
	return true


## The SIDE x SIDE square of cells, clear of PILE, holding the most trees standing on LEVEL (the
## nearest to PILE among equals): {from, to (corner cells x, z), trees}; empty under 3 trees.
func _best_square() -> Dictionary:
	var trees: Array[Vector2i] = []
	for o in main.sim.objects():
		if o.kind == "tree" and int(o.position.y) == LEVEL:
			trees.append(Vector2i(floori(o.position.x), floori(o.position.z)))
	var pile := Rect2i(PILE[0], PILE[1] - PILE[0] + Vector2i.ONE)
	var centre := Vector2(PILE[0] + PILE[1]) / 2.0
	var best := {}
	for t in trees:
		for dx in SIDE:
			for dz in SIDE:
				var rect := Rect2i(t - Vector2i(dx, dz), Vector2i(SIDE, SIDE))
				if rect.intersects(pile):
					continue
				var count := trees.filter(func(u): return rect.has_point(u)).size()
				var far := Vector2(rect.get_center()).distance_to(centre)
				if best.is_empty() or count > best.trees or (count == best.trees and far < best.far):
					best = {"from": rect.position, "to": rect.end - Vector2i.ONE, "trees": count, "far": far}
	return best if not best.is_empty() and best.trees >= 3 else {}


## Key 6, then a drag over the square on the map: its preview and readout; then, time stopped, the
## trees queued on the map (plain, lively, scanlines) and in 3D.
func _order(square: Dictionary) -> bool:
	main.set_view_2d(true)
	var mid := Vector2(square.from + square.to) / 2.0 + Vector2(0.5, 0.5)
	_look_at(mid, 4.0)
	await kit.seconds(0.3)
	if not await kit.pick_tool(KEY_6):
		return false
	var a := _cell_on_screen(square.from)
	var b := _cell_on_screen(square.to)
	_press(a, true)
	await kit.seconds(0.2)
	kit.hover(b)
	await kit.seconds(0.3)
	var readout: String = main.message.text
	print("fell_drag readout='%s'" % readout)
	var want := "Fell: %d × %d, " % [SIDE, SIDE]
	if not readout.begins_with(want) or not readout.ends_with("trees to fell"):
		return kit.fail("felling shots: the drag's readout is '%s', not '%s… trees to fell'" % [readout, want])
	await kit.shot("43a_fell_drag_map")
	Engine.time_scale = 0.0  # the trees queued, none taken yet
	_press(b, false)
	await _frames(3)
	var ordered: int = main.sim.designated_blocks().size()
	print("fell_ordered trees=%d message='%s'" % [ordered, main.message.text])
	if ordered < 3 or not readout.begins_with(want + "%d trees" % ordered):
		Engine.time_scale = 1.0
		return kit.fail("felling shots: the drag ordered %d trees, its readout said '%s' (%s)" % [
			ordered, readout, main.message.text])
	square.ordered = ordered
	_park()
	await _frames(5)
	await kit.shot("43b_fell_queued_map_plain")
	main.slice.lively = true
	await _frames(20)
	await kit.shot("43c_fell_queued_map_lively")
	main.slice.scanlines = true
	await _frames(10)
	await kit.shot("43d_fell_queued_map_scanlines")
	main.slice.scanlines = false
	main.slice.lively = false
	main.set_view_2d(false)
	main.rig.position = Vector3(mid.x, LEVEL, mid.y)
	main.rig.set_zoom(9.0)
	await _frames(20)
	await kit.shot("43e_fell_queued_3d")
	Engine.time_scale = 1.0
	return true


## The dwarf caught just after a hit on a tree, in 3D then on the lively map; then a tree caught
## falling in 3D.
func _felling() -> bool:
	if not await _just_hit(30.0):
		return kit.fail("felling shots: the dwarf hit no tree in 30 s")
	print("felling_caught dwarf_cell=%s why='%s'" % [main.sim.dwarf_cell(0),
		main.sim.who_on(main.sim.dwarf_cell(0) - Vector3i(0, 1, 0))])
	main.rig.position = main.sim.dwarf_position(0)
	main.rig.set_zoom(6.0)
	await _frames(5)
	await kit.shot("44a_felling_3d")
	main.set_view_2d(true)
	main.slice.lively = true
	var cell: Vector3i = main.sim.dwarf_cell(0)
	_look_at(Vector2(cell.x + 0.5, cell.z + 0.5), 5.0)
	if not await _just_hit(30.0):
		return kit.fail("felling shots: the dwarf hit no tree on the map in 30 s")
	await _frames(3)
	await kit.shot("44b_felling_map_lively")
	main.slice.lively = false
	main.set_view_2d(false)
	main.rig.position = main.sim.dwarf_position(0)
	Engine.time_scale = 1.0
	var start := Time.get_ticks_msec()
	while not main.get_node("Props").get_children().any(func(p): return p.has_meta("felled")):
		if Time.get_ticks_msec() - start > 30000:
			return kit.fail("felling shots: no tree fell in 30 s")
		await kit.node.get_tree().process_frame
	await kit.seconds(main.FELL_TIME * 0.6)
	await kit.shot("44c_tree_falling_3d")
	return true


## Every tree felled: the logs in 3D and on the map.
func _logs(square: Dictionary) -> bool:
	if not await _until_done(120.0):
		return kit.fail("felling shots: trees still ordered after 120 s")
	var trees: int = square.ordered
	var loose: int = main.sim.item_counts().loose
	var logs := loose - FACE.size()
	print("logs_on_ground loose=%d logs=%d" % [loose, logs])
	var mid := Vector2(square.from + square.to) / 2.0 + Vector2(0.5, 0.5)
	main.rig.position = Vector3(mid.x, LEVEL, mid.y)
	main.rig.set_zoom(8.0)
	await kit.seconds(0.8)
	var drawn: int = main._logs.multimesh.instance_count
	if drawn != logs or logs != LOGS_PER_TREE * trees:
		return kit.fail("felling shots: %d logs loose, %d drawn, for %d trees felled" % [logs, drawn, trees])
	await kit.shot("45a_logs_3d")
	main.set_view_2d(true)
	_look_at(mid, 5.0)
	await kit.seconds(0.4)
	await kit.shot("45b_logs_map")
	return true


## Key 5 lays out PILE; the dwarf caught carrying a log (time stopped), then every item stacked.
func _haul() -> bool:
	var total: int = main.sim.item_counts().loose
	var pile_mid := Vector2(PILE[0] + PILE[1]) / 2.0 + Vector2(0.5, 0.5)
	_look_at(pile_mid, 4.0)
	await kit.seconds(0.3)
	if not await kit.pick_tool(KEY_5):
		return false
	_press(_cell_on_screen(PILE[0]), true)
	await kit.seconds(0.2)
	kit.hover(_cell_on_screen(PILE[1]))
	await kit.seconds(0.3)
	_press(_cell_on_screen(PILE[1]), false)
	await kit.seconds(0.2)
	if main.sim.stockpile_tiles().is_empty():
		return kit.fail("felling shots: the drag laid out no stockpile (%s)" % main.message.text)
	await kit.park_mouse()
	Engine.time_scale = FAST
	var start := Time.get_ticks_msec()
	while main.sim.dwarf_carrying(0) != "log":
		if Time.get_ticks_msec() - start > 60000:
			Engine.time_scale = 1.0
			return kit.fail("felling shots: the dwarf carried no log in 60 s")
		await kit.node.get_tree().process_frame
	await kit.seconds(1.0)
	Engine.time_scale = 0.0
	if main.sim.dwarf_carrying(0) != "log":
		Engine.time_scale = 1.0
		return kit.fail("felling shots: the dwarf put the log down within 1 s of game time")
	var cell: Vector3i = main.sim.dwarf_cell(0)
	print("log_carried dwarf_cell=%s why='%s'" % [cell, main.sim.who_on(cell - Vector3i(0, 1, 0))])
	main.set_view_2d(false)
	main.rig.position = main.sim.dwarf_position(0)
	main.rig.set_zoom(6.0)
	await _frames(20)
	await kit.shot("46a_log_carried_3d")
	main.set_view_2d(true)
	_look_at(Vector2(cell.x + 0.5, cell.z + 0.5), 5.0)
	await _frames(5)
	await kit.shot("46b_log_carried_map")
	Engine.time_scale = FAST
	start = Time.get_ticks_msec()
	while main.sim.item_counts().loose > 0 or not main.sim.dwarf_carrying(0).is_empty():
		if Time.get_ticks_msec() - start > 120000:
			Engine.time_scale = 1.0
			return kit.fail("felling shots: items still loose after 120 s")
		await kit.node.get_tree().process_frame
	var counts: Dictionary = main.sim.item_counts()
	print("stacked items=%d of %d" % [counts.stacked, total])
	if counts.stacked != total:
		Engine.time_scale = 1.0
		return kit.fail("felling shots: %d items stacked of %d" % [counts.stacked, total])
	main.sim.set_free_time(true)  # he walks off the stacks, so the shots show them all
	start = Time.get_ticks_msec()
	while _on_pile(main.sim.dwarf_cell(0)):
		if Time.get_ticks_msec() - start > 30000:
			Engine.time_scale = 1.0
			return kit.fail("felling shots: the dwarf stayed on the stockpile for 30 s")
		await kit.node.get_tree().process_frame
	Engine.time_scale = 1.0
	main.sim.set_free_time(false)
	_look_at(pile_mid, 5.0)
	await kit.seconds(0.3)
	await kit.shot("47a_stacks_map")
	main.set_view_2d(false)
	main.rig.position = Vector3(pile_mid.x, LEVEL, pile_mid.y)
	main.rig.set_zoom(6.0)
	await kit.seconds(0.8)
	await kit.shot("47b_stacks_3d")
	main.set_view_2d(true)
	main.slice.lively = true
	await kit.seconds(0.3)
	await kit.shot("47c_stacks_map_lively")
	main.slice.lively = false
	return true


## In the full-screen 3D view, key 6 and a click on the ground at a tree's foot (the pick ray goes
## through props): the hover on it, then the tree ordered.
func _click_3d() -> bool:
	var foot := Vector3.INF
	for o in main.sim.objects():
		if o.kind == "tree" and int(o.position.y) == LEVEL and (foot == Vector3.INF \
				or o.position.distance_to(main.sim.dwarf_position(0)) < foot.distance_to(main.sim.dwarf_position(0))):
			foot = o.position
	if foot == Vector3.INF:
		return kit.fail("felling shots: no tree left on level %d" % LEVEL)
	main.set_view_2d(false)
	main.rig.position = foot
	main.rig.set_zoom(8.0)
	await kit.seconds(0.6)
	if not await kit.pick_tool(KEY_6):
		return false
	var at: Vector2 = main.camera.unproject_position(foot)
	kit.hover(at)
	await kit.seconds(0.3)
	await kit.shot("47d_fell_hover_3d")
	kit.click(at)
	await kit.seconds(0.3)
	var tree := Vector3i(floori(foot.x), LEVEL, floori(foot.z))
	print("fell_click_3d tree=%s message='%s'" % [tree, main.message.text])
	if not tree in main.sim.designated_blocks():
		return kit.fail("felling shots: a 3D click at the foot of %s ordered nothing (%s)" % [
			tree, main.message.text])
	await kit.park_mouse()
	await kit.shot("47e_fell_queued_3d")
	return true


## Sped up until the dwarf's pick has just landed (his next hit more than half a hit away), then
## time stopped; false after `limit` real seconds.
func _just_hit(limit: float) -> bool:
	Engine.time_scale = FAST
	var start := Time.get_ticks_msec()
	while main.sim.dwarf_activity(0) != "digging" or main.sim.dwarf_next_hit_in(0) < 0.45:
		if Time.get_ticks_msec() - start > limit * 1000.0:
			Engine.time_scale = 1.0
			return false
		await kit.node.get_tree().process_frame
	Engine.time_scale = 0.0
	return true


## Whether `cell` lies within PILE's rectangle (x, z).
func _on_pile(cell: Vector3i) -> bool:
	return cell.x >= PILE[0].x and cell.x <= PILE[1].x and cell.z >= PILE[0].y and cell.z <= PILE[1].y


## The cursor over the help text, as kit.park_mouse, without waiting on game time (it may be
## stopped).
func _park() -> void:
	var at := Vector2(24, 20)
	Input.warp_mouse(at)
	var ev := InputEventMouseMotion.new()
	ev.position = at
	ev.global_position = at
	Input.parse_input_event(ev)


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
