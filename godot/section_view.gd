extends PanelContainer
## The room tool's section, under the mini-map while a room is laid out (main.gd _show_room): the ground cut
## upright through the room, as the colony knows it (TerrierSim.section):
## sky, soil, rooms, ladders and orders, the room in the middle of it with a dwarf in it for scale, how high it is
## and how much ground is left over it. The mouse shapes the room in it: its ceiling and its sides are pulled, its ladder or
## its stairs slid along the wall at the back or put in the one at either end, its spiral slid over its floor, the wheel raises or lowers it,
## a button turns the section a quarter, three more choose a ladder, stairs or a spiral. It gives no order: main.gd does, on these signals.

## The room pulled to these corner blocks.
signal pulled(low: Vector3i, high: Vector3i)
## The room moved as it is, its lowest corner block there.
signal moved(low: Vector3i)
## Its access chosen: "" (a ladder where it needs one), "stairs" or "spiral".
signal access_chosen(kind: String)
## Its access put at the wall over this cell, on the floor's level, or its spiral's pillar on it.
signal access_put(at: Vector3i)
## The way in dug with it, started at the wall over this cell.
signal entry_put(at: Vector3i)
## One more way out put there (`stairs`, else a ladder), in the wall over the cell `at`; under the world: where it can be.
signal way_added(stairs: bool, at: Vector3i)
## The way out `index` of those added put at the wall over `at`, or taken off.
signal way_put(index: int, at: Vector3i)
signal way_dropped(index: int)
## The highest level of the way out `index`, -1 for the room's own.
signal raised(index: int, top: int)
signal turned
## A right click, or the button that drops it.
signal dropped
## The buttons under it: the room is ordered as it is laid out, or the one ordered already is cancelled.
signal ordered
signal called_off
## Refused as too high: it is put where it can be.
signal fitted

## Its height, a share of its width.
const ASPECT := 0.8
## A cell's side in pixels, at most, and what shows round the room, in cells.
const CELL_MAX := 26.0
const AROUND := 4
const UNDER := 3
const OVER := 2
const TITLE := 20.0
const NUMBERS := 26.0
const PAD := 4.0
## The buttons' row, under the ground.
const ROW := 29.0
const FOOT := 3.0 * ROW
## What can be said of the room, under the title: two lines at most.
const SAID := 38.0
const TONES := {"good": Color("7bd46b"), "wait": Color("ffc857"), "bad": Color("ff6b5e")}
## How near the pointer takes hold of an edge, in pixels.
const REACH := 7.0
const FONT_SIZE := 13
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


func _init(sim: TerrierSim, panel_color: Color, border: Color) -> void:
	_sim = sim
	visible = false
	var frame := StyleBoxFlat.new()
	frame.bg_color = panel_color
	frame.border_color = border
	frame.set_border_width_all(2)
	frame.set_content_margin_all(2.0)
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
	size = Vector2(width, floorf(width * ASPECT) + SAID + 1.0 + 2.0 * ROW)
	var key := [room.low, room.high, room.ok, room.as_is, room.access, room.foot, room.laid, room.verdict, room.entry, room.way, room.more, size, open, asked, _turns, _held, stamp]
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
		var inner := size - Vector2(4.0 + NUMBERS + PAD, 4.0 + TITLE + SAID + FOOT)
		var bottom := maxi(low.y - UNDER, 0)
		# Up to the open air over it, where it fits.
		var top: int = high.y + _room.over + OVER
		_cell = floorf(minf(CELL_MAX, minf(inner.y / (top - bottom + 1), inner.x / (span.y + 2 * AROUND))))
		_cell = maxf(_cell, minf(12.0, floorf(inner.x / (span.y + 2))))
		_size = Vector2i((inner / _cell).ceil())
		_first = span.x - (_size.x - span.y) / 2
		_from.y = bottom
	# Through its spiral's pillar, or its ladder or its stairs where they stand at an end, else through its middle.
	var plane: Vector3i = (low + high) / 2
	if _room.access == "spiral" or (_room.wall != Vector3i.ZERO and _along(_room.wall) != 0):
		plane = _room.foot
	plane *= Vector3i.ONE - _right.abs()
	var one := plane + _right * _first
	var other := plane + _right * (_first + _size.x - 1)
	_from = Vector3i(mini(one.x, other.x), _from.y, mini(one.z, other.z))
	_cells = _sim.section(_from, _right.x != 0, _size)
	var half := Vector2(0.5, 0.5)
	line = PackedVector2Array([Vector2(one.x, one.z) + half, Vector2(other.x, other.z) + half])


## What the section has in the cell `k` along and `up` over the first (TerrierSim.section).
func _code(k: int, up: int) -> int:
	if up >= _size.y:
		return 0
	var code := _cells[up * _size.x + (k if _right.x + _right.z > 0 else _size.x - 1 - k)]
	if (code & 15) in [10, 11] and _right.x + _right.z < 0:
		code ^= 1
	return code


## The top left corner, in pixels, of the cell `k` along and `up` over the first.
func _at(k: float, up: float) -> Vector2:
	return Vector2(NUMBERS + k * _cell, _face.size.y - FOOT - (up + 1.0) * _cell)


## The room's rectangle, in pixels.
func _box() -> Rect2:
	var span := _span()
	var tall: int = _room.high.y - _room.low.y + 1
	return Rect2(_at(span.x - _first, _room.high.y - _from.y), Vector2(span.y, tall) * _cell)


func _buttons() -> Dictionary:
	var y := _face.size.y - FOOT + 4.0
	var wide := floorf((_face.size.x - 16.0) / 3.0)
	return {
		"turn": Rect2(_face.size.x - 74.0, 1.0, 72.0, TITLE - 2.0),
		"order": Rect2(4.0, y + 2.0 * ROW, wide if _room.ordered >= 0 else wide * 2.0 + 4.0, ROW - 5.0),
		"drop": Rect2((8.0 + wide) if _room.ordered >= 0 else (12.0 + 2.0 * wide), y + 2.0 * ROW, wide, ROW - 5.0),
		"cancel": Rect2(12.0 + 2.0 * wide, y + 2.0 * ROW, wide if _room.ordered >= 0 else 0.0, ROW - 5.0),
		"ladder": Rect2(4.0, y, wide, ROW - 5.0),
		"stairs": Rect2(8.0 + wide, y, wide, ROW - 5.0),
		"spiral": Rect2(12.0 + 2.0 * wide, y, wide, ROW - 5.0),
		"add_ladder": Rect2(8.0 + wide, y + ROW, 0.0 if _room.well else wide, ROW - 5.0),
		"add_stairs": Rect2(12.0 + 2.0 * wide, y + ROW, 0.0 if _room.well else wide, ROW - 5.0),
	}


## The part of the room, or the button, under `at`.
func _part(at: Vector2) -> String:
	if not _open:
		return ""
	var buttons := _buttons()
	for name: String in buttons:
		if buttons[name].has_point(at):
			return name
	if at.y > _face.size.y - FOOT or at.y < TITLE + SAID:
		return ""
	var box := _box()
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
	if at.y > box.position.y and at.y < box.end.y:
		if absf(at.x - box.position.x) < REACH:
			return "left"
		if absf(at.x - box.end.x) < REACH:
			return "right"
	for i in range(_room.more.size() - 1, -1, -1):
		for block: Vector3i in _room.more[i].way:
			if Rect2(_at(_along(block) - _first, block.y - _from.y), Vector2(_cell, _cell)).has_point(at):
				return "way:%d" % i
	for block: Vector3i in _room.entry:
		if Rect2(_at(_along(block) - _first, block.y - _from.y), Vector2(_cell, _cell)).has_point(at):
			return "entry"
	if not _room.well:
		for block: Vector3i in _room.way + _room.landings:
			if Rect2(_at(_along(block) - _first, block.y - _from.y), Vector2(_cell, _cell)).has_point(at):
				return "access"
	return "room" if box.has_point(at) and not _room.dug else ""


## The highest block of the way out `index`, -1 for the room's own, in pixels; nothing for one whose height is the room's.
func _top_of(index: int) -> Rect2:
	var cell := Vector2(_cell, _cell)
	if index < 0:
		if _room.access == "spiral" and not _room.well and not _room.landings.is_empty():
			return Rect2(_at(_along(_room.foot) - _first - 1, _room.landings.back().y - _from.y), Vector2(3.0 * _cell, _cell))
		if _room.access != "ladder":
			return Rect2()
	var block: Vector3i = _room.way[-1] if index < 0 else _room.more[index].way[-1]
	return Rect2(_at(_along(block) - _first, block.y - _from.y), cell)


## The cross that takes the way out `index` off, over its top, so clear of the next one.
func _cross_of(index: int) -> Rect2:
	var top := _top_of(index)
	return Rect2(Vector2(roundf(top.get_center().x) - 6.0, top.position.y - 20.0), Vector2(12.0, 12.0))


## The cell of the wall over the column `along`, on the floor's level: an end wall past the room's ends, else the one at the back. `foot` and
## `wall`: where it is now, zero for a new one; `stairs`: at an end they keep to the back.
func _wall_cell(along: int, foot: Vector3i, wall: Vector3i, stairs: bool) -> Vector3i:
	var low: Vector3i = _room.low
	var high: Vector3i = _room.high
	var span := _span()
	var last := span.x + span.y - 1
	var at: Vector3i
	if along < span.x or along > last:  # in the wall at that end, across from where it is
		var across: Vector3i = (low + high) / 2
		if wall != Vector3i.ZERO and _along(wall) != 0:
			across = foot
		elif stairs:  # along the wall at the back
			across = high if _ahead.x + _ahead.z > 0 else low
		at = across * (Vector3i.ONE - _right.abs()) + _right * clampi(along, span.x - 1, last + 1)
	else:
		at = _right * along + _ahead.abs() * (high + Vector3i.ONE if _ahead.x + _ahead.z > 0 else low - Vector3i.ONE)
	return Vector3i(at.x, low.y, at.z)


## The cell under `at`, along and up from the world's floor.
func _cell_at(at: Vector2) -> Vector2i:
	return Vector2i(floori((at.x - NUMBERS) / _cell) + _first, floori((_face.size.y - FOOT - at.y) / _cell) + _from.y)


func _point_at(part: String) -> void:
	if part == _over:
		return
	_over = part
	_face.mouse_default_cursor_shape = {"ceiling": CURSOR_VSIZE, "left": CURSOR_HSIZE, "right": CURSOR_HSIZE,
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
					"ladder": access_chosen.emit("")
					"order":
						if _room.ok and not _room.as_is:
							ordered.emit()
						elif _room.tall > 0:
							fitted.emit()
					"drop": dropped.emit()
					_ when part.begins_with("del:"): way_dropped.emit(int(part.get_slice(":", 1)))
					"cancel": called_off.emit()
					"stairs", "spiral": access_chosen.emit(part)
					_:
						_held = part
						_taken = _cell_at(event.position)
						_taken_low = _room.low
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
				else:
					dropped.emit()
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
	var index := int(_held.get_slice(":", 1))
	if _held.begins_with("add_"):
		if to.y < TITLE + SAID or to.y > _face.size.y - FOOT:
			return
		var count: int = _room.more.size()
		var stairs := _held == "add_stairs"
		way_added.emit(stairs, _wall_cell(floori(along), Vector3i.ZERO, Vector3i.ZERO, stairs))
		_held = "way:%d" % count if _room.more.size() > count else ""
		return
	if _held.begins_with("way:"):
		if index < _room.more.size():
			var way: Dictionary = _room.more[index]
			way_put.emit(index, _wall_cell(floori(along), way.foot, way.wall, not way.rises.is_empty()))
		return
	if _held.begins_with("top:"):
		raised.emit(index, roundi((_face.size.y - FOOT - to.y) / _cell) + _from.y - 1)
		return
	if _held == "entry":
		if not _room.entry.is_empty():
			var from_it: Vector3i = _room.entry[0]
			var at_end := _along(from_it) < span.x or _along(from_it) >= span.x + span.y
			entry_put.emit(_wall_cell(floori(along), from_it, _right if at_end else Vector3i.ZERO, false))
		return
	if _held == "access":
		var k := floori(along)
		var last := span.x + span.y - 1
		if _room.access == "spiral":
			if span.y > 2:
				var pillar: Vector3i = _room.foot
				access_put.emit(pillar + _right * (clampi(k, span.x + 1, last - 1) - _along(pillar)))
			return
		access_put.emit(_wall_cell(k, _room.foot, _room.wall, _room.access == "stairs"))
		return
	if _held == "ceiling":
		high.y = low.y + roundi((_face.size.y - FOOT - to.y) / _cell) + _from.y - low.y - 1
	else:
		var from := span.x
		var last := span.x + span.y - 1
		if _held == "left":
			from = mini(roundi(along), last)
		else:
			last = maxi(roundi(along) - 1, from)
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
		for k in _size.x:
			var code := _code(k, up)
			var what := code & 15
			var at := _at(k, up)
			var ground := what >= 3 and what <= 5
			var color: Color = SKY if what == 0 else CAVE if what == 1 else NOTHING
			if ground:
				color = GROUND[what - 3]
			elif what > 5:
				color = CAVE if up + 1 < _size.y and _code(k, up + 1) != 0 else SKY
			_face.draw_rect(Rect2(at, square), color)
			if ground and _cell >= 8.0:
				_face.draw_rect(Rect2(at + Vector2(0.0, _cell - 1.0), Vector2(_cell, 1.0)), color.darkened(0.12))
				_face.draw_rect(Rect2(at + Vector2(_cell - 1.0, 0.0), Vector2(1.0, _cell)), color.darkened(0.12))
			if what >= 6 and what <= 8:  # a ramp from its end: half a block
				_face.draw_rect(Rect2(at + Vector2(0.0, _cell / 2.0), Vector2(_cell, _cell / 2.0)), GROUND[what - 6])
			if what == 9:
				_draw_ladder(at)
			if what >= 10:
				_draw_flight(at, what == 10, GROUND[2])
			if code & 16:
				_face.draw_rect(Rect2(at, square), ORDER)
	_draw_room()
	_face.draw_rect(Rect2(0.0, 0.0, _face.size.x, TITLE + SAID), NOTHING)
	_face.draw_rect(Rect2(0.0, TITLE, NUMBERS - 1.0, _face.size.y), NOTHING)
	_face.draw_rect(Rect2(0.0, _face.size.y - FOOT, _face.size.x, FOOT), NOTHING)
	var font := get_theme_font("font", "Label")
	var every := 1 if _cell >= 16.0 else 2 if _cell >= 9.0 else 5
	for up in _size.y:
		var y := _at(0.0, up).y
		if (_from.y + up) % every == 0 and y > TITLE + SAID - 2.0:
			_face.draw_string(font, Vector2(0.0, y + _cell / 2.0 + 4.0), str(_from.y + up),
				HORIZONTAL_ALIGNMENT_RIGHT, NUMBERS - 6.0, 11, NUMBER)
	var ends := {Vector3i(1, 0, 0): "west to east", Vector3i(-1, 0, 0): "east to west",
		Vector3i(0, 0, 1): "north to south", Vector3i(0, 0, -1): "south to north"}
	_face.draw_string(font, Vector2(6.0, 14.0), "Section, %s" % ends[_right],
		HORIZONTAL_ALIGNMENT_LEFT, -1, FONT_SIZE, PALE)
	var tone: Color = TONES[_room.tone]
	_face.draw_circle(Vector2(12.0, TITLE + 12.0), 5.0, tone)
	_face.draw_multiline_string(font, Vector2(24.0, TITLE + 17.0), _room.verdict, HORIZONTAL_ALIGNMENT_LEFT,
		_face.size.x - 30.0, FONT_SIZE, 2, tone.lightened(0.3))
	if _open:
		var tall: bool = _room.high.y - _room.low.y + 1 > 2
		_draw_button("turn", "Turn  R", false)
		_draw_button("ladder", "Ladder" if tall else "None", _room.asked == "")
		_draw_button("stairs", "Stairs", _room.asked == "stairs")
		_draw_button("spiral", "Spiral", _room.asked == "spiral")
		var can: bool = _room.ok and not _room.as_is
		var going: bool = _room.ordered >= 0
		var does := "Not possible here"
		if can:
			does = ("Plan it again" if _room.entry.is_empty() else "Give it a way in") if _room.mends else "Change it" if going else "Dig it"
		elif _room.as_is:
			does = "Nothing to change"
		elif _room.tall > 0:
			var lower := "Go down %d level%s" % [_room.down, "" if _room.down == 1 else "s"]
			var high := "%d high" % _room.tall
			does = "Make it %s" % high if _room.down == 0 else lower if _room.tall == _room.high.y - _room.low.y + 1 else "%s, %s" % [lower, high]
		if not _room.well:
			_face.draw_string(font, Vector2(8.0, _buttons().add_ladder.get_center().y + 4.5), "Add a way out:", HORIZONTAL_ALIGNMENT_LEFT, -1, FONT_SIZE - 1, NUMBER)
			_draw_button("add_ladder", "+ Ladder", _held == "add_ladder")
			_draw_button("add_stairs", "+ Stairs", _held == "add_stairs")
		_draw_button("order", does, false, TONES.good if can else TONES.wait if _room.tall > 0 else Color(PALE, 0.25))
		# Nothing of it is lost when it is there already.
		_draw_button("drop", "Close" if going or _room.as_is else "Drop it", false, Color(PALE, 0.6) if going or _room.as_is else TONES.bad)
		if going:
			_draw_button("cancel", "Cancel it", false, TONES.bad)


## `tint`: the colour of one that does something; of the others, as clear as can be, the choice made is orange.
func _draw_button(name: String, text: String, on: bool, tint := Color.TRANSPARENT) -> void:
	var font := get_theme_font("font", "Label")
	var at: Rect2 = _buttons()[name]
	_face.draw_rect(at, Color(ROOM, 0.32) if on else Color(PALE, 0.16 if _over == name else 0.07))
	if tint.a > 0.5:
		_face.draw_rect(at, Color(tint, 0.45 if _over == name else 0.25))
	_face.draw_rect(at, ROOM if on else tint if tint.a > 0.0 else Color(PALE, 0.35), false, 1.0)
	_face.draw_string(font, Vector2(at.position.x, at.get_center().y + 4.5), text,
		HORIZONTAL_ALIGNMENT_CENTER, at.size.x, FONT_SIZE - 1, PALE)


func _draw_ladder(at: Vector2, alpha := 1.0) -> void:
	var w := maxf(1.0, _cell * 0.12)
	for x: float in [0.2, 0.68]:
		_face.draw_rect(Rect2(at + Vector2(_cell * x, 0.0), Vector2(w, _cell)), Color(LADDER, alpha))
	for y: float in [0.2, 0.65]:
		_face.draw_rect(Rect2(at + Vector2(_cell * 0.2, _cell * y), Vector2(_cell * 0.6, w)), Color(LADDER, alpha))


## Four steps in the cell at `at`, up to the right or to the left.
func _draw_flight(at: Vector2, to_right: bool, color: Color) -> void:
	for i in 4:
		var high := _cell * (i + 0.5) / 4.0
		var x := _cell * (i if to_right else 3 - i) / 4.0
		_face.draw_rect(Rect2(at + Vector2(x, _cell - high), Vector2(_cell / 4.0, high)), color)
		_face.draw_rect(Rect2(at + Vector2(x, _cell - high), Vector2(_cell / 4.0, 1.5)), LADDER)


## The spiral as a sign of it, no plan: its shaft, open through the ceiling, its pillar, and the flights winding round it, one a level,
## before it bright, behind it dim; an arrow where it comes out.
func _draw_spiral() -> void:
	var foot: Vector3i = _room.foot
	var last: Vector3i = _room.landings.back()
	var left := _along(foot) - _first - 1
	var tall: int = last.y - foot.y
	var top := _at(left, last.y - _from.y)
	var shaft := Rect2(top, Vector2(3.0, tall + 1) * _cell)
	_face.draw_rect(shaft, CAVE)
	var wide := 3.0 * _cell
	var foot_y := shaft.end.y
	var thick := maxf(2.0, _cell * 0.2)
	for before in [false, true]:
		for level in tall:
			if (level % 2 == 0) != before:
				continue
			var from := Vector2(top.x + (0.0 if before else wide), foot_y - level * _cell)
			var to := Vector2(top.x + (wide if before else 0.0), foot_y - (level + 1) * _cell)
			_face.draw_line(from, to, LADDER if before else LADDER.darkened(0.55), thick, true)
		if not before:
			_face.draw_rect(Rect2(top + Vector2(_cell * 1.25, _cell), Vector2(_cell * 0.5, tall * _cell)), GROUND[2].lightened(0.15))
	var held := _over == "access" or _held == "access"
	_face.draw_rect(shaft, Color.WHITE if held else LADDER, false, 2.0)
	# Where it comes out.
	var tip := Vector2(shaft.get_center().x, top.y - 4.0)
	_face.draw_colored_polygon(PackedVector2Array([tip + Vector2(0.0, -7.0), tip + Vector2(6.0, 0.0), tip + Vector2(-6.0, 0.0)]), NOTE)
	_note(Vector2(shaft.end.x + 5.0, top.y + 10.0), "up to level %d" % last.y, NOTE)


## The access: a ladder, or the flights on the rock left under them and their door; at an end from its side, in the wall at the back whole,
## in the one before the section faint.
func _draw_access() -> void:
	if _room.access == "spiral":
		_draw_spiral()
		return
	var wall: Vector3i = _room.wall
	var end := _along(wall)
	var front := wall == -_ahead
	var alpha := 0.45 if front else 1.0
	var square := Vector2(_cell, _cell)
	for i: int in _room.way.size():
		var block: Vector3i = _room.way[i]
		var at := _at(_along(block) - _first, block.y - _from.y)
		if _room.access == "ladder":
			_draw_ladder(at, alpha)
		elif i == _room.way.size() - 1:
			_face.draw_rect(Rect2(at, square), Color(CAVE, alpha))
			_face.draw_rect(Rect2(at, square), Color(LADDER, alpha), false, 2.0)
		else:
			var rock := Rect2(at + Vector2(0.0, _cell), Vector2(_cell, _cell * i))
			if end != 0:
				_face.draw_rect(rock, GROUND[2])
				_draw_flight(at, end > 0, GROUND[2])
			else:
				for step in 4:
					_face.draw_rect(Rect2(at + Vector2(0.0, _cell * (step + 0.5) / 4.0), Vector2(_cell, 1.5)), Color(LADDER, alpha))
	if _over == "access" or _held == "access":
		for block: Vector3i in _room.way:
			_face.draw_rect(Rect2(_at(_along(block) - _first, block.y - _from.y), square), Color(PALE, 0.22))


## The ways out added: a ladder upright in the wall, or stairs that lead away from the room; before the section faint.
func _draw_ways() -> void:
	var square := Vector2(_cell, _cell)
	for i: int in _room.more.size():
		var way: Dictionary = _room.more[i]
		var alpha := 0.45 if way.wall == -_ahead else 1.0
		var end := _along(way.wall)
		for block: Vector3i in way.way:
			var at := _at(_along(block) - _first, block.y - _from.y)
			if way.rises.is_empty():
				_face.draw_rect(Rect2(at, square), Color(CAVE, 0.8 * alpha))
				_draw_ladder(at, alpha)
			elif end != 0:
				_face.draw_rect(Rect2(at - Vector2(0.0, _cell), Vector2(_cell, 2.0 * _cell)), CAVE)
				_draw_flight(at, end > 0, GROUND[2])
			else:
				_face.draw_rect(Rect2(at, square), Color(CAVE, 0.8 * alpha))
				for step in 4:
					_face.draw_rect(Rect2(at + Vector2(0.0, _cell * (step + 0.5) / 4.0), Vector2(_cell, 1.5)), Color(LADDER, alpha))
			if "way:%d" % i in [_over, _held]:
				_face.draw_rect(Rect2(at, square), Color(PALE, 0.22))


## What the ways out are pulled up or down by, and the crosses that take off the ones added.
func _draw_tops() -> void:
	for i in range(-1, _room.more.size()):
		var top := _top_of(i)
		if top.size.x <= 0.0:
			continue
		var name := "top:%d" % i
		_draw_grip(name, Vector2(top.get_center().x, top.position.y), Vector2(clampf(_cell * 0.8, 9.0, 18.0), 6.0))
		if name in [_over, _held]:
			var last: Vector3i = _room.way[-1] if i < 0 else _room.more[i].way[-1]
			_note(Vector2(top.end.x + 20.0, top.position.y + 5.0), "up to level %d" % last.y, NOTE)
		if i < 0:
			continue
		var cross := _cross_of(i)
		_face.draw_rect(cross, Color(TONES.bad, 0.9 if _over == "del:%d" % i else 0.55))
		_face.draw_line(cross.position + Vector2(3.0, 3.0), cross.end - Vector2(3.0, 3.0), PALE, 2.0)
		_face.draw_line(cross.position + Vector2(9.0, 3.0), cross.position + Vector2(3.0, 9.0), PALE, 2.0)


## The way in dug with it, as it is seen from the section: before it or behind it too.
func _draw_entry() -> void:
	for block: Vector3i in _room.entry:
		var at := _at(_along(block) - _first, block.y - _from.y)
		_face.draw_rect(Rect2(at, Vector2(_cell, _cell)), CAVE)
		match _room.entry_kind:
			"ladder": _draw_ladder(at)
			"stairs" when _along(_room.entry_rise) != 0: _draw_flight(at, _along(_room.entry_rise) > 0, GROUND[2])
			_: _face.draw_rect(Rect2(at, Vector2(_cell, _cell)), LADDER, false, 1.0)
		if "entry" in [_over, _held]:
			_face.draw_rect(Rect2(at, Vector2(_cell, _cell)), Color(PALE, 0.22))


## The stones to lay in the cells cut.
func _draw_stones() -> void:
	var aside := _right.abs()
	for block: Vector3i in _room.laid:
		if block in _room.way or (block - _from) * (Vector3i.ONE - aside) * Vector3i(1, 0, 1) != Vector3i.ZERO:
			continue
		var at := Rect2(_at(_along(block) - _first, block.y - _from.y), Vector2(_cell, _cell))
		_face.draw_rect(at, STONE)
		_face.draw_rect(at.grow(-1.0), PALE, false, 1.0)


## The room, its access, a dwarf on its floor, its two measures and what to pull it by.
func _draw_room() -> void:
	var tall: int = _room.high.y - _room.low.y + 1
	var box := _box()
	var color: Color = ROOM if _room.ok or _room.as_is else REFUSED
	_face.draw_rect(box, Color(color, 0.3))
	for up in range(1, tall):
		var y := box.end.y - up * _cell
		_face.draw_line(Vector2(box.position.x, y), Vector2(box.end.x, y), Color(color, 0.45), 1.0)
	_draw_entry()
	_draw_access()
	_draw_ways()
	_draw_stones()
	_draw_dwarf(box)
	_face.draw_rect(box, color, false, 2.0)
	_note(Vector2(box.end.x + _cell + 5.0, box.get_center().y + 5.0), ("%d levels" if _room.well else "%d high") % tall, color.lightened(0.35))
	var over: int = _room.over
	var middle := roundf(box.get_center().x)
	if over > 0 and _room.access != "spiral" and _room.more.is_empty():
		var top := maxf(box.position.y - over * _cell, TITLE + SAID)
		_face.draw_line(Vector2(middle, box.position.y), Vector2(middle, top), NOTE, 2.0)
		_note(Vector2(middle + 6.0, (box.position.y + top) / 2.0 + 5.0), "%d over it" % over, NOTE)
	if _open:
		var long := clampf(_cell * 1.2, 12.0, 26.0)
		_draw_grip("ceiling", Vector2(middle, box.position.y), Vector2(long, 6.0))
		_draw_grip("left", Vector2(box.position.x, box.get_center().y), Vector2(6.0, long))
		_draw_grip("right", Vector2(box.end.x, box.get_center().y), Vector2(6.0, long))
		_draw_tops()


## A dwarf on the floor, clear of the stairs.
func _draw_dwarf(box: Rect2) -> void:
	var taken := {}
	for block: Vector3i in _room.way + _room.landings:
		taken[_along(block)] = true
	var span := _span()
	var k := span.x
	for near in span.y:
		k = span.x + (near + mini(1, span.y / 3)) % span.y
		if not taken.has(k):
			break
	if _room.access == "spiral" and taken.has(k):
		return
	var feet := Vector2(_at(k - _first + 0.5, 0.0).x, box.end.y)
	_face.draw_rect(Rect2(feet + Vector2(-_cell * 0.24, -_cell * 0.52), Vector2(_cell * 0.48, _cell * 0.52)), COAT)
	_face.draw_circle(feet + Vector2(0.0, -_cell * 0.66), _cell * 0.22, SKIN)


func _draw_grip(part: String, middle: Vector2, long: Vector2) -> void:
	var on := part == _held or (part == _over and _held.is_empty())
	var at := Rect2(middle - long / 2.0, long)
	_face.draw_rect(at.grow(1.5), NOTHING)
	_face.draw_rect(at, Color.WHITE if on else ROOM.lightened(0.45))


func _note(at: Vector2, text: String, color: Color) -> void:
	var font := get_theme_font("font", "Label")
	var width := font.get_string_size(text, HORIZONTAL_ALIGNMENT_LEFT, -1, FONT_SIZE + 1).x
	at.x = minf(at.x, _face.size.x - width - 4.0)
	_face.draw_string_outline(font, at, text, HORIZONTAL_ALIGNMENT_LEFT, -1, FONT_SIZE + 1, 5, NOTHING)
	_face.draw_string(font, at, text, HORIZONTAL_ALIGNMENT_LEFT, -1, FONT_SIZE + 1, color)
