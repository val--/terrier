extends Node3D
## The hours of the day (TerrierSim.hour): the sun crosses the sky and the moon takes over, and each hour has its light, its sky and its air: a pink dawn
## with mist and dew on the meadow, a clear day, a long red evening, a blue night with fireflies.
## The whole world is lit by the sun itself. In the level cut and the planning view the sun stays that of noon, for what is underground, where there is no
## hour, and the ground, the trees and the dwarves out of doors are drawn darker by as much (TerrierView.set_sky).
## main.gd calls `follow` each frame.

const DwarfEye := preload("res://dwarf_eye.gd")

## By the hour: the sun's (or the moon's) colour and energy, the ambient light's, the sky's colour, how much mist and dew there are, and how
## many of the fireflies fly. Between two, a mix.
const HOURS := [
	[0.0, Color(0.46, 0.62, 1.0), 0.13, Color(0.26, 0.38, 0.68), 0.11, Color(0.035, 0.05, 0.10), 0.0, 0.0, 1.0],
	[4.3, Color(0.46, 0.62, 1.0), 0.13, Color(0.26, 0.38, 0.68), 0.11, Color(0.04, 0.06, 0.12), 0.25, 0.0, 0.5],
	[5.1, Color(0.9, 0.5, 0.5), 0.0, Color(0.42, 0.44, 0.66), 0.62, Color(0.24, 0.23, 0.36), 0.7, 0.0, 0.0],
	[6.2, Color(1.0, 0.66, 0.52), 1.15, Color(0.60, 0.50, 0.56), 0.50, Color(0.89, 0.77, 0.75), 1.0, 1.0, 0.0],
	[7.5, Color(1.0, 0.82, 0.66), 1.35, Color(0.57, 0.51, 0.50), 0.57, Color(0.86, 0.80, 0.78), 0.6, 1.0, 0.0],
	[9.5, Color(1.0, 0.96, 0.88), 1.35, Color(0.55, 0.5115, 0.451), 0.6, Color(0.74, 0.86, 0.91), 0.0, 0.0, 0.0],
	[16.0, Color(1.0, 0.96, 0.88), 1.35, Color(0.55, 0.5115, 0.451), 0.6, Color(0.74, 0.86, 0.91), 0.0, 0.0, 0.0],
	[18.0, Color(1.0, 0.80, 0.54), 1.4, Color(0.58, 0.48, 0.43), 0.56, Color(0.90, 0.80, 0.68), 0.0, 0.0, 0.0],
	[19.6, Color(1.0, 0.58, 0.30), 1.9, Color(0.62, 0.45, 0.50), 0.60, Color(0.86, 0.48, 0.34), 0.0, 0.0, 0.0],
	[20.6, Color(0.9, 0.40, 0.42), 0.0, Color(0.50, 0.42, 0.68), 0.62, Color(0.27, 0.20, 0.34), 0.0, 0.0, 0.2],
	[21.6, Color(0.46, 0.62, 1.0), 0.13, Color(0.26, 0.38, 0.68), 0.11, Color(0.035, 0.05, 0.10), 0.0, 0.0, 1.0],
	[24.0, Color(0.46, 0.62, 1.0), 0.13, Color(0.26, 0.38, 0.68), 0.11, Color(0.035, 0.05, 0.10), 0.0, 0.0, 1.0],
]
const NOON := 12.0
## When the sun rises and sets (its light is out then, and the moon's), how high it stands then and at noon, its way at noon (main.tscn) and how far aside of it it goes, degrees.
const RISE := 5.1
const SET := 20.6
const LOW := 17.0
const HIGH := 68.0
const NOON_WAY := -72.0
const ASIDE := 62.0
const MOON := Vector3(-56.0, -118.0, 0.0)
## The ambient light is that much the sky's own colour (environment.tres).
const SKY_COLOR := Color(0.6, 0.72, 0.85)
const SKY_SHARE := 0.3
## The mist's sheets: how high over the meadow's ground, metres, and how thick each is.
const SHEETS := [[0.25, 0.24], [0.65, 0.20], [1.15, 0.15], [1.8, 0.09]]
const FLIES := 260

## The hour shown, for the shots; below 0, the game's.
var held := -1.0
## The hour's light on open ground, a share of noon's.
var share := Color.WHITE
## What the engine's light is to be multiplied by out of doors.
var open := Color.WHITE

## What a dwarf sees by (dwarf_eye.gd): the same, and the mist from inside.
var eyes: Environment

var _sun: DirectionalLight3D
var _sky: Environment
var _world: TerrierView
var _sheets: Node3D
var _mist: ShaderMaterial
var _flies: MultiMeshInstance3D
var _glow: ShaderMaterial
var _shown := []


func _init(sun: DirectionalLight3D, sky: Environment, world: TerrierView) -> void:
	_sun = sun
	_sky = sky
	_world = world
	eyes = sky.duplicate()
	eyes.fog_mode = Environment.FOG_MODE_EXPONENTIAL
	eyes.fog_sky_affect = 0.0
	eyes.fog_aerial_perspective = 0.0
	_sheets = Node3D.new()
	add_child(_sheets)
	_mist = ShaderMaterial.new()
	_mist.shader = preload("res://mist.gdshader")
	_glow = ShaderMaterial.new()
	_glow.shader = preload("res://firefly.gdshader")


## What HOURS has at `hour`.
static func at(hour: float) -> Array:
	for i in range(1, HOURS.size()):
		var next: Array = HOURS[i]
		if hour <= next[0]:
			var last: Array = HOURS[i - 1]
			var t: float = smoothstep(0.0, 1.0, (hour - last[0]) / (next[0] - last[0]))
			var mixed := []
			for k in last.size():
				mixed.append(lerp(last[k], next[k], t))
			return mixed
	return HOURS[-1]


## The turn of the sun at `hour`, or of the moon, degrees.
static func turn(hour: float) -> Vector3:
	if hour <= RISE or hour >= SET:
		return MOON
	var gone := (hour - RISE) / (SET - RISE)
	var middle := (NOON - RISE) / (SET - RISE)
	# From -1 as it rises to 1 as it sets, 0 at noon.
	var aside := (gone - middle) / (middle if gone < middle else 1.0 - middle)
	return Vector3(-lerpf(LOW, HIGH, pow(cos(aside * PI / 2.0), 0.7)), NOON_WAY - ASIDE * aside * absf(aside), 0.0)


## What an hour's light makes of flat ground, linear.
static func on_ground(light: Array, high: float) -> Color:
	var sun: Color = light[1].srgb_to_linear() * float(light[2]) * sin(deg_to_rad(high))
	var around: Color = (light[3].srgb_to_linear() * (1.0 - SKY_SHARE) + SKY_COLOR.srgb_to_linear() * SKY_SHARE) * float(light[4])
	return sun + around


## How dark the sky is when `lit` is its light, 0 by day to 1 at night: the dwarves light their lamps.
static func night_of(lit: Color) -> float:
	return clampf((0.5 - lit.g) / 0.32, 0.0, 1.0)


## The light `now`, from `high` degrees, made nearer the noon's, `day`, the darker it is.
static func _kept_up(now: Array, day: Array, high: float) -> Array:
	var ground := on_ground(now, high)
	var most := on_ground(day, HIGH)
	var dark := night_of(Color(ground.r / most.r, ground.g / most.g, ground.b / most.b))
	if dark <= 0.0:
		return now
	var kept := now.duplicate()
	var gain := lerpf(1.0, 0.8 * most.g / ground.g, dark)
	for k in [1, 3]:
		kept[k] = (now[k] as Color).lerp(day[k], 0.8 * dark)
	for k in [2, 4]:
		kept[k] = now[k] * gain
	return kept


## The light of `hour`: `noon`, the sun stays that of noon, `energy` strong; `night_sky`, the colour behind the model, when it is that that shows;
## `misty`, the meadow shows. `ground`: the height of the meadow, `roofs`: TerrierView.roofs.
func follow(hour: float, noon: bool, energy: float, night_sky: Variant, misty: bool, ground: float, roofs: Texture2D) -> void:
	if held >= 0.0:
		hour = held
	var key := [hour, noon, energy, night_sky, misty, ground, roofs]
	if key == _shown:
		return
	if _shown.is_empty() or key.slice(5) != _shown.slice(5):
		_lay(ground, roofs)
	_shown = key
	var now := at(hour)
	var day := at(NOON)
	var turned := turn(hour)
	var all := on_ground(now, -turned.x)
	var most := on_ground(day, HIGH)
	share = Color(all.r / most.r, all.g / most.g, all.b / most.b)
	# As it gets dark, the engine's light stays and what it falls on is darkened instead: the lamps' own can then show on the dwarves.
	var by: Array = day if noon else _kept_up(now, day, -turned.x)
	var made := most if noon else on_ground(by, -turned.x)
	open = Color(all.r / made.r, all.g / made.g, all.b / made.b)
	_sun.rotation_degrees = turn(NOON) if noon else turned
	_sun.light_color = by[1]
	_sun.light_energy = energy * by[2] / day[2]
	_sun.visible = _sun.light_energy > 0.001
	_sky.ambient_light_color = by[3]
	_sky.ambient_light_energy = by[4]
	_sky.background_color = night_sky if night_sky != null else now[5]
	eyes.ambient_light_color = by[3]
	eyes.ambient_light_energy = by[4]
	eyes.background_color = now[5]
	eyes.fog_light_color = now[5]
	eyes.fog_density = 0.05 * now[6]
	var by_open := Vector3(open.r, open.g, open.b)
	_world.set_sky(by_open, Vector3(share.r / open.r, share.g / open.g, share.b / open.b), night_of(share), now[5], _sun.basis.z, now[7])
	RenderingServer.global_shader_parameter_set("open_light", by_open)
	_sheets.visible = misty and now[6] > 0.01
	_mist.set_shader_parameter("thick", now[6])
	_mist.set_shader_parameter("color", now[5].lerp(Color.WHITE, 0.25 * share.g))
	if _flies != null:
		_flies.visible = misty and now[8] > 0.01
		_glow.set_shader_parameter("share", now[8])


## The mist's sheets and the fireflies over a world the size of `roofs`, its meadow at the height `ground`.
func _lay(ground: float, roofs: Texture2D) -> void:
	for sheet in _sheets.get_children():
		sheet.free()
	if _flies != null:
		_flies.free()
		_flies = null
	if roofs == null:
		return
	var wide := Vector2(roofs.get_size())
	_mist.set_shader_parameter("roofs", roofs)
	_glow.set_shader_parameter("roofs", roofs)
	_glow.set_shader_parameter("ground", ground)
	for i in SHEETS.size():
		var plane := PlaneMesh.new()
		plane.size = wide
		var sheet := MeshInstance3D.new()
		sheet.mesh = plane
		sheet.material_override = _mist
		sheet.position = Vector3(wide.x / 2.0, ground + SHEETS[i][0], wide.y / 2.0)
		sheet.set_instance_shader_parameter("sheet", Vector2(SHEETS[i][1], i * 17.3))
		sheet.cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_OFF
		sheet.sorting_offset = i * 0.01
		_sheets.add_child(sheet)
	var quad := QuadMesh.new()
	quad.size = Vector2.ONE * 0.22
	var swarm := MultiMesh.new()
	swarm.transform_format = MultiMesh.TRANSFORM_3D
	swarm.mesh = quad
	swarm.instance_count = FLIES
	var toss := RandomNumberGenerator.new()
	toss.seed = 7
	for i in FLIES:
		swarm.set_instance_transform(i, Transform3D(Basis.IDENTITY, Vector3(toss.randf() * wide.x, ground, toss.randf() * wide.y)))
	_flies = MultiMeshInstance3D.new()
	_flies.multimesh = swarm
	_flies.material_override = _glow
	_flies.layers = DwarfEye.BOTH
	_flies.cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_OFF
	_flies.custom_aabb = AABB(Vector3(0.0, ground - 2.0, 0.0), Vector3(wide.x, 8.0, wide.y))
	add_child(_flies)
