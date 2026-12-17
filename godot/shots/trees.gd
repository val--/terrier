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
	main.set_tool(0)
	await kit.park_mouse()
	var trees := _trees()
	var grove := _grove(trees)
	if grove.is_empty():
		return kit.fail("tree shots: no %d x %d square with 3 trees or more on level %d" % [SIDE, SIDE, LEVEL])
	print("trees_square from=%s trees=%s heights=%s" % [grove.from, grove.trees,
		grove.trees.map(func(t): return trees[t])])
	if not await _map(grove):
		return false
	return await _dwarf_and_stone(grove.trees, trees)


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
	main.set_tool(5)  # Fell: on the tree over the floor block given
	error = main.sim.order(Vector3i(other.x, LEVEL - 1, other.y), Vector3i.ZERO)
	main.set_tool(0)
	if not error.is_empty():
		return kit.fail("tree shots: fell at %s refused: %s" % [other, error])
	main._refresh_markers()
	if not await _until(func(): return main.sim.dwarf_activity(0) == "digging", 60.0):
		return kit.fail("tree shots: the dwarf did not start chopping in 60 s")
	Engine.time_scale = 0.0
	print("trees_dwarf cell=%s pile=%s fell=%s" % [main.sim.dwarf_cell(0), pile, other])
	main.sim.set_view_level(LEVEL + 2)
	await _frames(5)
	await kit.shot("48l_trees_dwarf_stone_up2_plain")
	main.slice.lively = true
	await _frames(20)
	await kit.shot("48m_trees_dwarf_stone_up2_lively")
	main.slice.lively = false
	Engine.time_scale = 1.0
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


func _frames(n: int) -> void:
	for i in n:
		await kit.node.get_tree().process_frame


## The map camera on cell coordinates `at` (x, z), at ZOOM.
func _look_at(at: Vector2) -> void:
	main.map_camera.position = at * main.slice.cell_size()
	main.map_camera.set_zoom_level(ZOOM)
