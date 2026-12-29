extends PanelContainer
## The room tool's section, under the mini-map while a room is laid out (main.gd _show_room): the ground cut
## upright along the room's longer side, through its middle, as the colony knows it (TerrierSim.section):
## sky, soil, rooms, ladders and orders, the room in the middle of it with a dwarf in it for scale, how high it is
## and how much ground is left over it. It takes no order.

## Its height, a share of its width.
const ASPECT := 0.72
## A cell's side in pixels, at most, and what shows round the room, in cells.
const CELL_MAX := 26.0
const AROUND := 4
const UNDER := 3
const OVER := 2
const TITLE := 20.0
const NUMBERS := 26.0
const PAD := 4.0
const FONT_SIZE := 13
const SKY := Color("80aacd")
const CAVE := Color("26242a")
const NOTHING := Color("14181f")
## Grass, dirt, rock.
const GROUND: Array[Color] = [Color("5c963e"), Color("7a5638"), Color("62656e")]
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
var _along_x := true
var _cell := 1.0


func _init(sim: TerrierSim, panel_color: Color, border: Color) -> void:
	_sim = sim
	visible = false
	mouse_filter = Control.MOUSE_FILTER_IGNORE
	var frame := StyleBoxFlat.new()
	frame.bg_color = panel_color
	frame.border_color = border
	frame.set_border_width_all(2)
	frame.set_content_margin_all(2.0)
	add_theme_stylebox_override("panel", frame)
	_face = Control.new()
	_face.mouse_filter = Control.MOUSE_FILTER_IGNORE
	_face.clip_contents = true
	_face.draw.connect(_draw_face)
	add_child(_face)


## Shows `room` (TerrierSim.check_room; empty: hides it) in `width` pixels; `stamp`: what the ground depends on.
func show_room(room: Dictionary, width: float, stamp: Variant) -> void:
	visible = not room.is_empty()
	if not visible:
		line = PackedVector2Array()
		_key = []
		return
	size = Vector2(width, floorf(width * ASPECT))
	var key := [room.low, room.high, room.ok, room.ladder, size, stamp]
	if key == _key:
		return
	_key = key
	_room = room
	_cut()
	_face.queue_redraw()


## Chooses the cells shown and reads them.
func _cut() -> void:
	var low: Vector3i = _room.low
	var high: Vector3i = _room.high
	_along_x = high.x - low.x >= high.z - low.z
	var wide: int = high.x - low.x + 1 if _along_x else high.z - low.z + 1
	var inner := size - Vector2(4.0 + NUMBERS + PAD, 4.0 + TITLE + PAD)
	var bottom := maxi(low.y - UNDER, 0)
	# Up to the open air over it, where it fits.
	var top: int = high.y + _room.over + OVER
	_cell = floorf(minf(CELL_MAX, minf(inner.y / (top - bottom + 1), inner.x / (wide + 2 * AROUND))))
	_cell = maxf(_cell, minf(12.0, floorf(inner.x / (wide + 2))))
	_size = Vector2i((inner / _cell).ceil())
	var middle := (low + high) / 2
	_from = Vector3i(middle.x, bottom, middle.z)
	if _along_x:
		_from.x = low.x - (_size.x - wide) / 2
	else:
		_from.z = low.z - (_size.x - wide) / 2
	_cells = _sim.section(_from, _along_x, _size)
	var last := _from + (Vector3i(_size.x, 0, 0) if _along_x else Vector3i(0, 0, _size.x))
	var half := Vector2(0.0, 0.5) if _along_x else Vector2(0.5, 0.0)
	line = PackedVector2Array([Vector2(_from.x, _from.z) + half, Vector2(last.x, last.z) + half])


## The top left corner, in pixels, of the cell `k` along and `up` over the first.
func _at(k: float, up: float) -> Vector2:
	return Vector2(NUMBERS + k * _cell, _face.size.y - PAD - (up + 1.0) * _cell)


func _draw_face() -> void:
	if _room.is_empty() or _cells.is_empty():
		return
	var square := Vector2(_cell, _cell)
	for up in _size.y:
		for k in _size.x:
			var code := _cells[up * _size.x + k]
			var what := code & 15
			var at := _at(k, up)
			var ground := what >= 3 and what <= 5
			var color: Color = SKY if what == 0 else CAVE if what == 1 else NOTHING
			if ground:
				color = GROUND[what - 3]
			elif what > 5:
				color = CAVE if up + 1 < _size.y and _cells[(up + 1) * _size.x + k] != 0 else SKY
			_face.draw_rect(Rect2(at, square), color)
			if ground and _cell >= 8.0:
				_face.draw_rect(Rect2(at + Vector2(0.0, _cell - 1.0), Vector2(_cell, 1.0)), color.darkened(0.12))
				_face.draw_rect(Rect2(at + Vector2(_cell - 1.0, 0.0), Vector2(1.0, _cell)), color.darkened(0.12))
			if what >= 6 and what <= 8:  # a ramp: half a block
				_face.draw_rect(Rect2(at + Vector2(0.0, _cell / 2.0), Vector2(_cell, _cell / 2.0)), GROUND[what - 6])
			if what == 9:
				_draw_ladder(at)
			if code & 16:
				_face.draw_rect(Rect2(at, square), ORDER)
	_face.draw_rect(Rect2(0.0, 0.0, _face.size.x, TITLE), NOTHING)
	_face.draw_rect(Rect2(0.0, TITLE, NUMBERS - 1.0, _face.size.y), NOTHING)
	_face.draw_rect(Rect2(0.0, _face.size.y - PAD, _face.size.x, PAD), NOTHING)
	_draw_room()
	var font := get_theme_font("font", "Label")
	var every := 1 if _cell >= 16.0 else 2 if _cell >= 9.0 else 5
	for up in _size.y:
		var y := _at(0.0, up).y
		if (_from.y + up) % every == 0 and y > TITLE - 2.0:
			_face.draw_string(font, Vector2(0.0, y + _cell / 2.0 + 4.0), str(_from.y + up),
				HORIZONTAL_ALIGNMENT_RIGHT, NUMBERS - 6.0, 11, NUMBER)
	_face.draw_string(font, Vector2(6.0, 14.0), "Section, %s" % ("west to east" if _along_x else "north to south"),
		HORIZONTAL_ALIGNMENT_LEFT, -1, FONT_SIZE, PALE)


func _draw_ladder(at: Vector2) -> void:
	var w := maxf(1.0, _cell * 0.12)
	for x: float in [0.2, 0.68]:
		_face.draw_rect(Rect2(at + Vector2(_cell * x, 0.0), Vector2(w, _cell)), LADDER)
	for y: float in [0.2, 0.65]:
		_face.draw_rect(Rect2(at + Vector2(_cell * 0.2, _cell * y), Vector2(_cell * 0.6, w)), LADDER)


## The room, its ladder where the section shows its side, a dwarf on its floor, and its two measures.
func _draw_room() -> void:
	var low: Vector3i = _room.low
	var high: Vector3i = _room.high
	var first: int = low.x - _from.x if _along_x else low.z - _from.z
	var wide: int = high.x - low.x + 1 if _along_x else high.z - low.z + 1
	var tall := high.y - low.y + 1
	var floor_up := low.y - _from.y
	var corner := _at(first, floor_up + tall - 1)
	var box := Rect2(corner, Vector2(wide, tall) * _cell)
	var color: Color = ROOM if _room.ok else REFUSED
	_face.draw_rect(box, Color(color, 0.3))
	for up in range(1, tall):
		var y := box.end.y - up * _cell
		_face.draw_line(Vector2(box.position.x, y), Vector2(box.end.x, y), Color(color, 0.45), 1.0)
	for block: Vector3i in _room.ladder:
		var k: int = block.x - _from.x if _along_x else block.z - _from.z
		if k < first or k >= first + wide:
			_draw_ladder(_at(k, block.y - _from.y))
	var feet := Vector2(corner.x + _cell * (wide * 0.5 if wide < 3 else 1.5), box.end.y)
	_face.draw_rect(Rect2(feet + Vector2(-_cell * 0.24, -_cell * 0.52), Vector2(_cell * 0.48, _cell * 0.52)), COAT)
	_face.draw_circle(feet + Vector2(0.0, -_cell * 0.66), _cell * 0.22, SKIN)
	_face.draw_rect(box, color, false, 2.0)
	_note(Vector2(box.end.x + _cell + 5.0, box.get_center().y + 5.0), "%d high" % tall, color.lightened(0.35))
	var over: int = _room.over
	var middle := roundf(box.get_center().x)
	if over > 0:
		var top := maxf(box.position.y - over * _cell, TITLE)
		_face.draw_line(Vector2(middle, box.position.y), Vector2(middle, top), NOTE, 2.0)
		_note(Vector2(middle + 6.0, (box.position.y + top) / 2.0 + 5.0), "%d over it" % over, NOTE)


func _note(at: Vector2, text: String, color: Color) -> void:
	var font := get_theme_font("font", "Label")
	var width := font.get_string_size(text, HORIZONTAL_ALIGNMENT_LEFT, -1, FONT_SIZE + 1).x
	at.x = minf(at.x, _face.size.x - width - 4.0)
	_face.draw_string_outline(font, at, text, HORIZONTAL_ALIGNMENT_LEFT, -1, FONT_SIZE + 1, 5, NOTHING)
	_face.draw_string(font, at, text, HORIZONTAL_ALIGNMENT_LEFT, -1, FONT_SIZE + 1, color)
