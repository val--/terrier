extends Camera2D
## 2D map camera: WASD by position (ZQSD on AZERTY) / arrows or middle / right drag pan,
## wheel zooms.
## Disabled (no input, no processing) while the 3D view is shown.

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


## Screen pixels from the window's centre to the centre of the map's part of the screen (main.gd
## _map_rect: the left half in the map-first layout's split); the camera's position is shown
## there, at any zoom.
var view_shift := Vector2.ZERO


func set_zoom_level(z: float) -> void:
	zoom = Vector2.ONE * clampf(z, ZOOM_MIN, ZOOM_MAX)
	offset = -view_shift / zoom


func set_view_shift(shift: Vector2) -> void:
	view_shift = shift
	offset = -view_shift / zoom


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
