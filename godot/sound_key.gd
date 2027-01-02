extends PanelContainer
## How loud the game is, after the keys of its speed: a click goes from full to low, to none, and back (sounds.gd VOLUMES). The loudspeaker has
## as many waves as it is loud, and a cross when nothing is heard.

signal picked(volume: float)

const HudStyle := preload("res://hud_style.gd")
const Sounds := preload("res://sounds.gd")
const TIPS := ["Sound: full\nClick: low", "Sound: low\nClick: off", "Sound: off\nClick: full"]
const KEY := Vector2(32.0, 22.0)

var key := Button.new()
var _shown := 0


func _init() -> void:
	add_theme_stylebox_override("panel", HudStyle.panel(Vector2(4.0, 2.0)))
	mouse_filter = Control.MOUSE_FILTER_STOP
	key.custom_minimum_size = KEY
	key.focus_mode = Control.FOCUS_NONE  # Space pauses, it does not press it
	for state in ["normal", "hover", "pressed"]:
		key.add_theme_stylebox_override(state, HudStyle.key(state, Vector2(4.0, 0.0)))
	key.pressed.connect(func(): picked.emit(Sounds.VOLUMES[(_shown + 1) % Sounds.VOLUMES.size()]))
	key.draw.connect(_draw_speaker)
	add_child(key)
	follow(Sounds.VOLUMES[0])


func follow(volume: float) -> void:
	_shown = maxi(0, Sounds.VOLUMES.find(volume))
	key.tooltip_text = TIPS[_shown]
	key.queue_redraw()


## Drawn: no letter of the font is sure to be one.
func _draw_speaker() -> void:
	var ink := HudStyle.INK if key.button_pressed else HudStyle.MUTED if _shown == 2 else HudStyle.PALE
	var at := (key.size / 2.0).floor() + Vector2(-3.0, 0.0)
	key.draw_colored_polygon(PackedVector2Array([Vector2(-7, -2.5), Vector2(-4, -2.5), Vector2(0, -6), Vector2(0, 6), Vector2(-4, 2.5), Vector2(-7, 2.5)].map(
		func(p: Vector2) -> Vector2: return at + p)), ink)
	if _shown == 2:
		for side in [-1.0, 1.0]:
			key.draw_line(at + Vector2(3.5, -3.0 * side), at + Vector2(9.5, 3.0 * side), ink, 1.6, true)
	for i in 2 - _shown:
		key.draw_arc(at + Vector2(0.5, 0.0), 4.5 + 3.7 * i, -0.8, 0.8, 8, ink, 1.6, true)
