extends RefCounted
## Shots 73a to 73f, after underground.gd (`--underground-only`): the fort of the player's level 2
## screenshot (23 Dec 2026) rebuilt on the seed-42 world, in a new game with 3 dwarves, free time
## off, no caverns, in the default screen. A ladder from the meadow down to level 4 (LADDER), a
## dirt room at its foot with a 2 by 3 stockpile, a corridor east into the rock, a hall, two rooms
## north of it and one south behind one-cell doorways (ROOMS), dug by the dwarves; the stones they
## leave hauled until two dwarves share a cell, the rest left lying; then six digs into the hall's
## east wall and three given from the levels next to it, left pending. Shot in the lively look at a
## large zoom (73a), the start zoom's 14 px cells (73b) and the smallest zoom (73c); in the plain
## look at those zooms for the checks (73d to 73f).
## Fails unless, measured on the plain shots (each cell's median colour, `_cell_colour`): the
## floors and the solid ground's fill differ by a WCAG contrast of FLOOR_MASS or more, rock and
## dirt alike; every dwarf colour (TerrierSlice.dwarf_color, the six) reaches DWARF_FLOOR against
## both floors, and each dwarf's own colour covers DISC_SHARE of his cell or more, two sharing a
## cell alike; the orders' orange, the stripes of an order one level off,
## the stockpile and the ladder are each DISTINCT (CIE76 colour difference) or more from both floors
## and both fills, the stripes from the orange too and less colourful than it (`_distinct`); and
## the room outlines are whole (`_outline`): on every side of a wall facing open space on the level
## (from TerrierSlice.level_cells' full blocks), at the smallest zoom and the large one, a pixel of
## its edge line within the side's band, every pixel along it, and in every corner the outline turns.

const ShotKit := preload("res://shots/kit.gd")
const MapFirst := preload("res://shots/map_first.gd")
const LEVEL := 4
## The ladder from the meadow (level 7) to LEVEL, as underground.gd's.
const LADDER := Vector3i(20, 7, 27)
## The cells dug on LEVEL (x, z, width, depth): the dirt room at the ladder's foot, the corridor
## east from it, the hall in the rock, the two north rooms and their doorways, the south room and
## its doorway.
const ROOMS: Array[Rect2i] = [Rect2i(17, 25, 3, 4), Rect2i(21, 27, 4, 1), Rect2i(25, 24, 6, 6),
	Rect2i(25, 20, 3, 3), Rect2i(29, 20, 3, 3), Rect2i(26, 23, 1, 1), Rect2i(30, 23, 1, 1),
	Rect2i(27, 30, 1, 1), Rect2i(26, 31, 3, 3)]
## The stockpile (x, z, width, depth) in the dirt room.
const STOCKPILE := Rect2i(17, 25, 2, 3)
## The digs left pending: into the hall's east wall; one level under the dirt south-west of the hall
## and one level over the wall between the north rooms.
const PENDING: Array[Vector3i] = [Vector3i(31, LEVEL, 25), Vector3i(31, LEVEL, 26), Vector3i(31, LEVEL, 27),
	Vector3i(32, LEVEL, 26), Vector3i(32, LEVEL, 27), Vector3i(31, LEVEL, 28)]
const OFF_LEVEL: Array[Vector3i] = [Vector3i(22, LEVEL - 1, 31), Vector3i(23, LEVEL - 1, 31), Vector3i(28, LEVEL + 1, 21)]
## The map's centre (cells) and zooms: large (32 px cells), the start zoom (14 px), the least.
const CENTRE := Vector2(24.5, 26.5)
const ZOOMS := [4.0, MapFirst.DEFAULT_MAP_ZOOM, 0.6]
## Game seconds the fort may take to dig, and the hauling until two dwarves share a cell; its step.
const DIG_LIMIT := 4000.0
const HAUL_LIMIT := 600.0
const HAUL_STEP := 1.0 / 30.0
## Two dwarves share a cell when their feet are this close (blocks, horizontally) in one cell.
const SHARED := 0.3
## Stacked stones there must be at least, before waiting for the two to share a cell.
const STACKED := 12
## The least WCAG contrast of the floors against the fill, and of a dwarf's colour against each
## floor; the least CIE76 difference of a mark (order, stripes, stockpile, ladder) from the floors
## and fills.
const FLOOR_MASS := 3.0
const DWARF_FLOOR := 3.0
const DISTINCT := 20.0
## The least share of his cell a dwarf's own colour covers: at the large zoom a lone dwarf's disc
## covers about 0.19 of it, each of two sharing it about 0.06 (ring and face left out), a hidden one 0.
const DISC_SHARE := 0.04

var kit: ShotKit
var main: Node3D
var map_first: MapFirst
## The legend's colours by row name (TerrierSlice.legend): what each kind of cell is painted.
var named := {}


func _init(shot_kit: ShotKit) -> void:
	kit = shot_kit
	main = kit.main
	map_first = MapFirst.new(shot_kit)


func run() -> bool:
	if main.sim.seed != 42:
		return kit.fail("fort shots: made for seed 42, not %d" % main.sim.seed)
	for entry in main.slice.legend(false):
		named[entry.name] = entry
	main.set_caverns(false)
	main.sim.set_dwarf_count(3)  # a new game
	main.sim.set_free_time(false)
	main.add_dwarf_views()
	main._refresh_markers()
	main.slice.lively = false
	main.rig.follow = null
	if not await _dig():
		return false
	main.map_first = true
	main.legend_on = false
	main.set_view_2d(true)
	main.set_inset(main.INSET_SPLIT)
	main.sim.set_view_level(LEVEL)
	main._on_level_changed()
	kit.hover(Vector2(24, 20))
	await kit.real_seconds(0.6)
	var names := ["large", "small", "smallest"]
	for lively in [true, false]:
		main.slice.lively = lively
		for i in ZOOMS.size():
			main.map_camera.position = CENTRE * main.slice.cell_size()
			main.map_camera.set_zoom_level(ZOOMS[i])
			await kit.real_seconds(0.8)
			var name: String = "73%s_fort_%s_%s" % ["abcdef"[i + (0 if lively else 3)], "lively" if lively else "plain", names[i]]
			if not await map_first._shot(name):
				return false
			if lively or not _checked():
				continue
			var image := kit.node.get_viewport().get_texture().get_image()
			if i == 0 and not (_contrasts(image, name) and _distinct(image, name)):
				return false
			if i != 1 and not _outline(image, name):
				return false
	main.slice.lively = false
	return true


## Whether this build draws the look the checks are for (edge lines; a build before has none).
func _checked() -> bool:
	return main.slice.level_cells().has("edges")


## The fort dug (game time run by hand), the stockpile laid out, the stones hauled until two
## dwarves share a cell; then the pending orders given. Game time left stopped.
func _dig() -> bool:
	if not await kit.pick_tool("dig"):
		return false
	var ladder: Dictionary = main.sim.order_ladder(LADDER, LEVEL)
	if not ladder.ok:
		return kit.fail("fort shots: the ladder at %s refused: %s" % [LADDER, ladder.text])
	main._tell(ladder.text)
	for room in ROOMS:
		for z in range(room.position.y, room.end.y):
			for x in range(room.position.x, room.end.x):
				if not _order(Vector3i(x, LEVEL, z)):
					return false
	main._refresh_markers()
	if not await kit.step_until(func(): return main.sim.designated_blocks().is_empty(), DIG_LIMIT):
		return kit.fail("fort shots: the fort is not dug after %.0f game seconds (%d orders left)" % [
			DIG_LIMIT, main.sim.designated_blocks().size()])
	var laid: Dictionary = main.sim.stockpile(Vector3i(STOCKPILE.position.x, LEVEL - 1, STOCKPILE.position.y),
		Vector3i(STOCKPILE.end.x - 1, LEVEL - 1, STOCKPILE.end.y - 1))
	if not laid.ok:
		return kit.fail("fort shots: the stockpile refused: %s" % laid.text)
	main._refresh_items()
	if not await kit.step_until(func(): return main.sim.item_counts().stacked >= STACKED, HAUL_LIMIT):
		return kit.fail("fort shots: %s stacked after %.0f game seconds" % [main.sim.item_counts(), HAUL_LIMIT])
	if not await kit.step_until(_sharing, HAUL_LIMIT, HAUL_STEP):
		return kit.fail("fort shots: no two dwarves share a cell in %.0f game seconds of hauling" % HAUL_LIMIT)
	kit.settle_effects()
	for b in PENDING + OFF_LEVEL:
		if not _order(b):
			return false
	main._refresh_markers()
	main._refresh_items()
	print("fort dug: items %s, dwarves at %s" % [main.sim.item_counts(),
		range(main.sim.dwarf_count()).map(func(i): return main.sim.dwarf_position(i))])
	return true


func _order(block: Vector3i) -> bool:
	var refused: String = main.sim.order(block, Vector3i.ZERO)
	if not refused.is_empty():
		return kit.fail("fort shots: dig at %s refused: %s" % [block, refused])
	main._tell("Dig ordered")
	return true


## Two dwarves in one cell, their feet SHARED or closer.
func _sharing() -> bool:
	var n: int = main.sim.dwarf_count()
	for i in n:
		for j in range(i + 1, n):
			var a: Vector3 = main.sim.dwarf_position(i)
			var b: Vector3 = main.sim.dwarf_position(j)
			if main.sim.dwarf_cell(i) == main.sim.dwarf_cell(j) and Vector2(a.x, a.z).distance_to(Vector2(b.x, b.z)) <= SHARED:
				return true
	return false


## The cells of the shown level painted `entry`'s fill (a legend row's), clear of what is drawn over
## the terrain (dwarves, items, orders, stripes) and of the HUD, whole on the map's part of the screen.
func _cells_painted(entry: String) -> Array[Vector2i]:
	var cells: Dictionary = main.slice.level_cells()
	var bg: PackedColorArray = cells.bg
	var want: Color = named[entry].bg
	var world: Vector3i = main.sim.world_size()
	var busy := _busy()
	var out: Array[Vector2i] = []
	for z in world.z:
		for x in world.x:
			var c := Vector2i(x, z)
			if bg[z * world.x + x].is_equal_approx(want) and not busy.has(c) and _clear(c):
				out.append(c)
	return out


## The cells something is drawn over each frame: dwarves (and the cells round them, where they
## glide), items, orders on the level and given from the levels next to it.
func _busy() -> Dictionary:
	var busy := {}
	for i in main.sim.dwarf_count():
		var c: Vector3i = main.sim.dwarf_cell(i)
		for dz in [-1, 0, 1]:
			for dx in [-1, 0, 1]:
				busy[Vector2i(c.x + dx, c.z + dz)] = true
	for kind in ["stone", "log", "ration"]:
		for p in main.sim.item_pebbles(kind):
			busy[Vector2i(floori(p.x), floori(p.z))] = true
	for b in main.sim.designated_blocks():
		busy[Vector2i(b.x, b.z)] = true
	return busy


## Cell `c` whole on the map's part of the screen, under no part of the HUD.
func _clear(c: Vector2i) -> bool:
	var r := _cell_rect(c)
	if not main._map_rect().encloses(r):
		return false
	for part in [main.help, main.level_label, main.map_legend, main.tools, main.tools.line,
			main.tools.tip, main.gauge, main.journal, main.message, main.inset, main.pause_mark]:
		if part.visible and part.get_global_rect().grow(2.0).intersects(r):
			return false
	return true


## Cell `c`'s rectangle on screen.
func _cell_rect(c: Vector2i) -> Rect2:
	var px := _cell_px()
	return Rect2(kit.cell_on_screen(Vector3i(c.x, LEVEL, c.y)) - Vector2.ONE * px / 2.0, Vector2.ONE * px)


func _cell_px() -> float:
	return main.slice.cell_size() * main.map_camera.zoom.x


## The median colour (each channel's) of the pixels of cell `c`'s middle 60 %.
func _cell_colour(image: Image, c: Vector2i) -> Color:
	var r := _cell_rect(c).grow(-_cell_px() * 0.2)
	var ch := [PackedFloat32Array(), PackedFloat32Array(), PackedFloat32Array()]
	for y in range(ceili(r.position.y), floori(r.end.y)):
		for x in range(ceili(r.position.x), floori(r.end.x)):
			var p := image.get_pixel(x, y)
			ch[0].append(p.r)
			ch[1].append(p.g)
			ch[2].append(p.b)
	for a in ch:
		a.sort()
	return Color(ch[0][ch[0].size() / 2], ch[1][ch[1].size() / 2], ch[2][ch[2].size() / 2])


## The mean colour of the pixels of cell `c`'s middle 80 % (stripes: their mix).
func _cell_mean(image: Image, c: Vector2i) -> Color:
	var r := _cell_rect(c).grow(-_cell_px() * 0.1)
	var sum := Color(0, 0, 0, 0)
	var n := 0
	for y in range(ceili(r.position.y), floori(r.end.y)):
		for x in range(ceili(r.position.x), floori(r.end.x)):
			sum += image.get_pixel(x, y)
			n += 1
	return sum / maxf(n, 1.0)


## The mean of the cells' median colours, for `entry` (a legend row's fill); fails (null) on none.
func _measured(image: Image, entry: String, name: String) -> Variant:
	var cells := _cells_painted(entry)
	if cells.size() < 2:
		kit.fail("fort shots: %s, %d cells painted as the legend's \"%s\" on screen" % [name, cells.size(), entry])
		return null
	var sum := Color(0, 0, 0, 0)
	for c in cells:
		sum += _cell_colour(image, c)
	var mean: Color = sum / cells.size()
	print("fort %s measured %s: %s over %d cells" % [name, entry, mean.to_html(false), cells.size()])
	return mean


## Floors against the fill, dwarves against the floors (see the top).
func _contrasts(image: Image, name: String) -> bool:
	var m := {}
	for entry in ["rock floor on this level", "dirt floor on this level",
			"rock wall: a pale line on its sides facing open space", "dirt wall: a tan line"]:
		var c = _measured(image, entry, name)
		if c == null:
			return false
		m[entry.get_slice(" ", 0) + (" floor" if "floor" in entry else " fill")] = c
	for floor in ["rock floor", "dirt floor"]:
		for fill in ["rock fill", "dirt fill"]:
			var k := wcag(m[floor], m[fill])
			print("fort %s contrast %s / %s: %.2f" % [name, floor, fill, k])
			if k < FLOOR_MASS:
				return kit.fail("fort shots: %s, the %s and the %s differ by a contrast of %.2f, under %.1f" % [
					name, floor, fill, k, FLOOR_MASS])
	for i in 6:
		var c: Color = TerrierSlice.dwarf_color(i)
		for floor in ["rock floor", "dirt floor"]:
			var k := wcag(c, m[floor])
			print("fort %s contrast dwarf %d %s / %s: %.2f" % [name, i, c.to_html(false), floor, k])
			if k < DWARF_FLOOR:
				return kit.fail("fort shots: %s, dwarf colour %d %s against the %s: %.2f, under %.1f" % [
					name, i, c.to_html(false), floor, k, DWARF_FLOOR])
	# Each dwarf's disc (the plain look, every dwarf of a cell drawn): his colour over DISC_SHARE of
	# his cell or more, the two sharing a cell included.
	for i in main.sim.dwarf_count():
		var cell: Vector3i = main.sim.dwarf_cell(i)
		var share := _colour_share(image, Vector2i(cell.x, cell.z), TerrierSlice.dwarf_color(i))
		print("fort %s dwarf %d at %s: his colour over %.2f of his cell" % [name, i, cell, share])
		if share < DISC_SHARE:
			return kit.fail("fort shots: %s, dwarf %d at %s shows his colour over %.2f of his cell, under %.2f" % [
				name, i, cell, share, DISC_SHARE])
	return true


## The share of cell `c`'s pixels within 0.03 a channel of `colour`.
func _colour_share(image: Image, c: Vector2i, colour: Color) -> float:
	var at := kit.cell_on_screen(Vector3i(c.x, LEVEL, c.y))
	var half := _cell_px() * 0.5
	var n := 0
	var all := 0
	for y in range(ceili(at.y - half), floori(at.y + half)):
		for x in range(ceili(at.x - half), floori(at.x + half)):
			var p := image.get_pixel(x, y)
			all += 1
			if absf(p.r - colour.r) < 0.03 and absf(p.g - colour.g) < 0.03 and absf(p.b - colour.b) < 0.03:
				n += 1
	return float(n) / maxi(all, 1)


## The marks against the floors and fills, and the stripes against the orange (see the top).
func _distinct(image: Image, name: String) -> bool:
	var base := {}
	for entry in ["rock floor on this level", "dirt floor on this level",
			"rock wall: a pale line on its sides facing open space", "dirt wall: a tan line"]:
		base[entry] = _measured(image, entry, name)
	var marks := {}
	marks["order"] = _mean_of(image, PENDING.filter(func(b): return _clear(Vector2i(b.x, b.z))).map(
		func(b): return Vector2i(b.x, b.z)), _cell_colour)
	marks["stripes"] = _mean_of(image, OFF_LEVEL.map(func(b): return Vector2i(b.x, b.z)), _cell_mean)
	var empty_pile: Array[Vector2i] = []
	for c in _cells_painted("stockpile, a stack on it larger and lighter"):
		empty_pile.append(c)
	marks["stockpile"] = _mean_of(image, empty_pile, _cell_colour)
	marks["ladder"] = _mean_of(image, [Vector2i(LADDER.x, LADDER.z)], _cell_colour)
	for mark in marks:
		if marks[mark] == null:
			return kit.fail("fort shots: %s, no %s cell to measure" % [name, mark])
		for entry in base:
			var d := delta_e(marks[mark], base[entry])
			print("fort %s %s %s against %s: dE %.1f" % [name, mark, marks[mark].to_html(false), entry, d])
			if d < DISTINCT:
				return kit.fail("fort shots: %s, the %s is %.1f from the %s, under %.0f" % [name, mark, d, entry, DISTINCT])
	var d := delta_e(marks["stripes"], marks["order"])
	var chroma := func(c: Color) -> float:
		var l := lab(c)
		return Vector2(l.y, l.z).length()
	print("fort %s stripes against the order: dE %.1f, chroma %.1f against %.1f" % [name, d,
		chroma.call(marks["stripes"]), chroma.call(marks["order"])])
	if d < DISTINCT or chroma.call(marks["stripes"]) >= chroma.call(marks["order"]):
		return kit.fail("fort shots: %s, the stripes of an order one level off read as an order (dE %.1f)" % [name, d])
	return true


## The mean of `measure` (an image, a cell) over `cells`; null for none.
func _mean_of(image: Image, cells: Array, measure: Callable) -> Variant:
	if cells.is_empty():
		return null
	var sum := Color(0, 0, 0, 0)
	for c in cells:
		sum += measure.call(image, c)
	return sum / cells.size()


## The room outlines whole (see the top): fails on a side or corner of a wall facing open space
## without its line. The open cells and full blocks from TerrierSlice.level_cells (without caverns
## the colony knows them all); walls under an order or the HUD left out.
func _outline(image: Image, name: String) -> bool:
	var cells: Dictionary = main.slice.level_cells()
	var full: PackedByteArray = cells.full
	var bg: PackedColorArray = cells.bg
	var world: Vector3i = main.sim.world_size()
	var ordered := {}
	for b in main.sim.designated_blocks():
		ordered[Vector2i(b.x, b.z)] = true
	var is_open := func(x: int, z: int) -> bool:
		return x >= 0 and z >= 0 and x < world.x and z < world.z and full[z * world.x + x] == 0
	var rock: Dictionary = named["rock wall: a pale line on its sides facing open space"]
	var dirt: Dictionary = named["dirt wall: a tan line"]
	var px := _cell_px()
	var band := int(clampf(roundf(px * 0.11), 1.0, 5.0)) + 1  # the line's width (EDGE_SHADER) and a pixel
	var sides := 0
	var corners := 0
	var gaps := []
	for z in world.z:
		for x in world.x:
			var c := Vector2i(x, z)
			if full[z * world.x + x] == 0 or ordered.has(c) or not _clear(c):
				continue
			var fill: Color = bg[z * world.x + x]
			var line: Color = rock.edge if fill.is_equal_approx(rock.bg) or fill.b > fill.r else dirt.edge
			var r := _cell_rect(c)
			for d in [Vector2i(0, -1), Vector2i(1, 0), Vector2i(0, 1), Vector2i(-1, 0)]:
				if not is_open.call(x + d.x, z + d.y):
					continue
				sides += 1
				var missing := _side_gaps(image, r, d, band, line)
				if missing > 0:
					gaps.append("%s side %s: %d px" % [c, d, missing])
			for d in [Vector2i(1, -1), Vector2i(1, 1), Vector2i(-1, 1), Vector2i(-1, -1)]:
				if not is_open.call(x + d.x, z + d.y) or is_open.call(x + d.x, z) or is_open.call(x, z + d.y):
					continue
				corners += 1
				if not _corner_lit(image, r, d, band, line):
					gaps.append("%s corner %s" % [c, d])
	print("fort %s outline: %d sides and %d corners of walls facing open space, %.1f px a cell, gaps %s" % [
		name, sides, corners, px, gaps])
	if sides < 40 or not gaps.is_empty():
		return kit.fail("fort shots: %s, the outline has %d gaps over %d sides (%s)" % [name, gaps.size(),
			sides, gaps.slice(0, 8)])
	return true


## The pixel rows (or columns) of the `band` pixels inside the wall `r` along its side `d`, from
## the side inwards: those whose centres lie within `band` of the side.
func _band(r: Rect2, d: Vector2i, band: int) -> Array:
	var along := []
	var across := []
	if d.y != 0:
		along = range(ceili(r.position.x + r.size.x * 0.2), floori(r.end.x - r.size.x * 0.2))
		var first := ceili(r.position.y - 0.5) if d.y < 0 else floori(r.end.y - 0.5)
		across = range(first, first + band) if d.y < 0 else range(first, first - band, -1)
	else:
		along = range(ceili(r.position.y + r.size.y * 0.2), floori(r.end.y - r.size.y * 0.2))
		var first := ceili(r.position.x - 0.5) if d.x < 0 else floori(r.end.x - 0.5)
		across = range(first, first + band) if d.x < 0 else range(first, first - band, -1)
	return [along, across]


## How many pixels along the middle 60 % of wall `r`'s side `d` have no pixel of `line` within
## `band` of the side, inside the wall.
func _side_gaps(image: Image, r: Rect2, d: Vector2i, band: int, line: Color) -> int:
	var b := _band(r, d, band)
	var missing := 0
	for t in b[0]:
		var lit := false
		for u in b[1]:
			var p := image.get_pixel(t, u) if d.y != 0 else image.get_pixel(u, t)
			if _is_line(p, line):
				lit = true
				break
		if not lit:
			missing += 1
	return missing


## Whether a pixel of `line` lies in the `band` by `band` corner `d` of wall `r`.
func _corner_lit(image: Image, r: Rect2, d: Vector2i, band: int, line: Color) -> bool:
	var xs: Array = _band(r, Vector2i(d.x, 0), band)[1]
	var ys: Array = _band(r, Vector2i(0, d.y), band)[1]
	for y in ys:
		for x in xs:
			if _is_line(image.get_pixel(x, y), line):
				return true
	return false


func _is_line(p: Color, line: Color) -> bool:
	return absf(p.r - line.r) < 0.06 and absf(p.g - line.g) < 0.06 and absf(p.b - line.b) < 0.06


## WCAG 2 contrast ratio of two sRGB colours (1 to 21).
static func wcag(a: Color, b: Color) -> float:
	var la := luminance(a)
	var lb := luminance(b)
	return (maxf(la, lb) + 0.05) / (minf(la, lb) + 0.05)


## Relative luminance (WCAG 2) of an sRGB colour.
static func luminance(c: Color) -> float:
	var l := c.srgb_to_linear()
	return 0.2126 * l.r + 0.7152 * l.g + 0.0722 * l.b


## CIE L*a*b* (D65) of an sRGB colour, as (L, a, b).
static func lab(c: Color) -> Vector3:
	var l := c.srgb_to_linear()
	var xyz := Vector3(
		(0.4124 * l.r + 0.3576 * l.g + 0.1805 * l.b) / 0.95047,
		0.2126 * l.r + 0.7152 * l.g + 0.0722 * l.b,
		(0.0193 * l.r + 0.1192 * l.g + 0.9505 * l.b) / 1.08883)
	var f := func(t: float) -> float: return pow(t, 1.0 / 3.0) if t > 0.008856 else 7.787 * t + 16.0 / 116.0
	var fx: float = f.call(xyz.x)
	var fy: float = f.call(xyz.y)
	var fz: float = f.call(xyz.z)
	return Vector3(116.0 * fy - 16.0, 500.0 * (fx - fy), 200.0 * (fy - fz))


## CIE76 colour difference of two sRGB colours.
static func delta_e(a: Color, b: Color) -> float:
	return lab(a).distance_to(lab(b))
