extends Node3D
## Orthographic camera at one of four angles over the ground (ANGLES, `next_angle`: main.gd on C):
## Q/E rotate in 90 degree steps, wheel zooms,
## WASD by position (ZQSD on AZERTY) or middle/right mouse drag pans. The rig sits on the look-at point.
## With `follow` set (main.gd toggles it on the dwarf), the rig glides after that node; panning
## stops following, rotating and zooming do not (they keep the same look-at point).
## glide_height moves the look-at point to another height (main.gd: on a level change), keeping
## its x and z; following overrides it. `hold` keeps a place of the ground under the pointer instead.

const PITCH := -35.264  # true isometric
## The angles, in the order C goes through them. Behind a wall one block tall, the floor hidden is
## 1 / tan(angle) deep along the view: at 35 degrees all of a one-cell corridor's with
## the walls full height, 30 % of it with low ones (TerrierView.set_low_walls); at 45 about 70 % and
## 20 %; at 60 about 40 % and 12 %; from above none. The shots and benches start at the first, the game at main.gd's START_ANGLE.
const ANGLES: Array[float] = [PITCH, -45.0, -60.0, -90.0]
## The turn at `_yaw_step` 0: a corner of the cells towards the player; from above, the map's
## (north up), so a rectangle of cells is one on screen too.
const YAW := -45.0
const YAW_ABOVE := 0.0
const TURN_TIME := 0.25
## The camera's distance back from the look-at point, and its far plane, up to ZOOM_NEAR_MAX; past it
## both grow with the view (`set_zoom`).
const DISTANCE := 90.0
const FAR := 400.0
## The zoom's limits, in metres of view height; up to ZOOM_NEAR_MAX the camera stays at DISTANCE.
const ZOOM_MIN := 8.0
const ZOOM_NEAR_MAX := 100.0
const ZOOM_MAX := 160.0
## Past ZOOM_NEAR_MAX the camera moves back, so the near corner of the view stays in front of it with
## the same room (the ground there is about 0.71 of the view's height closer than the look-at
## point: up to about 127 at DISTANCE 90), and the far plane moves back as much (the far corner
## of a 260 m view and the world's floor 24 m under it stay about 80 m inside it).
const DISTANCE_PER_SIZE := DISTANCE / ZOOM_NEAR_MAX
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

var _yaw_step := 0
var _yaw := YAW
## The angle asked for (an entry of ANGLES), and the camera's now, on its way there.
var angle := PITCH
var _pitch := PITCH
var _turning: Tween
## The node the view follows, or null.
var follow: Node3D = null
## The height the look-at point glides to, or NAN.
var _glide_y := NAN

func _ready() -> void:
	set_zoom(ZOOM_DEFAULT)
	_apply()


func rotate_step(direction: int) -> void:
	_yaw_step += direction
	_turn()


## The next of ANGLES, the look-at point, the zoom and the quarter turn kept.
func next_angle() -> void:
	angle = ANGLES[(ANGLES.find(angle) + 1) % ANGLES.size()]
	_turn()


## The angle `to` (an entry of ANGLES) at once.
func set_angle(to: float) -> void:
	if _turning != null:
		_turning.kill()
	angle = to
	_pitch = to
	_set_yaw(_yaw_goal())


func _yaw_goal() -> float:
	return (YAW_ABOVE if angle == -90.0 else YAW) + 90.0 * _yaw_step


## Glides to the angle and the quarter turn asked for, in one tween: a key pressed on the way
## changes where it goes.
func _turn() -> void:
	if _turning != null:
		_turning.kill()
	_turning = GameSpeed.real_time(create_tween()).set_parallel().set_trans(Tween.TRANS_CUBIC) \
		.set_ease(Tween.EASE_OUT)
	_turning.tween_method(_set_pitch, _pitch, angle, TURN_TIME)
	_turning.tween_method(_set_yaw, _yaw, _yaw_goal(), TURN_TIME)


## The view this many metres tall, within ZOOM_MIN and ZOOM_MAX; past ZOOM_NEAR_MAX the
## camera further back and its far plane further (DISTANCE_PER_SIZE).
func set_zoom(size: float) -> void:
	camera.size = clampf(size, ZOOM_MIN, ZOOM_MAX)
	var back := maxf(DISTANCE, camera.size * DISTANCE_PER_SIZE)
	camera.position = Vector3(0, 0, back)
	camera.far = FAR + back - DISTANCE


## The camera sees nothing nearer than what stands `high`, nor farther than what lies `low` (heights in the world):
## returns how far that is. The sun's shadow map covers just what lies between (main.gd `_fit_shadows`).
func fit_depth(low: float, high: float) -> float:
	var tilt := deg_to_rad(-_pitch)
	var ground := camera.size / 2.0 / tan(tilt)  # how much nearer the foot of the view is
	var back := camera.position.z
	camera.near = maxf(0.05, back - ground - maxf(high - position.y, 0.0) / sin(tilt) - 1.0)
	return back + ground + maxf(position.y - low, 0.0) / sin(tilt) + 1.0


## One wheel notch per step: positive zooms in.
func zoom_step(steps: int) -> void:
	set_zoom(camera.size / pow(ZOOM_STEP, steps))


func _set_yaw(value: float) -> void:
	_yaw = value
	_apply()


func _set_pitch(value: float) -> void:
	_pitch = value
	_apply()


func _apply() -> void:
	rotation_degrees = Vector3(_pitch, _yaw, 0)


func glide_height(y: float) -> void:
	_glide_y = y


## Moves the view, at once, so that `at` in the world is under `screen_pos`, the look-at point at the height `y`.
func hold(at: Vector3, screen_pos: Vector2, y: float) -> void:
	_glide_y = NAN
	var off := global_transform.affine_inverse() * camera.project_ray_origin(screen_pos)
	var to := at - global_basis.x * off.x - global_basis.y * off.y
	# Along the view nothing moves on the screen.
	position = to + global_basis.z * ((y - to.y) / global_basis.z.y)


func _pan(screen_delta: Vector2) -> void:
	follow = null  # the player looks elsewhere
	var right := global_basis.x
	var forward := Vector3.FORWARD.rotated(Vector3.UP, deg_to_rad(_yaw))  # up the screen, from above too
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
	var move := Vector2(
		Input.get_axis(&"ui_left", &"ui_right") + float(Input.is_physical_key_pressed(KEY_D)) - float(Input.is_physical_key_pressed(KEY_A)),
		Input.get_axis(&"ui_up", &"ui_down") + float(Input.is_physical_key_pressed(KEY_S)) - float(Input.is_physical_key_pressed(KEY_W)))
	if move != Vector2.ZERO:
		var px_per_unit := get_viewport().get_visible_rect().size.y / camera.size
		_pan(-move * PAN_SPEED * delta * px_per_unit)


func _unhandled_input(event: InputEvent) -> void:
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
