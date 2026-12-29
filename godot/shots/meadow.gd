extends RefCounted
## Shots 109 (`--meadow-only`, in no other run): the meadow of a new game, as wide as one plays it: round where the colony starts (109a), another
## stretch of it (109b), from another side (109c), closer (109d), the whole world with nothing cut (109e), then a rise dug into, its bank gone where the ground went (109f). Run it with `--world=128`, and `--calm-land` for the land of a new game.

var kit: RefCounted
var main: Node


func _init(k: RefCounted) -> void:
	kit = k
	main = k.main


func run() -> bool:
	main.set_caverns(false)
	main.sim.set_free_time(false)
	main.add_dwarf_views()
	main.rig.follow = null
	main.set_view_2d(false)
	main.set_level_cut(true)
	main.sim.set_view_level(7)
	main._on_level_changed()
	main._apply_view()
	Engine.time_scale = 1.0
	for shot: Array in [["109a_start", 32.0, 64.0, 17.0, 0], ["109b_elsewhere", 34.0, 34.0, 17.0, 0], ["109c_turned", 32.0, 64.0, 17.0, 2],
			["109d_closer", 26.0, 60.0, 9.0, 0]]:
		await _shot(shot)
	main.set_level_cut(false)
	await _shot(["109e_whole", 32.0, 64.0, 17.0, 0])
	return await _dug()


## The blocks up the nearest ramps to the start, dug.
func _dug() -> bool:
	var picked: Array[Vector3i] = []
	for x in range(20, 44):
		for z in range(54, 74):
			var block := Vector3i(x, 6, z)
			if picked.size() < 4 and main.sim.order_dig(block).is_empty():
				picked.append(block)
	if picked.is_empty():
		return kit.fail("meadow shots: no rise to dig near the start")
	Engine.time_scale = 6.0
	var start := Time.get_ticks_msec()
	while not main.sim.designated_blocks().is_empty() and Time.get_ticks_msec() - start < 20000:
		await kit.node.get_tree().process_frame
	Engine.time_scale = 1.0
	print("meadow dug %s, %d left" % [picked, main.sim.designated_blocks().size()])
	await _shot(["109f_dug", float(picked[0].x), float(picked[0].z), 9.0, 0])
	return true


func _shot(shot: Array) -> void:
	main.rig.position = Vector3(shot[1], 7.0, shot[2])
	main.rig.set_zoom(shot[3])
	for i in shot[4]:
		main.rig.rotate_step(-1)
		await kit.seconds(0.6)
	await kit.seconds(1.0)
	await kit.shot(shot[0])
	for i in shot[4]:
		main.rig.rotate_step(1)
		await kit.seconds(0.6)
