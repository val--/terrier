extends PanelContainer
## Who is in the colony and how he is, left under the level: a row per dwarf, his face ringed in his colour (the maps'), his name, what he
## does, or what he lacks when something is wrong. The rows are high while all of them fit, else a line each. A click on a row goes to him (`picked`). As many rows as `room` pixels hold: when there are more dwarves,
## the one followed and those who are worst come first, and the others are under them, a small face each (`split`): the pointer on one says who he is and
## what he does, a click goes to him too.

signal picked(index: int)

const HudStyle := preload("res://hud_style.gd")
const Plate := preload("res://plate.gd")
const WIDTH := 264.0
const ROW := 26.0
const TALL := 48.0
const NAME := 66.0
## Small faces side by side, and how wide each is.
const ACROSS := 9
const SMALL := 29.0
const FONT_SIZE := 14
const NAME_SIZE := 17
## Seconds between two looks at them.
const EVERY := 0.25
const WAIT := Color("ffc857")
const BAD := Color("ff6b5e")

var sim: TerrierSim
## `faces.call(index) -> Texture2D`, null while it is not drawn (portraits.gd).
var faces: Callable
var _tall := false
var _rows: Array[Button] = []
var _box: VBoxContainer
## The small faces, and how many dwarves have not even that (a colony of hundreds).
var _small: Array[Button] = []
var _faces: GridContainer
var _more: Label
var _wait := 0.0
## The dwarves in the order of their rows, when not all fit.
var _who := []


func _init(of: TerrierSim, faces_of: Callable) -> void:
	sim = of
	faces = faces_of
	add_theme_stylebox_override("panel", HudStyle.panel(Vector2(4.0, 4.0)))
	_box = VBoxContainer.new()
	_box.add_theme_constant_override("separation", 0)
	add_child(_box)
	_faces = GridContainer.new()
	_faces.columns = ACROSS
	for gap in ["h_separation", "v_separation"]:
		_faces.add_theme_constant_override(gap, 0)
	_box.add_child(_faces)
	_more = Label.new()
	_more.add_theme_font_size_override("font_size", FONT_SIZE - 1)
	_more.add_theme_color_override("font_color", HudStyle.MUTED)
	_box.add_child(_more)


## What the row says of a dwarf's line (TerrierSim.dwarf_needs `text`: "why (detail); need, detail"), and in which colour.
static func told(line: String) -> Array:
	var parts := line.split("; ")
	if parts.size() > 1 and not ["eating", "sleeping", "going to eat", "going to sleep"].has(parts[0]):  # seen to
		var need := parts[-1].get_slice(",", 0)
		return [need, BAD if need.begins_with("very") or need in ["starving", "exhausted"] else WAIT]
	return [parts[0].replace("idle, no task he can reach", "idle, nothing in reach").replace("going to fetch", "fetching").replace(" for the stockpile", "").replace(" to the stockpile", "").get_slice(" (", 0).get_slice(": ", 0), HudStyle.MUTED]


## How many of `all` dwarves have a row and how many a small face, in `lines` lines: as many rows as leave a face to all the others.
static func split(all: int, lines: int) -> Vector2i:
	if all <= lines:
		return Vector2i(all, 0)
	var faces := ceili(float(all - lines) / (ACROSS - 1))
	if faces <= lines:
		return Vector2i(lines - faces, all - lines + faces)
	return Vector2i(0, maxi(lines - 1, 0) * ACROSS)  # the last line says how many more


## Each frame: the rows that fit in `room` pixels, dwarf `followed` lit (-1: none).
func follow(real: float, room: float, followed: int) -> void:
	_wait -= real
	var all := sim.dwarf_count()
	_tall = all * TALL <= room - 12.0
	var fit := all if _tall else maxi(floori((room - 12.0) / ROW), 0)
	var parts := split(all, fit)
	var count := parts.x
	visible = visible and count + parts.y > 0
	if not visible:
		return
	while _rows.size() < count:
		_rows.append(_build_row(_box))
		_box.move_child(_rows[-1], _rows.size() - 1)
	while _small.size() < parts.y:
		_small.append(_build_row(_faces))
	if _wait > 0.0 and _box.get_meta("shown", []) == [count, all, followed, _tall]:
		return
	_wait = EVERY
	_box.set_meta("shown", [count, all, followed, _tall])
	var who := range(all)
	if count < all and not get_global_rect().has_point(get_global_mouse_position()):  # a row does not leave the pointer
		var worst := {}
		for i: int in who:
			worst[i] = 3 if i == followed else [HudStyle.MUTED, WAIT, BAD].find(told(sim.dwarf_needs(i).text)[1])
		who.sort_custom(func(a: int, b: int) -> bool: return worst[a] > worst[b] or worst[a] == worst[b] and a < b)
		_who = who
	elif count < all and _who.size() == all:
		who = _who
	for i in _rows.size():
		_rows[i].visible = i < count
		if i < count:
			_fill(_rows[i], who[i], who[i] == followed)
	for i in _small.size():
		_small[i].visible = i < parts.y
		if i < parts.y:
			_fill_small(_small[i], who[count + i], who[count + i] == followed)
	_faces.visible = parts.y > 0
	var left := all - count - parts.y
	_more.visible = left > 0
	_more.text = "   and %d more" % left
	reset_size()


## The row `i` lines down (the shots click it).
func row(i: int) -> Button:
	return _rows[i]


## The small face `i` after the rows (the shots click it).
func small(i: int) -> Button:
	return _small[i]


func _build_row(into: Container) -> Button:
	var button := Button.new()
	button.focus_mode = Control.FOCUS_NONE
	button.pressed.connect(func(): picked.emit(button.get_meta("who")))
	for state in ["normal", "hover", "pressed", "hover_pressed"]:
		var back := StyleBoxFlat.new()
		back.bg_color = Color(HudStyle.GOLD, 0.16 if state != "normal" else 0.0)
		back.set_corner_radius_all(5)
		button.add_theme_stylebox_override(state, back)
	button.draw.connect(_draw_face.bind(button))
	button.set_meta("name", _label(button))
	button.set_meta("state", _label(button))
	HudStyle.title(button.get_meta("name"), NAME_SIZE)
	into.add_child(button)
	return button


## His face in a brass ring, and round it his colour; his colour alone while it is not drawn.
func _draw_face(button: Button) -> void:
	var r := button.size.y / 2.0 - 2.0
	var at := Vector2(r + 5.0, button.size.y / 2.0)
	var who: int = button.get_meta("who", 0)
	button.draw_circle(at, r, Plate.SHADE, true, -1.0, true)
	button.draw_circle(at - Vector2.ONE * 0.5, r - 0.7, Plate.GOLD, true, -1.0, true)
	button.draw_circle(at, r - 1.5, TerrierSlice.dwarf_color(who), true, -1.0, true)
	var face: Texture2D = button.get_meta("face") if button.has_meta("face") else null
	if face != null:
		_draw_round(button, face, at, r)
	if button.has_meta("badge"):  # something is wrong with one who has no row to say it
		var corner := at + Vector2(r - 2.0, 2.0 - r)
		button.draw_circle(corner, 4.5, Plate.SHADE, true, -1.0, true)
		button.draw_circle(corner, 3.5, button.get_meta("badge"), true, -1.0, true)


func _draw_round(button: Button, face: Texture2D, at: Vector2, r: float) -> void:
	var rim := PackedVector2Array()
	var uvs := PackedVector2Array()
	for i in 32:
		var way := Vector2.from_angle(TAU * i / 32.0)
		rim.append(at + way * (r - (4.0 if _tall else 3.0)))
		uvs.append(Vector2(0.5, 0.5) + way * 0.5)
	button.draw_polygon(rim, PackedColorArray([Color.WHITE]), uvs, face)


func _label(button: Button) -> Label:
	var label := Label.new()
	label.add_theme_font_size_override("font_size", FONT_SIZE)
	label.vertical_alignment = VERTICAL_ALIGNMENT_CENTER
	label.text_overrun_behavior = TextServer.OVERRUN_TRIM_ELLIPSIS
	label.clip_text = true
	label.mouse_filter = Control.MOUSE_FILTER_IGNORE
	button.add_child(label)
	return label


## A small face: what its row would say comes with the pointer on it.
func _fill_small(button: Button, i: int, followed: bool) -> void:
	var needs: Dictionary = sim.dwarf_needs(i)
	var says := told(needs.text)
	var face: Texture2D = faces.call(i)
	var shows := [i, needs.name, says, followed, face]
	if button.get_meta("shows", []) == shows:
		return
	button.set_meta("shows", shows)
	button.set_meta("who", i)
	button.set_meta("face", face)
	if says[1] == HudStyle.MUTED:
		button.remove_meta("badge")
	else:
		button.set_meta("badge", says[1])
	button.custom_minimum_size = Vector2(SMALL, ROW)
	button.tooltip_text = "%s: %s" % [needs.name, says[0]]
	button.queue_redraw()


func _fill(button: Button, i: int, followed: bool) -> void:
	var needs: Dictionary = sim.dwarf_needs(i)
	var says := told(needs.text)
	var face: Texture2D = faces.call(i)
	var shows := [i, needs.name, says, followed, _tall, face]
	if button.get_meta("shows", []) == shows:
		return
	button.set_meta("shows", shows)
	button.set_meta("who", i)
	button.set_meta("face", face)
	button.queue_redraw()
	var high := TALL if _tall else ROW
	button.custom_minimum_size = Vector2(WIDTH, high)
	var x := high + 6.0
	var named: Label = button.get_meta("name")
	var state: Label = button.get_meta("state")
	named.position = Vector2(x, 1.0 if _tall else 0.0)
	named.size = Vector2(WIDTH - x if _tall else NAME, TALL * 0.55 if _tall else ROW)
	state.position = Vector2(x, TALL * 0.48) if _tall else Vector2(x + NAME + 6.0, 0.0)
	state.size = Vector2(WIDTH - state.position.x, TALL * 0.42 if _tall else ROW)
	button.get_meta("name").text = needs.name
	button.get_meta("name").add_theme_color_override("font_color", HudStyle.PALE if not followed else Color("ffb347"))
	button.get_meta("state").text = says[0]
	button.get_meta("state").add_theme_color_override("font_color", says[1])
