extends RefCounted
## No shot (`--ambience-only`, in no other run): the wind and the birds (ambience.gd), the machine silent. Minutes of each are gone through at once
## (`follow` called by hand, the scene standing still). Fails unless birds sing at dawn more than at noon, each at its hours, from a tree that stands,
## and none at night, under the ground or where no tree is; a bird whose tree is felled is silent; the wind plays over the meadow and not deep under
## it, nor paused, nor with the sound off; the leaves are louder in a gust than in a lull, and not heard without trees; and both loops go round.

const ShotKit := preload("res://shots/kit.gd")
const Ambience := preload("res://ambience.gd")
const TreeCrowns := preload("res://tree_crowns.gd")
const Sounds := preload("res://sounds.gd")
const GameSpeed := preload("res://game_speed.gd")
const DT := 0.1
const MINUTES := 10.0
const TALL := 24.0

var kit: ShotKit
var main: Node3D
## Each bird heard: [kind, where].
var sung := []
var at := Vector3.ZERO


func _init(shot_kit: ShotKit) -> void:
	kit = shot_kit
	main = kit.main


func run() -> bool:
	await kit.park_mouse()
	main.sounds.played.connect(func(kind, where, _bus):
		if kind.begins_with("bird_"):
			sung.append([kind, where]))
	main.set_process(false)  # its own `follow` stands aside
	var air: Ambience = main.ambience
	at = _wood()
	var good := _hours(air) and _felled(air) and await _wind(air)
	main.set_process(true)
	return good


## The middle of the square with the most trees round it.
func _wood() -> Vector3:
	var best := Vector3.ZERO
	var most := 0
	for square: Vector2i in main.crowns._tree_squares:
		var middle := Vector3(square.x + 0.5, 0.0, square.y + 0.5) * TreeCrowns.TREE_SQUARE
		var many: int = main.ambience._trees_round(middle)
		if many > most:
			most = many
			best = middle
	print("ambience: %d trees round %s" % [most, best])
	return best


func _pass(air: Ambience, hour: float, where: Vector3, open: float, minutes := MINUTES) -> int:
	sung.clear()
	air._singers.clear()
	for i in roundi(minutes * 60.0 / DT):
		air.follow(where, TALL, hour, open, Vector2(i * DT, 1.0), DT)
	return sung.size()


func _hours(air: Ambience) -> bool:
	var many := {}
	for hour: float in [6.0, 12.5, 19.0, 23.0]:
		many[hour] = _pass(air, hour, at, 1.0)
		var kinds := {}
		for one in sung:
			kinds[one[0]] = kinds.get(one[0], 0) + 1
			if not main.crowns._tree_props.values().any(func(t): return Vector2(t.position.x, t.position.z).is_equal_approx(Vector2(one[1].x, one[1].z))):
				return kit.fail("ambience: a bird at %s, in no tree" % one[1])
		print("ambience: at %.1f, %.1f phrases a minute: %s" % [hour, many[hour] / MINUTES, kinds])
	for hour: float in [6.0, 12.5, 19.0]:
		if many[hour] == 0:
			return kit.fail("ambience: no bird at %s" % hour)
	if many[6.0] <= many[12.5] or many[23.0] != 0:
		return kit.fail("ambience: %s phrases by the hour" % many)
	for kind: String in Ambience.BIRDS:
		if Ambience.kinds_at(1.0).has(kind) or not range(0, 24).any(func(h): return Ambience.kinds_at(h).has(kind)):
			return kit.fail("ambience: %s at night, or never" % kind)
	if _pass(air, 6.0, at, 0.0) != 0:
		air._open = 0.0
		if _pass(air, 6.0, at, 0.0) != 0:
			return kit.fail("ambience: birds under the ground")
	if _pass(air, 6.0, Vector3(-500.0, 0.0, -500.0), 1.0) != 0:
		return kit.fail("ambience: birds with no tree")
	return true


func _felled(air: Ambience) -> bool:
	var tree: Node3D = main.crowns._tree_props.values()[0]
	sung.clear()
	air._singers.assign([{"kind": "bird_tit", "tree": tree, "left": 3, "wait": 0.0}])
	tree.set_meta("felled", true)
	air.follow(at, TALL, 23.0, 1.0, Vector2.DOWN, DT)
	tree.remove_meta("felled")
	return sung.is_empty() and air._singers.is_empty() or kit.fail("ambience: a bird sings in a felled tree")


func _wind(air: Ambience) -> bool:
	_pass(air, 23.0, at, 1.0, 0.1)
	if not air._wind.playing or not air._leaves.playing:
		return kit.fail("ambience: no wind in the wood")
	for loop: AudioStreamPlayer in [air._wind, air._leaves]:
		var wav: AudioStreamWAV = loop.stream
		loop.seek(wav.get_length() - 0.3)
		await kit.node.get_tree().create_timer(0.1).timeout
		OS.delay_msec(900)
		await kit.frames(2)
		if not loop.playing or wav.loop_mode != AudioStreamWAV.LOOP_FORWARD:
			return kit.fail("ambience: a loop ends")
	var loud := []
	for i in 120:  # over two gusts
		air.follow(at, 10.0, 23.0, 1.0, Vector2(i * DT, 1.0), DT)
		loud.append([Ambience.gust_at(Vector2(at.x, at.z), i * DT), air._leaves.volume_db])
	loud.sort_custom(func(a, b): return a[0] < b[0])
	print("ambience: the leaves from %.1f dB in a lull to %.1f in a gust" % [loud[0][1], loud[-1][1]])
	if loud[-1][1] - loud[0][1] < 3.0:
		return kit.fail("ambience: a gust is not heard")
	_pass(air, 23.0, Vector3(-500.0, 0.0, -500.0), 1.0, 0.3)
	if air._leaves.playing or not air._wind.playing:
		return kit.fail("ambience: leaves with no tree, or no wind there")
	_pass(air, 23.0, at, 0.0, 0.3)
	if air._wind.playing or air._leaves.playing:
		return kit.fail("ambience: wind deep under the ground")
	_pass(air, 23.0, at, 1.0, 0.1)
	main.sounds.volume = 0.0
	_pass(air, 23.0, at, 1.0, 0.01)
	if air._wind.playing:
		return kit.fail("ambience: wind with the sound off")
	main.sounds.volume = 1.0
	var speed := GameSpeed.speed
	GameSpeed.speed = 0.0
	_pass(air, 23.0, at, 1.0, 0.05)
	var held := not air._wind.playing
	GameSpeed.speed = speed
	_pass(air, 23.0, at, 1.0, 0.05)
	return held and air._wind.playing or kit.fail("ambience: the pause does not hold the wind, or for ever")
