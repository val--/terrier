extends RefCounted
## Shots 70a to 70h, the game's one layout: the 3D view full screen and the mini-map top right
## (`--layout-only` runs it alone; in the full run too), on a new game of the seed-42 world with 4
## dwarves, free time off, on their level. Each fails when two parts of the HUD overlap or one leaves the
## window (`hud_shot`, which other scenarios borrow with `button`). The screen as a game opens it (70a;
## fails unless the mini-map is in the top right corner, on the 3D view's centre and level). Last, the map
## full screen, alone, a dig clicked and the level changed there, then the 3D view on the same place
## and level (70i, 70j). A wheel over the mini-map zooms it alone; a click on it moves the 3D view to the cell
## clicked, a drag goes on moving it, and neither orders a thing (70b). E turns the 3D view: the
## mini-map's outline turns, the map stays north up; a pan is followed (70c). A dig drag in the 3D view
## shows on the mini-map (70d), and released over the mini-map it is dropped. Digs in a row are one
## journal line with their count (70e). All the keys (a click on the help, then H) and the legend (K) (70f, 70g). The whole world (L):
## the mini-map still shows the level (70h).

const ShotKit := preload("res://shots/kit.gd")
## The dwarves' level (area.gd).
const LEVEL := 7
## The meadow west of the mountain (cells x, z), and the map alone's zooms in the scenarios.
const CENTRE := Vector2(20.0, 22.0)
const MAP_ZOOM := 3.0
const DEFAULT_MAP_ZOOM := 1.7
## A drag's corner cells on the meadow's floor (area.gd's PIT).
const PIT := [Vector2i(14, 18), Vector2i(17, 20)]
const GROUPED := 4

var kit: ShotKit
var main: Node3D


func _init(shot_kit: ShotKit) -> void:
	kit = shot_kit
	main = kit.main


## The game's layout on CENTRE and LEVEL, cut at the level, at the shots' angle or `angle`.
func open(angle := -35.264) -> void:
	main.set_view_2d(false)
	main.set_minimap(true)
	main.legend_on = false
	main.rig.follow = null
	main.rig.set_angle(angle)
	main.world.set_level_mode(true)
	main.tools.greyed = false
	main.tools.refresh()
	main.sim.set_view_level(LEVEL)
	main._on_level_changed()
	look_at(CENTRE)
	main.rig._glide_y = NAN
	main.rig.position.y = LEVEL + main.rig.FOLLOW_OFFSET.y


## Back to what the other scenarios start from.
func close() -> void:
	main.set_minimap(false)
	main.set_view_2d(false)
	main.rig.set_angle(main.rig.PITCH)
	main.set_level_cut(false)


func run() -> bool:
	if main.sim.seed != 42:
		return kit.fail("layout shots: made for seed 42, not %d" % main.sim.seed)
	main.sim.set_dwarf_count(4)
	main.sim.set_free_time(false)
	main.add_dwarf_views()
	main.markers._refresh_markers()
	main.slice.lively = false
	open(main.START_ANGLE)
	main.rig.set_zoom(main.rig.ZOOM_DEFAULT)
	await kit.park_mouse()
	if not await kit.pick_tool("dig_down"):
		return false
	var ok: bool = await _opens() and await _wheel_and_click() and await _sized() and await _follows() \
		and await _drag() and await _journal() and await _help_and_legend() and await _dwarves() and await _map() and await _whole_world()
	close()
	return ok


func _opens() -> bool:
	for key in [KEY_NONE]:
		if key != KEY_NONE:
			kit.key(key)
		await kit.seconds(0.4)
		var view: Vector2 = main.get_viewport().get_visible_rect().size
		var map: Rect2 = main.minimap.get_global_rect()
		var centre: Vector2 = main.minimap.map_camera.position / main.slice.cell_size()
		var at := Vector2(main.rig.position.x, main.rig.position.z)
		print("layout minimap=%s centre=%s 3d at %s" % [map, centre, at])
		if main.view_2d or main.get_viewport().disable_3d or not main.minimap.visible or not main.world.level_mode():
			return kit.fail("layout shots: not the 3D view with its mini-map (key %s)" % key)
		if absf(map.end.x - (view.x - 12.0)) > 1.0 or map.position.y != 8.0 or map.size.x > view.x * 0.3:
			return kit.fail("layout shots: the mini-map %s is not in the top right corner" % map)
		if centre.distance_to(at) > 0.05 or main.minimap._level.text != "Level %s" % main.sim.level_name(LEVEL):
			return kit.fail("layout shots: the mini-map is on %s, '%s'" % [centre, main.minimap._level.text])
	return await hud_shot("70a_layout_opens")


func _wheel_and_click() -> bool:
	var map: Rect2 = main.minimap.get_global_rect()
	var zoom: float = main.minimap.map_camera.zoom.x
	var size: float = main.camera.size
	kit.hover(map.get_center())
	await kit.seconds(0.2)
	button(map.get_center(), MOUSE_BUTTON_WHEEL_UP)
	await kit.seconds(0.2)
	if absf(main.minimap.map_camera.zoom.x / zoom / main.minimap.ZOOM_STEP - 1.0) > 0.001 or main.camera.size != size:
		return kit.fail("layout shots: the wheel over the mini-map does not zoom it alone")
	button(map.get_center(), MOUSE_BUTTON_WHEEL_DOWN)
	await kit.seconds(0.2)
	var orders: int = main.sim.designated_blocks().size()
	var on_map: Vector2 = map.get_center() + Vector2(48.0, 24.0)
	var want: Vector2 = CENTRE + Vector2(48.0, 24.0) / (main.slice.cell_size() * zoom)
	kit.hover(on_map)
	await kit.seconds(0.2)
	button(on_map, MOUSE_BUTTON_LEFT, true)
	await kit.seconds(0.2)
	var clicked := Vector2(main.rig.position.x, main.rig.position.z)
	var motion := InputEventMouseMotion.new()
	motion.position = map.get_center() + Vector2(-16.0, 0.0)
	motion.global_position = motion.position
	motion.button_mask = MOUSE_BUTTON_MASK_LEFT
	Input.parse_input_event(motion)
	await kit.seconds(0.2)
	button(motion.position, MOUSE_BUTTON_LEFT, false)
	await kit.seconds(0.2)
	var dragged := Vector2(main.rig.position.x, main.rig.position.z)
	print("layout minimap click: 3d at %s (want %s), dragged to %s" % [clicked, want, dragged])
	if clicked.distance_to(want) > 0.3 or absf(dragged.x - (clicked.x - 16.0 / (main.slice.cell_size() * zoom))) > 0.3:
		return kit.fail("layout shots: a click then a drag on the mini-map put the 3D view at %s, then %s" % [clicked, dragged])
	if main.hover.hit or main.sim.designated_blocks().size() != orders:
		return kit.fail("layout shots: the mini-map takes a hover or an order")
	return await hud_shot("70b_layout_minimap_clicked")


func _follows() -> bool:
	look_at(CENTRE)
	await kit.park_mouse()
	var before: PackedVector2Array = main.minimap.seen()
	kit.key(KEY_E)
	kit.key(KEY_E)
	await kit.seconds(0.6)
	var after: PackedVector2Array = main.minimap.seen()
	await kit.hold_key(KEY_D, KEY_D)
	await kit.seconds(0.3)
	var at := Vector2(main.rig.position.x, main.rig.position.z)
	var centre: Vector2 = main.minimap.map_camera.position / main.slice.cell_size()
	print("layout turned: outline %s -> %s; panned to %s, mini-map %s" % [before, after, at, centre])
	# A quarter turn: each corner goes a quarter round the look-at point.
	var off := func(p: Vector2) -> float: return (after[0] - CENTRE).distance_to(p)
	var from_middle: Vector2 = before[0] - CENTRE
	if minf(off.call(from_middle.orthogonal()), off.call(-from_middle.orthogonal())) > 2.0:
		return kit.fail("layout shots: the mini-map's outline does not turn with the 3D view")
	if at.distance_to(CENTRE) < 1.0 or at.distance_to(centre) > 0.3 or main.slice.global_rotation != 0.0:
		return kit.fail("layout shots: the mini-map does not follow a pan north up (%s, %s)" % [at, centre])
	if not await hud_shot("70c_layout_turned"):
		return false
	kit.key(KEY_Q)
	kit.key(KEY_Q)
	await kit.seconds(0.5)
	look_at(CENTRE)
	return true


## The mini-map and the side view are pulled by their edges, as wide as each other, and do nothing else meanwhile; a double click puts them back.
func _sized() -> bool:
	var map: Rect2 = main.minimap.get_global_rect()
	var side: Rect2 = main.side.get_global_rect()
	var at: Vector3 = main.rig.position
	var level: int = main.sim.view_level()
	await _pull(Vector2(map.position.x, map.end.y), Vector2(-70, -60))
	var smaller: Rect2 = main.minimap.get_global_rect()
	if absf(smaller.size.x - map.size.x - 70.0) > 2.0 or absf(smaller.size.y - map.size.y + 60.0) > 2.0 or main.side.size.x != smaller.size.x:
		return kit.fail("layout shots: the mini-map's corner pulled: %s to %s, the side view %s" % [map, smaller, main.side.size])
	if not await hud_shot("70l_layout_sized"):
		return false
	var under: Rect2 = main.side.get_global_rect()
	await _pull(Vector2(under.get_center().x, under.end.y), Vector2(0, -50))
	if absf(main.side.size.y - under.size.y + 50.0) > 2.0 or main.side.size.x != under.size.x:
		return kit.fail("layout shots: the side view's bottom pulled: %s to %s" % [under.size, main.side.size])
	await _pull(Vector2(under.position.x, under.position.y + 30.0), Vector2(40, 0))
	if absf(main.side.size.x - under.size.x + 40.0) > 2.0 or main.minimap.size != Vector2(main.side.size.x, smaller.size.y):
		return kit.fail("layout shots: the side view's edge pulled: %s, the mini-map %s" % [main.side.size, main.minimap.size])
	for far: Vector2 in [Vector2(-3000, 3000), Vector2(3000, -3000)]:  # as far as they go
		for panel: Control in [main.minimap, main.side]:
			var rect: Rect2 = panel.get_global_rect()
			await _pull(Vector2(rect.position.x, rect.end.y), far)
			if not main.side.visible or not await hud_shot("70m_layout_sized_most" if far.x < 0.0 else "70n_layout_sized_least"):
				return kit.fail("layout shots: pulled by %s, the side view's shown: %s" % [far, main.side.visible])
	var corner := Vector2(main.minimap.position.x, main.minimap.get_rect().end.y)
	for twice in [false, true]:
		button(corner, MOUSE_BUTTON_LEFT, true, twice)
		button(corner, MOUSE_BUTTON_LEFT, false)
	await kit.frames(3)
	await kit.park_mouse()
	if main.minimap.get_global_rect() != map or main.side.get_global_rect() != side:
		return kit.fail("layout shots: put back, the mini-map is %s, was %s; the side view %s, was %s" % [main.minimap.get_global_rect(), map, main.side.get_global_rect(), side])
	return true if main.rig.position.is_equal_approx(at) and main.sim.view_level() == level else kit.fail("layout shots: sizing the panels moved the view")


func _pull(from: Vector2, by: Vector2) -> void:
	kit.hover(from)
	await kit.frames(2)
	button(from, MOUSE_BUTTON_LEFT, true)
	kit.hover(from + by / 2.0)
	await kit.frames(2)
	kit.hover(from + by)
	await kit.frames(2)
	button(from + by, MOUSE_BUTTON_LEFT, false)
	await kit.frames(3)


func _drag() -> bool:
	var a: Vector2 = kit.cell_on_screen(Vector3i(PIT[0].x, LEVEL, PIT[0].y))
	var b: Vector2 = kit.cell_on_screen(Vector3i(PIT[1].x, LEVEL, PIT[1].y))
	kit.hover(a)
	await kit.seconds(0.2)
	button(a, MOUSE_BUTTON_LEFT, true)
	await kit.seconds(0.2)
	kit.hover(b)
	await kit.seconds(0.4)
	if main._drag.is_empty() or main.highlight.mesh != main._drag_box:
		return kit.fail("layout shots: no drag under way in the 3D view")
	if not await hud_shot("70d_layout_drag"):
		return false
	var orders: int = main.sim.designated_blocks().size()
	var over: Vector2 = main.minimap.get_global_rect().get_center()
	kit.hover(over)
	await kit.seconds(0.2)
	button(over, MOUSE_BUTTON_LEFT, false)
	await kit.seconds(0.3)
	print("layout drag over the mini-map: drag=%s say='%s'" % [main._drag, main.message.text])
	if not main._drag.is_empty() or main.sim.designated_blocks().size() != orders \
			or Vector2(main.rig.position.x, main.rig.position.z).distance_to(CENTRE) > 0.05:
		return kit.fail("layout shots: a drag released over the mini-map orders, stays or moves the view")
	return true


func _journal() -> bool:
	await kit.stop_time()  # no block dug meanwhile
	var lines: int = main.journal.lines().size()
	for i in GROUPED:
		var at: Vector2 = kit.cell_on_screen(Vector3i(PIT[0].x + i, LEVEL, PIT[0].y))
		kit.hover(at)
		await kit.frames(2)
		kit.click(at)
		await kit.frames(3)
	kit.hover(Vector2(24, 20))
	await kit.frames(3)
	print("layout journal '%s', %d lines added" % [main.journal.last(), main.journal.lines().size() - lines])
	if main.journal.last() != "Dig down ordered ×%d" % GROUPED or main.journal.lines().size() != lines + 1:
		return kit.fail("layout shots: %d digs in a row told as '%s'" % [GROUPED, main.journal.last()])
	Engine.time_scale = 1.0
	return await hud_shot("70e_layout_journal")


func _help_and_legend() -> bool:
	var short: int = main.help.get_line_count()
	button(main.help.get_global_rect().get_center(), MOUSE_BUTTON_LEFT, true)
	button(main.help.get_global_rect().get_center(), MOUSE_BUTTON_LEFT, false)
	await kit.seconds(0.2)
	if short > 1 or main.help.get_line_count() <= 2 or not await hud_shot("70f_layout_all_keys"):
		return kit.fail("layout shots: the help takes %d lines, all keys %d" % [short, main.help.get_line_count()])
	kit.key(KEY_H)
	kit.key(KEY_K)
	await kit.seconds(0.3)
	if not main.map_legend.visible:
		return kit.fail("layout shots: K does not show the legend")
	if not await hud_shot("70g_layout_legend"):
		return false
	kit.key(KEY_K)
	await kit.seconds(0.2)
	return true


## A click on a dwarf's row goes to him and shows what he sees, one more leaves him; the level's buttons go up and down. In a large colony
## each has a row or a small face.
func _dwarves() -> bool:
	for lines in range(2, 30):
		for all in range(1, lines * main.colony.ACROSS + 1):
			var parts: Vector2i = main.colony.split(all, lines)
			if parts.x + parts.y != all and all <= (lines - 1) * main.colony.ACROSS or parts.x + ceili(parts.y / float(main.colony.ACROSS)) > lines:
				return kit.fail("layout shots: %d dwarves in %d lines: %s" % [all, lines, parts])
	for on in [true, false]:
		var row: Vector2 = main.colony.row(0).get_global_rect().get_center()
		button(row, MOUSE_BUTTON_LEFT, true)
		button(row, MOUSE_BUTTON_LEFT, false)
		await kit.seconds(0.4)
		if (main.rig.follow == main.dwarves[0]) != on or main.eye.visible != on:
			return kit.fail("layout shots: a click on a dwarf's row: followed %s, his eye %s, wanted %s" % [main.rig.follow, main.eye.visible, on])
		if on and (not await hud_shot("70k_layout_dwarf_followed") or not await _laid_out_first()):
			return false
	main.sim.set_view_level(LEVEL)
	main._on_level_changed()
	look_at(CENTRE)
	await kit.seconds(0.4)
	for by in [1, -1]:
		var level: int = main.sim.view_level()
		var arrow: Vector2 = main.level_title.get_parent().get_child(1 if by > 0 else 2).get_global_rect().get_center()
		button(arrow, MOUSE_BUTTON_LEFT, true)
		button(arrow, MOUSE_BUTTON_LEFT, false)
		await kit.seconds(0.4)
		if main.sim.view_level() != level + by:
			return kit.fail("layout shots: the level's button goes from %d to %d" % [level, main.sim.view_level()])
	return true


## What is laid out has the room to itself: what the dwarf sees gives way to it, his looks do not open, and it all comes back after.
func _laid_out_first() -> bool:
	var tool: int = main.sim.tool()
	main.pick_tool(main.tool_index("stairs"))
	await kit.frames(3)
	kit.hover(main.get_viewport().get_visible_rect().get_center())
	await kit.frames(3)
	main.room_layout.stairs_click(main.get_viewport().get_visible_rect().get_center())
	await kit.frames(3)
	kit.key(KEY_V)
	await kit.frames(3)
	if main.room_layout._room.is_empty() or main.eye.visible or main.wardrobe.visible:
		return kit.fail("layout shots: stairs laid out: %s, what he sees %s, his looks %s" % [not main.room_layout._room.is_empty(), main.eye.visible, main.wardrobe.visible])
	kit.key(KEY_ESCAPE)
	await kit.frames(3)
	main.pick_tool(tool)
	await kit.frames(3)
	return true if main.eye.visible else kit.fail("layout shots: what he sees does not come back")


## The map full screen, as the shots that read it have it; the player has no key for it.
func _map() -> bool:
	var at := Vector2(main.rig.position.x, main.rig.position.z)
	kit.key(KEY_TAB)
	await kit.frames(3)
	if main.view_2d:
		return kit.fail("layout shots: Tab still puts the map full screen")
	main.set_view_2d(true)
	await kit.seconds(0.4)
	var centre: Vector2 = main.map_camera.position / main.slice.cell_size()
	if not main.view_2d or main.minimap.visible or not main.slice.is_visible_in_tree() or centre.distance_to(at) > 0.05:
		return kit.fail("layout shots: the map is not full screen on the 3D view's place (%s, %s)" % [centre, at])
	var orders: int = main.sim.designated_blocks().size()
	await kit.stop_time()
	var cell: Vector2 = kit.cell_on_screen(Vector3i(PIT[1].x, LEVEL, PIT[1].y))
	kit.hover(cell)
	await kit.frames(3)
	kit.click(cell)
	await kit.frames(3)
	Engine.time_scale = 1.0
	if main.sim.designated_blocks().size() != orders + 1:
		return kit.fail("layout shots: a click on the full-screen map orders no dig ('%s')" % main.message.text)
	if not await hud_shot("70i_layout_map"):
		return false
	kit.key(KEY_PAGEDOWN)
	await kit.hold_key(KEY_D, KEY_D)
	await kit.seconds(0.2)
	centre = main.map_camera.position / main.slice.cell_size()
	main.set_view_2d(false)
	await kit.seconds(0.4)
	at = Vector2(main.rig.position.x, main.rig.position.z)
	print("layout back: 3D at %s, the map was on %s" % [main.rig.position, centre])
	if main.view_2d or not main.minimap.visible or at.distance_to(centre) > 0.05 or main.sim.view_level() != LEVEL - 1 \
			or absf(main.rig.position.y - (LEVEL - 1 + main.rig.FOLLOW_OFFSET.y)) > 0.05:
		return kit.fail("layout shots: the 3D view does not come back on the map's place and level")
	if not await hud_shot("70j_layout_back_in_3d"):
		return false
	kit.key(KEY_PAGEUP)
	look_at(CENTRE)
	await kit.seconds(0.5)
	return true


func _whole_world() -> bool:
	kit.key(KEY_L)
	await kit.seconds(0.5)
	if main.world.level_mode() or not main.minimap.visible:
		return kit.fail("layout shots: L does not show the whole world with the mini-map")
	return await hud_shot("70h_layout_whole_world")


## A shot, failing first when two shown parts of the HUD overlap or one leaves the window.
func hud_shot(name: String) -> bool:
	await kit.frames(1)
	var parts := {"help": main.help, "level": main.level_panel, "dwarves": main.colony, "legend": main.map_legend,
		"tool bar": main.tools, "tool bar's line": main.tools.line, "tool tip": main.tools.tip,
		"side view": main.side, "new game": main.new_game, "hour": main.sky_clock, "speed": main.speed_keys, "sound": main.sound_key, "supplies": main.supplies, "journal": main.journal, "message": main.message, "mini-map": main.minimap,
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
			return kit.fail("%s: the %s %s leaves the window" % [name, names[i], rects[names[i]]])
		for j in range(i + 1, names.size()):
			if rects[names[i]].intersects(rects[names[j]]):
				return kit.fail("%s: the %s %s and the %s %s overlap" % [name, names[i],
					rects[names[i]], names[j], rects[names[j]]])
	print("hud %s %s" % [name, rects])
	await kit.shot(name)
	return true


## The view shown on cell coordinates `at` (x, z; cell centres at .5); the map alone at MAP_ZOOM.
func look_at(at: Vector2) -> void:
	main.map_camera.position = at * main.slice.cell_size()
	main.map_camera.set_zoom_level(MAP_ZOOM)
	main.rig.position.x = at.x
	main.rig.position.z = at.y


## A mouse button pressed (`down`) or released at `pos`; a wheel notch is pressed and released.
func button(pos: Vector2, which: MouseButton, down := true, twice := false) -> void:
	for pressed in ([true, false] if which != MOUSE_BUTTON_LEFT else [down]):
		var ev := InputEventMouseButton.new()
		ev.button_index = which
		ev.pressed = pressed
		ev.double_click = twice
		ev.position = pos
		ev.global_position = pos
		Input.parse_input_event(ev)
