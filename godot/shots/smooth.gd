extends "res://shots/lamps.gd"
## Shots 95 (`--smooth-only`, in no other run): the fort of fort.gd dug on the seed-42 world, its walls raw
## (95a, close up 95a1, 95a2), then smoothed by one drag of the smooth tool over all of it, walls and floors: the dwarves at it (95b), the whole
## fort done (95c), the hall and the dirt room close up (95d, 95e), their walls low (95f), their backs seen (95g) and
## the map (95h); a torch put out by a click, and lit again (95o); one whom another's lamp dazzles (95j), one at work by a torch (95n) and two by a torch, with their shadows (95k, 95l), then the GPU time without shadows and with the most (95m). Fails unless every wall and floor of the rooms got smooth and torches light them, none before, and unless the
## hat of each dwarf a torch lights is dark.

const AREA := Rect2i(15, 18, 18, 18)
const ROOMS := [["hall", Vector2(27.5, 26.5), 8.0], ["dirt_room", Vector2(19.0, 27.0), 7.0]]
## The view's height round one dwarf (metres).
const CLOSE := 4.0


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
	if not await kit.step_until(func(): return not main.greetings.dazzled.is_empty(), 600.0):
		return kit.fail("smooth shots: no lamp dazzled anyone")
	var glare: Dictionary = main.greetings.dazzled[0]
	await _film(_close(main.dwarves[glare.who].position), "95j_dazzled")
	var strikes := func(d): return d.torch_lit and d.position.x > 24.0 and d._pickaxe.visible and main.sim.dwarf_activity(d.index) == "digging"
	if not await kit.step_until(func(): return main.dwarves.any(strikes), 600.0):
		return kit.fail("smooth shots: nobody strikes by a torch")
	await _film(_close(main.dwarves.filter(strikes)[0].position), "95n_strikes")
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
	for k in 2:  # the dwarves' shadows by the torches
		await _film(_close(beside[k % beside.size()].position), "95%s_by_a_torch" % "kl"[k])
	if not await _switches_a_torch():
		return false
	await _time_shadows()
	main.world.set_low_walls(true)
	await _film(ROOMS[0], "95f_low_walls")
	main.world.set_low_walls(false)
	main.rig._turned += 4
	main.rig.set_angle(main.rig.angle)
	await _film(ROOMS[0], "95g_from_behind")
	main.set_view_2d(true)
	await kit.frames(4)
	await kit.shot("95h_map")
	if again.given > 0 or torches < 4:
		return kit.fail("smooth shots: %d walls left, %d torches" % [again.given, torches])
	main.set_view_2d(false)
	await kit.frames(4)
	return _sees_ahead()


## A click on a torch with no tool in hand puts it out (95o), one more lights it again.
func _switches_a_torch() -> bool:
	main.set_level_cut(true, true)
	await _film(ROOMS[0], "95o_lit")
	var burning: int = main.world.torch_count()
	var inside := Rect2(kit.node.get_viewport().get_visible_rect().size * 0.25, kit.node.get_viewport().get_visible_rect().size * 0.5)
	var seen: Array = main.world.hung_torches().filter(func(t: Dictionary) -> bool:
		var at: Vector2 = main.camera.unproject_position(t.flame)
		return main.torch_at(at) == t.wall and main.dwarf_at(at) < 0 and inside.has_point(at))
	if seen.is_empty():
		return kit.fail("smooth shots: no torch to click on")
	var torch: Dictionary = seen[0]
	for left: int in [burning - 1, burning]:
		kit.click(main.camera.unproject_position(torch.flame))
		await kit.frames(6)
		if main.world.torch_count() != left:
			return kit.fail("smooth shots: a click on a torch: %d burn, not %d" % [main.world.torch_count(), left])
		await _film(ROOMS[0], "95o_out" if left < burning else "95o_again")
	return true


## Whether the view always goes farther than it starts, close up and as low under the shown level as it comes when it glides up there: with all of
## the ground behind it, it showed nothing, and nothing was pointed at.
func _sees_ahead() -> bool:
	var size: Vector3i = main.sim.world_size()
	main.set_level_cut(true)
	main.rig.set_zoom(main.rig.ZOOM_MIN)
	for level in range(size.y - 1, 10, -5):
		main.sim.set_view_level(level)
		main._on_level_changed()
		for x in range(0, size.x, 8):
			for z in range(0, size.z, 8):
				for under in [0, 10, 18, 26, 34]:
					main.rig.position = Vector3(x, level - under, z)
					main._fit_shadows()
					if main.rig.camera.far <= main.rig.camera.near:
						return kit.fail("smooth shots: the view from %s, level %d, goes from %.2f to %.2f" % [main.rig.position, level,
							main.rig.camera.near, main.rig.camera.far])
	return true


## Prints the median GPU time (ms) of the hall close up, its torches lit, with no dwarf's shadow and with as
## many as can be, spread over it; game time stopped.
func _time_shadows() -> void:
	_look(ROOMS[0])
	kit.step(0.05)
	var one: PackedVector4Array = main.dwarves[0].figure()
	var crowd := PackedVector4Array()
	for i in 24:
		var to := Vector3(25.5 + i % 6, LEVEL, 24.5 + i / 6 * 1.4) - Vector3(one[0].x, LEVEL, one[0].z)
		for p in one:
			crowd.append(p + Vector4(to.x, to.y, to.z, 0.0))
	var view := kit.node.get_viewport().get_viewport_rid()
	RenderingServer.viewport_set_measure_render_time(view, true)
	main.lamplight = false  # his frames leave them as they are
	var vsync := DisplayServer.window_get_vsync_mode()
	var most := Engine.max_fps
	DisplayServer.window_set_vsync_mode(DisplayServer.VSYNC_DISABLED)  # capped, the GPU slows down
	Engine.max_fps = 0
	var ms := {0: [], 24: []}
	for r in RUNS:
		for count in ms:
			main.world.set_figures(crowd if count > 0 else PackedVector4Array())
			await kit.frames(10)
			if r == 0 and count > 0:
				await kit.shot("95m_most_shadows")
			for i in RUN_FRAMES:
				await kit.node.get_tree().process_frame
				ms[count].append(RenderingServer.viewport_get_measured_render_time_gpu(view))
	for count in ms:
		ms[count].sort()
		print("shadows_frame figures=%d gpu=%.2f" % [count, ms[count][ms[count].size() / 2]])
	main.lamplight = true
	DisplayServer.window_set_vsync_mode(vsync)
	Engine.max_fps = most


func _close(at: Vector3) -> Array:
	return ["", Vector2(at.x, at.z), CLOSE]


func _film(view: Array, name: String) -> void:
	_look(view)
	for i in 10:
		kit.step(0.05)
	await kit.frames(3)
	await kit.shot(name)
