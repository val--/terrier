extends PanelContainer
## The card beside the room laid out in the planning view: how large it is and how much ground is left over it, whether it can be and what it takes, its
## access, and the buttons that order it, drop it or cancel it. The same as the section's (section_view.gd), which stays beside it for now.
## Of stairs it says how far they go, and has the same buttons but for the access: it stands for their tag there (stairs_tag.gd).
## main.gd says where the room is each frame (follow), and acts on its signals. Under the pointer it takes the click; not while a grip is pulled over it.

signal access_chosen(kind: String)
## Stairs: up to the open air, from the nearest place they can go up from.
signal surfaced
signal ordered
signal fitted
signal dropped
signal called_off

const HudStyle := preload("res://hud_style.gd")
const Plate := preload("res://plate.gd")
const SectionView := preload("res://section_view.gd")
const TONES := preload("res://room_tags.gd").TONES
const PALE := HudStyle.PALE
const WIDE := 334.0
## Between it and the room, and round what it keeps clear of, in pixels.
const OFF := 22.0
const CLEAR := 6.0

var _panel: Plate = HudStyle.panel(Vector2(11.0, 9.0))
var _title: Label
var _verdict: Label
var _kinds := {}
var _access: Control
var _surface: Button
var _order: Button
var _drop: Button
var _cancel: Button
var _said := []
var _fits := false
## The side of the room it is on, and how far along it, kept while there is room for it there: its buttons do not run from the pointer.
var _side := 0
var _step := 0.0
## The room and the view it was put for: while they are the same it does not move, unless it comes to cover something.
var _put_for := []


func _init() -> void:
	visible = false
	_panel.tinge = 0.05
	add_theme_stylebox_override("panel", _panel)
	var lines := VBoxContainer.new()
	lines.add_theme_constant_override("separation", 6)
	add_child(lines)
	_title = _line(lines, 18, PALE)
	HudStyle.title(_title, 18)
	_verdict = _line(lines, 14, PALE)
	var kinds := _row(lines)
	_access = kinds
	for kind: String in ["", "stairs", "spiral"]:
		_kinds[kind] = _button(kinds, func(): access_chosen.emit(kind))
	_kinds["stairs"].text = "Stairs"
	_kinds["spiral"].text = "Spiral"
	_surface = _button(lines, func(): surfaced.emit())
	_surface.text = "▲  Up to the surface   Home"
	_paint(_surface, HudStyle.GOLD)
	var does := _row(lines)
	_order = _button(does, func(): (fitted if _fits else ordered).emit())
	_drop = _button(does, func(): dropped.emit())
	_cancel = _button(does, func(): called_off.emit())
	_paint(_cancel, TONES.bad)


## Each frame: `room` (room_layout.gd _check_room; empty: none), its access asked for, where it is on the screen, where the card may be and what it keeps clear
## of, and what it had better not hide (`better`); `held`: something is pulled, the card stays where it is and lets the mouse through; `view`: how
## the camera looks.
func follow(room: Dictionary, asked: String, frame: Rect2, inside: Rect2, taken: Array, better: Array, held: bool, view: Variant) -> void:
	var shown: bool = not room.is_empty() and frame.has_area()
	mouse_filter = MOUSE_FILTER_IGNORE if held else MOUSE_FILTER_STOP
	for button: Button in _kinds.values() + [_surface, _order, _drop, _cancel]:
		button.mouse_filter = mouse_filter
	if shown:
		_tell(room, asked)
		reset_size()
		var put_for := [room.low, room.high, view, inside]
		var here := Rect2(position, size).grow(CLEAR)
		var stays: bool = visible and put_for == _put_for and not here.intersects(frame) and not (taken + better).any(func(r: Rect2) -> bool: return here.intersects(r))
		if not visible or not held and not stays:
			_place(frame, inside, taken, better)
			_put_for = put_for
	visible = shown


func _tell(room: Dictionary, asked: String) -> void:
	var said := [room.low, room.high, room.over, room.ok, room.as_is, room.verdict, room.tone, room.ordered, room.tall, room.down, room.mends, room.entry.is_empty(), room.get("no_entry"), asked, room.get("label"), room.laid.is_empty(), room.get("buried")]
	if said == _said:
		return
	_said = said
	var size_of: Vector3i = room.high - room.low + Vector3i.ONE
	_title.text = "%d × %d, %d %s" % [size_of.x, size_of.z, size_of.y, "levels" if room.well else "high"]
	if room.over > 0:
		_title.text += "   ·   ground above: %d" % room.over
	var stairs: bool = room.has("stairs")
	if stairs:
		_title.text = room.label
	_access.visible = not stairs
	_surface.visible = room.get("buried", false)
	var them := "them" if stairs else "it"
	_cancel.text = "Cancel " + them
	var tone: Color = TONES[room.tone]
	_panel.tone = tone
	queue_redraw()
	_verdict.text = room.verdict
	_verdict.add_theme_color_override("font_color", tone.lightened(0.35))
	_kinds[""].text = "Ladder" if size_of.y > 2 else "Automatic"
	for kind: String in _kinds:
		_paint(_kinds[kind], Color.TRANSPARENT, kind == asked)
	var can: bool = room.ok and not room.as_is
	_fits = not can and not room.as_is and room.tall > 0
	_order.text = SectionView.order_text(room) + ("   Enter" if can or _fits else "")
	_order.disabled = not can and not _fits
	_paint(_order, TONES.good if can else TONES.wait if _fits else Color.TRANSPARENT)
	_order.visible = not room.as_is  # nothing to order
	var stays: bool = room.as_is or room.ordered >= 0 and not stairs
	_drop.text = "Close" if stays else "Drop %s   Esc" % them
	_paint(_drop, Color.TRANSPARENT if stays else TONES.bad)
	_cancel.visible = room.ordered >= 0


## Beside the room, right, left, over or under it, where it covers nothing; else where it covers the least.
func _place(frame: Rect2, inside: Rect2, taken: Array, better: Array) -> void:
	var middle := frame.get_center() - size / 2.0
	var spots: Array[Vector2] = [Vector2(frame.end.x + OFF, middle.y), Vector2(frame.position.x - OFF - size.x, middle.y),
		Vector2(middle.x, frame.position.y - OFF - size.y), Vector2(middle.x, frame.end.y + OFF)]
	var most := (inside.end - size).max(inside.position)
	var best := position
	var least := INF
	var from := _side
	for step: float in [_step, 0.0, -0.6, 0.6, -1.2, 1.2, -1.8, 1.8]:
		for i in 4:
			var side: int = (from + i) % 4
			var by := size * step * (Vector2.DOWN if side < 2 else Vector2.RIGHT)
			var at := (spots[side] + by).clamp(inside.position, most)
			var covers := _covers(Rect2(at, size).grow(CLEAR), frame, taken, better)
			if covers < least - 1.0:
				least = covers
				best = at
				_side = side
				_step = step
				if covers <= 0.0:
					position = at.round()
					return
	# Nowhere beside it: anywhere it hides less.
	for i in 63:
		var at := inside.position + (most - inside.position) * Vector2(i % 9, i / 9) / Vector2(8.0, 6.0)
		var covers := _covers(Rect2(at, size).grow(CLEAR), frame, taken, better)
		if covers < least * 0.8:
			least = covers
			best = at
	position = best.round()


## How much a card at `place` would hide, in square pixels, what it must not hide counted more.
static func _covers(place: Rect2, frame: Rect2, taken: Array, better: Array) -> float:
	var covers := place.intersection(frame).get_area()
	for other: Rect2 in taken:
		covers += place.intersection(other).get_area() * 4.0
	for other: Rect2 in better:
		covers += place.intersection(other).get_area() * 0.5
	return covers


func _line(on: Container, font_size: int, color: Color) -> Label:
	var label := Label.new()
	label.add_theme_font_size_override("font_size", font_size)
	label.add_theme_color_override("font_color", color)
	label.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	label.custom_minimum_size.x = WIDE
	label.mouse_filter = MOUSE_FILTER_IGNORE
	on.add_child(label)
	return label


func _row(on: Container) -> HBoxContainer:
	var row := HBoxContainer.new()
	row.mouse_filter = MOUSE_FILTER_IGNORE
	row.add_theme_constant_override("separation", 5)
	on.add_child(row)
	return row


func _button(on: Container, does: Callable) -> Button:
	var button := Button.new()
	button.focus_mode = FOCUS_NONE  # Space and Enter are the game's
	button.size_flags_horizontal = SIZE_EXPAND_FILL
	button.mouse_default_cursor_shape = CURSOR_POINTING_HAND
	button.add_theme_font_size_override("font_size", 14)
	button.add_theme_color_override("font_color", PALE)
	button.add_theme_color_override("font_hover_color", Color.WHITE)
	button.add_theme_color_override("font_disabled_color", HudStyle.MUTED)
	button.pressed.connect(does)
	on.add_child(button)
	return button


## `tint`: the colour of what it does; `on`: the choice made, it glows as the tool in hand.
func _paint(button: Button, tint: Color, on := false) -> void:
	for state in ["normal", "hover", "pressed", "disabled"]:
		button.add_theme_stylebox_override(state, HudStyle.toned_key("pressed" if on else state, tint, Vector2(8.0, 4.0)))
	for state in ["font_color", "font_hover_color", "font_pressed_color"]:
		button.add_theme_color_override(state, HudStyle.INK if on or state == "font_pressed_color" else PALE)
