extends Node
## Fixed 10 s camera path, then a summary on stdout and quit:
##   godot --path godot -- --bench
## The runs keep the project's vsync, mailbox, which does not hold the frames back. Where the driver has none, Godot falls back to the plain
## one, with a warning, and the fps are then the screen's: compare GPU ms only between runs of the same mode. The mouse is moved to the window centre, where the map's hover pick
## runs (the full-screen 3D view, which takes no order, picks nothing: hover pick 0 there).
## No mode has the game's cap on the frame rate (project.godot `run/max_fps`).
##
## With `matrix` set (`-- --bench-matrix`), runs the same short path once per entry of CONFIGS,
## each changing one setting from the project defaults, and prints one line per entry.
## With `levels` set (`-- --bench-levels`), the same path with the 3D level cut on, one level
## lower at each turn (the cost of the cut, and of a level change: main.gd prints `level_cut`).
## With `layout` set (`-- --bench-layout`), the camera still on the start view with the level cut
## on, one line per entry of LAYOUTS: the 3D view alone, with the mini-map, and the map
## alone (`--dwarves=N` for a crowd).
## With `busy` set (`-- --bench-busy --dwarves=50 --world=128`), a game under load in its
## layout, the camera still: dig-down orders over 25 x 25 around the first
## dwarf, every tree the map shows within 30 cells felled, a stockpile beside them; after
## BUSY_WARMUP, BUSY_DURATION measured: the whole frame, main.gd's _process and its crown thinning per frame, the
## map's draw. Nothing else is told meanwhile: each line on the console took longer than the frame it told of.
## With `play` set (`-- --bench-play`), the game as it is played: its world (192 x 192 x 48, calm land), its 10 dwarves, its
## camera angle and zoom, the level cut and the mini-map on, at noon. The camera goes once round
## the first dwarf's start. `--down=N` cuts N levels lower; `--eye` opens what the first dwarf sees. One line for the
## frames, one for the GPU, whose total adds up the views drawn each frame, one for the adapter and the settings.

const WARMUP := 1.0
const DURATION := 10.0
const MATRIX_WARMUP := 1.0  # after each switch: buffers reallocate, pipelines compile
const MATRIX_WARMUP_FRAMES := 10  # and at least this many frames, in case a switch hitches
const MATRIX_DURATION := 3.0
const PLAY_WARMUP := 2.0
const PLAY_WARMUP_FRAMES := 60  # the start meshes the whole world and compiles the pipelines
const PLAY_DURATION := 8.0
const PLAY_RADIUS := 6.0  # of the camera's way, in metres
const BUSY_WARMUP := 2.0
const BUSY_DURATION := 30.0

## Overrides of the defaults read at start (keys of _defaults): Mobile renderer, SSAO off, one
## 4096 px shadow map, soft filter low, MSAA 2x, 3D scale 1. The renderer is not here:
## it is chosen at launch (`--rendering-method forward_plus` to compare).
const CONFIGS := [
	["defaults", {}],
	["ssao on", {ssao = true}],  # Forward+ only
	["shadow 2 splits", {split = DirectionalLight3D.SHADOW_PARALLEL_2_SPLITS}],
	["shadow map 2048", {size = 2048}],
	["filter hard", {filter = RenderingServer.SHADOW_QUALITY_HARD}],
	["filter very low", {filter = RenderingServer.SHADOW_QUALITY_SOFT_VERY_LOW}],
	["filter medium", {filter = RenderingServer.SHADOW_QUALITY_SOFT_MEDIUM}],
	["filter high", {filter = RenderingServer.SHADOW_QUALITY_SOFT_HIGH}],
	["filter ultra", {filter = RenderingServer.SHADOW_QUALITY_SOFT_ULTRA}],
	["msaa off", {msaa = Viewport.MSAA_DISABLED}],
	["3d scale 0.75", {scale = 0.75}],
	["defaults again", {}],  # drift check (heat, clocks) against the first line
]
const FILTERS := ["hard", "very low", "low", "medium", "high", "ultra"]
## [name, mini-map shown, map alone]. The map in its lively look.
const LAYOUTS := [
	["3D alone", false, false],
	["3D + mini-map", true, false],
	["map alone", false, true],
	["3D alone again", false, false],  # drift check against the first line
]

@onready var main: Node = get_parent()

var matrix := false
var levels := false
var layout := false
var busy := false
var play := false

var _t := 0.0  # wall-clock seconds since start (frame deltas are capped on slow frames)
var _start_usec := 0
var _last_usec := 0
var _frame_usec: PackedInt64Array = []
var _sums := {}
var _next_turn := 0.0
var _defaults := {}
var _config := -1
var _config_start := 0.0
var _measure_start := -1.0  # set once the warm-up of the current config is over
var _warmup_frames := 0
var _turned := false


func _ready() -> void:
	Engine.max_fps = 0  # the game's own cap would hide what the machine can do
	RenderingServer.viewport_set_measure_render_time(get_viewport().get_viewport_rid(), true)
	Input.warp_mouse(get_viewport().get_visible_rect().size / 2.0)
	_start_usec = Time.get_ticks_usec()
	if play:
		_play_header()
	elif busy:
		_busy_header()
	elif layout:
		_layout_header()
	elif matrix:
		_matrix_header()
	else:
		if levels:
			main.set_level_cut(true)
		print("bench: warming up %.0f s, then measuring %.0f s" % [WARMUP, DURATION])


func _process(_delta: float) -> void:
	var now := Time.get_ticks_usec()
	_t = (now - _start_usec) / 1e6
	if play:
		_play_step(now)
		return
	if busy:
		_busy_step(now)
		return
	if layout:
		_layout_step(now)
		return
	if matrix:
		_matrix_step(now)
		return
	_place_camera(_t / (WARMUP + DURATION) * TAU)
	if _t >= _next_turn:
		main.rig.rotate_step(1)
		if levels:
			main.step_level(-1)
		_next_turn += 2.5
	if _t >= WARMUP and _last_usec > 0:
		_frame_usec.append(now - _last_usec)
		_sample()
	_last_usec = now
	if _t >= WARMUP + DURATION:
		_report()
		get_tree().quit(0)


## Pans around the world centre and zooms in and out over one turn of `phase`.
func _place_camera(phase: float) -> void:
	var size: Vector3i = main.sim.world_size()
	main.rig.position = Vector3(size.x / 2.0 + 8.0 * cos(phase), size.y / 3.0, size.z / 2.0 + 8.0 * sin(phase))
	main.rig.set_zoom(38.0 + 20.0 * sin(phase * 2.0))


func _sample() -> void:
	var vp := get_viewport().get_viewport_rid()
	for entry in [
		["gpu_ms", RenderingServer.viewport_get_measured_render_time_gpu(vp)],
		["render_cpu_ms", RenderingServer.viewport_get_measured_render_time_cpu(vp)],
		["process_ms", Performance.get_monitor(Performance.TIME_PROCESS) * 1000.0],
		["sim_usec", float(main.sim_usec)],
		["hover_usec", float(main.hover_usec)],
		["draw_calls", Performance.get_monitor(Performance.RENDER_TOTAL_DRAW_CALLS_IN_FRAME)],
		["primitives", Performance.get_monitor(Performance.RENDER_TOTAL_PRIMITIVES_IN_FRAME)],
		["objects", Performance.get_monitor(Performance.RENDER_TOTAL_OBJECTS_IN_FRAME)],
	]:
		var s: Array = _sums.get(entry[0], [0.0, 0.0])
		_sums[entry[0]] = [s[0] + entry[1], maxf(s[1], entry[1])]


## [fps avg, 1% low fps, frame ms avg, sorted frame times] of the frames in _frame_usec.
func _frame_stats() -> Array:
	var n := _frame_usec.size()
	var total := 0
	for f in _frame_usec:
		total += f
	var sorted := _frame_usec.duplicate()
	sorted.sort()
	var worst := sorted.slice(n - maxi(1, n / 100))
	var worst_total := 0
	for f in worst:
		worst_total += f
	return [n / (total / 1e6), worst.size() / (worst_total / 1e6), total / 1000.0 / n, sorted]


func _report() -> void:
	var n := _frame_usec.size()
	var fs := _frame_stats()
	var sorted: PackedInt64Array = fs[3]
	var stat := func(key: String, fmt: String) -> String:
		return (fmt + " (max " + fmt + ")") % [_sums[key][0] / n, _sums[key][1]]
	var lines := [
		"bench: %d frames in %.1f s" % [n, fs[2] * n / 1000.0],
		"bench: fps avg %.1f, 1%% low %.1f; frame ms avg %.2f, p99 %.2f, max %.2f" % [
			fs[0], fs[1], fs[2], sorted[mini(n - 1, n * 99 / 100)] / 1000.0, sorted[n - 1] / 1000.0],
		"bench: gpu ms %s, render cpu ms %s, process ms %s" % [
			stat.call("gpu_ms", "%.2f"), stat.call("render_cpu_ms", "%.2f"), stat.call("process_ms", "%.2f")],
		"bench: sim advance us %s, hover pick us %s" % [
			stat.call("sim_usec", "%d"), stat.call("hover_usec", "%d")],
		"bench: draw calls %s, primitives %s, objects %s" % [
			stat.call("draw_calls", "%d"), stat.call("primitives", "%d"), stat.call("objects", "%d")],
		"bench: adapter %s (%s), %s" % [
			RenderingServer.get_video_adapter_name(), RenderingServer.get_video_adapter_vendor(),
			preload("res://perf_overlay.gd").setup_line()],
	]
	print("\n".join(lines))


func _matrix_header() -> void:
	var env: Environment = main.get_node("WorldEnvironment").environment
	var vp := get_viewport()
	_defaults = {
		ssao = env.ssao_enabled,
		split = main.get_node("Sun").directional_shadow_mode,
		size = ProjectSettings.get_setting("rendering/lights_and_shadows/directional_shadow/size"),
		filter = ProjectSettings.get_setting("rendering/lights_and_shadows/directional_shadow/soft_shadow_filter_quality"),
		msaa = vp.msaa_3d,
		scale = vp.scaling_3d_scale,
	}
	var seconds := CONFIGS.size() * (MATRIX_WARMUP + MATRIX_DURATION)  # more if under 10 fps
	print("matrix: adapter %s (%s), %s" % [RenderingServer.get_video_adapter_name(),
		RenderingServer.get_video_adapter_vendor(), preload("res://perf_overlay.gd").setup_line()])
	print("matrix: defaults %s; %d configs, %.0f s warm-up + %.0f s measured each, about %.0f s" % [
		_describe(_defaults), CONFIGS.size(), MATRIX_WARMUP, MATRIX_DURATION, seconds])
	if RenderingServer.get_current_rendering_method() == "mobile":
		print("matrix: Mobile does not support SSAO, so \"ssao on\" changes nothing here")
	print("matrix: %-20s %7s %7s %7s %8s %6s" % ["config", "fps", "1% low", "gpu ms", "frame ms", "frames"])


func _describe(c: Dictionary) -> String:
	return "SSAO %s, shadow %s, %d px, filter %s, MSAA %dx, 3D scale %.2f" % [
		"on" if c.ssao else "off", ["1 (ortho)", "2 splits", "4 splits"][c.split], c.size,
		FILTERS[c.filter], [1, 2, 4, 8][c.msaa], c.scale]


## Every config sees the same camera: still at the path start during warm-up, then one turn of
## the path with a quarter rotation halfway, rotated back once measured.
func _matrix_step(now: int) -> void:
	if _config < 0 or (_measure_start >= 0.0 and _t - _measure_start >= MATRIX_DURATION):
		if _config >= 0:
			_matrix_row()
			main.rig.rotate_step(-1)
		_config += 1
		if _config == CONFIGS.size():
			get_tree().quit(0)
			return
		_apply(CONFIGS[_config][1])
		_config_start = _t
		_measure_start = -1.0
		_warmup_frames = 0
		_frame_usec.clear()
		_sums.clear()
		_turned = false
	if _measure_start < 0.0:
		_warmup_frames += 1
		if _t - _config_start >= MATRIX_WARMUP and _warmup_frames > MATRIX_WARMUP_FRAMES:
			_measure_start = _t
	var s := 0.0 if _measure_start < 0.0 else (_t - _measure_start) / MATRIX_DURATION
	_place_camera(s * TAU)
	if s >= 0.5 and not _turned:
		main.rig.rotate_step(1)
		_turned = true
	if _measure_start >= 0.0 and _t > _measure_start:
		_frame_usec.append(now - _last_usec)
		_sample()
	_last_usec = now


func _apply(overrides: Dictionary) -> void:
	var c := _defaults.merged(overrides, true)
	var vp := get_viewport()
	main.get_node("WorldEnvironment").environment.ssao_enabled = c.ssao
	main.get_node("Sun").directional_shadow_mode = c.split
	RenderingServer.directional_shadow_atlas_set_size(c.size,
		ProjectSettings.get_setting("rendering/lights_and_shadows/directional_shadow/16_bits"))
	RenderingServer.directional_soft_shadow_filter_set_quality(c.filter)
	vp.msaa_3d = c.msaa
	vp.scaling_3d_scale = c.scale


func _matrix_row() -> void:
	var fs := _frame_stats()
	print("matrix: %-20s %7.1f %7.1f %7.2f %8.2f %6d" % [
		CONFIGS[_config][0], fs[0], fs[1], _sums.gpu_ms[0] / _frame_usec.size(), fs[2], _frame_usec.size()])


func _layout_header() -> void:
	RenderingServer.viewport_set_measure_render_time(main.minimap.view.get_viewport_rid(), true)
	# Over the 3D view, clear of the HUD.
	Input.warp_mouse(get_viewport().get_visible_rect().size * Vector2(0.75, 0.3))
	main.set_level_cut(true)
	print("layout: adapter %s (%s), %s" % [RenderingServer.get_video_adapter_name(),
		RenderingServer.get_video_adapter_vendor(), preload("res://perf_overlay.gd").setup_line()])
	print("layout: %d dwarves, level %d, camera still, map lively; %.0f s warm-up + %.0f s measured each" % [
		main.sim.dwarf_count(), main.sim.view_level(), MATRIX_WARMUP, MATRIX_DURATION])
	print("layout: %-24s %7s %7s %8s %8s %9s %9s %6s" % ["layout", "fps", "1% low", "frame ms",
		"main gpu", "map gpu", "map cpu", "frames"])


## One entry of LAYOUTS after the other, as _matrix_step.
func _layout_step(now: int) -> void:
	if _config < 0 or (_measure_start >= 0.0 and _t - _measure_start >= MATRIX_DURATION):
		if _config >= 0:
			_layout_row()
		_config += 1
		if _config == LAYOUTS.size():
			get_tree().quit(0)
			return
		var entry: Array = LAYOUTS[_config]
		main.set_minimap(entry[1])
		main.set_view_2d(entry[2])
		main.slice.lively = true
		_config_start = _t
		_measure_start = -1.0
		_warmup_frames = 0
		_frame_usec.clear()
		_sums.clear()
	if _measure_start < 0.0:
		_warmup_frames += 1
		if _t - _config_start >= MATRIX_WARMUP and _warmup_frames > MATRIX_WARMUP_FRAMES:
			_measure_start = _t
	if _measure_start >= 0.0 and _t > _measure_start:
		_frame_usec.append(now - _last_usec)
		_sample()
		var map: RID = main.minimap.view.get_viewport_rid()
		for entry in [["map_gpu_ms", RenderingServer.viewport_get_measured_render_time_gpu(map)],
				["map_cpu_ms", RenderingServer.viewport_get_measured_render_time_cpu(map)]]:
			var s: Array = _sums.get(entry[0], [0.0, 0.0])
			_sums[entry[0]] = [s[0] + entry[1], maxf(s[1], entry[1])]
	_last_usec = now


## The mini-map's times: none when it is not shown.
func _layout_row() -> void:
	var fs := _frame_stats()
	var n := _frame_usec.size()
	var map := ["-", "-"]
	if main.minimap.visible:
		map = ["%.2f" % (_sums.map_gpu_ms[0] / n), "%.2f" % (_sums.map_cpu_ms[0] / n)]
	print("layout: %-24s %7.1f %7.1f %8.2f %8.2f %9s %9s %6d" % [LAYOUTS[_config][0], fs[0], fs[1],
		fs[2], _sums.gpu_ms[0] / n, map[0], map[1], n])


var _play_centre := Vector3.ZERO


func _play_header() -> void:
	var down := 0
	for arg in OS.get_cmdline_user_args():
		if arg.begins_with("--down="):
			down = arg.trim_prefix("--down=").to_int()
	main.set_level_cut(true)
	if down > 0:
		main.step_level(-down)
	if "--eye" in OS.get_cmdline_user_args():
		main.eye.open(0)
	RenderingServer.viewport_set_measure_render_time(main.minimap.view.get_viewport_rid(), true)
	RenderingServer.viewport_set_measure_render_time(main.eye.view_rid(), true)
	_play_centre = Vector3(main.sim.dwarf_cell(0)) + Vector3(0.5, 0.0, 0.5)
	_play_centre.y = main.sim.view_level() + main.rig.FOLLOW_OFFSET.y
	print("play: world %s, %d dwarves, level %d, hour %.0f, zoom %.0f m, eye %s; warming up %.0f s, then measuring %.0f s" % [
		main.sim.world_size(), main.sim.dwarf_count(), main.sim.view_level(), main.daylight.held, main.rig.camera.size,
		"open" if main.eye.index >= 0 else "shut", PLAY_WARMUP, PLAY_DURATION])


func _play_step(now: int) -> void:
	_warmup_frames += 1
	if _warmup_frames == PLAY_WARMUP_FRAMES:
		_config_start = _t
	if _measure_start < 0.0 and _warmup_frames > PLAY_WARMUP_FRAMES and _t - _config_start >= PLAY_WARMUP:
		_measure_start = _t
	var phase := 0.0 if _measure_start < 0.0 else (_t - _measure_start) / PLAY_DURATION * TAU
	main.rig.position = _play_centre + PLAY_RADIUS * Vector3(cos(phase), 0.0, sin(phase))
	if _measure_start >= 0.0 and _t > _measure_start:
		_frame_usec.append(now - _last_usec)
		_sample()
		var views := {map_gpu_ms = main.minimap.view.get_viewport_rid()}
		if main.eye.drawing():
			views.eye_gpu_ms = main.eye.view_rid()
		for view: String in views:
			var ms := RenderingServer.viewport_get_measured_render_time_gpu(views[view])
			var s: Array = _sums.get(view, [0.0, 0.0])
			_sums[view] = [s[0] + ms, maxf(s[1], ms)]
	_last_usec = now
	if _measure_start >= 0.0 and _t - _measure_start >= PLAY_DURATION:
		_play_report()
		get_tree().quit(0)


func _play_report() -> void:
	var fs := _frame_stats()
	var sorted: PackedInt64Array = fs[3]
	var n := sorted.size()
	var mean := func(key: String) -> float: return _sums.get(key, [0.0])[0] / n
	var main_gpu: float = mean.call("gpu_ms")
	var map_gpu: float = mean.call("map_gpu_ms")
	var eye_gpu: float = mean.call("eye_gpu_ms")
	print("play: fps avg %.1f, 1%% low %.1f; frame ms p50 %.2f, p99 %.2f; render cpu ms %.2f, sim advance us %d" % [
		fs[0], fs[1], sorted[n / 2] / 1000.0, sorted[n * 99 / 100] / 1000.0, mean.call("render_cpu_ms"), mean.call("sim_usec")])
	print("play: gpu ms per frame %.2f = main %.2f + mini-map %.2f + eye %.2f; draw calls %d, primitives %d" % [
		main_gpu + map_gpu + eye_gpu, main_gpu, map_gpu, eye_gpu, mean.call("draw_calls"), mean.call("primitives")])
	print("play: adapter %s, %s" % [RenderingServer.get_video_adapter_name(), preload("res://perf_overlay.gd").setup_line()])


func _busy_header() -> void:
	main.set_minimap(true)
	main.set_level_cut(true)
	main.slice.lively = true
	# Over the 3D view, clear of the HUD.
	Input.warp_mouse(get_viewport().get_visible_rect().size * Vector2(0.75, 0.3))
	var sim: Node = main.sim
	var at: Vector3i = sim.dwarf_cell(0)
	var floor := at + Vector3i.DOWN
	var said := []
	for order in [["dig_down", floor + Vector3i(-12, 0, -12), floor + Vector3i(12, 0, 12)],
			["fell", floor + Vector3i(-30, 0, -30), floor + Vector3i(30, 0, 30)]]:
		sim.set_tool(main.tool_index(order[0]))
		said.append(sim.order_area(order[1], order[2]).text)
	said.append(sim.stockpile(floor + Vector3i(14, 0, -3), floor + Vector3i(19, 0, 3)).text)
	sim.set_tool(main.tool_index("dig"))
	main.markers._refresh_markers()
	print("busy: world %s, %d dwarves, level %d; %s" % [sim.world_size(), sim.dwarf_count(),
		sim.view_level(), "; ".join(said)])
	print("busy: warming up %.0f s, then measuring %.0f s" % [BUSY_WARMUP, BUSY_DURATION])


## [process, crowns, map draw, whole frame] in microseconds, per measured frame.
var _busy := [PackedInt64Array(), PackedInt64Array(), PackedInt64Array(), PackedInt64Array()]
var _busy_measuring := false


func _busy_step(now: int) -> void:
	if _t < BUSY_WARMUP:
		return
	if not _busy_measuring:
		_busy_measuring = true
		print("busy: measuring")
		_last_usec = Time.get_ticks_usec()  # what it takes to tell it is not a frame's
		return  # this frame's numbers are the warm-up's
	_busy[0].append(main.process_usec)
	_busy[1].append(main.crowns_usec)
	_busy[2].append(main.slice.draw_usec)
	_busy[3].append(now - _last_usec)
	_last_usec = now
	if _t >= BUSY_WARMUP + BUSY_DURATION:
		print("busy: done")
		var n: int = _busy[0].size()
		print("busy: %d frames, %d ticks run, %d tasks left" % [n, main.sim.tick_count(),
			main.sim.designated_blocks().size()])
		for i in 4:
			var sorted: PackedInt64Array = _busy[i].duplicate()
			sorted.sort()
			var total := 0
			for v in sorted:
				total += v
			print("busy: %-14s ms mean %.2f, p50 %.2f, p95 %.2f, max %.2f" % [
				["main _process", "_thin_crowns", "map draw", "whole frame"][i], total / 1000.0 / n, sorted[n / 2] / 1000.0,
				sorted[n * 95 / 100] / 1000.0, sorted[n - 1] / 1000.0])
		get_tree().quit(0)
