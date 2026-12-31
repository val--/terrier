extends Node3D
## Game feel of digging. A view concern only: it reacts to the dwarf view's `impact` signal (one
## per sim DigHit, see TerrierSim.advance) and never touches the simulation or its clock. One per
## dwarf (main.gd): the hit-stop holds that dwarf's own swing and debris, never the rest of the
## screen, and only one of them (`shakes_camera`, the first dwarf's) shakes the camera, so a
## crowd of diggers does not shake it all the time.
##
## 3D, on each hit: hit-stop (the swing, the debris and the block's flash hold still for a few
## frames while the sim keeps ticking in real time), a small camera shake, chips in the block's
## colours flying from the struck face, squash and stretch on the dwarf, and on the block a
## flash, a slight bulge and cracks that spread as hits land. When the block breaks: the same,
## stronger, with more chips and a dust puff. On the 2D map: a flash
## of the cell, stronger and growing on a break; in the map's lively look also sparks, a jolt of
## the dwarf and on a break a dust puff (TerrierSlice.dig_ack).
##
## Every tuning value is a constant below. Shake: SHAKE_STEPS, cycled in game by F4 (main.gd).

const DwarfEye := preload("res://dwarf_eye.gd")

# --- Hit-stop -------------------------------------------------------------------------------------
## Seconds the swing, debris and block flash hold still at impact: on a hit, on the break.
const HITSTOP_HIT := 0.055
const HITSTOP_BREAK := 0.08
## Then the swing plays this much faster (0.35 = 35 %) until it is back on the sim's hit timer.
const HITSTOP_CATCHUP := 0.35

# --- Camera shake ---------------------------------------------------------------------------------
## Peak offset in pixels of a 720 px tall view (the same on screen at any zoom) and seconds to
## settle back to exactly zero. Only when the struck face is on screen and its dig in view (`_in_view`).
const SHAKE_HIT_PX := 2.0
const SHAKE_HIT_TIME := 0.16
const SHAKE_BREAK_PX := 5.0
const SHAKE_BREAK_TIME := 0.3
const SHAKE_HZ := 22.0
## Shake scales F4 cycles through, the first one at start: 1 full, 0.5 half, 0 off.
const SHAKE_STEPS: Array[float] = [1.0, 0.5, 0.0]
## The shake runs on the player's time (game_speed.gd `real`): it is the camera's, and settles
## through a pause instead of holding the picture displaced.
const GameSpeed := preload("res://game_speed.gd")

# --- Debris ---------------------------------------------------------------------------------------
const CHIPS_HIT := 6
const CHIPS_BREAK := 16
const CHIP_SIZE := Vector2(0.1, 0.16)  # across (Props.chip), in metres, min / max
const CHIP_SPREAD := 0.25  # start at most this far from the face centre, metres
const CHIP_OUT_SPEED := Vector2(1.4, 2.6)  # m/s out of the struck face, min / max
const CHIP_UP_SPEED := Vector2(2.4, 3.8)  # m/s upward, min / max
const CHIP_SIDE_SPEED := 1.8  # m/s at most along the face (clears the dwarf in front of it)
const CHIP_LIFE := Vector2(0.5, 0.8)  # seconds, min / max
const CHIP_SHRINK := 0.15  # last seconds of a chip's life, shrinking to nothing
const CHIP_GRAVITY := 14.0  # m/s², a little over real for snap
const CHIP_BOUNCE := 0.35  # share of the vertical speed kept on landing
const WEDGE_LIFT := 0.025  # metres
const DUST_PUFFS := 8  # on a break only
const DUST_LIFE := 0.5
const DUST_SIZE := Vector2(0.35, 0.95)  # metres, at birth / at the end
const DUST_ALPHA := 0.6
const DUST_RISE := 0.35  # m/s
const DUST_WHITEN := 0.5  # block colour faded this far towards white
## A hit on a tree: chips of fresh pale wood and bark, thrown out to both sides of the cut (the
## dwarf stands in front of it and would hide them), a few more than off a block, as many and as
## big on the breaking hit (the fall is the show).
const WOOD_CHIP := Color("f2d8a0")
const CHIPS_TREE := 8
## Readable at game zoom: when the smallest chip (CHIP_SIZE.x) or a newborn puff (DUST_SIZE.x)
## would draw under this many px of a 720 px tall view, all of them are drawn bigger by the same
## factor (sizes keep their spread; close up nothing changes). Break chips are also bigger.
const CHIP_MIN_PX := 5.0
const DUST_MIN_PX := 12.0
const CHIP_BREAK_SCALE := 1.3

# --- Struck over him ------------------------------------------------------------------------------
## Grit and a veil of dust come down from a block he strikes over him, on a hit, on the break: with the level cut the block itself is not
## to be seen, and nothing told what he was at.
const GRIT_HIT := 12
const GRIT_BREAK := 20
const GRIT_SIZE := Vector2(0.045, 0.085)
const GRIT_SPREAD := 0.24  # metres
const GRIT_OVER := 0.28  # seconds the last grain comes loose after the first
const GRIT_LIFE := Vector2(0.65, 0.95)
const GRIT_PALE := 0.35  # faded this far towards white, to tell on the rock
const VEIL_PUFFS := 3
const VEIL_FALL := 1.1  # m/s
const VEIL_ALPHA := 0.8  # of a break's dust

# --- Dwarf squash and stretch ---------------------------------------------------------------------
## Height lost at impact (fraction of the dwarf), then a springy rebound with a little stretch.
const SQUASH_HIT := 0.09
const SQUASH_BREAK := 0.13
const SQUASH_HZ := 4.5
const SQUASH_DECAY := 0.09  # seconds for the swing to fall to 37 %
## Stretch while the pickaxe is cocked, released by the strike.
const WINDUP_STRETCH := 0.04

# --- Struck block ---------------------------------------------------------------------------------
const FLASH_HIT := 0.55  # flash strength on a hit (0 to 1)
const FLASH_TIME := 0.12
const BULGE := 0.06  # the block's overlay grows by this at the flash peak
## Under ground the lamps give the rock this colour (view3d.rs, its walls).
const LAMPLIT := Vector3(1.22, 0.98, 0.66)
const BITE_TIME := 0.09  # seconds a bite takes to open
## Pieces that come off as big as the bites: on a hit, on the break.
const CHUNKS_HIT := 2
const CHUNKS_BREAK := 7
const CHUNK_SIZE := Vector2(0.17, 0.27)

# --- 2D map ---------------------------------------------------------------------------------------
const MAP_FLASH_HIT := 0.5  # cell flash opacity and seconds on a hit
const MAP_FLASH_HIT_TIME := 0.15
const MAP_FLASH_BREAK := 0.85  # on a break, also growing to MAP_BREAK_GROW cells
const MAP_FLASH_BREAK_TIME := 0.3
const MAP_BREAK_GROW := 1.5

# Pool sizes: the oldest chip or puff is recycled beyond them.
const MAX_CHIPS := 64
const MAX_DUST := 16
const BLOCK_SHADER := preload("res://dig_block.gdshader")
const DwarfView := preload("res://dwarf_view.gd")


class Particle:
	var pos: Vector3
	var vel: Vector3
	var axis: Vector3
	var spin: float
	var angle: float
	var size: float
	var age := 0.0  # under 0: not loose yet
	var life: float
	var color: Color
	var floor_y: float
	var alpha := 1.0
	var least := CHIP_SIZE.x  # the smallest of its kind: `_screen_floor`


## Set by main.gd before this node enters the tree.
var sim: TerrierSim
var dwarf: DwarfView
var camera: Camera3D
var slice: TerrierSlice
var world: TerrierView
## Camera shake multiplier, one of SHAKE_STEPS.
var shake_scale: float = SHAKE_STEPS[0]
## False: this dwarf's hits leave the camera alone (one DigFeel drives it).
var shakes_camera := true

var _freeze_left := 0.0
var _squash_t := INF
var _squash_amp := 0.0
var _shake_t := 0.0
var _shake_time := 0.0
var _shake_px := 0.0
var _shake_phase := 0.0
var _block := Vector3i.ZERO
var _block_dug := false  # the overlay shows cracks on _block (it is being dug)
var _damage := 0.0
var _shown_damage := 0.0  # it catches up: a bite opens
var _flash_t := INF
var _chips: Array[Particle] = []
var _dust: Array[Particle] = []
var _chip_mesh: MultiMeshInstance3D
var _dust_mesh: MultiMeshInstance3D
var _overlay: MeshInstance3D
var _overlay_material: ShaderMaterial
## The overlay's shape: a box over a cube, a wedge over a ramp.
var _cover_box: BoxMesh
var _cover_wedge: Mesh
## The rise of the ramp being dug (zero for a cube), read on its first hit: it is gone on the
## breaking one.
var _block_rise := Vector3i.ZERO
var _map_flash: ColorRect
var _map_flash_t := INF
var _map_flash_time := 1.0
var _map_flash_peak := 0.0
var _map_flash_grow := 1.0


func _ready() -> void:
	name = "DigFeel%d" % dwarf.index
	# Before the dwarf view, which reads `clip_lag` and draws `body` in its own _process.
	process_priority = -1

	var chip := StandardMaterial3D.new()
	chip.vertex_color_use_as_albedo = true
	chip.vertex_color_is_srgb = true
	chip.roughness = 1.0
	# Before the eyes of the dwarf who strikes (dwarf_eye.gd), one chip filled the picture.
	chip.distance_fade_mode = BaseMaterial3D.DISTANCE_FADE_PIXEL_DITHER
	chip.distance_fade_min_distance = 0.2
	chip.distance_fade_max_distance = 0.38
	preload("res://xray.gd").keep_clear(chip)
	_chip_mesh = _pool("Chips", Props.chip(chip), MAX_CHIPS)

	var dust := StandardMaterial3D.new()
	dust.shading_mode = BaseMaterial3D.SHADING_MODE_UNSHADED
	dust.transparency = BaseMaterial3D.TRANSPARENCY_ALPHA
	dust.billboard_mode = BaseMaterial3D.BILLBOARD_ENABLED
	dust.billboard_keep_scale = true
	dust.vertex_color_use_as_albedo = true
	dust.vertex_color_is_srgb = true
	var soft := Gradient.new()
	soft.set_color(0, Color(1, 1, 1, 1))
	soft.set_color(1, Color(1, 1, 1, 0))
	var disc := GradientTexture2D.new()
	disc.gradient = soft
	disc.fill = GradientTexture2D.FILL_RADIAL
	disc.fill_from = Vector2(0.5, 0.5)
	disc.fill_to = Vector2(0.5, 0.0)
	disc.width = 32
	disc.height = 32
	dust.albedo_texture = disc
	var quad := QuadMesh.new()
	quad.material = dust
	_dust_mesh = _pool("Dust", quad, MAX_DUST)

	_overlay_material = ShaderMaterial.new()
	_overlay_material.shader = BLOCK_SHADER
	_cover_box = BoxMesh.new()
	_cover_box.size = Vector3.ONE * 1.5  # as far as a raw wall stands out (dig_block.gdshader ROUGH)
	_cover_box.material = _overlay_material
	_cover_wedge = wedge(Vector3.ONE * 1.04, _overlay_material)  # over the dig order marker (1.03), under the hover highlight (1.06)
	_overlay = MeshInstance3D.new()
	_overlay.name = "StruckBlock"
	_overlay.layers = DwarfEye.BOTH
	_overlay.mesh = _cover_box
	_overlay.cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_OFF
	_overlay.visible = false
	add_child(_overlay)

	_map_flash = ColorRect.new()
	_map_flash.name = "DigFlash"
	_map_flash.mouse_filter = Control.MOUSE_FILTER_IGNORE
	_map_flash.size = Vector2.ONE * slice.cell_size()
	_map_flash.pivot_offset = _map_flash.size / 2.0
	_map_flash.visible = false
	slice.add_child(_map_flash)


## The map flash lives under the map: it goes with the effects (a dwarf's view freed).
func _exit_tree() -> void:
	if is_instance_valid(_map_flash):
		_map_flash.queue_free()


## A wedge of `size` to lay over a ramp, its high side at -X (turned to the ramp's rise). However big, a prism's
## slope goes through its middle, so it lay in the ramp's own and the two flickered through each other: it is
## raised by WEDGE_LIFT.
static func wedge(size: Vector3, material: Material) -> ArrayMesh:
	var prism := PrismMesh.new()
	prism.left_to_right = 0.0
	prism.size = size
	var tool := SurfaceTool.new()
	tool.append_from(prism, 0, Transform3D(Basis.IDENTITY, Vector3.UP * WEDGE_LIFT))
	tool.set_material(material)
	return tool.commit()


## One draw call each, no shadow; instances are written in world space every frame they live.
func _pool(node_name: String, mesh: Mesh, count: int) -> MultiMeshInstance3D:
	var mm := MultiMesh.new()
	mm.transform_format = MultiMesh.TRANSFORM_3D
	mm.use_colors = true
	mm.mesh = mesh
	mm.instance_count = count
	mm.visible_instance_count = 0
	var node := MultiMeshInstance3D.new()
	node.name = node_name
	node.multimesh = mm
	node.cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_OFF
	# Instances fly anywhere near a dig; a fixed huge box skips recomputing bounds each frame.
	node.layers = DwarfEye.BOTH
	node.custom_aabb = AABB(Vector3.ONE * -1e4, Vector3.ONE * 2e4)
	node.visible = false
	add_child(node)
	return node


## Cycles the camera shake through SHAKE_STEPS; returns the new scale.
func cycle_shake() -> float:
	var i := SHAKE_STEPS.find(shake_scale)
	shake_scale = SHAKE_STEPS[(i + 1) % SHAKE_STEPS.size()]
	return shake_scale


## Connected to the dwarf view's `impact`: one sim dig_hit event. On a tree (`tree`), the chips fly
## off its trunk to both sides, in fresh wood and bark, with no crack box; its fall raises dust
## where it lands (`thud`, from main.gd).
func on_impact(e: Dictionary) -> void:
	var smoothing: bool = e.get("smoothing", false)  # the wall stays: no crack, nothing breaks
	var broke: bool = e.hit >= e.hits_needed and not smoothing
	var target: Vector3i = e.target
	if get_viewport().disable_3d:  # the 2D map is shown
		_map_ack(target, broke, e.color)
		return
	if target != _block or not broke:  # a broken ramp is no longer there to ask about
		_block_rise = sim.ramp_at(target)
	var n := Vector3(e.face)
	var centre := Vector3(target) + Vector3.ONE * 0.5
	var face := centre + n * 0.5
	var tree: bool = e.get("tree", false)
	if tree:  # the trunk (radius about 0.14 m where he strikes): chips fly off it, no crack box
		face = Vector3(target) + Vector3(0.5, 0.4, 0.5) + n * 0.15
	elif _block_rise != Vector3i.ZERO:
		var rise := Vector3(_block_rise)
		if n == Vector3.UP:  # the slope, through the cell's centre
			n = (Vector3.UP - rise).normalized()
			face = centre
		elif is_zero_approx(n.dot(rise)):  # a side: the triangle's centroid
			face += rise / 6.0 - Vector3.UP / 6.0
	elif n.y == 0.0 and target.y > sim.dwarf_cell(dwarf.index).y:  # over him: its foot is what he reaches
		face.y = target.y + 0.15
	if not tree:  # trees stand whole
		face.y = world.drawn_height(face.y)
		centre.y = world.drawn_height(centre.y)
	_freeze_left = maxf(_freeze_left, HITSTOP_BREAK if broke else HITSTOP_HIT)
	_squash_t = 0.0
	_squash_amp = SQUASH_BREAK if broke else SQUASH_HIT
	if shakes_camera and _in_view(target) and camera.is_position_in_frustum(face):
		_start_shake(SHAKE_BREAK_PX if broke else SHAKE_HIT_PX, SHAKE_BREAK_TIME if broke else SHAKE_HIT_TIME)
	var count := CHIPS_BREAK if broke else CHIPS_HIT
	var size_scale := CHIP_BREAK_SCALE if broke else 1.0
	if tree:  # the same on the breaking hit: more would hide the fall's start
		count = CHIPS_TREE
		size_scale = 1.0
		var side := n.cross(Vector3.UP).normalized()
		if side == Vector3.ZERO:  # struck from above
			side = Vector3.RIGHT
		for out in [side, -side]:
			_spawn_chips(face, out, WOOD_CHIP, e.color, count / 2, size_scale)
	else:
		if target.y > sim.dwarf_cell(dwarf.index).y:
			_spawn_grit(target, n, e.color, broke)
		if not _over_cut(target):
			_spawn_chips(face, n, e.color, e.top_color, count, size_scale)
		if not smoothing and not _over_cut(target):
			_spawn_chunks(face, n, e.color, CHUNKS_BREAK if broke else CHUNKS_HIT)
	if target != _block:
		_shown_damage = 0.0 if e.hit <= 1 else float(e.hit - 1) / e.hits_needed
	_block = target
	if tree or smoothing:
		_block_dug = false
	elif broke:
		if not _over_cut(target):
			_spawn_dust(centre - Vector3.UP * (0.2 if _block_rise != Vector3i.ZERO else 0.0), e.color)
		_block_dug = false
	else:
		_block_dug = true
		_damage = float(e.hit) / e.hits_needed
		var light := world.figure_fade_at(face + n * 0.3)
		_overlay_material.set_shader_parameter("side", Vector3(e.face))
		_overlay_material.set_shader_parameter("struck", (face - centre).clampf(-0.5, 0.5))
		_overlay_material.set_shader_parameter("rock", e.color)
		var shone := Vector3(light.r, light.g, light.b) * Vector3(light.r, light.g, light.b)
		_overlay_material.set_shader_parameter("light", shone if world.is_outdoors(dwarf.position) else shone * LAMPLIT)
		_flash_t = 0.0
	_draw_all()  # this frame already ran _process: show the impact now


func _process(delta: float) -> void:
	# Hit-stop: `frozen` seconds of this frame do not count for the swing, debris or flashes.
	var frozen := minf(delta, _freeze_left)
	_freeze_left -= frozen
	var visual := delta - frozen
	dwarf.clip_lag = maxf(0.0, dwarf.clip_lag + frozen - visual * HITSTOP_CATCHUP)
	_squash_t += visual
	_flash_t += visual
	_shake_t += GameSpeed.real(delta)  # through the hit-stop and a pause: the camera's time
	_map_flash_t += delta
	if _block_dug and sim.dwarf_activity(dwarf.index) != "digging":
		_block_dug = false
	_shown_damage = move_toward(_shown_damage, _damage, visual / BITE_TIME * maxf(_damage - _shown_damage, 0.05))
	_step_chips(visual)
	_step_dust(visual)
	_draw_all()


## Whether the dig of `target` is in view: with the level cut, on the shown level (the block's or the
## digger's); in the whole world, not under the ground.
func _in_view(target: Vector3i) -> bool:
	if world.level_mode():
		return sim.view_level() in [target.y, sim.dwarf_cell(dwarf.index).y]
	return not world.is_buried(dwarf.position)


func _start_shake(px: float, time: float) -> void:
	var peak := px * shake_scale
	if peak <= 0.0 or peak < _shake_px * _shake_envelope():
		return  # a stronger shake is still running
	_shake_px = peak
	_shake_time = time
	_shake_t = 0.0
	_shake_phase = randf() * TAU


func _shake_envelope() -> float:
	if _shake_t >= _shake_time:
		return 0.0
	return pow(1.0 - _shake_t / _shake_time, 2.0)


func _spawn_chips(face: Vector3, n: Vector3, side_color: Color, top_color: Color, count: int,
		size_scale: float) -> void:
	var u := n.cross(Vector3.UP).normalized() if absf(n.y) < 0.99 else Vector3.RIGHT
	var v := n.cross(u)
	# Twice: the rock's own grey is bluer than the stones it leaves, and stood out by a lamp.
	var light := world.figure_fade_at(face + n * 0.3).linear_to_srgb()
	light *= light
	for i in count:
		var p := Particle.new()
		p.pos = face + n * 0.06 + u * randf_range(-CHIP_SPREAD, CHIP_SPREAD) \
			+ v * randf_range(-CHIP_SPREAD, CHIP_SPREAD)
		p.vel = n * randf_range(CHIP_OUT_SPEED.x, CHIP_OUT_SPEED.y) \
			+ Vector3.UP * randf_range(CHIP_UP_SPEED.x, CHIP_UP_SPEED.y) \
			+ u * randf_range(-CHIP_SIDE_SPEED, CHIP_SIDE_SPEED)
		if absf(n.y) > 0.5:  # top or bottom face: spread around it
			p.vel += v * randf_range(-CHIP_SIDE_SPEED, CHIP_SIDE_SPEED)
		p.axis = Vector3(randf_range(-1, 1), randf_range(-1, 1), randf_range(-1, 1)).normalized()
		p.spin = randf_range(8.0, 18.0)
		p.angle = randf() * TAU
		p.size = randf_range(CHIP_SIZE.x, CHIP_SIZE.y) * size_scale
		p.life = randf_range(CHIP_LIFE.x, CHIP_LIFE.y)
		p.color = side_color.lerp(top_color, randf()) * randf_range(0.85, 1.1) * light
		p.color.a = 1.0
		p.floor_y = dwarf.position.y  # the ground the dwarf stands on
		_add(_chips, p, MAX_CHIPS)


## Whether the level cut takes `block` away.
func _over_cut(block: Vector3i) -> bool:
	return world.level_mode() and block.y > sim.view_level()


## Grit and dust that come down from the foot of the block `target`, struck over him on its side `n`, or from the cut when that is lower.
func _spawn_grit(target: Vector3i, n: Vector3, color: Color, broke: bool) -> void:
	var from := Vector3(target) + Vector3(0.5, 0.0, 0.5) + Vector3(n.x, 0.0, n.z) * 0.62
	from.y = world.drawn_height(from.y)
	if _over_cut(target) and not world.is_in_tall_room(Vector3(dwarf.position.x, dwarf.real_y + 0.01, dwarf.position.z)):
		from.y = maxf(minf(from.y, world.cut_height()), dwarf.position.y + DwarfView.HEIGHT)
	var light := world.figure_fade_at(Vector3(dwarf.position.x, dwarf.real_y + 0.1, dwarf.position.z)).linear_to_srgb()
	var pale := color.lerp(Color.WHITE, GRIT_PALE) * light
	for i in GRIT_BREAK if broke else GRIT_HIT:
		var p := Particle.new()
		p.pos = from + Vector3(randf_range(-GRIT_SPREAD, GRIT_SPREAD), randf_range(-0.05, 0.0), randf_range(-GRIT_SPREAD, GRIT_SPREAD))
		p.vel = Vector3(randf_range(-0.35, 0.35), randf_range(-0.4, 0.0), randf_range(-0.35, 0.35))
		p.axis = Vector3(randf_range(-1, 1), randf_range(-1, 1), randf_range(-1, 1)).normalized()
		p.spin = randf_range(6.0, 14.0)
		p.angle = randf() * TAU
		p.size = randf_range(GRIT_SIZE.x, GRIT_SIZE.y) * (CHIP_BREAK_SCALE if broke else 1.0)
		p.least = GRIT_SIZE.x
		p.age = -randf() * GRIT_OVER
		p.life = randf_range(GRIT_LIFE.x, GRIT_LIFE.y)
		p.color = pale * randf_range(0.8, 1.1)
		p.color.a = 1.0
		p.floor_y = dwarf.position.y
		_add(_chips, p, MAX_CHIPS)
	for i in VEIL_PUFFS * (2 if broke else 1):
		var p := Particle.new()
		p.pos = from + Vector3(randf_range(-0.2, 0.2), -0.1 - 0.12 * i, randf_range(-0.2, 0.2))
		p.vel = Vector3.DOWN * VEIL_FALL
		p.life = DUST_LIFE * randf_range(0.9, 1.3)
		p.color = color.lerp(Color.WHITE, DUST_WHITEN) * light
		p.alpha = VEIL_ALPHA
		_add(_dust, p, MAX_DUST)


## Pieces of rock, big ones, that come off the struck face and fall before it.
func _spawn_chunks(face: Vector3, n: Vector3, color: Color, count: int) -> void:
	var from := _chips.size()
	_spawn_chips(face, n, color, color, count, 1.0)
	for p in _chips.slice(maxi(mini(from, MAX_CHIPS - count), 0)):
		p.size = randf_range(CHUNK_SIZE.x, CHUNK_SIZE.y)
		p.vel = p.vel * Vector3(0.55, 0.5, 0.55)
		p.spin *= 0.5
		p.life += 0.35


## A felled tree's crown hits the ground at `at`: dust in its leaves' colour (`color`), faded.
func thud(at: Vector3, color: Color) -> void:
	_spawn_dust(at, color)


func _spawn_dust(centre: Vector3, color: Color) -> void:
	var tint := color.lerp(Color.WHITE, DUST_WHITEN) * world.figure_fade_at(centre).linear_to_srgb()
	for i in DUST_PUFFS:
		var p := Particle.new()
		var out := Vector3(randf_range(-1, 1), 0, randf_range(-1, 1))
		p.pos = centre + out * 0.35 + Vector3.UP * randf_range(-0.3, 0.1)
		p.vel = out * 0.4 + Vector3.UP * DUST_RISE
		p.life = DUST_LIFE * randf_range(0.8, 1.2)
		p.color = tint
		_add(_dust, p, MAX_DUST)


func _add(pool: Array[Particle], p: Particle, cap: int) -> void:
	if pool.size() >= cap:
		pool.remove_at(0)
	pool.append(p)


## How much bigger than their own size particles are drawn so that one `min_size` metres big shows
## at least `min_px` px of a 720 px view at the current zoom.
func _screen_floor(min_size: float, min_px: float) -> float:
	return maxf(1.0, min_px * camera.size / 720.0 / min_size)


func _step_chips(dt: float) -> void:
	if dt <= 0.0:
		return
	var i := 0
	while i < _chips.size():
		var p := _chips[i]
		p.age += dt
		if p.age >= p.life:
			_chips.remove_at(i)
			continue
		if p.age < 0.0:
			i += 1
			continue
		p.vel.y -= CHIP_GRAVITY * dt
		p.pos += p.vel * dt
		var bottom := p.floor_y + p.size * _screen_floor(p.least, CHIP_MIN_PX) * 0.5
		if p.pos.y < bottom and p.vel.y < 0.0:
			p.pos.y = bottom
			p.vel = Vector3(p.vel.x * 0.5, -p.vel.y * CHIP_BOUNCE, p.vel.z * 0.5)
			p.spin *= 0.5
		p.angle += p.spin * dt
		i += 1


func _step_dust(dt: float) -> void:
	if dt <= 0.0:
		return
	var i := 0
	while i < _dust.size():
		var p := _dust[i]
		p.age += dt
		if p.age >= p.life:
			_dust.remove_at(i)
			continue
		p.pos += p.vel * dt
		p.vel *= exp(-3.0 * dt)
		i += 1


## Pushes the current state to the nodes and the dwarf.
func _draw_all() -> void:
	# With the level cut, what a dig above it throws is cut away with its block, but for what comes down where he is shown.
	visible = not _over_cut(_block) or sim.dwarf_cell(dwarf.index).y <= sim.view_level()
	_draw_chips()
	_draw_dust()
	_draw_block()
	_draw_dwarf()
	if shakes_camera:
		_draw_shake()
	_draw_map_flash()


func _draw_chips() -> void:
	var mm := _chip_mesh.multimesh
	mm.visible_instance_count = _chips.size()
	_chip_mesh.visible = not _chips.is_empty()
	for i in _chips.size():
		var p := _chips[i]
		var grow := _screen_floor(p.least, CHIP_MIN_PX)
		var s := p.size * grow * clampf((p.life - p.age) / CHIP_SHRINK, 0.0, 1.0) if p.age >= 0.0 else 0.0
		mm.set_instance_transform(i, Transform3D(Basis(p.axis, p.angle).scaled(Vector3.ONE * s), p.pos))
		mm.set_instance_color(i, p.color)


func _draw_dust() -> void:
	var mm := _dust_mesh.multimesh
	mm.visible_instance_count = _dust.size()
	_dust_mesh.visible = not _dust.is_empty()
	var grow := _screen_floor(DUST_SIZE.x, DUST_MIN_PX)
	for i in _dust.size():
		var p := _dust[i]
		var k := p.age / p.life
		var s := lerpf(DUST_SIZE.x, DUST_SIZE.y, 1.0 - pow(1.0 - k, 2.0)) * grow
		mm.set_instance_transform(i, Transform3D(Basis.from_scale(Vector3.ONE * s), p.pos))
		mm.set_instance_color(i, Color(p.color, DUST_ALPHA * p.alpha * pow(1.0 - k, 1.5)))


func _draw_block() -> void:
	var scale := 1.0
	var flash := 0.0
	var damage := 0.0
	if _block_dug and not _over_cut(_block):
		flash = FLASH_HIT * clampf(1.0 - _flash_t / FLASH_TIME, 0.0, 1.0)
		scale = 1.0 + BULGE * flash / FLASH_HIT
		damage = _shown_damage
	else:
		_overlay.visible = false
		return
	_overlay.visible = true
	_overlay.mesh = _cover_box if _block_rise == Vector3i.ZERO else _cover_wedge
	_overlay.rotation.y = atan2(_block_rise.z, -_block_rise.x)  # the wedge's -X high side to the rise
	_overlay.position = Vector3(_block) + Vector3.ONE * 0.5
	_overlay.scale = Vector3.ONE * scale
	# A block of a low level: as low as it is drawn, its foot where it was.
	var tall: float = world.drawn_height(_block.y + 1.0) - _block.y
	if tall < 0.99:
		_overlay.scale.y = maxf(tall, 0.001) * scale
		_overlay.position.y = _block.y + 0.5 * tall
	_overlay_material.set_shader_parameter("bitten", _block_rise == Vector3i.ZERO)
	_overlay_material.set_shader_parameter("flash", flash)
	_overlay_material.set_shader_parameter("damage", damage)
	_overlay_material.set_shader_parameter("seed", Vector3(_block) * 1.37)


func _draw_dwarf() -> void:
	var sy := 1.0
	if _squash_t < 1.0:
		sy -= _squash_amp * exp(-_squash_t / SQUASH_DECAY) * cos(TAU * SQUASH_HZ * _squash_t)
	var before: float = sim.dwarf_next_hit_in(dwarf.index)  # -1 when not digging
	if before >= 0.0 and dwarf.clip_lag == 0.0:
		# Rises while the pick goes up and is cocked, drops to nothing over the strike.
		sy += WINDUP_STRETCH * (1.0 - smoothstep(0.12, 0.35, before)) * smoothstep(0.0, 0.08, before)
	var wide := 1.0 / sqrt(sy)  # keeps the volume
	dwarf.body.scale = Vector3(wide, sy, wide)


func _draw_shake() -> void:
	var env := _shake_envelope()
	if env <= 0.0:
		if camera.h_offset != 0.0 or camera.v_offset != 0.0:
			camera.h_offset = 0.0
			camera.v_offset = 0.0
		return
	var units := _shake_px * env * camera.size / 720.0
	var w := TAU * SHAKE_HZ * _shake_t
	camera.v_offset = units * cos(w)  # starts as a kick: the view jolts down with the strike
	camera.h_offset = units * 0.5 * sin(0.77 * w + _shake_phase)


func _map_ack(target: Vector3i, broke: bool, color: Color) -> void:
	var cs := slice.cell_size()
	# Only if the map shows this block (or showed it, for a block just broken): nothing above it
	# up to the shown level.
	var seen: Dictionary = slice.pick((Vector2(target.x, target.z) + Vector2(0.5, 0.5)) * cs)
	if target.y > sim.view_level() or (seen.hit and seen.block.y > target.y):
		return
	slice.dig_ack(dwarf.index, target, broke, color)
	_map_flash.position = Vector2(target.x, target.z) * cs
	_map_flash_peak = MAP_FLASH_BREAK if broke else MAP_FLASH_HIT
	_map_flash_time = MAP_FLASH_BREAK_TIME if broke else MAP_FLASH_HIT_TIME
	_map_flash_grow = MAP_BREAK_GROW if broke else 1.0
	_map_flash_t = 0.0
	_draw_map_flash()


func _draw_map_flash() -> void:
	if _map_flash_t >= _map_flash_time:
		_map_flash.visible = false
		return
	var k := _map_flash_t / _map_flash_time
	_map_flash.visible = true
	_map_flash.color = Color(1.0, 0.97, 0.88, _map_flash_peak * (1.0 - k))
	_map_flash.scale = Vector2.ONE * lerpf(1.0, _map_flash_grow, 1.0 - pow(1.0 - k, 2.0))
