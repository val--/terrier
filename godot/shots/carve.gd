extends RefCounted
## Shots 28b to 28e, carving: its key picks the ramp-down tool (lit in the tool bar), the floor block
## next to the dwarf takes a ramp rising back towards him (the entrance nearest him: the proposed
## direction), the ramp ordered on the map (kit.order_on_map) and carved, the dwarf walking down it, then two more ramps (a staircase three levels
## down) and a short tunnel dug at its foot with the dig tool. levels.gd looks at them with the
## level cut. Digs run at FAST times the normal speed.

const ShotKit := preload("res://shots/kit.gd")
const FAST := 4.0
## Ramps in the staircase, and blocks of tunnel dug at its foot.
const STEPS := 3
const TUNNEL := 4

var kit: ShotKit
var main: Node3D


func _init(shot_kit: ShotKit) -> void:
	kit = shot_kit
	main = kit.main


func run() -> bool:
	main.rig.follow = null
	main.rig.set_zoom(12.0)
	await kit.park_mouse()
	if not await kit.pick_tool("stairs"):
		return false
	var top: Vector3i = main.sim.dwarf_cell(0)
	var size: Vector3i = main.sim.world_size()
	# The first way with room for the staircase and tunnel whose first floor block takes a ramp
	# rising back towards the dwarf, as proposed: its entrance is his cell. +z first: on seed 42
	# the scenarios before leave him at (19, 7, 19), and +x from there runs over a cavern, unknown
	# to the colony, that would drop the third ramp (nothing solid under it); +z has none under it.
	# Run alone, he stands elsewhere: a way where something rests over a ramp to come is passed over.
	var d := Vector3i.ZERO
	var pos := Vector2.ZERO
	for dir in [Vector3i(0, 0, 1), Vector3i(1, 0, 0), Vector3i(-1, 0, 0), Vector3i(0, 0, -1)]:
		var end: Vector3i = top + dir * (STEPS + TUNNEL + 3)
		if end.x < 1 or end.z < 1 or end.x > size.x - 2 or end.z > size.z - 2:
			continue
		if _is_covered(top, dir):
			print("shots: carve, way %s: something rests over it" % dir)
			continue
		var floor_block: Vector3i = top + dir + Vector3i.DOWN
		main.rig.position = Vector3(top + dir * 2) + Vector3(0.5, 0.0, 0.5)
		await kit.seconds(0.3)
		pos = main.camera.unproject_position(Vector3(floor_block) + Vector3(0.5, 1.0, 0.5) - Vector3(dir) * 0.35)
		var hit: Dictionary = kit.pick_3d(pos)
		print("shots: carve, way %s: %s, %s" % [dir, hit.get("block"), hit.get("dig_error")])
		if hit.hit and hit.block == floor_block and hit.dig_error.is_empty() and not hit.waits \
				and hit.order_rise == -dir:
			d = dir
			break
	if d == Vector3i.ZERO:
		return kit.fail("carve shots: no way down from the dwarf at %s" % top)
	kit.stairs_top = top
	kit.stairs_dir = d
	var first: Vector3i = top + d + Vector3i.DOWN
	if (await kit.order_on_map(first, -d, true)).is_empty():
		return false
	if not first in main.sim.designated_blocks():
		return kit.fail("carve shots: the click did not order the ramp (message: %s)" % main.message.text)
	print("shots: carve, %s" % main.message.text)
	await kit.shot("28b_ramp_down_ordered")
	if not await _wait_done("the first ramp"):
		return false
	await kit.park_mouse()
	if main.sim.ramp_at(first) != -d:
		return kit.fail("carve shots: %s is not a ramp rising towards %s" % [first, -d])
	await kit.shot("28c_ramp_down_carved")

	for k in range(1, STEPS):
		var ramp: Vector3i = top + d * (k + 1) + Vector3i.DOWN * (k + 1)
		var error: String = main.sim.order(ramp, -d)
		if not error.is_empty():
			return kit.fail("carve shots: ramp %d refused: %s" % [k + 1, error])
		main._refresh_markers()
		if k == 1:
			# The dwarf walks down the first ramp to carve the next one from it: run by hand (time
			# stopped) to there, so no frame runs past it.
			var down := func() -> bool:
				var move: Dictionary = main.sim.dwarf_move(0)
				return move.kind == "ramp_down" and move.progress >= 0.4
			if not await kit.step_until(down, 30.0, 1.0 / 120.0):
				Engine.time_scale = 1.0
				return kit.fail("carve shots: the dwarf did not walk down the ramp in 30 game seconds")
			await kit.shot("28d_walk_ramp_down")
			Engine.time_scale = 1.0
		if not await _wait_done("ramp %d" % (k + 1)):
			return false
		if main.sim.ramp_at(ramp) != -d:
			return kit.fail("carve shots: ramp %d at %s not carved (message: %s)" % [
				k + 1, ramp, main.message.text])

	if not await kit.pick_tool("dig"):
		return false
	var level: int = top.y - STEPS
	for j in TUNNEL:
		var block: Vector3i = top + d * (STEPS + 1 + j)
		block.y = level
		var error: String = main.sim.order(block, Vector3i.ZERO)
		if not error.is_empty():
			return kit.fail("carve shots: tunnel block %s refused: %s" % [block, error])
		main._refresh_markers()
		if not await _wait_done("tunnel block %d" % (j + 1)):
			return false
	print("shots: carve, staircase from %s going %s, tunnel at level %d, dwarf at %s" % [
		top, d, level, main.sim.dwarf_cell(0)])
	main.rig.position = Vector3(top + d * 2) + Vector3(0.5, 0.0, 0.5)
	await kit.seconds(0.5)
	await kit.shot("28e_staircase")
	return true


## Whether something rests over the block above one of the staircase's ramps after the first, on the way
## `dir` from `top`: a tree, a boulder or a natural slope, for which that ramp would be refused.
func _is_covered(top: Vector3i, dir: Vector3i) -> bool:
	var held := {}
	for object in main.sim.objects():
		held[Vector3i(object.position.floor())] = true
	for k in range(1, STEPS):
		var over: Vector3i = top + dir * (k + 1) + Vector3i.DOWN * (k + 1) + Vector3i.UP * 2
		if held.has(over) or main.sim.ramp_at(over) != Vector3i.ZERO:
			return true
	return false


func _wait_done(what: String) -> bool:
	Engine.time_scale = FAST
	var start := Time.get_ticks_msec()
	while not main.sim.designated_blocks().is_empty():
		if Time.get_ticks_msec() - start > 90000:
			Engine.time_scale = 1.0
			return kit.fail("carve shots: %s not done after 90 s (message: %s)" % [what, main.message.text])
		await kit.node.get_tree().process_frame
	Engine.time_scale = 1.0
	return true

