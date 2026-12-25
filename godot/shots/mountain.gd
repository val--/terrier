extends RefCounted
## Shots 18 and 19: sloped terrain zoomed out, the mountain from four sides, and the same ramp on
## the 2D map.

const ShotKit := preload("res://shots/kit.gd")
## The ramp the run before the mountain's ramps were thinned framed for its 18 shot (seed 42).
const MOUNTAIN_VIEW := Vector3i(33, 16, 25)

var kit: ShotKit
var main: Node3D


func _init(shot_kit: ShotKit) -> void:
	kit = shot_kit
	main = kit.main


## The ramp with the most others around it, from the game camera zoomed out and on the 2D map (its
## level), and the mountain at MOUNTAIN_VIEW from four sides. False after failing.
func run() -> bool:
	main.camera.near = 0.1
	var ramps: Array = main.sim.ramps()
	if ramps.is_empty():
		return kit.fail("ramp shots: the world has no ramps")
	var best := {}
	var most := -1
	for r in ramps:
		var n := 0
		for o in ramps:
			n += int(Vector3(o.block).distance_to(Vector3(r.block)) <= 6.0)
		if n > most:
			most = n
			best = r
	var at := Vector3(best.block) + Vector3(0.5, 0.5, 0.5)
	main.rig.position = at
	main.rig.set_zoom(30.0)
	await kit.park_mouse()
	await kit.shot("18_terrain_ramps")
	print("shots: %d ramps, %d of them within 6 blocks of %s" % [ramps.size(), most, best.block])
	# The mountain where the run before the ramp thinning and slope shading took 18 (seed 42), so
	# that earlier shot is the "before"; from all four sides.
	main.rig.position = Vector3(MOUNTAIN_VIEW) + Vector3(0.5, 0.5, 0.5)
	for turn in 4:
		await kit.seconds(0.5)
		await kit.shot("18b_mountain_r%d" % turn)
		main.rig.rotate_step(1)
	await kit.seconds(0.5)

	main.set_view_2d(not main.view_2d)
	await kit.seconds(0.3)
	var cs: float = main.slice.cell_size()
	main.sim.set_view_level(best.block.y)
	main.map_camera.position = Vector2(at.x, at.z) * cs
	main.map_camera.set_zoom_level(3.0)
	await kit.park_mouse()
	var seen: Dictionary = main.slice.pick(Vector2(at.x, at.z) * cs)
	print("shots: the map shows %s %s at the ramp, rising %s" % [seen.get("kind"), seen.get("block"), seen.get("ramp")])
	if seen.get("block") != best.block or seen.get("ramp") != best.rise:
		return kit.fail("ramp shots: the map does not pick the ramp at %s" % best.block)
	await kit.shot("19_map_ramps")
	main.set_view_2d(not main.view_2d)
	await kit.seconds(0.3)
	return true
