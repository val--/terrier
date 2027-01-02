extends Node
## The meadow's own sounds: the wind, and the birds by day (docs/interface.md, "Sounds"). main.gd makes one and has it `follow` the view.
##
## The wind is two loops (tools/make-sounds): the open air, louder from high up, and the leaves, as many as there are trees round the point looked at.
## The leaves rise with the gust that is seen going through them (wind.gdshaderinc), when the view is near enough to tell one.
##
## A bird sits in a tree that stands near there, and sings a few phrases from it before another does, somewhere else: fell the trees and there are none.
## Each kind has its hours; they are most at dawn, few in the afternoon, and silent at night.
##
## Under the meadow all of it goes, level by level, duller and softer (the AIR bus of sounds.gd). It runs on the player's time: at 4x the birds
## do not hurry. The pause lets the wind die down, as it holds the trees.

const Sounds := preload("res://sounds.gd")
const TreeCrowns := preload("res://tree_crowns.gd")
const GameSpeed := preload("res://game_speed.gd")

const WIND := preload("res://sounds/air_wind_1.wav")
const LEAVES := preload("res://sounds/air_leaves_1.wav")
## How loud each is at its most (dB).
const WIND_LOUD := -19.0
const LEAVES_LOUD := -21.0
## Under this much of it (dB) a loop is stopped.
const SILENT := -60.0
## The open air, near the ground and from high up, between these heights of the view (metres).
const LOW_WIND := 0.45
const HEIGHTS := [20.0, 110.0]
## The trees within `ROUND` squares of TreeCrowns' make all of the leaves' sound at so many; counted again each COUNTED seconds.
const ROUND := 1
const WOODED := 14.0
const COUNTED := 0.5
## What a lull leaves of the leaves' sound; and the view's height past which the gusts are not told from each other.
const LULL := 0.3
const GUSTS_TOLD := 50.0
## How fast what is heard changes, per second.
const EASE := 2.5
const PAUSE_EASE := 9.0
## The levels under the meadow until nothing is left, how dull it is there, and what the planning view keeps.
const DEEP := 4.0
const DULL_HZ := 350.0
const CLEAR_HZ := 19000.0
const PLANNED := 0.5

## By the hour, how many birds begin to sing in a minute, each a few phrases.
const SINGERS := [[0.0, 0.0], [4.4, 0.0], [5.2, 5.0], [6.3, 7.0], [8.5, 4.0], [12.0, 2.2], [15.5, 1.8], [18.0, 3.0], [19.6, 4.0], [20.7, 0.0], [24.0, 0.0]]
## Each kind: its hours, how often beside the others, how far its tree is from the point looked at (metres).
const BIRDS := {
	"bird_blackbird": {"hours": [[4.4, 9.0], [17.0, 20.8]], "often": 3.0, "away": [7.0, 26.0]},
	"bird_robin": {"hours": [[4.8, 11.0], [16.5, 20.5]], "often": 2.0, "away": [6.0, 20.0]},
	"bird_tit": {"hours": [[6.0, 18.0]], "often": 2.0, "away": [6.0, 24.0]},
	"bird_finch": {"hours": [[6.0, 18.5]], "often": 2.0, "away": [6.0, 24.0]},
	"bird_sparrow": {"hours": [[7.0, 19.0]], "often": 1.5, "away": [5.0, 18.0]},
	"bird_cuckoo": {"hours": [[6.0, 12.0]], "often": 0.5, "away": [25.0, 45.0]},
}
const PHRASES := [2, 4]
## Seconds from one phrase to the next, and how many birds sing at once at the most.
const BETWEEN := [3.2, 6.0]
const MOST := 3
## How high in its tree, of the tree's levels.
const PERCH := 0.8
const TRIES := 12

var _sounds: Sounds
var _crowns: TreeCrowns
var _wind := AudioStreamPlayer.new()
var _leaves := AudioStreamPlayer.new()
## Each: {kind, tree (its prop), left (phrases), wait (seconds)}.
var _singers := []
var _open := -1.0
var _going := 1.0
var _high := 0.0
var _wood := 0.0
var _wooded := 0.0
var _count_in := 0.0
var _draws := RandomNumberGenerator.new()


func _init(sounds: Sounds, crowns: TreeCrowns) -> void:
	name = "Ambience"
	_sounds = sounds
	_crowns = crowns
	for one: Array in [[_wind, WIND], [_leaves, LEAVES]]:
		var loop: AudioStreamWAV = one[1]
		loop.loop_mode = AudioStreamWAV.LOOP_FORWARD
		loop.loop_end = roundi(loop.get_length() * loop.mix_rate)
		one[0].stream = loop
		one[0].bus = Sounds.AIR
		add_child(one[0])


## Once a frame: the view looks at `at` and is `tall` metres high there, at `hour`, with so much of the `open` air (0 to 1). `wind`: as the shaders
## have it, its time and its strength. `real`: the seconds of the player's time.
func follow(at: Vector3, tall: float, hour: float, open: float, wind: Vector2, real: float) -> void:
	var first := _open < 0.0
	var by := 1.0 if first else 1.0 - exp(-EASE * real)
	_open = lerpf(maxf(_open, 0.0), open, by)
	if absf(_open - open) < 0.002:
		_open = open
	_going = move_toward(_going, 0.0 if GameSpeed.paused() else 1.0, PAUSE_EASE * real)
	_count_in -= real
	if _count_in <= 0.0:
		_count_in = COUNTED
		_wooded = minf(1.0, _trees_round(at) / WOODED)
	_wood = lerpf(_wood, _wooded, by)
	_high = lerpf(_high, smoothstep(HEIGHTS[0], HEIGHTS[1], tall), by)
	var bus := AudioServer.get_bus_index(Sounds.AIR)
	AudioServer.set_bus_volume_db(bus, linear_to_db(maxf(_open, 0.0001)))
	(AudioServer.get_bus_effect(bus, 0) as AudioEffectLowPassFilter).cutoff_hz = DULL_HZ * pow(CLEAR_HZ / DULL_HZ, _open)
	var told := clampf(1.0 - tall / GUSTS_TOLD, 0.0, 1.0)
	var gust := lerpf(0.55, gust_at(Vector2(at.x, at.z), wind.x), told)
	_blow(_wind, WIND_LOUD, wind.y * lerpf(LOW_WIND, 1.0, _high) * lerpf(0.8, 1.0, gust))
	_blow(_leaves, LEAVES_LOUD, wind.y * _wood * lerpf(LULL, 1.0, gust) * (1.0 - 0.7 * _high))
	if not GameSpeed.paused():
		_birds(at, hour, real)


## The gust over `at` (x, z), 0 to 1, as `lean` of wind.gdshaderinc has it.
static func gust_at(at: Vector2, time: float) -> float:
	const WAY := Vector2(0.93, 0.37)
	var along := at.dot(WAY)
	var across := at.dot(Vector2(-WAY.y, WAY.x))
	var gust := 0.5 + 0.5 * sin(along * 0.32 - time * 1.15 + 0.9 * sin(across * 0.21 + time * 0.13))
	return gust * gust


## `loop` at `share` of its `loud`, stopped when nothing of it is heard.
func _blow(loop: AudioStreamPlayer, loud: float, share: float) -> void:
	var db := loud + linear_to_db(maxf(share * _going, 0.00001))
	var heard := db > SILENT and _open > 0.0 and _sounds.volume > 0.0
	if heard:
		loop.volume_db = db
	if heard != loop.playing:
		if heard:
			loop.play(_draws.randf() * loop.stream.get_length())
		else:
			loop.stop()


func _trees_round(at: Vector3) -> int:
	var square := Vector2i((Vector2(at.x, at.z) / TreeCrowns.TREE_SQUARE).floor())
	var many := 0
	for x in range(square.x - ROUND, square.x + ROUND + 1):
		for z in range(square.y - ROUND, square.y + ROUND + 1):
			many += _crowns._tree_squares.get(Vector2i(x, z), []).size()
	return many


func _birds(at: Vector3, hour: float, real: float) -> void:
	if _open <= 0.0:
		_singers.clear()
		return
	for bird: Dictionary in _singers.duplicate():
		bird.wait -= real
		if bird.wait > 0.0:
			continue
		var tree: Variant = bird.tree
		if bird.left == 0 or not is_instance_valid(tree) or tree.has_meta("felled"):  # his tree goes, and he with it
			_singers.erase(bird)
			continue
		_sounds.sing(bird.kind, tree.position + Vector3.UP * (PERCH * tree.get_meta("height")))
		bird.left -= 1
		bird.wait = _draws.randf_range(BETWEEN[0], BETWEEN[1])
	if _singers.size() < MOST and _draws.randf() < singers_at(hour) / 60.0 * real:
		_settle(at, hour)


## How many birds begin to sing in a minute, at `hour`.
static func singers_at(hour: float) -> float:
	for i in range(1, SINGERS.size()):
		if hour <= SINGERS[i][0]:
			return remap(hour, SINGERS[i - 1][0], SINGERS[i][0], SINGERS[i - 1][1], SINGERS[i][1])
	return 0.0


## The kinds that sing at `hour`, each with how often.
static func kinds_at(hour: float) -> Dictionary:
	var out := {}
	for kind: String in BIRDS:
		for span: Array in BIRDS[kind].hours:
			if hour >= span[0] and hour <= span[1]:
				out[kind] = BIRDS[kind].often
	return out


## A bird comes to a tree round `at`, if one is found in a few tries.
func _settle(at: Vector3, hour: float) -> void:
	var kinds := kinds_at(hour)
	if kinds.is_empty():
		return
	var kind: String = kinds.keys()[_draws.rand_weighted(PackedFloat32Array(kinds.values()))]
	for i in TRIES:
		var way := Vector2.from_angle(_draws.randf() * TAU) * _draws.randf_range(BIRDS[kind].away[0], BIRDS[kind].away[1])
		var there: Array = _crowns._tree_squares.get(Vector2i(((Vector2(at.x, at.z) + way) / TreeCrowns.TREE_SQUARE).floor()), [])
		if not there.is_empty():
			var tree: Node3D = there[_draws.randi_range(0, there.size() - 1)][1]
			_singers.append({"kind": kind, "tree": tree, "left": _draws.randi_range(PHRASES[0], PHRASES[1]), "wait": 0.0})
			return
