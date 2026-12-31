extends CanvasLayer
## F3 performance readout from Godot's built-in monitors, plus the bridge's own timings
## (`sim_usec`, `hover_usec` on main.gd; the map's draw, `TerrierSlice.draw_usec`, and the
## mini-map's own render times, and those of what a dwarf sees, a drawing: the frame's GPU and render CPU are the main view's).
## Refreshed four times a second.

const REFRESH := 0.25
const GameSpeed := preload("res://game_speed.gd")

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
		RenderingServer.viewport_set_measure_render_time(main.minimap.view.get_viewport_rid(), visible)
		RenderingServer.viewport_set_measure_render_time(main.eye.view_rid(), visible)
		_since = REFRESH


func _process(delta: float) -> void:
	if not visible:
		return
	_since += GameSpeed.real(delta)  # refreshed while paused too
	if _since < REFRESH:
		return
	_since = 0.0
	var vp := get_viewport().get_viewport_rid()
	var fps := Performance.get_monitor(Performance.TIME_FPS)
	var map_line := ""
	if main.minimap.visible:
		var map: RID = main.minimap.view.get_viewport_rid()
		map_line = "mini-map %dx%d: draw %d us, GPU %.1f ms   render CPU %.1f ms\n" % [main.minimap.view.size.x,
			main.minimap.view.size.y, main.slice.draw_usec, RenderingServer.viewport_get_measured_render_time_gpu(map),
			RenderingServer.viewport_get_measured_render_time_cpu(map)]
	var eye_line := ""
	if main.eye.visible:
		var seen: RID = main.eye.view_rid()
		eye_line = "dwarf's eyes: not drawn, he sleeps\n" if main.eye.lids >= 1.0 else "dwarf's eyes %dx%d, at most %d a second: GPU %.1f ms   render CPU %.1f ms\n" % [main.eye.view_size().x,
			main.eye.view_size().y, roundi(1.0 / main.eye.INTERVAL), RenderingServer.viewport_get_measured_render_time_gpu(seen),
			RenderingServer.viewport_get_measured_render_time_cpu(seen)]
	_label.text = "\n".join([
		"FPS %d   frame %.1f ms   GPU %.1f ms   render CPU %.1f ms" % [
			fps, 1000.0 / maxf(fps, 1.0),
			RenderingServer.viewport_get_measured_render_time_gpu(vp),
			RenderingServer.viewport_get_measured_render_time_cpu(vp)],
		"process %.1f ms   sim advance %d us   hover pick %d us   view %s" % [
			Performance.get_monitor(Performance.TIME_PROCESS) * 1000.0, main.sim_usec, main.hover_usec,
			"2D map (draw %d us, %s)" % [main.slice.draw_usec, "lively" if main.slice.lively else "plain"]
				if main.view_2d else "3D"],
		map_line + eye_line +
		"draw calls %d   primitives %d   objects %d" % [
			Performance.get_monitor(Performance.RENDER_TOTAL_DRAW_CALLS_IN_FRAME),
			Performance.get_monitor(Performance.RENDER_TOTAL_PRIMITIVES_IN_FRAME),
			Performance.get_monitor(Performance.RENDER_TOTAL_OBJECTS_IN_FRAME)],
		setup_line(),
		RenderingServer.get_video_adapter_name(),
	])


## Puts the readout's top left at `at`, wrapped to `width` (0: unwrapped); main.gd's _layout_hud
## calls it every frame.
func place(at: Vector2, width: float) -> void:
	_label.position = at
	_label.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART if width > 0.0 else TextServer.AUTOWRAP_OFF
	_label.custom_minimum_size.x = width
	_label.size = Vector2.ZERO


## Where the readout is on screen; empty while it is off.
func rect() -> Rect2:
	return _label.get_global_rect() if visible else Rect2()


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
