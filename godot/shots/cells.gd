extends RefCounted
## Shots 31a to 31c, one stopped dwarf per cell, after free_time.gd: new games with free time
## off. First 3 dwarves: a two-ramp staircase and a tunnel dug at its foot (a one-cell
## corridor), then the dwarf left at its end sent out by a dig on the surface while another is
## sent in by a dig at its end; the 3D close-up shows them at the moment they share a cell (31a),
## failing unless the two models are drawn apart. Then 12 dwarves just after the spawn, in 3D
## (31b) and on the 2D map (31c), failing if two dwarves stand on one cell.

const ShotKit := preload("res://shots/kit.gd")
const FAST := 4.0
## Ramps of the staircase and blocks of tunnel at its foot: the corridor.
const STEPS := 2
const TUNNEL := 5
## The close-up's view height (m), and how far (degrees) it turns from straight along the
## corridor, so the two dwarves drawn side by side read in depth.
const CLOSE_UP := 3.0
const OFF_AXIS := 25.0
## Two dwarves share a cell when their sim feet are closer than this (blocks, horizontally); their
## models must then be drawn at least `APART` apart.
const SHARED := 0.3
## Game seconds per step while waiting for the two to cross (kit.step), and the most it waits.
const CROSS_STEP := 1.0 / 120.0
const CROSS_MOST := 30.0
const APART := 0.3
## How far (cells, along x and z) from dwarf 0 the corridor may start.
const NEAR := 10
## The view height (m) on the spawn.
const ZOOM_SPAWN := 10.0

var kit: ShotKit
var main: Node3D


func _init(shot_kit: ShotKit) -> void:
	kit = shot_kit
	main = kit.main


func run() -> bool:
	_new_game(3)
	main.rig.follow = null
	main.rig.set_zoom(14.0)
	await kit.park_mouse()
	var way := await _carve_corridor()
	if way.is_empty():
		return false
	if not await _cross(way[0], way[1]):
		return false
	return await _spawn(12)


## A new game on the same seed with `count` dwarves, free time off, in the whole 3D world.
func _new_game(count: int) -> void:
	main.sim.set_dwarf_count(count)
	main.sim.set_free_time(false)
	main.add_dwarf_views()
	main.markers._refresh_markers()
	main.set_view_2d(false)
	if main.world.level_mode():
		main.set_level_cut(false)


## Digs the corridor: from the surface cell `top` nearest dwarf 0 (within `NEAR` cells along x
## and z) with a way `d` over flat ground whose first ramp down is accepted. Returns [top, d], or
## [] after failing.
func _carve_corridor() -> Array:
	if not await kit.pick_tool("stairs"):
		return []
	var size: Vector3i = main.sim.world_size()
	var spawn: Vector3i = main.sim.dwarf_cell(0)
	var starts: Array[Vector2i] = []
	for dz in range(-NEAR, NEAR + 1):
		for dx in range(-NEAR, NEAR + 1):
			starts.append(Vector2i(dx, dz))
	starts.sort_custom(func(a: Vector2i, b: Vector2i) -> bool:
		return absi(a.x) + absi(a.y) < absi(b.x) + absi(b.y))
	var top := Vector3i.ZERO
	var d := Vector3i.ZERO
	for o in starts:
		var c := Vector3i(spawn.x + o.x, 0, spawn.z + o.y)
		c.y = main.sim.surface_level(c.x + 0.5, c.z + 0.5)
		for dir in [Vector3i(0, 0, 1), Vector3i(1, 0, 0), Vector3i(-1, 0, 0), Vector3i(0, 0, -1)]:
			var end: Vector3i = c + dir * (STEPS + TUNNEL + 8)
			if c.y < 0 or end.x < 1 or end.z < 1 or end.x > size.x - 2 or end.z > size.z - 2:
				continue
			if not _flat(c, dir) or not main.sim.order(c + dir + Vector3i.DOWN, -dir).is_empty():
				continue
			top = c
			d = dir
			break
		if d != Vector3i.ZERO:
			break
	if d == Vector3i.ZERO:
		kit.fail("cell shots: no flat way down within %d cells of %s" % [NEAR, spawn])
		return []
	print("shots: cells, corridor from %s going %s" % [top, d])
	main.markers._refresh_markers()
	if not await _wait_done("the first ramp"):
		return []
	for k in range(1, STEPS):
		var ramp: Vector3i = top + d * (k + 1) + Vector3i.DOWN * (k + 1)
		var error: String = main.sim.order(ramp, -d)
		if not error.is_empty():
			kit.fail("cell shots: ramp %d refused: %s" % [k + 1, error])
			return []
		main.markers._refresh_markers()
		if not await _wait_done("ramp %d" % (k + 1)):
			return []
	if not await kit.pick_tool("dig"):
		return []
	for j in TUNNEL:
		var block: Vector3i = top + d * (STEPS + 1 + j)
		block.y = top.y - STEPS
		var error: String = main.sim.order(block, Vector3i.ZERO)
		if not error.is_empty():
			kit.fail("cell shots: tunnel block %s refused: %s" % [block, error])
			return []
		main.markers._refresh_markers()
		if not await _wait_done("tunnel block %d" % (j + 1)):
			return []
	return [top, d]


## True when the ground from `top` along `dir`, over the corridor and one cell beyond it, is
## flat at `top`'s level with no ramp: the corridor is a tunnel under it.
func _flat(top: Vector3i, dir: Vector3i) -> bool:
	for k in range(1, STEPS + TUNNEL + 2):
		var c: Vector3i = top + dir * k
		if main.sim.surface_level(c.x + 0.5, c.z + 0.5) != top.y:
			return false
		if main.sim.ramp_at(c) != Vector3i.ZERO or main.sim.ramp_at(c + Vector3i.DOWN) != Vector3i.ZERO:
			return false
	return true


## Another dwarf digs next to the corridor's entrance; then the dwarf at its end walks out to a
## dig on the surface beyond it (the nearest to him), and the other walks in to dig the corridor
## one block longer; films them as they pass.
func _cross(top: Vector3i, d: Vector3i) -> bool:
	var level := top.y - STEPS
	var far: Vector3i = top + d * (STEPS + TUNNEL - 1)
	far.y = level
	var a := -1
	for i in main.sim.dwarf_count():
		if main.sim.dwarf_cell(i) == far:
			a = i
	if a < 0:
		return kit.fail("cell shots: no dwarf at the corridor's end %s" % far)
	# Another dwarf first digs the ground two cells behind the entrance, so he waits next to it.
	var behind: Vector3i = top - d * 2 + Vector3i.DOWN
	var error: String = main.sim.order(behind, Vector3i.ZERO)
	if not error.is_empty():
		return kit.fail("cell shots: the dig behind the entrance %s refused: %s" % [behind, error])
	main.markers._refresh_markers()
	if not await _wait_done("the dig behind the entrance"):
		return false
	if main.sim.dwarf_cell(a) != far:
		return kit.fail("cell shots: dwarf %d left the corridor's end for the dig behind it" % a)
	var side := Vector3i(d.z, 0, d.x)
	var outside := Vector3i.ZERO
	# Off the corridor's line, so it changes nothing the extension needs.
	for k in range(1, 6):
		for s in [2, -2, 3, -3]:
			var c: Vector3i = far + d * k + side * s
			var block := Vector3i(c.x, main.sim.surface_level(c.x + 0.5, c.z + 0.5) - 1, c.z)
			if outside == Vector3i.ZERO and main.sim.order(block, Vector3i.ZERO).is_empty():
				outside = block
	if outside == Vector3i.ZERO:
		return kit.fail("cell shots: no dig on the surface beyond the corridor")
	main.markers._refresh_markers()
	print("shots: cells, dwarf %d at %s sent out to dig %s" % [a, far, outside])
	var start := kit.msec()
	while main.sim.dwarf_activity(a) != "walking":
		if kit.msec() - start > 10000:
			return kit.fail("cell shots: dwarf %d did not walk out to %s" % [a, outside])
		await kit.node.get_tree().process_frame
	var end: Vector3i = top + d * (STEPS + 1 + TUNNEL)
	end.y = level
	error = main.sim.order(end, Vector3i.ZERO)
	if not error.is_empty():
		return kit.fail("cell shots: the corridor's extension %s refused: %s" % [end, error])
	main.markers._refresh_markers()

	# Looking along the corridor; everything more than 1.5 m in front of the pair clipped away.
	var from := Vector3(d).rotated(Vector3.UP, deg_to_rad(OFF_AXIS))
	main.rig._set_yaw(rad_to_deg(atan2(from.x, from.z)))
	main.camera.size = CLOSE_UP
	main.rig._fit_lens()
	main.camera.near = main.camera.position.z - 1.5
	# Game time stopped, run by hand in steps of CROSS_STEP (kit.step): no frame runs past the
	# moment they cross.
	await kit.stop_time()
	var b := -1
	var t := 0.0
	while true:
		if t > CROSS_MOST:
			Engine.time_scale = 1.0
			for i in main.sim.dwarf_count():
				print("shots: cells, dwarf %d at %s %s" % [i, main.sim.dwarf_cell(i), main.sim.dwarf_activity(i)])
			return kit.fail("cell shots: no two dwarves crossed in the corridor in %.0f game seconds (%d at %s, %d at %s)" % [
				CROSS_MOST, a, main.sim.dwarf_cell(a), b, main.sim.dwarf_cell(b) if b >= 0 else Vector3i.ZERO])
		kit.step(CROSS_STEP)
		t += CROSS_STEP
		if b < 0:
			for i in main.sim.dwarf_count():
				if i != a and main.sim.dwarf_activity(i) == "walking":
					b = i
			continue
		var pa: Vector3 = main.sim.dwarf_position(a)
		var pb: Vector3 = main.sim.dwarf_position(b)
		if Vector2(pa.x - pb.x, pa.z - pb.z).length() < SHARED and absf(pa.y - pb.y) < 0.75:
			main.rig.position = (pa + pb) / 2.0 + Vector3(0, 0.6, 0)
			main.camera.size = CLOSE_UP
			break
	var drawn := Vector2(main.dwarves[a].position.x - main.dwarves[b].position.x,
		main.dwarves[a].position.z - main.dwarves[b].position.z).length()
	await kit.shot("31a_cross_in_corridor")
	Engine.time_scale = 1.0
	print("shots: cells, dwarves %d and %d cross at %s and %s (%s, %s), drawn %.2f apart" % [
		a, b, main.sim.dwarf_cell(a), main.sim.dwarf_cell(b), main.sim.dwarf_activity(a),
		main.sim.dwarf_activity(b), drawn])
	if drawn < APART:
		return kit.fail("cell shots: dwarves %d and %d are drawn %.2f apart on one cell" % [a, b, drawn])
	main.camera.near = 0.1
	main.rig.set_zoom(main.rig.ZOOM_DEFAULT)
	main.rig.rotate_step(0)  # back to the isometric yaw
	return await _wait_done("the corridor's digs")


## A new game with `count` dwarves, in 3D and on the 2D map just after the spawn.
func _spawn(count: int) -> bool:
	_new_game(count)
	var cells := {}
	var centre := Vector3.ZERO
	for i in count:
		var c: Vector3i = main.sim.dwarf_cell(i)
		if cells.has(c):
			return kit.fail("cell shots: dwarves %d and %d spawn on %s" % [cells[c], i, c])
		cells[c] = i
		centre += Vector3(c) / count
	main.rig.position = centre + Vector3(0.5, 0.6, 0.5)
	main.rig.set_zoom(ZOOM_SPAWN)
	await kit.seconds(0.5)
	await kit.shot("31b_spawn_%d" % count)
	var level: int = main.sim.dwarf_cell(0).y
	main.sim.set_view_level(level)
	main.set_view_2d(true)
	main.map_camera.position = Vector2(centre.x + 0.5, centre.z + 0.5) * main.slice.cell_size()
	main.map_camera.set_zoom_level(4.0)
	await kit.seconds(0.3)
	await kit.shot("31c_map_spawn_%d" % count)
	print("shots: cells, %d dwarves spawn on %d cells: %s" % [count, cells.size(), cells.keys()])
	main.set_view_2d(false)
	return true


func _wait_done(what: String) -> bool:
	Engine.time_scale = FAST
	var start := kit.msec()
	while not main.sim.designated_blocks().is_empty():
		if kit.msec() - start > 90000:
			Engine.time_scale = 1.0
			return kit.fail("cell shots: %s not done after 90 s (message: %s)" % [what, main.message.text])
		await kit.node.get_tree().process_frame
	Engine.time_scale = 1.0
	return true
