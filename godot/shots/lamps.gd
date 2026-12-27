extends RefCounted
## Shots 83 (`--lamps-only`, in no other run): the lamps on the dwarves' hats underground (main.gd
## `_shine`), in the fort of fort.gd dug on the seed-42 world, digs left in the hall's walls: the
## whole fort (83a off, 83b on), the hall close up (83c, 83d), the tunnel's room and corridor (83e, 83f). Then the frame
## time, off and on in turn, with the three dwarves' lamps and with as many as can shine, all in the hall
## close up (83g). Fails unless each dwarf on the level has his lamp lit.

const ShotKit := preload("res://shots/kit.gd")
const Fort := preload("res://shots/fort.gd")
const LEVEL := Fort.LEVEL
const VIEWS := [["fort", Vector2(25.0, 27.0), 15.0], ["hall", Vector2(28.0, 26.5), 8.0], ["corridor", Vector2(21.0, 27.0), 9.0]]
## Digs left to do in the hall, so that the dwarves work there.
const WORK := Rect2i(31, 24, 1, 6)
const RUNS := 4
const RUN_FRAMES := 150

var kit: ShotKit
var main: Node3D


func _init(shot_kit: ShotKit) -> void:
	kit = shot_kit
	main = kit.main


func run() -> bool:
	if main.sim.seed != 42:
		return kit.fail("lamp shots: made for seed 42, not %d" % main.sim.seed)
	if not await _dig(3):
		return false
	var names := "abcdef"
	for v in VIEWS.size():
		_look(VIEWS[v])
		for on in [false, true]:
			main.set_lamplight(on)
			for i in 10:  # they light up
				kit.step(0.05)
			await kit.frames(3)
			await kit.shot("83%s_%s_lamps_%s" % [names[2 * v + int(on)], VIEWS[v][0], "on" if on else "off"])
	var lit := 0
	var below := 0
	for view in main.dwarves:
		below += int(absf(view.real_y - LEVEL) < 0.7)
		lit += int(view.lamp(true, 0.0).w > 0.99)
	print("lamps lit=%d below=%d of %d" % [lit, below, main.dwarves.size()])
	if below == 0 or lit < below:
		return kit.fail("lamp shots: %d lamps lit, %d dwarves on the level" % [lit, below])
	await _time(false)
	await _time(true)
	return true


func _look(view: Array) -> void:
	main.rig.follow = null
	main.rig.position = Vector3(view[1].x, LEVEL + 1, view[1].y)
	main.rig.set_zoom(view[2])


## A new game with `count` dwarves, the fort dug, and work left in the hall with some of them at it.
func _dig(count: int) -> bool:
	main.set_caverns(false)
	main.sim.set_dwarf_count(count)
	main.sim.set_free_time(false)
	main.add_dwarf_views()
	main._refresh_markers()
	main.set_view_2d(false)
	main.set_tool(main.tool_index("dig"))
	main.sim.set_view_level(LEVEL)
	main.set_level_cut(true)
	await kit.park_mouse()
	var ladder: Dictionary = main.sim.order_ladder(Fort.LADDER, LEVEL)
	if not ladder.ok:
		return kit.fail("lamp shots: the ladder refused: %s" % ladder.text)
	for room in Fort.ROOMS:
		if not _order(room):
			return false
	if not await kit.step_until(func(): return main.sim.designated_blocks().is_empty(), Fort.DIG_LIMIT):
		return kit.fail("lamp shots: the fort is not dug")
	if not _order(WORK):
		return false
	var there := func(): return main.dwarves.filter(func(d): return d.real_y < LEVEL + 0.5 and d.position.x > 24.0).size()
	if not await kit.step_until(func(): return main.sim.designated_blocks().size() < WORK.get_area() - 1 and there.call() >= mini(2, count), 600.0):
		return kit.fail("lamp shots: nobody works in the hall")
	kit.settle_effects()
	main._refresh_markers()
	main._refresh_items()
	return true


func _order(room: Rect2i) -> bool:
	for z in range(room.position.y, room.end.y):
		for x in range(room.position.x, room.end.x):
			var refused: String = main.sim.order(Vector3i(x, LEVEL, z), Vector3i.ZERO)
			if not refused.is_empty():
				return kit.fail("lamp shots: dig at (%d, %d) refused: %s" % [x, z, refused])
	return true


## Prints the median frame time (ms) of the whole fort's view, the lamps off and on in turn, vsync off,
## game time stopped: the drawing's own cost.
func _time(crowd: bool) -> void:
	_look(VIEWS[1 if crowd else 0])
	var count: int = world_lamps().size() if crowd else main.dwarves.size()
	var vsync := DisplayServer.window_get_vsync_mode()
	var most := Engine.max_fps
	DisplayServer.window_set_vsync_mode(DisplayServer.VSYNC_DISABLED)
	Engine.max_fps = 0
	var ms := {false: [], true: []}
	var gpu := {false: [], true: []}
	var view := kit.node.get_viewport().get_viewport_rid()
	RenderingServer.viewport_set_measure_render_time(view, true)
	for r in RUNS:
		for on in [false, true]:
			main.set_lamplight(on)
			for i in 10:
				kit.step(0.05)
			if on and crowd:
				main.lamplight = false  # his frames leave them as they are
				main.world.set_lamps(world_lamps(), PackedVector2Array(range(count).map(func(i): return Vector2.from_angle(i * 2.4))), main.rig.position, 0.0)
			await kit.frames(20)
			if on and crowd and r == 0:
				await kit.shot("83g_hall_most_lamps")
			for i in RUN_FRAMES:
				var start := Time.get_ticks_usec()
				await kit.node.get_tree().process_frame
				ms[on].append((Time.get_ticks_usec() - start) / 1000.0)
				gpu[on].append(RenderingServer.viewport_get_measured_render_time_gpu(view))
	for on in [false, true]:
		ms[on].sort()
		gpu[on].sort()
		print("lamps_frame lamps=%d on=%s ms=%.2f p95=%.2f gpu=%.2f" % [count, on,
			ms[on][ms[on].size() / 2], ms[on][ms[on].size() * 95 / 100], gpu[on][gpu[on].size() / 2]])
	DisplayServer.window_set_vsync_mode(vsync)
	Engine.max_fps = most


## As many lamps as shine at once, spread over the hall.
func world_lamps() -> PackedVector4Array:
	var most: int = main.world.most_lamps()
	return PackedVector4Array(range(most).map(func(i): return Vector4(25.5 + i % 6, LEVEL + 0.95, 24.5 + i / 6 * 1.4, 1.0)))
