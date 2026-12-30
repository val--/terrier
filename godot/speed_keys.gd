extends PanelContainer
## How fast time goes, beside the hour: pause, and once, twice or four times as fast (game_speed.gd). The one in use glows; while paused, the
## speed the game goes on at keeps a gold name. `picked` gives the speed clicked, 0 for the pause.

signal picked(speed: float)

const HudStyle := preload("res://hud_style.gd")
const SPEEDS := [0.0, 1.0, 2.0, 4.0]
const TIPS := ["Pause (Space)", "Normal speed", "Twice as fast", "Four times as fast"]
const KEY := Vector2(32.0, 22.0)

var keys: Array[Button] = []
var _shown := []


func _init() -> void:
	add_theme_stylebox_override("panel", HudStyle.panel(Vector2(4.0, 2.0)))
	mouse_filter = Control.MOUSE_FILTER_STOP
	var row := HBoxContainer.new()
	row.add_theme_constant_override("separation", 4)
	add_child(row)
	for i in SPEEDS.size():
		var key := Button.new()
		key.text = "" if i == 0 else "%d×" % SPEEDS[i]
		key.tooltip_text = TIPS[i]
		key.custom_minimum_size = KEY
		key.toggle_mode = true
		key.focus_mode = Control.FOCUS_NONE  # Space pauses, it does not press it
		HudStyle.title(key, 14, HudStyle.PALE)
		for state in ["normal", "hover", "pressed", "hover_pressed"]:
			key.add_theme_stylebox_override(state, HudStyle.key("pressed" if state == "hover_pressed" else state, Vector2(4.0, 0.0)))
		for state in ["font_pressed_color", "font_hover_pressed_color"]:
			key.add_theme_color_override(state, HudStyle.INK)
		key.pressed.connect(func():
			_shown = []  # the click has pressed it, whatever comes of it
			picked.emit(SPEEDS[i]))
		row.add_child(key)
		keys.append(key)
	keys[0].draw.connect(_draw_pause)


## The keyboard's keys for it, for the tips.
func name_keys(slower: String, faster: String) -> void:
	for i in range(1, keys.size()):
		keys[i].tooltip_text = "%s (%s  slower, %s  faster)" % [TIPS[i], slower, faster]


## Shows the `speed` in use, and the one the game goes on at after a pause.
func follow(speed: float, after: float) -> void:
	if _shown == [speed, after]:
		return
	_shown = [speed, after]
	for i in keys.size():
		keys[i].set_pressed_no_signal(SPEEDS[i] == speed)
		var waits: bool = speed == 0.0 and i > 0 and SPEEDS[i] == after
		keys[i].add_theme_color_override("font_color", HudStyle.GOLD if waits else HudStyle.PALE if speed > 0.0 else HudStyle.MUTED)
	keys[0].queue_redraw()


## Two bars, no letter of the font is sure to have them.
func _draw_pause() -> void:
	var key := keys[0]
	var ink := HudStyle.INK if key.button_pressed else HudStyle.PALE
	for x in [-5.0, 1.5]:
		key.draw_rect(Rect2((key.size / 2.0).floor() + Vector2(x, -5.0), Vector2(3.5, 10.0)), ink)
