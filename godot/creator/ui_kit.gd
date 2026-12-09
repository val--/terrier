extends RefCounted
## The character creator's look: a soft theme in the game's HUD colours (cream text with a dark
## slate outline, warm yellow accent, see main.tscn), rounded panels, and the small widgets the
## creator repeats (section headers, colour swatches, badges).

const TEXT := Color(0.96, 0.95, 0.92)
const MUTED := Color(0.72, 0.76, 0.8)
const ACCENT := Color(1.0, 0.84, 0.48)
const PANEL := Color(0.13, 0.17, 0.22, 0.9)
const FIELD := Color(0.09, 0.12, 0.16, 0.95)
const BUTTON := Color(0.24, 0.3, 0.37)
const BUTTON_HOVER := Color(0.31, 0.38, 0.46)
const PLACEHOLDER := Color(0.98, 0.62, 0.32)
const SWATCH := 22


static func box(bg: Color, radius: int, margin := Vector2(10, 6), border := 0, border_color := Color.TRANSPARENT) -> StyleBoxFlat:
	var s := StyleBoxFlat.new()
	s.bg_color = bg
	s.set_corner_radius_all(radius)
	s.content_margin_left = margin.x
	s.content_margin_right = margin.x
	s.content_margin_top = margin.y
	s.content_margin_bottom = margin.y
	s.set_border_width_all(border)
	s.border_color = border_color
	s.anti_aliasing = true
	return s


static func make_theme() -> Theme:
	var t := Theme.new()
	t.default_font_size = 15
	var panel := box(PANEL, 16, Vector2(14, 12))
	panel.shadow_color = Color(0, 0, 0, 0.22)
	panel.shadow_size = 8
	t.set_stylebox("panel", "PanelContainer", panel)
	for type in ["Label", "CheckBox", "Button", "OptionButton", "LineEdit", "PopupMenu"]:
		t.set_color("font_color", type, TEXT)
	t.set_color("font_outline_color", "Label", Color(0.13, 0.17, 0.22, 0.85))
	for type in ["Button", "OptionButton"]:
		t.set_stylebox("normal", type, box(BUTTON, 10))
		t.set_stylebox("hover", type, box(BUTTON_HOVER, 10))
		t.set_stylebox("pressed", type, box(ACCENT, 10))
		t.set_stylebox("hover_pressed", type, box(ACCENT.lightened(0.15), 10))
		t.set_stylebox("disabled", type, box(BUTTON.darkened(0.3), 10))
		t.set_stylebox("focus", type, box(Color.TRANSPARENT, 10, Vector2(10, 6), 2, ACCENT.darkened(0.2)))
		t.set_color("font_hover_color", type, TEXT)
		t.set_color("font_pressed_color", type, Color(0.17, 0.14, 0.1))
		t.set_color("font_hover_pressed_color", type, Color(0.17, 0.14, 0.1))
		t.set_color("font_focus_color", type, TEXT)
		t.set_color("font_disabled_color", type, MUTED.darkened(0.3))
	t.set_stylebox("normal", "LineEdit", box(FIELD, 8))
	t.set_stylebox("focus", "LineEdit", box(Color.TRANSPARENT, 8, Vector2(10, 6), 2, ACCENT.darkened(0.2)))
	t.set_color("font_placeholder_color", "LineEdit", MUTED.darkened(0.2))
	t.set_stylebox("panel", "PopupMenu", box(Color(0.16, 0.2, 0.26), 10, Vector2(6, 6)))
	t.set_stylebox("hover", "PopupMenu", box(BUTTON_HOVER, 8))
	t.set_color("font_hover_color", "PopupMenu", TEXT)
	t.set_stylebox("slider", "HSlider", box(FIELD, 4, Vector2(0, 3)))
	t.set_stylebox("grabber_area", "HSlider", box(ACCENT.darkened(0.25), 4, Vector2(0, 3)))
	t.set_stylebox("grabber_area_highlight", "HSlider", box(ACCENT, 4, Vector2(0, 3)))
	t.set_stylebox("panel", "TooltipPanel", box(Color(0.1, 0.13, 0.17), 8))
	t.set_color("font_color", "TooltipLabel", TEXT)
	t.set_constant("separation", "VBoxContainer", 6)
	t.set_constant("separation", "HBoxContainer", 6)
	t.set_constant("h_separation", "HFlowContainer", 4)
	t.set_constant("v_separation", "HFlowContainer", 4)
	return t


static func header(text: String) -> Label:
	var l := Label.new()
	l.text = text.to_upper()
	l.add_theme_color_override("font_color", ACCENT)
	l.add_theme_font_size_override("font_size", 12)
	return l


static func muted(text: String, size := 13) -> Label:
	var l := Label.new()
	l.text = text
	l.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	l.add_theme_color_override("font_color", MUTED)
	l.add_theme_font_size_override("font_size", size)
	return l


static func badge(text: String, color: Color) -> PanelContainer:
	var p := PanelContainer.new()
	p.add_theme_stylebox_override("panel", box(color.darkened(0.55), 7, Vector2(6, 0), 1, color))
	var l := Label.new()
	l.text = text
	l.add_theme_color_override("font_color", color)
	l.add_theme_font_size_override("font_size", 11)
	p.add_child(l)
	p.size_flags_horizontal = Control.SIZE_SHRINK_BEGIN
	return p


static func button(text: String, on_press: Callable, tooltip := "") -> Button:
	var b := Button.new()
	b.text = text
	b.tooltip_text = tooltip
	b.focus_mode = Control.FOCUS_NONE
	b.pressed.connect(on_press)
	return b


## Round colour buttons for `palette` ([{name, colour}]), the first one standing for "no colour
## chosen" (`none_label`: the piece's default or the texture's own colour). `selected`: a colour
## or null. `on_pick(colour or null)`.
static func swatches(palette: Array, selected: Variant, none_label: String, on_pick: Callable) -> HFlowContainer:
	var row := HFlowContainer.new()
	var none := Button.new()
	none.custom_minimum_size = Vector2(SWATCH, SWATCH)
	none.focus_mode = Control.FOCUS_NONE
	none.tooltip_text = none_label
	none.text = "·"
	var none_sel := selected == null
	none.add_theme_stylebox_override("normal", box(BUTTON, SWATCH / 2, Vector2.ZERO, 2 if none_sel else 1, TEXT if none_sel else MUTED.darkened(0.3)))
	none.add_theme_stylebox_override("hover", box(BUTTON_HOVER, SWATCH / 2, Vector2.ZERO, 2, TEXT))
	none.add_theme_stylebox_override("pressed", box(BUTTON_HOVER, SWATCH / 2, Vector2.ZERO, 2, TEXT))
	none.pressed.connect(func(): on_pick.call(null))
	row.add_child(none)
	for e in palette:
		var c: Color = e.colour
		var sel: bool = selected != null and (selected as Color).is_equal_approx(c)
		var b := Button.new()
		b.custom_minimum_size = Vector2(SWATCH, SWATCH)
		b.focus_mode = Control.FOCUS_NONE
		b.tooltip_text = e.name
		b.add_theme_stylebox_override("normal", box(c, SWATCH / 2, Vector2.ZERO, 3 if sel else 1, TEXT if sel else c.darkened(0.35)))
		b.add_theme_stylebox_override("hover", box(c.lightened(0.12), SWATCH / 2, Vector2.ZERO, 2, TEXT))
		b.add_theme_stylebox_override("pressed", box(c, SWATCH / 2, Vector2.ZERO, 3, TEXT))
		b.pressed.connect(func(): on_pick.call(c))
		row.add_child(b)
	return row
