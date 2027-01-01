extends Node3D
## The dwarf in the wardrobe's portrait (wardrobe.gd), going through what the game has him do (MOVES):
## the clips dwarf_view.gd plays, as fast as there, with the same gestures (gestures.gd), load, tools
## and lying down, before the block, slope or ladder each needs. No simulation behind it: every move
## goes round for ever where he stands. `turn` is the turntable; `advance` moves it all.

const DwarfLooks := preload("res://dwarf_looks.gd")
const DwarfRig := preload("res://creator/dwarf_rig.gd")
const DwarfView := preload("res://dwarf_view.gd")
const Gestures := preload("res://gestures.gd")
const Stage := preload("res://creator/stage.gd")
const Mood := Gestures.Mood

## Metres a second, hurrying (TerrierSim.walk_speed, not), and up and down a ramp or a ladder: a block in
## as many ticks as path.rs has.
const HURRY := 2.0
const SLOPE := {"ramp_up": 1.0 / 1.2, "ramp_down": 2.0}
const LADDER := 1.0 / 1.2
## He stands this long at the end of a climb, before the next.
const CLIMB_REST := 0.6
## He is as large here as he is made, not as drawn in the game (DwarfView.SIZE): a block is this large by him.
const BLOCK := 1.0 / DwarfView.SIZE
## A slope goes from half a block to a block and a half ahead of him; he walks from the first of these to
## the second, and again (blocks).
const SLOPE_WALK := [-0.4, 2.3]
## From the side and a little behind: what he works at does not hide him.
const ASIDE := 1.95
const FRONT := 0.35
## What he can be seen doing. `clip`, "idle" if none; `mood`; `carry`, what he
## carries; `blocks`, [cell, kind, slope] (stage.gd `blocks`), him in the cell 0, 0, 0 facing z; `turn`,
## the side he is seen from; `mid`, the point in the picture's middle, and `far`, how much farther than
## for his portrait it is seen from.
const MOVES := [
	{"name": "Standing"},
	{"name": "Waving", "waves": true},
	{"name": "Idling", "mood": Mood.REST},
	{"name": "Talking", "mood": Mood.SPEAK},
	{"name": "Listening", "mood": Mood.LISTEN},
	{"name": "Walking", "clip": "walk"},
	{"name": "Hurrying", "clip": "run"},
	{"name": "Tired", "mood": Mood.TIRED},
	{"name": "Walking, tired", "clip": "walk", "mood": Mood.TIRED},
	{"name": "Carrying a stone", "clip": "walk", "carry": "stone"},
	{"name": "Carrying a log", "clip": "walk", "carry": "log"},
	{"name": "Carrying food", "clip": "walk", "carry": "ration"},
	{"name": "Digging", "clip": "dig", "turn": ASIDE, "mid": Vector3(0, 0.5, 0.4), "far": 0.95,
		"blocks": [[Vector3i(0, 0, 1), "rock", 0]]},
	{"name": "Climbing up", "clip": "climb_up", "turn": ASIDE, "mid": Vector3(0, 1.05, 0.6), "far": 1.75,
		"blocks": [[Vector3i(0, 0, 1), "grass", 0]]},
	{"name": "Climbing down", "clip": "climb_down", "turn": ASIDE, "mid": Vector3(0, 0.05, 0.5), "far": 1.75,
		"blocks": [[Vector3i(0, -1, 0), "grass", 0]]},
	{"name": "Up a slope", "clip": "ramp_up", "turn": ASIDE, "mid": Vector3(0, 1.05, 1.0), "far": 2.0,
		"blocks": [[Vector3i(0, 0, 1), "grass", 1], [Vector3i(0, 0, 2), "grass", 0]]},
	{"name": "Down a slope", "clip": "ramp_down", "turn": ASIDE, "mid": Vector3(0, 0.05, 1.0), "far": 2.0,
		"blocks": [[Vector3i(0, -1, 0), "grass", 0], [Vector3i(0, -1, 1), "grass", -1]]},
	{"name": "On a ladder", "clip": "ladder", "turn": 2.5, "mid": Vector3(0, 0.62, 0.1), "far": 1.15},
	{"name": "Eating", "clip": "eat", "mood": Mood.EAT, "mid": Vector3(0, 0.45, 0)},
	{"name": "Sleeping", "clip": "sleep", "mid": Vector3(0, 0.3, 0)},
]
## The ladder's rails and rungs, as the game's (mesher/props.rs): how far apart, how thick.
const RAILS := 0.45
const RUNGS := 8
const RAIL_WOOD := Color("6b4a2b")
const RUNG_WOOD := Color("a87b4a")

var rig: DwarfRig
var gestures: Gestures
var look := {}
## Which of MOVES he does.
var move := 0
var turn := FRONT

var _floor: Node3D  # what stands on the turntable, its `mid` over the axis
var _blocks: MeshInstance3D
var _ladder: Node3D
var _rungs: Node3D
var _held := {}  # what he carries -> its mesh, and "loaf"
var _hat: Node3D
var _pickaxe: MeshInstance3D
var _t := 0.0  # seconds into the move


## `items`: "stone", "log" and "ration" -> the mesh the game puts in his hands.
func _init(items: Dictionary) -> void:
	_floor = Node3D.new()
	add_child(_floor)
	rig = DwarfRig.new()
	rig.in_game = true
	_floor.add_child(rig)
	rig.build(DwarfLooks.base())
	for clip in rig.clip_names():
		rig.player.get_animation(clip).loop_mode = Animation.LOOP_NONE if clip.begins_with("climb") \
			else Animation.LOOP_LINEAR
	rig.feet.ground = func(x: float, z: float, _near: float) -> float:
		return _floor.to_global(Vector3(0.0, ground(_floor.to_local(Vector3(x, 0.0, z)).z), 0.0)).y
	gestures = Gestures.new(0)
	gestures.face = rig.face
	rig.skeleton.add_child(gestures)
	rig.skeleton.move_child(gestures, rig.feet.get_index())  # before the feet
	var wood := Props.rock_material()
	for kind in items:
		_hold(kind, items[kind], DwarfView.hold_on(rig, Gestures.ITEM_BONES[kind]), wood)
	var hands := DwarfView.hold_on(rig, "Eat_Loaf")
	hands.scale *= DwarfView.LOAF_SIZE
	_hold("loaf", items.ration, hands, wood)
	_pickaxe = rig.model.find_child("Pickaxe", true, false)
	for i in _pickaxe.mesh.get_surface_count():  # the game's shows through the rock
		var own: Material = _pickaxe.mesh.surface_get_material(i).duplicate()
		own.next_pass = null
		_pickaxe.set_surface_override_material(i, own)
	_held.log.rotation.x = PI / 2.0  # its axis along his facing
	_blocks = MeshInstance3D.new()
	_blocks.scale = Vector3.ONE * BLOCK
	_floor.add_child(_blocks)
	_build_ladder()


func _ready() -> void:
	play(0)


func _hold(kind: String, mesh: Mesh, on: Node3D, material: Material) -> void:
	var item := MeshInstance3D.new()
	item.mesh = mesh
	item.material_override = material  # the game's own shows through the ground
	on.add_child(item)
	_held[kind] = item


## Two rails, and rungs that go by as he climbs (`_ladder_goes`).
func _build_ladder() -> void:
	_ladder = Node3D.new()
	_ladder.scale = Vector3.ONE * BLOCK
	_ladder.position.z = (DwarfView.LADDER_FRONT - DwarfView.LADDER_REACH + 0.026) * BLOCK
	_floor.add_child(_ladder)
	for side in [-0.5, 0.5]:
		_bar(_ladder, Vector3(0.06, 2.6, 0.0525), Vector3(side * RAILS, 0.7, 0.0), RAIL_WOOD)
	_rungs = Node3D.new()
	_ladder.add_child(_rungs)
	for k in range(-4, 2 * RUNGS):
		_bar(_rungs, Vector3(RAILS - 0.06, 0.0375, 0.0375), Vector3(0.0, (k + 0.5) / RUNGS, 0.0), RUNG_WOOD)


func _bar(on: Node3D, size: Vector3, at: Vector3, colour: Color) -> void:
	var bar := MeshInstance3D.new()
	bar.mesh = BoxMesh.new()
	bar.mesh.size = size
	bar.position = at
	var wood := StandardMaterial3D.new()
	wood.albedo_color = colour
	wood.roughness = 0.95
	bar.material_override = wood
	on.add_child(bar)


## The ground's height `z` ahead of the middle of his cell, for his feet on a slope.
func ground(z: float) -> float:
	match MOVES[move].get("clip", ""):
		"ramp_up": return clampf(z / BLOCK - 0.5, 0.0, 1.0) * BLOCK
		"ramp_down": return -clampf(z / BLOCK - 0.5, 0.0, 1.0) * BLOCK
	return 0.0


## What the camera looks at (its height over the floor), and from how much farther than for a portrait.
func view() -> Vector2:
	var now: Dictionary = MOVES[move]
	var large := BLOCK if now.has("blocks") else 1.0
	return Vector2(now.get("mid", Vector3(0, 0.62, 0)).y, now.get("far", 1.0)) * large


## Has him do MOVES[`which`], from its beginning.
func play(which: int) -> void:
	var before: Dictionary = MOVES[move]
	move = posmod(which, MOVES.size())
	var now: Dictionary = MOVES[move]
	_t = 0.0
	if now.get("turn", FRONT) != before.get("turn", FRONT):  # else as the player turned him
		turn = now.get("turn", FRONT)
	var clip: String = now.get("clip", "idle")
	var walks: bool = clip in ["walk", "run", "ramp_up", "ramp_down"]
	var carries: String = now.get("carry", "")
	rig.player.play(clip, DwarfView.BLEND, _rate(now))
	rig.player.seek(0.0)
	var mid: Vector3 = now.get("mid", Vector3.ZERO) * (BLOCK if now.has("blocks") else 1.0)
	_floor.position = Vector3(-mid.x, 0.0, -mid.z)
	_blocks.mesh = Stage.blocks(now.blocks) if now.has("blocks") else null
	if _blocks.mesh != null:
		_blocks.material_override = Stage.block_material()
	_ladder.visible = clip == "ladder"
	for kind in _held:
		_held[kind].visible = kind == carries or kind == "loaf" and clip == "eat"
	_pickaxe.visible = clip == "dig"
	var sleeps := clip == "sleep"
	rig.rotation = Vector3(0.0, 0.0, PI / 2.0 if sleeps else 0.0)
	rig.feet.influence = 0.0 if clip.begins_with("climb") or clip in ["ladder", "eat", "sleep"] else 1.0
	if rig.face != null:
		rig.face.shut = sleeps
	gestures.carries = carries
	gestures.walking = walks
	gestures.running = clip == "run"
	gestures.downhill = clip == "ramp_down"
	gestures.curled = sleeps
	gestures.toils = clip in ["dig", "ladder"] or clip.begins_with("climb")
	gestures.load = DwarfView.LOADS.get(carries, 0.0)
	gestures.set_mood(now.get("mood", Mood.NONE))
	_lay_hat()
	_place()


## Puts `new_look` on him; asleep, his hat stays on the floor.
func dress(new_look: Dictionary) -> void:
	look = new_look
	DwarfLooks.dress(rig, look)
	gestures.bushy = DwarfLooks.bushy(look)
	_lay_hat()


## `delta` seconds on.
func advance(delta: float) -> void:
	_t += delta
	var now: Dictionary = MOVES[move]
	var clip: String = now.get("clip", "idle")
	if clip.begins_with("climb") and _t > rig.clip_length(clip) + CLIMB_REST:
		_t = 0.0
		rig.player.play(clip)
		rig.player.seek(0.0)
	if now.has("waves") and gestures._wave <= 0.0 and fmod(_t, 3.2) < 0.2:
		gestures.wave()
	_place()
	gestures.advance(delta)
	rig.player.advance(delta)


## Clip seconds per second: as fast as in the game.
func _rate(now: Dictionary) -> float:
	var clip: String = now.get("clip", "idle")
	match clip:
		"walk": return TerrierSim.walk_speed() / _ground_speed(clip)
		"run": return HURRY / _ground_speed(clip)
		"ramp_up", "ramp_down": return SLOPE[clip] / _ground_speed(clip)
		"ladder": return rig.clips.ladder.length / rig.clips.ladder.loop_rise_m * LADDER
	return 1.0


func _ground_speed(clip: String) -> float:
	return rig.clips[clip].ground_speed_heights_per_second * DwarfView.HEIGHT


## Where the move has him now, `_t` seconds in: along the climb's own path, up the slope; lying down.
func _place() -> void:
	rotation.y = turn
	var clip: String = MOVES[move].get("clip", "idle")
	var at := Vector3.ZERO
	if clip.begins_with("climb"):
		var root: Array = rig.clips[clip].root
		var frame := clampf(_t * rig.clips[clip].fps, 0.0, root.size() - 1.001)
		var from: Array = root[floori(frame)]
		var to: Array = root[floori(frame) + 1]
		var along := Vector2(from[0], from[1]).lerp(Vector2(to[0], to[1]), fmod(frame, 1.0))
		at = Vector3(0.0, along.y, along.x) * BLOCK
	elif clip == "dig":
		at.z = DwarfView.DIG_NEARER * BLOCK
	elif clip in SLOPE:
		at.z = (SLOPE_WALK[0] + fmod(_t * SLOPE[clip], SLOPE_WALK[1] - SLOPE_WALK[0])) * BLOCK
		at.y = ground(at.z)
	elif clip == "ladder":
		_rungs.position.y = -fmod(_t * LADDER, 1.0 / RUNGS)
	elif clip == "sleep":
		at = Vector3(DwarfView.LIE_SHIFT, DwarfView.LIE_LIFT, 0.0)
	rig.position = at
	rig.feet.body_y = rig.global_position.y if is_inside_tree() else at.y


## Asleep, his hat lies beside him; else it is on his head.
func _lay_hat() -> void:
	if look.is_empty():
		return
	if _hat != null:
		_hat.free()
		_hat = null
	var off: bool = MOVES[move].get("clip", "") == "sleep"
	if off and rig.worn("headwear") != "":
		_hat = rig.laid_down("headwear")
		if _hat != null:
			_hat.transform = Transform3D(Basis.from_scale(rig.scale), DwarfView.HAT_AT[0]) * _hat.transform
			_floor.add_child(_hat)
	DwarfLooks.doff(rig, look, off)
