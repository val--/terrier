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
