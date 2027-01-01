extends "res://shots/lamps.gd"
## Shots 84 (`--matter-only`, in no other run): the matter of rock and earth (view3d/shaders.rs `matter`),
## without it then with it: the fort of fort.gd in the level cut, its hall and its dirt room close up,
## then the mountain's cliffs in the whole world, near and far. Then the frame time of each view, without
## and with in turn.

const PLACES := [["fort", Vector3(25.0, LEVEL + 1, 27.0), 15.0, true], ["hall", Vector3(28.0, LEVEL + 1, 26.5), 8.0, true],
	["dirt", Vector3(19.5, LEVEL + 1, 26.5), 7.0, true], ["cliff", Vector3(24.0, 10.0, 21.0), 12.0, false],
	["mountain", Vector3(26.0, 10.0, 22.0), 34.0, false]]


func run() -> bool:
	if main.sim.seed != 42:
		return kit.fail("matter shots: made for seed 42, not %d" % main.sim.seed)
	if not await _dig(3):
		return false
	var n := 0
	for place in PLACES:
		main.set_level_cut(place[3])
		main.rig.follow = null
		main.rig.position = place[1]
		main.rig.set_zoom(place[2])
		for i in 10:
			kit.step(0.05)
		for on in [false, true]:
			main.world.set_matter(float(on))
			await kit.frames(3)
			await kit.shot("84%s_%s_%s" % ["abcdefghij"[n], place[0], "matter" if on else "plain"])
			n += 1
		await _cost(place[0])
	return true


func _cost(place: String) -> void:
	var gpu := {false: [], true: []}
	var view := kit.node.get_viewport().get_viewport_rid()
	RenderingServer.viewport_set_measure_render_time(view, true)
	for r in RUNS:
		for on in [false, true]:
			main.world.set_matter(float(on))
			await kit.frames(10)
			for i in 40:
				await kit.node.get_tree().process_frame
				gpu[on].append(RenderingServer.viewport_get_measured_render_time_gpu(view))
	for on in [false, true]:
		gpu[on].sort()
	print("matter_gpu %s plain=%.2f matter=%.2f ms" % [place, gpu[false][gpu[false].size() / 2], gpu[true][gpu[true].size() / 2]])
