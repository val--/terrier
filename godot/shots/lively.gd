extends RefCounted
## Shots 32, the 2D map's lively look (lively.rs, TerrierSlice), last of the run, on new games of
## the seed-42 world. Motion does not show in one still, so each effect is a strip of frames a
## few frames apart, slowed down, assembled into one image in `lively/`:
## one dwarf, free time off: his walk to a dig and his stop (32a: glide, stretch, hop, squash),
## the first hits (32b: sparks, jolt), the breaking hit (32c: flash, dust puff), then the trench
## and ramp down of unknown.gd, whose first swing finds the cavern three levels down, filmed on
## the cavern's level (32d: the wave). Then a group of 8 adjacent dwarves (32l, a new game,
## free time off). Then 50 dwarves on free time: the map's cost, plain against lively (printed),
## two dwarves passing (32e: on edge), a chat (32f: lean, sign between the two), dwarves on the level and
## one and two levels below (32j, by a pit in two steps they dig for it), a north-south chat face to face (32k), one with no other dwarf
## next to it (32m: sign above) and one with a dwarf north of it (32n: sign beside), the glow close
## up, plain and lively frames alternated, game time stopped (32g), and the scanlines (32h: a corner
## and the centre). F6 must switch the look, F7 the scanlines. Fails when an effect does not happen in
## time.

const ShotKit := preload("res://shots/kit.gd")
const FAST := 4.0
## Game speed while a strip is filmed (llvmpipe draws a frame in about 0.1 s).
const SLOW := 0.1
## Seed 42, as in unknown.gd: the trench's two floor blocks, the ramp down carved into the first
## (rising +x) whose first swing finds the cavern under it, the cavern's level and centre.
const TRENCH: Array[Vector3i] = [Vector3i(15, 5, 28), Vector3i(14, 5, 28)]
const OPENING := Vector3i(14, 4, 28)
const CAVERN_LEVEL := 3
const CENTRE := Vector3i(13, 3, 27)
const CROWD := 50
## Frames averaged for each look in the cost measure, and how many times the two alternate.
const COST_FRAMES := 60
const COST_ROUNDS := 2

var kit: ShotKit
var main: Node3D
var dir := ""
var _impacts: Array[Dictionary] = []


func _init(shot_kit: ShotKit) -> void:
	kit = shot_kit
	main = kit.main
	dir = kit.out_dir.path_join("lively")


func run() -> bool:
	if main.sim.seed != 42:
		return kit.fail("lively shots: made for seed 42, not %d" % main.sim.seed)
	DirAccess.make_dir_recursive_absolute(dir)
	_new_game(1, false)
	main.set_view_2d(true)
	await kit.park_mouse()
	kit.key(KEY_F6)
	await kit.seconds(0.1)
	if not main.slice.lively:
		return kit.fail("lively shots: F6 did not turn the lively look on")
	main.dwarves[0].impact.connect(func(e): _impacts.append(e))
	if not await _dig_and_discover():
		return false
	if not await _group():  # 8 dwarves, before the 50: main only ever adds dwarf views
		return false
	_new_game(CROWD, true)
	main.set_view_2d(true)
	var centre := Vector2.ZERO
	for i in CROWD:
		var c: Vector3i = main.sim.dwarf_cell(i)
		centre += Vector2(c.x + 0.5, c.z + 0.5) / CROWD
	_look_at(centre, 3.0)
	Engine.time_scale = FAST
	await kit.seconds(8.0 / FAST)  # they spread out
	Engine.time_scale = 1.0
	await _cost()
	if not await _crossing():
		return false
	if not await _chat("32f_chat_lean_sign"):
		return false
	if not await _depths():
		return false
	if not await _chat("32k_chat_north_south", true):
		return false
	if not await _chat("32m_chat_north_south_alone", true, _alone):
		return false
	var north_held := func(n: Vector3i, _s: Vector3i, pair: Array) -> bool:
		return _shown_on(n.x, n.z - 1, pair)
	if not await _chat("32n_chat_north_south_dwarf_north", true, north_held):
		return false
	if not await _chat("32o_chat_north_south_screen_edge", true, Callable(), true):
		return false
	if not await _glow():
		return false
	if not await _scanlines():
		return false
	main.slice.lively = false
	main.set_view_2d(false)
	return true


## A new game on the same seed with `count` dwarves, free time `free`, the level cut off.
func _new_game(count: int, free: bool) -> void:
	main.sim.set_dwarf_count(count)
	main.sim.set_free_time(free)
	main.add_dwarf_views()
	main._refresh_markers()
	if main.world.level_mode():
		main.set_level_cut(false)


## The map camera on cell coordinates `at` (x, z; cell centres at .5), at `zoom`.
func _look_at(at: Vector2, zoom: float) -> void:
	main.map_camera.position = at * main.slice.cell_size()
	main.map_camera.set_zoom_level(zoom)


## The screen rectangle `size` px around a point of the map in cell coordinates (x, z).
func _crop_at(at: Vector2, size: Vector2i) -> Rect2i:
	var screen: Vector2 = main.slice.get_global_transform_with_canvas() * (at * main.slice.cell_size())
	var r := Rect2i(Vector2i(screen) - size / 2, size)
	return r.intersection(Rect2i(Vector2i.ZERO, Vector2i(kit.node.get_viewport().get_visible_rect().size)))


func _grab(crop: Rect2i) -> Image:
	return kit.node.get_viewport().get_texture().get_image().get_region(crop)


## Keeps `count` frames `dt` game seconds apart, the first one now, cropped to `crop`, and saves
## them side by side as `lively/<name>.png`.
func _strip(name: String, crop: Rect2i, count: int, dt: float, frames: Array[Image] = []) -> void:
	var clock := 0.0
	var next := 0.0
	var first := frames.size()
	while frames.size() < first + count:
		await RenderingServer.frame_post_draw
		if clock + 1e-6 >= next:
			frames.append(_grab(crop))
			next += dt
		clock += kit.node.get_process_delta_time()
	kit.save_sheet(name, frames, -1, dir.path_join(name + ".png"))


## Waits (real seconds at most `limit`) until `done` is true, checked every frame. False when it
## never is.
func _until(done: Callable, limit: float) -> bool:
	var start := Time.get_ticks_msec()
	while not done.call():
		if Time.get_ticks_msec() - start > limit * 1000.0:
			return false
		await kit.node.get_tree().process_frame
	return true


## 32a to 32d: one dwarf digs the trench, then its ramp down finds the cavern.
func _dig_and_discover() -> bool:
	var target: Vector3i = TRENCH[0]
	var spot := Vector2(target.x + 0.5, target.z + 0.5)
	main.sim.set_view_level(target.y + 1)
	main._on_level_changed()
	_look_at(spot, 6.0)
	if not await kit.pick_tool("dig"):
		return false
	var error: String = main.sim.order(target, Vector3i.ZERO)
	if not error.is_empty():
		return kit.fail("lively shots: the trench at %s refused: %s" % [target, error])
	main._refresh_markers()
	# Fast until he is a few cells away; then slowed, the last frames kept until he has stopped.
	Engine.time_scale = FAST
	var near := func() -> bool:
		var c: Vector3i = main.sim.dwarf_cell(0)
		return absi(c.x - target.x) + absi(c.z - target.z) <= 3
	if not await _until(near, 60.0):
		Engine.time_scale = 1.0
		return kit.fail("lively shots: the dwarf did not walk to the trench")
	Engine.time_scale = SLOW
	var crop := _crop_at(spot, Vector2i(336, 252))
	var ring: Array[Image] = []
	var clock := 0.0
	var next := 0.0
	var start := Time.get_ticks_msec()
	while main.sim.dwarf_activity(0) != "digging":
		await RenderingServer.frame_post_draw
		if clock + 1e-6 >= next:
			ring.append(_grab(crop))
			if ring.size() > 4:
				ring.remove_at(0)
			next += 0.12
		clock += kit.node.get_process_delta_time()
		if Time.get_ticks_msec() - start > 120000:
			Engine.time_scale = 1.0
			return kit.fail("lively shots: the dwarf did not start digging")
	await _strip("32a_glide_stretch_stop", crop, 3, 0.1, ring)

	# The first hit: sparks from the struck side, the dwarf jolts.
	_impacts.clear()
	if not await _until(func(): return not _impacts.is_empty(), 120.0):
		Engine.time_scale = 1.0
		return kit.fail("lively shots: no dig hit")
	var counts: Dictionary = main.slice.effect_counts()
	print("shots: lively, hit %d/%d: %s" % [_impacts[0].hit, _impacts[0].hits_needed, counts])
	if counts.sparks == 0:
		Engine.time_scale = 1.0
		return kit.fail("lively shots: a dig hit on the map threw no sparks")
	await _strip("32b_dig_sparks", crop, 6, 0.05)
	# The breaking hit: flash, sparks and dust.
	var needed: int = _impacts[0].hits_needed
	Engine.time_scale = FAST
	var before_break := func() -> bool:
		return not _impacts.is_empty() and _impacts[-1].hit >= needed - 1 \
			and main.sim.dwarf_next_hit_in(0) < 0.5
	if not await _until(before_break, 60.0):
		Engine.time_scale = 1.0
		return kit.fail("lively shots: the trench block did not near its break")
	Engine.time_scale = SLOW
	_impacts.clear()
	if not await _until(func(): return not _impacts.is_empty(), 60.0):
		Engine.time_scale = 1.0
		return kit.fail("lively shots: no breaking hit")
	counts = main.slice.effect_counts()
	print("shots: lively, break %d/%d: %s" % [_impacts[0].hit, _impacts[0].hits_needed, counts])
	if counts.dust == 0:
		Engine.time_scale = 1.0
		return kit.fail("lively shots: the breaking hit puffed no dust")
	await _strip("32c_dig_break_puff", crop, 8, 0.07)
	Engine.time_scale = 1.0
	if not await _wait_orders():
		return false

	# The other trench block, then the ramp down, seen on the cavern's level.
	if not main.sim.order(TRENCH[1], Vector3i.ZERO).is_empty():
		return kit.fail("lively shots: the second trench block refused")
	main._refresh_markers()
	if not await _wait_orders():
		return false
	main.sim.set_view_level(CAVERN_LEVEL)
	main._on_level_changed()
	_look_at(Vector2(CENTRE.x + 0.5, CENTRE.z + 0.5), 3.5)
	await kit.seconds(0.3)
	if not await kit.pick_tool("ramp_down"):
		return false
	error = main.sim.order(OPENING, Vector3i(1, 0, 0))
	if not error.is_empty():
		return kit.fail("lively shots: the ramp down at %s refused: %s" % [OPENING, error])
	main._refresh_markers()
	Engine.time_scale = 0.25
	if not await _until(func(): return main.slice.effect_counts().waves > 0, 90.0):
		Engine.time_scale = 1.0
		return kit.fail("lively shots: no discovery wave (message: %s)" % main.message.text)
	await _strip("32d_discovery_wave", _crop_at(Vector2(CENTRE.x + 0.5, CENTRE.z + 0.5), Vector2i(560, 392)), 6, 0.18)
	Engine.time_scale = 1.0
	if not await _wait_orders():
		return false
	return await kit.pick_tool("dig")


func _wait_orders() -> bool:
	Engine.time_scale = FAST
	var done := await _until(func(): return main.sim.designated_blocks().is_empty(), 90.0)
	Engine.time_scale = 1.0
	return done or kit.fail("lively shots: orders not done after 90 s (%s)" % main.message.text)


## The map's draw time and the frame's, plain against lively, with the crowd on screen.
func _cost() -> void:
	var vp: RID = kit.node.get_viewport().get_viewport_rid()
	RenderingServer.viewport_set_measure_render_time(vp, true)
	var sums := {true: [0.0, 0.0, 0.0, 0.0], false: [0.0, 0.0, 0.0, 0.0]}
	for r in COST_ROUNDS:
		for lively in [false, true]:
			main.slice.lively = lively
			for k in 5:  # settle
				await RenderingServer.frame_post_draw
			var last := Time.get_ticks_usec()
			for k in COST_FRAMES:
				await RenderingServer.frame_post_draw
				var now := Time.get_ticks_usec()
				var s: Array = sums[lively]
				s[0] += main.slice.draw_usec
				s[1] += RenderingServer.viewport_get_measured_render_time_cpu(vp) * 1000.0
				s[2] += RenderingServer.viewport_get_measured_render_time_gpu(vp) * 1000.0
				s[3] += now - last
				last = now
	RenderingServer.viewport_set_measure_render_time(vp, false)
	var n := float(COST_FRAMES * COST_ROUNDS)
	for lively in [false, true]:
		var s: Array = sums[lively]
		print("shots: lively cost, %d dwarves (%d on screen level), %s: map draw %d us, render CPU %d us, GPU %d us, frame %d us (%s build, %d frames)" % [
			CROWD, _on_level(), "lively" if lively else "plain", s[0] / n, s[1] / n, s[2] / n,
			s[3] / n, TerrierSim.build_profile(), n])


func _on_level() -> int:
	var count := 0
	for i in main.sim.dwarf_count():
		if main.sim.dwarf_cell(i).y == main.sim.view_level():
			count += 1
	return count


## 32e: two dwarves on the shown level about to share a cell (passing through one, or swapping
## two), filmed close up, slowed down.
func _crossing() -> bool:
	var pair := []
	var find := func() -> bool:
		for i in main.sim.dwarf_count():
			var a: Dictionary = main.sim.dwarf_move(i)
			if a.kind != "walk" or a.progress > 0.3 or main.sim.dwarf_cell(i).y != main.sim.view_level():
				continue
			for j in range(i + 1, main.sim.dwarf_count()):
				var b: Dictionary = main.sim.dwarf_move(j)
				if b.kind != "walk" or b.progress > 0.3:
					continue
				var same: bool = a.to.is_equal_approx(b.to)
				var swap: bool = a.to.is_equal_approx(b.from) and b.to.is_equal_approx(a.from)
				if same or swap:
					pair.assign([i, j, a.to])
					return true
		return false
	if not await _until(find, 180.0):
		return kit.fail("lively shots: no two dwarves passed each other in 180 s")
	Engine.time_scale = SLOW
	var at: Vector3 = pair[2]
	_look_at(Vector2(at.x, at.z), 7.0)
	print("shots: lively, dwarves %d and %d pass at %s" % [pair[0], pair[1], at])
	await RenderingServer.frame_post_draw
	await _strip("32e_crossing_on_edge", _crop_at(Vector2(at.x, at.z), Vector2i(392, 280)), 6, 0.12)
	Engine.time_scale = 1.0
	return true


## Two dwarves chatting on the shown level, in a chat that goes on, filmed from their first sign up
## as `name` (`kit.chat_with_sign`: game time stopped while it looks, fails when the sign is
## late). 32f any pair; with `north_south`, a pair standing north and south of each other, face to
## face: 32k the first, 32m and 32n the first for which `around` (the northern and southern cell,
## the pair) is true; 32o: the first, the view panned so the northern one stands in its top row
## (`at_top`).
func _chat(name: String, north_south := false, around := Callable(), at_top := false) -> bool:
	var accept := func(i: int, j: int) -> bool:
		var a: Vector3i = main.sim.dwarf_cell(i)
		var b: Vector3i = main.sim.dwarf_cell(j)
		if a.y != main.sim.view_level() or b.y != main.sim.view_level():
			return false
		if north_south and (a.x != b.x or absf(main.sim.dwarf_facing(i).z) <= 0.5):
			return false
		return not around.is_valid() or around.call(a if a.z < b.z else b, b if a.z < b.z else a, [i, j])
	var framed := func(pair: Array) -> void:
		var mid := _between(pair)
		_look_at(mid, 7.0)
		if at_top:
			# The camera's centre half a view height below the top edge of the northern one's row.
			var px: float = main.slice.get_global_transform_with_canvas().get_scale().y * main.slice.cell_size()
			var north_z := mini(main.sim.dwarf_cell(pair[0]).z, main.sim.dwarf_cell(pair[1]).z)
			_look_at(Vector2(mid.x, north_z + kit.node.get_viewport().get_visible_rect().size.y / px / 2.0), 7.0)
	var pair := await kit.chat_with_sign("lively shots, %s" % name, accept, framed, 240.0 if north_south else 120.0)
	if pair.is_empty():
		return false
	var a: Vector3i = main.sim.dwarf_cell(pair[0])
	var b: Vector3i = main.sim.dwarf_cell(pair[1])
	var mid := _between(pair)
	print("shots: lively, dwarves %d and %d chat at %s and %s, looking %s and %s" % [pair[0], pair[1],
		a, b, main.sim.dwarf_facing(pair[0]), main.sim.dwarf_facing(pair[1])])
	Engine.time_scale = 0.5
	if at_top:
		main.get_node("HUD").visible = false  # the help panel would cover the top row
	await _strip(name, _crop_at(mid, Vector2i(336, 252)), 5, 0.28)
	main.get_node("HUD").visible = true
	Engine.time_scale = 1.0
	return true


## The point halfway between the cells of dwarves `pair` (cell coordinates, x and z).
func _between(pair: Array) -> Vector2:
	var a: Vector3i = main.sim.dwarf_cell(pair[0])
	var b: Vector3i = main.sim.dwarf_cell(pair[1])
	return Vector2(a.x + b.x + 1, a.z + b.z + 1) / 2.0


## Whether the map shows a dwarf other than those in `skip` on cell (x, z).
func _shown_on(x: int, z: int, skip: Array) -> bool:
	for k in main.sim.dwarf_count():
		var c: Vector3i = main.sim.dwarf_cell(k)
		if c.x == x and c.z == z and k not in skip and _depth(k) >= 0:
			return true
	return false


## No other dwarf the map shows next to the north-south pair `pair` on `n` and `s`, nor north of it.
func _alone(n: Vector3i, s: Vector3i, pair: Array) -> bool:
	for z in range(n.z - 1, s.z + 2):
		for x in range(n.x - 1, n.x + 2):
			if _shown_on(x, z, pair):
				return false
	return true


## 32g: the glow close up, game time stopped: a queued order, the hover and dwarves, the plain
## and the lively look alternated.
func _glow() -> bool:
	var level: int = main.sim.view_level()
	var cs: float = main.slice.cell_size()
	var d: Vector3i = main.sim.dwarf_cell(0)
	_look_at(Vector2(d.x + 0.5, d.z + 0.5), 6.0)
	await kit.seconds(0.2)
	main.set_tool(main.tool_index("dig_down"))
	# A block a few cells from dwarf 0, ordered; the hover on the cell next to it.
	var target := {}
	var best := INF
	for z in range(d.z - 6, d.z + 7):
		for x in range(d.x - 6, d.x + 7):
			var hit: Dictionary = main.slice.pick((Vector2(x, z) + Vector2(0.5, 0.5)) * cs)
			var far := Vector2(x - d.x, z - d.z).length()
			if hit.hit and hit.dig_error.is_empty() and not hit.waits and far >= 2.0 and far < best:
				best = far
				target = hit
	if target.is_empty():
		return kit.fail("lively shots: nothing to dig near dwarf 0 for the glow")
	Engine.time_scale = 0.0
	main.sim.order(target.block, Vector3i.ZERO)
	main.set_tool(main.tool_index("dig"))
	main._refresh_markers()
	var cell: Vector2i = target.cell
	var hovered := Vector2(cell.x + 1.5, cell.y + 0.5)
	kit.hover(main.slice.get_global_transform_with_canvas() * (hovered * cs))
	var mid := (Vector2(cell) + Vector2(d.x, d.z)) / 2.0 + Vector2(0.5, 0.5)
	var crop := _crop_at(mid, Vector2i(336, 252))
	var frames: Array[Image] = []
	for lively in [false, true, false, true]:
		main.slice.lively = lively
		await RenderingServer.frame_post_draw
		await RenderingServer.frame_post_draw
		frames.append(_grab(crop))
	kit.save_sheet("32g_glow_plain_lively", frames, -1, dir.path_join("32g_glow_plain_lively.png"))
	Engine.time_scale = 1.0  # before any timer: they run on game time
	await kit.park_mouse()
	print("shots: lively, glow around the order on %s (level %d), hover on %s" % [target.block, level, hovered])
	return true


## 32h: the scanlines and vignette (F7) over the lively look: a corner and the centre.
func _scanlines() -> bool:
	main.map_camera.set_zoom_level(3.0)
	kit.key(KEY_F7)
	await kit.seconds(0.1)
	if not main.slice.scanlines:
		return kit.fail("lively shots: F7 did not turn the scanlines on")
	var view := Vector2i(kit.node.get_viewport().get_visible_rect().size)
	var frames: Array[Image] = []
	var corner := Rect2i(Vector2i(view.x - 400, view.y - 300), Vector2i(400, 300))
	var centre := Rect2i(view / 2 - Vector2i(200, 150), Vector2i(400, 300))
	for crop in [corner, centre, corner, centre]:
		await kit.seconds(0.15)
		await RenderingServer.frame_post_draw
		frames.append(_grab(crop))
	kit.save_sheet("32h_scanlines", frames, -1, dir.path_join("32h_scanlines.png"))
	await kit.shot("32h_scanlines_full_view")
	kit.key(KEY_F7)
	await kit.seconds(0.1)
	return not main.slice.scanlines or kit.fail("lively shots: F7 did not turn the scanlines off")


## How many levels below the shown level dwarf `i` stands if the map shows him, else -1.
func _depth(i: int) -> int:
	var c: Vector3i = main.sim.dwarf_cell(i)
	var level: int = main.sim.view_level()
	if c.y > level:
		return -1
	var hit: Dictionary = main.slice.pick((Vector2(c.x, c.z) + Vector2(0.5, 0.5)) * main.slice.cell_size())
	var ground := c if main.sim.ramp_at(c) != Vector3i.ZERO else c + Vector3i.DOWN
	return level - c.y if hit.hit and hit.block == ground else -1


## 32j: dwarves on the shown level and one and two levels below it in one view, game time
## stopped, the plain and the lively look alternated: below the level, smaller, dimmer, no glow.
## On free time dwarves keep to their level where they can, so a pit in two steps is dug first, and
## its floors dug on while the view is looked for: the diggers stand on them.
func _depths() -> bool:
	Engine.time_scale = FAST
	var pit := []  # its corner's block, once dug
	if not await _dig_pit(pit):
		Engine.time_scale = 1.0
		return false
	var deeper := [0]
	var found := {}
	var start_level: int = main.sim.view_level()
	var find := func() -> bool:
		if main.sim.designated_blocks().is_empty() and deeper[0] < 2:
			deeper[0] += 1
			main.set_tool(main.tool_index("dig_down"))
			for step in _pit_steps(pit[0] + Vector3i.DOWN * deeper[0]):
				main.sim.order_area(step[0], step[1])
			main.set_tool(main.tool_index("dig"))
		for level in range(main.sim.world_size().y - 1, 0, -1):
			main.sim.set_view_level(level)
			var at := {0: [], 1: [], 2: []}
			for i in main.sim.dwarf_count():
				var d := _depth(i)
				if d >= 0 and d <= 2:
					var c: Vector3i = main.sim.dwarf_cell(i)
					at[d].append(Vector2(c.x, c.z))
			for a in at[0]:
				var near := func(b: Vector2) -> bool: return absf(b.x - a.x) <= 5 and absf(b.y - a.y) <= 3
				var one: Array = at[1].filter(near)
				var two: Array = at[2].filter(near)
				if not one.is_empty() and not two.is_empty():
					found.assign({level = level, at = (a + one[0] + two[0]) / 3.0 + Vector2(0.5, 0.5)})
					return true
		main.sim.set_view_level(start_level)
		return false
	Engine.time_scale = FAST
	var ok := await _until(find, 120.0)
	Engine.time_scale = 0.0
	if not ok:
		Engine.time_scale = 1.0
		main.sim.set_view_level(start_level)
		main._on_level_changed()
		return kit.fail("lively shots: no dwarves on the level and one and two levels below together")
	print("shots: lively, three levels in view at tick %d, the pit dug %d deeper" % [main.sim.tick_count(), deeper[0]])
	main.sim.set_view_level(found.level)
	main._on_level_changed()
	_look_at(found.at, 5.0)
	var crop := _crop_at(found.at, Vector2i(560, 392))
	var frames: Array[Image] = []
	for lively in [false, true]:
		main.slice.lively = lively
		for k in 3:
			await RenderingServer.frame_post_draw
		frames.append(_grab(crop))
	kit.save_sheet("32j_depths_plain_lively", frames, -1, dir.path_join("32j_depths_plain_lively.png"))
	var depths := []
	for i in main.sim.dwarf_count():
		var c: Vector3i = main.sim.dwarf_cell(i)
		if _depth(i) >= 0 and absf(c.x + 0.5 - found.at.x) <= 7 and absf(c.z + 0.5 - found.at.y) <= 5:
			depths.append("%d at (%d, %d): %d below" % [i, c.x, c.z, _depth(i)])
	print("shots: lively, depths on level %d around %s: %s" % [found.level, found.at, depths])
	Engine.time_scale = 1.0
	main.sim.set_view_level(start_level)
	main._on_level_changed()
	return true


## A pit dug down by the crowd beside one of them: 5 by 3 blocks, then the middle 3 one deeper.
func _dig_pit(pit: Array) -> bool:
	main.set_tool(main.tool_index("dig_down"))
	var from := Vector3i.ZERO
	var given := 0
	for i in main.sim.dwarf_count():
		from = main.sim.dwarf_cell(i) + Vector3i(1, -1, -1)
		given = main.sim.check_area(from, from + Vector3i(4, 0, 2)).given
		if given == 15:
			break
	if given != 15:
		return kit.fail("lively shots: no flat ground for a pit beside a dwarf")
	for step in _pit_steps(from):
		main.sim.order_area(step[0], step[1])
		if not await _until(func() -> bool: return main.sim.designated_blocks().is_empty(), 60.0):
			return kit.fail("lively shots: the pit at %s was not dug" % from)
	main.set_tool(main.tool_index("dig"))
	pit.append(from)
	return true


## The pit's two floors, the lower in the middle of the other: [corner, corner] each, the first from `from`.
func _pit_steps(from: Vector3i) -> Array:
	return [[from, from + Vector3i(4, 0, 2)], [from + Vector3i(1, -1, 1), from + Vector3i(3, -1, 1)]]


## 32l: a group of 8 dwarves on adjacent cells (a new game, free time off), plain and lively: a
## halo each, no fog.
func _group() -> bool:
	_new_game(8, false)
	main.set_view_2d(true)
	var c: Vector3i = main.sim.dwarf_cell(0)
	main.sim.set_view_level(c.y)
	main._on_level_changed()
	var centre := Vector2.ZERO
	for i in 8:
		var d: Vector3i = main.sim.dwarf_cell(i)
		centre += Vector2(d.x + 0.5, d.z + 0.5) / 8.0
	_look_at(centre, 6.0)
	await kit.seconds(0.3)
	var crop := _crop_at(centre, Vector2i(336, 252))
	var frames: Array[Image] = []
	for lively in [false, true]:
		main.slice.lively = lively
		for k in 3:
			await RenderingServer.frame_post_draw
		frames.append(_grab(crop))
	main.slice.lively = true
	kit.save_sheet("32l_group_glow_plain_lively", frames, -1, dir.path_join("32l_group_glow_plain_lively.png"))
	var depths := []
	for i in 8:
		depths.append(_depth(i))
	print("shots: lively, a group of 8 around %s, depths %s" % [centre, depths])
	return true
