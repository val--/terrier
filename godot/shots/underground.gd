extends RefCounted
## Shots 72a to 72h, an underground level in the default screen (`--underground-only` runs it
## alone, in no other run): the map left, the 3D view upper right, the journal under it, as a game
## opens (layout.gd), the map at its start zoom. Twice, on new games of the seed-42 world with 4
## dwarves, free time off: with hidden caverns, as the shots' world (a), then without, as a game
## starts by default (b). In each, the same small fort: a ladder from the meadow (level 7) down to
## level 4, three levels under the surface, a room at its foot, a corridor east under the
## mountain's cliff to a second room in the rock, dug by the dwarves (stones lie where rock was
## dug), then one more dig ordered and left pending. Then, each mode: level 4 (72a, 72b), the same
## at a zoom out (72c, 72d), the surface (level 7: 72e, 72f), the same camera in both. Last, the
## same fort's level 4 and the meadow's level with the legend (K) on (72g, 72h; fails unless it
## shows, or if it lists the unknown, or not the solid rock).
## Fails unless every order of the fort is done in both modes, none dropped and no cavern found
## on the way (no "Order dropped" nor "Discovery" line), unless, without caverns, the colony knows the whole world
## (TerrierSim.knows_all) and no pixel of the map's world is black (the unknown's fill, 0, 0, 0)
## on either level, while with caverns some are; and unless, on level 4 at the start zoom, the dug
## cells stand out from the solid rock around them: the mean brightness of the fort's dug floor
## cells and of the solid rock cells two or more cells from any open cell differ by at least
## CONTRAST (both printed, with the walls' and the unknown's in each mode).
## Also fails, without caverns, on level 4 and on the meadow's, unless the walls the map paints
## (TerrierSlice.level_cells) are `#` exactly where a full block has an open block among the 8
## round it on the level (outside the world: none): no `#` far from what is open on the level, no
## gap in a room's, a corridor's or a hillside's outline (both counts printed, with caverns too);
## and, in every mode and shot, unless outside the world (the median brightness of the map's
## pixels clear of the world's rectangle) is EDGE_GAP or more from the rock's fill (the legend's
## colour for it) and, with caverns, from the unknown's black.

const ShotKit := preload("res://shots/kit.gd")
const MapFirst := preload("res://shots/map_first.gd")
## The meadow's level by the cliff, and the fort's, three levels under it.
const SURFACE := 7
const LEVEL := 4
## The ladder's top cell, on the meadow; its foot is the fort's level.
const LADDER := Vector3i(20, SURFACE, 27)
## The fort's dug cells on LEVEL (x, z, width, depth): a room west of the ladder's foot, in the
## meadow's dirt; a corridor east from it, into the rock under the cliff (x 24 and on); a room in
## the rock. Seed 42 has no cavern within two blocks of them.
const DUG: Array[Rect2i] = [Rect2i(17, 26, 3, 3), Rect2i(21, 27, 5, 1), Rect2i(26, 26, 3, 3)]
## The dig left pending, at the far room's east wall.
const PENDING := Vector3i(29, LEVEL, 27)
## The map's centre (cells), its start zoom (main.tscn) and the zoom out.
const CENTRE := Vector2(23.0, 27.5)
const ZOOM_OUT := 0.9
## The least difference of mean brightness (0 to 1) between the dug floor cells and the solid
## rock around the fort on the map.
const CONTRAST := 0.04
## The least difference of brightness (0 to 1) between outside the world and the rock's fill, and
## the unknown's black, on the map.
const EDGE_GAP := 0.15
## The legend's row of the solid ground's fill (slice.rs `legend`).
const FILL_ROW := "solid rock, no open cell beside it (dirt: brown)"
## Game seconds the fort may take to dig.
const DIG_LIMIT := 900.0

var kit: ShotKit
var main: Node3D
var map_first: MapFirst


func _init(shot_kit: ShotKit) -> void:
	kit = shot_kit
	main = kit.main
	map_first = MapFirst.new(shot_kit)


func run() -> bool:
	if main.sim.seed != 42:
		return kit.fail("underground shots: made for seed 42, not %d" % main.sim.seed)
	if not (await _mode(true, "a") and await _mode(false, "b")):
		return false
	# The legend in the default screen, without caverns.
	kit.key(KEY_K)
	await kit.real_seconds(0.3)
	var rows: Array = main.map_legend.find_children("*", "Label", true, false).map(func(l): return l.text)
	print("underground legend %s" % [rows])
	if not main.map_legend.visible:
		return kit.fail("underground shots: K does not show the legend")
	if "unknown" in rows or not FILL_ROW in rows:
		return kit.fail("underground shots: without caverns the legend lists %s" % [rows])
	var shown: bool = await map_first._shot("72g_underground_legend")
	main.sim.set_view_level(SURFACE)
	main._on_level_changed()
	await kit.real_seconds(0.5)
	shown = shown and await map_first._shot("72h_underground_surface_legend")
	kit.key(KEY_K)
	await kit.real_seconds(0.3)
	main.map_camera.set_zoom_level(MapFirst.DEFAULT_MAP_ZOOM)
	Engine.time_scale = 1.0
	return shown


## One mode: a new game with or without caverns, the fort dug, its shots tagged `tag` (a or b).
func _mode(caverns: bool, tag: String) -> bool:
	main.set_caverns(caverns)
	main.sim.set_dwarf_count(4)  # a new game either way
	main.sim.set_free_time(false)
	main.add_dwarf_views()
	main._refresh_markers()
	main.slice.lively = false
	main.rig.follow = null
	main.journal.tell("Shots: a new game, caverns %s" % ("on" if caverns else "off"))
	var told: int = main.journal.lines().size()
	if not await _dig_fort():
		return false
	var lines: Array = main.journal.lines().slice(told)
	print("underground %s caverns=%s knows_all=%s journal=%s" % [tag, caverns, main.sim.knows_all(), lines])
	if lines.any(func(l): return l.begins_with("Discovery") or l.begins_with("Order dropped")):
		return kit.fail("underground shots: an order dropped or a cavern found digging the fort (caverns %s)" % caverns)
	if main.sim.knows_all() == caverns:
		return kit.fail("underground shots: with caverns %s, the colony knows all: %s" % [caverns, main.sim.knows_all()])
	# The default screen, as a game opens.
	main.map_first = true
	main.legend_on = false
	main.set_view_2d(true)
	main.set_inset(main.INSET_SPLIT)
	await _park_mouse()
	var shots := [
		[LEVEL, MapFirst.DEFAULT_MAP_ZOOM, "72a_underground_level" if caverns else "72b_underground_level"],
		[LEVEL, ZOOM_OUT, "72c_underground_zoomed_out" if caverns else "72d_underground_zoomed_out"],
		[SURFACE, MapFirst.DEFAULT_MAP_ZOOM, "72e_underground_surface" if caverns else "72f_underground_surface"],
	]
	for s in shots:
		main.sim.set_view_level(s[0])
		main._on_level_changed()
		main.map_camera.position = CENTRE * main.slice.cell_size()
		main.map_camera.set_zoom_level(s[1])
		await kit.real_seconds(1.0)
		if not await map_first._shot(s[2]):
			return false
		var image := kit.node.get_viewport().get_texture().get_image()
		var black := _black_pixels(image)
		print("underground %s level %d zoom %.1f: %d black map pixels" % [s[2], s[0], s[1], black])
		if not caverns and black > 0:
			return kit.fail("underground shots: %s, %d black pixels on the map without caverns" % [s[2], black])
		if caverns and s[1] == MapFirst.DEFAULT_MAP_ZOOM and black == 0:
			return kit.fail("underground shots: %s, no black pixel with caverns: the check sees nothing" % s[2])
		if s[0] == LEVEL and s[1] == MapFirst.DEFAULT_MAP_ZOOM and not _contrast(image, caverns, s[2]):
			return false
		if s[1] == MapFirst.DEFAULT_MAP_ZOOM and not _walls(caverns, s[2]):
			return false
		if not _edge(image, caverns, s[2]):
			return false
	main.sim.set_view_level(LEVEL)
	main._on_level_changed()
	return true


## The ladder and the rooms ordered, then dug by the dwarves (game time run by hand); then the
## pending dig ordered. Every order is told in the journal as a click would tell it.
func _dig_fort() -> bool:
	if not await kit.pick_tool("dig"):
		return false
	var ladder: Dictionary = main.sim.order_ladder(LADDER, LEVEL)
	if not ladder.ok:
		return kit.fail("underground shots: the ladder at %s refused: %s" % [LADDER, ladder.text])
	main._tell(ladder.text)
	for area in DUG:
		for z in range(area.position.y, area.end.y):
			for x in range(area.position.x, area.end.x):
				if not _dig(Vector3i(x, LEVEL, z)):
					return false
	main._refresh_markers()
	if not await kit.step_until(func(): return main.sim.designated_blocks().is_empty(), DIG_LIMIT):
		return kit.fail("underground shots: the fort is not dug after %.0f game seconds (%d orders left)" % [
			DIG_LIMIT, main.sim.designated_blocks().size()])
	kit.settle_effects()
	if not _dig(PENDING):
		return false
	main._refresh_markers()
	return true  # game time stays stopped (kit.step_until): the pending dig stays queued


func _dig(block: Vector3i) -> bool:
	var refused: String = main.sim.order(block, Vector3i.ZERO)
	if not refused.is_empty():
		return kit.fail("underground shots: dig at %s refused: %s" % [block, refused])
	main._tell("Dig ordered")
	return true


## Pixels of exactly (0, 0, 0) inside the map's world (the cells of the world in the map's part
## of the screen): the unknown's fill, which nothing else on the map draws.
func _black_pixels(image: Image) -> int:
	var world: Vector3i = main.sim.world_size()
	var a := kit.cell_on_screen(Vector3i.ZERO) - Vector2.ONE * _cell_px() / 2.0
	var b := kit.cell_on_screen(Vector3i(world.x - 1, 0, world.z - 1)) + Vector2.ONE * _cell_px() / 2.0
	var map: Rect2 = main._map_rect().intersection(Rect2(a, b - a))
	var black := 0
	for y in range(ceili(map.position.y), floori(map.end.y)):
		for x in range(ceili(map.position.x), floori(map.end.x)):
			var c := image.get_pixel(x, y)
			if c.r8 == 0 and c.g8 == 0 and c.b8 == 0:
				black += 1
	return black


## The map's cell size on screen, in pixels.
func _cell_px() -> float:
	return main.slice.cell_size() * main.map_camera.zoom.x


## The mean brightness (Rec. 709 luma, 0 to 1) of each cell's pixels, its middle 80 %.
func _cell_luma(image: Image, cell: Vector2i) -> float:
	var at := kit.cell_on_screen(Vector3i(cell.x, LEVEL, cell.y))
	var half := _cell_px() * 0.4
	var sum := 0.0
	var n := 0
	for y in range(ceili(at.y - half), floori(at.y + half)):
		for x in range(ceili(at.x - half), floori(at.x + half)):
			sum += _luma(image.get_pixel(x, y))
			n += 1
	return sum / maxi(n, 1)


## On level 4: the mean brightness of the fort's dug floor cells (no dwarf, stone or order on
## them), of the walls round them (one cell from a dug cell) and of the solid ground two to four
## cells from any dug cell (the solid rock, or the unknown with caverns); fails without caverns
## unless the dug cells and the solid rock differ by CONTRAST.
func _contrast(image: Image, caverns: bool, name: String) -> bool:
	var dug := {}
	for area in DUG:
		for z in range(area.position.y, area.end.y):
			for x in range(area.position.x, area.end.x):
				dug[Vector2i(x, z)] = true
	dug[Vector2i(LADDER.x, LADDER.z)] = true
	var busy := {Vector2i(PENDING.x, PENDING.z): true}
	for i in main.sim.dwarf_count():
		var c: Vector3i = main.sim.dwarf_cell(i)
		busy[Vector2i(c.x, c.z)] = true
	for p in main.sim.item_pebbles("stone"):
		busy[Vector2i(floori(p.x), floori(p.z))] = true
	var near := func(c: Vector2i) -> int:  # cells to the nearest dug cell (Chebyshev)
		var best := 99
		for d in dug:
			best = mini(best, maxi(absi(d.x - c.x), absi(d.y - c.y)))
		return best
	var sums := {"floor": [0.0, 0], "wall": [0.0, 0], "solid": [0.0, 0]}
	for z in range(22, 33):
		for x in range(12, 35):
			var c := Vector2i(x, z)
			if busy.has(c) or c == Vector2i(LADDER.x, LADDER.z):
				continue
			var d: int = near.call(c)
			var what: String = "floor" if d == 0 else "wall" if d == 1 else "solid" if d <= 4 else ""
			if what.is_empty():
				continue
			sums[what][0] += _cell_luma(image, c)
			sums[what][1] += 1
	var mean := func(what: String) -> float: return sums[what][0] / maxi(sums[what][1], 1)
	var gap: float = absf(mean.call("floor") - mean.call("solid"))
	print("underground %s contrast: floor %.3f (%d cells), wall %.3f (%d), solid %.3f (%d), floor-solid %.3f" % [
		name, mean.call("floor"), sums.floor[1], mean.call("wall"), sums.wall[1], mean.call("solid"),
		sums.solid[1], gap])
	if not caverns and gap < CONTRAST:
		return kit.fail("underground shots: %s, the dug floor (%.3f) and the solid rock (%.3f) differ by %.3f, under %.2f" % [
			name, mean.call("floor"), mean.call("solid"), gap, CONTRAST])
	return true


## The walls the map paints on the shown level against the rule they follow without caverns: a
## full block is `#` exactly when one of the 8 blocks round it on the level is open (not a full
## cube; outside the world counts as full). Counts the `#` with nothing open round them on the
## level ("stray") and the full blocks with something open round them that are not `#`
## ("missing"); fails on either without caverns.
func _walls(caverns: bool, name: String) -> bool:
	var cells: Dictionary = main.slice.level_cells()
	var signs: PackedInt32Array = cells.signs
	var full: PackedByteArray = cells.full
	var world: Vector3i = main.sim.world_size()
	var wall_sign := "#".unicode_at(0)
	var stray := 0
	var missing := 0
	for z in world.z:
		for x in world.x:
			var i := z * world.x + x
			if full[i] == 0:
				continue
			var open := false
			for dz in [-1, 0, 1]:
				for dx in [-1, 0, 1]:
					var nx: int = x + dx
					var nz: int = z + dz
					if nx >= 0 and nz >= 0 and nx < world.x and nz < world.z and full[nz * world.x + nx] == 0:
						open = true
			if signs[i] == wall_sign and not open:
				stray += 1
			elif signs[i] != wall_sign and open:
				missing += 1
	print("underground %s walls: %d # with nothing open round them on the level, %d open-faced walls without #" % [
		name, stray, missing])
	if not caverns and (stray > 0 or missing > 0):
		return kit.fail("underground shots: %s, %d stray # and %d walls missing their # on level %d" % [
			name, stray, missing, main.sim.view_level()])
	return true


## Outside the world on the map: the median brightness (Rec. 709 luma, 0 to 1) of the pixels of the
## map's part of the screen 3 pixels or more clear of the world's rectangle (its outline drawn
## there), against the rock's fill and, with caverns, the unknown's black (the legend's colours);
## fails unless both differ by EDGE_GAP or more.
func _edge(image: Image, caverns: bool, name: String) -> bool:
	var world: Vector3i = main.sim.world_size()
	var a := kit.cell_on_screen(Vector3i.ZERO) - Vector2.ONE * _cell_px() / 2.0
	var b := kit.cell_on_screen(Vector3i(world.x - 1, 0, world.z - 1)) + Vector2.ONE * _cell_px() / 2.0
	var inside := Rect2(a, b - a).grow(3.0)
	var map: Rect2 = main._map_rect()
	var lumas := PackedFloat32Array()
	for y in range(ceili(map.position.y), floori(map.end.y), 2):
		for x in range(ceili(map.position.x), floori(map.end.x), 2):
			if not inside.has_point(Vector2(x, y)):
				lumas.append(_luma(image.get_pixel(x, y)))
	if lumas.is_empty():
		return kit.fail("underground shots: %s, nothing of the map outside the world" % name)
	lumas.sort()
	var outside := lumas[lumas.size() / 2]
	var named := {}
	for entry in main.slice.legend(true) + main.slice.legend(false):
		named[entry.name] = _luma(entry.bg)
	var fill: float = named[FILL_ROW]
	var gap := absf(outside - fill)
	if caverns:
		gap = minf(gap, absf(outside - named["unknown"]))
	print("underground %s edge: outside %.3f (%d pixels), rock fill %.3f, unknown %.3f, least gap %.3f" % [
		name, outside, lumas.size(), fill, named["unknown"], gap])
	if gap < EDGE_GAP:
		return kit.fail("underground shots: %s, outside the world %.3f is %.3f from the ground, under %.2f" % [
			name, outside, gap, EDGE_GAP])
	return true


## A colour's brightness, Rec. 709 luma (0 to 1, on its sRGB values).
func _luma(c: Color) -> float:
	return 0.2126 * c.r + 0.7152 * c.g + 0.0722 * c.b


## The cursor parked over the help (kit.park_mouse), waiting real time: game time is stopped.
func _park_mouse() -> void:
	kit.hover(Vector2(24, 20))
	await kit.real_seconds(0.6)
