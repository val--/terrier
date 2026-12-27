extends RefCounted
## Shots 96 (`--greetings-only`, in no other run): dwarves with nothing to do, run by hand for RUN game
## seconds: the first wave of one who comes to chat, as it is given (96a) and answered (96b), and the first
## greeting of two who pass (96c, 96d). Fails if nobody comes waving, or if two greet twice within
## Greetings.AGAIN, or the same way, though they chat many times.

const Greetings := preload("res://greetings.gd")
const COUNT := 7
const RUN := 300.0
## The view's height, close up (metres).
const CLOSE := 5.0

var kit
var main: Node3D


func _init(shot_kit) -> void:
	kit = shot_kit
	main = kit.main


func run() -> bool:
	main.sim.set_dwarf_count(COUNT)
	main.sim.set_free_time(true)
	main.sim.set_needs(false)
	main.add_dwarf_views()
	main.set_view_2d(false)
	main.set_level_cut(false)
	await kit.park_mouse()
	await kit.stop_time()
	var filmed := {}
	var chats := {}
	var with := {}
	var t := 0.0
	var told: Array = main.greetings.told
	while t < RUN:
		var before := told.size()
		kit.step(0.05)
		t += 0.05
		for i in COUNT:
			var other: int = main.sim.dwarf_chat_partner(i)
			if other > i and with.get(i, -1) != other:
				chats[Vector2i(i, other)] = chats.get(Vector2i(i, other), 0) + 1
			with[i] = other
		if told.size() > before and told[-1].why != "chat" and not filmed.has(told[-1].why):
			var g: Dictionary = told[-1]
			filmed[g.why] = true
			var name: String = {"coming": "96a", "passing": "96c"}[g.why]
			await _film(g, 0.75, name + "_greets")
			await _film(g, 0.6, name.replace("a", "b").replace("c", "d") + "_answers")
			t += 1.35
	var last := {}
	var by := {}
	for g in told:
		var pair := Vector2i(mini(g.a, g.b), maxi(g.a, g.b))
		if g.at - last.get(pair, -INF) < Greetings.AGAIN or g.how == g.answer and g.how == "wave":
			return kit.fail("greetings shots: %s greeted again: %s" % [pair, g])
		last[pair] = g.at
		by[g.why] = by.get(g.why, 0) + 1
	print("greetings %d in %d s: %s; chats %d" % [told.size(), int(t), by, chats.values().reduce(func(a, b): return a + b, 0)])
	if not by.has("coming"):
		return kit.fail("greetings shots: nobody came waving")
	return true


## `seconds` on, the two of `g` close up. The game runs by itself meanwhile, a step a
## frame, as his gestures take.
func _film(g: Dictionary, seconds: float, name: String) -> void:
	main.rig.position = (main.dwarves[g.a].position + main.dwarves[g.b].position) / 2.0
	main.rig.set_zoom(CLOSE)
	Engine.time_scale = 1.0
	await kit.seconds(seconds)
	await kit.shot(name)
	await kit.stop_time()
