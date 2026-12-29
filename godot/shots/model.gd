extends "res://shots/rooms.gd"
## Shots 111 (`--model-only`, in no other run): the fort of fort.gd dug on the seed-42 world and a room under it, then key 0 from the level cut: outdoors (111a);
## again: the colony as a model, all its rooms at once under a land of glass (111b), from the other side (111c) and from further off (111d); again: outdoors
## as before. Fails unless each press shows what it says, a tool leaves the model for the level cut, and it is shown fast.

const UNDER := [Vector3i(25, 1, 24), Vector3i(32, 1, 30)]
## The longest the model may take to be told what is dug (milliseconds, a debug build).
const MOST := 60.0


func run() -> bool:
	if main.sim.seed != 42:
		return kit.fail("model shots: made for seed 42, not %d" % main.sim.seed)
	if not await _dig(3):
		return false
	var more: Array[Vector4i] = []
	var given: Dictionary = main.sim.order_room(UNDER[0], UNDER[1], 2, "ladder", main.ANYWHERE, -1, 0, more, main.ANYWHERE)
	if not given.ok:
		return kit.fail("model shots: the room under the fort refused: %s" % given.text)
	if not await kit.step_until(func(): return main.sim.designated_blocks().is_empty(), Fort.DIG_LIMIT):
		return kit.fail("model shots: the room under the fort is not dug")
	Engine.time_scale = 1.0
	kit.settle_effects()
	main._refresh_markers()
	main.set_level_cut(true)
	main.rig.follow = null
	main.rig.position = Vector3(26.0, 3.0, 27.0)
	main.rig.set_zoom(24.0)
	var sky: Color = main.get_node("WorldEnvironment").environment.background_color
	if not await _press_0(false):
		return false
	await kit.shot("111a_outdoors")
	if not await _press_0(true):
		return false
	await kit.shot("111b_model")
	main.rig.set_angle(main.rig.ANGLES[2])
	await kit.frames(30)
	await kit.shot("111c_other_side")
	main.rig.set_zoom(60.0)
	await kit.frames(30)
	await kit.shot("111d_far")
	main.world.set_model(false)
	main.world.forget_model()
	main.world.set_model(true)
	var from := Time.get_ticks_usec()
	main.world.sync_terrain()
	var took := (Time.get_ticks_usec() - from) / 1000.0
	print("model: told what is dug in %.1f ms" % took)
	if took > MOST:
		return kit.fail("model shots: %.1f ms to be told what is dug" % took)
	if not await _press_0(false):
		return false
	if main.get_node("WorldEnvironment").environment.background_color != sky or not main.get_node("Props").visible:
		return kit.fail("model shots: outdoors is not as it was")
	if not await _press_0(true):
		return false
	kit.key(main.tool_key(main._tools[main.tool_index("dig")]))
	await kit.frames(4)
	if main.world.is_model() or not main.world.level_mode():
		return kit.fail("model shots: a tool did not leave the model for the level cut")
	return true


func _press_0(model: bool) -> bool:
	kit.key(KEY_0)
	await kit.frames(4)
	if main.modelled() != model or main.world.level_mode():
		return kit.fail("model shots: after 0, model %s, level cut %s" % [main.modelled(), main.world.level_mode()])
	return true
