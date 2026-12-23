extends Node3D
## Isometric orthographic camera: Q/E rotate in 90 degree steps, wheel zooms,
## WASD by position (ZQSD on AZERTY) or middle/right mouse drag pans. The rig sits on the look-at point.
## With `follow` set (main.gd toggles it on the dwarf), the rig glides after that node; panning
## stops following, rotating and zooming do not (they keep the same look-at point).
## glide_height moves the look-at point to another height (main.gd: on a level change), keeping
## its x and z; following overrides it.

const PITCH := -35.264  # true isometric
## The camera's distance back from the look-at point, and its far plane, up to ZOOM_MAX; past it
## both grow with the view (`set_zoom`).
const DISTANCE := 90.0
const FAR := 400.0
## The full-screen 3D view's own limits in the old layout (map_first off). In the map-first
## layout main.gd sets `zoom_min` and `zoom_max` to the map's zoom range in the 3D view shown
## (_link_zoom), so the two views go together across all of it.
const ZOOM_MIN := 8.0
const ZOOM_MAX := 100.0
## Past ZOOM_MAX the camera moves back, so the near corner of the view stays in front of it with
## the same room (the ground there is about 0.71 of the view's height closer than the look-at
## point: up to about 127 at DISTANCE 90), and the far plane moves back as much (the far corner
## of a 260 m view, the full-screen 3D view's widest at 1846 x 1160, and the world's floor 24 m
## under it, stay about 80 m inside it).
const DISTANCE_PER_SIZE := DISTANCE / ZOOM_MAX
const ZOOM_STEP := 1.15  # per wheel notch or zoom key press
## The view is this many metres tall at start. At 24 the dwarf (1.15 m) is about 35 px tall in the
## 720 px window, against 20 px at the old 42, and the view still spans about 40 blocks across;
## four zoom steps out (24 x 1.15^4 = 42) give back the whole-map view.
const ZOOM_DEFAULT := 24.0
## Follow: how fast the rig closes on its target, per second (exponential: about 0.2 m behind a
## walking dwarf), and the point it looks at, above the target's feet.
const FOLLOW_RATE := 6.0
const FOLLOW_OFFSET := Vector3(0, 0.6, 0)
const PAN_SPEED := 24.0
## How fast a height glide closes on its target, per second (exponential, as follow).
const GLIDE_RATE := 8.0

const GameSpeed := preload("res://game_speed.gd")

@onready var camera: Camera3D = $Camera3D

## The zoom's limits now: ZOOM_MIN and ZOOM_MAX, or the map's range (main.gd _link_zoom).
var zoom_min := ZOOM_MIN
var zoom_max := ZOOM_MAX
var _yaw_step := 0
var _yaw := -45.0
## The node the view follows, or null.
var follow: Node3D = null
## The height the look-at point glides to, or NAN.
var _glide_y := NAN
## Set by main.gd while the rig frames the map-first layout's 3D inset: main.gd moves it after the
## map and passes it the inset's input, so it takes no key or mouse input of its own.
var steered := false


func _ready() -> void:
	set_zoom(ZOOM_DEFAULT)
	_apply()


func rotate_step(direction: int) -> void:
	_yaw_step += direction
	GameSpeed.real_time(create_tween()).tween_method(_set_yaw, _yaw, -45.0 + 90.0 * _yaw_step, 0.25) \
		.set_trans(Tween.TRANS_CUBIC).set_ease(Tween.EASE_OUT)


## The view this many metres tall, within `zoom_min` and `zoom_max`; past ZOOM_MAX the camera
## further back and its far plane further (DISTANCE_PER_SIZE). At ZOOM_MAX and below, as before.
func set_zoom(size: float) -> void:
	camera.size = clampf(size, zoom_min, zoom_max)
	var back := maxf(DISTANCE, camera.size * DISTANCE_PER_SIZE)
	camera.position = Vector3(0, 0, back)
	camera.far = FAR + back - DISTANCE


## One wheel notch per step: positive zooms in.
func zoom_step(steps: int) -> void:
	set_zoom(camera.size / pow(ZOOM_STEP, steps))


func _set_yaw(value: float) -> void:
	_yaw = value
	_apply()


func _apply() -> void:
	rotation_degrees = Vector3(PITCH, _yaw, 0)


func glide_height(y: float) -> void:
	_glide_y = y


func _pan(screen_delta: Vector2) -> void:
	follow = null  # the player looks elsewhere
	var right := global_basis.x
	var forward := Vector3(-global_basis.z.x, 0, -global_basis.z.z).normalized()
	right.y = 0
	var units := camera.size / get_viewport().get_visible_rect().size.y
	position += (-right.normalized() * screen_delta.x + forward * screen_delta.y) * units


func _process(delta: float) -> void:
	delta = GameSpeed.real(delta)  # the player's camera: real time, paused or not
	if follow != null:
		_glide_y = NAN
		position = position.lerp(follow.global_position + FOLLOW_OFFSET, 1.0 - exp(-FOLLOW_RATE * delta))
	elif not is_nan(_glide_y):
		position.y = lerpf(position.y, _glide_y, 1.0 - exp(-GLIDE_RATE * delta))
		if absf(position.y - _glide_y) < 0.001:
			position.y = _glide_y
			_glide_y = NAN
	if steered:
		return
	var move := Vector2(
		Input.get_axis(&"ui_left", &"ui_right") + float(Input.is_physical_key_pressed(KEY_D)) - float(Input.is_physical_key_pressed(KEY_A)),
		Input.get_axis(&"ui_up", &"ui_down") + float(Input.is_physical_key_pressed(KEY_S)) - float(Input.is_physical_key_pressed(KEY_W)))
	if move != Vector2.ZERO:
		var px_per_unit := get_viewport().get_visible_rect().size.y / camera.size
		_pan(-move * PAN_SPEED * delta * px_per_unit)


func _unhandled_input(event: InputEvent) -> void:
	if steered:
		return
	if event is InputEventKey and event.pressed and not event.echo:
		if event.physical_keycode == KEY_Q:
			rotate_step(-1)
		elif event.physical_keycode == KEY_E:
			rotate_step(1)
	elif event is InputEventMouseButton and event.pressed:
		if event.button_index == MOUSE_BUTTON_WHEEL_UP:
			zoom_step(1)
		elif event.button_index == MOUSE_BUTTON_WHEEL_DOWN:
			zoom_step(-1)
	elif event is InputEventMouseMotion and event.button_mask & (MOUSE_BUTTON_MASK_MIDDLE | MOUSE_BUTTON_MASK_RIGHT):
		_pan(event.relative)
