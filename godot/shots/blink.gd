extends RefCounted
## Shots 42a to 42f, the blink of a target a dwarf has taken, before map_first.gd
## (`--blink-only` runs it alone), on a new game of the seed-42 world with two dwarves, free time
## off. A room ordered into the mountain's west face (area.gd's FACE: only its face is in reach), on the map, the
## dwarves caught walking to the blocks they took, time stopped: the blink in the plain look on
## and dim (42a, 42b), then in the lively look with the scanlines (F7) at the top and the bottom
## of its pulse (42c, 42d). Then the room dug, a stockpile laid out on the meadow and a dwarf
## caught walking to a stone he will haul: the stone on and dim in the plain look (42e, 42f). Each
## pair fails unless its two images differ, and only inside the cells that blink
## (TerrierSlice.taken_cells).

const ShotKit := preload("res://shots/kit.gd")
const FAST := 4.0
## The dwarves' level, the room (corner blocks on it) and the stockpile (corner floor blocks).
const LEVEL := 7
const FACE := [Vector3i(22, LEVEL, 21), Vector3i(25, LEVEL, 24)]
const PILE := [Vector3i(16, LEVEL - 1, 21), Vector3i(18, LEVEL - 1, 24)]
## Blink clock times (seconds) of the two states, from lively.rs: the plain look's on and dim
## (BLINK_PLAIN_PERIOD 1.4 s: a quarter and three quarters into a cycle), the lively pulse's top
## and bottom (BLINK_PERIOD 1 s: the start and the middle of a cycle).
const PLAIN := [0.35, 1.05]
const LIVELY := [0.0, 0.5]

var kit: ShotKit
var main: Node3D


func _init(shot_kit: ShotKit) -> void:
	kit = shot_kit
	main = kit.main


func run() -> bool:
	if main.sim.seed != 42:
		return kit.fail("blink shots: made for seed 42, not %d" % main.sim.seed)
	main.sim.set_dwarf_count(2)
	main.sim.set_free_time(false)
	main.add_dwarf_views()
	main.set_tool(main.tool_index("dig"))
	main.rig.follow = null
	main.sim.set_view_level(LEVEL)
	main.set_view_2d(true)
	main.slice.lively = false
	main.slice.scanlines = false
	await kit.park_mouse()
	var given: Dictionary = main.sim.order_area(FACE[0], FACE[1])
	main._refresh_markers()
	print("blink_room %s" % given.text)
	if not given.ok:
		return kit.fail("blink shots: the room was not ordered (%s)" % given.text)
	_look_at(Vector2(21.0, 22.5), 4.0)
	if not await _caught("the room"):
		return false
	if not await _pair("42a_blink_order_plain_on", "42b_blink_order_plain_dim", false, PLAIN):
		return false
	main.slice.scanlines = true
	var lively_ok: bool = await _pair("42c_blink_order_lively_top", "42d_blink_order_lively_bottom",
		true, LIVELY)
	main.slice.scanlines = false
	main.slice.lively = false
	if not lively_ok:
		return false
	Engine.time_scale = FAST
	var start := Time.get_ticks_msec()
	while not main.sim.designated_blocks().is_empty():
		if Time.get_ticks_msec() - start > 120000:
			Engine.time_scale = 1.0
			return kit.fail("blink shots: the room not dug in 120 s")
		await kit.node.get_tree().process_frame
	main._refresh_markers()
	var laid: Dictionary = main.sim.stockpile(PILE[0], PILE[1])
	print("blink_stockpile %s" % laid.text)
	if not laid.ok:
		Engine.time_scale = 1.0
		return kit.fail("blink shots: no stockpile (%s)" % laid.text)
	if not await _caught("a stone"):
		return false
	var ok: bool = await _pair("42e_blink_stone_plain_on", "42f_blink_stone_plain_dim", false, PLAIN)
	Engine.time_scale = 1.0
	return ok


## Runs the game fast until a cell blinks (a dwarf walks to what he took: `what`), then stops
## time; fails after 60 s.
func _caught(what: String) -> bool:
	Engine.time_scale = FAST
	var start := Time.get_ticks_msec()
	while main.slice.taken_cells().is_empty():
		if Time.get_ticks_msec() - start > 60000:
			Engine.time_scale = 1.0
			return kit.fail("blink shots: no dwarf on his way to %s in 60 s" % what)
		await kit.node.get_tree().process_frame
	Engine.time_scale = 0.0
	var cells: Array = main.slice.taken_cells()
	var at := Vector2.ZERO
	for c in cells:
		at += Vector2(c) + Vector2(0.5, 0.5)
	_look_at(at / cells.size(), 4.0)
	await _frames(5)
	print("blink_caught %s cells=%s" % [what, cells])
	return true


## The map in the `lively` look at the blink clock's two `times`, saved as `a` and `b`; fails
## unless they differ, and only inside the blinking cells.
func _pair(a: String, b: String, lively: bool, times: Array) -> bool:
	main.slice.lively = lively
	await _frames(5)
	var images: Array[Image] = []
	for i in 2:
		main.slice.blink_clock = times[i]
		await _frames(3)
		await RenderingServer.frame_post_draw
		var image := kit.node.get_viewport().get_texture().get_image()
		var path := kit.out_dir.path_join([a, b][i] + ".png")
		print("shots: saved %s (%s)" % [path, error_string(image.save_png(path))])
		images.append(image)
	var cells: Array = main.slice.taken_cells()
	var rects: Array[Rect2] = []
	var size: float = main.slice.cell_size()
	for c in cells:
		var r: Rect2 = main.slice.get_global_transform_with_canvas() * Rect2(Vector2(c) * size, Vector2.ONE * size)
		rects.append(r.grow(1.0))
	var diff := _diff(images[0], images[1])
	var outside := 0
	var inside := 0
	for p in diff:
		if rects.any(func(r: Rect2): return r.has_point(Vector2(p) + Vector2(0.5, 0.5))):
			inside += 1
		else:
			outside += 1
	print("blink_pair %s/%s cells=%s pixels_inside=%d pixels_outside=%d" % [a, b, cells, inside,
		outside])
	if inside == 0 or outside > 0:
		Engine.time_scale = 1.0
		return kit.fail("blink shots: %s and %s differ in %d pixels inside the blinking cells %s and %d outside" % [
			a, b, inside, cells, outside])
	return true


## The pixels (x, y) where two images of one size differ, row by row.
func _diff(a: Image, b: Image) -> Array[Vector2i]:
	var out: Array[Vector2i] = []
	var da := a.get_data()
	var db := b.get_data()
	var w := a.get_width()
	var bpp := da.size() / (w * a.get_height())
	var row := w * bpp
	for y in a.get_height():
		if da.slice(y * row, (y + 1) * row) == db.slice(y * row, (y + 1) * row):
			continue
		for x in w:
			var i := y * row + x * bpp
			if da.slice(i, i + bpp) != db.slice(i, i + bpp):
				out.append(Vector2i(x, y))
	return out


## `n` frames drawn (time may be stopped).
func _frames(n: int) -> void:
	for i in n:
		await kit.node.get_tree().process_frame


## The map camera on cell coordinates `at` (x, z; cell centres at .5), at `zoom`.
func _look_at(at: Vector2, zoom: float) -> void:
	main.map_camera.position = at * main.slice.cell_size()
	main.map_camera.set_zoom_level(zoom)
