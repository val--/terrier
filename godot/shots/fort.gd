extends RefCounted
## Shots 73a to 73f, after underground.gd (`--underground-only`): the fort of the player's level 2
## screenshot (23 Dec 2026) rebuilt on the seed-42 world, in a new game with 3 dwarves, free time
## off, no caverns, in the default screen. A ladder from the meadow down to level 4 (LADDER), a
## dirt room at its foot with a 2 by 3 stockpile, a corridor east into the rock, a hall, two rooms
## north of it and one south behind one-cell doorways (ROOMS), dug by the dwarves; the stones they
## leave hauled until two dwarves share a cell, the rest left lying; then six digs into the hall's
## east wall and three given from the levels next to it, left pending. Shot in the lively look at a
## large zoom (73a), the start zoom's 14 px cells (73b) and the smallest zoom (73c); in the plain
## look at those zooms (73d to 73f).
## Every check runs and prints its measure; the run fails at the end on any that failed. On the
## plain large shot, each kind of cell measured as the mean of its cells' median colours (a band's
## on its cells' outer 15 %, `_frame_colour`, clear of the `#`; `_measure`; the kinds from
## TerrierSlice.level_cells, `_kinds`): a wall's light band against the
## floor and against the mass of the same material, a WCAG contrast of BAND_FLOOR and BAND_MASS or
## more; a wall's `#` against its band (its cells' brightest pixels, `_ink`), HASH_BAND or more; the
## floor against the mass, FLOOR_MASS (CIE76) or more, rock and dirt alike; the orders' orange, the
## ladder and an empty stockpile cell each DISTINCT (CIE76) or more from every band, floor and mass
## (`_marks`); a loose stone and its count over LOOSE_COVER of its floor cell at most, and a stack
## on the stockpile over STACK_LIFT times the loose stones' mean cover or more (`_stones`). On the
## plain small and smallest shots, every wall band whole (`_rings`: each pixel of each indoor wall's
## cell lighter than the midpoint between the darkest band and the lightest floor or mass, the
## cells a dwarf's glyph may cover left out). On the large shots, plain and lively, the two dwarves
## sharing a cell two smileys side by side (`_pair`), and on the smallest shots every dwarf a blob
## of his own (`_blobs`; a blob: the largest patch of pixels of his colour's hue near his cell,
## `_patch`).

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
## The least WCAG contrast of a wall's band against the floor and against the mass of its
## material, and of a `#` against its band; the least CIE76 difference of the floor from the mass
## and of a mark (order, ladder, stockpile) from every band, floor and mass.
const BAND_FLOOR := 2.5
const BAND_MASS := 2.5
const HASH_BAND := 4.5
const FLOOR_MASS := 5.0
const DISTINCT := 20.0
## The most of its floor cell a loose stone (with its count) covers (pixels off the floor's colour
## by 0.06 of luma or more), and how much more a stack on the stockpile covers at least.
const LOOSE_COVER := 0.12
const STACK_LIFT := 1.5
## A dwarf's blob (`_patch`): pixels within HUE_NEAR degrees of his colour's hue, saturation and
## value SAT_MIN and VALUE_MIN or more. At the large zoom each of two sharing a cell spans
## PAIR_MIN pixels or more both ways, PAIR_ROUND of its height across or more (no sliver), and the
## two overlap by PAIR_OVERLAP of the smaller at most; at the smallest zoom each spans BLOB_MIN
## pixels or more both ways and every two are BLOB_APART pixels apart or more (centres).
const HUE_NEAR := 18.0
const SAT_MIN := 0.35
const VALUE_MIN := 0.55
const PAIR_MIN := 9
const PAIR_ROUND := 0.7
const PAIR_OVERLAP := 0.1
const BLOB_MIN := 6
const BLOB_APART := 5.0

var kit: ShotKit
var main: Node3D
var map_first: MapFirst
## What failed, every check run (`_fail`); the run fails at the end on any.
var failures: Array[String] = []


func _init(shot_kit: ShotKit) -> void:
	kit = shot_kit
	main = kit.main
	map_first = MapFirst.new(shot_kit)


func run() -> bool:
	if main.sim.seed != 42:
		return kit.fail("fort shots: made for seed 42, not %d" % main.sim.seed)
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
			var image := kit.node.get_viewport().get_texture().get_image()
			if i == 0 and not lively:
				_measure(image, name)
			if i > 0 and not lively:
				_rings(image, name)
			if i == 0:
				_pair(image, name)
			if i == 2:
				_blobs(image, name)
	main.slice.lively = false
	if not failures.is_empty():
		return kit.fail("fort shots: %d checks failed: %s" % [failures.size(), " | ".join(failures)])
	return true


## Records a failed check (printed now; the run fails at its end).
func _fail(reason: String) -> void:
	printerr("fort shots: check failed: ", reason)
	failures.append(reason)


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




## The cells of the shown level by kind, clear of what is drawn over the terrain (dwarves and the
## cells round them, items, orders) and of the HUD: "rock band", "dirt band" (indoor walls: `#` on
## a light fill), "rock mass", "dirt mass" (full blocks with no sign), "rock floor", "dirt floor"
## (`.` cells), each kind's cells painted its most common fill (TerrierSlice.level_cells), dirt
## the warmer (red over blue); `{kind: {bg: Color, cells: Array[Vector2i]}}`.
func _kinds() -> Dictionary:
	var cells: Dictionary = main.slice.level_cells()
	var world: Vector3i = main.sim.world_size()
	var busy := _busy()
	var counts := {}
	for z in world.z:
		for x in world.x:
			var i := z * world.x + x
			var sign: String = String.chr(cells.signs[i])
			var what := "band" if cells.full[i] == 1 and sign == "#" else "mass" if cells.full[i] == 1 and sign == " " \
				else "floor" if cells.full[i] == 0 and sign == "." else ""
			if what.is_empty() or busy.has(Vector2i(x, z)):
				continue
			var bg: Color = cells.bg[i]
			var kind: String = ("dirt " if bg.r > bg.b + 0.02 else "rock ") + what
			var key := bg.to_html(false)
			if not counts.has(kind):
				counts[kind] = {}
			if not counts[kind].has(key):
				counts[kind][key] = []
			counts[kind][key].append(Vector2i(x, z))
	var out := {}
	for kind in counts:
		var best := ""
		for key in counts[kind]:
			if best.is_empty() or counts[kind][key].size() > counts[kind][best].size():
				best = key
		var shown: Array[Vector2i] = []
		for c in counts[kind][best]:
			if _clear(c):
				shown.append(c)
		out[kind] = {"bg": Color.html(best), "cells": shown}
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


## The pixels of cell `c` (those whose centres lie in it), shrunk by `inset` of the cell each side.
func _pixels(image: Image, c: Vector2i, inset := 0.0) -> Array[Color]:
	var r := _cell_rect(c).grow(-_cell_px() * inset)
	var out: Array[Color] = []
	for y in range(ceili(r.position.y - 0.5), ceili(r.end.y - 0.5)):
		for x in range(ceili(r.position.x - 0.5), ceili(r.end.x - 0.5)):
			out.append(image.get_pixel(x, y))
	return out


## The median colour (each channel's) of the pixels of cell `c`'s middle 60 %.
func _cell_colour(image: Image, c: Vector2i) -> Color:
	var ch := [PackedFloat32Array(), PackedFloat32Array(), PackedFloat32Array()]
	for p in _pixels(image, c, 0.2):
		ch[0].append(p.r)
		ch[1].append(p.g)
		ch[2].append(p.b)
	for a in ch:
		a.sort()
	return Color(ch[0][ch[0].size() / 2], ch[1][ch[1].size() / 2], ch[2][ch[2].size() / 2])


## The median colour (each channel's) of the pixels of cell `c`'s outer 15 % all round, clear of
## its sign (a wall's `#` covers most of its middle at a large zoom).
func _frame_colour(image: Image, c: Vector2i) -> Color:
	var r := _cell_rect(c).grow(-_cell_px() * 0.15)
	var ch := [PackedFloat32Array(), PackedFloat32Array(), PackedFloat32Array()]
	var all := _cell_rect(c)
	for y in range(ceili(all.position.y - 0.5), ceili(all.end.y - 0.5)):
		for x in range(ceili(all.position.x - 0.5), ceili(all.end.x - 0.5)):
			if r.has_point(Vector2(x + 0.5, y + 0.5)):
				continue
			var p := image.get_pixel(x, y)
			ch[0].append(p.r)
			ch[1].append(p.g)
			ch[2].append(p.b)
	for a in ch:
		a.sort()
	return Color(ch[0][ch[0].size() / 2], ch[1][ch[1].size() / 2], ch[2][ch[2].size() / 2])


## The mean of `measure` (an image, a cell) over `cells`; null for none.
func _mean_of(image: Image, cells: Array, measure: Callable) -> Variant:
	if cells.is_empty():
		return null
	var sum := Color(0, 0, 0, 0)
	for c in cells:
		sum += measure.call(image, c)
	return sum / cells.size()


## On the plain large shot: the bands, floors and masses measured, against each other (see the
## top), the `#` against its band, then the marks and the stones.
func _measure(image: Image, name: String) -> void:
	var kinds := _kinds()
	var m := {}
	for kind in ["rock band", "dirt band", "rock mass", "dirt mass", "rock floor", "dirt floor"]:
		var cells: Array = kinds[kind].cells if kinds.has(kind) else []
		if cells.size() < 2:
			_fail("%s, %d cells of %s on screen" % [name, cells.size(), kind])
			return
		m[kind] = _mean_of(image, cells, _frame_colour if kind.ends_with("band") else _cell_colour)
		print("fort %s measured %s: %s over %d cells (painted %s)" % [name, kind, m[kind].to_html(false),
			cells.size(), kinds[kind].bg.to_html(false)])
	for stuff in ["rock", "dirt"]:
		var band: Color = m[stuff + " band"]
		for other in [["floor", BAND_FLOOR], ["mass", BAND_MASS]]:
			var k := wcag(band, m[stuff + " " + other[0]])
			print("fort %s contrast %s band / %s: %.2f" % [name, stuff, other[0], k])
			if k < other[1]:
				_fail("%s, the %s band against the %s: %.2f, under %.1f" % [name, stuff, other[0], k, other[1]])
		var d := delta_e(m[stuff + " floor"], m[stuff + " mass"])
		print("fort %s %s floor / mass: dE %.1f, contrast %.2f" % [name, stuff, d, wcag(m[stuff + " floor"], m[stuff + " mass"])])
		if d < FLOOR_MASS:
			_fail("%s, the %s floor and mass differ by dE %.1f, under %.0f" % [name, stuff, d, FLOOR_MASS])
		var ink := _ink(image, kinds[stuff + " band"].cells)
		var k := wcag(ink, band)
		print("fort %s %s # %s against its band: %.2f" % [name, stuff, ink.to_html(false), k])
		if k < HASH_BAND:
			_fail("%s, the %s # against its band: %.2f, under %.1f" % [name, stuff, k, HASH_BAND])
	_marks(image, name, m)
	_stones(image, name)


## The mean of the brightest 3 % of the pixels of `cells` (a `#`'s strokes).
func _ink(image: Image, cells: Array) -> Color:
	var sum := Color(0, 0, 0, 0)
	for c in cells:
		var px := _pixels(image, c)
		px.sort_custom(func(a: Color, b: Color) -> bool: return luminance(a) > luminance(b))
		var n := maxi(1, px.size() * 3 / 100)
		var top := Color(0, 0, 0, 0)
		for i in n:
			top += px[i]
		sum += top / n
	return sum / maxi(cells.size(), 1)


## The orders' orange, the ladder and an empty stockpile cell against the bands, floors and masses.
func _marks(image: Image, name: String, m: Dictionary) -> void:
	var marks := {}
	marks["order"] = _mean_of(image, PENDING.filter(func(b): return _clear(Vector2i(b.x, b.z))).map(
		func(b): return Vector2i(b.x, b.z)), _cell_colour)
	marks["ladder"] = _mean_of(image, [Vector2i(LADDER.x, LADDER.z)], _cell_colour)
	var busy := _busy()
	var empty: Array[Vector2i] = []
	for z in range(STOCKPILE.position.y, STOCKPILE.end.y):
		for x in range(STOCKPILE.position.x, STOCKPILE.end.x):
			if not busy.has(Vector2i(x, z)):
				empty.append(Vector2i(x, z))
	marks["stockpile"] = _mean_of(image, empty, _cell_colour)
	for mark in marks:
		if marks[mark] == null:
			_fail("%s, no %s cell to measure" % [name, mark])
			continue
		var least := [999.0, ""]
		for kind in m:
			var d := delta_e(marks[mark], m[kind])
			if d < least[0]:
				least = [d, kind]
			if d < DISTINCT:
				_fail("%s, the %s is dE %.1f from the %s, under %.0f" % [name, mark, d, kind, DISTINCT])
		print("fort %s %s %s: nearest the %s, dE %.1f" % [name, mark, marks[mark].to_html(false), least[1], least[0]])


## Loose stones against stacks on the stockpile: the share of each cell's pixels off its floor's
## painted fill by 0.06 of luma or more (a stone's sign and its count).
func _stones(image: Image, name: String) -> void:
	var cells: Dictionary = main.slice.level_cells()
	var world: Vector3i = main.sim.world_size()
	var near := {}
	for i in main.sim.dwarf_count():
		var c: Vector3i = main.sim.dwarf_cell(i)
		for dz in [-1, 0, 1]:
			for dx in [-1, 0, 1]:
				near[Vector2i(c.x + dx, c.z + dz)] = true
	for b in main.sim.designated_blocks():
		near[Vector2i(b.x, b.z)] = true
	var seen := {}
	var loose := []
	var stacked := []
	for p in main.sim.item_pebbles("stone"):
		var c := Vector2i(floori(p.x), floori(p.z))
		if seen.has(c) or near.has(c) or not _clear(c):
			continue
		seen[c] = true
		var fill := luminance(cells.bg[c.y * world.x + c.x])
		var px := _pixels(image, c)
		var off := px.filter(func(q: Color) -> bool: return absf(luminance(q) - fill) >= 0.06).size()
		var cover := float(off) / maxi(px.size(), 1)
		(stacked if STOCKPILE.has_point(c) else loose).append(cover)
	if loose.is_empty() or stacked.is_empty():
		_fail("%s, %d loose and %d stacked stone cells to measure" % [name, loose.size(), stacked.size()])
		return
	var most: float = loose.max()
	var mean_loose: float = loose.reduce(func(a, b): return a + b, 0.0) / loose.size()
	var mean_stacked: float = stacked.reduce(func(a, b): return a + b, 0.0) / stacked.size()
	print("fort %s stones: loose cover %.3f mean, %.3f most over %d cells; stacked %.3f mean over %d" % [
		name, mean_loose, most, loose.size(), mean_stacked, stacked.size()])
	if most > LOOSE_COVER:
		_fail("%s, a loose stone covers %.3f of its cell, over %.2f" % [name, most, LOOSE_COVER])
	if mean_stacked < mean_loose * STACK_LIFT:
		_fail("%s, a stack covers %.3f of its cell, under %.1f times a loose stone's %.3f" % [name,
			mean_stacked, STACK_LIFT, mean_loose])


## On the plain small and smallest shots, every indoor wall's band whole (see the top).
func _rings(image: Image, name: String) -> void:
	var kinds := _kinds()
	var cells: Dictionary = main.slice.level_cells()
	var world: Vector3i = main.sim.world_size()
	var band_luma := minf(luminance(kinds["rock band"].bg), luminance(kinds["dirt band"].bg))
	var dark := 0.0
	for kind in ["rock mass", "dirt mass", "rock floor", "dirt floor"]:
		dark = maxf(dark, luminance(kinds[kind].bg))
	var floor_at := (band_luma + dark) / 2.0
	var walls := 0
	var gaps := []
	var reach := maxf(_cell_px(), main.slice.dwarf_min_px()) * 0.75
	for z in world.z:
		for x in world.x:
			var i := z * world.x + x
			var c := Vector2i(x, z)
			var bg: Color = cells.bg[i]
			if String.chr(cells.signs[i]) != "#" or luminance(bg) < band_luma - 0.001 or not _clear(c) or _near_dwarf(c, reach):
				continue
			walls += 1
			var low := 1.0
			for p in _pixels(image, c):
				low = minf(low, luminance(p))
			if low < floor_at:
				gaps.append("%s %.3f" % [c, low])
	print("fort %s rings: %d indoor wall cells, every pixel over %.3f (band %.3f, floor or mass %.3f), gaps %s" % [
		name, walls, floor_at, band_luma, dark, gaps.slice(0, 8)])
	if walls < 40 or not gaps.is_empty():
		_fail("%s, %d of %d wall cells broken (%s)" % [name, gaps.size(), walls, gaps.slice(0, 8)])


## Whether cell `c` lies within `reach` pixels (on screen, its rectangle) of a dwarf's cell centre.
func _near_dwarf(c: Vector2i, reach: float) -> bool:
	var r := _cell_rect(c)
	for i in main.sim.dwarf_count():
		var d: Vector3i = main.sim.dwarf_cell(i)
		var at := kit.cell_on_screen(Vector3i(d.x, LEVEL, d.z))
		if Rect2(at - Vector2.ONE * reach, Vector2.ONE * reach * 2.0).intersects(r):
			return true
	return false


## The two dwarves sharing a cell, two smileys side by side (see the top).
func _pair(image: Image, name: String) -> void:
	var pair := []
	for i in main.sim.dwarf_count():
		for j in range(i + 1, main.sim.dwarf_count()):
			if main.sim.dwarf_cell(i) == main.sim.dwarf_cell(j):
				pair = [i, j]
	if pair.is_empty():
		_fail("%s, no two dwarves share a cell" % name)
		return
	var cell: Vector3i = main.sim.dwarf_cell(pair[0])
	var at := kit.cell_on_screen(Vector3i(cell.x, LEVEL, cell.z))
	var boxes := []
	for i in pair:
		var blob := _patch(image, at, _cell_px() * 1.2, main.slice.dwarf_color(i))
		var box: Rect2i = blob.box
		var round: float = float(mini(box.size.x, box.size.y)) / maxi(maxi(box.size.x, box.size.y), 1)
		print("fort %s pair: dwarf %d at %s a blob %s px (%d pixels), round %.2f" % [name, i, cell, box, blob.n, round])
		if mini(box.size.x, box.size.y) < PAIR_MIN or round < PAIR_ROUND:
			_fail("%s, dwarf %d sharing %s is a blob %s px (at least %d px both ways, round %.1f)" % [name, i,
				cell, box.size, PAIR_MIN, PAIR_ROUND])
		boxes.append(box)
	var overlap: float = float(boxes[0].intersection(boxes[1]).get_area()) / maxi(mini(boxes[0].get_area(), boxes[1].get_area()), 1)
	print("fort %s pair: overlap %.2f of the smaller" % [name, overlap])
	if overlap > PAIR_OVERLAP:
		_fail("%s, the two dwarves sharing %s overlap by %.2f, over %.2f" % [name, cell, overlap, PAIR_OVERLAP])


## On the smallest shots, every dwarf a blob of his own (see the top).
func _blobs(image: Image, name: String) -> void:
	var centres := []
	for i in main.sim.dwarf_count():
		var cell: Vector3i = main.sim.dwarf_cell(i)
		var at := kit.cell_on_screen(Vector3i(cell.x, LEVEL, cell.z))
		var blob := _patch(image, at, main.slice.dwarf_min_px() * 1.5, main.slice.dwarf_color(i))
		var box: Rect2i = blob.box
		print("fort %s dwarf %d at %s: a blob %s px (%d pixels)" % [name, i, cell, box, blob.n])
		if mini(box.size.x, box.size.y) < BLOB_MIN:
			_fail("%s, dwarf %d at %s is a blob %s px, under %d px both ways" % [name, i, cell, box.size, BLOB_MIN])
		centres.append(Vector2(box.get_center()))
	for i in centres.size():
		for j in range(i + 1, centres.size()):
			var d: float = centres[i].distance_to(centres[j])
			print("fort %s dwarves %d and %d: %.1f px apart" % [name, i, j, d])
			if d < BLOB_APART:
				_fail("%s, dwarves %d and %d make one blob (%.1f px apart)" % [name, i, j, d])


## The largest 8-connected patch of `colour`'s hue (HUE_NEAR, SAT_MIN, VALUE_MIN) within `reach`
## pixels of `at`: `{n: its pixels, box: Rect2i}`.
func _patch(image: Image, at: Vector2, reach: float, colour: Color) -> Dictionary:
	var near := func(p: Color) -> bool:
		var dh := absf(p.h - colour.h) * 360.0
		return minf(dh, 360.0 - dh) <= HUE_NEAR and p.s >= SAT_MIN and p.v >= VALUE_MIN
	var lo := Vector2i((at - Vector2.ONE * reach).floor())
	var hi := Vector2i((at + Vector2.ONE * reach).ceil())
	var seen := {}
	var best := {}
	for y in range(lo.y, hi.y + 1):
		for x in range(lo.x, hi.x + 1):
			var start := Vector2i(x, y)
			if seen.has(start) or not near.call(image.get_pixel(x, y)):
				continue
			var patch := {start: true}
			seen[start] = true
			var todo: Array[Vector2i] = [start]
			while not todo.is_empty():
				var p: Vector2i = todo.pop_back()
				for dy in [-1, 0, 1]:
					for dx in [-1, 0, 1]:
						var n := p + Vector2i(dx, dy)
						if seen.has(n) or n.x < lo.x or n.y < lo.y or n.x > hi.x or n.y > hi.y:
							continue
						if near.call(image.get_pixel(n.x, n.y)):
							seen[n] = true
							patch[n] = true
							todo.append(n)
			if patch.size() > best.size():
				best = patch
	if best.is_empty():
		return {"n": 0, "box": Rect2i(Vector2i(at), Vector2i.ZERO)}
	var a := Vector2i(1 << 20, 1 << 20)
	var b := -a
	for p: Vector2i in best:
		a = a.min(p)
		b = b.max(p)
	return {"n": best.size(), "box": Rect2i(a, b - a + Vector2i.ONE)}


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
