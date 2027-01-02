extends Node3D
## What is heard of the colony: the pickaxes, the trees that fall, the footsteps (docs/interface.md, "Sounds"). The wind and the
## birds are ambience.gd's, which sings through here. A view concern only, as the
## dig effects: it is told what happened and never touches the simulation. main.gd makes one.
##
## The player's ear (`follow`) is over the point he looks at, as far as the view is tall: zoomed in, a place is heard from near; zoomed out,
## the steps are lost first and the work after. Left and right are the screen's.
## What he does not see, under the ground or on another level, is heard through the rock (the MUFFLED bus). The steps of a dwarf nobody sees are
## not heard at all: his feet are not worked out either (`DwarfView.be_seen`).
##
## The files are made by tools/make-sounds. Each happens with one of its variants, never the same twice in a row, a little higher or lower. The
## draws are this node's own, so a scripted run shows the same pictures with the sounds or without.

const GameSpeed := preload("res://game_speed.gd")

const FOLDER := "res://sounds/"
## How each is played: `loud` (dB), heard whole up to `near` metres then fading with the distance, not at all past `far`; of which pool.
const KINDS := {
	"pick_rock": {"loud": -7.0, "near": 9.0, "far": 140.0, "pool": "work"},
	"pick_earth": {"loud": -7.0, "near": 8.0, "far": 120.0, "pool": "work"},
	"pick_wood": {"loud": -6.0, "near": 9.0, "far": 140.0, "pool": "work"},
	"break_rock": {"loud": -4.0, "near": 10.0, "far": 150.0, "pool": "work"},
	"break_earth": {"loud": -6.0, "near": 9.0, "far": 130.0, "pool": "work"},
	"tree_crack": {"loud": -4.0, "near": 13.0, "far": 180.0, "pool": "trees"},
	"tree_land": {"loud": -1.0, "near": 16.0, "far": 220.0, "pool": "trees"},
	"step_grass": {"loud": -15.0, "near": 5.0, "far": 32.0, "pool": "steps"},
	"step_earth": {"loud": -14.0, "near": 5.0, "far": 32.0, "pool": "steps"},
	"step_rock": {"loud": -14.0, "near": 5.0, "far": 36.0, "pool": "steps"},
	"bird_tit": {"loud": -23.0, "near": 12.0, "far": 90.0, "pool": "birds"},
	"bird_finch": {"loud": -22.0, "near": 12.0, "far": 90.0, "pool": "birds"},
	"bird_robin": {"loud": -22.0, "near": 12.0, "far": 90.0, "pool": "birds"},
	"bird_sparrow": {"loud": -23.0, "near": 11.0, "far": 80.0, "pool": "birds"},
	"bird_blackbird": {"loud": -19.0, "near": 14.0, "far": 100.0, "pool": "birds"},
	"bird_cuckoo": {"loud": -19.0, "near": 16.0, "far": 130.0, "pool": "birds"},
}
## How many of each are heard at once. Past it a stroke or a tree takes the place of the oldest; a step or a bird is left out.
const POOLS := {"work": 12, "trees": 4, "steps": 8, "birds": 4}
## From what the ground is (TerrierSim.trodden; a hit's kind) to the sound's name.
const GROUNDS := {"Grass": "grass", "Dirt": "earth", "Rock": "rock"}
## A stroke on a wall worked smooth is lighter, in dB.
const SMOOTHING := -6.0
## Each is played this much higher or lower, and louder or softer (dB), at most.
const PITCH_VARIES := 0.06
const LOUD_VARIES := 1.5
## The steps are this much softer each time the game goes twice as fast (dB): there are twice as many.
const HURRIED := -3.0
## How far the ear is from the point looked at, of the view's height there.
const EAR_BACK := 0.55
## The sound's strengths the key goes through (sound_key.gd).
const VOLUMES: Array[float] = [1.0, 0.4, 0.0]
const BUS := "Game"
const MUFFLED := "Muffled"
## The wind's and the birds', as open as the view is to the sky (ambience.gd).
const AIR := "Air"
const MUFFLED_HZ := 700.0
const MUFFLED_DB := -7.0

## Told of each sound to play, whether a voice is left for it or not, for the checks (shots/sounds.gd).
signal played(kind: String, at: Vector3, bus: String)

## One of VOLUMES.
var volume := 1.0
var sim: TerrierSim
var _ear := AudioListener3D.new()
var _streams := {}
## By kind, the variant played last.
var _last := {}
var _voices := {}
## By pool, the voice to take next when all are busy: the oldest.
var _next := {}
var _draws := RandomNumberGenerator.new()
var _paused := false


func _init(of: TerrierSim) -> void:
	name = "Sounds"
	sim = of
	_add_buses()
	for kind: String in KINDS:
		var all: Array[AudioStream] = []
		while ResourceLoader.exists(_file(kind, all.size() + 1)):
			all.append(load(_file(kind, all.size() + 1)))
		if all.is_empty():
			push_error("no sound %s: tools/make-sounds, then the import" % _file(kind, 1))
		_streams[kind] = all
	for pool: String in POOLS:
		_voices[pool] = []
		_next[pool] = 0
		for i in POOLS[pool]:
			var voice := AudioStreamPlayer3D.new()
			voice.attenuation_filter_cutoff_hz = 20500.0  # no filter: MUFFLED is the only one
			voice.max_db = 3.0
			add_child(voice)
			_voices[pool].append(voice)
	add_child(_ear)


func _ready() -> void:
	_ear.make_current()


static func _file(kind: String, i: int) -> String:
	return "%s%s_%d.wav" % [FOLDER, kind, i]


## The buses outlive a game: a new one finds them there.
func _add_buses() -> void:
	if AudioServer.get_bus_index(BUS) >= 0:
		return
	var at := AudioServer.bus_count
	AudioServer.add_bus(at)
	AudioServer.set_bus_name(at, BUS)
	AudioServer.add_bus_effect(at, AudioEffectHardLimiter.new())  # a crowd at work never crackles
	AudioServer.add_bus(at + 1)
	AudioServer.set_bus_name(at + 1, MUFFLED)
	AudioServer.set_bus_send(at + 1, BUS)
	AudioServer.set_bus_volume_db(at + 1, MUFFLED_DB)
	var wall := AudioEffectLowPassFilter.new()
	wall.cutoff_hz = MUFFLED_HZ
	AudioServer.add_bus_effect(at + 1, wall)
	AudioServer.add_bus(at + 2)
	AudioServer.set_bus_name(at + 2, AIR)
	AudioServer.set_bus_send(at + 2, BUS)
	AudioServer.add_bus_effect(at + 2, AudioEffectLowPassFilter.new())


func set_volume(to: float) -> void:
	volume = to
	var bus := AudioServer.get_bus_index(BUS)
	AudioServer.set_bus_mute(bus, to <= 0.0)
	if to > 0.0:
		AudioServer.set_bus_volume_db(bus, linear_to_db(to))


## Once a frame: the ear goes with the view, and a game paused holds its sounds.
func follow(rig: Node3D, camera: Camera3D) -> void:
	var turned := camera.global_basis.orthonormalized()
	_ear.global_transform = Transform3D(turned, rig.global_position + turned.z * camera.size * EAR_BACK)
	if GameSpeed.paused() != _paused:
		_paused = GameSpeed.paused()
		for pool: Array in _voices.values():
			for voice: AudioStreamPlayer3D in pool:
				voice.stream_paused = _paused


## A dwarf's stroke (the sim's dig_hit), `seen` or not.
func strike(hit: Dictionary, seen: bool) -> void:
	var at := Vector3(hit.target) + Vector3.ONE * 0.5
	var bus := BUS if seen else MUFFLED
	if hit.tree:
		_play("pick_wood", at, bus)
		return
	var of := "rock" if hit.kind == "Rock" else "earth"
	if hit.smoothing:
		_play("pick_" + of, at, bus, SMOOTHING)
	else:
		_play(("break_" if hit.hit >= hit.hits_needed else "pick_") + of, at, bus)


## A tree's trunk gives, its foot at `at`.
func tree_gives(at: Vector3) -> void:
	_play("tree_crack", at, BUS)


## Its crown comes down at `at`.
func tree_lands(at: Vector3) -> void:
	_play("tree_land", at, BUS)


## A dwarf's foot comes down at `at`.
func step(at: Vector3) -> void:
	if volume <= 0.0 or _ear.global_position.distance_to(at) > KINDS.step_rock.far:
		return  # most of them: the ground there is not even asked
	var ground: String = GROUNDS.get(String(sim.trodden(at)), "")
	if not ground.is_empty():
		_play("step_" + ground, at, BUS, HURRIED * log(maxf(GameSpeed.going(), 1.0)) / log(2.0))


## A bird of `kind` sings at `at`.
func sing(kind: String, at: Vector3) -> void:
	_play(kind, at, AIR)


func _play(kind: String, at: Vector3, bus: String, louder := 0.0) -> void:
	var how: Dictionary = KINDS[kind]
	var all: Array = _streams[kind]
	if volume <= 0.0 or all.is_empty() or _ear.global_position.distance_to(at) > how.far:
		return
	played.emit(kind, at, bus)
	var voice := _voice(how.pool)
	if voice == null:
		return
	var which := _draws.randi_range(0, all.size() - 1)
	if which == _last.get(kind, -1):
		which = (which + 1) % all.size()
	_last[kind] = which
	voice.stream = all[which]
	voice.bus = bus
	voice.unit_size = how.near
	voice.max_distance = how.far
	voice.volume_db = how.loud + louder + _draws.randf_range(-LOUD_VARIES, LOUD_VARIES)
	voice.pitch_scale = _draws.randf_range(1.0 - PITCH_VARIES, 1.0 + PITCH_VARIES)
	voice.global_position = at
	voice.play()


## A voice of `pool` with nothing to say, else its oldest, or none for the steps and the birds.
func _voice(pool: String) -> AudioStreamPlayer3D:
	var all: Array = _voices[pool]
	for i in all.size():
		var at: int = (_next[pool] + i) % all.size()
		if not all[at].playing:
			_next[pool] = (at + 1) % all.size()
			return all[at]
	if pool == "steps" or pool == "birds":
		return null
	var oldest: AudioStreamPlayer3D = all[_next[pool]]
	_next[pool] = (_next[pool] + 1) % all.size()
	return oldest
