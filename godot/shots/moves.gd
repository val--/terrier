extends RefCounted
## Shots 20 to 23, in slow motion (game time stopped, run by hand in fixed steps): the dwarf
## walking down and up a ramp, then climbing down into a one-block hole it dug and back out, each
## from the game camera and close up (frames in `ramp/`, contact sheets beside them).

const ShotKit := preload("res://shots/kit.gd")
## The jump check: the most the dwarf may move in one frame is a speed limit times the frame
## time, plus JUMP_SLACK. Walks and ramps (under 2 m/s) keep WALK_SPEED_LIMIT. A climb's limit is
## its path's own peak speed (dwarf_view.gd `climb_peak_speed`: about 8 m/s in climb_down's drop)
## times CLIMB_MARGIN, so it never sits on the real speed, while a teleport (a block or more)
## stays far above it.
const WALK_SPEED_LIMIT := 5.0
const CLIMB_MARGIN := 1.5
const JUMP_SLACK := 0.02
## Game seconds per step of a move's capture (kit.step), and the most it waits for the move.
const STEP := 1.0 / 240.0
const MOST := 60.0

var kit: ShotKit
var main: Node3D


func _init(shot_kit: ShotKit) -> void:
	kit = shot_kit
	main = kit.main


## The ramp walks (on the ramps left after the marker shots' dig), then the climbs. False after
## failing.
func run() -> bool:
	DirAccess.make_dir_recursive_absolute(kit.out_dir.path_join("ramp"))
	if not await _ramp_walk_shots(main.sim.ramps()):  # without the one just dug
		return false
	return await _climb_shots()


## Ramps near the dwarf with plain floor below and above (two cells each way, no trees): orders a
## dig on the lower side, one on the upper side, and another on the lower side, catching the
## first walk down and the first walk up a ramp (any ramp: the path picks). Tries the next ramp
## when one is not used.
func _ramp_walk_shots(ramps: Array) -> bool:
	var objects := _object_cells()
	var dwarf_at: Vector3 = main.dwarf.position
	var near := ramps.filter(func(r): return dwarf_at.distance_to(Vector3(r.block)) < 24.0)
	near.sort_custom(func(a, b): return dwarf_at.distance_to(Vector3(a.block)) < dwarf_at.distance_to(Vector3(b.block)))
	var done := {}
	var tried := 0
	for r in near:
		var p: Vector3i = r.block
		var d: Vector3i = r.rise
		var up := Vector3i.UP
		if not [p - d, p - 2 * d, p - 3 * d].all(func(c): return _plain_floor(c, objects)) \
				or not [p + d + up, p + 2 * d + up].all(func(c): return _plain_floor(c, objects)):
			continue
		tried += 1
		if tried > 6:
			break
		var centre := Vector3(p) + Vector3(0.5, 1.1, 0.5)
		main.camera.near = 0.1
		main.rig.set_zoom(12.0)
		main.rig.position = centre
		await _turn_to_face_slope(centre, d)
		print("shots: ramp walks around %s rising %s, camera yaw %.0f" % [p, d, main.rig._yaw])
		# Floor blocks two and three cells below the ramp's foot, one beyond its top.
		for leg in [["20_ramp_down", p - 2 * d - up], ["21_ramp_up", p + 2 * d], ["20_ramp_down", p - 3 * d - up]]:
			if done.has(leg[0]):
				continue
			await kit.stop_time()  # before the order: no frame runs past the move's start
			var error: String = main.sim.order_dig(leg[1])
			if not error.is_empty():
				Engine.time_scale = 1.0
				print("shots: dig %s refused: %s" % [leg[1], error])
				break
			var kinds := ["ramp_down"] if leg[0] == "20_ramp_down" else ["ramp_up"]
			var got := await _capture_moves(leg[0], kinds, 1.0 / 8.0, 1.6, d)
			if got == "failed":
				return false
			if got == "ok":
				done[leg[0]] = true
			if not await kit.wait_orders_done():
				return false
		if done.size() == 2:
			return true
	return kit.fail("ramp shots: caught only %s after trying %d ramps" % [done.keys(), tried])


## Digs a one-block hole in flat ground near the dwarf, then orders a dig only reachable from
## inside it (it climbs down), then one only reachable from the rim (it climbs out).
func _climb_shots() -> bool:
	var objects := _object_cells()
	var here: Vector3i = main.sim.dwarf_cell(0)
	var flat := {}
	for dz in range(-14, 15):
		for dx in range(-14, 15):
			var c := Vector3i(here.x + dx, here.y, here.z + dz)
			flat[c] = _plain_floor(c, objects)
	var pick := []
	var best := INF
	for c in flat:
		for e in [Vector3i(1, 0, 0), Vector3i(-1, 0, 0), Vector3i(0, 0, 1), Vector3i(0, 0, -1)]:
			var side := Vector3i(e.z, 0, e.x)
			var need := [c - e, c, c + e, c + 2 * e, c + 3 * e, c + e + side, c + e - side, c + 2 * e + side, c + 2 * e - side]
			var cost := Vector3(c).distance_to(Vector3(here))
			if cost < best and need.all(func(n): return flat.get(n, false)):
				best = cost
				pick = [c, e]
	if pick.is_empty():
		return kit.fail("climb shots: no flat ground for a hole near the dwarf")
	var p: Vector3i = pick[0]
	var e: Vector3i = pick[1]
	var hole := p + e + Vector3i.DOWN  # the cell the dwarf will stand in
	print("shots: hole at %s, the dwarf climbs in and out along %s" % [hole, e])
	main.camera.near = 0.1
	main.rig.set_zoom(12.0)
	main.rig.position = Vector3(p) + Vector3(0.5, 0.6, 0.5)
	await _turn_to_see(main.rig.position)
	var error: String = main.sim.order_dig(hole)
	if not error.is_empty():
		return kit.fail("climb shots: hole dig refused: " + error)
	if not await kit.wait_orders_done():
		return false
	for leg in [["22_climb_down", p + 2 * e + 2 * Vector3i.DOWN, "climb_down", 1.0 / 12.0],
			["23_climb_up", p - e + Vector3i.DOWN, "climb_up", 1.0 / 8.0]]:
		await kit.stop_time()  # before the order: no frame runs past the move's start
		error = main.sim.order_dig(leg[1])
		if not error.is_empty():
			Engine.time_scale = 1.0
			return kit.fail("climb shots: dig %s refused: %s" % [leg[1], error])
		var got := await _capture_moves(leg[0], [leg[2]], leg[3], 1.0)
		if got == "failed":
			return false
		if got == "missed":
			return kit.fail("climb shots: the dwarf did not %s for %s" % [leg[2], leg[1]])
		if not await kit.wait_orders_done():
			return false
	return true


## Follows the current dig order until the dwarf's shown move is one of `kinds` (or the order
## is reached without one: "missed"). Then keeps a frame every `dt` game seconds from the game
## camera (zoom 12) and a close-up (3.5 m tall, terrain more than `clip` m in front of the dwarf
## cut away), both of one moment and held still on the move, until a moment after the dwarf
## leaves those moves. Game time stands still and the game runs by hand in steps of STEP
## (`kit.step`), so the checks see the same moves whatever the frame rate. After every step,
## checks that the shown position does not jump, that a climb starts where the dwarf stood and
## that the model plays the move's clip. Saves `ramp/<name>_<camera>_NN.png` and
## `<name>_<camera>_sheet.png`. "ok", "missed", or "failed" after failing. With a ramp's `rise`,
## the close-up looks at the slope square from the side (a debug-only yaw between two of the
## player's diagonal views), the dwarf in profile.
func _capture_moves(name: String, kinds: Array, dt: float, clip: float, rise := Vector3i.ZERO) -> String:
	var iso_yaw: float = main.rig._yaw
	var side_yaw := iso_yaw
	for y in [iso_yaw - 45.0, iso_yaw + 45.0]:
		if rise != Vector3i.ZERO and absf(Vector3(-sin(deg_to_rad(y)), 0, -cos(deg_to_rad(y))).dot(Vector3(rise))) < 0.01:
			side_yaw = y
	# The move is caught at most a step in.
	var caught := func() -> bool:
		return main.sim.dwarf_move(0).kind in kinds or main.sim.dwarf_activity(0) == "digging" \
			or main.sim.designated_blocks().is_empty()
	if not await kit.step_until(caught, MOST, STEP) or not main.sim.dwarf_move(0).kind in kinds:
		Engine.time_scale = 1.0
		print("shots: %s: no %s on the way (now %s)" % [name, kinds, main.sim.dwarf_activity(0)])
		return "missed"
	var mv: Dictionary = main.sim.dwarf_move(0)
	# Held on the climb's middle, or on the ramp cell (a walk over a ramp is two moves).
	var centre: Vector3 = (mv.from + mv.to) / 2.0 if mv.kind.begins_with("climb") else mv.to
	centre += Vector3(0, 0.6, 0)
	var player: AnimationPlayer = null
	if main.dwarf.has_model():
		player = main.dwarf.find_children("*", "AnimationPlayer", true, false)[0]
	var mid := Vector2i(kit.node.get_viewport().get_visible_rect().size / 2.0)
	var crops := {"game": Rect2i(mid - Vector2i(160, 120), Vector2i(320, 240)),
		"close": Rect2i(mid - Vector2i(320, 240), Vector2i(640, 480))}
	var zoom := {"game": 12.0, "close": 3.5}
	var game_frames: Array[Image] = []
	var close_frames: Array[Image] = []
	var frames := {"game": game_frames, "close": close_frames}
	var clock := 0.0
	var next := 0.0
	var after := -1.0  # game seconds since the dwarf left `kinds`
	var prev: Vector3 = main.dwarf.position
	var prev_limit := _speed_limit(mv)
	var worst := 0.0  # the largest step, as a fraction of its limit
	print("shots: %s: %s from %s to %s caught at %.0f%%" % [name, mv.kind, mv.from, mv.to, 100.0 * mv.progress])
	while true:
		if clock + 1e-6 >= next:
			next += dt
			for view in frames:
				main.camera.size = zoom[view]
				main.rig._fit_lens()
				main.camera.near = main.camera.position.z - clip if view == "close" else 0.1
				main.rig._set_yaw(side_yaw if view == "close" else iso_yaw)
				main.rig.position = centre
				await RenderingServer.frame_post_draw
				frames[view].append(kit.node.get_viewport().get_texture().get_image().get_region(crops[view]))
		kit.step(STEP)
		clock += STEP
		var pos: Vector3 = main.dwarf.position
		mv = main.sim.dwarf_move(0)
		# The step may end one move and start the next: the faster of the two bounds it.
		var speed_limit := _speed_limit(mv)
		var limit := maxf(prev_limit, speed_limit) * STEP + JUMP_SLACK
		worst = maxf(worst, pos.distance_to(prev) / limit)
		if pos.distance_to(prev) > limit:
			Engine.time_scale = 1.0
			kit.fail("%s: the dwarf jumped %.3f m in one step of %.4f s, over the %.3f m limit (%s to %s)" % [
				name, pos.distance_to(prev), STEP, limit, prev, pos])
			return "failed"
		prev = pos
		prev_limit = speed_limit
		if mv.kind in kinds:
			if mv.kind.begins_with("climb") and mv.progress < 0.05 and pos.distance_to(mv.from) > 0.1:
				Engine.time_scale = 1.0
				kit.fail("%s: the climb starts %.2f m from where the dwarf stood" % [name, pos.distance_to(mv.from)])
				return "failed"
			# The shown move and the sim's activity are one moment (bridge.rs): no dig before the
			# move's end, and the model plays the move's clip throughout.
			if main.sim.dwarf_activity(0) != "walking":
				Engine.time_scale = 1.0
				kit.fail("%s: the dwarf is %s during %s" % [name, main.sim.dwarf_activity(0), mv.kind])
				return "failed"
			if player != null and player.current_animation != mv.kind:
				Engine.time_scale = 1.0
				kit.fail("%s: the model plays %s during %s (%.0f%% in; clip %s at %.3f s, playing %s)" % [
					name, player.current_animation, mv.kind, 100.0 * mv.progress, player.assigned_animation,
					player.current_animation_position, player.is_playing()])
				return "failed"
		elif after < 0.0:
			after = 0.0
		else:
			after += STEP
		if after >= 0.3:
			break
	Engine.time_scale = 1.0
	main.camera.near = 0.1
	main.rig._set_yaw(iso_yaw)
	for view in frames:
		var list: Array[Image] = frames[view]
		for i in list.size():
			list[i].save_png(kit.out_dir.path_join("ramp/%s_%s_%02d.png" % [name, view, i]))
		kit.save_sheet("%s_%s" % [name, view], list, -1)
	print("shots: %s: %d frames per camera, %.2f game seconds, largest step %.0f%% of its limit" % [
		name, frames.game.size(), clock, 100.0 * worst])
	return "ok"


## The jump check's speed limit during `mv` (a TerrierSim.dwarf_move), in m/s.
func _speed_limit(mv: Dictionary) -> float:
	if mv.kind.begins_with("climb"):
		return main.dwarf.climb_peak_speed(mv.kind, mv.seconds) * CLIMB_MARGIN
	return WALK_SPEED_LIMIT


## Turns the camera (90 degree steps) until no terrain hides `point`, at most a full turn.
func _turn_to_see(point: Vector3) -> void:
	await kit.seconds(0.1)
	for turn in 3:
		if kit.in_sight(point):
			return
		main.rig.rotate_step(1)
		await kit.seconds(0.4)


## Turns the camera to a view where the slope rising along `rise` faces it (the slope and one
## side of the wedge in sight) and no terrain hides `point`; else as `_turn_to_see`.
func _turn_to_face_slope(point: Vector3, rise: Vector3i) -> void:
	for turn in 4:
		var yaw := deg_to_rad(-45.0 + 45.0 * main.rig._turned + 90.0 * turn)
		if Vector3(-sin(yaw), 0, -cos(yaw)).dot(Vector3(rise)) <= 0.0:
			continue
		if turn != 0:
			main.rig.rotate_step(turn)
		await kit.seconds(0.4)
		if kit.in_sight(point):
			return
		main.rig.rotate_step(-turn)
		await kit.seconds(0.4)
	await _turn_to_see(point)


## Cells holding a tree or boulder.
func _object_cells() -> Dictionary:
	var cells := {}
	for o in main.sim.objects():
		cells[Vector3i(floori(o.position.x), roundi(o.position.y), floori(o.position.z))] = true
	return cells


## `cell` is open floor: air on a full block (as the map shows it on the cell's level), no ramp,
## no tree or boulder.
func _plain_floor(cell: Vector3i, objects: Dictionary) -> bool:
	var size: Vector3i = main.sim.world_size()
	if cell.x < 1 or cell.z < 1 or cell.x >= size.x - 1 or cell.z >= size.z - 1 or objects.has(cell):
		return false
	main.sim.set_view_level(cell.y)
	var hit: Dictionary = main.slice.pick((Vector2(cell.x, cell.z) + Vector2(0.5, 0.5)) * main.slice.cell_size())
	return hit.hit and hit.depth == 1 and hit.ramp == Vector3i.ZERO
