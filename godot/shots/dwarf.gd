extends RefCounted
## Shots 12 to 15, dwarf close-ups in 3D: idle (camera turned to its face) and at the default zoom,
## mid-walk (checks the model faces its direction of travel; its feet are checked in feet.gd)
## and digging, for a dig ordered a few blocks away: the dig must not show before the walk ends,
## the dig clip must sit on its impact frame when each hit lands, and raise, strike, impact and
## recover are shot in slow motion from two opposite sides. Then the dwarf and its ground marker
## at the default zoom.

const ShotKit := preload("res://shots/kit.gd")

var kit: ShotKit
var main: Node3D


func _init(shot_kit: ShotKit) -> void:
	kit = shot_kit
	main = kit.main


func run() -> bool:
	main.rig.set_zoom(22.0)
	main.rig.position = main.dwarf.position
	await kit.seconds(0.3)
	var dwarf_at: Vector3 = main.dwarf.position
	# A block a few steps away, so the dwarf walks before digging; rock if possible (5 hits, time
	# for the slow-motion dig shots).
	var target := kit.find_block(func(h): return h.dig_error.is_empty() and not h.waits,
		func(h): return absf(dwarf_at.distance_to(Vector3(h.block) + Vector3(0.5, 0.5, 0.5)) - 7.0) \
			+ (0.0 if h.kind == "Rock" else 20.0))
	if target.is_empty():
		return kit.fail("no diggable block near the dwarf")
	# Close-ups clip everything more than 0.7 m in front of the dwarf, so cliffs and trees
	# between it and the camera do not hide it.
	main.camera.near = 3.0 * main.rig.LENS - 0.7
	await _close_up(0.3)
	if main.dwarf.has_model():
		var skel: Skeleton3D = main.dwarf.find_children("*", "Skeleton3D", true, false)[0]
		var head: Vector3 = skel.global_transform * skel.get_bone_global_pose(skel.find_bone("Head")).origin
		var up: float = head.y - main.dwarf.position.y
		print("shots: the model's head joint is %.2f m above its feet (dwarf %.2f m tall)" % [up, main.dwarf.HEIGHT])
		if up < 0.5 * main.dwarf.HEIGHT or up > main.dwarf.HEIGHT:
			return kit.fail("dwarf shots: the model is not scaled to the dwarf's height")
	_turn_camera_to_face()
	await _close_up(2.5)
	if not _check_animation("idle"):
		return false
	await kit.shot("12_dwarf_idle")
	# The same spot at the default zoom, where the dwarf is about 35 px tall; the ground ring
	# helps find him.
	main.camera.near = 0.1
	main.rig.set_zoom(main.rig.ZOOM_DEFAULT)
	await kit.seconds(0.3)
	for turn in 4:  # from a side where no terrain hides him
		if _dwarf_in_sight():
			break
		main.rig.rotate_step(1)
		await kit.seconds(0.4)
	print("shots: dwarf %s at the default zoom" % ("in sight" if _dwarf_in_sight() else "hidden from every side"))
	await kit.shot("12b_dwarf_default_zoom")
	main.camera.near = 3.0 * main.rig.LENS - 0.7
	await _close_up(0.3)
	_turn_camera_to_face()

	var error: String = main.sim.order_dig(target.block)
	if not error.is_empty():
		return kit.fail("dwarf shots: dig refused: " + error)
	print("shots: dwarf walks to dig %s, %.1f blocks away" % [target.block, dwarf_at.distance_to(Vector3(target.block))])
	if not await _wait_activity("walking"):
		return false
	await _close_up(0.5)
	if main.sim.dwarf_activity(0) != "walking":
		return kit.fail("dwarf shots: the walk was too short for a mid-walk shot")
	var facing: Vector3 = main.sim.dwarf_facing(0)
	var feet := _model_forward()
	print("shots: walking, sim facing %s, model feet point %s (dot %.2f)" % [facing, feet, facing.dot(feet)])
	if main.dwarf.has_model() and facing.dot(feet) < 0.7:
		return kit.fail("dwarf shots: the model does not face its direction of travel")
	if not _check_animation("walk"):
		return false
	await kit.shot("13_dwarf_walk")
	if not await _wait_activity("digging"):
		return false
	if main.dwarf.has_model() and not await _dig_shots(target.block, target.kind == "Rock"):
		return false
	var start := kit.msec()
	while not main.sim.designated_blocks().is_empty():
		if kit.msec() - start > 60000:
			return kit.fail("dwarf shots: dig not completed after 60 s")
		await kit.node.get_tree().process_frame
	main.camera.near = 0.1
	main.rig.set_zoom(main.rig.ZOOM_DEFAULT)
	main.rig.position = main.dwarf.position + Vector3(0, 0.6, 0)
	await kit.seconds(0.5)
	for turn in 4:
		if _dwarf_in_sight():
			break
		main.rig.rotate_step(1)
		await kit.seconds(0.4)
	await kit.shot("15_dwarf_zoomed_out")
	print("shots: %d primitives in the zoomed-out view" % Performance.get_monitor(Performance.RENDER_TOTAL_PRIMITIVES_IN_FRAME))
	return true


## Digging: the clip plays `dig`, is on its impact frame when each hit lands, and is shot at
## raise, strike, impact and recover from the side the camera starts on, then from the other side
## (slow motion, which slows the sim and the clip alike). False after failing.
func _dig_shots(block: Vector3i, rock: bool) -> bool:
	if not _check_animation("dig"):
		return false
	var player: AnimationPlayer = main.dwarf.find_children("*", "AnimationPlayer", true, false)[0]
	var clips: Dictionary = main.dwarf._rig.clips
	var impact: float = clips.dig.impact
	var length: float = clips.dig.length
	if not await _strike_meets_hit(block, player, impact, length):
		return false
	await _close_up(0.1)
	Engine.time_scale = 0.1
	for side in ["a", "b"]:
		for phase in [["raise", 0.2], ["strike", 0.33], ["impact", impact], ["recover", 0.5]]:
			var reached := await _wait_clip_at(player, phase[1], length)
			if reached == "ended" and (side == "b" or not rock):  # earth and turf go in 2 or 3 hits
				print("shots: the block broke before the dig shots were all taken")
				break
			if reached != "ok":
				Engine.time_scale = 1.0
				kit.fail("dwarf shots: dig clip never reached %s (%s)" % [phase[0], reached])
				return false
			await kit.shot("14%s_dwarf_dig_%s" % [side, phase[0]])
			print("shots: dig %s at %.3f s of the clip" % [phase[0], player.current_animation_position])
		if side == "a":
			main.rig.rotate_step(2)
			await _close_up(3.0)  # real seconds: the turn is slowed down too
	Engine.time_scale = 1.0
	main.rig.rotate_step(-2)
	return true


## The strike the player sees, the clip drawn past its impact frame, and the hit the simulation reports, `impact`, come
## together, on the game time of the frames drawn: neither is told by the sim's hit timer, which places the clip
## (dwarf_view.gd `_place_dig`). A hit is reported somewhere in its frame's game time, however long the frame: off by how
## far the nearest strike is from that. So it does not catch what is out of step by less than a frame. False after failing.
func _strike_meets_hit(block: Vector3i, player: AnimationPlayer, impact: float, length: float) -> bool:
	const EARLY := 0.02
	const LATE := 0.12
	var told := []
	var on_hit := func(e): told.append(e)
	main.dwarf.impact.connect(on_hit)
	var tree := kit.node.get_tree()
	await tree.process_frame
	var strikes: Array[float] = []
	var hit := {}
	var from := 0.0  # the hit's frame: from, to
	var to := 0.0
	var now := 0.0
	var last := player.current_animation_position
	while hit.is_empty() or (now < to + length / 2.0 and (strikes.is_empty() or strikes[-1] < from - EARLY)):
		if now > 5.0 or main.sim.dwarf_activity(0) != "digging":
			break
		var frame := kit.node.get_process_delta_time()
		told.clear()
		await tree.process_frame  # drawn, and its hits told
		var at := player.current_animation_position
		var on := fposmod(at - last, length)
		var before := fposmod(impact - last, length)
		if frame >= length:
			strikes.append(now + frame)
		elif on < length - 0.001 and before > 0.0 and before <= on:
			strikes.append(now + frame * before / on)
		last = at
		if hit.is_empty() and not told.is_empty() and told[0].hit < told[0].hits_needed:  # the last one ends the clip
			hit = told[0]
			from = now
			to = now + frame
		now += frame
	main.dwarf.impact.disconnect(on_hit)
	if hit.is_empty() or strikes.is_empty():
		return kit.fail("dwarf shots: %d strikes seen and %d hits told while he digs" % [strikes.size(), 0 if hit.is_empty() else 1])
	var off := INF  # over 0: the strike is seen after the hit is told
	for strike in strikes:
		var by := minf(strike - from, 0.0) + maxf(strike - to, 0.0)
		if absf(by) < absf(off):
			off = by
	print("shots: hit %d on %s told in a frame of %.0f ms, the strike seen %.0f ms off it" % [
		hit.hit, hit.target, (to - from) * 1000.0, off * 1000.0])
	if hit.target != block or off < -EARLY or off > LATE:
		return kit.fail("dwarf shots: the strike seen and the hit told are out of step")
	return true


## Follows the dwarf until the playing clip passes `at` seconds: "ok", "ended" (no longer
## digging) or "timeout".
func _wait_clip_at(player: AnimationPlayer, at: float, length: float) -> String:
	var start := kit.msec()
	var last := player.current_animation_position
	while kit.msec() - start < 60000:
		main.camera.size = 3.0
		main.rig.position = main.dwarf.position + Vector3(0, 0.6, 0)
		await kit.node.get_tree().process_frame
		if main.sim.dwarf_activity(0) != "digging":
			return "ended"
		var now := player.current_animation_position
		# A hit holds the clip back a little (hit-stop): not a whole turn of it.
		var on := fposmod(now - last, length)
		if on < length / 2.0 and fposmod(at - last, length) <= on:
			return "ok"
		last = now
	return "timeout"


## Keeps a close orthographic view (3 m tall) centred on the dwarf for `s` seconds.
func _close_up(s: float) -> void:
	var end := kit.msec() + int(s * 1000.0)
	while kit.msec() < end:
		main.camera.size = 3.0
		main.rig.position = main.dwarf.position + Vector3(0, 0.6, 0)
		await kit.node.get_tree().process_frame


## No block between the camera and the dwarf's chest.
func _dwarf_in_sight() -> bool:
	return kit.in_sight(main.dwarf.position + Vector3(0, 0.6, 0))


## Rotates the camera (90 degree steps) to the view closest to the dwarf's face.
func _turn_camera_to_face() -> void:
	var f: Vector3 = main.sim.dwarf_facing(0)
	# The camera looks along the rig's -Z: it sees the face when the rig's yaw points along f.
	var steps := roundi(rad_to_deg(angle_difference(main.rig.rotation.y, atan2(f.x, f.z))) / 90.0)
	if steps != 0:
		main.rig.rotate_step(steps)


## The model plays `expected` (always true for the placeholder, which has no animations).
func _check_animation(expected: String) -> bool:
	if not main.dwarf.has_model():
		return true
	var player: AnimationPlayer = main.dwarf.find_children("*", "AnimationPlayer", true, false)[0]
	var move: String = main.sim.dwarf_move(0).kind
	if expected == "walk" and move != "" and move != "walk":
		expected = move  # a walk may include a ramp or a one-block climb
	elif expected == "walk" and main.sim.dwarf_move(0).hurry:
		expected = "run"
	print("shots: sim activity %s, move %s, model plays %s" % [
		main.sim.dwarf_activity(0), move, player.current_animation])
	if player.current_animation != expected:
		kit.fail("dwarf shots: expected the %s animation" % expected)
		return false
	return true


## Horizontal direction the model's feet point to (ankle to toe, both feet); zero without model.
func _model_forward() -> Vector3:
	if not main.dwarf.has_model():
		return Vector3.ZERO
	var skel: Skeleton3D = main.dwarf.find_children("*", "Skeleton3D", true, false)[0]
	var dir := Vector3.ZERO
	for side in ["L_", "R_"]:
		var foot := skel.global_transform * skel.get_bone_global_pose(skel.find_bone(side + "Foot")).origin
		var toe := skel.global_transform * skel.get_bone_global_pose(skel.find_bone(side + "ToeBase")).origin
		dir += toe - foot
	dir.y = 0.0
	return dir.normalized()


## Follows the dwarf until the sim reports `activity`; false (after failing) on a timeout, or when
## the dig (the sim's activity or the model's clip) shows while a move is still shown: the walk to
## a dig must end before the dig starts.
func _wait_activity(activity: String) -> bool:
	var player: AnimationPlayer = null
	if main.dwarf.has_model():
		player = main.dwarf.find_children("*", "AnimationPlayer", true, false)[0]
	var start := kit.msec()
	while true:
		var move: String = main.sim.dwarf_move(0).kind
		var now: String = main.sim.dwarf_activity(0)
		if move != "" and (now == "digging" or (player != null and player.current_animation == "dig")):
			return kit.fail("dwarf shots: the dig shows during the %s move, before the walk ends" % move)
		if now == activity:
			return true
		if kit.msec() - start > 30000:
			return kit.fail("dwarf shots: never %s" % activity)
		main.rig.position = main.dwarf.position + Vector3(0, 0.6, 0)
		await kit.node.get_tree().process_frame
	return false
