extends ColorRect
## Zoomed far out over the whole world, or on a level high over the meadow, one is high up: a haze and thin clouds come at the foot and on the sides of the screen
## (altitude.gdshader), under the HUD, the middle left clear. main.gd calls `follow` each frame.

## Metres of view height (`camera.size`) where it starts to show, and where it is all there.
const FROM := 48.0
const FULL := 105.0
## The same in levels over the meadow, when a level is shown.
const FROM_LEVEL := 7.0
const FULL_LEVEL := 13.0
## How fast it comes and goes, per second.
const EASE := 4.0

## The hour's light on it.
var sky := Color.WHITE

var _clock := 0.0
var _strength := 0.0


func _init() -> void:
	mouse_filter = Control.MOUSE_FILTER_IGNORE
	set_anchors_preset(Control.PRESET_FULL_RECT)
	material = ShaderMaterial.new()
	material.shader = preload("res://altitude.gdshader")
	visible = false


## How high up a view `tall` metres high of the whole world is, 0 to 1.
static func of_zoom(tall: float) -> float:
	return smoothstep(FROM, FULL, tall)


## And one of the level `over` levels above the meadow.
static func of_level(over: int) -> float:
	return smoothstep(FROM_LEVEL, FULL_LEVEL, over)


## `high`: how high up the view is, 0 to 1. `delta`: game time, so the clouds stop when the game is paused; `real`: the player's.
func follow(delta: float, real: float, camera: Camera3D, at: Vector3, high: float) -> void:
	_strength = lerpf(_strength, high, 1.0 - exp(-EASE * real))
	visible = _strength > 0.005
	if not visible:
		return
	_clock += delta
	var basis := camera.global_basis
	var up := Vector2(basis.y.x, basis.y.z)
	# Up the screen the ground goes further than the screen does, but from right above.
	var top := up.normalized() * camera.size * 0.5 / maxf(absf(basis.z.y), 0.3)
	var right := Vector2(basis.x.x, basis.x.z) * camera.size * 0.5 * size.x / maxf(size.y, 1.0)
	var shader: ShaderMaterial = material
	shader.set_shader_parameter("strength", _strength)
	shader.set_shader_parameter("middle", Vector2(at.x, at.z))
	shader.set_shader_parameter("to_right", right)
	shader.set_shader_parameter("to_top", top)
	shader.set_shader_parameter("clock", _clock)
	shader.set_shader_parameter("sky", Vector3(sky.r, sky.g, sky.b))
