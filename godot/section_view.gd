extends PanelContainer
## The room tool's section, under the mini-map while a room is laid out (main.gd _show_room): the ground cut
## upright through the room, as the colony knows it (TerrierSim.section):
## sky, soil, rooms, ladders and orders, the room in the middle of it with a dwarf in it for scale, how high it is
## and how much ground is left over it. The ground is cut at the room's front; the room is seen into, as a stage: its floor rises to the wall
## at the back, which is smaller and darker, and each way out stands where it is on that floor, one in the front wall before it and seen
## through. Over the ceiling a level is as high in the back as in front, so all of them match the numbers. Deep under the ground, the levels of
## bare rock between the room and the open air are left out, in one band with how many they are, so the room stays large. The mouse shapes the room in it: its ceiling and its sides are pulled, its ladder or
## its stairs put by their foot in any of its walls, its spiral slid over its floor, the wheel raises or lowers it,
## a button turns the section a quarter, three more choose a ladder, stairs or a spiral. Stairs laid out (TerrierSim.check_stairs) are shown there
## too: the end they go to is pulled, up or down, and all of them moved. It gives no order: main.gd does, on these signals.

## The room pulled to these corner blocks.
signal pulled(low: Vector3i, high: Vector3i)
## The room moved as it is, its lowest corner block there.
signal moved(low: Vector3i)
## Its access chosen: "" (a ladder where it needs one), "stairs" or "spiral".
signal access_chosen(kind: String)
## Its access put at the wall over this cell, on the floor's level, or its spiral's four cells from it on.
signal access_put(at: Vector3i)
## The way in dug with it, started at the wall over this cell.
signal entry_put(at: Vector3i)
## One more way out put there (`stairs`, else a ladder), in the wall over the cell `at`; under the world: where it can be.
signal way_added(stairs: bool, at: Vector3i)
## The way out `index` of those added put at the wall over `at`, or taken off.
signal way_put(index: int, at: Vector3i)
signal way_dropped(index: int)
## Its way in taken off, for another to be put.
signal entry_dropped
## The highest level of the way out `index`, -1 for the room's own.
signal raised(index: int, top: int)
signal turned
## A right click, or the button that drops it.
signal dropped
## The buttons under it: the room is ordered as it is laid out, or the one ordered already is cancelled.
signal ordered
signal called_off
## The view goes to where its next way out comes out, then back to its floor.
signal way_seen
## Refused as too high: it is put where it can be.
signal fitted
## Stairs: so many levels more, up or down; as far as this level; to the next place there is for them.
signal stepped(by: int)
signal arrived(level: int)
signal swung

## Its height, a share of its width.
const HudStyle := preload("res://hud_style.gd")
const ASPECT := 0.8
## A cell's side in pixels, at most, and what shows round the room, in cells.
const CELL_MAX := 34.0
const AROUND := 3
const UNDER := 3
const OVER := 2
const NUMBERS := 26.0
const PAD := 4.0
## Heights at the narrowest, all larger in a wide panel: the title, what is said of the room under it (two lines at most), what the mouse can do
## there, and a row of buttons, four of them under the ground.
const TITLE := 20.0
## Its width, a share of the window's.
const WIDTH := 0.28
const SAID := 38.0
const TIP := 18.0
const ROW := 29.0
const TONES := {"good": Color("7bd46b"), "wait": Color("ffc857"), "bad": Color("ff6b5e")}
## Levels are left out when the cells would be smaller than this, at least so many at once, in a band so many cells high.
const SMALL := 24.0
const LEFT_OUT := 3
const BAND := 1.2
## How many blocks before and behind the room what is dug is still shown, dashed, and the least cells of it that get a name.
const ASIDE := 12
const NAMED := 4
## How near the pointer takes hold of an edge, in pixels.
const REACH := 8.0
const FONT_SIZE := 13
## How deep a way out in the front wall stands, the front of the room at 0 and its back at 1; nearer than this on the floor, a foot is put in that wall.
const BEFORE := -0.35
const NEAR := 0.35
const SKY := Color("80aacd")
const CAVE := Color("26242a")
const NOTHING := Color("14181f")
## Grass, dirt, rock.
const GROUND: Array[Color] = [Color("5c963e"), Color("7a5638"), Color("62656e")]
const STONE := Color("9aa0aa")
const LADDER := Color("cda55f")
const ORDER := Color(1.0, 0.55, 0.15, 0.55)
const ROOM := Color(1.0, 0.62, 0.2)
const REFUSED := Color(1.0, 0.3, 0.25)
const NOTE := Color(1.0, 0.89, 0.47)
const PALE := Color("f4f1ea")
const NUMBER := Color(0.67, 0.7, 0.75)
const SKIN := Color("f0cda0")
const COAT := Color("3f6fae")

## The line of the ground cut, from its first cell to its last, on the map (x, z in cells); for the mini-map.
var line := PackedVector2Array()
var _sim: TerrierSim
var _face: Control
var _room := {}
var _key := []
var _cells := PackedByteArray()
var _from := Vector3i.ZERO
var _size := Vector2i.ZERO
## Looking towards `_ahead`, `_right` is to the right; `_first`: the first cell shown, along it.
var _right := Vector3i.RIGHT
var _ahead := Vector3i.FORWARD
var _first := 0
## Quarter turns from looking north, -1 while nobody turned it.
var _turns := -1
## The room is laid out: it can be shaped. What the mouse holds of it, and what is under it: "left", "right", "ceiling",
## "access", "entry" (its way in), "room" (all of it, moved), of the way out added i "way:i", "top:i" and "del:i" (its cross), "top:-1" for the room's own,
## "add_ladder" and "add_stairs", or a button ("turn", "ladder", "stairs", "spiral").
var _open := false
var _held := ""
## The cell the room was taken by, along and up, and its lowest corner block then.
var _taken := Vector2i.ZERO
var _taken_low := Vector3i.ZERO
var _over := ""
var _cell := 1.0
## The ground at the room's back, as _cells at its front.
var _behind := PackedByteArray()
## The levels left out, from _from.y; and where each level starts over the lowest shown, in cells, one more than there are.
var _hidden := {}
var _starts := PackedFloat32Array([0.0])
## The rows of the room behind its front one, what is open in them.
var _between: Array[PackedByteArray] = []
## What is dug further behind the room, then before it, as far as ASIDE: per cell how far, plus one, 0 for none (TerrierSim.dug_aside); and their
## names, as [first column, columns, bottom level from _from.y, text].
var _aside: Array[PackedByteArray] = []
var _aside_names := []
## From the pointer to the foot of what it holds, or to the edge.
var _to_foot := Vector2.ZERO
## Where the way in held was last asked for.
var _entry_at := Vector3i.ZERO
## In pixels: how far its back is in from its sides, and its floor up.
var _inset := 0.0
var _lift := 0.0
var _large := 1.0
var _title := TITLE
var _head := TITLE + SAID + TIP
var _row := ROW
var _foot := 4.0 * ROW
## Stairs are shown, no room.
var _stairs := false
var _font := FONT_SIZE


func _init(sim: TerrierSim, panel_color: Color) -> void:
	_sim = sim
	visible = false
	var frame := HudStyle.panel(Vector2(5.0, 5.0))
	frame.bg_color = panel_color
	add_theme_stylebox_override("panel", frame)
	_face = Control.new()
	_face.gui_input.connect(_on_input)
	_face.mouse_exited.connect(func(): _point_at(""))
	_face.clip_contents = true
	_face.draw.connect(_draw_face)
	add_child(_face)


## Shows `room` (TerrierSim.check_room; empty: hides it) in `width` pixels; `open`: it can be shaped; `asked`: the access
## chosen; `stamp`: what the ground depends on.
func show_room(room: Dictionary, width: float, open: bool, asked: String, stamp: Variant) -> void:
	visible = not room.is_empty()
	if not visible:
		line = PackedVector2Array()
		_key = []
		_turns = -1
		_held = ""
		return
	_stairs = room.has("stairs")
	size = Vector2(width, floorf(width * ASPECT) + SAID + 1.0 + (1.0 if _stairs else 2.0) * ROW)
	_large = clampf(width / 420.0, 1.0, 1.25)
	_title = roundf(TITLE * _large)
	_head = _title + roundf((SAID + TIP) * _large)
	_row = roundf(ROW * _large)
	_foot = (3.0 if _stairs else 4.0) * _row
	_font = roundi(FONT_SIZE * _large)
	var key := [room.low, room.high, room.ok, room.as_is, room.access, room.foot, room.laid, room.verdict, room.entry, room.way, room.more, room.outlets, room.seen, room.get("start"), room.get("levels"), size, open, asked, _turns, _held, stamp]
	if key == _key:
		return
	_key = key
	_room = room
	_room.asked = asked
	_open = open
	_cut()
	_face.queue_redraw()


## A quarter turn to the right: what was at the right end is at the back.
func turn() -> void:
	_turns = (_look() + 1) % 4
	turned.emit()


## The way it looks, as a step.
func ahead() -> Vector3i:
	return _ahead


## The way it looks, in quarter turns from north: as chosen, else along the stairs, else along the longer side.
func _look() -> int:
	if _turns >= 0:
		return _turns
	if _room.access == "stairs":
		return 0 if _room.wall.x != 0 else 1
	return 0 if _room.high.x - _room.low.x >= _room.high.z - _room.low.z else 1


func _along(cell: Vector3i) -> int:
	return cell.x * _right.x + cell.z * _right.z


func _along_back(way: Vector3i) -> int:
	return way.x * _ahead.x + way.z * _ahead.z


## The room's first cell along the section, and how many it has.
func _span() -> Vector2i:
	var ends := [_along(_room.low), _along(_room.high)]
	return Vector2i(ends.min(), ends.max() - ends.min() + 1)


## Chooses the cells shown and reads them. While the mouse holds a part of the room, the ground stays where it is.
func _cut() -> void:
	var low: Vector3i = _room.low
	var high: Vector3i = _room.high
	if _held.is_empty():
		_ahead = [Vector3i(0, 0, -1), Vector3i(1, 0, 0), Vector3i(0, 0, 1), Vector3i(-1, 0, 0)][_look()]
		_right = Vector3i(-_ahead.z, 0, _ahead.x)
		var span := _span()
		var ends := [span.x, span.x + span.y - 1]
		for way: Dictionary in _room.more:  # stairs lead away from it
			ends.append_array([_along(way.way[0]), _along(way.way[-1])])
		span = Vector2i(ends.min(), ends.max() - ends.min() + 1)
		var inner := size - Vector2(4.0 + NUMBERS + PAD, 4.0 + _head + _foot)
		var bottom := maxi(low.y - UNDER, 0)
		# Up to the open air over it.
		var top: int = high.y + _room.over + OVER
		for way: Dictionary in _ways_out():
			top = maxi(top, way.blocks[-1].y + 1)
		var most := minf(CELL_MAX, inner.x / (span.y + 2 * AROUND))
		_cell = floorf(minf(most, inner.y / (top - bottom + 1)))
		_from.y = bottom
		_hidden = {}
		if _cell < minf(most, SMALL * _large):
			var hidden := _bare(bottom, top)
			var bands := 0
			for level: int in hidden:
				bands += int(not hidden.has(level - 1))
			var larger := floorf(minf(most, inner.y / (top - bottom + 1 - hidden.size() + bands * BAND)))
			if larger > _cell * 1.15:
				_cell = larger
				_hidden = hidden
		_cell = maxf(_cell, minf(12.0, floorf(inner.x / (span.y + 2))))
		_size.x = ceili(inner.x / _cell)
		_first = span.x - (_size.x - span.y) / 2
		_set_starts(ceili(inner.y / _cell))
	elif _held in ["room", "ceiling", "arrival"] and not _hidden.is_empty():  # what it comes to is shown, over what is shown already
		var was := _hidden.size()
		for level in range(low.y - 1, high.y + 3):
			_hidden.erase(level)
		if _hidden.size() < was:
			_set_starts(ceili((size.y - 4.0 - _head - _foot) / _cell))
	var tall: int = high.y - low.y + 1
	_inset = _cell * minf(minf(1.5, 0.35 * _deep()), 0.11 * _span().y)
	_lift = _cell * minf(minf(1.3, 0.4 * _deep()), 0.42 * tall)
	# At its front.
	var plane := _floor_cell(0, 0) * (Vector3i.ONE - _right.abs())
	var one := plane + _right * _first
	var other := plane + _right * (_first + _size.x - 1)
	_from = Vector3i(mini(one.x, other.x), _from.y, mini(one.z, other.z))
	_cells = _sim.section(_from, _right.x != 0, _size)
	_between = []
	for row in range(1, _deep()):
		_between.append(_sim.section(_from + _ahead * row, _right.x != 0, _size))
	_behind = _between[-1] if not _between.is_empty() else _cells
	_look_aside()
	var half := Vector2(0.5, 0.5)
	line = PackedVector2Array([Vector2(one.x, one.z) + half, Vector2(other.x, other.z) + half])


## Finds what is dug before and behind the room, out of the ground shown: a room it is laid out beside was gone from here as soon as it was past it.
func _look_aside() -> void:
	_aside = []
	_aside_names = []
	if _stairs:
		return
	for way: Array in [[_ahead, _deep(), "behind"], [-_ahead, 1, "in front"]]:
		var cells := _sim.dug_aside(_from + way[0] * way[1], _right.x != 0, _size, way[0], ASIDE)
		var seen := {}
		_aside.append(cells)
		for i in cells.size():
			if seen.has(i) or not _is_aside(i % _size.x, i / _size.x, cells):
				continue
			var part: Array[Vector2i] = [Vector2i(i % _size.x, i / _size.x)]
			seen[i] = true
			var next := 0
			var near := ASIDE
			var part_shown := false  # it goes on in the ground shown
			var ends := Rect2i(part[0], Vector2i.ONE)
			while next < part.size():
				var at := part[next]
				next += 1
				near = mini(near, _far(at.x, at.y, cells) - 1)
				ends = ends.merge(Rect2i(at, Vector2i.ONE))
				for to: Vector2i in [at + Vector2i.RIGHT, at + Vector2i.LEFT, at + Vector2i.DOWN, at + Vector2i.UP]:
					part_shown = part_shown or _is_shown_open(to.x, to.y)
					var j := to.y * _size.x + to.x
					if to.x >= 0 and to.x < _size.x and not seen.has(j) and _is_aside(to.x, to.y, cells):
						seen[j] = true
						part.append(to)
			if part.size() >= NAMED and not part_shown:
				var far := "right" if near == 0 else "1 block" if near == 1 else "%d blocks" % near
				_aside_names.append([ends.position.x, ends.size.x, ends.position.y, "%s %s" % [far, way[2]]])


## `cells` of _aside in the cell `k` along and `up`.
func _far(k: int, up: int, cells: PackedByteArray) -> int:
	if k < 0 or k >= _size.x or up < 0 or up >= _size.y:
		return 0
	return cells[up * _size.x + (k if _right.x + _right.z > 0 else _size.x - 1 - k)]


## Whether the ground shown is dug in that cell, at the room's front or further back in it.
func _is_shown_open(k: int, up: int) -> bool:
	if k < 0 or k >= _size.x or up < 0 or up >= _size.y:
		return false
	for cells: PackedByteArray in [_cells] + _between:
		var what := _code(k, up, cells) & 15
		if what == 1 or what >= 9:
			return true
	return false


func _is_aside(k: int, up: int, cells: PackedByteArray) -> bool:
	return _far(k, up, cells) > 0 and not _is_shown_open(k, up)


## What is dug before and behind the room, dashed: it is not in the ground cut here.
func _draw_aside() -> void:
	var box := _box()
	for cells in _aside:
		for up in _size.y:
			if _hidden.has(_from.y + up):
				continue
			for k in _size.x:
				if not _is_aside(k, up, cells):
					continue
				var at := _at(k, up)
				var end := at + Vector2(_cell, _cell)
				var color := Color(PALE, 0.35 if box.has_point((at + end) / 2.0) else 1.0)  # faint across the room laid out
				for side: Array in [[k - 1, up, at, Vector2(at.x, end.y)], [k + 1, up, Vector2(end.x, at.y), end], [k, up + 1, at, Vector2(end.x, at.y)], [k, up - 1, Vector2(at.x, end.y), end]]:
					if not _is_aside(side[0], side[1], cells) and not _is_shown_open(side[0], side[1]):
						_face.draw_dashed_line(side[2], side[3], color, 1.5, maxf(_cell / 5.0, 2.0))
	var font := get_theme_font("font", "Label")
	var taken: Array[Rect2] = []
	for name: Array in _aside_names:
		if _hidden.has(_from.y + name[2]):
			continue
		var wide := font.get_string_size(name[3], HORIZONTAL_ALIGNMENT_LEFT, -1, _font + 1).x
		var middle := _at(name[0] + name[1] / 2.0, name[2])
		var at := Rect2(clampf(middle.x - wide / 2.0, NUMBERS + 4.0, maxf(_face.size.x - wide - 4.0, NUMBERS + 4.0)), middle.y + _cell + 3.0, wide, _font + 4.0)
		while taken.any(func(other: Rect2): return other.intersects(at)):
			at.position.y += _font + 5.0
		taken.append(at)
		_note(at.position + Vector2(0.0, _font), name[3], PALE)


## The levels from `bottom` to `top` that can be left out: well clear of the room, of the open air over it and of where its ways out end, with nothing
## dug over the room. A few at a time are not worth it.
func _bare(bottom: int, top: int) -> Dictionary:
	var low: Vector3i = _room.low
	var high: Vector3i = _room.high
	var keep := {}
	for level: int in range(bottom, high.y + 3) + range(high.y + _room.over - 1, top + 1):
		keep[level] = true
	for way: Dictionary in _ways_out():
		var last: int = way.blocks[-1].y if way.kind != "spiral" else _room.landings.back().y
		for level in range(last - 1, last + 2):
			keep[level] = true
	var from := high.y + 3
	if top <= from:
		return {}
	var wide: Vector3i = high - low
	var along := wide.x + 1 if _right.x != 0 else wide.z + 1
	for row in _deep():
		var start := Vector3i(low.x, from, low.z) + _ahead.abs() * row
		var cells := _sim.section(start, _right.x != 0, Vector2i(along, top - from + 1))
		for i in cells.size():
			var what := cells[i] & 15
			var at := start + _right.abs() * (i % along)
			if (what == 1 or what >= 6) and not (_room.access == "spiral" and at.x - _room.foot.x in [0, 1] and at.z - _room.foot.z in [0, 1]):
				for level in range(from + i / along - 1, from + i / along + 2):
					keep[level] = true
	var bare := {}
	var run: Array[int] = []
	for level in range(from, top + 2):
		if not keep.has(level) and level <= top:
			run.append(level)
			continue
		if run.size() >= LEFT_OUT:
			for one in run:
				bare[one] = true
		run.clear()
	return bare


## Sets where the levels start, enough of them to fill `rows` cells upwards.
func _set_starts(rows: int) -> void:
	_starts = PackedFloat32Array([0.0])
	var level := _from.y
	while _starts[-1] < rows or _hidden.has(level):
		if not _hidden.has(level):
			_starts.append(_starts[-1] + 1.0)
			level += 1
			continue
		var many := 1
		while _hidden.has(level + many):
			many += 1
		var from := _starts[-1]
		for i in many:
			_starts.append(from + BAND * (i + 1) / many)
		level += many
	_size.y = _starts.size() - 1


## In pixels, the bottom of the level `level` before the room.
func _line_of(level: float) -> float:
	var up := level - _from.y
	var last := _starts.size() - 1
	var start := up
	if up > last:
		start = _starts[last] + up - last
	elif up > 0.0:
		var i := mini(floori(up), last - 1)
		start = lerpf(_starts[i], _starts[i + 1], up - i)
	return _face.size.y - _foot - start * _cell


## The level whose bottom is at `y` before the room, as a number with its part.
func _level_of(y: float) -> float:
	var start := (_face.size.y - _foot - y) / _cell
	var last := _starts.size() - 1
	if start <= 0.0:
		return _from.y + start
	if start >= _starts[last]:
		return _from.y + last + start - _starts[last]
	var i := _starts.bsearch(start, false) - 1
	return _from.y + i + (start - _starts[i]) / (_starts[i + 1] - _starts[i])


## What the section has in the cell `k` along and `up` over the first (TerrierSim.section).
func _code(k: int, up: int, cells := _cells) -> int:
	if up >= _size.y:
		return 0
	var code := cells[up * _size.x + (k if _right.x + _right.z > 0 else _size.x - 1 - k)]
	if (code & 15) in [10, 11] and _right.x + _right.z < 0:
		code ^= 1
	return code


## The top left corner, in pixels, of the cell `k` along and `up` over the first.
func _at(k: float, up: float) -> Vector2:
	return Vector2(NUMBERS + k * _cell, _line_of(_from.y + up + 1.0))


## How many cells the room has from its front to its back.
func _deep() -> int:
	var by: Vector3i = (_room.high - _room.low) * _ahead.abs()
	return by.x + by.z + 1


## The cell on the floor's level `along` the section, `row` cells behind the room's front one.
func _floor_cell(along: int, row: int) -> Vector3i:
	var front: Vector3i = _room.low if _ahead.x + _ahead.z > 0 else _room.high
	var at := _right * along + front * _ahead.abs() + _ahead * row
	return Vector3i(at.x, _room.low.y, at.z)


## How deep the middle of `cell` is seen: 0 at the room's front, 1 at its back, further in the walls.
func _depth(cell: Vector3i) -> float:
	var by := (cell - _floor_cell(0, 0)) * _ahead
	var row := by.x + by.z
	if row < 0:
		return maxf(BEFORE + (row + 1) * 0.12, -0.8)
	if row >= _deep():
		return minf(1.0 + (row - _deep()) * 0.15, 1.8)
	return (row + 0.5) / _deep()


## In pixels, `along` the section (in cells, from the world's side) at that depth: its back is in from both ends.
func _x(along: float, depth: float) -> float:
	var span := _span()
	var out := 1.0 - 2.0 * clampf((along - span.x) / span.y, 0.0, 1.0)
	return NUMBERS + (along - _first) * _cell + out * _inset * depth


## In pixels, the bottom of the level `level` at that depth: the floor rises to the back, the ceiling and all over it does not.
func _y(level: float, depth: float) -> float:
	var under := clampf((_room.high.y + 1 - level) / float(_room.high.y - _room.low.y + 1), 0.0, 1.0)
	return _line_of(level) - _lift * under * minf(depth, 1.0)


## The level whose bottom is at `y` at that depth, as a number with its part.
func _level_at(y: float, depth: float) -> float:
	var ceiling: int = _room.high.y + 1
	var under := y - _y(ceiling, 0.0)
	if under <= 0.0:
		return _level_of(y)
	return ceiling - under / (_y(_room.low.y, depth) - _y(ceiling, 0.0)) * (ceiling - _room.low.y)


## The cell `block` as it is seen, in pixels; `whole`: as wide as the next one starts, else narrower in the back and wider before.
func _spot(block: Vector3i, whole := false) -> Rect2:
	var depth := _depth(block)
	var left := _x(_along(block), depth)
	var right := _x(_along(block) + 1, depth)
	if not whole:
		var by := (right - left) * 0.09 * clampf(depth, -1.0, 1.5)
		left += by
		right -= by
	var top := _y(block.y + 1, depth)
	return Rect2(left, top, right - left, _y(block.y, depth) - top)


## Where the foot of a way out in `cell` is seen, in pixels.
func foot_point(cell: Vector3i) -> Vector2:
	var at := _spot(cell)
	return Vector2(at.get_center().x, at.end.y)


## The cell on the floor's level under `at`, along it and in rows from its front, both free to be out of the room; the depth there.
func _on_floor(at: Vector2) -> Dictionary:
	var span := _span()
	var depth := (_y(_room.low.y, 0.0) - at.y) / _lift
	var inset := _inset * clampf(depth, BEFORE, 1.0)
	var from := _x(span.x, 0.0) + inset
	var wide := span.y * _cell - 2.0 * inset
	var along := span.x + (at.x - from) / wide * span.y
	if at.x < from:
		along = span.x + (at.x - from) / _cell
	elif at.x > from + wide:
		along = span.x + span.y + (at.x - from - wide) / _cell
	return {"along": floori(along), "row": clampi(floori(depth * _deep()), 0, _deep() - 1), "depth": depth}


## The cell of the wall a foot at `at` is put in: past the room's ends the one there, across from it; else the one at the back, or, on the near part of
## the floor or before it, the front one.
func _wall_cell(at: Vector2) -> Vector3i:
	var span := _span()
	var on := _on_floor(at)
	if on.along < span.x or on.along >= span.x + span.y:
		return _floor_cell(clampi(on.along, span.x - 1, span.x + span.y), on.row)
	return _floor_cell(on.along, -1 if on.depth < NEAR else _deep())


## All its ways out, the furthest first: their part's name, foot, blocks, kind ("ladder", "stairs", else a passage), the way their flights rise,
## whether they stand in the room, on the rock left there (its own stairs), and the landing at their top, their door, unless it is a flight too.
func _ways_out() -> Array:
	var ways := []
	if not _room.entry.is_empty():
		ways.append({"part": "entry", "blocks": _room.entry, "kind": _room.entry_kind, "rise": _room.entry_rise, "inside": false})
	if not _room.way.is_empty():
		ways.append({"part": "access", "blocks": _room.way, "kind": _room.access, "rise": _room.wall, "inside": _room.access == "stairs",
			"door": _room.way[-1] if _room.access == "stairs" and _room.rises.size() < _room.way.size() else null})
	for i: int in _room.more.size():
		var way: Dictionary = _room.more[i]
		ways.append({"part": "way:%d" % i, "blocks": way.way, "kind": "ladder" if way.rises.is_empty() else "stairs", "rise": way.wall, "inside": false})
	for way: Dictionary in ways:
		way.foot = _room.foot if way.part == "access" else way.blocks[0]
		way.depth = _depth(way.foot)
	ways.sort_custom(func(a, b): return a.depth > b.depth)
	return ways


## Which wall `cell` is in, as it is seen.
func _wall_name(cell: Vector3i) -> String:
	var span := _span()
	if _along(cell) < span.x:
		return "left wall"
	if _along(cell) >= span.x + span.y:
		return "right wall"
	return "front wall" if _depth(cell) < 0.0 else "back wall"


## The room's rectangle at its front, in pixels.
func _box() -> Rect2:
	var span := _span()
	var tall: int = _room.high.y - _room.low.y + 1
	return Rect2(_at(span.x - _first, _room.high.y - _from.y), Vector2(span.y, tall) * _cell)


func _buttons() -> Dictionary:
	var see := _face.size.y - _foot + 4.0
	var y := see + _row
	var tall := _row - 5.0
	var third := floorf((_face.size.x - 16.0) / 3.0)
	var from := roundf(58.0 * _large)  # after the row's name
	var wide := floorf((_face.size.x - from - 12.0) / 3.0)
	var half := floorf((_face.size.x - from - 8.0) / 2.0)
	var going: bool = _room.ordered >= 0
	if _stairs:
		var row := y + _row
		return {
			"see": Rect2(12.0 + 2.0 * third, see, third, tall),
			"turn": Rect2(_face.size.x - roundf(104.0 * _large), 1.0, roundf(102.0 * _large), _title - 2.0),
			"up": Rect2(4.0, y, third, tall),
			"down": Rect2(8.0 + third, y, third, tall),
			"swing": Rect2(12.0 + 2.0 * third, y, third, tall),
			"order": Rect2(4.0, row, third if going else third * 2.0 + 4.0, tall),
			"drop": Rect2((8.0 + third) if going else (12.0 + 2.0 * third), row, third, tall),
			"cancel": Rect2(12.0 + 2.0 * third, row, third if going else 0.0, tall),
		}
	return {
		"see": Rect2(from + 2.0 * wide + 8.0, see, wide, tall),
		"turn": Rect2(_face.size.x - roundf(74.0 * _large), 1.0, roundf(72.0 * _large), _title - 2.0),
		"ladder": Rect2(from, y, wide, tall),
		"stairs": Rect2(from + wide + 4.0, y, wide, tall),
		"spiral": Rect2(from + 2.0 * wide + 8.0, y, wide, tall),
		"add_ladder": Rect2(from, y + _row, 0.0 if _room.well else half, tall),
		"add_stairs": Rect2(from + half + 4.0, y + _row, 0.0 if _room.well else half, tall),
		"order": Rect2(4.0, y + 2.0 * _row, third if going else third * 2.0 + 4.0, tall),
		"drop": Rect2((8.0 + third) if going else (12.0 + 2.0 * third), y + 2.0 * _row, third, tall),
		"cancel": Rect2(12.0 + 2.0 * third, y + 2.0 * _row, third if going else 0.0, tall),
	}


## The part of the room, or the button, under `at`.
func _part(at: Vector2) -> String:
	if not _open:
		return ""
	var buttons := _buttons()
	for name: String in buttons:
		if buttons[name].has_point(at):
			return name
	if at.y > _face.size.y - _foot or at.y < _head:
		return ""
	var box := _box()
	if _stairs:
		if at.x > box.position.x - 2.0 * REACH and at.x < box.end.x + 2.0 * REACH and absf(at.y - _arrival_line()) < REACH + 2.0:
			return "arrival"
		return "room" if box.has_point(at) else ""
	for side: String in ["left", "right"]:
		if _side_grip(side).grow(5.0).has_point(at):
			return side
	if _entry_cross().grow(1.0).has_point(at) and not _room.entry.is_empty():
		return "unlead"
	for i in range(_room.more.size() - 1, -2, -1):
		var top := _top_of(i)
		if top.size.x <= 0.0:
			continue
		if i >= 0 and _cross_of(i).grow(1.0).has_point(at):
			return "del:%d" % i
		if at.x > top.position.x and at.x < top.end.x and absf(at.y - top.position.y) < REACH:
			return "top:%d" % i
	if at.x > box.position.x - REACH and at.x < box.end.x + REACH and absf(at.y - box.position.y) < REACH:
		return "ceiling"
	var ways := _ways_out()
	ways.reverse()
	for way: Dictionary in ways:
		if way.kind == "spiral":
			if _shaft().has_point(at) and not _room.well:
				return "access"
			continue
		for block: Vector3i in way.blocks:
			if not _hidden.has(block.y) and _spot(block).grow(1.0).has_point(at):
				return "access" if way.part == "entry" and _room.goes_on else way.part  # one staircase: it is moved whole
	if at.y > box.position.y and at.y < box.end.y:
		if absf(at.x - box.position.x) < REACH:
			return "left"
		if absf(at.x - box.end.x) < REACH:
			return "right"
	return "room" if box.has_point(at) and not _room.dug else ""


## Stairs: where the end they go to is pulled, in pixels: over their top, or under their foot.
func _arrival_line() -> float:
	var box := _box()
	return box.position.y if _room.levels > 0 else box.end.y


## The highest block of the way out `index`, -1 for the room's own, in pixels; nothing for one whose height is the room's.
func _top_of(index: int) -> Rect2:
	if index < 0:
		if _room.access == "spiral" and not _room.well and not _room.landings.is_empty():
			return Rect2(_shaft().position, Vector2(_shaft().size.x, _cell))
		if _room.access != "ladder" or _room.way.is_empty():
			return Rect2()
	return _spot(_room.way[-1] if index < 0 else _room.more[index].way[-1])


## The spiral's post: along the section, in cells, and how deep.
func _post() -> Vector2:
	var other: Vector3i = _room.foot + Vector3i(1, 0, 1)
	return Vector2((_along(_room.foot) + _along(other) + 1) / 2.0, (_depth(_room.foot) + _depth(other)) / 2.0)


## The spiral's shaft, in pixels, from the floor to its last landing.
func _shaft() -> Rect2:
	var post := _post()
	var depth := post.y
	var middle := post.x
	var wide := (_x(middle + 1.0, depth) - _x(middle - 1.0, depth)) * (1.0 - 0.1 * depth)
	var top := _y(_room.landings.back().y + 1, depth)
	return Rect2(_x(middle, depth) - wide / 2.0, top, wide, _y(_room.foot.y, depth) - top)


## What the room's end "left" or "right" is pulled by: on its edge, or past the ways out in that wall.
func _side_grip(side: String) -> Rect2:
	var box := _box()
	var long := clampf(_cell * 1.2, 14.0, 34.0)
	var x := box.position.x if side == "left" else box.end.x
	for way: Dictionary in _ways_out():
		if _wall_name(way.foot).begins_with(side):
			var at := _spot(way.foot)
			x = minf(x, at.position.x - 8.0) if side == "left" else maxf(x, at.end.x + 8.0)
	return Rect2(x - 4.0, box.get_center().y - long / 2.0, 8.0, long)


## The cross that takes the way out `index` off, over its top, so clear of the next one.
func _cross_of(index: int) -> Rect2:
	var top := _top_of(index)
	var side := clampf(floorf(_cell * 0.7), 12.0, 18.0)
	return Rect2(Vector2(roundf(top.get_center().x - side / 2.0), top.position.y - side - 8.0), Vector2(side, side))


## The cross that takes its way in off, over the top of it; nothing without one.
func _entry_cross() -> Rect2:
	if _room.entry.is_empty():
		return Rect2()
	var top := _spot(_room.entry[-1])
	var side := clampf(floorf(_cell * 0.7), 12.0, 18.0)
	return Rect2(Vector2(roundf(top.get_center().x - side / 2.0), maxf(top.position.y - side - 8.0, _head + 2.0)), Vector2(side, side))


## The cell under `at`, along and up from the world's floor.
func _cell_at(at: Vector2) -> Vector2i:
	return Vector2i(floori((at.x - NUMBERS) / _cell) + _first, floori(_level_of(at.y)))


func _point_at(part: String) -> void:
	if part == _over:
		return
	_over = part
	_face.mouse_default_cursor_shape = {"ceiling": CURSOR_VSIZE, "arrival": CURSOR_VSIZE, "left": CURSOR_HSIZE, "right": CURSOR_HSIZE,
		"access": CURSOR_DRAG, "entry": CURSOR_DRAG, "room": CURSOR_MOVE, "top": CURSOR_VSIZE, "way": CURSOR_DRAG, "add_ladder": CURSOR_DRAG, "add_stairs": CURSOR_DRAG, "": CURSOR_ARROW}.get(part.get_slice(":", 0), CURSOR_POINTING_HAND)
	_face.queue_redraw()


func _on_input(event: InputEvent) -> void:
	if event is InputEventMouseMotion:
		if _held.is_empty():
			_point_at(_part(event.position))
		else:
			_pull(event.position)
	elif event is InputEventMouseButton and _open:
		match event.button_index:
			MOUSE_BUTTON_LEFT when event.pressed:
				var part := _part(event.position)
				match part:
					"turn": turn()
					"see": way_seen.emit()
					"up": stepped.emit(1)
					"down": stepped.emit(-1)
					"swing": swung.emit()
					"ladder": access_chosen.emit("")
					"order":
						if _room.ok and not _room.as_is:
							ordered.emit()
						elif _room.tall > 0:
							fitted.emit()
					"drop": dropped.emit()
					"unlead": entry_dropped.emit()
					_ when part.begins_with("del:"): way_dropped.emit(int(part.get_slice(":", 1)))
					"cancel": called_off.emit()
					"stairs", "spiral": access_chosen.emit(part)
					_:
						_held = part
						_taken = _cell_at(event.position)
						_taken_low = _room.start if _stairs else _room.low
						_to_foot = Vector2.ZERO
						_entry_at = Vector3i.ZERO
						if part in ["left", "right"]:  # its grip may stand off its edge
							_to_foot.x = (_box().position.x if part == "left" else _box().end.x) - event.position.x
						for way: Dictionary in _ways_out():
							if way.part == part:
								_to_foot = foot_point(way.foot) - event.position
			MOUSE_BUTTON_LEFT when not _held.is_empty():
				var held := _held
				_held = ""
				if held.begins_with("add_"):  # clicked: where it can be
					way_added.emit(held == "add_stairs", Vector3i.DOWN)
				elif held.begins_with("way:") and not Rect2(Vector2.ZERO, _face.size).has_point(event.position):
					way_dropped.emit(int(held.get_slice(":", 1)))
				_key = []
				turned.emit()
			MOUSE_BUTTON_RIGHT when event.pressed:
				var part := _part(event.position)
				if part.get_slice(":", 0) in ["way", "top"] and part != "top:-1":
					way_dropped.emit(int(part.get_slice(":", 1)))
				elif part == "entry":
					entry_dropped.emit()
				else:
					dropped.emit()
			MOUSE_BUTTON_WHEEL_UP, MOUSE_BUTTON_WHEEL_DOWN when event.pressed and _stairs:
				stepped.emit(1 if event.button_index == MOUSE_BUTTON_WHEEL_UP else -1)
			MOUSE_BUTTON_WHEEL_UP when event.pressed:
				pulled.emit(_room.low, _room.high + Vector3i.UP)
			MOUSE_BUTTON_WHEEL_DOWN when event.pressed:
				pulled.emit(_room.low, _room.high + Vector3i.DOWN)
	_face.accept_event()


## The part held follows the pointer, from cell to cell.
func _pull(to: Vector2) -> void:
	var low: Vector3i = _room.low
	var high: Vector3i = _room.high
	var span := _span()
	var along := (to.x - NUMBERS) / _cell + _first
	if _held == "room":
		var by := _cell_at(to) - _taken
		moved.emit(_taken_low + _right * by.x + Vector3i.UP * by.y)
		return
	if _held == "arrival":
		# Its top level is a whole one over the line of its floor.
		var level := roundi(_level_of(to.y)) - (1 if _room.levels > 0 else 0)
		if level != _room.start.y and level != _room.start.y + _room.levels:
			arrived.emit(level)
		return
	var index := int(_held.get_slice(":", 1))
	if _held.begins_with("add_"):
		if to.y < _head or to.y > _face.size.y - _foot:
			return
		var count: int = _room.more.size()
		var stairs := _held == "add_stairs"
		way_added.emit(stairs, _wall_cell(to))
		_held = "way:%d" % count if _room.more.size() > count else ""
		return
	if _held.begins_with("way:"):
		if index < _room.more.size():
			way_put.emit(index, _wall_cell(to + _to_foot))
		return
	if _held.begins_with("top:"):
		var last: Vector3i = _room.landings.back() if _room.access == "spiral" and index < 0 else _room.way[-1] if index < 0 else _room.more[index].way[-1]
		var top := roundi(_level_at(to.y, _depth(last))) - 1
		if _hidden.has(top):  # over the band at once, or back under it
			var under := top
			var over := top
			while _hidden.has(under):
				under -= 1
			while _hidden.has(over):
				over += 1
			top = over if over - top <= top - under else under
		raised.emit(index, top)
		return
	if _held == "entry":
		_entry_at = _wall_cell(to + _to_foot)
		entry_put.emit(_entry_at)
		return
	if _held == "access":
		if _room.access == "spiral":
			var on := _on_floor(to + _to_foot)
			access_put.emit(_floor_cell(clampi(on.along, span.x, span.x + span.y - 1), on.row))
		else:
			access_put.emit(_wall_cell(to + _to_foot))
		return
	if _held == "ceiling":
		high.y = roundi(_level_of(to.y)) - 1
	else:
		var from := span.x
		var last := span.x + span.y - 1
		if _held == "left":
			from = mini(roundi(along + _to_foot.x / _cell), last)
		else:
			last = maxi(roundi(along + _to_foot.x / _cell) - 1, from)
		var ends := [from, last] if _right.x + _right.z > 0 else [-last, -from]
		var most := _sim.world_size()
		if _right.x != 0:
			low.x = maxi(ends[0], 0)
			high.x = mini(ends[1], most.x - 1)
		else:
			low.z = maxi(ends[0], 0)
			high.z = mini(ends[1], most.z - 1)
	if low != _room.low or high != _room.high:
		pulled.emit(low, high)


func _draw_face() -> void:
	if _room.is_empty() or _cells.is_empty():
		return
	var square := Vector2(_cell, _cell)
	for up in _size.y:
		if _hidden.has(_from.y + up):
			continue
		for k in _size.x:
			var code := _code(k, up)
			var what := code & 15
			var at := _at(k, up)
			var ground := what >= 3 and what <= 5
			if what == 0:  # what stands behind, in the haze
				var far := _code(k, up, _behind) & 15
				if far >= 3 and far <= 8:
					var low_by := 0.0 if far <= 5 else _cell / 2.0
					_face.draw_rect(Rect2(at, square), SKY)
					_face.draw_rect(Rect2(at + Vector2(0.0, low_by), Vector2(_cell, _cell - low_by)), GROUND[(far - 3) % 3].lerp(SKY, 0.6))
					if code & 16:
						_face.draw_rect(Rect2(at, square), ORDER)
					continue
			var color: Color = SKY if what == 0 else CAVE if what == 1 else NOTHING
			if ground:
				color = GROUND[what - 3]
			elif what > 5:
				color = CAVE if up + 1 < _size.y and _code(k, up + 1) != 0 else SKY
			_face.draw_rect(Rect2(at, square), color)
			if ground:  # dug behind it, over the room or beside it
				for cells in _between:
					var there := _code(k, up, cells) & 15
					if there == 1 or there >= 9:
						color = color.lerp(CAVE, 0.45)
						_face.draw_rect(Rect2(at, square), color)
						break
				if _aside.any(func(cells): return _is_aside(k, up, cells)):
					color = color.lerp(CAVE, 0.3)
					_face.draw_rect(Rect2(at, square), color)
			if ground and _cell >= 8.0:
				_face.draw_rect(Rect2(at + Vector2(0.0, _cell - 1.0), Vector2(_cell, 1.0)), color.darkened(0.12))
				_face.draw_rect(Rect2(at + Vector2(_cell - 1.0, 0.0), Vector2(1.0, _cell)), color.darkened(0.12))
			if what >= 6 and what <= 8:  # a ramp from its end: half a block
				_face.draw_rect(Rect2(at + Vector2(0.0, _cell / 2.0), Vector2(_cell, _cell / 2.0)), GROUND[what - 6])
			if what == 9:
				_draw_ladder(Rect2(at, square))
			if what >= 10:
				_draw_flight(Rect2(at, square), what == 10, GROUND[2])
			if code & 16:
				_face.draw_rect(Rect2(at, square), ORDER)
	_draw_bands()
	_draw_room()
	_draw_aside()
	_face.draw_rect(Rect2(0.0, 0.0, _face.size.x, _head), NOTHING)
	_face.draw_rect(Rect2(0.0, _title, NUMBERS - 1.0, _face.size.y), NOTHING)
	_face.draw_rect(Rect2(0.0, _face.size.y - _foot, _face.size.x, _foot), NOTHING)
	var font := get_theme_font("font", "Label")
	var every := 1 if _cell >= 16.0 else 2 if _cell >= 9.0 else 5
	for up in _size.y:
		var y := _at(0.0, up).y
		if (_from.y + up - _sim.level_zero()) % every == 0 and not _hidden.has(_from.y + up) and y > _head - 2.0:
			_face.draw_string(font, Vector2(0.0, y + _cell / 2.0 + 4.0), _sim.level_name(_from.y + up),
				HORIZONTAL_ALIGNMENT_RIGHT, NUMBERS - 6.0, 11, NUMBER)
	var sides := {Vector3i(0, 0, -1): "north", Vector3i(1, 0, 0): "east", Vector3i(0, 0, 1): "south", Vector3i(-1, 0, 0): "west"}
	var seen: String = "Seen from the side, looking %s" % sides[_ahead]
	if font.get_string_size(seen, HORIZONTAL_ALIGNMENT_LEFT, -1, _font).x > _buttons().turn.position.x - 12.0:  # a small window
		seen = "Looking %s" % sides[_ahead]
	_face.draw_string(font, Vector2(6.0, _title - 6.0), seen,
		HORIZONTAL_ALIGNMENT_LEFT, -1, _font, PALE)
	_note(Vector2(NUMBERS + 6.0, _head + _font + 4.0), sides[-_right].left(1).to_upper(), PALE)
	_note(Vector2(_face.size.x - _font - 6.0, _head + _font + 4.0), sides[_right].left(1).to_upper(), PALE)
	var tone: Color = TONES[_room.tone]
	_face.draw_circle(Vector2(12.0, _title + _font * 0.9), 5.0, tone)
	_face.draw_multiline_string(font, Vector2(24.0, _title + _font * 1.3), _room.verdict, HORIZONTAL_ALIGNMENT_LEFT,
		_face.size.x - 30.0, _font, 2, tone.lightened(0.3))
	if _open:
		_face.draw_string(font, Vector2(6.0, _head - 6.0), _tip(), HORIZONTAL_ALIGNMENT_LEFT, _face.size.x - 10.0, _font - 1, NOTE if not _over.is_empty() else NUMBER)
	if _open:
		_draw_out()
	if _open and _stairs:
		_draw_stairs_buttons()
	elif _open:
		var tall: bool = _room.high.y - _room.low.y + 1 > 2
		_draw_button("turn", "Turn  R", false)
		_draw_button("ladder", "Ladder" if tall else "Automatic", _room.asked == "")
		_draw_button("stairs", "Stairs", _room.asked == "stairs")
		_draw_button("spiral", "Spiral", _room.asked == "spiral")
		var can: bool = _room.ok and not _room.as_is
		var going: bool = _room.ordered >= 0
		var does := order_text(_room)
		_face.draw_string(font, Vector2(6.0, _buttons().ladder.get_center().y + 4.5), "Access", HORIZONTAL_ALIGNMENT_LEFT, -1, _font - 1, NUMBER)
		if not _room.well:
			_face.draw_string(font, Vector2(6.0, _buttons().add_ladder.get_center().y + 4.5), "Add", HORIZONTAL_ALIGNMENT_LEFT, -1, _font - 1, NUMBER)
			_draw_button("add_ladder", "+ Ladder", _held == "add_ladder")
			_draw_button("add_stairs", "+ Stairs", _held == "add_stairs")
		_draw_button("order", does, false, TONES.good if can else TONES.wait if _room.tall > 0 else Color(PALE, 0.25))
		# Nothing of it is lost when it is there already.
		_draw_button("drop", "Close" if going or _room.as_is else "Drop it", false, Color(PALE, 0.6) if going or _room.as_is else TONES.bad)
		if going:
			_draw_button("cancel", "Cancel it", false, TONES.bad)


## What ordering `room` (TerrierSim.check_room, or check_stairs) does, on its button here and on its card in the planning view (room_card.gd).
static func order_text(room: Dictionary) -> String:
	if room.has("stairs"):
		if room.ok and not room.as_is:
			return "Change them" if room.ordered >= 0 else "Dig them" if room.laid.is_empty() else "Build them"
		if room.as_is:
			return "Nothing to change"
		return "Go %s %d" % ["up" if room.levels > 0 else "down", room.tall] if room.tall > 0 else "Not possible here"
	if room.ok and not room.as_is:
		if room.mends:
			return "Plan it again" if room.entry.is_empty() else "Give it a way in"
		return "Change it" if room.ordered >= 0 or room.get("dug", false) else "Dig it"
	if room.as_is:
		return "Nothing to change"
	if room.tall > 0:
		var lower := "Go down %d level%s" % [room.down, "" if room.down == 1 else "s"]
		var high := "%d high" % room.tall
		return "Make it %s" % high if room.down == 0 else lower if room.tall == room.high.y - room.low.y + 1 else "%s, %s" % [lower, high]
	return "It needs a way in" if room.get("no_entry", false) else "Not possible here"


## Where it comes out, and the button that goes and sees.
func _draw_out() -> void:
	var font := get_theme_font("font", "Label")
	var outlets: Array = _room.outlets
	var see: Rect2 = _buttons().see
	var y := see.get_center().y + 4.5
	var from := roundf(58.0 * _large)
	_face.draw_string(font, Vector2(6.0, y), "Out", HORIZONTAL_ALIGNMENT_LEFT, -1, _font - 1, NUMBER)
	var text := ""
	var color := PALE
	if not outlets.is_empty():
		var index := clampi(_room.seen, 0, outlets.size() - 1)
		var one: Dictionary = outlets[index]
		text = one.place
		if outlets.size() > 1:
			text = "%d of %d: %s" % [index + 1, outlets.size(), text]
		color = NOTE if one.leads else TONES.wait
	elif _room.ok and _room.tone == "wait" and not _stairs:
		text = "none yet"
	elif _room.ok or _room.as_is:
		text = "it opens on what is dug already"
	_face.draw_string(font, Vector2(from, y), text, HORIZONTAL_ALIGNMENT_LEFT, see.position.x - from - 4.0, _font - 1, color)
	var last: bool = _room.seen + 1 >= outlets.size()
	_draw_button("see", "See it  O" if _room.seen < 0 else "Back  O" if last else "Next  O", _room.seen >= 0, Color.TRANSPARENT if _room.seen >= 0 or not outlets.is_empty() else Color(PALE, 0.2))


func _draw_stairs_buttons() -> void:
	var can: bool = _room.ok and not _room.as_is
	var going: bool = _room.ordered >= 0
	_draw_button("turn", "Other side", false)
	_draw_button("up", "Up  PgUp", false)
	_draw_button("down", "Down  PgDn", false)
	_draw_button("swing", "Turn  R", false)
	_draw_button("order", order_text(_room), false, TONES.good if can else TONES.wait if _room.tall > 0 else Color(PALE, 0.25))
	_draw_button("drop", "Close" if _room.as_is else "Drop them", false, Color(PALE, 0.6) if _room.as_is else TONES.bad)
	if going:
		_draw_button("cancel", "Cancel them", false, TONES.bad)


## The bands of levels left out: the lowest and how many, from the ground up.
func _bands() -> Array[Vector2i]:
	var bands: Array[Vector2i] = []
	for level in range(_from.y, _from.y + _size.y):
		if _hidden.has(level):
			if _hidden.has(level - 1):
				bands[-1].y += 1
			else:
				bands.append(Vector2i(level, 1))
	return bands


## Each band as a tear across the ground, with how many levels it stands for.
func _draw_bands() -> void:
	for band in _bands():
		var low := _line_of(band.x)
		var high := _line_of(band.x + band.y)
		var tear := PackedVector2Array()
		var teeth := maxf(3.0, _cell * 0.16)
		var x := NUMBERS - 1.0
		var up := false
		while x < _face.size.x + teeth:
			tear.append(Vector2(x, high + (teeth if up else 0.0)))
			x += teeth * 2.0
			up = not up
		var under := PackedVector2Array()
		for at in tear:
			under.append(Vector2(at.x, at.y + low - high - teeth))
		var whole := tear.duplicate()
		for i in range(under.size() - 1, -1, -1):
			whole.append(under[i])
		_face.draw_colored_polygon(whole, NOTHING)
		_face.draw_polyline(tear, NUMBER, 1.5)
		_face.draw_polyline(under, NUMBER, 1.5)
		_note(Vector2(NUMBERS + 8.0, (low + high) / 2.0 + _font * 0.4), "%d levels of ground" % band.y, NUMBER.lightened(0.3))


## What the mouse does where it is.
func _tip() -> String:
	var part := _held if not _held.is_empty() else _over
	var index := int(part.get_slice(":", 1))
	match part.get_slice(":", 0):
		"left", "right": return "Pull: longer or shorter"
		"ceiling": return "Pull, or turn the wheel: higher or lower"
		"room": return "Drag: move the %s, up and down too" % ("stairs" if _stairs else "room")
		"arrival": return "Pull: up or down, as far as they should go"
		"up": return "One level further up"
		"down": return "One level further down"
		"swing": return "The next place there is for them round their start"
		"entry" when _room.entry.is_empty(): return "No way in found there"
		"entry" when _held == "entry" and _entry_at != Vector3i.ZERO and _entry_at * Vector3i(1, 0, 1) != _room.entry[0] * Vector3i(1, 0, 1):
			return "The nearest place where %s out" % {"stairs": "stairs come", "ladder": "a ladder comes"}.get(_room.entry_kind, "a gallery comes")
		"entry": return "Its way in, %s: drag its foot to another place" % _wall_name(_room.entry[0])
		"access":
			if _room.access == "spiral":
				return "Its spiral: drag it over the floor"
			return "Its %s, %s: drag it to another place" % [_room.access, _wall_name(_room.foot)]
		"way" when index < _room.more.size():
			var way: Dictionary = _room.more[index]
			return "%s, %s: drag it; right click: take it off" % ["Ladder" if way.rises.is_empty() else "Stairs", _wall_name(way.foot)]
		"top": return "Pull: as high as it should go"
		"del": return "Take it off"
		"unlead": return "Take this way in off, to put another"
		"add_ladder", "add_stairs": return "Drag it to a wall, or click: the first place there is"
		"turn": return "Look from the next side"
		"see" when _room.outlets.is_empty() and _room.seen < 0: return "Nothing is dug to get out of it"
		"see" when _room.seen + 1 < _room.outlets.size(): return "The view goes to where it comes out"
		"see": return "The view goes back to %s" % ("their start" if _stairs else "the room")
	if _stairs:
		return "Pull their end up or down, or drag them"
	return "Drag the room, its edges or its ways out" if not _room.dug else "Pull its edges, drag its ways out"


## `tint`: the colour of one that does something; of the others, as clear as can be, the choice made is orange.
func _draw_button(name: String, text: String, on: bool, tint := Color.TRANSPARENT) -> void:
	var font := get_theme_font("font", "Label")
	var at: Rect2 = _buttons()[name]
	_face.draw_rect(at, Color(ROOM, 0.32) if on else Color(PALE, 0.16 if _over == name else 0.07))
	if tint.a > 0.5:
		_face.draw_rect(at, Color(tint, 0.45 if _over == name else 0.25))
	_face.draw_rect(at, ROOM if on else tint if tint.a > 0.0 else Color(PALE, 0.35), false, 1.0)
	_face.draw_string(font, Vector2(at.position.x, at.get_center().y + 4.5), text,
		HORIZONTAL_ALIGNMENT_CENTER, at.size.x, _font - 1, PALE)


func _draw_ladder(at: Rect2, color := LADDER) -> void:
	var w := maxf(1.5, at.size.x * 0.13)
	for x: float in [0.18, 0.69]:
		_face.draw_rect(Rect2(at.position + Vector2(at.size.x * x, 0.0), Vector2(w, at.size.y)), color)
	for y: float in [0.2, 0.65]:
		_face.draw_rect(Rect2(at.position + at.size * Vector2(0.18, y), Vector2(at.size.x * 0.64, w)), color)


## Four steps in the cell seen at `at`, up to the right or to the left.
func _draw_flight(at: Rect2, to_right: bool, rock: Color, color := LADDER) -> void:
	for i in 4:
		var high := at.size.y * (i + 0.5) / 4.0
		var from := Vector2(at.position.x + at.size.x * (i if to_right else 3 - i) / 4.0, at.end.y - high)
		_face.draw_rect(Rect2(from, Vector2(at.size.x / 4.0, high)), rock)
		_face.draw_rect(Rect2(from, Vector2(at.size.x / 4.0, 2.0)), color)


## The spiral as it is seen from there: its shaft, open through the ceiling, its treads round their post, those behind it dim, those
## before it bright; an arrow where it comes out.
func _draw_spiral() -> void:
	var last: Vector3i = _room.landings.back()
	var post := _post()
	var shaft := _shaft()
	_face.draw_rect(shaft, CAVE)
	var half := shaft.size.x / 2.0 * 0.92
	for before in [false, true]:
		for i: int in _room.rises.size():
			var block: Vector3i = _room.way[i]
			if _hidden.has(block.y):
				continue
			# Clockwise seen from above: from the way it comes in, back along the way it goes on.
			var way: Vector3i = _room.rises[i]
			var enters := Vector3i(way.z, 0, -way.x)
			for step in 4:
				var turn := (step + 0.5) / 4.0 * PI / 2.0
				var across := -_along(way) * cos(turn) + _along(enters) * sin(turn)
				var back := -_along_back(way) * cos(turn) + _along_back(enters) * sin(turn)
				if (back < 0.0) != before:
					continue
				var level := block.y + (0.5 if i % 2 == 1 else 0.0) + (step + 0.5) / 8.0
				var end := Vector2(shaft.get_center().x + half * across, _y(level, post.y) - back * _cell * 0.22)
				var middle := Vector2(shaft.get_center().x, _y(level, post.y))
				var color := LADDER if before else LADDER.darkened(0.35)
				_face.draw_line(middle, end, color, maxf(1.5, _cell * 0.12), true)
		if not before:
			var wide := maxf(2.0, _cell * 0.16)
			_face.draw_rect(Rect2(shaft.get_center().x - wide / 2.0, shaft.position.y + _cell * 0.3, wide, shaft.size.y - _cell * 0.3), GROUND[2].lightened(0.35))
	var held := _over == "access" or _held == "access"
	_face.draw_rect(shaft, Color.WHITE if held else LADDER, false, 2.0)
	if _stairs:
		return
	# Where it comes out.
	var tip := Vector2(shaft.get_center().x, shaft.position.y - 4.0)
	_face.draw_colored_polygon(PackedVector2Array([tip + Vector2(0.0, -7.0), tip + Vector2(6.0, 0.0), tip + Vector2(-6.0, 0.0)]), NOTE)
	_note(Vector2(shaft.end.x + 5.0, shaft.position.y + 10.0), "up to level %s" % _sim.level_name(last.y), NOTE)


## A way out where it stands: a ladder upright in its wall, stairs from their side or, away from the front or to it, step over step; darker at the back,
## seen through before the room.
func _draw_way(way: Dictionary) -> void:
	if way.kind == "spiral":
		_draw_spiral()
		return
	var before: bool = way.depth < 0.0
	var clear := 0.6 if before else 1.0
	var color := Color(LADDER.lightened(0.25) if before else LADDER.darkened(0.22 * clampf(way.depth, 0.0, 1.0)), clear)
	var rock := Color(GROUND[2], clear)
	var hole := Color(CAVE, 0.45 if before else 1.0)
	var end := _along(way.rise)
	var on: bool = way.part == _held or (way.part == _over and _held.is_empty())
	var blocks: Array = way.blocks.duplicate()
	if way.kind == "ladder":
		for band in _bands():  # it goes on through what is left out
			if blocks[0].y < band.x and blocks[-1].y >= band.x + band.y:
				var at := _spot(blocks[0])
				at = Rect2(at.position.x, _line_of(band.x + band.y), at.size.x, _line_of(band.x) - _line_of(band.x + band.y))
				_face.draw_rect(at, hole)
				_draw_ladder(at, Color(color, 0.5 * color.a))
	blocks = blocks.filter(func(block): return not _hidden.has(block.y))
	blocks.sort_custom(func(a, b): return _depth(a) > _depth(b))
	var whole := Rect2()
	if way.kind == "stairs" and not way.inside:  # the air over them first: it hides no step
		for block: Vector3i in blocks:
			var at := _spot(block, end != 0)
			_face.draw_rect(Rect2(at.position - Vector2(0.0, at.size.y), at.size * Vector2(1.0, 2.0)), hole)
	for block: Vector3i in blocks:
		var at := _spot(block, way.kind == "stairs" and end != 0)
		whole = at if whole.size == Vector2.ZERO else whole.merge(at)
		if way.kind == "ladder":
			_face.draw_rect(at, hole)
			_draw_ladder(at, color)
		elif way.kind != "stairs" or (way.inside and block == way.door and not _stairs):  # a passage, or the door the stairs lead to
			_face.draw_rect(at, hole)
			_face.draw_rect(at, color, false, 2.0)
		else:
			if way.inside and block == way.blocks[-1] and not _stairs:  # through the wall, two high
				_face.draw_rect(Rect2(at.position - Vector2(0.0, at.size.y), at.size * Vector2(1.0, 2.0)), hole)
			elif way.inside:  # on the rock left under it
				_face.draw_rect(Rect2(at.position.x, at.end.y, at.size.x, maxf(_y(_room.low.y, _depth(block)) - at.end.y, 0.0)), rock)
			if end != 0:
				_draw_flight(at, end > 0, rock, color)
			else:
				for step in 4:  # the lowest nearest, so widest, or the highest
					var high := (step + 0.5) / 4.0
					var by := at.size.x * 0.05 * (step if way.rise == _ahead else 3 - step)
					_face.draw_rect(Rect2(at.position.x + by, at.end.y - at.size.y * high, at.size.x - 2.0 * by, at.size.y / 4.0), rock.lightened(0.25 - 0.06 * step))
					_face.draw_rect(Rect2(at.position.x + by, at.end.y - at.size.y * high, at.size.x - 2.0 * by, 2.0), color)
		if on:
			_face.draw_rect(at, Color(PALE, 0.22))
	if before or on:
		_face.draw_rect(whole.grow(1.0), Color.WHITE if on else Color(PALE, 0.65), false, 1.5)


## The floor under the room's cell `cell`, as it is seen.
func _draw_tile(cell: Vector3i, color: Color) -> void:
	var by := (cell - _floor_cell(0, 0)) * _ahead
	var near := float(by.x + by.z) / _deep()
	var far := near + 1.0 / _deep()
	var along := _along(cell)
	var level: int = _room.low.y
	_face.draw_colored_polygon(PackedVector2Array([Vector2(_x(along, near), _y(level, near)), Vector2(_x(along + 1, near), _y(level, near)),
		Vector2(_x(along + 1, far), _y(level, far)), Vector2(_x(along, far), _y(level, far))]), color)


## The room seen into: its floor in squares, its walls with a line a level, and on the floor the squares its ways out are reached from.
func _draw_inside(color: Color) -> void:
	var box := _box()
	var low: int = _room.low.y
	var high: int = _room.high.y
	var span := _span()
	var back := Rect2(_x(span.x, 1.0), box.position.y, box.size.x - 2.0 * _inset, _y(low, 1.0) - box.position.y)
	_face.draw_rect(box, NOTHING.lerp(color, 0.62))  # the floor, then what stands on it
	for side in 2:
		var x := box.position.x if side == 0 else box.end.x
		var x_back := back.position.x if side == 0 else back.end.x
		_face.draw_colored_polygon(PackedVector2Array([Vector2(x, box.position.y), Vector2(x_back, box.position.y),
			Vector2(x_back, back.end.y), Vector2(x, box.end.y)]), NOTHING.lerp(color, 0.27))
	_face.draw_rect(back, NOTHING.lerp(color, 0.4))
	for way: Dictionary in _ways_out():
		if way.kind != "spiral":
			_draw_tile(way.foot.clamp(_room.low, _room.high), Color(NOTE, 0.55))
	var thin := Color(NOTHING, 0.35)
	for level in range(low + 1, high + 1):
		_face.draw_polyline(PackedVector2Array([Vector2(box.position.x, _y(level, 0.0)), Vector2(back.position.x, _y(level, 1.0)),
			Vector2(back.end.x, _y(level, 1.0)), Vector2(box.end.x, _y(level, 0.0))]), thin, 1.0)
	for along in range(span.x + 1, span.x + span.y):
		_face.draw_line(Vector2(_x(along, 0.0), _y(low, 0.0)), Vector2(_x(along, 1.0), _y(low, 1.0)), thin, 1.0)
	if _lift / _deep() >= 2.5:
		for row in range(1, _deep()):
			var depth := float(row) / _deep()
			_face.draw_line(Vector2(_x(span.x, depth), _y(low, depth)), Vector2(_x(span.x + span.y, depth), _y(low, depth)), thin, 1.0)
	_face.draw_polyline(PackedVector2Array([box.position + Vector2(0.0, box.size.y), Vector2(back.position.x, back.end.y), back.end, box.end]), Color(color, 0.8), 1.5)
	for x: float in [back.position.x, back.end.x]:
		_face.draw_line(Vector2(x, back.position.y), Vector2(x, back.end.y), Color(color, 0.8), 1.5)


## What the ways out are pulled up or down by, and the crosses that take off the ones added.
func _draw_tops() -> void:
	for i in range(-1, _room.more.size()):
		var top := _top_of(i)
		if top.size.x <= 0.0:
			continue
		var name := "top:%d" % i
		_draw_grip(name, Vector2(top.get_center().x, top.position.y), Vector2(clampf(_cell * 0.8, 9.0, 22.0), 7.0))
		if name in [_over, _held]:
			var last: Vector3i = _room.landings.back() if i < 0 and _room.access == "spiral" else _room.way[-1] if i < 0 else _room.more[i].way[-1]
			_note(Vector2(top.end.x + 20.0, top.position.y + 5.0), "up to level %s" % _sim.level_name(last.y), NOTE)
		if i < 0:
			continue
		_draw_cross(_cross_of(i), "del:%d" % i)
	if not _room.entry.is_empty():
		_draw_cross(_entry_cross(), "unlead")


func _draw_cross(cross: Rect2, part: String) -> void:
	_face.draw_rect(cross, Color(TONES.bad, 0.9 if _over == part else 0.55))
	var arm := cross.size.x * 0.25
	for x: float in [-arm, arm]:
		_face.draw_line(cross.get_center() - Vector2(x, arm), cross.get_center() + Vector2(x, arm), PALE, 2.0)


## The stones to lay, in its walls and its floor, the furthest first.
func _draw_stones() -> void:
	var laid: Array = _room.laid.filter(func(block): return not block in _room.way)
	laid.sort_custom(func(a, b): return _depth(a) > _depth(b))
	for block: Vector3i in laid:
		var at := _spot(block, true)
		_face.draw_rect(at, STONE.darkened(0.25 * clampf(_depth(block), 0.0, 1.0)))
		_face.draw_rect(at.grow(-1.0), PALE, false, 1.0)


## The room, its access, a dwarf on its floor, its two measures and what to pull it by.
func _draw_room() -> void:
	var tall: int = _room.high.y - _room.low.y + 1
	var box := _box()
	var color: Color = ROOM if _room.ok or _room.as_is else REFUSED
	_draw_inside(color)
	_draw_stones()
	var ways := _ways_out()
	for way: Dictionary in ways:
		if way.depth >= 0.5:
			_draw_way(way)
	_draw_dwarf()
	for way: Dictionary in ways:
		if way.depth < 0.5 and way.depth >= 0.0:
			_draw_way(way)
	_face.draw_rect(box, color, false, 2.0)
	for way: Dictionary in ways:
		if way.depth < 0.0:
			_draw_way(way)
	if _stairs:
		_draw_ends()
		return
	# Its height, on the side with the fewer ways out.
	var text := ("%d levels" if _room.well else "%d high") % tall
	var span := _span()
	var right := ways.any(func(way): return way.blocks.any(func(b): return _along(b) >= span.x + span.y and _along(b) < span.x + span.y + 3))
	var left := ways.any(func(way): return way.blocks.any(func(b): return _along(b) < span.x and _along(b) >= span.x - 3))
	var x := box.end.x + 10.0
	if right and not left:
		x = box.position.x - 10.0 - get_theme_font("font", "Label").get_string_size(text, HORIZONTAL_ALIGNMENT_LEFT, -1, _font + 1).x
	elif right:
		x += _cell + 14.0
	_note(Vector2(maxf(x, NUMBERS + 2.0), box.get_center().y + 5.0), text, color.lightened(0.35))
	var over: int = _room.over
	var middle := roundf(box.get_center().x)
	if over > 0 and _room.access != "spiral" and _room.more.is_empty():
		var top := maxf(_line_of(_room.high.y + 1 + over), _head)
		_face.draw_line(Vector2(middle, box.position.y), Vector2(middle, top), NOTE, 2.0)
		var above := "ground above: %d" % over
		var aside := 6.0
		if right and not left:  # clear of the ladder there
			aside = -6.0 - get_theme_font("font", "Label").get_string_size(above, HORIZONTAL_ALIGNMENT_LEFT, -1, _font + 1).x
		_note(Vector2(maxf(middle + aside, NUMBERS + 2.0), (box.position.y + top) / 2.0 + 5.0 if _hidden.is_empty() else box.position.y - _cell * 0.9), above, NOTE)
	if _open:
		var long := clampf(_cell * 1.2, 12.0, 26.0)
		# Its ceiling's, as near the middle as is clear of theirs.
		var tops := range(-1, _room.more.size()).map(_top_of).filter(func(top): return absf(top.position.y - box.position.y) < 12.0)
		for step in 40:
			var near := middle + (step / 2 + step % 2) * (1 if step % 2 == 1 else -1) * long / 4.0
			if absf(near - middle) < (box.size.x - long) / 2.0 and not tops.any(func(top): return absf(top.get_center().x - near) < long):
				middle = near
				break
		_draw_grip("ceiling", Vector2(middle, box.position.y), Vector2(long, 8.0))
		for side: String in ["left", "right"]:
			var grip := _side_grip(side)
			_draw_grip(side, grip.get_center(), grip.size)
		_draw_tops()


## Stairs: the level they start from and the one they lead to, which is pulled.
func _draw_ends() -> void:
	var box := _box()
	var up: bool = _room.levels > 0
	var to: int = _room.start.y + _room.levels
	var x := box.end.x + 12.0
	var rise := _cell * 0.5 + _font * 0.35
	var from_y := (box.end.y if up else _line_of(_room.start.y)) - rise
	var to_y := (_line_of(to) if up else box.end.y) - rise
	if absf(from_y - to_y) < _font + 6.0:
		var apart := (_font + 6.0 - absf(from_y - to_y)) / 2.0
		from_y += apart if up else -apart
		to_y -= apart if up else -apart
	_note(Vector2(x, from_y), "from level %s" % _sim.level_name(_room.start.y), PALE)
	_note(Vector2(x, to_y), "%s to level %s" % ["up" if up else "down", _sim.level_name(to)], NOTE if _room.ok or _room.as_is else REFUSED.lightened(0.3))
	if absf(to_y - from_y) > 3.0 * _font:
		_note(Vector2(x, (from_y + to_y) / 2.0), "%d levels" % absi(_room.levels), ROOM.lightened(0.35))
	if _open:
		var middle := Vector2(box.get_center().x, _arrival_line())
		_draw_grip("arrival", middle, Vector2(clampf(_cell * 1.4, 18.0, 40.0), 9.0))
		var tip := middle + Vector2(0.0, -9.0 if up else 9.0)
		var way := -8.0 if up else 8.0
		_face.draw_colored_polygon(PackedVector2Array([tip + Vector2(0.0, way), tip + Vector2(7.0, 0.0), tip + Vector2(-7.0, 0.0)]), NOTE)


## A dwarf halfway back on the floor, clear of the ways out.
func _draw_dwarf() -> void:
	if _stairs:
		return
	var taken := {}
	for way: Dictionary in _ways_out():
		for block: Vector3i in way.blocks:
			taken[_along(block)] = true
	for landing: Vector3i in _room.landings:
		taken[_along(landing)] = true
	var span := _span()
	var k := span.x
	for near in span.y:
		k = span.x + (near + mini(1, span.y / 3)) % span.y
		if not taken.has(k):
			break
	if _room.access == "spiral" and taken.has(k):
		return
	var feet := Vector2(_x(k + 0.5, 0.5), _y(_room.low.y, 0.5))
	var cell := _cell * 0.95
	_face.draw_rect(Rect2(feet + Vector2(-cell * 0.24, -cell * 0.52), Vector2(cell * 0.48, cell * 0.52)), COAT)
	_face.draw_circle(feet + Vector2(0.0, -cell * 0.66), cell * 0.22, SKIN)


func _draw_grip(part: String, middle: Vector2, long: Vector2) -> void:
	var on := part == _held or (part == _over and _held.is_empty())
	var at := Rect2(middle - long / 2.0, long)
	_face.draw_rect(at.grow(1.5), NOTHING)
	_face.draw_rect(at, Color.WHITE if on else ROOM.lightened(0.45))


func _note(at: Vector2, text: String, color: Color) -> void:
	var font := get_theme_font("font", "Label")
	var width := font.get_string_size(text, HORIZONTAL_ALIGNMENT_LEFT, -1, _font + 1).x
	at.x = minf(at.x, _face.size.x - width - 4.0)
	_face.draw_string_outline(font, at, text, HORIZONTAL_ALIGNMENT_LEFT, -1, _font + 1, 5, NOTHING)
	_face.draw_string(font, at, text, HORIZONTAL_ALIGNMENT_LEFT, -1, _font + 1, color)
