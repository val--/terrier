extends Camera2D
## 2D map camera: WASD by position (ZQSD on AZERTY) / arrows or middle / right drag pan,
## wheel zooms.
## Of the map full screen (Tab: main.gd set_view_2d), disabled while the 3D view shows: the mini-map has
## its own (minimap.gd).

const ZOOM_MIN := 0.6
const ZOOM_MAX := 10.0
const ZOOM_STEP := 1.15  # per wheel notch or zoom key press
const PAN_SPEED := 700.0  # screen pixels per second (real ones: it pans while paused)
const GameSpeed := preload("res://game_speed.gd")


func _process(delta: float) -> void:
	var move := Vector2(
		Input.get_axis(&"ui_left", &"ui_right") + float(Input.is_physical_key_pressed(KEY_D)) - float(Input.is_physical_key_pressed(KEY_A)),
		Input.get_axis(&"ui_up", &"ui_down") + float(Input.is_physical_key_pressed(KEY_S)) - float(Input.is_physical_key_pressed(KEY_W)))
	position += move * PAN_SPEED * GameSpeed.real(delta) / zoom.x


func set_zoom_level(z: float) -> void:
	zoom = Vector2.ONE * clampf(z, ZOOM_MIN, ZOOM_MAX)


## One wheel notch per step: positive zooms in.
func zoom_step(steps: int) -> void:
	set_zoom_level(zoom.x * pow(ZOOM_STEP, steps))


func _unhandled_input(event: InputEvent) -> void:
	if event is InputEventMouseButton and event.pressed:
		if event.button_index == MOUSE_BUTTON_WHEEL_UP:
			zoom_step(1)
		elif event.button_index == MOUSE_BUTTON_WHEEL_DOWN:
			zoom_step(-1)
	elif event is InputEventMouseMotion and event.button_mask & (MOUSE_BUTTON_MASK_MIDDLE | MOUSE_BUTTON_MASK_RIGHT):
		position -= event.relative / zoom.x
