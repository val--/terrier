extends "res://shots/lamps.gd"
## Shots 95 (`--smooth-only`, in no other run): the fort of fort.gd dug on the seed-42 world, its walls raw
## (95a, close up 95a1, 95a2), then smoothed by one drag of the smooth tool over all of it, walls and floors: the dwarves at it (95b), the whole
## fort done (95c), the hall and the dirt room close up (95d, 95e), their walls low (95f), their backs seen (95g) and
## the map (95h). Fails unless every wall and floor of the rooms got smooth and torches light them, none before, and unless the
## hat of each dwarf a torch lights is dark.

const AREA := Rect2i(15, 18, 18, 18)
const ROOMS := [["hall", Vector2(27.5, 26.5), 8.0], ["dirt_room", Vector2(19.0, 27.0), 7.0]]


func run() -> bool:
	if main.sim.seed != 42:
		return kit.fail("smooth shots: made for seed 42, not %d" % main.sim.seed)
	if not await _dig(3):
		return false
	if not await kit.step_until(func(): return main.sim.designated_blocks().is_empty(), Fort.DIG_LIMIT):
		return kit.fail("smooth shots: the hall is not dug")
	main.set_lamplight(true)
	await _film(VIEWS[0], "95a_raw")
	for v in ROOMS.size():
		await _film(ROOMS[v], "95a%d_raw_%s" % [v + 1, ROOMS[v][0]])
	if main.world.torch_count() > 0:
		return kit.fail("smooth shots: torches on raw walls")
	main.set_tool(main.tool_index("smooth"))
	# From a floor, one level under the walls, as a drag over the room begins.
	var from := Vector3i(AREA.position.x, LEVEL - 1, AREA.position.y)
	var to := Vector3i(AREA.end.x - 1, LEVEL - 1, AREA.end.y - 1)
	var preview: Dictionary = main.sim.check_area(from, to)
	var given: Dictionary = main.sim.order_area(from, to)
	print("smooth %s | %s" % [preview.text, given.text])
	if not given.ok:
		return kit.fail("smooth shots: nothing ordered")
	main._orders_changed()
	var ordered: int = main.sim.designated_blocks().size()
	await kit.step_until(func(): return main.sim.designated_blocks().size() < ordered / 2, 600.0)
	await _film(VIEWS[1], "95b_at_work")
	if not await kit.step_until(func(): return main.sim.designated_blocks().is_empty(), Fort.DIG_LIMIT):
		return kit.fail("smooth shots: the walls are not done")
	kit.settle_effects()
	main._refresh_markers()
	await _film(VIEWS[0], "95c_done")
	var again: Dictionary = main.sim.check_area(from, to)
	var torches: int = main.world.torch_count()
	print("smooth ordered=%d torches=%d again=%s" % [ordered, torches, again.text])
	var beside: Array = main.dwarves.filter(func(d): return d.torch_lit)
	print("smooth by_a_torch=%d of %d" % [beside.size(), main.dwarves.size()])
	if beside.is_empty() or beside.any(func(d): return d._lamp > 0.0):
		return kit.fail("smooth shots: %d dwarves by a torch, a lamp lit among them" % beside.size())
	for v in ROOMS.size():
		await _film(ROOMS[v], "95%s_%s" % ["de"[v], ROOMS[v][0]])
	main.world.set_low_walls(true)
	await _film(ROOMS[0], "95f_low_walls")
	main.world.set_low_walls(false)
	main.rig._yaw_step += 2
	main.rig.set_angle(main.rig.angle)
	await _film(ROOMS[0], "95g_from_behind")
	main.set_view_2d(true)
	await kit.frames(4)
	await kit.shot("95h_map")
	if again.given > 0 or torches < 4:
		return kit.fail("smooth shots: %d walls left, %d torches" % [again.given, torches])
	return true


func _film(view: Array, name: String) -> void:
	_look(view)
	for i in 10:
		kit.step(0.05)
	await kit.frames(3)
	await kit.shot(name)
