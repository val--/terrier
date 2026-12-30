extends Node3D
## Camera with a long lens (LENS: what is lower looks a little smaller) at one of four angles over the ground (ANGLES, `next_angle`: main.gd on C):
## Q/E rotate in 45 degree steps (`turn_view`), wheel zooms,
## WASD by position (ZQSD on AZERTY) or middle/right mouse drag pans. The rig sits on the look-at point.
## With `follow` set (main.gd toggles it on the dwarf), the rig glides after that node; panning
## stops following, rotating and zooming do not (they keep the same look-at point).
## glide_height moves the look-at point to another height (main.gd: on a level change), keeping
## its x and z; following overrides it. `hold` keeps a place of the ground under the pointer instead. Both glide there, and so does
## the zoom; what is pointed at (`ray`) is read as if the view had arrived.

const PITCH := -35.264  # true isometric
## The angles, in the order C goes through them. Behind a wall one block tall, the floor hidden is
## 1 / tan(angle) deep along the view: at 35 degrees all of a one-cell corridor's with
## the walls full height, 30 % of it with low ones (TerrierView.set_low_walls); at 45 about 70 % and
## 20 %; at 60 about 40 % and 12 %; from above none. The shots and benches start at the first, the game at main.gd's START_ANGLE.
const ANGLES: Array[float] = [PITCH, -45.0, -60.0, -90.0]
## The turn at `_turned` 0: a corner of the cells towards the player; from above, the map's
## (north up), so a rectangle of cells is one on screen too.
const YAW := -45.0
const YAW_ABOVE := 0.0
const TURN_TIME := 0.25
## The camera's distance back from the look-at point, in heights of the view there (`camera.size`): what is three levels lower
## looks a tenth smaller at 17 m, and the walls hardly lean. Nearer they would hide more of the floors.
const LENS := 1.5
## The far plane before main.gd fits it to what is in view.
const FAR := 1000.0
## The zoom's limits, in metres of view height at the look-at point.
const ZOOM_MIN := 8.0
const ZOOM_MAX := 160.0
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
## The zoom's, a little livelier: several notches in a row are one move.
const ZOOM_RATE := 11.0

const GameSpeed := preload("res://game_speed.gd")

@onready var camera: Camera3D = $Camera3D

## Eighths of a turn round the look-at point: even, a corner of the cells is towards the player; odd, a side.
var _turned := 0
var _yaw := YAW
## The angle asked for (an entry of ANGLES), and the camera's now, on its way there.
var angle := PITCH
var _pitch := PITCH
var _turning: Tween
## The node the view follows, or null.
var follow: Node3D = null
## The height the look-at point glides to, or NAN.
var _glide_y := NAN
## The place it glides to (`hold`), x and z, or not finite; and where the last glide left it: moved since by anything else, it stays there.
var _glide_xz := Vector2.INF
var _left := Vector3.INF
## The view's height the zoom goes to.
var _zoom := ZOOM_DEFAULT
## `camera.size` as the lens was last fitted to it.
var _fitted := 0.0

func _ready() -> void:
	set_zoom(ZOOM_DEFAULT)
	_apply()


## Turns by quarters.
func rotate_step(direction: int) -> void:
	_turned += 2 * direction
	_turn()


## Q/E: an eighth of a turn, so the rooms are seen from a corner and straight on in turn; from above a quarter, the grid always
## straight on the screen.
func turn_view(direction: int) -> void:
	_turned += direction * (2 if angle == -90.0 else 1)
	_turn()


## The next of ANGLES, the look-at point, the zoom and the turn kept.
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
	return YAW_ABOVE + 90.0 * floorf(_turned / 2.0) if angle == -90.0 else YAW + 45.0 * _turned


## Glides to the angle and the turn asked for, in one tween: a key pressed on the way
## changes where it goes.
func _turn() -> void:
	if _turning != null:
		_turning.kill()
	_turning = GameSpeed.real_time(create_tween()).set_parallel().set_trans(Tween.TRANS_CUBIC) \
		.set_ease(Tween.EASE_OUT)
	_turning.tween_method(_set_pitch, _pitch, angle, TURN_TIME)
	_turning.tween_method(_set_yaw, _yaw, _yaw_goal(), TURN_TIME)


## The view this many metres tall at once, within ZOOM_MIN and ZOOM_MAX.
func set_zoom(size: float) -> void:
	_zoom = clampf(size, ZOOM_MIN, ZOOM_MAX)
	camera.size = _zoom
	_fit_lens()


## The camera as far back as `camera.size` takes to be the view's height at the look-at point.
func _fit_lens() -> void:
	_fitted = camera.size
	camera.fov = rad_to_deg(2.0 * atan(0.5 / LENS))
	camera.position = Vector3(0, 0, camera.size * LENS)


## With nothing in view to fit the planes to: returns how far the camera sees.
func fit_depth() -> float:
	camera.near = 0.1
	camera.far = FAR
	return FAR


## One wheel notch per step: positive zooms in. Glides there.
func zoom_step(steps: int) -> void:
	_zoom = clampf(_zoom / pow(ZOOM_STEP, steps), ZOOM_MIN, ZOOM_MAX)


func _set_yaw(value: float) -> void:
	_yaw = value
	_apply()


func _set_pitch(value: float) -> void:
	_pitch = value
	_apply()


func _apply() -> void:
	rotation_degrees = Vector3(_pitch, _yaw, 0)


func glide_height(y: float) -> void:
	if _left != position:
		_glide_xz = Vector2.INF
	_glide_y = y
	_left = position


## Where the look-at point is once it has glided there.
func heading() -> Vector3:
	if _left != position:
		return position
	return Vector3(_glide_xz.x if _glide_xz.is_finite() else position.x, position.y if is_nan(_glide_y) else _glide_y,
		_glide_xz.y if _glide_xz.is_finite() else position.z)


## The line of sight under a point of the screen, `[from, along]`, once the view has glided where it goes.
func ray(screen_pos: Vector2) -> Array[Vector3]:
	var size := _zoom if camera.size == _fitted else camera.size
	return [heading() + global_basis.z * size * LENS, camera.project_ray_normal(screen_pos)]


## Glides over the point `at` of the ground (x, z), at the height it goes to already.
func glide_over(at: Vector2) -> void:
	follow = null
	if _left != position:
		_glide_y = NAN
	_glide_xz = at
	_left = position


## Moves the view so that `at` in the world comes under `screen_pos`, the look-at point at the height `y`.
func hold(at: Vector3, screen_pos: Vector2, y: float) -> void:
	var along := camera.project_ray_normal(screen_pos)
	var back := global_basis.z * _zoom * LENS
	var eye := at - along * ((at.y - y - back.y) / along.y)
	_glide_xz = Vector2(eye.x - back.x, eye.z - back.z)
	_glide_y = y
	_left = position


func _pan(screen_delta: Vector2) -> void:
	follow = null  # the player looks elsewhere
	_glide_xz = Vector2.INF
	if _left != position:
		_glide_y = NAN
	var right := global_basis.x
	var forward := Vector3.FORWARD.rotated(Vector3.UP, deg_to_rad(_yaw))  # up the screen, from above too
	right.y = 0
	var units := camera.size / get_viewport().get_visible_rect().size.y
	position += (-right.normalized() * screen_delta.x + forward * screen_delta.y) * units
	_left = position


func _process(delta: float) -> void:
	delta = GameSpeed.real(delta)  # the player's camera: real time, paused or not
	if camera.size != _fitted:  # set by itself (the shots)
		_zoom = camera.size
		_fit_lens()
	elif camera.size != _zoom:
		camera.size *= pow(_zoom / camera.size, 1.0 - exp(-ZOOM_RATE * delta))
		if absf(camera.size / _zoom - 1.0) < 0.001:
			camera.size = _zoom
		_fit_lens()
	if follow != null:
		_glide_y = NAN
		_glide_xz = Vector2.INF
		position = position.lerp(follow.global_position + FOLLOW_OFFSET, 1.0 - exp(-FOLLOW_RATE * delta))
	else:
		_glide(delta)
	var move := Vector2(
		Input.get_axis(&"ui_left", &"ui_right") + float(Input.is_physical_key_pressed(KEY_D)) - float(Input.is_physical_key_pressed(KEY_A)),
		Input.get_axis(&"ui_up", &"ui_down") + float(Input.is_physical_key_pressed(KEY_S)) - float(Input.is_physical_key_pressed(KEY_W)))
	if move != Vector2.ZERO:
		var px_per_unit := get_viewport().get_visible_rect().size.y / camera.size
		_pan(-move * PAN_SPEED * delta * px_per_unit)


## A step towards where it glides (`hold`, `glide_height`).
func _glide(delta: float) -> void:
	var to := heading()
	if to != position:
		position = position.lerp(to, 1.0 - exp(-GLIDE_RATE * delta))
		if position.distance_to(to) < 0.001:
			position = to
	if position == to:
		_glide_y = NAN
		_glide_xz = Vector2.INF
	_left = position


func _unhandled_input(event: InputEvent) -> void:
	if event is InputEventKey and event.pressed and not event.echo:
		if event.physical_keycode == KEY_Q:
			turn_view(-1)
		elif event.physical_keycode == KEY_E:
			turn_view(1)
	elif event is InputEventMouseButton and event.pressed:
		if event.button_index == MOUSE_BUTTON_WHEEL_UP:
			zoom_step(1)
		elif event.button_index == MOUSE_BUTTON_WHEEL_DOWN:
			zoom_step(-1)
	elif event is InputEventMouseMotion and event.button_mask & (MOUSE_BUTTON_MASK_MIDDLE | MOUSE_BUTTON_MASK_RIGHT):
		_pan(event.relative)
