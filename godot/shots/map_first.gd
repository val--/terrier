extends RefCounted
## Shots 40a to 40l, the map-first layout (a prototype, main.map_first; `--map-first-only` runs it
## alone), last of the run, on a new game of the seed-42 world with 4 dwarves, free time off, on
## the dwarves' level, the map on the meadow west of the mountain, at the window's size (1280 x
## 720, or Godot's `--resolution`). The small inset top right (40a), the wheel over it zooming the
## map and the inset together (one zoom, main.gd `_link_zoom`) and a click on it ordering nothing;
## a map hover on the mountain's west face, its box in the inset (40b); a dig drag on the meadow,
## mid-drag with its box in the inset (40c), then the orders' markers there (40d). V to the split
## (the game's start): the map in the left part, centred there at any zoom, the 3D view upper right,
## the journal under it (main.gd SPLIT_RIGHT, SPLIT_3D), the hover in both (40e); a dig drag
## mid-drag with its box in 3D (40f), released over the 3D view: dropped, no order; a level down on
## the map, the 3D cut following (40g); K showing the legend there (40m); the map panned, the 3D
## view gliding after it without overshoot. V to hidden (the 3D view not drawn, 40h), K showing the
## legend (40i; fails unless 8 px clear of the level line and of the tool bar's tip room); V to the
## small inset, in the lively look, the hover and the F3 readout on (40j); a middle drag over the
## inset panning the map, Q over it turning the 3D camera, not the level; Tab to the full-screen 3D
## view, its tool bar greyed under its look-only line (40k), and back. Last, V to the split and a
## new game of 50 dwarves on free time, lively: a north-south chat framed in the map part's top
## right corner, where its sign has no room above (the view's top edge) nor east (the 3D view), so
## it goes west, inside the map part (40l). In every 3D view state the 3D view keeps the map's zoom
## (`_linked`). Each shot fails when two parts of the HUD overlap, or one covers the 3D view or
## leaves the window. layout.gd checks the default screen and the zoom step by step.

const ShotKit := preload("res://shots/kit.gd")
## The dwarves' level (area.gd).
const LEVEL := 7
## The map's centre (cells x, z) and zoom.
const CENTRE := Vector2(20.0, 22.0)
const MAP_ZOOM := 3.0
## The hovered cell: the mountain's west face, rock on the level.
const HOVER := Vector2i(22, 21)
## The drag's corner cells on the meadow's floor (area.gd's PIT), and the split's drag's.
const PIT := [Vector2i(14, 18), Vector2i(17, 20)]
const SPLIT_PIT := [Vector2i(14, 24), Vector2i(16, 25)]
## Wheel notches over the inset (camera_rig.gd and map_camera.gd ZOOM_STEP: x1.75).
const INSET_NOTCHES := 4
## The chat: dwarves, the map's zoom on it.
const CROWD := 50
const CHAT_ZOOM := 7.0

## The map's start zoom (main.tscn).
const DEFAULT_MAP_ZOOM := 1.7

var kit: ShotKit
var main: Node3D


func _init(shot_kit: ShotKit) -> void:
	kit = shot_kit
	main = kit.main


func run() -> bool:
	if main.sim.seed != 42:
		return kit.fail("map-first shots: made for seed 42, not %d" % main.sim.seed)
	print("map_first window %s" % main.get_viewport().get_visible_rect().size)
	main.sim.set_dwarf_count(4)
	main.sim.set_free_time(false)
	main.add_dwarf_views()
	main._refresh_markers()
	main.slice.lively = false
	main.rig.follow = null
	main.sim.set_view_level(LEVEL)
	main.map_first = true
	main.legend_on = false  # a normal map-first start: no legend, K shows it
	main.set_view_2d(true)
	_look_at(CENTRE)  # after the switch, which centres the map on the 3D view
	main.set_inset(main.INSET_SMALL)
	main.journal.tell("Shots: the journal, beside the inset")
	await kit.park_mouse()
	if not await kit.pick_tool("dig"):
		return false
	return await _small() and await _hover_and_drag() and await _split() and await _pan() \
		and await _hidden_and_legend() and await _inset_input() and await _tab() and await _chat()


## The small inset top right on the map's centre and level, then the wheel and a click over it.
func _small() -> bool:
	await kit.seconds(1.0)
	var at := Vector2(main.rig.position.x, main.rig.position.z)
	var view: Vector2 = main.get_viewport().get_visible_rect().size
	var inset: Rect2 = main.inset.get_global_rect()
	print("map_first small inset=%s rig=%s level_mode=%s disable_3d=%s" % [inset,
		main.rig.position, main.world.level_mode(), main.get_viewport().disable_3d])
	if not main.inset.visible or not main.world.level_mode() or not main.get_viewport().disable_3d:
		return kit.fail("map-first shots: no inset, or no level cut in it, or the 3D drawn full screen")
	if absf(inset.end.x - (view.x - 12.0)) > 1.0 or absf(inset.position.y - 8.0) > 1.0 \
			or absf(inset.size.x - 4.0 - view.x / 3.0) > 1.0:
		return kit.fail("map-first shots: the small inset is not a third wide in the top right corner")
	if at.distance_to(CENTRE) > 0.05 or absf(main.rig.position.y - (LEVEL + 0.6)) > 0.05:
		return kit.fail("map-first shots: the inset looks at %s, not the map's centre %s on level %d" % [
			main.rig.position, CENTRE, LEVEL])
	if main.legend_on or main.map_legend.visible:
		return kit.fail("map-first shots: the legend is on at the start")
	if not await _shot("40a_map_first_small"):
		return false
	var middle: Vector2 = inset.get_center()
	kit.hover(middle)
	await kit.seconds(0.3)
	var map_zoom: float = main.map_camera.zoom.x
	var size: float = main.camera.size
	if not _linked("small inset"):
		return false
	for i in INSET_NOTCHES:
		_button(middle, MOUSE_BUTTON_WHEEL_UP)
		await kit.node.get_tree().process_frame
	var before: int = main.sim.designated_blocks().size()
	kit.click(middle)
	await kit.seconds(0.3)
	print("map_first wheel_over_inset camera_size=%.1f->%.1f map_zoom=%.2f->%.2f hover=%s orders=%d->%d" % [
		size, main.camera.size, map_zoom, main.map_camera.zoom.x, main.hover.hit, before,
		main.sim.designated_blocks().size()])
	var steps: float = pow(main.map_camera.ZOOM_STEP, INSET_NOTCHES)
	if absf(main.map_camera.zoom.x / map_zoom / steps - 1.0) > 0.001 or not _linked("small inset, zoomed"):
		return kit.fail("map-first shots: the wheel over the inset does not zoom the map and the inset together")
	if main.hover.hit or main.sim.designated_blocks().size() != before:
		return kit.fail("map-first shots: the inset takes a hover or an order")
	main.map_camera.set_zoom_level(MAP_ZOOM)
	return true


## A map hover and a dig drag, their boxes in the inset; the drag's orders and their markers.
func _hover_and_drag() -> bool:
	if not await _hover_shows(HOVER, "40b_map_first_hover"):
		return false
	if not await _drag_shows(PIT, "40c_map_first_drag"):
		return false
	var b := _cell_on_screen(PIT[1])
	var before: int = main.sim.designated_blocks().size()
	_button(b, MOUSE_BUTTON_LEFT, false)
	await kit.seconds(0.3)
	var ordered: int = main.sim.designated_blocks().size() - before
	var cells: int = (PIT[1].x - PIT[0].x + 1) * (PIT[1].y - PIT[0].y + 1)
	await kit.park_mouse()
	print("map_first drag_released ordered=%d cells=%d markers=%d" % [ordered, cells,
		main.get_node("Markers").get_child_count()])
	if ordered != cells or main.get_node("Markers").get_child_count() != ordered:
		return kit.fail("map-first shots: %d orders of %d cells, %d markers in 3D" % [ordered, cells,
			main.get_node("Markers").get_child_count()])
	return await _shot("40d_map_first_queued")


## V to the split: the 3D view upper right, the journal under it; the map in the left part,
## centred there (after a zoom too), the lively look's view bounds that part; the 3D view on the
## map's centre, at its zoom. A hover and a drag, in 3D too; the drag released over the 3D view
## orders nothing. A level down. The legend.
func _split() -> bool:
	kit.key(KEY_V)
	await kit.seconds(1.0)
	var view: Vector2 = main.get_viewport().get_visible_rect().size
	var map: Rect2 = main._map_rect()
	var inset: Rect2 = main.inset.get_global_rect()
	var centre: Vector2 = main.slice.get_global_transform_with_canvas() * main.map_camera.position
	print("map_first split map=%s view_rect=%s 3d=%s map_centre_at=%s rig=%s" % [map,
		main.slice.view_rect, inset, centre, main.rig.position])
	if main.inset_size != main.INSET_SPLIT or not main.inset.visible:
		return kit.fail("map-first shots: V does not go from the small inset to the split")
	var column := view.x - floorf(view.x * (1.0 - main.SPLIT_RIGHT))
	if map.size.x != view.x - column or map.size.y != view.y \
			or not inset.is_equal_approx(Rect2(map.end.x, 0.0, column, floorf(view.y * main.SPLIT_3D))):
		return kit.fail("map-first shots: the split is not the map left, the 3D view upper right (%s, %s)" % [map, inset])
	if not main.slice.view_rect.is_equal_approx(map):
		return kit.fail("map-first shots: the map's view bounds %s are not its part %s" % [main.slice.view_rect, map])
	if centre.distance_to(map.get_center()) > 1.0:
		return kit.fail("map-first shots: the map's centre is at %s, not its part's centre %s" % [centre, map.get_center()])
	if Vector2(main.rig.position.x, main.rig.position.z).distance_to(CENTRE) > 0.05:
		return kit.fail("map-first shots: the split's 3D view looks at %s, not the map's centre" % main.rig.position)
	# The legend is still off in the split, the 3D view at the map's zoom.
	if main.legend_on or main.map_legend.visible:
		return kit.fail("map-first shots: the split does not hide the legend")
	if not _linked("split"):
		return false
	_button(map.get_center(), MOUSE_BUTTON_WHEEL_DOWN)
	await kit.seconds(0.2)
	centre = main.slice.get_global_transform_with_canvas() * main.map_camera.position
	print("map_first split zoomed=%.2f map_centre_at=%s" % [main.map_camera.zoom.x, centre])
	if centre.distance_to(map.get_center()) > 1.0:
		return kit.fail("map-first shots: zoomed, the map's centre leaves its part's centre (%s)" % centre)
	if not _linked("split, zoomed out"):
		return false
	# Round the states and back into the split: the zoom stays one.
	_look_at(CENTRE)
	for state in ["hidden", "small inset", "split again"]:
		kit.key(KEY_V)
		await kit.seconds(0.3)
		if state != "hidden" and not _linked(state):
			return false
	if main.legend_on:
		return kit.fail("map-first shots: the split's second entry shows the legend")
	if not await _hover_shows(HOVER, "40e_map_first_split"):
		return false
	if not await _drag_shows(SPLIT_PIT, "40f_map_first_split_drag"):
		return false
	var over := inset.get_center()
	# The dwarves dig on meanwhile (hurrying to their blocks, they may finish one): no new block.
	var before: Array = main.sim.designated_blocks()
	kit.hover(over)
	await kit.seconds(0.3)
	_button(over, MOUSE_BUTTON_LEFT, false)
	await kit.seconds(0.3)
	var after: Array = main.sim.designated_blocks()
	var added := after.filter(func(b): return not before.has(b))
	print("map_first split drag_over_3d orders=%d->%d added=%d drag=%s hover=%s say='%s'" % [
		before.size(), after.size(), added.size(), main._drag, main.hover.hit, main.message.text])
	if not added.is_empty() or not main._drag.is_empty() or main.hover.hit:
		return kit.fail("map-first shots: a map drag released over the 3D view gives an order or stays")
	await kit.park_mouse()
	kit.key(KEY_PAGEDOWN)
	await kit.seconds(1.0)
	print("map_first split level_down level=%d cut=%.2f rig_y=%.3f" % [main.sim.view_level(),
		main.world.cut_height(), main.rig.position.y])
	if main.sim.view_level() != LEVEL - 1 or not main.world.level_mode() \
			or absf(main.rig.position.y - (LEVEL - 1 + 0.6)) > 0.02:
		return kit.fail("map-first shots: the split's cut does not follow the map one level down")
	if not await _shot("40g_map_first_split_level_down"):
		return false
	kit.key(KEY_PAGEUP)
	# K shows the legend in the split, K again hides it.
	kit.key(KEY_K)
	await kit.seconds(0.3)
	print("map_first split legend_on=%s visible=%s" % [main.legend_on, main.map_legend.visible])
	if not main.legend_on or not main.map_legend.visible:
		return kit.fail("map-first shots: K does not show the legend in the split")
	if not await _shot("40m_map_first_split_legend"):
		return false
	kit.key(KEY_K)
	await kit.seconds(0.3)
	if main.legend_on or main.map_legend.visible:
		return kit.fail("map-first shots: K does not hide the legend in the split again")
	# The wheel over the 3D view zooms the map too.
	var map_zoom: float = main.map_camera.zoom.x
	_button(inset.get_center(), MOUSE_BUTTON_WHEEL_UP)
	await kit.seconds(0.2)
	if absf(main.map_camera.zoom.x / map_zoom / main.map_camera.ZOOM_STEP - 1.0) > 0.001:
		return kit.fail("map-first shots: the wheel over the 3D view does not zoom the map")
	return _linked("split, wheel over the 3D view")


## The 3D view shown beside the map is at the map's zoom (main.gd `_link_zoom`): its pixels a
## metre main._zoom_link() times the map's pixels a cell, to 0.5 %, unless the rig's zoom limits
## stop it (reported). `what` names the case in the print.
func _linked(what: String) -> bool:
	var px_cell: float = main.slice.cell_size() * main.map_camera.zoom.x
	var px_m: float = main.inset_view.size.y / main.camera.size
	var clamped: bool = main.camera.size <= main.rig.ZOOM_MIN + 0.01 or main.camera.size >= main.rig.ZOOM_MAX - 0.01
	print("map_first linked (%s) map_zoom=%.3f 3d_size=%.2f ratio=%.4f link=%.4f clamped=%s" % [
		what, main.map_camera.zoom.x, main.camera.size, px_m / px_cell, main._zoom_link(), clamped])
	if absf(px_m / px_cell / main._zoom_link() - 1.0) > 0.005 and not clamped:
		return kit.fail("map-first shots: %s, the 3D view's scale is %.4f times the map's, not %.4f" % [
			what, px_m / px_cell, main._zoom_link()])
	return true


## The map panned: the 3D view glides after it, every frame closer, never past it; then the map
## panned by a key, the 3D view following.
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
		return kit.fail("map-first shots: the 3D view does not glide steadily to the panned map")
	await kit.hold_key(KEY_D, KEY_D)
	await kit.seconds(1.0)
	var centre: Vector2 = main.map_camera.position / main.slice.cell_size()
	print("map_first key_pan map=%s rig=%s" % [centre, main.rig.position])
	if centre.x <= target.x + 0.5 or Vector2(main.rig.position.x, main.rig.position.z).distance_to(centre) > 0.05:
		return kit.fail("map-first shots: the 3D view does not follow a key pan of the map")
	_look_at(CENTRE)
	return true


## V from the split to hidden, the map alone; K shows the legend; V to the
## small inset, in the lively look with the hover and the F3 readout.
func _hidden_and_legend() -> bool:
	kit.key(KEY_V)
	await kit.seconds(0.3)
	print("map_first hidden inset=%s rig_processing=%s disable_3d=%s view_rect=%s" % [main.inset.visible,
		main.rig.can_process(), main.get_viewport().disable_3d, main.slice.view_rect])
	if main.inset.visible or main.rig.can_process() or not main.get_viewport().disable_3d \
			or main.slice.view_rect.size != main.get_viewport().get_visible_rect().size:
		return kit.fail("map-first shots: V does not hide the 3D view, stop it and give the map the screen")
	if main.legend_on or main.map_legend.visible:
		return kit.fail("map-first shots: the legend is on again on the map alone")
	if not await _shot("40h_map_first_hidden"):
		return false
	kit.key(KEY_K)
	await kit.seconds(0.3)
	if not main.map_legend.visible or not main.legend_on:
		return kit.fail("map-first shots: K does not show the legend")
	# Clear of the tool bar's tip room (a tip never covers its foot) and of the level line.
	var legend: Rect2 = main.map_legend.get_global_rect()
	var room_below: float = main.tools.reserved_rect().position.y - legend.end.y
	var room_above: float = legend.position.y - main.level_label.get_global_rect().end.y
	print("map_first legend %s: %.0f px above the bar's tip room, %.0f px below the level line" % [
		legend, room_below, room_above])
	if room_below < 8.0 or room_above < 8.0:
		return kit.fail("map-first shots: the legend has %.0f px above the tool bar's tip room and %.0f px below the level line, not 8" % [
			room_below, room_above])
	if not await _shot("40i_map_first_legend"):
		return false
	# The legend, now on, stays on through V, the 3D view at the map's zoom again.
	for state in [main.INSET_SMALL, main.INSET_SPLIT]:
		kit.key(KEY_V)
		await kit.seconds(0.3)
	if not main.legend_on:
		return kit.fail("map-first shots: re-entering the split turns the legend off")
	if not _linked("split, from the map alone"):
		return false
	kit.key(KEY_V)  # hidden, then the small inset with the legend on
	kit.key(KEY_V)
	kit.key(KEY_F6)
	kit.key(KEY_F3)
	kit.hover(_cell_on_screen(HOVER))
	await kit.seconds(1.0)
	if main.inset_size != main.INSET_SMALL or not main.slice.lively or not main.highlight.visible \
			or not main.legend_on:
		return kit.fail("map-first shots: V does not bring the small inset back, F6 the lively look or K the legend")
	if not _linked("small inset, lively"):
		return false
	print("map_first lively legend=%s f3=%s" % [main.map_legend.visible, main.perf.rect()])
	var shot := await _shot("40j_map_first_lively")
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


## Tab to the full-screen 3D view and its level cut; Tab back to the map and its inset.
func _tab() -> bool:
	_look_at(CENTRE)
	await kit.park_mouse()
	kit.key(KEY_TAB)
	await kit.seconds(0.8)
	print("map_first tab view_2d=%s inset=%s disable_3d=%s steered=%s" % [main.view_2d,
		main.inset.visible, main.get_viewport().disable_3d, main.rig.steered])
	if main.view_2d or main.inset.visible or main.get_viewport().disable_3d or main.rig.steered \
			or not main.help.text.contains("Tab: map with 3D inset"):
		return kit.fail("map-first shots: Tab does not give the full-screen 3D view")
	if not await _shot("40k_map_first_tab_3d"):
		return false
	kit.key(KEY_TAB)
	await kit.seconds(0.5)
	if not main.view_2d or not main.inset.visible:
		return kit.fail("map-first shots: Tab does not come back to the map and its inset")
	return true


## The split, a new game of CROWD dwarves on free time, lively: the first north-south chat to start
## on one level, with its sign (`kit.chat_with_sign`), the map on that level, the pair's
## column a cell from the 3D view and the northern one's row at the top edge. The sign has no room
## above nor east, so it goes west, inside the map part. The help and level line are made
## see-through for the shot (they cover the top rows).
func _chat() -> bool:
	kit.key(KEY_V)
	main.sim.set_dwarf_count(CROWD)
	main.sim.set_free_time(true)
	main.add_dwarf_views()
	main._refresh_markers()
	var accept := func(i: int, j: int) -> bool:
		var a: Vector3i = main.sim.dwarf_cell(i)
		var b: Vector3i = main.sim.dwarf_cell(j)
		return a.y == b.y and a.x == b.x and absf(main.sim.dwarf_facing(i).z) > 0.5
	var framed := func(pair: Array) -> void:
		var a: Vector3i = main.sim.dwarf_cell(pair[0])
		var b: Vector3i = main.sim.dwarf_cell(pair[1])
		main.sim.set_view_level(a.y)
		main._on_level_changed()
		main.map_camera.set_zoom_level(CHAT_ZOOM)
		await kit.node.get_tree().process_frame
		var px: float = main.slice.get_global_transform_with_canvas().get_scale().x * main.slice.cell_size()
		var map: Rect2 = main._map_rect()
		var at := Vector2(a.x + 1.5, mini(a.z, b.z)) + (map.size / 2.0) * Vector2(-1.0, 1.0) / px
		main.map_camera.position = at * main.slice.cell_size()
		await kit.seconds(0.2)  # the map drawn at its new place: the sign placed against its new view
	var pair := await kit.chat_with_sign("map-first shots, the split's chat", accept, framed, 240.0)
	if pair.is_empty():
		return false
	var a: Vector3i = main.sim.dwarf_cell(pair[0])
	var b: Vector3i = main.sim.dwarf_cell(pair[1])
	var map: Rect2 = main._map_rect()
	var px: float = main.slice.get_global_transform_with_canvas().get_scale().x * main.slice.cell_size()
	var column := _cell_on_screen(Vector2i(a.x, a.z)).x
	if absf(column - (map.end.x - px)) > 1.0:
		return kit.fail("map-first shots: the chat's column is at x=%.0f, not a cell from the 3D view" % column)
	print("map_first split chat dwarves %d and %d at %s and %s, column at x=%.0f, map part ends at %.0f" % [
		pair[0], pair[1], a, b, column, map.end.x])
	for c in [main.help, main.level_label]:
		c.modulate.a = 0.0
	var ok := await _shot("40l_map_first_split_chat")
	for c in [main.help, main.level_label]:
		c.modulate.a = 1.0
	main.slice.lively = false
	main.sim.set_free_time(false)
	main.map_first = false
	main.set_view_2d(false)
	main.set_level_cut(false)
	return ok


## A map hover on `cell`: its box in the 3D view; shot `name`.
func _hover_shows(cell: Vector2i, name: String) -> bool:
	kit.hover(_cell_on_screen(cell))
	await kit.seconds(0.5)
	print("map_first hover block=%s highlight=%s at %s" % [main.hover.get("block"),
		main.highlight.visible, main.highlight.position])
	if not main.hover.hit or Vector2i(main.hover.block.x, main.hover.block.z) != cell \
			or not main.highlight.visible or main.highlight.mesh != main._highlight_box \
			or Vector2(main.highlight.position.x, main.highlight.position.z).distance_to(Vector2(cell) + Vector2(0.5, 0.5)) > 0.01:
		return kit.fail("map-first shots: %s, the map's hover on %s has no box over it in 3D" % [name, cell])
	return await _shot(name)


## A dig drag on the map from `pit[0]` to `pit[1]`, left pressed: its preview box in the 3D view;
## shot `name`.
func _drag_shows(pit: Array, name: String) -> bool:
	var a := _cell_on_screen(pit[0])
	var b := _cell_on_screen(pit[1])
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
		return kit.fail("map-first shots: %s, the map's drag shows no preview box in 3D" % name)
	return await _shot(name)


## A shot, failing first when two shown parts of the HUD overlap, one covers the 3D view (the
## inset or the split's 3D view), or one leaves the window.
func _shot(name: String) -> bool:
	var parts := {"help": main.help, "level line": main.level_label, "legend": main.map_legend,
		"tool bar": main.tools, "tool bar's line": main.tools.line, "tool tip": main.tools.tip,
		"level gauge": main.gauge, "journal": main.journal, "message": main.message, "3D view": main.inset,
		"pause mark": main.pause_mark}
	var rects := {}
	for part in parts:
		if parts[part].visible:
			rects[part] = parts[part].get_global_rect()
	if main.perf.visible:
		rects["F3 readout"] = main.perf.rect()
	var window := Rect2(Vector2.ZERO, main.get_viewport().get_visible_rect().size)
	var names := rects.keys()
	for i in names.size():
		if not window.encloses(rects[names[i]]):
			return kit.fail("map-first shots: %s, the %s %s leaves the window" % [name, names[i], rects[names[i]]])
		for j in range(i + 1, names.size()):
			if rects[names[i]].intersects(rects[names[j]]):
				return kit.fail("map-first shots: %s, the %s %s and the %s %s overlap" % [name, names[i],
					rects[names[i]], names[j], rects[names[j]]])
	print("map_first %s hud %s" % [name, rects])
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
