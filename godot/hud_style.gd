extends RefCounted
## The one look of the HUD, over the 3D view: a dwarves' forge. Plates of iron edged with gold (plate.gd), titles in a carved face, what is
## in hand glowing. Long lines keep the plain font: they are read, not looked at.

const Plate := preload("res://plate.gd")
const UiKit := preload("res://creator/ui_kit.gd")
const BACK := Color("24272d")
const PALE := Color("f6ecd2")
const MUTED := Color("c9bfa8")
const GOLD := Color("f0cd86")
const INK := Color("2b0d02")

static var _title: Font
static var _plates := {}


## A plate with `margin` round what is on it.
static func panel(margin := Vector2(10.0, 5.0), alpha := 1.0) -> Plate:
	var plate := Plate.new()
	plate.bg_color = Color(BACK, alpha)
	plate.content_margin_left = margin.x + 2.0
	plate.content_margin_right = margin.x + 2.0
	plate.content_margin_top = margin.y + 1.0
	plate.content_margin_bottom = margin.y + 1.0
	return plate


## A small plate to press, for the button's state `state`.
static func key(state: String, margin := Vector2(7.0, 1.0)) -> Plate:
	var plate := panel(margin)
	plate.cut = 5.0
	plate.edge = 1.5
	plate.bg_color = BACK.lightened(0.05 if state == "normal" else 0.16)
	plate.lit = state == "pressed"
	plate.dim = state == "disabled"
	return plate


## The same, in the colour of what it does.
static func toned_key(state: String, tone: Color, margin := Vector2(7.0, 1.0)) -> Plate:
	var plate := key(state, margin)
	plate.tone = tone
	return plate


## A plate drawn by hand over the view, `tone` its edge and what it says; kept from one frame to the next.
static func label_plate(tone: Color, state := "normal") -> Plate:
	var known := [tone, state]
	if not _plates.has(known):
		var plate := toned_key(state, tone)
		if state == "normal":
			plate.bg_color = BACK
			plate.tinge = 0.05
		_plates[known] = plate
	return _plates[known]


## A question asked over the game, `box`, in the look of the rest.
static func dress_dialog(box: AcceptDialog) -> void:
	box.theme = theme()
	box.get_label().horizontal_alignment = HORIZONTAL_ALIGNMENT_CENTER
	var border := panel(Vector2.ZERO)
	border.expand_top = 34.0
	border.expand = 8.0
	box.transparent_bg = true  # its border is all its plate
	border.trim = true
	for state in ["embedded_border", "embedded_unfocused_border"]:
		box.add_theme_stylebox_override(state, border)
	var room := StyleBoxEmpty.new()
	room.set_content_margin_all(18.0)
	box.add_theme_stylebox_override("panel", room)
	box.add_theme_font_override("title_font", title_font())
	box.add_theme_font_size_override("title_font_size", 18)
	box.add_theme_color_override("title_color", GOLD)


## The face of the titles, names and keys: one of the system's, with bold serifs.
static func title_font() -> Font:
	if _title == null:
		var face := SystemFont.new()
		face.font_names = PackedStringArray(["Palatino Linotype", "Palatino", "Book Antiqua", "URW Palladio L", "Georgia", "serif"])
		face.font_weight = 700
		face.fallbacks = [ThemeDB.fallback_font]
		_title = face
	return _title


static func title(label: Control, font_size: int, color := GOLD) -> void:
	label.add_theme_font_override("font", title_font())
	label.add_theme_font_size_override("font_size", font_size)
	label.add_theme_color_override("font_color", color)


## The creator's theme (its rows, sliders and swatches), its buttons made plates.
static func theme() -> Theme:
	var t := UiKit.make_theme()
	for type in ["Button", "OptionButton"]:
		for state in ["normal", "hover", "pressed", "hover_pressed", "disabled"]:
			t.set_stylebox(state, type, key(state if state != "hover_pressed" else "pressed", Vector2(8.0, 4.0)))
	for type in ["Label", "CheckBox", "Button", "OptionButton", "LineEdit", "PopupMenu"]:
		t.set_color("font_color", type, PALE)
	t.set_stylebox("panel", "TooltipPanel", panel(Vector2(8.0, 3.0)))
	t.set_stylebox("panel", "PopupMenu", panel(Vector2(6.0, 6.0)))
	return t
