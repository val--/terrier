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
	var given: Dictionary = main.sim.order_room(UNDER[0], UNDER[1], 2, "ladder", main.room_layout.ANYWHERE, -1, 0, more, main.room_layout.ANYWHERE)
	if not given.ok:
		return kit.fail("model shots: the room under the fort refused: %s" % given.text)
	if not await kit.step_until(func(): return main.sim.designated_blocks().is_empty(), Fort.DIG_LIMIT):
		return kit.fail("model shots: the room under the fort is not dug")
	Engine.time_scale = 1.0
	kit.settle_effects()
	main.markers._refresh_markers()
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
	return await _look_through_levels() and await _work_shows()


## From the whole world PgDn goes through the levels with no tool in hand, 0 comes back, and a tool is held only once it is picked.
func _look_through_levels() -> bool:
	if not await _press_0(false):
		return false
	kit.key(KEY_PAGEDOWN)
	await kit.frames(3)
	var from: int = main.sim.view_level()
	kit.key(KEY_PAGEDOWN)
	await kit.frames(3)
	var orders: int = main.sim.designated_blocks().size()
	kit.click(main.get_viewport().get_visible_rect().size / 2.0)
	await kit.frames(3)
	await kit.shot("111e_looking_at_a_level")
	if not main.looking or not main.world.level_mode() or main.sim.view_level() != from - 1 or main._tools_on() or not main.tools.greyed \
			or main.sim.designated_blocks().size() != orders:
		return kit.fail("model shots: PgDn from outdoors does not only look (level %d from %d, tools %s)" % [main.sim.view_level(), from, main._tools_on()])
	if not await _press_0(false):
		return false
	kit.key(KEY_PAGEDOWN)
	await kit.frames(3)
	kit.key(main.tool_key(main._tools[main.tool_index("dig")]))
	await kit.frames(3)
	if main.looking or not main._tools_on() or main.tools.greyed:
		return kit.fail("model shots: a tool picked while looking is not held")
	return true


## Outdoors, an opening that leads to work out of sight is marked, and no more once it is done.
func _work_shows() -> bool:
	if not await _press_0(false):
		return false
	await kit.real_seconds(0.6)
	if not main.sim.work_mouths().is_empty() or not main._work_signs.places.is_empty():
		return kit.fail("model shots: work shown with none to do: %s" % [main._work_signs.places])
	var low: Vector3i = UNDER[1] + Vector3i(1, 0, -1)
	var more: Array[Vector4i] = []
	var given: Dictionary = main.sim.order_room(low, low + Vector3i(1, 0, 1), 2, "", main.room_layout.ANYWHERE, -1, 0, more, main.room_layout.ANYWHERE)
	if not given.ok:
		return kit.fail("model shots: more to dig refused: %s" % given.text)
	main.markers._refresh_markers()
	var start := Time.get_ticks_usec()
	var mouths: Array = main.sim.work_mouths()
	print("model: %d openings asked in %.1f ms" % [mouths.size() / 2, (Time.get_ticks_usec() - start) / 1000.0])
	await kit.real_seconds(0.8)
	if mouths.is_empty() or not _only_signs():
		return kit.fail("model shots: no sign for work under the ground (%s)" % [mouths])
	main.rig.position = Vector3(mouths[0])
	await kit.frames(20)
	await kit.shot("111f_work_under_the_ground")
	# On the room's level, 0 with a tool in hand puts the marks away and leaves the signs; the tool back, the marks are.
	main.set_level_cut(true)
	main.sim.set_view_level(low.y)
	main._on_level_changed()
	await kit.frames(4)
	if not main.get_node("Markers").visible or main._work_signs.visible:
		return kit.fail("model shots: the orders are not marked with a tool in hand")
	kit.key(KEY_0)
	await kit.real_seconds(1.0)
	if main.sim.view_level() != low.y or not _only_signs() or main.room_tags.visible or main.room_view._room_outlines.visible:
		return kit.fail("model shots: 0 on level %d does not leave the signs alone (level %d, signs %s)" % [low.y, main.sim.view_level(), main._work_signs.places])
	# The room has one sign, with how far it is, a line round it and what is left hatched.
	var signs: Node3D = main._work_signs
	var rooms: Array = signs._works.filter(func(w: Dictionary) -> bool: return w.has("total"))
	if rooms.size() != 1 or signs.get_child(0).get_child(2).text != "%d / %d" % [rooms[0].done, rooms[0].total] \
			or signs._lines.multimesh.instance_count != 4 or signs._hatched.multimesh.instance_count != rooms[0].left.size() \
			or rooms[0].left.is_empty() or not is_equal_approx(signs._drawn.position.y, main.world.cut_height() + 0.02):
		return kit.fail("model shots: the room ordered on level %d is not drawn as work: %s, %d lines, %d hatched" % [
			low.y, rooms, signs._lines.multimesh.instance_count, signs._hatched.multimesh.instance_count])
	await kit.shot("111g_work_on_its_level")
	return true


func _only_signs() -> bool:
	return main._work_signs.visible and not main._work_signs.places.is_empty() and main._work_signs.get_child_count() == main._work_signs.places.size() \
		and not main.get_node("Markers").visible and not main._work_marks.visible


## 0 pressed; with a tool in hand it is put down first, on the same level, and a second press goes outdoors.
func _press_0(model: bool) -> bool:
	if main._tools_on():
		var level: int = main.sim.view_level()
		kit.key(KEY_0)
		await kit.frames(4)
		if not main.looking or not main.world.level_mode() or main._tools_on() or main.sim.view_level() != level:
			return kit.fail("model shots: 0 with a tool in hand does not put it down on level %d (looking %s, level %d)" % [
				level, main.looking, main.sim.view_level()])
	kit.key(KEY_0)
	await kit.frames(4)
	if main.modelled() != model or main.world.level_mode():
		return kit.fail("model shots: after 0, model %s, level cut %s" % [main.modelled(), main.world.level_mode()])
	return true
