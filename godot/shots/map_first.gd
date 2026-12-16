extends RefCounted
## Shots 40a to 40h, the map-first layout (a prototype, main.map_first; `--map-first-only` runs it
## alone), last of the run, on a new game of the seed-42 world with 4 dwarves, free time off, on
## the dwarves' level, the map on the meadow west of the mountain. The small inset (40a), the wheel
## over it zooming the inset only and a click on it ordering nothing; a map hover on the mountain's
## west face, its box in the inset (40b); a dig drag on the meadow, mid-drag with its box in the
## inset (40c), then the orders' markers there (40d); V to the large inset with the hover (40e);
## a level down on the map, the inset's cut following (40f); the map panned, the inset gliding
## after it without overshoot; V to hidden (the 3D view not drawn) and back to small, in the
## lively look, the hover and the F3 readout on (40g); a middle drag over the inset panning the map,
## Q over it turning the 3D camera, not the level; Tab to the full-screen 3D view with its tools
## (40h) and back. Each shot fails when the inset touches the help, level line, legend, tool bar,
## journal or message.

const ShotKit := preload("res://shots/kit.gd")
## The dwarves' level (area.gd).
const LEVEL := 7
## The map's centre (cells x, z) and zoom.
const CENTRE := Vector2(20.0, 22.0)
const MAP_ZOOM := 3.0
## The hovered cell: the mountain's west face, rock on the level.
const HOVER := Vector2i(22, 21)
## The drag's corner cells on the meadow's floor (area.gd's PIT).
const PIT := [Vector2i(14, 18), Vector2i(17, 20)]
## Wheel notches over the inset: 24 m of view height to about 14 (camera_rig.gd ZOOM_STEP).
const INSET_NOTCHES := 4

var kit: ShotKit
var main: Node3D


func _init(shot_kit: ShotKit) -> void:
	kit = shot_kit
	main = kit.main


func run() -> bool:
	if main.sim.seed != 42:
		return kit.fail("map-first shots: made for seed 42, not %d" % main.sim.seed)
	main.sim.set_dwarf_count(4)
	main.sim.set_free_time(false)
	main.add_dwarf_views()
	main._refresh_markers()
	main.slice.lively = false
	main.rig.follow = null
	main.sim.set_view_level(LEVEL)
	main.map_first = true
	main.set_view_2d(true)
	_look_at(CENTRE)  # after the switch, which centres the map on the 3D view
	main.set_inset(1)
	main.journal.tell("Shots: the journal, beside the inset")
	await kit.park_mouse()
	if not await kit.pick_tool(KEY_1):
		return false
	return await _small() and await _hover_and_drag() and await _large() and await _pan() \
		and await _inset_input() and await _tab()


## The small inset on the map's centre and level, then the wheel and a click over it.
func _small() -> bool:
	await kit.seconds(1.0)
	var at := Vector2(main.rig.position.x, main.rig.position.z)
	print("map_first small inset=%s rig=%s level_mode=%s disable_3d=%s" % [main.inset.get_global_rect(),
		main.rig.position, main.world.level_mode(), main.get_viewport().disable_3d])
	if not main.inset.visible or not main.world.level_mode() or not main.get_viewport().disable_3d:
		return kit.fail("map-first shots: no inset, or no level cut in it, or the 3D drawn full screen")
	if at.distance_to(CENTRE) > 0.05 or absf(main.rig.position.y - (LEVEL + 0.6)) > 0.05:
		return kit.fail("map-first shots: the inset looks at %s, not the map's centre %s on level %d" % [
			main.rig.position, CENTRE, LEVEL])
	if not await _shot("40a_map_first_small"):
		return false
	var middle: Vector2 = main.inset.get_global_rect().get_center()
	kit.hover(middle)
	await kit.seconds(0.3)
	var map_zoom: float = main.map_camera.zoom.x
	var size: float = main.camera.size
	for i in INSET_NOTCHES:
		_button(middle, MOUSE_BUTTON_WHEEL_UP)
		await kit.node.get_tree().process_frame
	var before: int = main.sim.designated_blocks().size()
	kit.click(middle)
	await kit.seconds(0.3)
	print("map_first wheel_over_inset camera_size=%.1f->%.1f map_zoom=%.2f->%.2f hover=%s orders=%d->%d" % [
		size, main.camera.size, map_zoom, main.map_camera.zoom.x, main.hover.hit, before,
		main.sim.designated_blocks().size()])
	if main.camera.size >= size - 1.0 or main.map_camera.zoom.x != map_zoom:
		return kit.fail("map-first shots: the wheel over the inset does not zoom it alone")
	if main.hover.hit or main.sim.designated_blocks().size() != before:
		return kit.fail("map-first shots: the inset takes a hover or an order")
	return true


## A map hover and a dig drag, their boxes in the inset; the drag's orders and their markers.
func _hover_and_drag() -> bool:
	kit.hover(_cell_on_screen(HOVER))
	await kit.seconds(0.5)
	print("map_first hover block=%s highlight=%s at %s" % [main.hover.get("block"),
		main.highlight.visible, main.highlight.position])
	if not main.hover.hit or Vector2i(main.hover.block.x, main.hover.block.z) != HOVER \
			or not main.highlight.visible or main.highlight.mesh != main._highlight_box \
			or Vector2(main.highlight.position.x, main.highlight.position.z).distance_to(Vector2(HOVER) + Vector2(0.5, 0.5)) > 0.01:
		return kit.fail("map-first shots: the map's hover on %s has no box over it in the inset" % HOVER)
	if not await _shot("40b_map_first_hover"):
		return false
	var a := _cell_on_screen(PIT[0])
	var b := _cell_on_screen(PIT[1])
	kit.hover(a)
	await kit.seconds(0.2)
	_button(a, MOUSE_BUTTON_LEFT, true)
	await kit.seconds(0.2)
	kit.hover(b)
	await kit.seconds(0.4)
	var box: Vector3 = main.highlight.scale * (main._drag_box as BoxMesh).size
	print("map_first drag highlight=%s mesh_is_drag_box=%s box=%s at %s say='%s'" % [main.highlight.visible,
		main.highlight.mesh == main._drag_box, box, main.highlight.position, main.message.text])
	if not main.highlight.visible or main.highlight.mesh != main._drag_box:
		return kit.fail("map-first shots: the map's drag shows no preview box in the inset")
	if not await _shot("40c_map_first_drag"):
		return false
	_button(b, MOUSE_BUTTON_LEFT, false)
	await kit.seconds(0.3)
	var ordered: int = main.sim.designated_blocks().size()
	var cells: int = (PIT[1].x - PIT[0].x + 1) * (PIT[1].y - PIT[0].y + 1)
	await kit.park_mouse()
	print("map_first drag_released ordered=%d cells=%d markers=%d" % [ordered, cells,
		main.get_node("Markers").get_child_count()])
	if ordered != cells or main.get_node("Markers").get_child_count() != ordered:
		return kit.fail("map-first shots: %d orders of %d cells, %d markers in 3D" % [ordered, cells,
			main.get_node("Markers").get_child_count()])
	return await _shot("40d_map_first_queued")


## V to the large inset, the hover on; a level down on the map.
func _large() -> bool:
	kit.key(KEY_V)
	await kit.seconds(0.4)
	var view: Vector2 = main.get_viewport().get_visible_rect().size
	print("map_first large inset=%s" % main.inset.get_global_rect())
	if main.inset_size != 2 or absf(main.inset.size.x - 4.0 - view.x / 2.0) > 1.0:
		return kit.fail("map-first shots: V does not make the inset half the view wide (%s)" % main.inset.size)
	kit.hover(_cell_on_screen(HOVER))
	await kit.seconds(0.5)
	if not main.highlight.visible:
		return kit.fail("map-first shots: no hover box in the large inset")
	if not await _shot("40e_map_first_large"):
		return false
	kit.key(KEY_PAGEDOWN)
	await kit.seconds(1.0)
	print("map_first level_down level=%d cut=%.2f rig_y=%.3f" % [main.sim.view_level(),
		main.world.cut_height(), main.rig.position.y])
	if main.sim.view_level() != LEVEL - 1 or not main.world.level_mode() \
			or absf(main.rig.position.y - (LEVEL - 1 + 0.6)) > 0.02:
		return kit.fail("map-first shots: the inset's cut does not follow the map one level down")
	return await _shot("40f_map_first_level_down")


## The map panned: the inset glides after it, every frame closer, never past it; then the map
## panned by a key, the inset following; the lively look.
func _pan() -> bool:
	var target := CENTRE + Vector2(6.0, 0.0)
	_look_at(target)
	var xs: Array[float] = []
	for i in 40:
		await kit.node.get_tree().process_frame
		xs.append(main.rig.position.x)
	var steady := true
	for i in range(1, xs.size()):
		steady = steady and xs[i] >= xs[i - 1] - 1e-4 and xs[i] <= target.x + 1e-4
	print("map_first pan rig_x %s" % ", ".join(xs.map(func(x): return "%.2f" % x)))
	if not steady or absf(xs[-1] - target.x) > 0.05:
		return kit.fail("map-first shots: the inset does not glide steadily to the panned map")
	await kit.hold_key(KEY_D, KEY_D)
	await kit.seconds(1.0)
	var centre: Vector2 = main.map_camera.position / main.slice.cell_size()
	print("map_first key_pan map=%s rig=%s" % [centre, main.rig.position])
	if centre.x <= target.x + 0.5 or Vector2(main.rig.position.x, main.rig.position.z).distance_to(centre) > 0.05:
		return kit.fail("map-first shots: the inset does not follow a key pan of the map")
	_look_at(CENTRE)
	kit.key(KEY_V)
	await kit.seconds(0.3)
	print("map_first hidden inset=%s rig_processing=%s disable_3d=%s" % [main.inset.visible,
		main.rig.can_process(), main.get_viewport().disable_3d])
	if main.inset.visible or main.rig.can_process() or not main.get_viewport().disable_3d:
		return kit.fail("map-first shots: V does not hide the inset and stop the 3D view")
	kit.key(KEY_V)
	kit.key(KEY_F6)
	kit.key(KEY_F3)
	kit.hover(_cell_on_screen(HOVER))
	await kit.seconds(1.0)
	if main.inset_size != 1 or not main.slice.lively or not main.highlight.visible:
		return kit.fail("map-first shots: V does not bring the small inset back, or F6 the lively look")
	var shot := await _shot("40g_map_first_lively")
	kit.key(KEY_F3)
	return shot


## Over the inset: a middle drag pans the map with the 3D view, Q turns the 3D camera and leaves
## the level alone.
func _inset_input() -> bool:
	var middle: Vector2 = main.inset.get_global_rect().get_center()
	kit.hover(middle)
	await kit.seconds(0.2)
	var map_at: Vector2 = main.map_camera.position
	var motion := InputEventMouseMotion.new()
	motion.position = middle
	motion.global_position = middle
	motion.relative = Vector2(-60, 0)
	motion.button_mask = MOUSE_BUTTON_MASK_MIDDLE
	Input.parse_input_event(motion)
	await kit.seconds(0.2)
	var moved: Vector2 = (main.map_camera.position - map_at) / main.slice.cell_size()
	var level: int = main.sim.view_level()
	var yaw: int = main.rig._yaw_step
	kit.key(KEY_Q)
	await kit.seconds(0.5)
	print("map_first inset_input map_moved=%s yaw_step=%d->%d level=%d->%d" % [moved,
		yaw, main.rig._yaw_step, level, main.sim.view_level()])
	if moved.length() < 1.0:
		return kit.fail("map-first shots: a middle drag over the inset does not pan the map")
	if main.rig._yaw_step != yaw - 1 or main.sim.view_level() != level:
		return kit.fail("map-first shots: Q over the inset does not turn the 3D camera alone")
	kit.key(KEY_E)
	await kit.seconds(0.4)
	return true


## Tab to the full-screen 3D view, its tools and level cut; Tab back to the map and its inset.
func _tab() -> bool:
	_look_at(CENTRE)
	await kit.park_mouse()
	kit.key(KEY_TAB)
	await kit.seconds(0.8)
	print("map_first tab view_2d=%s inset=%s disable_3d=%s steered=%s" % [main.view_2d,
		main.inset.visible, main.get_viewport().disable_3d, main.rig.steered])
	if main.view_2d or main.inset.visible or main.get_viewport().disable_3d or main.rig.steered \
			or not main.help.text.contains("Tab: map with 3D inset"):
		return kit.fail("map-first shots: Tab does not give the full-screen 3D view with its tools")
	await kit.shot("40h_map_first_tab_3d")
	kit.key(KEY_TAB)
	await kit.seconds(0.5)
	if not main.view_2d or not main.inset.visible:
		return kit.fail("map-first shots: Tab does not come back to the map and its inset")
	main.slice.lively = false
	main.map_first = false
	main.set_view_2d(false)
	main.set_level_cut(false)
	return true


## A shot, failing first when the inset touches the HUD.
func _shot(name: String) -> bool:
	var inset: Rect2 = main.inset.get_global_rect()
	for c in [main.help, main.level_label, main.map_legend, main.tools, main.journal, main.message]:
		if c.visible and c.get_global_rect().intersects(inset):
			return kit.fail("map-first shots: %s, the inset %s covers %s %s" % [name, inset, c.name,
				c.get_global_rect()])
	await kit.shot(name)
	return true


## The map camera on cell coordinates `at` (x, z; cell centres at .5), at MAP_ZOOM.
func _look_at(at: Vector2) -> void:
	main.map_camera.position = at * main.slice.cell_size()
	main.map_camera.set_zoom_level(MAP_ZOOM)


## Where cell `c` (x, z) of the map is on screen: its centre.
func _cell_on_screen(c: Vector2i) -> Vector2:
	var local: Vector2 = (Vector2(c) + Vector2(0.5, 0.5)) * main.slice.cell_size()
	return main.slice.get_global_transform_with_canvas() * local


## A mouse button pressed (`down`) or released at `pos`; a wheel notch is pressed and released.
func _button(pos: Vector2, button: MouseButton, down := true) -> void:
	for pressed in ([true, false] if button != MOUSE_BUTTON_LEFT else [down]):
		var ev := InputEventMouseButton.new()
		ev.button_index = button
		ev.pressed = pressed
		ev.position = pos
		ev.global_position = pos
		Input.parse_input_event(ev)
