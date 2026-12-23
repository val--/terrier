extends RefCounted
## Shots 50, outdoors at the surface level with the level cut (`--outdoor-only` runs it alone; not
## in the full run), on a new game of the seed-42 world with one dwarf, free time off: the meadow
## west of the mountain at LEVEL, its trees and the mountain rising above the cut, in the full 3D
## view (Tab) with the ghost terrain off then on (50a, 50b; F8, main.gd set_ghost_terrain), each
## timed (frame time printed, OFF and ON alternating, FRAME_RUNS each), then the same in the
## map-first small inset (50c, 50d). Then a corridor dug into the mountain's west face, seen from
## inside the mountain on LEVEL with the ghost on (50e): underground, it stays off. Fails unless
## the ghost shows outdoors and not underground. Without set_ghost_terrain (a build from before
## it) only the ghost-off shots and times are taken.

const ShotKit := preload("res://shots/kit.gd")
const FAST := 4.0
## The dwarves' level on seed 42 (felling.gd): the meadow's surface level.
const LEVEL := 7
## The view's centre (cells x, z): the meadow's trees, the mountain's west face east of it.
const CENTRE := Vector2(20.0, 19.0)
const ZOOM_3D := 22.0
## The corridor dug east into the mountain from its west face (trees.gd FACE), and the view's
## centre inside the mountain.
const CORRIDOR: Array[Vector3i] = [Vector3i(22, LEVEL, 21), Vector3i(23, LEVEL, 21), Vector3i(24, LEVEL, 21),
	Vector3i(25, LEVEL, 21), Vector3i(26, LEVEL, 21)]
const INSIDE := Vector2(25.5, 21.5)
const FRAME_RUNS := 2

var kit: ShotKit
var main: Node3D
var _has_ghost := false


func _init(shot_kit: ShotKit) -> void:
	kit = shot_kit
	main = kit.main


func run() -> bool:
	if main.sim.seed != 42:
		return kit.fail("outdoor shots: made for seed 42, not %d" % main.sim.seed)
	_has_ghost = main.has_method("set_ghost_terrain")
	main.sim.set_dwarf_count(1)
	main.sim.set_free_time(false)
	main.add_dwarf_views()
	main._refresh_markers()
	main.set_tool(main.tool_index("dig"))
	await kit.park_mouse()
	main.sim.set_view_level(LEVEL)
	# The full 3D view.
	main.set_view_2d(false)
	main.rig.follow = null
	main.rig.position = Vector3(CENTRE.x, LEVEL + 1, CENTRE.y)
	main.rig.set_zoom(ZOOM_3D)
	main.set_level_cut(true)
	print("outdoor surface_level=%d level=%d" % [main.sim.surface_level(CENTRE.x, CENTRE.y), LEVEL])
	if not await _pair("50a_outdoor_3d_ghost_off", "50b_outdoor_3d_ghost_on"):
		return false
	var ms := {false: [], true: []}
	for i in FRAME_RUNS:
		for on in ([false, true] if _has_ghost else [false]):
			_ghost(on)
			ms[on].append(await _frame_ms())
	print("outdoor_frame ghost_off ms=%s ghost_on ms=%s" % [ms[false], ms[true]])
	# The map-first small inset, on the same place.
	main.map_first = true
	main.set_view_2d(true)
	main.map_camera.position = CENTRE * main.slice.cell_size()
	main.set_inset(main.INSET_SMALL)
	# ZOOM_3D in the inset: the map's zoom drives it (main.gd _link_zoom).
	main.map_camera.set_zoom_level(main._view_3d_height() / (main._zoom_link() * main.slice.cell_size() * ZOOM_3D))
	if not await _pair("50c_outdoor_inset_ghost_off", "50d_outdoor_inset_ghost_on"):
		return false
	main.set_inset(main.INSET_HIDDEN)
	main.map_first = false
	# Underground: a corridor dug into the mountain, seen from inside it.
	main.set_view_2d(false)
	_ghost(false)
	for block in CORRIDOR:
		var error: String = main.sim.order(block, Vector3i.ZERO)
		if not error.is_empty():
			return kit.fail("outdoor shots: dig at %s refused: %s" % [block, error])
		main._refresh_markers()
		if not await _until(func(): return main.sim.designated_blocks().is_empty(), 60.0):
			return kit.fail("outdoor shots: dig at %s not done in 60 s" % block)
	main.rig.follow = null
	main.rig.position = Vector3(INSIDE.x, LEVEL + 1, INSIDE.y)
	main.rig.set_zoom(ZOOM_3D * 0.6)
	print("outdoor inside surface_level=%d" % main.sim.surface_level(INSIDE.x, INSIDE.y))
	_ghost(true)
	await kit.seconds(0.6)
	if _has_ghost and main._ghost_shown:
		return kit.fail("outdoor shots: the ghost terrain shows underground")
	await kit.shot("50e_underground_corridor_ghost_on")
	_ghost(false)
	return true


## The view (outdoors) with the ghost off, then on by F8 (only off without it); fails unless it
## shows.
func _pair(off: String, on: String) -> bool:
	_ghost(false)
	await kit.seconds(0.8)
	await kit.shot(off)
	if not _has_ghost:
		return true
	kit.key(KEY_F8)  # on, by its key
	await kit.seconds(0.4)
	if not main._ghost_shown:
		return kit.fail("outdoor shots: no ghost terrain outdoors after F8")
	await kit.shot(on)
	_ghost(false)
	return true


func _ghost(on: bool) -> void:
	if _has_ghost:
		main.set_ghost_terrain(on)


## Waits, the game sped up, until `done`; false after `limit` real seconds.
func _until(done: Callable, limit: float) -> bool:
	Engine.time_scale = FAST
	var start := Time.get_ticks_msec()
	while not done.call():
		if Time.get_ticks_msec() - start > limit * 1000.0:
			Engine.time_scale = 1.0
			return false
		await kit.node.get_tree().process_frame
	Engine.time_scale = 1.0
	return true


## The mean frame time (ms) over 60 frames of the view as it stands, vsync off.
func _frame_ms() -> float:
	var vsync := DisplayServer.window_get_vsync_mode()
	DisplayServer.window_set_vsync_mode(DisplayServer.VSYNC_DISABLED)
	for i in 10:
		await kit.node.get_tree().process_frame
	var start := Time.get_ticks_usec()
	for i in 60:
		await kit.node.get_tree().process_frame
	DisplayServer.window_set_vsync_mode(vsync)
	return snappedf((Time.get_ticks_usec() - start) / 60000.0, 0.01)
