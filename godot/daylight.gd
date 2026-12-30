extends Node3D
## The hours of the day (TerrierSim.hour): the sun crosses the sky and the moon takes over, and each hour has its light, its sky and its air: a pink dawn
## with a little mist and dew on the meadow, a fresh morning, clouds that cross the noon, pollen in the afternoon, a long red evening with blue shades and a
## few leaves in the wind, a violet dusk, a blue night with fireflies.
## The whole world is lit by the sun itself. In the level cut and the planning view the sun stays that of noon, for what is underground, where there is no
## hour, and the ground, the trees and the dwarves out of doors are drawn darker by as much (TerrierView.set_sky).
## main.gd calls `follow` each frame.

const DwarfEye := preload("res://dwarf_eye.gd")

## By the hour: the sun's (or the moon's) colour and energy, the ambient light's, the sky's colour, how much mist and dew there are, how
## many of the fireflies fly, how dark the clouds' shadows are, how much pollen and how many leaves the wind carries. Between two, a mix.
const HOURS := [
	[0.0, Color(0.46, 0.62, 1.0), 0.13, Color(0.26, 0.38, 0.68), 0.11, Color(0.035, 0.05, 0.10), 0.0, 0.0, 1.0, 0.0, 0.0, 0.0],
	[4.3, Color(0.46, 0.62, 1.0), 0.13, Color(0.26, 0.38, 0.68), 0.11, Color(0.04, 0.06, 0.12), 0.08, 0.0, 0.5, 0.0, 0.0, 0.0],
	[5.1, Color(0.9, 0.5, 0.5), 0.0, Color(0.43, 0.42, 0.70), 0.62, Color(0.25, 0.23, 0.38), 0.2, 0.0, 0.0, 0.0, 0.0, 0.0],
	[6.2, Color(1.0, 0.69, 0.58), 1.15, Color(0.55, 0.48, 0.68), 0.52, Color(0.89, 0.77, 0.78), 0.26, 1.0, 0.0, 0.05, 0.0, 0.0],
	[7.5, Color(1.0, 0.87, 0.72), 1.32, Color(0.51, 0.51, 0.62), 0.57, Color(0.84, 0.83, 0.84), 0.09, 1.0, 0.0, 0.10, 0.0, 0.0],
	[9.5, Color(0.97, 0.99, 0.88), 1.35, Color(0.48, 0.54, 0.50), 0.6, Color(0.72, 0.87, 0.94), 0.0, 0.0, 0.0, 0.15, 0.0, 0.0],
	[11.5, Color(1.0, 0.96, 0.88), 1.35, Color(0.55, 0.5115, 0.451), 0.6, Color(0.74, 0.86, 0.91), 0.0, 0.0, 0.0, 0.36, 0.0, 0.0],
	[14.0, Color(1.0, 0.96, 0.88), 1.35, Color(0.55, 0.5115, 0.451), 0.6, Color(0.74, 0.86, 0.91), 0.0, 0.0, 0.0, 0.36, 0.0, 0.0],
	[16.3, Color(1.0, 0.90, 0.72), 1.38, Color(0.55, 0.50, 0.50), 0.58, Color(0.82, 0.85, 0.82), 0.0, 0.0, 0.0, 0.15, 1.0, 0.0],
	[18.0, Color(1.0, 0.79, 0.50), 1.42, Color(0.51, 0.48, 0.60), 0.56, Color(0.91, 0.80, 0.66), 0.0, 0.0, 0.0, 0.08, 0.7, 0.6],
	[19.6, Color(1.0, 0.57, 0.29), 1.9, Color(0.53, 0.45, 0.66), 0.60, Color(0.86, 0.48, 0.34), 0.0, 0.0, 0.0, 0.0, 0.0, 1.0],
	[20.6, Color(0.9, 0.40, 0.42), 0.0, Color(0.47, 0.41, 0.74), 0.62, Color(0.26, 0.19, 0.37), 0.0, 0.0, 0.2, 0.0, 0.0, 0.0],
	[21.6, Color(0.46, 0.62, 1.0), 0.13, Color(0.26, 0.38, 0.68), 0.11, Color(0.035, 0.05, 0.10), 0.0, 0.0, 1.0, 0.0, 0.0, 0.0],
	[24.0, Color(0.46, 0.62, 1.0), 0.13, Color(0.26, 0.38, 0.68), 0.11, Color(0.035, 0.05, 0.10), 0.0, 0.0, 1.0, 0.0, 0.0, 0.0],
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
## The clouds' shadows at the most in the level cut: darker, they are read as a hollow in the ground.
const CUT_CLOUD := 0.13
## The grains of pollen, and the leaves that may come off a tree with a round crown.
const POLLEN := 4000
const LEAVES := 8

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
var _pollen: MultiMeshInstance3D
var _pollen_look: ShaderMaterial
var _leaves: MultiMeshInstance3D
var _leaves_look: ShaderMaterial
var _trees: Dictionary
var _shown := []


func _init(sun: DirectionalLight3D, sky: Environment, world: TerrierView, trees: Dictionary) -> void:
	_trees = trees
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
	_pollen_look = ShaderMaterial.new()
	_pollen_look.shader = preload("res://motes.gdshader")
	_leaves_look = _pollen_look.duplicate()
	_leaves_look.set_shader_parameter("leaf", true)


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
	RenderingServer.global_shader_parameter_set("cloud_shade", minf(now[9], CUT_CLOUD) if noon else now[9])
	_sheets.visible = misty and now[6] > 0.01
	_mist.set_shader_parameter("thick", now[6])
	_mist.set_shader_parameter("color", now[5].lerp(Color.WHITE, 0.25 * share.g))
	if _flies != null:
		_flies.visible = misty and now[8] > 0.01
		_glow.set_shader_parameter("share", now[8])
	if roofs == null:
		return
	_pollen.visible = misty and now[10] > 0.01
	_pollen_look.set_shader_parameter("share", now[10])
	_pollen_look.set_shader_parameter("light", Vector3(share.r, share.g, share.b))
	var falling: bool = misty and now[11] > 0.01
	if falling and not _leaves.visible:
		_leaves.multimesh = _off_the_trees()  # those that stand this evening
	_leaves.visible = falling
	_leaves_look.set_shader_parameter("share", now[11])
	_leaves_look.set_shader_parameter("light", Vector3(share.r, share.g, share.b))


## The mist's sheets and the fireflies over a world the size of `roofs`, its meadow at the height `ground`.
func _lay(ground: float, roofs: Texture2D) -> void:
	for sheet in _sheets.get_children():
		sheet.free()
	if _flies != null:
		for all in [_flies, _pollen, _leaves]:
			all.free()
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
	_pollen_look.set_shader_parameter("roofs", roofs)
	_leaves_look.set_shader_parameter("roofs", roofs)
	var toss := RandomNumberGenerator.new()
	toss.seed = 7
	var about := AABB(Vector3(0.0, ground - 2.0, 0.0), Vector3(wide.x, 14.0, wide.y))
	for one in [[FLIES, 0.22, _glow], [POLLEN, 0.07, _pollen_look], [0, 0.0, _leaves_look]]:
		var swarm := _swarm(one[0], Vector2.ONE * one[1])
		for i: int in one[0]:
			swarm.set_instance_transform(i, Transform3D(Basis.IDENTITY, Vector3(toss.randf() * wide.x, ground, toss.randf() * wide.y)))
		var shown := MultiMeshInstance3D.new()
		shown.multimesh = swarm
		shown.material_override = one[2]
		shown.layers = DwarfEye.BOTH
		shown.cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_OFF
		shown.custom_aabb = about
		shown.visible = false
		add_child(shown)
		if one[2] == _glow:
			_flies = shown
		elif one[2] == _pollen_look:
			_pollen = shown
		else:
			_leaves = shown


static func _swarm(many: int, size: Vector2) -> MultiMesh:
	var quad := QuadMesh.new()
	quad.size = size
	var swarm := MultiMesh.new()
	swarm.transform_format = MultiMesh.TRANSFORM_3D
	swarm.use_custom_data = true
	swarm.mesh = quad
	swarm.instance_count = many
	return swarm


## Leaves in the crowns of the trees with a round one, each told the height of its tree's foot.
func _off_the_trees() -> MultiMesh:
	var round_ := _trees.values().filter(func(tree): return is_instance_valid(tree) and int(tree.get_meta("variant")) % 2 == 0)
	var swarm := _swarm(round_.size() * LEAVES, Vector2(0.17, 0.11))
	var toss := RandomNumberGenerator.new()
	toss.seed = 11
	for i in swarm.instance_count:
		var tree: Node3D = round_[i / LEAVES]
		var way := toss.randf() * TAU
		var at := tree.position + Vector3(cos(way) * 0.7, float(tree.get_meta("height")) * toss.randf_range(0.45, 0.8), sin(way) * 0.7)
		swarm.set_instance_transform(i, Transform3D(Basis.IDENTITY, at))
		swarm.set_instance_custom_data(i, Color(tree.position.y, 0.0, 0.0))
	return swarm
