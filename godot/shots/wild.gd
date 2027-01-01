extends RefCounted
## Shots 85 (`--wild-only`, in no other run): what grows wild on the meadow (grass.rs, wild.rs), without it
## then with it, on the seed-42 world: the meadow close up, at the start zoom and from far in the whole
## world, then in the level cut; the GPU time of each, without and with. Last, digs ordered on the
## meadow, whose cells must be bare (85i).

const ShotKit := preload("res://shots/kit.gd")
const LEVEL := 7
const PLACES := [["close", Vector2(9.0, 31.0), 7.0, false], ["meadow", Vector2(14.0, 24.0), 14.0, false],
	["far", Vector2(18.0, 24.0), 34.0, false], ["cut", Vector2(14.0, 24.0), 14.0, true]]
const ORDERS := Rect2i(10, 21, 7, 6)
const RUNS := 4

var kit: ShotKit
var main: Node3D


func _init(shot_kit: ShotKit) -> void:
	kit = shot_kit
	main = kit.main


func run() -> bool:
	if main.sim.seed != 42:
		return kit.fail("wild shots: made for seed 42, not %d" % main.sim.seed)
	main.sim.set_dwarf_count(3)
	main.sim.set_free_time(false)
	main.add_dwarf_views()
	main.set_view_2d(false)
	main.sim.set_view_level(LEVEL)
	main.rig.follow = null
	await kit.park_mouse()
	var n := 0
	for place in PLACES:
		main.set_level_cut(place[3])
		_look(place)
		await kit.seconds(0.8)
		for on in [false, true]:
			main.world.set_wild(on)
			await kit.frames(3)
			await kit.shot("85%s_%s_%s" % ["abcdefgh"[n], place[0], "wild" if on else "bare"])
			n += 1
		await _cost(place[0])
	for z in range(ORDERS.position.y, ORDERS.end.y):
		for x in range(ORDERS.position.x, ORDERS.end.x):
			main.sim.order(Vector3i(x, LEVEL - 1, z), Vector3i.ZERO)
	main.markers._refresh_markers()
	await kit.frames(3)
	await kit.shot("85i_ordered")
	return true


func _look(place: Array) -> void:
	main.rig.position = Vector3(place[1].x, LEVEL + 1, place[1].y)
	main.rig.set_zoom(place[2])


func _cost(place: String) -> void:
	var gpu := {false: [], true: []}
	var view := kit.node.get_viewport().get_viewport_rid()
	RenderingServer.viewport_set_measure_render_time(view, true)
	for r in RUNS:
		for on in [false, true]:
			main.world.set_wild(on)
			await kit.frames(10)
			for i in 40:
				await kit.node.get_tree().process_frame
				gpu[on].append(RenderingServer.viewport_get_measured_render_time_gpu(view))
	for on in [false, true]:
		gpu[on].sort()
	print("wild_gpu %s bare=%.2f wild=%.2f ms" % [place, gpu[false][gpu[false].size() / 2], gpu[true][gpu[true].size() / 2]])
