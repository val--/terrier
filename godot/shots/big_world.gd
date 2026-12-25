extends RefCounted
## Shots 41a to 41c, a larger world (`--world`; `--big-world-only` runs it alone, on the world the game
## started with), in the game's layout (layout.gd `open`), lively map: as a new game opens it, on the
## first dwarf (41a; fails unless he is on screen and on the mini-map), zoomed out to the limit, the
## mini-map too (41b), and there the whole world, level cut off (41c). The frame's cost (`_cost`, printed)
## at NEAR and at the widest, NEAR first and again last, for the drift.

const ShotKit := preload("res://shots/kit.gd")
const Layout := preload("res://shots/layout.gd")
## A usual far zoom, metres tall.
const NEAR := 100.0
## Frames measured per case, after WARM frames.
const FRAMES := 120
const WARM := 20

var kit: ShotKit
var main: Node3D


func _init(shot_kit: ShotKit) -> void:
	kit = shot_kit
	main = kit.main


func run() -> bool:
	var view: Vector2 = main.get_viewport().get_visible_rect().size
	main.slice.lively = true
	var layout := Layout.new(kit)
	layout.open(main.START_ANGLE)
	main.sim.set_view_level(main.sim.dwarf_cell(0).y)
	main._on_level_changed()
	main.open_view()  # where a new game opens
	await kit.park_mouse()
	await kit.seconds(1.0)
	var dwarf: Vector3 = main.dwarves[0].position
	var at: Vector2 = main.camera.unproject_position(dwarf)
	var on_map: Vector2 = main.minimap.on_map(Vector2(dwarf.x, dwarf.z))
	print("big_world size=%s view=%s dwarf at %s, on the mini-map %s of %s" % [main.sim.world_size(), view, at,
		on_map, main.minimap.view.size])
	if not Rect2(Vector2.ZERO, view).has_point(at) or not Rect2(Vector2.ZERO, main.minimap.view.size).has_point(on_map):
		return kit.fail("big world: the first dwarf is off screen or off the mini-map")
	if not await layout.hud_shot("41a_big_opens"):
		return false
	for size in [NEAR, main.rig.ZOOM_MAX, NEAR]:
		main.rig.set_zoom(size)
		await kit.seconds(1.0)
		await _cost("3D view %.0f m tall" % main.camera.size)
	main.rig.set_zoom(main.rig.ZOOM_MAX)
	main.minimap.map_camera.zoom = Vector2.ONE * main.minimap.ZOOM_MIN
	await kit.seconds(1.0)
	if not await layout.hud_shot("41b_big_far"):
		return false
	main.set_level_cut(false)
	await kit.seconds(1.5)
	return await layout.hud_shot("41c_big_whole_world")


## Prints the frame's cost now, the camera still, vsync off: over FRAMES frames after WARM, the
## mean and the slowest tenth's mean of the wall-clock frame time, and the mean GPU and render CPU
## times (RenderingServer's viewport measures; llvmpipe under xvfb: only ratios mean anything).
func _cost(what: String) -> void:
	DisplayServer.window_set_vsync_mode(DisplayServer.VSYNC_DISABLED)
	var vp: RID = main.get_viewport().get_viewport_rid()
	RenderingServer.viewport_set_measure_render_time(vp, true)
	await kit.frames(WARM)
	var times: Array[float] = []
	var gpu := 0.0
	var cpu := 0.0
	var last := Time.get_ticks_usec()
	for i in FRAMES:
		await RenderingServer.frame_post_draw
		var now := Time.get_ticks_usec()
		times.append((now - last) / 1000.0)
		last = now
		gpu += RenderingServer.viewport_get_measured_render_time_gpu(vp)
		cpu += RenderingServer.viewport_get_measured_render_time_cpu(vp)
	times.sort()
	var slow := times.slice(FRAMES - FRAMES / 10)
	var mean := func(a: Array) -> float: return a.reduce(func(t, x): return t + x, 0.0) / a.size()
	print("big_world cost %s: frame %.1f ms mean, %.1f ms slowest tenth, GPU %.1f ms, render CPU %.1f ms" % [
		what, mean.call(times), mean.call(slow), gpu / FRAMES, cpu / FRAMES])
