extends RefCounted
## Shots 70a to 70k, the map-first layout's default screen and its one zoom (`--layout-only` runs
## it alone, in no other run), set up as map_first.gd (seed 42, 4 dwarves, free time off, the map
## on the dwarves' level), whose helpers it borrows: each shot fails when two parts of the HUD
## overlap, one covers the 3D view or leaves the window (map_first.gd `_shot`). The default screen
## as a game opens it: the map left, the 3D view upper right, the journal under it (70a; fails
## unless the parts are where main.gd's SPLIT_RIGHT and SPLIT_3D put them, the journal docked; it
## prints the map cells and the 3D ground in view against the old split and the old small inset).
## Orders given on the map: GROUPED digs in a row are one journal line with their count (70l;
## fails unless the line reads "Dig ordered", then "Dig ordered ×2"... after each, as the only line
## they added); then orders of two tools in turn, a drag and a cancel, each a line of its own (a
## dig after the group starts a new line: only lines told one after the other merge), until the
## journal holds more than it shows: it shows the newest at its foot (70b; fails unless every order
## was told, the newest last, scrolled to the end, and the bottom message is empty); the wheel over
## the journal scrolls it up and leaves the zoom and the map alone (70c; fails unless). The
## zoom: two steps in (the wheel over the map, then over the 3D view: 70d, 70e), back by the "-"
## key, two steps out (the wheel over the map: 70f, 70g): each fails unless both views changed
## scale by the step (ZOOM_STEP, to TOLERANCE), the 3D view's scale is still main._zoom_link()
## times the map's (to TOLERANCE, measured on screen through each view's camera), the 3D view looks
## at the map's centre (to CENTRE_TOLERANCE cells) and its centre pixel shows the map's centre
## cell, give or take one (the look-at point is 0.6 m over the floor, which the angled view meets
## up to a cell further). Then the wheel over the map to the map's zoom limits, out and in (70m,
## 70n): fails unless the map reached its limit (map_camera.gd ZOOM_MIN, ZOOM_MAX) and the 3D view
## still agrees as above. K: the legend in the default screen (70h; fails unless it shows). V: the
## map alone (70i), the small inset (70j), its zoom limits too (70o, 70p); Tab: the full-screen
## 3D view at the same scale (70k; fails unless), its wheel zooming the map too, and to both
## limits the map's zoom at its own with the scales still linked (to TOLERANCE). The help, in the
## split (with H for all keys too), the map alone, the small inset and the full-screen 3D view, is
## no taller than HELP_BEFORE (at 1280 x 720; printed at any size).

const ShotKit := preload("res://shots/kit.gd")
const MapFirst := preload("res://shots/map_first.gd")
## Scales and steps agree to 0.5 %.
const TOLERANCE := 0.005
const CENTRE_TOLERANCE := 0.05
## The cells clicked for the journal's orders: the meadow west of the mountain, on the dwarves'
## level; the row dragged after. The orders (GROUPED, ALTERNATE), a drag and a cancel make more
## lines than its panel shows at 1280 x 720.
const FIELD := Rect2i(10, 16, 8, 4)
const ROW := [Vector2i(10, 21), Vector2i(13, 21)]
## Dig orders clicked in a row (one journal line), then orders of dig down and dig in turn.
const GROUPED := 7
const ALTERNATE := ["dig_down", "dig", "dig_down", "dig", "dig_down", "dig"]
## The help's height in pixels per view at aee9151 (before its groups were kept whole, main.gd
## _whole_groups), at 1280 x 720: no view's help may be taller.
const HELP_BEFORE := {"split": 55.0, "split, all keys (H)": 159.0, "map alone": 81.0,
	"small inset": 159.0, "full 3D": 55.0}
## Wheel notches tried at most to reach a zoom limit.
const NOTCHES := 30

var kit: ShotKit
var main: Node3D
var map_first: MapFirst


func _init(shot_kit: ShotKit) -> void:
	kit = shot_kit
	main = kit.main
	map_first = MapFirst.new(shot_kit)


func run() -> bool:
	if main.sim.seed != 42:
		return kit.fail("layout shots: made for seed 42, not %d" % main.sim.seed)
	print("layout window %s" % main.get_viewport().get_visible_rect().size)
	main.sim.set_dwarf_count(4)
	main.sim.set_free_time(false)
	main.add_dwarf_views()
	main._refresh_markers()
	main.slice.lively = false
	main.rig.follow = null
	main.sim.set_view_level(MapFirst.LEVEL)
	# As a game opens: map first, the split, no legend, the map's start zoom.
	main.map_first = true
	main.legend_on = false
	main.set_view_2d(true)
	main.set_inset(main.INSET_SPLIT)
	main.map_camera.position = MapFirst.CENTRE * main.slice.cell_size()
	main.map_camera.set_zoom_level(MapFirst.DEFAULT_MAP_ZOOM)
	await kit.park_mouse()
	if not await kit.pick_tool("dig"):
		return false
	return await _default() and await _journal() and await _zoom() and await _legend() \
		and await _other_views()


## The default screen: the parts where the constants put them; the cells and ground in view.
func _default() -> bool:
	await kit.seconds(1.0)
	var view: Vector2 = main.get_viewport().get_visible_rect().size
	var map: Rect2 = main._map_rect()
	var inset: Rect2 = main.inset.get_global_rect()
	var journal: Rect2 = main.journal.get_global_rect()
	var column := view.x - floorf(view.x * (1.0 - main.SPLIT_RIGHT))
	print("layout default map=%s 3d=%s 3d_drawn=%s journal=%s docked=%s" % [map, inset,
		main.inset_view.size, journal, main.journal.mouse_filter == Control.MOUSE_FILTER_STOP])
	if main.inset_size != main.INSET_SPLIT or not main.inset.visible or not main.journal.visible:
		return kit.fail("layout shots: the default screen has no split, 3D view or journal")
	if map.size.x != view.x - column or map.size.y != view.y \
			or not inset.is_equal_approx(Rect2(map.end.x, 0.0, column, floorf(view.y * main.SPLIT_3D))) \
			or not journal.is_equal_approx(Rect2(map.end.x, inset.end.y, column, view.y - inset.end.y)):
		return kit.fail("layout shots: the map %s, 3D view %s and journal %s are not where SPLIT_RIGHT and SPLIT_3D put them" % [
			map, inset, journal])
	if main.journal.mouse_filter != Control.MOUSE_FILTER_STOP:
		return kit.fail("layout shots: the journal is not docked in the split")
	_print_seen("default", MapFirst.DEFAULT_MAP_ZOOM)
	if not _help_fits("split") or not await map_first._shot("70a_layout_default"):
		return false
	kit.key(KEY_H)  # all keys, and back
	await _frames(2)
	var fits := _help_fits("split, all keys (H)")
	kit.key(KEY_H)
	await _frames(2)
	return fits


## The map cells and the 3D ground in view now, and what the old split (map left half, 3D right
## half full height, its first fit: the map half's height in metres, 5 % more) and the old start
## (the map whole, a small inset a third wide at 24 m) showed at the same map zoom `zoom`.
func _print_seen(what: String, zoom: float) -> void:
	var view: Vector2 = main.get_viewport().get_visible_rect().size
	var cs: float = main.slice.cell_size()
	var slope := sin(deg_to_rad(-main.rig.PITCH))
	var seen := func(name: String, map_px: Vector2, panel: Vector2, size_3d: float) -> void:
		var cells := map_px / (cs * zoom)
		var ground := Vector2(panel.x * size_3d / panel.y, size_3d / slope)
		print("layout seen %s %s: map %dx%d px, %.0f x %.0f = %.0f cells; 3D %dx%d px at %.1f m (%.1f px/m), %.0f x %.0f m = %.0f m2 of ground" % [
			what, name, map_px.x, map_px.y, cells.x, cells.y, cells.x * cells.y, panel.x, panel.y,
			size_3d, panel.y / size_3d, ground.x, ground.y, ground.x * ground.y])
	seen.call("new split", main._map_rect().size, Vector2(main.inset_view.size), main.camera.size)
	var half := floorf(view.x / 2.0)
	seen.call("old split", Vector2(half, view.y), Vector2(view.x - half - 2.0, view.y),
		clampf(view.y / (cs * zoom) * 1.05, main.rig.ZOOM_MIN, main.rig.ZOOM_MAX))
	var small: Vector2 = (view * main.INSET_SMALL_WIDTH).floor()
	seen.call("old start, small inset (it covers part of the map)", view, small, main.rig.ZOOM_DEFAULT)


## Orders given on the map: GROUPED digs in a row, one line counting them; then ALTERNATE's
## tools in turn, a drag and a cancel, each a line, the bottom message empty; the panel scrolled to
## its end, then the wheel over it scrolls it up and changes nothing else.
func _journal() -> bool:
	await kit.stop_time()  # no block dug meanwhile: each order counted is a click's
	var before: int = main.journal.lines().size()
	var told: int = main.journal.told()
	var cells := []
	for z in range(FIELD.position.y, FIELD.end.y):
		for x in range(FIELD.position.x, FIELD.end.x):
			cells.append(Vector2i(x, z))
	var tools: Array = []
	for i in GROUPED:
		tools.append("dig")
	tools.append_array(ALTERNATE)
	var given := 0
	var run := 0  # dig orders in a row, the journal's count on its newest line
	for tool: String in tools:
		if main.sim.tool() != main.tool_index(tool) and not await kit.pick_tool(tool):
			return false
		var name: String = main._tools[main.tool_index(tool)].name
		var lines: int = main.journal.lines().size()
		var done := false
		while not done and not cells.is_empty():
			var cell: Vector2i = cells.pop_front()
			var at: Vector2 = map_first._cell_on_screen(cell)
			kit.hover(at)
			await _frames(2)
			var orders: int = main.sim.designated_blocks().size()
			kit.click(at)
			await _frames(2)
			done = main.sim.designated_blocks().size() > orders
		if not done:
			return kit.fail("layout shots: no cell of %s left that takes a %s order" % [FIELD, tool])
		given += 1
		run = run + 1 if given <= GROUPED else 1
		var want := "%s ordered" % name if run == 1 else "%s ordered ×%d" % [name, run]
		var added: int = main.journal.lines().size() - lines
		if main.journal.last() != want or added != (0 if run > 1 else 1) or not main.message.text.is_empty():
			return kit.fail("layout shots: order %d (%s): journal '%s' (%d lines added), not '%s', bottom message '%s'" % [
				given, tool, main.journal.last(), added, want, main.message.text])
		if given == GROUPED:
			kit.hover(Vector2(24, 20))  # over the help, as kit.park_mouse (game time stopped here)
			await _frames(3)
			print("layout journal grouped: %d digs, lines %d -> %d, last '%s'" % [GROUPED, before,
				main.journal.lines().size(), main.journal.last()])
			if main.journal.lines().size() - before != 1:
				return kit.fail("layout shots: %d digs in a row made %d journal lines, not 1" % [GROUPED,
					main.journal.lines().size() - before])
			if not await map_first._shot("70l_layout_journal_grouped"):
				return false
	if not await kit.pick_tool("dig"):
		return false
	var a: Vector2 = map_first._cell_on_screen(ROW[0])
	var b: Vector2 = map_first._cell_on_screen(ROW[1])
	kit.hover(a)
	await _frames(2)
	map_first._button(a, MOUSE_BUTTON_LEFT, true)
	await _frames(2)
	kit.hover(b)
	await _frames(2)
	map_first._button(b, MOUSE_BUTTON_LEFT, false)
	await _frames(2)
	var dragged: String = main.journal.last()
	if not await kit.pick_tool("cancel"):
		return false
	var first: Vector2 = map_first._cell_on_screen(FIELD.position)
	kit.hover(first)
	await _frames(2)
	kit.click(first)
	await _frames(2)
	var cancelled: String = main.journal.last()
	if not await kit.pick_tool("dig"):
		return false
	Engine.time_scale = 1.0
	await kit.park_mouse()
	var lines: Array = main.journal.lines()
	var scroll: Vector2 = main.journal.scrolled()
	print("layout journal orders=%d told=%d lines=%d->%d scroll=%s lines: %s" % [given,
		main.journal.told() - told, before, lines.size(), scroll, " | ".join(lines)])
	# Every order, the drag and the cancel told; the digs in a row one line.
	if main.journal.told() - told != given + 2 or lines.size() - before != given - GROUPED + 1 + 2:
		return kit.fail("layout shots: %d orders given, a drag and a cancel: %d lines told, %d added" % [
			given, main.journal.told() - told, lines.size() - before])
	if not dragged.begins_with("Dig ordered on ") or cancelled != "Cancelled 1 order" or not main.message.text.is_empty():
		return kit.fail("layout shots: the drag says '%s', the cancel '%s' in the journal, the bottom message '%s'" % [
			dragged, cancelled, main.message.text])
	if scroll.y <= 0.0 or absf(scroll.x - scroll.y) > 1.0:
		return kit.fail("layout shots: the journal does not scroll, or not to its newest line (%s)" % scroll)
	if not await map_first._shot("70b_layout_journal_filled"):
		return false
	var zoom: float = main.map_camera.zoom.x
	var size: float = main.camera.size
	var centre: Vector2 = main.map_camera.position
	var over: Vector2 = main.journal.get_global_rect().get_center()
	kit.hover(over)
	await _frames(2)
	for i in 3:
		map_first._button(over, MOUSE_BUTTON_WHEEL_UP)
		await _frames(2)
	await _frames(2)
	var up: Vector2 = main.journal.scrolled()
	print("layout journal_wheel scroll=%s->%s map_zoom=%.3f->%.3f 3d=%.3f->%.3f hover=%s" % [scroll, up,
		zoom, main.map_camera.zoom.x, size, main.camera.size, main.hover.hit])
	if up.x >= scroll.x - 1.0:
		return kit.fail("layout shots: the wheel over the journal does not scroll it up (%s)" % up)
	if main.map_camera.zoom.x != zoom or main.camera.size != size or main.map_camera.position != centre \
			or main.hover.hit:
		return kit.fail("layout shots: the wheel over the journal zooms, pans or hovers the views")
	if not await map_first._shot("70c_layout_journal_scrolled"):
		return false
	for i in 3:
		map_first._button(over, MOUSE_BUTTON_WHEEL_DOWN)
		await _frames(2)
	await kit.park_mouse()
	return true


## Two steps in (the wheel over the map, then over the 3D view), back by "-" twice, two steps out
## (the wheel over the map): both views follow every step.
func _zoom() -> bool:
	var map_centre: Vector2 = main._map_rect().get_center()
	var over_3d: Vector2 = main.inset.get_global_rect().get_center()
	var last := _measure("start")
	if not _agrees(last, "start"):
		return false
	var steps := [[1, map_centre, "wheel over the map", "70d_layout_zoom_in_1"],
		[1, over_3d, "wheel over the 3D view", "70e_layout_zoom_in_2"],
		[-1, KEY_MINUS, "- key", ""], [-1, KEY_MINUS, "- key", ""],
		[-1, map_centre, "wheel over the map", "70f_layout_zoom_out_1"],
		[-1, map_centre, "wheel over the map", "70g_layout_zoom_out_2"]]
	for s in steps:
		if s[1] is Vector2:
			kit.hover(s[1])
			await _frames(2)
			map_first._button(s[1], MOUSE_BUTTON_WHEEL_UP if s[0] > 0 else MOUSE_BUTTON_WHEEL_DOWN)
		else:
			await kit.park_mouse()
			kit.key(s[1])
		await kit.seconds(0.5)
		var now := _measure(s[2])
		var want: float = pow(main.map_camera.ZOOM_STEP, s[0])
		var map_step: float = now.map_px / last.map_px
		var step_3d: float = now.px_m / last.px_m
		print("layout zoom %s: map x%.4f, 3D x%.4f, want x%.4f" % [s[2], map_step, step_3d, want])
		if absf(map_step / want - 1.0) > TOLERANCE or absf(step_3d / want - 1.0) > TOLERANCE:
			return kit.fail("layout shots: %s, the map's scale went x%.4f and the 3D view's x%.4f, not both x%.4f" % [
				s[2], map_step, step_3d, want])
		if not _agrees(now, s[2]):
			return false
		last = now
		if not s[3].is_empty():
			await kit.park_mouse()
			if not await map_first._shot(s[3]):
				return false
	# Back to the start zoom, then to the map's limits and back.
	for i in 2:
		map_first._button(map_centre, MOUSE_BUTTON_WHEEL_UP)
	await kit.seconds(0.3)
	return await _limits("split", "70m_layout_zoom_out_limit", "70n_layout_zoom_in_limit")


## The wheel over the map's centre until the map's zoom stops, out then in (shots `out_shot`,
## `in_shot`): fails unless it stops at the map's limit and the 3D view still agrees (`_agrees`).
## Back to the start zoom after.
func _limits(what: String, out_shot: String, in_shot: String) -> bool:
	var start: float = main.map_camera.zoom.x
	var over: Vector2 = main._map_rect().get_center()
	for s in [[-1, main.map_camera.ZOOM_MIN, out_shot], [1, main.map_camera.ZOOM_MAX, in_shot]]:
		kit.hover(over)
		await _frames(2)
		for i in NOTCHES:
			var zoom: float = main.map_camera.zoom.x
			map_first._button(over, MOUSE_BUTTON_WHEEL_UP if s[0] > 0 else MOUSE_BUTTON_WHEEL_DOWN)
			await _frames(2)
			if main.map_camera.zoom.x == zoom:
				break
		await kit.park_mouse()  # the 3D view glides to the map's centre meanwhile
		var limit := "%s, map zoom %s limit" % [what, "out" if s[0] < 0 else "in"]
		var m := _measure(limit)
		print("layout limit %s: map zoom %.3f (limit %.3f), 3D view %.2f m tall (limits %.2f to %.2f)" % [
			limit, main.map_camera.zoom.x, s[1], main.camera.size, main.rig.zoom_min, main.rig.zoom_max])
		if not is_equal_approx(main.map_camera.zoom.x, s[1]):
			return kit.fail("layout shots: %s, the wheel stops the map at zoom %.3f, not %.3f" % [limit,
				main.map_camera.zoom.x, s[1]])
		if not _agrees(m, limit) or not await map_first._shot(s[2]):
			return false
	main.map_camera.set_zoom_level(start)
	await kit.seconds(0.3)
	return true


## Both views' scale on screen and where they look: the map's pixels a cell (its canvas
## transform), the 3D view's pixels a metre (10 m across the view through the 3D view's own
## camera), the map's centre cell, the 3D look-at point and the floor cell at the 3D view's centre.
func _measure(what: String) -> Dictionary:
	var cam: Camera3D = main._inset_camera
	var look: Vector3 = main.rig.position
	var across: Vector3 = cam.global_basis.x * 10.0
	var px_m: float = cam.unproject_position(look + across).distance_to(cam.unproject_position(look)) / 10.0
	var map_px: float = main.slice.get_global_transform_with_canvas().get_scale().x * main.slice.cell_size()
	var middle := Vector2(main.inset_view.size) / 2.0
	var from: Vector3 = cam.project_ray_origin(middle)
	var dir: Vector3 = cam.project_ray_normal(middle)
	var floor_y := float(main.sim.view_level())
	var hit := from + dir * ((floor_y - from.y) / dir.y)
	var m: Dictionary = {"map_px": map_px, "px_m": px_m, "centre": main.map_camera.position / main.slice.cell_size(),
		"look": Vector2(look.x, look.z), "floor_cell": Vector2i(Vector2(hit.x, hit.z).floor())}
	print("layout measure %s: map %.3f px/cell (zoom %.3f), 3D %.3f px/m (size %.2f m, %d px tall), ratio %.4f (link %.4f), map centre %s, 3D looks at %s, floor cell at its centre %s" % [
		what, map_px, main.map_camera.zoom.x, px_m, main.camera.size, main.inset_view.size.y,
		px_m / map_px, main._zoom_link(), m.centre, m.look, m.floor_cell])
	return m


## The 3D view at _zoom_link() times the map's scale, looking at the map's centre, its centre
## pixel on the map's centre cell or a neighbour.
func _agrees(m: Dictionary, what: String) -> bool:
	var ratio: float = m.px_m / m.map_px
	if absf(ratio / main._zoom_link() - 1.0) > TOLERANCE:
		return kit.fail("layout shots: %s, the 3D view's scale is %.4f times the map's, not %.4f" % [
			what, ratio, main._zoom_link()])
	var centre: Vector2 = m.centre
	if m.look.distance_to(centre) > CENTRE_TOLERANCE:
		return kit.fail("layout shots: %s, the 3D view looks at %s, not the map's centre %s" % [what, m.look, centre])
	var cell := Vector2i(centre.floor())
	var off: Vector2i = (m.floor_cell - cell).abs()
	if off.x > 1 or off.y > 1:
		return kit.fail("layout shots: %s, the 3D view's centre shows cell %s, the map's centre is %s" % [
			what, m.floor_cell, cell])
	return true


## K in the default screen: the legend shows, clear of every other part.
func _legend() -> bool:
	kit.key(KEY_K)
	await kit.seconds(0.3)
	print("layout legend on=%s visible=%s rect=%s" % [main.legend_on, main.map_legend.visible,
		main.map_legend.get_global_rect()])
	if not main.legend_on or not main.map_legend.visible:
		return kit.fail("layout shots: K does not show the legend in the default screen")
	if not await map_first._shot("70h_layout_legend"):
		return false
	kit.key(KEY_K)
	await kit.seconds(0.3)
	return true


## V: the map alone, then the small inset; V back to the split; Tab: the full-screen 3D view at
## the split's 3D scale, its wheel zooming the map too; Tab back.
func _other_views() -> bool:
	kit.key(KEY_V)
	await kit.seconds(0.5)
	if main.inset_size != main.INSET_HIDDEN or main.inset.visible or main.journal.mouse_filter == Control.MOUSE_FILTER_STOP:
		return kit.fail("layout shots: V does not go from the split to the map alone")
	if not _help_fits("map alone") or not await map_first._shot("70i_layout_full_map"):
		return false
	kit.key(KEY_V)
	await kit.seconds(0.5)
	if main.inset_size != main.INSET_SMALL or not main.inset.visible:
		return kit.fail("layout shots: V does not go on to the small inset")
	var small := _measure("small inset")
	if not _agrees(small, "small inset") or not _help_fits("small inset") \
			or not await map_first._shot("70j_layout_small_inset"):
		return false
	if not await _limits("small inset", "70o_layout_small_zoom_out_limit", "70p_layout_small_zoom_in_limit"):
		return false
	kit.key(KEY_V)
	await kit.seconds(0.5)
	if main.inset_size != main.INSET_SPLIT:
		return kit.fail("layout shots: V does not come back to the split")
	var split := _measure("split again")
	if not _agrees(split, "split again"):
		return false
	kit.key(KEY_TAB)
	await kit.seconds(0.8)
	var px_m: float = main.get_viewport().get_visible_rect().size.y / main.camera.size
	print("layout full_3d view_2d=%s size=%.2f px/m=%.3f split px/m=%.3f" % [main.view_2d, main.camera.size,
		px_m, split.px_m])
	if main.view_2d or absf(px_m / split.px_m - 1.0) > TOLERANCE:
		return kit.fail("layout shots: Tab to the full-screen 3D view changes its scale (%.3f px/m, %.3f in the split)" % [
			px_m, split.px_m])
	if not _help_fits("full 3D") or not await map_first._shot("70k_layout_full_3d"):
		return false
	if not await _limits_3d():
		return false
	var zoom: float = main.map_camera.zoom.x
	var middle: Vector2 = main.get_viewport().get_visible_rect().size / 2.0
	kit.hover(middle)
	await _frames(2)
	map_first._button(middle, MOUSE_BUTTON_WHEEL_UP)
	await kit.seconds(0.3)
	var map_step: float = main.map_camera.zoom.x / zoom
	print("layout full_3d wheel: map zoom x%.4f, 3D size %.2f" % [map_step, main.camera.size])
	if absf(map_step / main.map_camera.ZOOM_STEP - 1.0) > TOLERANCE:
		return kit.fail("layout shots: the full-screen 3D view's wheel moves the map's zoom x%.4f" % map_step)
	await kit.park_mouse()
	kit.key(KEY_TAB)
	await kit.seconds(0.5)
	if not main.view_2d:
		return kit.fail("layout shots: Tab does not come back to the map")
	if not _agrees(_measure("back from 3D"), "back from 3D"):
		return false
	main.map_first = false
	main.set_view_2d(false)
	main.set_level_cut(false)
	return true


## The full-screen 3D view's wheel to its limits, out then in: fails unless the map's zoom stops at
## its own limit there and the two scales stay linked (to TOLERANCE). Back to the zoom it found.
func _limits_3d() -> bool:
	var size: float = main.camera.size
	var middle: Vector2 = main.get_viewport().get_visible_rect().size / 2.0
	var view_y: float = main.get_viewport().get_visible_rect().size.y
	for s in [[-1, main.map_camera.ZOOM_MIN], [1, main.map_camera.ZOOM_MAX]]:
		kit.hover(middle)
		await _frames(2)
		for i in NOTCHES:
			var was: float = main.camera.size
			map_first._button(middle, MOUSE_BUTTON_WHEEL_UP if s[0] > 0 else MOUSE_BUTTON_WHEEL_DOWN)
			await _frames(2)
			if main.camera.size == was:
				break
		var ratio: float = view_y / main.camera.size / (main.slice.cell_size() * main.map_camera.zoom.x)
		print("layout limit full 3D %s: 3D view %.2f m tall (limits %.2f to %.2f), map zoom %.3f, ratio %.4f (link %.4f)" % [
			"out" if s[0] < 0 else "in", main.camera.size, main.rig.zoom_min, main.rig.zoom_max,
			main.map_camera.zoom.x, ratio, main._zoom_link()])
		if not is_equal_approx(main.map_camera.zoom.x, s[1]) or absf(ratio / main._zoom_link() - 1.0) > TOLERANCE:
			return kit.fail("layout shots: the full-screen 3D view's wheel stops at %.2f m with the map at zoom %.3f (ratio %.4f), not at the map's limit %.3f" % [
				main.camera.size, main.map_camera.zoom.x, ratio, s[1]])
	main.rig.set_zoom(size)
	await kit.park_mouse()
	return true


## The help in view `what` no taller than at aee9151 (HELP_BEFORE), at 1280 x 720; printed always.
func _help_fits(what: String) -> bool:
	var view: Vector2 = main.get_viewport().get_visible_rect().size
	var height: float = main.help.size.y
	print("layout help %s: %.0f px tall, %d lines (before: %.0f px at 1280 x 720)" % [what, height,
		main.help.get_line_count(), HELP_BEFORE[what]])
	if view == Vector2(1280, 720) and height > HELP_BEFORE[what]:
		return kit.fail("layout shots: the help in the %s is %.0f px tall, taller than before (%.0f)" % [
			what, height, HELP_BEFORE[what]])
	return true


func _frames(n: int) -> void:
	for i in n:
		await kit.node.get_tree().process_frame
