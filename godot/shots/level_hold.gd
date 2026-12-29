extends "res://shots/rooms.gd"
## Shots 105 (`--level-hold-only`, in no other run): the pointer on the grass, the levels stepped down (105a, 105b) and up again, at each angle, from the
## whole world and from the level cut, near the middle of the view and off it. Fails unless the same column is under the pointer after every step.

const SPOTS: Array[Vector2] = [Vector2(0.5, 0.5), Vector2(0.3, 0.35), Vector2(0.62, 0.68)]
const DOWN := 4


func run() -> bool:
	if main.sim.seed != 42:
		return kit.fail("level hold shots: made for seed 42, not %d" % main.sim.seed)
	Engine.time_scale = 1.0
	main.set_caverns(false)
	main.sim.set_dwarf_count(3)
	main.add_dwarf_views()
	main.rig.follow = null
	main.minimap_on = true
	main._apply_view()
	var steps := 0
	for angle: float in main.rig.ANGLES:
		for spot in SPOTS:
			for cut: bool in [false, true]:
				main.sim.set_view_level(main.sim.dwarf_cell(0).y)
				main.set_level_cut(cut)
				main.rig.set_angle(angle)
				main.rig.position = Vector3(30.0, main.sim.view_level() + 0.6, 40.0)
				main.rig.set_zoom(20.0)
				await kit.frames(3)
				var mouse: Vector2 = main.get_viewport().get_visible_rect().size * spot
				kit.hover(mouse)
				await kit.frames(3)
				var first: Dictionary = main._column_at(mouse)
				if first.is_empty():
					return kit.fail("level hold shots: nothing under the pointer at %s" % spot)
				var column := Vector2i(floori(first.at.x), floori(first.at.z))
				var shot: bool = angle == main.rig.ANGLES[1] and spot == SPOTS[1] and cut
				if shot:
					await kit.shot("105a_before")
				for i in DOWN * 2:
					kit.key(KEY_PAGEDOWN if i < DOWN else KEY_PAGEUP)
					await kit.frames(3)
					steps += 1
					var there: Dictionary = main.pick_at(mouse)
					if not there.hit or Vector2i(there.block.x, there.block.z) != column:
						return kit.fail("level hold shots: at %s, spot %s, step %d, cut %s: %s under the pointer, not %s" % [
							angle, spot, i, cut, there.get("block"), column])
					if shot and i == 1:
						await kit.shot("105b_two_down")
	print("level hold: %d steps, the same column under the pointer" % steps)
	return true
