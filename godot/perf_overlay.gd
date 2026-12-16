extends CanvasLayer
## F3 performance readout from Godot's built-in monitors, plus the bridge's own timings
## (`sim_usec`, `hover_usec` on main.gd; on the map, its draw, `TerrierSlice.draw_usec`, and the
## map-first layout's 3D inset's own render times: the frame's GPU and render CPU are the main
## view's).
## Refreshed four times a second.

const REFRESH := 0.25

@onready var main: Node = get_parent()

var _label: Label
var _since := 0.0


func _ready() -> void:
	layer = 10
	_label = Label.new()
	_label.position = Vector2(12, 88)
	_label.add_theme_font_size_override("font_size", 14)
	_label.add_theme_color_override("font_color", Color("f4f1ea"))
	_label.add_theme_color_override("font_outline_color", Color(0, 0, 0, 0.8))
	_label.add_theme_constant_override("outline_size", 5)
	add_child(_label)
	visible = false


func _unhandled_input(event: InputEvent) -> void:
	if event is InputEventKey and event.pressed and not event.echo and event.physical_keycode == KEY_F3:
		visible = not visible
		RenderingServer.viewport_set_measure_render_time(get_viewport().get_viewport_rid(), visible)
		RenderingServer.viewport_set_measure_render_time(main.inset_view.get_viewport_rid(), visible)
		_since = REFRESH


func _process(delta: float) -> void:
	if not visible:
		return
	_since += delta
	if _since < REFRESH:
		return
	_since = 0.0
	var vp := get_viewport().get_viewport_rid()
	var fps := Performance.get_monitor(Performance.TIME_FPS)
	var inset_line := ""
	if main.inset.visible:
		var inset: RID = main.inset_view.get_viewport_rid()
		inset_line = "3D inset %dx%d: GPU %.1f ms   render CPU %.1f ms\n" % [main.inset_view.size.x,
			main.inset_view.size.y, RenderingServer.viewport_get_measured_render_time_gpu(inset),
			RenderingServer.viewport_get_measured_render_time_cpu(inset)]
	# Under the level line, which the map-first layout's third help line pushes down.
	_label.position.y = maxf(88.0, main.level_label.get_global_rect().end.y + 4.0) \
		if main.view_2d and main.map_first else 88.0
	_label.text = "\n".join([
		"FPS %d   frame %.1f ms   GPU %.1f ms   render CPU %.1f ms" % [
			fps, 1000.0 / maxf(fps, 1.0),
			RenderingServer.viewport_get_measured_render_time_gpu(vp),
			RenderingServer.viewport_get_measured_render_time_cpu(vp)],
		"process %.1f ms   sim advance %d us   hover pick %d us   view %s" % [
			Performance.get_monitor(Performance.TIME_PROCESS) * 1000.0, main.sim_usec, main.hover_usec,
			"2D map (draw %d us, %s)" % [main.slice.draw_usec, "lively" if main.slice.lively else "plain"]
				if main.view_2d else "3D"],
		inset_line +
		"draw calls %d   primitives %d   objects %d" % [
			Performance.get_monitor(Performance.RENDER_TOTAL_DRAW_CALLS_IN_FRAME),
			Performance.get_monitor(Performance.RENDER_TOTAL_PRIMITIVES_IN_FRAME),
			Performance.get_monitor(Performance.RENDER_TOTAL_OBJECTS_IN_FRAME)],
		setup_line(),
		RenderingServer.get_video_adapter_name(),
	])


## Renderer, driver, resolution and quality settings in effect (shared with bench.gd).
static func setup_line() -> String:
	var tree := Engine.get_main_loop() as SceneTree
	var vp := tree.root
	var env := (tree.current_scene.get_node("WorldEnvironment") as WorldEnvironment).environment
	return "%s / %s %s, extension %s, window %s (screen scale %.2f), 3D scale %.2f, MSAA %dx, SSAO %s, shadows %d px, vsync %s" % [
		RenderingServer.get_current_rendering_method(),
		RenderingServer.get_current_rendering_driver_name(),
		RenderingServer.get_video_adapter_api_version(),
		TerrierSim.build_profile(),
		vp.get_visible_rect().size,
		DisplayServer.screen_get_scale(),
		vp.scaling_3d_scale,
		[1, 2, 4, 8][vp.msaa_3d],
		"on" if env.ssao_enabled else "off",
		ProjectSettings.get_setting("rendering/lights_and_shadows/directional_shadow/size"),
		["off", "on", "adaptive", "mailbox"][DisplayServer.window_get_vsync_mode()],
	]
