extends PanelContainer
## Who is in the colony and how he is, left under the level: a row per dwarf, his colour (the maps'), his name, what he does, or what he
## lacks when something is wrong. A click on a row goes to him (`picked`). As many rows as `room` pixels hold: when there are more dwarves,
## the one followed and those who are worst come first, and the last line says how many more there are.

signal picked(index: int)

const HudStyle := preload("res://hud_style.gd")
const WIDTH := 264.0
const ROW := 24.0
const NAME := 66.0
const FONT_SIZE := 14
## Seconds between two looks at them.
const EVERY := 0.25
const WAIT := Color("ffc857")
const BAD := Color("ff6b5e")

var sim: TerrierSim
var _rows: Array[Button] = []
var _box: VBoxContainer
var _more: Label
var _wait := 0.0
## The dwarves in the order of their rows, when not all fit.
var _who := []


func _init(of: TerrierSim) -> void:
	sim = of
	add_theme_stylebox_override("panel", HudStyle.panel(Vector2(4.0, 4.0)))
	_box = VBoxContainer.new()
	_box.add_theme_constant_override("separation", 0)
	add_child(_box)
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


## Each frame: the rows that fit in `room` pixels, dwarf `followed` lit (-1: none).
func follow(real: float, room: float, followed: int) -> void:
	_wait -= real
	var all := sim.dwarf_count()
	var fit := maxi(floori((room - 10.0) / ROW), 0)
	var count := all if all <= fit else maxi(fit - 1, 0)
	visible = visible and count > 0
	if not visible:
		return
	while _rows.size() < count:
		_rows.append(_build_row(_rows.size()))
	if _wait > 0.0 and _box.get_meta("shown", []) == [count, all, followed]:
		return
	_wait = EVERY
	_box.set_meta("shown", [count, all, followed])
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
	_more.visible = count < all
	_more.text = "   and %d more" % (all - count)
	reset_size()


## The row of dwarf `i` (the shots click it).
func row(i: int) -> Button:
	return _rows[i]


func _build_row(i: int) -> Button:
	var button := Button.new()
	button.focus_mode = Control.FOCUS_NONE
	button.custom_minimum_size = Vector2(WIDTH, ROW)
	button.pressed.connect(func(): picked.emit(button.get_meta("who")))
	for state in ["normal", "hover", "pressed", "hover_pressed"]:
		var back := StyleBoxFlat.new()
		back.bg_color = Color(HudStyle.PALE, 0.14 if state != "normal" else 0.0)
		back.set_corner_radius_all(5)
		button.add_theme_stylebox_override(state, back)
	var dot := Panel.new()
	var round := StyleBoxFlat.new()
	button.set_meta("dot", round)
	round.set_corner_radius_all(5)
	dot.add_theme_stylebox_override("panel", round)
	dot.position = Vector2(8.0, 7.0)
	dot.size = Vector2(10.0, 10.0)
	dot.mouse_filter = Control.MOUSE_FILTER_IGNORE
	button.add_child(dot)
	button.set_meta("name", _label(button, 26.0, NAME))
	button.set_meta("state", _label(button, 26.0 + NAME + 6.0, WIDTH - NAME - 40.0))
	_box.add_child(button)
	_box.move_child(_more, -1)
	return button


func _label(button: Button, x: float, wide: float) -> Label:
	var label := Label.new()
	label.add_theme_font_size_override("font_size", FONT_SIZE)
	label.vertical_alignment = VERTICAL_ALIGNMENT_CENTER
	label.text_overrun_behavior = TextServer.OVERRUN_TRIM_ELLIPSIS
	label.clip_text = true
	label.mouse_filter = Control.MOUSE_FILTER_IGNORE
	button.add_child(label)
	label.position = Vector2(x, 0.0)
	label.size = Vector2(wide, ROW)
	return label


func _fill(button: Button, i: int, followed: bool) -> void:
	var needs: Dictionary = sim.dwarf_needs(i)
	var says := told(needs.text)
	var shows := [i, needs.name, says, followed]
	if button.get_meta("shows", []) == shows:
		return
	button.set_meta("shows", shows)
	button.set_meta("who", i)
	button.get_meta("dot").bg_color = TerrierSlice.dwarf_color(i)
	button.get_meta("name").text = needs.name
	button.get_meta("name").add_theme_color_override("font_color", Color(1, 0.86, 0.3) if followed else HudStyle.PALE)
	button.get_meta("state").text = says[0]
	button.get_meta("state").add_theme_color_override("font_color", says[1])
