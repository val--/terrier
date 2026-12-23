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
## Also fails, without caverns, on level 4 and on the meadow's, unless the edge lines the map paints
## (TerrierSlice.level_cells) are exactly on the sides of the full blocks facing an open block on
## the level and on their corners facing an open diagonal one (outside the world: none), and no
## full block shows a sign: no line far from what is open on the level, no gap in a room's, a
## corridor's or a hillside's outline (both counts printed, with caverns too);
## and, in every mode and shot, unless outside the world (the median brightness of the map's
## pixels clear of the world's rectangle) is EDGE_GAP or more from the rock's fill (the legend's
## colour for it) and, with caverns, from the unknown's black.
## Last, without caverns, the hints about the levels next to the shown one (72i to 72k): on the same
## fort, a 3 by 3 dig ordered one level under its corridor (level 3, beside it: walls of the
## corridor over its south row, solid ground over the rest), a dig 3 levels under the fort's level
## (level 1: 4 levels under it is the world's bottom, which takes no order) and one 4 levels over it
## (level 8, in the mountain), all left pending. Shown from the fort's level (72i, the 3 by 3 one
## level below), from level 2 (72j, the 3 by 3 one level above, the level-1 dig one below) and from
## level 3 (72k, the solid ground under the fort's rooms and corridor). Fails unless, on the map:
## every cell over an order one level off is tinted (orange stripes: its middle's mean warmer, red
## over blue, than the same ground's untinted cell beside it by HINT_WARMTH or more) and the cells
## over the digs 2 or more levels off are not (within HINT_NONE of it); the striped walls keep their
## edge line (walls lined on their open side in TerrierSlice.level_cells, and INK_KEPT of the line's
## pixels at least of the unstriped wall of the same ground beside them); the hover names the order
## and its level ("dig ordered 1 level below", "... above"); and on level 3 the solid ground under
## the rooms and corridor is striped (STRIPED of its pixels at least in its pale stripes' colour,
## TerrierSlice.pattern), lighter than the same ground's plain fill by UNDER_LIFT or more, darker
## than a lit floor by FLOOR_GAP or more and darker than a wall's edge line (the bright pixels of a
## wall cell on the fort's level). Last, the three patterns cannot be confused (`_patterns_differ`):
## the unknown's hatch (on 72a, with caverns), an order's stripes (72i) and the pale ones (72k),
## each measured on screen (the way its lines run, from which neighbour of a lit pixel is lit too,
## and their mean colour): the unknown's runs the other way from both hints, and every two differ
## by their way or by HATCH_APART (CIE76) in colour.

const ShotKit := preload("res://shots/kit.gd")
const MapFirst := preload("res://shots/map_first.gd")
const FortShots := preload("res://shots/fort.gd")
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
## The hints (72i to 72k): the 3 by 3 dig one level under the fort (x, z, width, depth), on level 3:
## its south row under the corridor's north walls, x 24 in the rock, x 22 and 23 in the dirt.
const HINT_AREA := Rect2i(22, 24, 3, 3)
## The digs further off: 3 levels under the fort's level (in the dirt, its column solid ground on
## the fort's level) and 4 over it (in the mountain's rock).
const FAR_BELOW := Vector3i(16, 1, 23)
const FAR_ABOVE := Vector3i(29, 8, 23)
## The map's centre for the hints' shots (cells).
const HINT_CENTRE := Vector2(22.5, 25.5)
## The least warmth (red minus blue of a cell's middle's mean, 0 to 1) a tinted cell has over the
## same ground's cell beside it, the most an untinted one may differ from it, and the share of its
## edge line's pixels a striped wall keeps at least against an unstriped one.
const HINT_WARMTH := 0.08
const HINT_NONE := 0.01
const INK_KEPT := 0.8
## The least lift (Rec. 709 luma, 0 to 1) of the solid ground under the fort's rooms over the same
## ground's plain fill, on level 3.
const UNDER_LIFT := 0.03
## The least share of the pixels under the rooms in the pale stripes' colour (within 0.04 a
## channel; one pixel in 6 drawn), and how much darker than a lit floor (luma) they stay at least.
const STRIPED := 0.08
const FLOOR_GAP := 0.15
## The least CIE76 difference of two patterns' colours that run the same way.
const HATCH_APART := 20.0

var kit: ShotKit
var main: Node3D
var map_first: MapFirst
## The unknown's hatch as measured on 72a (`_pattern_of`), for `_patterns_differ`.
var unknown_hatch := {}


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
	if not (shown and await _hints()):
		return false
	main.map_camera.set_zoom_level(MapFirst.DEFAULT_MAP_ZOOM)
	Engine.time_scale = 1.0
	return true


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
		if caverns and s[0] == LEVEL and s[1] == MapFirst.DEFAULT_MAP_ZOOM:
			unknown_hatch = _pattern_of(image, _unknown_cells(), LEVEL, func(p: Color) -> bool:
				return p.r8 + p.g8 + p.b8 > 0)
			print("underground %s the unknown's hatch: %s" % [s[2], unknown_hatch])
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


## The edge lines the map paints on the shown level against the rule they follow without caverns:
## a full block has a line on each side whose neighbour on the level is open (not a full cube;
## outside the world counts as full) and a corner on each diagonal whose neighbour is (slice.rs
## `EDGES` bits in TerrierSlice.level_cells), and shows no sign. Counts the sides and corners lined
## with nothing open there ("stray"), those open but not lined ("missing") and the full blocks with
## a sign; fails on any, or on no line at all, without caverns.
func _walls(caverns: bool, name: String) -> bool:
	var cells: Dictionary = main.slice.level_cells()
	var signs: PackedInt32Array = cells.signs
	var edges: PackedByteArray = cells.edges
	var full: PackedByteArray = cells.full
	var world: Vector3i = main.sim.world_size()
	# slice.rs EDGES, one bit each in this order: north, east, south, west, then the corners
	# north-east, south-east, south-west, north-west.
	var around := [Vector2i(0, -1), Vector2i(1, 0), Vector2i(0, 1), Vector2i(-1, 0),
		Vector2i(1, -1), Vector2i(1, 1), Vector2i(-1, 1), Vector2i(-1, -1)]
	var lined := 0
	var stray := 0
	var missing := 0
	var signed := 0
	for z in world.z:
		for x in world.x:
			var i := z * world.x + x
			if full[i] == 0:
				continue
			if signs[i] != " ".unicode_at(0):
				signed += 1
			for bit in around.size():
				var n: Vector2i = Vector2i(x, z) + around[bit]
				var open: bool = n.x >= 0 and n.y >= 0 and n.x < world.x and n.y < world.z \
					and full[n.y * world.x + n.x] == 0
				var painted: bool = (edges[i] >> bit) & 1 == 1
				lined += int(painted)
				if painted and not open:
					stray += 1
				elif open and not painted:
					missing += 1
	print("underground %s walls: %d sides and corners lined, %d with nothing open there, %d open but not lined, %d full blocks with a sign" % [
		name, lined, stray, missing, signed])
	if not caverns and (stray > 0 or missing > 0 or signed > 0 or lined == 0):
		return kit.fail("underground shots: %s, %d stray and %d missing edge lines (%d lined), %d full blocks with a sign on level %d" % [
			name, stray, missing, lined, signed, main.sim.view_level()])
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


## The hints about the levels next to the shown one (72i to 72k, see the top): the digs ordered
## (game time stopped: they stay pending), the three shots and their checks.
func _hints() -> bool:
	if not await kit.pick_tool("dig"):
		return false
	for z in range(HINT_AREA.position.y, HINT_AREA.end.y):
		for x in range(HINT_AREA.position.x, HINT_AREA.end.x):
			if not _dig(Vector3i(x, LEVEL - 1, z)):
				return false
	if not (_dig(FAR_BELOW) and _dig(FAR_ABOVE)):
		return false
	main._refresh_markers()
	var hinted: Array[Vector2i] = []
	for z in range(HINT_AREA.position.y, HINT_AREA.end.y):
		for x in range(HINT_AREA.position.x, HINT_AREA.end.x):
			hinted.append(Vector2i(x, z))
	var below := Vector2i(FAR_BELOW.x, FAR_BELOW.z)
	var above := Vector2i(FAR_ABOVE.x, FAR_ABOVE.z)
	# Level L: the 3 by 3 one level below tinted, the digs 3 below and 4 above not.
	var image := await _hint_shot(LEVEL, "72i_hints_order_below")
	if image == null:
		return false
	if not (_tinted(image, LEVEL, hinted, true) and _tinted(image, LEVEL, [below, above], false)):
		return false
	if not _signs_kept(image):
		return false
	if not await _hover_says(Vector2i(23, 25), LEVEL, "dig ordered 1 level below"):
		return false
	var wall_ink := _ink_luma(image, Vector2i(27, 25))
	var order_colour: Color = TerrierSlice.pattern("order").color
	var order := _pattern_of(image, hinted, LEVEL, func(p: Color) -> bool: return _near(p, order_colour, 0.06))
	print("underground hints an order's stripes: %s" % [order])
	# Level L - 2: the 3 by 3 one level above and the dig at level 1 one below tinted, the one at
	# level 8 not.
	image = await _hint_shot(LEVEL - 2, "72j_hints_order_above")
	if image == null:
		return false
	if not (_tinted(image, LEVEL - 2, hinted + [below], true) and _tinted(image, LEVEL - 2, [above], false)):
		return false
	if not await _hover_says(Vector2i(23, 25), LEVEL - 2, "dig ordered 1 level above"):
		return false
	# Level L - 1: the solid ground under the rooms and the corridor of L, lighter than its plain fill.
	image = await _hint_shot(LEVEL - 1, "72k_hints_open_above")
	if image == null:
		return false
	var under_rock: Array[Vector2i] = []
	if not _under_rooms(image, wall_ink, under_rock):
		return false
	var pale_colour: Color = TerrierSlice.pattern("above rock").color
	var pale := _pattern_of(image, under_rock, LEVEL - 1, func(p: Color) -> bool: return _near(p, pale_colour, 0.04))
	print("underground hints the pale stripes: %s" % [pale])
	return _patterns_differ({"the unknown's hatch": unknown_hatch, "an order's stripes": order,
		"the pale stripes": pale})


## Fails unless every pattern (`_pattern_of`) runs one way, the unknown's hatch the other way from
## the other two, and every two of them differ by their way or by HATCH_APART in colour.
func _patterns_differ(patterns: Dictionary) -> bool:
	for name in patterns:
		if patterns[name].is_empty() or patterns[name].way == "none":
			return kit.fail("underground shots: %s runs no one way on screen: %s" % [name, patterns[name]])
	var names := patterns.keys()
	for i in names.size():
		for j in range(i + 1, names.size()):
			var a: Dictionary = patterns[names[i]]
			var b: Dictionary = patterns[names[j]]
			var apart := FortShots.delta_e(a.colour, b.colour)
			print("underground patterns: %s (%s, %s) against %s (%s, %s): dE %.1f" % [names[i], a.way,
				a.colour.to_html(false), names[j], b.way, b.colour.to_html(false), apart])
			var unknown_way: bool = names[i] == "the unknown's hatch" and a.way == b.way
			if unknown_way or (a.way == b.way and apart < HATCH_APART):
				return kit.fail("underground shots: %s and %s can be confused (both %s, dE %.1f)" % [
					names[i], names[j], a.way, apart])
	return true


## How a pattern looks on screen over `cells` of `level` (their pixels but the outermost of each
## cell), the pixels `lit` says are its lines: `{lit: share of the pixels, colour: their mean,
## down: lit pixels whose neighbour down-right is lit too, up: … up-right, way: "down" or "up" when
## one is 3 times the other or more, else "none"}`; empty for no cell.
func _pattern_of(image: Image, cells: Array, level: int, lit: Callable) -> Dictionary:
	if cells.is_empty():
		return {}
	var px := _cell_px()
	var all := 0
	var on := 0
	var sum := Color(0, 0, 0, 0)
	var down := 0
	var up := 0
	for c in cells:
		var at := kit.cell_on_screen(Vector3i(c.x, level, c.y))
		var x0 := ceili(at.x - px * 0.5) + 1
		var y0 := ceili(at.y - px * 0.5) + 1
		var x1 := floori(at.x + px * 0.5) - 1
		var y1 := floori(at.y + px * 0.5) - 1
		for y in range(y0, y1):
			for x in range(x0, x1):
				all += 1
				var p := image.get_pixel(x, y)
				if not lit.call(p):
					continue
				on += 1
				sum += p
				down += int(lit.call(image.get_pixel(x + 1, y + 1)))
				up += int(lit.call(image.get_pixel(x + 1, y - 1)))
	var way := "down" if down > 0 and down >= 3 * up else "up" if up > 0 and up >= 3 * down else "none"
	return {"lit": float(on) / maxi(all, 1), "colour": sum / maxi(on, 1), "down": down, "up": up, "way": way}


## Up to 40 cells of the unknown on the fort's level (black in TerrierSlice.level_cells, all 8
## round them too), on the map's part of the screen, under no part of the HUD.
func _unknown_cells() -> Array[Vector2i]:
	var cells: Dictionary = main.slice.level_cells()
	var bg: PackedColorArray = cells.bg
	var world: Vector3i = main.sim.world_size()
	var black := func(x: int, z: int) -> bool:
		return x >= 0 and z >= 0 and x < world.x and z < world.z and bg[z * world.x + x] == Color(0, 0, 0)
	var out: Array[Vector2i] = []
	for z in world.z:
		for x in world.x:
			if out.size() >= 40:
				return out
			var inner := true
			for d in _round(1):
				inner = inner and black.call(x + d.x, z + d.y)
			if black.call(x, z) and inner and _clear(Vector2i(x, z)):
				out.append(Vector2i(x, z))
	return out


## Cell `c` of the fort's level whole on the map's part of the screen, under no part of the HUD.
func _clear(c: Vector2i) -> bool:
	var at := kit.cell_on_screen(Vector3i(c.x, LEVEL, c.y))
	var r := Rect2(at - Vector2.ONE * _cell_px() / 2.0, Vector2.ONE * _cell_px())
	if not main._map_rect().encloses(r):
		return false
	for part in [main.help, main.level_label, main.map_legend, main.tools, main.tools.line,
			main.tools.tip, main.gauge, main.journal, main.message, main.inset, main.pause_mark]:
		if part.visible and part.get_global_rect().grow(2.0).intersects(r):
			return false
	return true


## Whether `p` is within `tolerance` a channel of `c`.
func _near(p: Color, c: Color, tolerance: float) -> bool:
	return absf(p.r - c.r) < tolerance and absf(p.g - c.g) < tolerance and absf(p.b - c.b) < tolerance


## Level `level` shown, the map on HINT_CENTRE at its start zoom, the cursor parked; the shot taken
## and returned (null after failing).
func _hint_shot(level: int, name: String) -> Image:
	main.sim.set_view_level(level)
	main._on_level_changed()
	main.map_camera.position = HINT_CENTRE * main.slice.cell_size()
	main.map_camera.set_zoom_level(MapFirst.DEFAULT_MAP_ZOOM)
	await _park_mouse()
	await kit.real_seconds(0.6)
	if not await map_first._shot(name):
		return null
	return kit.node.get_viewport().get_texture().get_image()


## Fails unless each cell of `cells` is tinted (`tint`) or not against the same ground's cell beside
## it (the nearest within 2 cells, `_round`, painted the same fill and sign, not in `cells` nor
## ordered), measured on their middle 60 %, clear of any edge line.
func _tinted(image: Image, level: int, cells: Array, tint: bool) -> bool:
	var painted: Dictionary = main.slice.level_cells()
	var signs: PackedInt32Array = painted.signs
	var bg: PackedColorArray = painted.bg
	var world: Vector3i = main.sim.world_size()
	var ordered := {}
	for b in main.sim.designated_blocks():
		ordered[Vector2i(b.x, b.z)] = true
	for c in cells:
		var twin := Vector2i(-1, -1)
		for d in _round(2):
			var n: Vector2i = c + d
			var j: int = n.y * world.x + n.x
			var i: int = c.y * world.x + c.x
			if not cells.has(n) and not ordered.has(n) and signs[j] == signs[i] and bg[j] == bg[i]:
				twin = n
				break
		if twin.x < 0:
			return kit.fail("underground shots: hints, no untinted cell like %s beside it on level %d" % [c, level])
		var warmth := _warmth(_cell_mean(image, c, level, 0.3)) - _warmth(_cell_mean(image, twin, level, 0.3))
		print("underground hints level %d cell %s against %s: warmer by %.3f (tint expected %s)" % [
			level, c, twin, warmth, tint])
		if tint and warmth < HINT_WARMTH:
			return kit.fail("underground shots: hints, cell %s on level %d is not tinted (%.3f)" % [c, level, warmth])
		if not tint and absf(warmth) > HINT_NONE:
			return kit.fail("underground shots: hints, cell %s on level %d is tinted (%.3f) though its order is 2 or more levels off" % [
				c, level, warmth])
	return true


## On the fort's level, the striped walls over the 3 by 3's south row (the corridor's north walls,
## x 22 dirt, x 24 rock) keep their edge line along the corridor: full, no sign and lined on their
## south side in the painted cells, and as many pixels of their line's colour (the legend's; INK_KEPT
## of them at least) in the cell's southern quarter, its middle half across, as the unstriped wall
## beside them of the same ground (x 21 dirt, x 25 rock).
func _signs_kept(image: Image) -> bool:
	var cells: Dictionary = main.slice.level_cells()
	var world: Vector3i = main.sim.world_size()
	var z: int = HINT_AREA.end.y - 1
	var lines := {}
	for entry in main.slice.legend(false):
		if entry.edge != null:
			lines[entry.name.get_slice(" ", 0)] = entry.edge
	for pair in [[Vector2i(22, z), Vector2i(21, z), "dirt"], [Vector2i(24, z), Vector2i(25, z), "rock"]]:
		for c in pair.slice(0, 2):
			var i: int = c.y * world.x + c.x
			if cells.full[i] == 0 or cells.signs[i] != " ".unicode_at(0) or cells.edges[i] & 4 == 0:
				return kit.fail("underground shots: hints, %s on level %d is not a wall lined on its south side" % [c, LEVEL])
		var line: Color = lines[pair[2]]
		var tinted := _line_pixels(image, pair[0], line)
		var plain := _line_pixels(image, pair[1], line)
		var kept := float(tinted) / maxf(plain, 1.0)
		print("underground hints line: %s has %d pixels of its line, %s unstriped %d (%.2f)" % [
			pair[0], tinted, pair[1], plain, kept])
		if plain == 0 or kept < INK_KEPT:
			return kit.fail("underground shots: hints, the striped wall at %s keeps %.2f of its line (%d pixels beside)" % [
				pair[0], kept, plain])
	return true


## The pixels of `line`'s colour (within 0.06 a channel) in the southern quarter of `cell` on the
## fort's level, its middle half across.
func _line_pixels(image: Image, cell: Vector2i, line: Color) -> int:
	var at := kit.cell_on_screen(Vector3i(cell.x, LEVEL, cell.y))
	var px := _cell_px()
	var n := 0
	for y in range(floori(at.y + px * 0.25), ceili(at.y + px * 0.5)):
		for x in range(ceili(at.x - px * 0.25), floori(at.x + px * 0.25)):
			var p := image.get_pixel(x, y)
			if absf(p.r - line.r) < 0.06 and absf(p.g - line.g) < 0.06 and absf(p.b - line.b) < 0.06:
				n += 1
	return n


## The hover over `cell` of `level`: fails unless the level line names `words`.
func _hover_says(cell: Vector2i, level: int, words: String) -> bool:
	kit.hover(kit.cell_on_screen(Vector3i(cell.x, level, cell.y)))
	await kit.real_seconds(0.4)
	var line: String = main._level_text()
	print("underground hints hover %s level %d: %s" % [cell, level, line])
	await _park_mouse()
	if not words in line:
		return kit.fail("underground shots: hints, the hover over %s on level %d says \"%s\", not \"%s\"" % [
			cell, level, line, words])
	return true


## On level 3, the solid ground under the fort's rooms and corridor (full blocks with no edge line,
## the ladder's column left out) against the plain fill of the same ground 2 to 4 cells from it:
## fails unless striped (STRIPED of its pixels in its pale stripes' colour), lighter by UNDER_LIFT,
## darker than a lit floor (the legend's, of the same ground) by FLOOR_GAP and darker than
## `wall_ink` (a wall's edge line on the fort's level). The rock cells under the rooms are added to
## `under_rock`.
func _under_rooms(image: Image, wall_ink: float, under_rock: Array[Vector2i]) -> bool:
	var cells: Dictionary = main.slice.level_cells()
	var world: Vector3i = main.sim.world_size()
	var under := {}
	for area in DUG:
		for z in range(area.position.y, area.end.y):
			for x in range(area.position.x, area.end.x):
				under[Vector2i(x, z)] = true
	var ordered := {}
	for b in main.sim.designated_blocks():
		ordered[Vector2i(b.x, b.z)] = true
	var floors := {}
	for entry in main.slice.legend(false):
		if entry.name.ends_with("floor on this level"):
			floors[entry.name.get_slice(" ", 0)] = _luma(entry.bg)
	var sums := {"dirt under": [0.0, 0, 0.0], "rock under": [0.0, 0, 0.0], "dirt fill": [0.0, 0, 0.0],
		"rock fill": [0.0, 0, 0.0]}
	for z in range(22, 33):
		for x in range(12, 33):
			var c := Vector2i(x, z)
			var i: int = z * world.x + x
			if cells.full[i] == 0 or cells.edges[i] != 0 or ordered.has(c):
				continue
			var near := 99
			for u in under:
				near = mini(near, maxi(absi(u.x - x), absi(u.y - z)))
			var mean := _cell_mean(image, c, LEVEL - 1)
			var ground := "rock" if mean.b > mean.r else "dirt"  # the fills: slate grey, brown
			var what: String = ground + (" under" if near == 0 else " fill" if near >= 2 and near <= 4 else "")
			if not sums.has(what):
				continue
			if what == "rock under":
				under_rock.append(c)
			sums[what][0] += _luma(mean)
			sums[what][1] += 1
			sums[what][2] += _share_near(image, c, LEVEL - 1, TerrierSlice.pattern("above " + ground).color)
	print("underground hints under the rooms: %s, wall line %.3f, floors %s" % [sums, wall_ink, floors])
	for ground in ["dirt", "rock"]:
		var n_under: int = sums[ground + " under"][1]
		var n_fill: int = sums[ground + " fill"][1]
		if n_under == 0 or n_fill == 0:
			return kit.fail("underground shots: hints, no %s under the rooms or beside them on level %d" % [ground, LEVEL - 1])
		var lit: float = sums[ground + " under"][0] / n_under
		var fill: float = sums[ground + " fill"][0] / n_fill
		var striped: float = sums[ground + " under"][2] / n_under
		var plain: float = sums[ground + " fill"][2] / n_fill
		print("underground hints %s: under the rooms %.3f (striped %.2f), plain fill %.3f (%.2f), lift %.3f, floor %.3f" % [
			ground, lit, striped, fill, plain, lit - fill, floors[ground]])
		if striped < STRIPED or plain > 0.01 or lit - fill < UNDER_LIFT or lit > floors[ground] - FLOOR_GAP \
				or lit >= wall_ink:
			return kit.fail("underground shots: hints, %s under the rooms %.3f (striped %.2f) against its fill %.3f (%.2f), a lit floor %.3f and a wall's line %.3f" % [
				ground, lit, striped, fill, plain, floors[ground], wall_ink])
	return true


## The share of a cell's pixels (its middle 80 %) within 0.04 a channel of `colour`.
func _share_near(image: Image, cell: Vector2i, level: int, colour: Color) -> float:
	var at := kit.cell_on_screen(Vector3i(cell.x, level, cell.y))
	var half := _cell_px() * 0.4
	var n := 0
	var all := 0
	for y in range(ceili(at.y - half), floori(at.y + half)):
		for x in range(ceili(at.x - half), floori(at.x + half)):
			all += 1
			n += int(_near(image.get_pixel(x, y), colour, 0.04))
	return float(n) / maxi(all, 1)


## A cell's mean colour on screen, its middle (`half` of a cell each way: 0.4, its middle 80 %).
func _cell_mean(image: Image, cell: Vector2i, level: int, share := 0.4) -> Color:
	var at := kit.cell_on_screen(Vector3i(cell.x, level, cell.y))
	var half := _cell_px() * share
	var sum := Color(0, 0, 0, 0)
	var n := 0
	for y in range(ceili(at.y - half), floori(at.y + half)):
		for x in range(ceili(at.x - half), floori(at.x + half)):
			sum += image.get_pixel(x, y)
			n += 1
	return sum / maxf(n, 1.0)


## The cells within `reach` (Chebyshev) of a cell, as offsets, nearest first (Manhattan), the
## row's before the column's on a tie: west, east, north, south, then the diagonals and on.
func _round(reach: int) -> Array[Vector2i]:
	var round: Array[Vector2i] = []
	for dz in range(-reach, reach + 1):
		for dx in range(-reach, reach + 1):
			if dx != 0 or dz != 0:
				round.append(Vector2i(dx, dz))
	round.sort_custom(func(a: Vector2i, b: Vector2i) -> bool:
		var ka := (absi(a.x) + absi(a.y)) * 10 + absi(a.y)
		var kb := (absi(b.x) + absi(b.y)) * 10 + absi(b.y)
		return ka < kb or (ka == kb and (a.y < b.y or (a.y == b.y and a.x < b.x))))
	return round


## Red over blue of a colour (0 to 1): how orange it is.
func _warmth(c: Color) -> float:
	return c.r - c.b


## The luma a wall's edge line reaches in its cell on the fort's level: 0.6 of its brightest pixel's
## (the whole cell: the line runs along its side), well over its dark fill.
func _sign_threshold(image: Image, cell: Vector2i) -> float:
	var lumas := _cell_lumas(image, cell)
	lumas.sort()
	return 0.6 * lumas[lumas.size() - 1]


## The mean luma of a wall cell's edge line on the fort's level (its pixels over `_sign_threshold`).
func _ink_luma(image: Image, cell: Vector2i) -> float:
	var ink := _ink_pixels(image, cell, _sign_threshold(image, cell))
	var sum := 0.0
	for l in ink:
		sum += l
	return sum / maxf(ink.size(), 1.0)


## The lumas of a cell's pixels on the fort's level at `bright` or over.
func _ink_pixels(image: Image, cell: Vector2i, bright: float) -> PackedFloat32Array:
	var ink := PackedFloat32Array()
	for l in _cell_lumas(image, cell):
		if l >= bright:
			ink.append(l)
	return ink


## The lumas of a cell's pixels on the fort's level, the whole cell.
func _cell_lumas(image: Image, cell: Vector2i) -> PackedFloat32Array:
	var at := kit.cell_on_screen(Vector3i(cell.x, LEVEL, cell.y))
	var half := _cell_px() * 0.5
	var lumas := PackedFloat32Array()
	for y in range(floori(at.y - half), ceili(at.y + half)):
		for x in range(floori(at.x - half), ceili(at.x + half)):
			lumas.append(_luma(image.get_pixel(x, y)))
	return lumas
