extends Control
## The whole colony from the side, in 3D under the mini-map, but while a room is laid out, whose section takes its place: all that is dug in it
## however far before or behind (`TerrierSim.side_view`), over the ground of the row the 3D view looks at, the levels' numbers on its left and
## the level shown lit. It looks to the quarter nearest the 3D view's, so left and right are the same in both, with their letters at its top
## corners; an eye shows where the 3D view is seen from. It is at the mini-map's scale. A click goes to the level pointed at, and to the room or
## the way there if there is one (`picked`); the wheel goes a level up or down (`stepped`).

## A level clicked, and the cell x, z of what is dug there; (-1, -1) for none.
signal picked(level: int, at: Vector2i)
signal stepped(by: int)

const TITLE := 24.0
const PAD := 6.0
## The numbers' column, left of the picture.
const NUMBERS := 42.0
## Pixels a level has at most, and at least for the view to be shown.
const TALLEST := 12.0
const LEAST := 2.5
const NUMBER_EVERY := 5
const FONT_SIZE := 13
## Seconds between two pictures as the view moves, and when only the ground or the orders changed: all of the world is looked through for that.
const LOOK_EVERY := 0.25
const LOOK_AGAIN := 1.0
const HudStyle := preload("res://hud_style.gd")
const TEXT := Color("f4f1ea")
const NUMBER := Color(0.66, 0.69, 0.74)
const MARKER := Color(1, 1, 1)
const DWARF := 5.0
## By the quarter looked to, clockwise from the north: its name, the letters on its left and right, and the way its right goes.
const QUARTERS := ["north", "east", "south", "west"]
const ENDS := [["W", "E"], ["N", "S"], ["E", "W"], ["S", "N"]]
const RIGHTS: Array[Vector3] = [Vector3.RIGHT, Vector3.BACK, Vector3.LEFT, Vector3.FORWARD]
## Degrees the 3D view turns off the quarter shown before another is: past the corner, so that seen from a corner it does not waver.
const TURN_AT := 50.0
const SIGHT := Color(1.0, 0.92, 0.6)
## Pixels from the eye to what it looks at, seen straight from the side, and half of what its sight takes there, seen straight on.
const EYE_FAR := 120.0
const SIGHT_HALF := 56.0
const EYE := 12.0
## What a cell shows, in the order of `side::Seen` (side.rs): sky, ground farther off, grass, dirt, rock, dug, a ladder or stairs, to dig.
const PALETTE: PackedColorArray = [Color("80aacc"), Color("8fa79c"), Color("5c963e"), Color("7a5638"), Color("62656e"), Color("1c1a20"),
	Color("cda55f"), Color("d9701f")]

var sim: TerrierSim
## The quarter looked to, in quarters of a turn clockwise from the north.
var turn := 0
## Where the 3D view looks at, and how it is turned; and the pixels a cell has across, the mini-map's.
var _centre := Vector3.ZERO
var _turned := Basis.IDENTITY
var _across := 8.0
## The level shown, -1 for none: the whole world is.
var _level := -1
## The level pointed at, -1 for none.
var _pointed := -1
var _panel := HudStyle.panel()
var _picture: ImageTexture
var _seen := []
var _wait := 0.0
## What it was last drawn for: all `_draw` shows but its own size, which has it drawn anew by itself, and the levels' names
## (`level_zero`), which change only with a new scene or the world's height, `size_of`.
var _drawn := []
## Where each dwarf goes, and the size of the view they were worked out for.
var _spots := PackedVector2Array()
var _spots_size := Vector2.ZERO


## The least it is shown at.
func least_height() -> float:
	return ceilf(LEAST * sim.world_size().y) + TITLE + PAD


func _init(of: TerrierSim, panel_color: Color) -> void:
	sim = of
	texture_filter = CanvasItem.TEXTURE_FILTER_NEAREST
	clip_contents = true
	_panel.bg_color = panel_color
	mouse_exited.connect(func(): _pointed = -1)


## How high it is in `room` pixels, 0 when they are too few; `wanted` high when it was pulled so (0: as high as is of use).
func height_in(room: float, wanted := 0.0) -> float:
	var levels := sim.world_size().y
	var each := floorf(room - TITLE - PAD) / levels
	each = minf(each, TALLEST if wanted <= 0.0 else maxf((wanted - TITLE - PAD) / levels, LEAST))
	return 0.0 if each < LEAST else floorf(each * levels + 0.01) + TITLE + PAD


## Shows the world round `centre`, looked at as `turned` (the camera's), `across` pixels a cell, `level` lit (-1: none); looks at the ground again
## when `stamp` changed.
func follow(delta: float, centre: Vector3, turned: Basis, across: float, level: int, stamp: Array) -> void:
	_centre = centre
	_turned = turned
	_across = across
	_level = level
	_wait -= delta
	var heading := rad_to_deg(atan2(turned.x.z, turned.x.x))  # of its right from the east, so of itself from the north
	var turn_was := turn
	if absf(wrapf(heading - 90.0 * turn, -180.0, 180.0)) > TURN_AT:
		turn = posmod(roundi(heading / 90.0), 4)
	var size_of := sim.world_size()
	var at := Vector2i(clampi(floori(centre.x), 0, size_of.x - 1), clampi(floori(centre.z), 0, size_of.z - 1))
	var seen := [size_of, turn, at.y if turn % 2 == 0 else at.x, stamp]
	var moved := _picture == null or seen.slice(0, 3) != _seen.slice(0, 3)
	if seen != _seen and (_wait <= (0.0 if not moved else LOOK_AGAIN - LOOK_EVERY) or _picture == null or turn != turn_was):
		_seen = seen
		_wait = LOOK_AGAIN
		var image := Image.create_from_data(_wide(), size_of.y, false, Image.FORMAT_RGB8, sim.side_view(turn, at, PALETTE))
		if _picture == null or Vector2i(_picture.get_size()) != image.get_size():
			_picture = ImageTexture.create_from_image(image)
		else:
			_picture.update(image)
	_spots = _dwarf_spots()
	_spots_size = size
	var drawn := [_centre, _turned, _across, _level, _pointed, turn, size_of, _picture, _spots]
	if drawn != _drawn:
		_drawn = drawn
		queue_redraw()


## Where each dwarf goes, on a whole pixel: his steps between two of them show nothing.
func _dwarf_spots() -> PackedVector2Array:
	# As `place_of` has it, what is the same for all worked out once.
	var spots := PackedVector2Array()
	var right := RIGHTS[turn]
	var from := 0.0 if turn < 2 else float(_wide())
	var middle := _column(_centre)
	var foot := _shown().end.y
	var each := _each()
	for i in sim.dwarf_count():
		var at := sim.dwarf_position(i) + Vector3(0.0, 0.5, 0.0)
		spots.append(Vector2(size.x / 2.0 + (at.dot(right) + from - middle) * _across, foot - at.y * each).round())
	return spots


## How many columns the world has from this side.
func _wide() -> int:
	return sim.world_size().x if turn % 2 == 0 else sim.world_size().z


## How far the point `at` of the world is from its left edge, seen from this side, in cells.
func _column(at: Vector3) -> float:
	var along := at.dot(RIGHTS[turn])
	return along if turn < 2 else along + _wide()


## Where the picture goes.
func _shown() -> Rect2:
	return Rect2(NUMBERS, TITLE, size.x - NUMBERS - PAD, size.y - TITLE - PAD)


func _each() -> float:
	return _shown().size.y / sim.world_size().y


## Where the point `at` of the world is in the view.
func place_of(at: Vector3) -> Vector2:
	return _spot(_column(at), at.y)


func _spot(column: float, y: float) -> Vector2:
	return Vector2(size.x / 2.0 + (column - _column(_centre)) * _across, _shown().end.y - y * _each())


## The cell at `at`, pixels in the view: its column and its level; (-1, -1) out of the levels.
func cell_at(at: Vector2) -> Vector2i:
	if at.y < TITLE or at.y >= _shown().end.y:
		return -Vector2i.ONE
	return Vector2i(floori((at.x - size.x / 2.0) / _across + _column(_centre)), floori((_shown().end.y - at.y) / _each()))


func _draw() -> void:
	draw_style_box(_panel, Rect2(Vector2.ZERO, size))
	var shown := _shown()
	var levels := sim.world_size().y
	var middle := _column(_centre)
	var from := clampf((shown.position.x - size.x / 2.0) / _across + middle, 0.0, _wide())
	var to := clampf((shown.end.x - size.x / 2.0) / _across + middle, 0.0, _wide())
	if _picture != null and to > from:
		draw_texture_rect_region(_picture, Rect2(_spot(from, levels), Vector2((to - from) * _across, shown.size.y)),
			Rect2(from, 0.0, to - from, levels))
	var spots := _spots if _spots_size == size else _dwarf_spots()
	for i in spots.size():
		var spot := spots[i]
		if spot.x > shown.position.x + DWARF and spot.x < shown.end.x - DWARF:
			var box := Rect2(spot - Vector2.ONE * floorf(DWARF / 2.0), Vector2.ONE * DWARF)
			draw_rect(box.grow(1.0), Color.BLACK)
			draw_rect(box, TerrierSlice.dwarf_color(i))
	if _pointed >= 0 and _pointed != _level:
		draw_rect(_band(_pointed), Color(MARKER, 0.3))
	if _level >= 0:
		draw_rect(_band(_level), Color(MARKER, 0.22))
		draw_rect(_band(_level).grow(1.0), MARKER, false, 1.0)
	_draw_eye(shown)
	var font := get_theme_default_font()
	var told := _pointed if _pointed >= 0 else _level
	var zero := sim.level_zero()
	for l in range(posmod(zero, NUMBER_EVERY), levels, NUMBER_EVERY):
		if absf(_mid(l) - _mid(told)) >= FONT_SIZE + 1.0 and (_level < 0 or absf(_mid(l) - _mid(_level)) >= FONT_SIZE + 1.0) \
				and _mid(l) > TITLE + 2.0:
			_number(font, l, FONT_SIZE - 1, NUMBER)
	if _level >= 0 and (told == _level or absf(_mid(told) - _mid(_level)) >= FONT_SIZE + 3.0):
		_tab(font, _level, MARKER, Color.BLACK)
	if _pointed >= 0 and _pointed != _level:
		_tab(font, _pointed, NUMBER, Color.BLACK)
	draw_string(font, Vector2(8.0, 17.0), "Side view, looking " + QUARTERS[turn], HORIZONTAL_ALIGNMENT_LEFT, -1.0, FONT_SIZE, TEXT)
	for end in 2:
		var at := Vector2(shown.position.x + 6.0 if end == 0 else shown.end.x - 18.0, shown.position.y + 17.0)
		draw_string_outline(font, at, ENDS[turn][end], HORIZONTAL_ALIGNMENT_LEFT, -1.0, FONT_SIZE + 2, 5, Color(0, 0, 0, 0.7))
		draw_string(font, at, ENDS[turn][end], HORIZONTAL_ALIGNMENT_LEFT, -1.0, FONT_SIZE + 2, TEXT)
	if _pointed >= 0:
		draw_string(font, Vector2(size.x / 2.0, 17.0), "Click: level %s" % sim.level_name(_pointed), HORIZONTAL_ALIGNMENT_RIGHT,
			size.x / 2.0 - 10.0, FONT_SIZE, TEXT)


## An eye where the 3D view is seen from, and its sight down to what it looks at: right over it when they look the same way, aside when the 3D
## view is seen from a corner.
func _draw_eye(shown: Rect2) -> void:
	var to := place_of(Vector3(_centre.x, _level + 0.5 if _level >= 0 else _centre.y, _centre.z))
	var way := Vector2(_turned.z.dot(RIGHTS[turn]), -_turned.z.y)
	# Kept in the picture: near its top the eye comes nearer.
	var far := minf(EYE_FAR, (to.y - shown.position.y - EYE) / maxf(-way.y, 0.01))
	if far < EYE:
		return
	var eye := to + way * far
	var half := Vector2(SIGHT_HALF * absf(_turned.x.dot(RIGHTS[turn])) * far / EYE_FAR + 4.0, 0.0)
	draw_colored_polygon([eye, to + half, to - half], Color(SIGHT, 0.22))
	draw_line(eye, to + half, Color(SIGHT, 0.85), 1.5, true)
	draw_line(eye, to - half, Color(SIGHT, 0.85), 1.5, true)
	var rim := PackedVector2Array()
	for i in 25:
		var angle := TAU * i / 24.0
		rim.append(eye + Vector2(cos(angle), sin(angle) * 0.62 * (1.0 - 0.35 * pow(absf(cos(angle)), 3.0))) * EYE)
	draw_colored_polygon(rim, Color.WHITE)
	draw_polyline(rim, _panel.bg_color, 2.0, true)
	draw_circle(eye, EYE * 0.38, Color("2f6fb0"))
	draw_circle(eye, EYE * 0.18, Color.BLACK)


func _band(l: int) -> Rect2:
	return Rect2(NUMBERS, _shown().end.y - (l + 1) * _each(), _shown().size.x, _each())


func _mid(l: int) -> float:
	return _shown().end.y - (l + 0.5) * _each()


## Level `l`'s number on a tab of its own.
func _tab(font: Font, l: int, back: Color, ink: Color) -> void:
	draw_rect(Rect2(4.0, _baseline(l) - FONT_SIZE, NUMBERS - 6.0, FONT_SIZE + 4.0), back)
	_number(font, l, FONT_SIZE, ink)


func _number(font: Font, l: int, font_size: int, color: Color) -> void:
	draw_string(font, Vector2(4.0, _baseline(l)), sim.level_name(l), HORIZONTAL_ALIGNMENT_RIGHT, NUMBERS - 11.0, font_size, color)


## Of level `l`'s number, kept in the view at both ends.
func _baseline(l: int) -> float:
	return clampf(_mid(l) + 5.0, TITLE + FONT_SIZE - 2.0, size.y - 6.0)


func _gui_input(event: InputEvent) -> void:
	if event is InputEventMouse:
		_pointed = cell_at(event.position).y
	if event is InputEventMouseButton and event.pressed:
		match event.button_index:
			MOUSE_BUTTON_LEFT:
				var cell := cell_at(event.position)
				if cell.y >= 0:
					picked.emit(cell.y, sim.side_place(turn, cell, Vector2i(floori(_centre.x), floori(_centre.z))))
			MOUSE_BUTTON_WHEEL_UP: stepped.emit(1)
			MOUSE_BUTTON_WHEEL_DOWN: stepped.emit(-1)
	accept_event()  # the 3D view under it neither zooms, pans nor takes an order
