extends RefCounted
## Shots 127 (`--speed-only`, in no other run): the keys that set how fast time goes (speed_keys.gd), clicked and by `,` and `.`. Fails unless each
## makes the game go as fast as it says, the one in use is lit, the pause goes on at the speed it was at, a speed picked while a room is laid out waits
## for it, and the top row's parts keep clear of each other, the whole help open or not.

const ShotKit := preload("res://shots/kit.gd")
const Layout := preload("res://shots/layout.gd")
const GameSpeed := preload("res://game_speed.gd")
## Real seconds measured, and how far off the ticks may be.
const LASTS := 2.0
const LEEWAY := 0.2

var kit: ShotKit
var main: Node3D


func _init(shot_kit: ShotKit) -> void:
	kit = shot_kit
	main = kit.main


func run() -> bool:
	await kit.park_mouse()
	var layout := Layout.new(kit)
	for i in [1, 2, 3]:
		await _click(i)
		var speed: float = main.speed_keys.SPEEDS[i]
		if not _is(speed, i):
			return false
		var ticks: int = main.sim.tick_count()
		var start := Time.get_ticks_usec()
		await kit.real_seconds(LASTS)
		var rate: float = (main.sim.tick_count() - ticks) / ((Time.get_ticks_usec() - start) / 1e6) / 10.0
		print("speed %d: %.2f" % [speed, rate])
		if absf(rate / speed - 1.0) > LEEWAY:
			return kit.fail("speed: %.2f times as fast at %d" % [rate, speed])
	if not await layout.hud_shot("127a_four"):
		return false
	await _click(0)
	if not _is(0.0, 0) or GameSpeed.going() != 4.0 or not await layout.hud_shot("127b_paused"):
		return kit.fail("speed: not paused")
	await _press(KEY_SPACE)
	if not _is(4.0, 3):
		return false
	for one in [[KEY_COMMA, 2.0, 2], [KEY_COMMA, 1.0, 1], [KEY_COMMA, 1.0, 1], [KEY_PERIOD, 2.0, 2]]:
		await _press(one[0])
		if not _is(one[1], one[2]):
			return false
	await _press(KEY_H)
	if not await layout.hud_shot("127c_help"):
		return false
	await _press(KEY_H)
	# As while a room is laid out.
	main._laying = true
	main._time_held = true
	GameSpeed.toggle_pause()
	main.pick_speed(4.0)
	if not GameSpeed.paused() or GameSpeed.going() != 4.0:
		return kit.fail("speed: the room does not hold the time")
	await kit.frames(3)  # no room: _hold_time lets go
	if not _is(4.0, 3):
		return false
	await _click(1)
	return _is(1.0, 1)


func _click(i: int) -> void:
	kit.click(main.speed_keys.keys[i].get_global_rect().get_center())
	await kit.frames(3)


func _press(key: Key) -> void:
	kit.key(key)
	await kit.frames(3)


func _is(speed: float, lit: int) -> bool:
	var shown: Array = range(4).filter(func(i): return main.speed_keys.keys[i].button_pressed)
	if GameSpeed.speed == speed and Engine.time_scale == speed and shown == [lit]:
		return true
	return kit.fail("speed: %s, not %s, and lit %s" % [GameSpeed.speed, speed, shown])
