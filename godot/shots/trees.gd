extends RefCounted
## Shots 48, trees several levels tall on the map (`--trees-only` runs it alone; not in the full
## run), on a new game of the seed-42 world with one dwarf, free time off. The 5 by 5 square
## holding the most trees standing on LEVEL (TerrierSim.objects, their heights printed), seen on
## the map at LEVEL (their `♣`), one, two and three levels up (trunks `○` and crowns `♧`) and four
## up (above every crown, seen from above), in the plain look (48a to 48e), then the lively one
## (48f to 48j), and two levels up with the scanlines (48k); the legend shows only on 48c. Then a block of the mountain's west
## face (FACE) dug for a stone, a stockpile laid out on a cell next to a tree of the square, the
## stone hauled there, and the dwarf sent to fell another tree of it: caught chopping, time
## stopped, the stone stacked and the dwarf next to the trees seen two levels up, under the
## crowns (48l plain, 48m lively). Fails without such a square, a cell for the stockpile, the
## stone stacked or the dwarf chopping.
## Shots 49, the same in 3D: the square whole (49a), then cut by the level at LEVEL (through the
## trunks: the trees whole, greyed above the cut), one and two levels up (through the crowns of the
## 3- and 4-level trees) and four up (above them all), 49b to 49e; fails unless the trees are all
## hidden a level under LEVEL, and from LEVEL up show, each greyed above the level's cut height
## unless its top is on the level or under it (not greyed). The dwarf's walk to the tree he fells, followed (49f,
## a sheet; his cells beside a trunk printed), then chopping, time stopped, seen whole (49g) and
## from behind the tree (49h: his see-through silhouette); last, the map-first layout's small
## inset at the default zoom on the square (49i). Last a tree of each look and height (round and
## conifer, 3 and 4 m: the nearest to the square that can fall, not to fell) felled in view, no
## dwarf by (main.gd _fell_prop: towards +z or an open side across), seen side on, the level cut
## off and the other trees hidden, a row of frames each across its fall and rest (FALL_AT; 49j,
## its rest angles printed); fails unless each tilts and is gone after.

const ShotKit := preload("res://shots/kit.gd")
const FAST := 4.0
## The dwarf's level on seed 42 (felling.gd).
const LEVEL := 7
## Levels above LEVEL the map shots look from: the trees' own, through their trunks and crowns
## (3 or 4 levels tall), then from above them all.
const UPS := [0, 1, 2, 3, 4]
const FACE := Vector3i(22, LEVEL, 21)
const SIDE := 5
const ZOOM := 5.0
## The 3D view's height (metres) on the square.
const ZOOM_3D := 12.0
## The walk sheet: a frame each WALK_DT seconds of game time, at most WALK_FRAMES.
const WALK_DT := 0.35
const WALK_FRAMES := 12
## The fall sheet's frames: game seconds from the fell (its fall takes main.FELL_TIME, then it
## rests main.FELL_REST), and their size.
const FALL_AT := [0.0, 0.2, 0.35, 0.45, 0.55, 0.62, 0.8]
const FALL_CROP := Vector2i(360, 360)

var kit: ShotKit
var main: Node3D


func _init(shot_kit: ShotKit) -> void:
	kit = shot_kit
	main = kit.main


func run() -> bool:
	if main.sim.seed != 42:
		return kit.fail("tree shots: made for seed 42, not %d" % main.sim.seed)
	main.sim.set_dwarf_count(1)
	main.sim.set_free_time(false)
	main.add_dwarf_views()
	main._refresh_markers()
	main.slice.lively = false
	if main.world.level_mode():
		main.set_level_cut(false)
	main.set_tool(main.tool_index("dig"))
	await kit.park_mouse()
	var trees := _trees()
	var grove := _grove(trees)
	if grove.is_empty():
		return kit.fail("tree shots: no %d x %d square with 3 trees or more on level %d" % [SIDE, SIDE, LEVEL])
	print("trees_square from=%s trees=%s heights=%s" % [grove.from, grove.trees,
		grove.trees.map(func(t): return trees[t])])
	if not await _map(grove) or not await _cut(grove):
		return false
	return await _dwarf_and_stone(grove.trees, trees) and await _inset(grove) \
		and await _fall_sheet(Vector2(grove.from) + Vector2(SIDE, SIDE) / 2.0)


## The grove on the map, level by level, plain then lively, and with the scanlines.
func _map(grove: Dictionary) -> bool:
	main.set_view_2d(true)
	_look_at(Vector2(grove.from) + Vector2(SIDE, SIDE) / 2.0)
	var names := "abcdefghij"
	var n := 0
	for lively in [false, true]:
		main.slice.lively = lively
		for up in UPS:
			main.legend_on = n == 2
			main.sim.set_view_level(LEVEL + up)
			await kit.seconds(0.4)
			await kit.shot("48%s_trees_up%d_%s" % [names[n], up, "lively" if lively else "plain"])
			n += 1
	main.legend_on = false
	main.sim.set_view_level(LEVEL + 2)
	main.slice.scanlines = true
	await kit.seconds(0.4)
	await kit.shot("48k_trees_up2_scanlines")
	main.slice.scanlines = false
	main.slice.lively = false
	return true


## The square in 3D, whole then cut by the level, through the trunks, the crowns and above.
func _cut(grove: Dictionary) -> bool:
	main.set_view_2d(false)
	main.rig.follow = null
	var centre := Vector2(grove.from) + Vector2(SIDE, SIDE) / 2.0
	main.rig.position = Vector3(centre.x, LEVEL + 1, centre.y)
	main.rig.set_zoom(ZOOM_3D)
	main.sim.set_view_level(LEVEL)
	await kit.seconds(0.4)
	await kit.shot("49a_trees_3d_whole")
	main.set_level_cut(true)
	main.sim.set_view_level(LEVEL - 1)
	main._on_level_changed()
	await kit.seconds(0.2)
	var props := _props(grove.trees)
	if props.any(func(p): return p.visible):
		return kit.fail("tree shots: a tree of the square shows with the level under its foot")
	for shot in [["49b_trees_cut_trunks", 0], ["49c_trees_cut_up1", 1], ["49d_trees_cut_crowns_up2", 2],
			["49e_trees_cut_above_up4", 4]]:
		main.sim.set_view_level(LEVEL + shot[1])
		main._on_level_changed()
		await kit.seconds(0.4)
		var level: int = LEVEL + shot[1]
		for p in props:  # greyed above the level's cut unless its top is on the level or under
			var whole: bool = LEVEL + p.get_meta("height") - 1 <= level
			var cut: float = p.get_child(0).get_instance_shader_parameter("cut_y")
			if not p.visible or (cut < 1e8) == whole or (not whole and absf(cut - level - 0.999) > 1e-4):
				return kit.fail("tree shots: the tree at %s, %d tall, greyed above %.3f at level %d" % [
					p.position, p.get_meta("height"), cut, level])
		await kit.shot(shot[0])
		if shot[1] == 2:
			await _frame_ms("cut_crowns_up2")
	main.set_level_cut(false)
	main.sim.set_view_level(LEVEL)
	main.set_view_2d(true)
	return true


## The tree props standing on `cells` (x, z) at LEVEL.
func _props(cells: Array) -> Array:
	return main.get_node("Props").get_children().filter(func(p):
		return p.has_meta("height") and int(p.position.y) == LEVEL \
			and cells.has(Vector2i(floori(p.position.x), floori(p.position.z))))


## The map-first layout's small inset on the square, at the map's zoom (main.gd _link_zoom).
func _inset(grove: Dictionary) -> bool:
	main.map_first = true
	main.set_view_2d(true)
	_look_at(Vector2(grove.from) + Vector2(SIDE, SIDE) / 2.0)
	main.set_inset(main.INSET_SMALL)
	main.sim.set_view_level(LEVEL)
	main._on_level_changed()
	await kit.seconds(1.0)
	print("trees_inset zoom=%.1f" % main.rig.camera.size)
	await kit.shot("49i_trees_map_first_inset")
	main.set_inset(main.INSET_HIDDEN)
	main.map_first = false
	return true


## A tree of each look and height felled in view, a row of frames each (49j).
func _fall_sheet(near: Vector2) -> bool:
	main.set_view_2d(false)
	main.set_level_cut(false)
	main.rig.follow = null
	main.rig.set_zoom(ZOOM_3D * 0.75)
	var yaw: float = main.rig._yaw
	var rows: Array = []
	var ordered: Array = main.sim.order_marks().map(func(m): return m.block)  # the dwarf fells those
	for look in [[0, 3], [0, 4], [1, 3], [1, 4]]:
		var at := Vector3i.ZERO
		var side := Vector3i.ZERO
		for cell: Vector3i in main._tree_props:
			var p: Node3D = main._tree_props[cell]
			var s: Vector3i = main.sim.tree_fall(cell, look[1], Vector3.BACK)
			if p.get_meta("variant") % 2 == look[0] and p.get_meta("height") == look[1] \
					and s != Vector3i.ZERO and not ordered.has(cell) and (side == Vector3i.ZERO
					or near.distance_to(Vector2(cell.x, cell.z)) < near.distance_to(Vector2(at.x, at.z))):
				at = cell
				side = s
		if side == Vector3i.ZERO:
			return kit.fail("tree shots: no %s tree %d m tall that can fall" % [["round", "conifer"][look[0]], look[1]])
		var prop: Node3D = main._tree_props[at]
		# Side on: the view's right along the fall.
		for k in 4:
			if Vector2(cos(PI / 2.0 * k), -sin(PI / 2.0 * k)).dot(Vector2(side.x, side.z)) > 0.5:
				main.rig._set_yaw(90.0 * k)
		main.rig.position = prop.position + Vector3(side) * look[1] * 0.5 + Vector3.UP * 0.8
		for other: Node3D in main._tree_props.values():  # nothing stands in front of it
			other.visible = other == prop
		await _frames(5)
		var frames: Array[Image] = []
		var clock := 0.0
		main._fell_prop(at, {})
		if Vector3(prop.get_meta("fall", Vector3.ZERO)).length() < 0.5:
			return kit.fail("tree shots: the tree at %s does not tip over" % at)
		print("trees_fall %s at=%s height=%d side=%s rest=%.0f deg" % [["round", "conifer"][look[0]],
			at, look[1], side, rad_to_deg(Props.rest_angle(prop.get_meta("variant"), look[1]))])
		Engine.time_scale = 0.25
		while frames.size() < FALL_AT.size():
			if clock >= FALL_AT[frames.size()]:
				await RenderingServer.frame_post_draw
				var image := kit.node.get_viewport().get_texture().get_image()
				frames.append(image.get_region(Rect2i(image.get_size() / 2 - FALL_CROP / 2, FALL_CROP)))
			await kit.node.get_tree().process_frame
			clock += kit.node.get_process_delta_time()
		Engine.time_scale = 1.0
		await kit.seconds(0.5)
		if is_instance_valid(prop) or main._tree_props.has(at):
			return kit.fail("tree shots: the tree at %s still stands after its fall" % at)
		rows.append(frames)
	main.rig._set_yaw(yaw)
	main._apply_cut()
	var sheet := Image.create_empty(FALL_AT.size() * (FALL_CROP.x + 4) + 4, rows.size() * (FALL_CROP.y + 4) + 4,
		false, rows[0][0].get_format())
	sheet.fill(Color(0.1, 0.1, 0.12))
	for r in rows.size():
		for c in FALL_AT.size():
			sheet.blit_rect(rows[r][c], Rect2i(Vector2i.ZERO, FALL_CROP), Vector2i(4 + c * (FALL_CROP.x + 4), 4 + r * (FALL_CROP.y + 4)))
	var path := kit.out_dir.path_join("49j_trees_fall_sheet.png")
	print("shots: saved %s (%s)" % [path, error_string(sheet.save_png(path))])
	return true


## The (x, z) cells of the trees standing on LEVEL, with their heights in levels.
func _trees() -> Dictionary:
	var out := {}
	for o in main.sim.objects():
		if o.kind == "tree" and int(o.position.y) == LEVEL:
			out[Vector2i(floori(o.position.x), floori(o.position.z))] = o.height
	return out


## The SIDE x SIDE square with the most trees (the nearest to FACE among equals): {from, trees};
## empty under 3 trees.
func _grove(trees: Dictionary) -> Dictionary:
	var best := {}
	var best_far := INF
	for t in trees:
		for dx in SIDE:
			for dz in SIDE:
				var rect := Rect2i(t - Vector2i(dx, dz), Vector2i(SIDE, SIDE))
				var inside := trees.keys().filter(func(u): return rect.has_point(u))
				var far := Vector2(rect.get_center()).distance_to(Vector2(FACE.x, FACE.z))
				if best.is_empty() or inside.size() > best.trees.size() \
						or (inside.size() == best.trees.size() and far < best_far):
					best = {"from": rect.position, "trees": inside}
					best_far = far
	return best if not best.is_empty() and best.trees.size() >= 3 else {}


## A stone dug, stacked on a cell next to a tree of the square; the dwarf felling another one,
## caught chopping, seen from two levels up, under the crowns.
func _dwarf_and_stone(grove: Array, trees: Dictionary) -> bool:
	main.sim.set_view_level(LEVEL)
	var error: String = main.sim.order(FACE, Vector3i.ZERO)
	if not error.is_empty():
		return kit.fail("tree shots: dig at %s refused: %s" % [FACE, error])
	main._refresh_markers()
	if not await _until(func(): return main.sim.designated_blocks().is_empty(), 60.0):
		return kit.fail("tree shots: dig at %s not done in 60 s" % FACE)
	var pile := Vector2i(-1, -1)
	var by := Vector2i.ZERO
	for t in grove:
		for d in [Vector2i(1, 0), Vector2i(-1, 0), Vector2i(0, 1), Vector2i(0, -1)]:
			var c: Vector2i = t + d
			var floor := Vector3i(c.x, LEVEL - 1, c.y)  # its floor block, as a click picks it
			if pile.x < 0 and not trees.has(c) and main.sim.stockpile(floor, floor).ok:
				pile = c
				by = t
	if pile.x < 0:
		return kit.fail("tree shots: no stockpile cell next to the square's trees")
	if not await _until(func(): return main.sim.item_counts().stacked == 1, 90.0):
		return kit.fail("tree shots: the stone was not stacked in 90 s")
	var other: Vector2i = grove.filter(func(t): return t != by)[0]
	main.set_tool(main.tool_index("fell"))  # on the tree over the floor block given
	error = main.sim.order(Vector3i(other.x, LEVEL - 1, other.y), Vector3i.ZERO)
	main.set_tool(main.tool_index("dig"))
	if not error.is_empty():
		return kit.fail("tree shots: fell at %s refused: %s" % [other, error])
	main._refresh_markers()
	if not await _walk(trees):
		return kit.fail("tree shots: the dwarf did not start chopping in 60 s")
	Engine.time_scale = 0.0
	var at: Vector3i = main.sim.dwarf_cell(0)
	print("trees_dwarf cell=%s pile=%s fell=%s" % [at, pile, other])
	main.set_view_2d(false)
	main.rig.follow = null
	main.rig.position = main.sim.dwarf_position(0)
	main.rig.set_zoom(ZOOM_3D * 0.75)
	await _frames(5)
	await kit.shot("49g_trees_chopping_3d")
	await _frame_ms("chopping")
	var behind := Vector2(other.x + 0.5 - (at.x + 0.5), other.y + 0.5 - (at.z + 0.5))
	var yaw: float = main.rig._yaw
	# Of the game's four views (-45 + 90k degrees), one with the camera on the tree's side, not
	# the one of 49g when another does as well (a tree beside him has two).
	var best := yaw
	var best_dot := -INF
	for k in 4:
		var y := -45.0 + 90.0 * k
		var dot := Vector2(sin(deg_to_rad(y)), cos(deg_to_rad(y))).dot(behind)
		if dot > best_dot + 1e-3 or (dot > best_dot - 1e-3 and is_equal_approx(fposmod(best - yaw, 360.0), 0.0)):
			best = y
			best_dot = dot
	main.rig._set_yaw(best)
	await _frames(5)
	await kit.shot("49h_trees_dwarf_behind_tree")
	main.rig._set_yaw(yaw)
	main.set_view_2d(true)
	main.sim.set_view_level(LEVEL + 2)
	await _frames(5)
	await kit.shot("48l_trees_dwarf_stone_up2_plain")
	main.slice.lively = true
	await _frames(20)
	await kit.shot("48m_trees_dwarf_stone_up2_lively")
	main.slice.lively = false
	Engine.time_scale = 1.0
	return true


## The dwarf's walk to the tree he is to fell, in 3D, the view on him: a frame each WALK_DT s of
## game time (the sheet 49f); his cells beside a trunk (of `trees`) printed. False unless he
## starts chopping within 60 s.
func _walk(trees: Dictionary) -> bool:
	main.set_view_2d(false)
	main.rig.set_zoom(ZOOM_3D * 0.75)
	var frames: Array[Image] = []
	var beside := {}
	var clock := 0.0
	var start := Time.get_ticks_msec()
	while main.sim.dwarf_activity(0) != "digging":
		if Time.get_ticks_msec() - start > 60000:
			return false
		await kit.node.get_tree().process_frame
		clock += kit.node.get_process_delta_time()
		main.rig.position = main.sim.dwarf_position(0)
		var cell: Vector3i = main.sim.dwarf_cell(0)
		for d in [Vector2i(1, 0), Vector2i(-1, 0), Vector2i(0, 1), Vector2i(0, -1)]:
			if trees.has(Vector2i(cell.x, cell.z) + d) and cell.y == LEVEL:
				beside[cell] = true
		if clock >= WALK_DT * frames.size() and frames.size() < WALK_FRAMES:
			await RenderingServer.frame_post_draw
			var image := kit.node.get_viewport().get_texture().get_image()
			var size := image.get_size()
			frames.append(image.get_region(Rect2i(size / 2 - Vector2i(240, 180), Vector2i(480, 360))))
	print("trees_walk frames=%d cells_beside_a_trunk=%s" % [frames.size(), beside.keys()])
	if not frames.is_empty():
		kit.save_sheet("49f_trees_walk", frames, -1)
	return true


## Waits, the game sped up, until `done`; false after `limit` real seconds.
func _until(done: Callable, limit: float) -> bool:
	Engine.time_scale = FAST
	var start := Time.get_ticks_msec()
	while not done.call():
		if Time.get_ticks_msec() - start > limit * 1000.0:
			Engine.time_scale = 1.0
			return false
		await kit.node.get_tree().process_frame
	Engine.time_scale = 1.0
	return true


## Prints the mean frame time over 120 frames of the view as it stands, vsync off.
func _frame_ms(label: String) -> void:
	var vsync := DisplayServer.window_get_vsync_mode()
	DisplayServer.window_set_vsync_mode(DisplayServer.VSYNC_DISABLED)
	await _frames(10)
	var start := Time.get_ticks_usec()
	await _frames(120)
	DisplayServer.window_set_vsync_mode(vsync)
	print("trees_frame %s ms=%.2f" % [label, (Time.get_ticks_usec() - start) / 120000.0])


func _frames(n: int) -> void:
	for i in n:
		await kit.node.get_tree().process_frame


## The map camera on cell coordinates `at` (x, z), at ZOOM.
func _look_at(at: Vector2) -> void:
	main.map_camera.position = at * main.slice.cell_size()
	main.map_camera.set_zoom_level(ZOOM)
